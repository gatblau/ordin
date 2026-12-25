//! The Team Server (TeamServer.md): teams, memberships and roles, the one publish-and-pull mechanism,
//! files, moved workspaces, team memory search and retention.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Duration as ChronoDuration, Utc};
use ordin_journal::ModuleMigrations;
use ordin_remote_api::{RemoteApi, RemoteApiError, TeamDirectory};
use ordin_service_api::CallOrigin;
use ordin_types::domain::register::{
    TeamChangeSet, TeamFunction, TeamPullPage, TeamPulledItem, TeamRevision, TeamRole,
};
use ordin_types::num::Sha256Hex;
use ordin_types::time::Timestamp;
use ordin_types::{DesktopPairingId, TeamId, TeamInvitationId, TeamItemId, WorkspaceId};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};

use crate::error::TeamServerError;
use crate::policy::{ConflictPolicy, LaterShareWins};

/// Module name for the Journal's `MigrationRegistry`; PostgreSQL only (DM-RG-1).
pub const MODULE: &str = "team_server";
/// At most 2,000 changes or 8 MiB in one change set (Internal Logic 5).
pub const MAX_CHANGES: usize = 2_000;
pub const MAX_CHANGE_SET_BYTES: usize = 8 * 1024 * 1024;
/// A pull page holds 500 items (Internal Logic 7).
pub const PULL_PAGE: usize = 500;
/// A pull page's contents take at most 8 MiB, the largest one change set can bring; a page always holds
/// at least one item.
// spec: ordin-desktop/components/TeamServer#TS-WR-2
pub const PULL_PAGE_BYTES: i64 = 8 * 1024 * 1024;
/// An invitation lapses after 10 minutes (Internal Logic 3).
pub const INVITATION_MINUTES: i64 = 10;
/// `team_memory.search` returns at most 50 facts (Public Interface).
pub const SEARCH_LIMIT: u32 = 50;
/// The retention floor (CFG-TS-1: minimum 30 days).
pub const MIN_RETENTION_DAYS: u32 = 30;
/// The retention default (CFG-TS-1).
pub const DEFAULT_RETENTION_DAYS: u32 = 400;

/// The paired desktop of a call, or `None` for the server's own command line.
///
/// Every command reads the caller from `CallOrigin::PairedDesktop` (Internal Logic 2). The setup
/// commands of SRV-TS-2 run in the program itself, with no paired desktop; the program calls them with
/// `CallOrigin::LocalScreens`, the one origin no remote transport ever sets, and that caller passes
/// every role check.
fn desktop_of(origin: &CallOrigin) -> Option<DesktopPairingId> {
    match origin {
        CallOrigin::PairedDesktop {
            desktop_pairing_id, ..
        } => Some(*desktop_pairing_id),
        CallOrigin::LocalScreens => None,
    }
}

/// The team profile's settings (Configuration.md CFG-TS-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamServerConfig {
    pub retention_days: u32,
    pub file_store: PathBuf,
    pub max_file_bytes: u64,
}

impl TeamServerConfig {
    /// Reads `ORDIN_TEAM_RETENTION_DAYS`, `ORDIN_TEAM_FILE_STORE` and `ORDIN_TEAM_MAX_FILE_BYTES`.
    /// `max_file_bytes` is the program's Git carrier limit, the variable's default.
    // spec: ordin-desktop/cross-cutting/Configuration#CFG-TS-1
    pub fn from_env(data_root: &std::path::Path, max_file_bytes: u64) -> TeamServerConfig {
        TeamServerConfig::from_vars(data_root, max_file_bytes, |k| std::env::var(k).ok())
    }

    pub fn from_vars(
        data_root: &std::path::Path,
        max_file_bytes: u64,
        var: impl Fn(&str) -> Option<String>,
    ) -> TeamServerConfig {
        let retention_days = var("ORDIN_TEAM_RETENTION_DAYS")
            .and_then(|v| v.trim().parse::<u32>().ok())
            .unwrap_or(DEFAULT_RETENTION_DAYS)
            .max(MIN_RETENTION_DAYS);
        let file_store = var("ORDIN_TEAM_FILE_STORE")
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| data_root.join("team-files"));
        let max_file_bytes = var("ORDIN_TEAM_MAX_FILE_BYTES")
            .and_then(|v| v.trim().parse::<u64>().ok())
            .unwrap_or(max_file_bytes);
        TeamServerConfig {
            retention_days,
            file_store,
            max_file_bytes,
        }
    }

    /// `ORDIN_TEAM_DATABASE_URL`, or the secret in the file `ORDIN_TEAM_DATABASE_URL_FILE` names.
    pub fn database_url(var: impl Fn(&str) -> Option<String>) -> Option<String> {
        if let Some(file) = var("ORDIN_TEAM_DATABASE_URL_FILE").filter(|f| !f.trim().is_empty()) {
            return std::fs::read_to_string(file.trim())
                .ok()
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty());
        }
        var("ORDIN_TEAM_DATABASE_URL").filter(|u| !u.trim().is_empty())
    }
}

/// One team of `team.mine`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MyTeam {
    pub team_id: TeamId,
    pub name: String,
    pub role: TeamRole,
    pub functions: Vec<TeamFunction>,
    pub revision: TeamRevision,
}

/// One member of `team.members`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub desktop_pairing_id: DesktopPairingId,
    pub computer_name: String,
    pub display_name: String,
    pub role: TeamRole,
}

/// One row of `team.activity`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActivityRow {
    pub revision: TeamRevision,
    pub function: TeamFunction,
    pub workspace_id: Option<WorkspaceId>,
    pub author: String,
    pub agent: Option<String>,
    pub at: Timestamp,
    pub items: Vec<TeamItemId>,
    pub replaced: Vec<TeamItemId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActivityPage {
    pub rows: Vec<ActivityRow>,
    pub next: Option<String>,
}

/// One workspace of `team_sync.workspaces`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamWorkspace {
    pub workspace_id: WorkspaceId,
    pub name: String,
    /// `active` | `moved`.
    pub carrier_state: String,
    // spec: ordin-desktop/components/TeamServer#TS-WR-13
    /// Where a moved workspace went, as its owner stated it; absent for an active one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moved_to: Option<String>,
}

/// One fact of `team_memory.search`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SharedFact {
    pub fact: serde_json::Value,
    pub shared_by: String,
    pub shared_at: Timestamp,
    pub revision: TeamRevision,
}

/// An invitation `team.invite` records.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Invitation {
    /// The Remote API's pairing line; `None` while no listening address is configured.
    pub pairing_line: Option<String>,
    pub invitation_id: TeamInvitationId,
    pub expires_at: Timestamp,
}

/// What the daily retention removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RetentionReport {
    pub versions: u64,
    pub activity: u64,
    pub files: u64,
}

const fn rank(role: TeamRole) -> u8 {
    match role {
        TeamRole::Reader => 1,
        TeamRole::Member => 2,
        TeamRole::Owner => 3,
    }
}

const fn role_str(role: TeamRole) -> &'static str {
    match role {
        TeamRole::Owner => "owner",
        TeamRole::Member => "member",
        TeamRole::Reader => "reader",
    }
}

fn role_of_str(raw: &str) -> Option<TeamRole> {
    match raw {
        "owner" => Some(TeamRole::Owner),
        "member" => Some(TeamRole::Member),
        "reader" => Some(TeamRole::Reader),
        _ => None,
    }
}

pub(crate) const fn function_str(f: TeamFunction) -> &'static str {
    match f {
        TeamFunction::Workspace => "workspace",
        TeamFunction::Memory => "memory",
        TeamFunction::Knowledge => "knowledge",
        TeamFunction::Register => "register",
    }
}

fn function_of_str(raw: &str) -> Option<TeamFunction> {
    match raw {
        "workspace" => Some(TeamFunction::Workspace),
        "memory" => Some(TeamFunction::Memory),
        "knowledge" => Some(TeamFunction::Knowledge),
        "register" => Some(TeamFunction::Register),
        _ => None,
    }
}

const ALL_FUNCTIONS: [TeamFunction; 4] = [
    TeamFunction::Workspace,
    TeamFunction::Memory,
    TeamFunction::Knowledge,
    TeamFunction::Register,
];

fn ts(at: DateTime<Utc>) -> Timestamp {
    Timestamp(at)
}

fn item_kind_ok(kind: &str) -> bool {
    (1..=40).contains(&kind.len()) && kind.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
}

fn ids(value: &serde_json::Value) -> Vec<TeamItemId> {
    serde_json::from_value(value.clone()).unwrap_or_default()
}

/// A Remote API failure inside a Team Server call: the store is unavailable (`TSRV_STORE`).
fn remote_error(error: RemoteApiError) -> TeamServerError {
    tracing::warn!(target: "ordin::team_server", code = ordin_types::CodedError::code(&error), "team.remote_api_failed");
    TeamServerError::store()
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// The team profile's core.
pub struct TeamServer {
    pool: PgPool,
    config: TeamServerConfig,
    /// Pairings, invitations and the team feed (RAPI-TS-1 to RAPI-TS-3).
    remote: RemoteApi,
    policies: Mutex<HashMap<TeamFunction, Arc<dyn ConflictPolicy>>>,
    /// Held for reading by every open transaction; `true` once the server is stopping.
    stopping: tokio::sync::RwLock<bool>,
}

impl TeamServer {
    /// Module "team_server", PostgreSQL only (DM-RG-1).
    // spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-1
    pub fn migrations() -> ModuleMigrations {
        ModuleMigrations {
            module: MODULE,
            sqlite: &[],
            postgres: &[
                (1, "team server", include_str!("sql/postgres_v1.sql")),
                // spec: ordin-desktop/components/TeamServer#TS-PG-1
                (
                    2,
                    "memberships and invitations refer to pairings",
                    include_str!("sql/postgres_v2.sql"),
                ),
                // spec: ordin-desktop/components/TeamServer#TS-RT-1
                (
                    3,
                    "replaced versions record their file",
                    include_str!("sql/postgres_v3.sql"),
                ),
            ],
        }
    }

    /// Internal Logic 1: refuses to start with no database (`pool` is the one the program opened from
    /// `ORDIN_TEAM_DATABASE_URL` and shares with its modules, SRV-PG-1), checks it answers, registers
    /// the built-in policies `workspace` (`team_workspace`) and `memory` (`team_memory`) as the
    /// program's switches say, and registers itself with the Remote API for the `paired` notice and
    /// the team feed. The migrations run in the program's one registry before this call, with
    /// `RemoteApi::migrations()` registered before `TeamServer::migrations()` (RAPI-PG-2): the
    /// database holds every module of the program, and a registry that knows only some of them
    /// refuses it.
    // spec: ordin-desktop/components/TeamServer#TSRV_DATABASE_NOT_SET
    // spec: ordin-desktop/components/TeamServer#TS-WR-4
    pub async fn open(
        pool: Option<PgPool>,
        config: TeamServerConfig,
        remote: RemoteApi,
        team_workspace: bool,
        team_memory: bool,
    ) -> Result<Arc<TeamServer>, TeamServerError> {
        let Some(pool) = pool else {
            return Err(TeamServerError::of("TSRV_DATABASE_NOT_SET"));
        };
        sqlx::query("SELECT 1 FROM team_core.team_revisions LIMIT 1")
            .execute(&pool)
            .await?;
        let server = Arc::new(TeamServer {
            pool,
            config,
            remote: remote.clone(),
            policies: Mutex::new(HashMap::new()),
            stopping: tokio::sync::RwLock::new(false),
        });
        let directory: Arc<dyn TeamDirectory> = server.clone();
        remote.set_team_directory(Arc::downgrade(&directory));
        if team_workspace {
            server.register_function(Arc::new(LaterShareWins::workspace()));
        }
        if team_memory {
            server.register_function(Arc::new(LaterShareWins::memory()));
        }
        Ok(server)
    }

    /// The Register Runtime and the Team Knowledge Server plug in here.
    pub fn register_function(&self, policy: Arc<dyn ConflictPolicy>) {
        lock(&self.policies).insert(policy.function(), policy);
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// The stop: begins no new transaction (`TSRV_STORE`, retryable) and returns when the open ones
    /// have ended. The program bounds the wait.
    // spec: ordin-desktop/components/OrdinServer#SRV-TS-3
    pub async fn finish_transactions(&self) {
        *self.stopping.write().await = true;
    }

    /// Begins a transaction; the guard is held until the transaction ends.
    async fn begin(
        &self,
    ) -> Result<
        (
            tokio::sync::RwLockReadGuard<'_, bool>,
            sqlx::Transaction<'static, sqlx::Postgres>,
        ),
        TeamServerError,
    > {
        let open = self.stopping.read().await;
        if *open {
            return Err(TeamServerError::store());
        }
        let tx = self.pool.begin().await?;
        Ok((open, tx))
    }

    // ---- teams, setup commands (SRV-TS-2) ----

    /// `setup team create NAME`.
    pub async fn create_team(&self, name: &str) -> Result<TeamId, TeamServerError> {
        let name = name.trim();
        if !(1..=80).contains(&name.chars().count()) {
            return Err(TeamServerError::of("SVC_INPUT_INVALID"));
        }
        let id = TeamId::new();
        let (_open, mut tx) = self.begin().await?;
        sqlx::query("INSERT INTO team_core.teams (team_id, name, created_at) VALUES ($1, $2, $3)")
            .bind(id.0)
            .bind(name)
            .bind(Utc::now())
            .execute(&mut *tx)
            .await
            .map_err(|e| match e.as_database_error().and_then(|d| d.code()) {
                Some(code) if code == "23505" => TeamServerError::of("SVC_INPUT_INVALID"),
                _ => TeamServerError::from(e),
            })?;
        sqlx::query("INSERT INTO team_core.team_revisions (team_id, revision) VALUES ($1, 0)")
            .bind(id.0)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        tracing::info!(target: "ordin::team_server", team_id = %id, "team.created");
        Ok(id)
    }

    /// `setup team list`.
    pub async fn list_teams(&self) -> Result<Vec<(TeamId, String)>, TeamServerError> {
        let rows = sqlx::query("SELECT team_id, name FROM team_core.teams ORDER BY name")
            .fetch_all(&self.pool)
            .await?;
        Ok(rows
            .iter()
            .map(|r| (TeamId(r.get("team_id")), r.get("name")))
            .collect())
    }

    /// `setup functions on|off <function>`.
    pub async fn set_function(
        &self,
        function: TeamFunction,
        on: bool,
    ) -> Result<(), TeamServerError> {
        sqlx::query(
            "INSERT INTO team_core.functions (function, enabled) VALUES ($1, $2) \
             ON CONFLICT (function) DO UPDATE SET enabled = $2",
        )
        .bind(function_str(function))
        .bind(on)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// This build can carry the function: its policy is registered.
    pub fn function_built(&self, function: TeamFunction) -> bool {
        lock(&self.policies).contains_key(&function)
    }

    /// A function is on when its policy is built in and `functions off` has not switched it off.
    async fn function_on(&self, function: TeamFunction) -> Result<bool, TeamServerError> {
        if !self.function_built(function) {
            return Ok(false);
        }
        let enabled: Option<bool> =
            sqlx::query_scalar("SELECT enabled FROM team_core.functions WHERE function = $1")
                .bind(function_str(function))
                .fetch_optional(&self.pool)
                .await?;
        Ok(enabled.unwrap_or(true))
    }

    /// Internal Logic 1: a function off answers `TSRV_FUNCTION_OFF`.
    pub async fn require_function(&self, function: TeamFunction) -> Result<(), TeamServerError> {
        if self.function_on(function).await? {
            Ok(())
        } else {
            Err(TeamServerError::of("TSRV_FUNCTION_OFF"))
        }
    }

    // ---- authorisation (Internal Logic 2) ----

    pub async fn role_of(
        &self,
        team: TeamId,
        pairing: DesktopPairingId,
    ) -> Result<Option<TeamRole>, TeamServerError> {
        let role: Option<String> = sqlx::query_scalar(
            "SELECT role FROM team_core.memberships WHERE team_id = $1 AND desktop_pairing_id = $2",
        )
        .bind(team.0)
        .bind(pairing.0)
        .fetch_optional(&self.pool)
        .await?;
        Ok(role.as_deref().and_then(role_of_str))
    }

    /// No membership: `TSRV_NOT_A_MEMBER` (the team's existence is not revealed); a role below
    /// `lowest`: `TSRV_ROLE_REFUSED`.
    // spec: ordin-desktop/components/TeamServer#TSRV_NOT_A_MEMBER
    pub async fn authorise(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        lowest: TeamRole,
    ) -> Result<(), TeamServerError> {
        let pairing = match desktop_of(origin) {
            None => {
                let known: Option<i32> =
                    sqlx::query_scalar("SELECT 1 FROM team_core.teams WHERE team_id = $1")
                        .bind(team.0)
                        .fetch_optional(&self.pool)
                        .await?;
                return known
                    .map(|_| ())
                    .ok_or_else(|| TeamServerError::of("TSRV_NOT_A_MEMBER"));
            }
            Some(p) => p,
        };
        match self.role_of(team, pairing).await? {
            None => Err(TeamServerError::of("TSRV_NOT_A_MEMBER")),
            Some(role) if rank(role) < rank(lowest) => {
                Err(TeamServerError::of("TSRV_ROLE_REFUSED"))
            }
            Some(_) => Ok(()),
        }
    }

    // ---- invitations and roles (Internal Logic 3, 4) ----

    /// `team.invite` / `setup team invite`: starts a pairing with the Remote API and records the
    /// invitation for it; it lapses after 10 minutes (Internal Logic 3).
    // spec: ordin-desktop/components/TeamServer#TSRV_INVITATION_LAPSED
    pub async fn invite(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        role: TeamRole,
    ) -> Result<Invitation, TeamServerError> {
        self.authorise(team, origin, TeamRole::Owner).await?;
        let offer = self.remote.start_pairing().await.map_err(remote_error)?;
        let pairing = offer.desktop_pairing_id;
        let id = TeamInvitationId::new();
        let expires = Utc::now() + ChronoDuration::minutes(INVITATION_MINUTES);
        sqlx::query(
            "INSERT INTO team_core.invitations (id, team_id, role, desktop_pairing_id, expires_at) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(id.0)
        .bind(team.0)
        .bind(role_str(role))
        .bind(pairing.0)
        .bind(expires)
        .execute(&self.pool)
        .await?;
        tracing::info!(target: "ordin::team_server", team_id = %team, role = role_str(role), "team.invited");
        Ok(Invitation {
            pairing_line: offer.pairing_line,
            invitation_id: id,
            expires_at: ts(expires),
        })
    }

    /// The Remote API's `paired(desktop_pairing_id, pairing_id)` notice (RAPI-TS-1): adds the
    /// membership with the invited role. A lapsed invitation answers `TSRV_INVITATION_LAPSED`.
    pub async fn paired(
        &self,
        desktop_pairing_id: DesktopPairingId,
        pairing_id: DesktopPairingId,
        display_name: Option<&str>,
    ) -> Result<Option<TeamId>, TeamServerError> {
        let (_open, mut tx) = self.begin().await?;
        let row = sqlx::query(
            "SELECT id, team_id, role, expires_at FROM team_core.invitations \
             WHERE desktop_pairing_id = $1 AND used_at IS NULL FOR UPDATE",
        )
        .bind(pairing_id.0)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let expires: DateTime<Utc> = row.get("expires_at");
        if expires < Utc::now() {
            return Err(TeamServerError::of("TSRV_INVITATION_LAPSED"));
        }
        let team = TeamId(row.get("team_id"));
        let role: String = row.get("role");
        sqlx::query(
            "INSERT INTO team_core.memberships (team_id, desktop_pairing_id, role, display_name, joined_at) \
             VALUES ($1, $2, $3, $4, $5) \
             ON CONFLICT (team_id, desktop_pairing_id) DO UPDATE SET role = $3",
        )
        .bind(team.0)
        .bind(desktop_pairing_id.0)
        .bind(&role)
        .bind(display_name)
        .bind(Utc::now())
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE team_core.invitations SET used_at = $2 WHERE id = $1")
            .bind(row.get::<uuid::Uuid, _>("id"))
            .bind(Utc::now())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        tracing::info!(target: "ordin::team_server", team_id = %team, desktop_pairing_id = %desktop_pairing_id, "team.member_joined");
        Ok(Some(team))
    }

    /// `team.mine`.
    pub async fn mine(&self, pairing: DesktopPairingId) -> Result<Vec<MyTeam>, TeamServerError> {
        let rows = sqlx::query(
            "SELECT t.team_id, t.name, m.role, r.revision FROM team_core.memberships m \
             JOIN team_core.teams t ON t.team_id = m.team_id \
             JOIN team_core.team_revisions r ON r.team_id = m.team_id \
             WHERE m.desktop_pairing_id = $1 ORDER BY t.name",
        )
        .bind(pairing.0)
        .fetch_all(&self.pool)
        .await?;
        let mut functions = Vec::new();
        for f in ALL_FUNCTIONS {
            if self.function_on(f).await? {
                functions.push(f);
            }
        }
        Ok(rows
            .iter()
            .filter_map(|r| {
                Some(MyTeam {
                    team_id: TeamId(r.get("team_id")),
                    name: r.get("name"),
                    role: role_of_str(r.get::<String, _>("role").as_str())?,
                    functions: functions.clone(),
                    revision: TeamRevision(r.get("revision")),
                })
            })
            .collect())
    }

    /// `team.members`.
    // spec: ordin-desktop/components/TeamServer#TS-WR-8
    pub async fn members(
        &self,
        team: TeamId,
        origin: &CallOrigin,
    ) -> Result<Vec<Member>, TeamServerError> {
        self.authorise(team, origin, TeamRole::Reader).await?;
        let rows = sqlx::query(
            "SELECT m.desktop_pairing_id, m.role, m.display_name, p.computer_name \
             FROM team_core.memberships m \
             JOIN remote_api.desktop_pairings p ON p.id = m.desktop_pairing_id \
             WHERE m.team_id = $1 ORDER BY m.joined_at",
        )
        .bind(team.0)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .iter()
            .filter_map(|r| {
                let computer_name: String = r.get("computer_name");
                let display_name: Option<String> = r.get("display_name");
                Some(Member {
                    desktop_pairing_id: DesktopPairingId(r.get("desktop_pairing_id")),
                    display_name: display_name.unwrap_or_else(|| computer_name.clone()),
                    computer_name,
                    role: role_of_str(r.get::<String, _>("role").as_str())?,
                })
            })
            .collect())
    }

    /// Fails with `TSRV_LAST_OWNER` when `target` is the team's only owner.
    async fn keep_an_owner(
        tx: &mut sqlx::PgConnection,
        team: TeamId,
        target: DesktopPairingId,
    ) -> Result<(), TeamServerError> {
        let owners: Vec<uuid::Uuid> = sqlx::query_scalar(
            "SELECT desktop_pairing_id FROM team_core.memberships \
             WHERE team_id = $1 AND role = 'owner' FOR UPDATE",
        )
        .bind(team.0)
        .fetch_all(&mut *tx)
        .await?;
        if owners.len() == 1 && owners[0] == target.0 {
            return Err(TeamServerError::of("TSRV_LAST_OWNER"));
        }
        Ok(())
    }

    /// `team.set_role`; owner only; the last owner cannot be demoted.
    // spec: ordin-desktop/components/TeamServer#TSRV_LAST_OWNER
    pub async fn set_role(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        target: DesktopPairingId,
        role: TeamRole,
    ) -> Result<(), TeamServerError> {
        self.authorise(team, origin, TeamRole::Owner).await?;
        let (_open, mut tx) = self.begin().await?;
        if role != TeamRole::Owner {
            Self::keep_an_owner(&mut tx, team, target).await?;
        }
        let done = sqlx::query(
            "UPDATE team_core.memberships SET role = $3 WHERE team_id = $1 AND desktop_pairing_id = $2",
        )
        .bind(team.0)
        .bind(target.0)
        .bind(role_str(role))
        .execute(&mut *tx)
        .await?;
        if done.rows_affected() == 0 {
            return Err(TeamServerError::of("TSRV_NOT_A_MEMBER"));
        }
        tx.commit().await?;
        tracing::info!(target: "ordin::team_server", team_id = %team, desktop_pairing_id = %target, role = role_str(role), "team.role_set");
        Ok(())
    }

    /// `team.remove`; owner only; the last owner cannot be removed. One transaction: the membership
    /// goes, and at the pairing's last team the pairing ends with it (TS-PG-2).
    // spec: ordin-desktop/components/TeamServer#TS-PG-2
    pub async fn remove(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        target: DesktopPairingId,
    ) -> Result<(), TeamServerError> {
        self.authorise(team, origin, TeamRole::Owner).await?;
        let (_open, mut tx) = self.begin().await?;
        Self::keep_an_owner(&mut tx, team, target).await?;
        let done = sqlx::query(
            "DELETE FROM team_core.memberships WHERE team_id = $1 AND desktop_pairing_id = $2",
        )
        .bind(team.0)
        .bind(target.0)
        .execute(&mut *tx)
        .await?;
        if done.rows_affected() == 0 {
            return Err(TeamServerError::of("TSRV_NOT_A_MEMBER"));
        }
        let left: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM team_core.memberships WHERE desktop_pairing_id = $1",
        )
        .bind(target.0)
        .fetch_one(&mut *tx)
        .await?;
        if left == 0 {
            self.remote
                .end_pairing_in(&mut tx, target)
                .await
                .map_err(remote_error)?;
        }
        tx.commit().await?;
        tracing::info!(target: "ordin::team_server", team_id = %team, desktop_pairing_id = %target, pairing_ended = left == 0, "team.member_removed");
        Ok(())
    }

    /// `team.activity`, newest first, 100 rows a page.
    // A page is 100 rows, newest first.
    // spec: ordin-desktop/components/TeamServer#TS-WR-9
    pub async fn activity(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        cursor: Option<&str>,
    ) -> Result<ActivityPage, TeamServerError> {
        const PAGE: i64 = 100;
        self.authorise(team, origin, TeamRole::Reader).await?;
        let before: i64 = match cursor {
            Some(c) => c
                .parse()
                .map_err(|_| TeamServerError::of("SVC_INPUT_INVALID"))?,
            None => i64::MAX,
        };
        let rows = sqlx::query(
            "SELECT revision, function, workspace_id, author, agent, at, items, replaced \
             FROM team_core.activity WHERE team_id = $1 AND revision < $2 \
             ORDER BY revision DESC LIMIT $3",
        )
        .bind(team.0)
        .bind(before)
        .bind(PAGE + 1)
        .fetch_all(&self.pool)
        .await?;
        let mut out: Vec<ActivityRow> = rows
            .iter()
            .filter_map(|r| {
                Some(ActivityRow {
                    revision: TeamRevision(r.get("revision")),
                    function: function_of_str(r.get::<String, _>("function").as_str())?,
                    workspace_id: r
                        .get::<Option<uuid::Uuid>, _>("workspace_id")
                        .map(WorkspaceId),
                    author: r.get("author"),
                    agent: r.get("agent"),
                    at: ts(r.get("at")),
                    items: ids(&r.get::<serde_json::Value, _>("items")),
                    replaced: ids(&r.get::<serde_json::Value, _>("replaced")),
                })
            })
            .collect();
        let next = if out.len() > PAGE as usize {
            out.truncate(PAGE as usize);
            out.last().map(|r| r.revision.0.to_string())
        } else {
            None
        };
        Ok(ActivityPage { rows: out, next })
    }

    // ---- publish (Internal Logic 5, 6, 9) ----

    fn check_shape(cs: &TeamChangeSet) -> Result<(), TeamServerError> {
        if cs.changes.len() > MAX_CHANGES {
            return Err(TeamServerError::of("TSRV_CHANGE_SET_TOO_LARGE"));
        }
        let bytes = serde_json::to_vec(cs)
            .map(|v| v.len())
            .unwrap_or(usize::MAX);
        if bytes > MAX_CHANGE_SET_BYTES {
            return Err(TeamServerError::of("TSRV_CHANGE_SET_TOO_LARGE"));
        }
        let author = cs.author.chars().count();
        let shape_ok = !cs.changes.is_empty()
            && (1..=120).contains(&author)
            && cs.agent.as_ref().is_none_or(|a| a.chars().count() <= 120)
            && cs.changes.iter().all(|c| item_kind_ok(&c.item_kind));
        // The workspace and memory tables need a workspace.
        // spec: ordin-desktop/components/TeamServer#TS-WR-10
        let needs_workspace = matches!(cs.function, TeamFunction::Workspace | TeamFunction::Memory);
        if !shape_ok || (needs_workspace && cs.workspace_id.is_none()) {
            return Err(TeamServerError::of("SVC_INPUT_INVALID"));
        }
        Ok(())
    }

    /// Applies one change set in one transaction and gives it the team's next revision.
    // spec: ordin-desktop/components/TeamServer#apply_change_set
    pub async fn apply_change_set(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        cs: TeamChangeSet,
    ) -> Result<(TeamRevision, Vec<TeamItemId>), TeamServerError> {
        self.authorise(team, origin, TeamRole::Member).await?;
        Self::check_shape(&cs)?;
        self.require_function(cs.function).await?;
        let policy = lock(&self.policies)
            .get(&cs.function)
            .cloned()
            .ok_or_else(|| TeamServerError::of("TSRV_FUNCTION_OFF"))?;
        let pairing = desktop_of(origin).map_or(uuid::Uuid::nil(), |p| p.0);
        let started = std::time::Instant::now();
        let (_open, mut tx) = self.begin().await?;
        let current: i64 = sqlx::query_scalar(
            "SELECT revision FROM team_core.team_revisions WHERE team_id = $1 FOR UPDATE",
        )
        .bind(team.0)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| TeamServerError::of("TSRV_NOT_A_MEMBER"))?;
        // Internal Logic 9: a publish to a moved workspace is refused.
        if let Some(ws) = cs.workspace_id {
            let moved: Option<(String, Option<String>)> = sqlx::query_as(
                "SELECT carrier_state, moved_to FROM team_workspace.workspaces \
                 WHERE team_id = $1 AND workspace_id = $2",
            )
            .bind(team.0)
            .bind(ws.0)
            .fetch_optional(&mut *tx)
            .await?;
            if let Some((state, to)) = moved {
                if state == "moved" {
                    let mut e = TeamServerError::of("TSRV_WORKSPACE_MOVED");
                    e.moved_to = to;
                    return Err(e);
                }
            }
        }
        // Internal Logic 5: every referenced file is in the store first.
        for change in &cs.changes {
            if let Some(file) = &change.file {
                let held: Option<i32> = sqlx::query_scalar(
                    "SELECT 1 FROM team_core.files WHERE team_id = $1 AND sha256 = $2",
                )
                .bind(team.0)
                .bind(&file.sha256.0)
                .fetch_optional(&mut *tx)
                .await?;
                if held.is_none() {
                    let mut e = TeamServerError::of("TSRV_FILE_MISSING");
                    e.sha256 = Some(file.sha256.0.clone());
                    return Err(e);
                }
            }
        }
        let revision = TeamRevision(current + 1);
        let replaced = match policy.apply(&mut tx, team, &cs, revision).await {
            Ok(r) => r,
            Err(refusal) => {
                // Dropping the transaction rolls it back.
                let mut e = TeamServerError::of(refusal.code);
                e.items = refusal.items;
                e.reasons.0 = refusal.reasons;
                tracing::info!(target: "ordin::team_server", team_id = %team, function = function_str(cs.function), code = refusal.code, "team.change_set_refused");
                return Err(e);
            }
        };
        if let (Some(ws), TeamFunction::Workspace) = (cs.workspace_id, cs.function) {
            // The workspace's name is the `name` of a `description` item, and is empty until one arrives.
            // spec: ordin-desktop/components/TeamServer#TS-WR-11
            let name = cs
                .changes
                .iter()
                .find(|c| c.item_kind == "description")
                .and_then(|c| c.content.as_ref())
                .and_then(|c| c.get("name"))
                .and_then(|n| n.as_str())
                .map(str::to_owned);
            sqlx::query(
                "INSERT INTO team_workspace.workspaces (team_id, workspace_id, name, carrier_state, moved_to) \
                 VALUES ($1, $2, COALESCE($3, ''), 'active', NULL) \
                 ON CONFLICT (team_id, workspace_id) DO UPDATE SET name = COALESCE($3, team_workspace.workspaces.name)",
            )
            .bind(team.0)
            .bind(ws.0)
            .bind(name)
            .execute(&mut *tx)
            .await?;
        }
        let items: Vec<TeamItemId> = cs.changes.iter().map(|c| c.item_id).collect();
        sqlx::query(
            "INSERT INTO team_core.activity (team_id, revision, function, workspace_id, desktop_pairing_id, author, agent, at, items, replaced) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        )
        .bind(team.0)
        .bind(revision.0)
        .bind(function_str(cs.function))
        .bind(cs.workspace_id.map(|w| w.0))
        .bind(pairing)
        .bind(&cs.author)
        .bind(&cs.agent)
        .bind(Utc::now())
        .bind(serde_json::to_value(&items).unwrap_or_default())
        .bind(serde_json::to_value(&replaced).unwrap_or_default())
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE team_core.team_revisions SET revision = $2 WHERE team_id = $1")
            .bind(team.0)
            .bind(revision.0)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        self.remote.publish_team_event(team, revision, cs.function);
        tracing::info!(target: "ordin::team_server", team_id = %team, function = function_str(cs.function), revision = revision.0, changes = cs.changes.len(), replaced = replaced.len(), elapsed_ms = started.elapsed().as_millis() as u64, "team.applied");
        Ok((revision, replaced))
    }

    /// A function's own change that no change set carries, such as a knowledge source added by an owner:
    /// a row of Team activity at the team's next revision. The caller has authorised the change.
    // spec: ordin-desktop/components/TeamKnowledgeServer#TeamFunction::Knowledge
    pub async fn record_activity(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        function: TeamFunction,
        author: &str,
        items: &[TeamItemId],
    ) -> Result<TeamRevision, TeamServerError> {
        let (_open, mut tx) = self.begin().await?;
        let revision: i64 = sqlx::query_scalar(
            "UPDATE team_core.team_revisions SET revision = revision + 1 WHERE team_id = $1 \
             RETURNING revision",
        )
        .bind(team.0)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| TeamServerError::of("TSRV_NOT_A_MEMBER"))?;
        sqlx::query(
            "INSERT INTO team_core.activity (team_id, revision, function, workspace_id, desktop_pairing_id, author, agent, at, items, replaced) \
             VALUES ($1, $2, $3, NULL, $4, $5, NULL, $6, $7, '[]')",
        )
        .bind(team.0)
        .bind(revision)
        .bind(function_str(function))
        .bind(desktop_of(origin).map_or(uuid::Uuid::nil(), |p| p.0))
        .bind(author)
        .bind(Utc::now())
        .bind(serde_json::to_value(items).unwrap_or_default())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        let revision = TeamRevision(revision);
        self.remote.publish_team_event(team, revision, function);
        Ok(revision)
    }

    // ---- pull (Internal Logic 7) ----

    /// `team_sync.pull`: items with `revision > since`, by revision then item id, 500 a page and at
    /// most [`PULL_PAGE_BYTES`] of content.
    // spec: ordin-desktop/components/TeamServer#TSRV_PULL_TOO_OLD
    pub async fn pull(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        since: TeamRevision,
        function: Option<TeamFunction>,
        cursor: Option<&str>,
    ) -> Result<TeamPullPage, TeamServerError> {
        self.authorise(team, origin, TeamRole::Reader).await?;
        let current: i64 =
            sqlx::query_scalar("SELECT revision FROM team_core.team_revisions WHERE team_id = $1")
                .bind(team.0)
                .fetch_one(&self.pool)
                .await?;
        if since.0 > 0 && since.0 < current {
            let oldest: Option<i64> = sqlx::query_scalar(
                "SELECT min(revision) FROM team_core.activity WHERE team_id = $1",
            )
            .bind(team.0)
            .fetch_one(&self.pool)
            .await?;
            let oldest = oldest.unwrap_or(current + 1);
            if since.0 < oldest - 1 {
                let mut e = TeamServerError::of("TSRV_PULL_TOO_OLD");
                e.oldest = Some(TeamRevision(oldest));
                return Err(e);
            }
        }
        let (after_rev, after_item) = match cursor {
            Some(c) => {
                let (r, i) = c
                    .split_once(':')
                    .ok_or_else(|| TeamServerError::of("SVC_INPUT_INVALID"))?;
                let r: i64 = r
                    .parse()
                    .map_err(|_| TeamServerError::of("SVC_INPUT_INVALID"))?;
                let i: uuid::Uuid = i
                    .parse()
                    .map_err(|_| TeamServerError::of("SVC_INPUT_INVALID"))?;
                (r, i)
            }
            None => (since.0, uuid::Uuid::max()),
        };
        let wants = |f: TeamFunction| function.is_none_or(|w| w == f);
        let rows = sqlx::query(
            // The contents are measured in the database, so a page never brings more of them here than
            // it sends. `found_rows` counts every row found, those past the page's limits included.
            "WITH found AS ( \
               SELECT * FROM ( \
                 SELECT item_id, item_kind, workspace_id, content, revision, author, at FROM team_workspace.items \
                   WHERE team_id = $1 AND $4 \
                 UNION ALL \
                 SELECT item_id, 'memory_fact' AS item_kind, workspace_id, content, revision, author, at FROM team_memory.facts \
                   WHERE team_id = $1 AND $5 \
               ) u WHERE (revision > $2 OR (revision = $2 AND item_id > $3)) AND revision > $6 \
               ORDER BY revision, item_id LIMIT $7 \
             ), measured AS ( \
               SELECT *, row_number() OVER page AS place, count(*) OVER () AS found_rows, \
                 sum(COALESCE(octet_length(content::text), 0)) OVER page AS content_bytes \
               FROM found WINDOW page AS (ORDER BY revision, item_id) \
             ) SELECT * FROM measured WHERE place = 1 OR (place < $7 AND content_bytes <= $8) \
             ORDER BY revision, item_id",
        )
        .bind(team.0)
        .bind(after_rev)
        .bind(after_item)
        .bind(wants(TeamFunction::Workspace))
        .bind(wants(TeamFunction::Memory))
        .bind(since.0)
        .bind(PULL_PAGE as i64 + 1)
        .bind(PULL_PAGE_BYTES)
        .fetch_all(&self.pool)
        .await?;
        let found = rows.first().map_or(0, |r| r.get::<i64, _>("found_rows"));
        let items: Vec<TeamPulledItem> = rows
            .iter()
            .map(|r| TeamPulledItem {
                item_id: TeamItemId(r.get("item_id")),
                item_kind: r.get("item_kind"),
                workspace_id: r
                    .get::<Option<uuid::Uuid>, _>("workspace_id")
                    .map(WorkspaceId),
                content: r.get("content"),
                revision: TeamRevision(r.get("revision")),
                author: r.get("author"),
                at: ts(r.get("at")),
            })
            .collect();
        let next = if found > items.len() as i64 {
            items
                .last()
                .map(|i| format!("{}:{}", i.revision.0, i.item_id))
        } else {
            None
        };
        tracing::info!(target: "ordin::team_server", team_id = %team, revision = current, items = items.len(), "team.pull");
        Ok(TeamPullPage {
            items,
            revision: TeamRevision(current),
            next,
        })
    }

    // ---- files (Internal Logic 8) ----

    fn file_path(&self, team: TeamId, sha256: &Sha256Hex) -> PathBuf {
        self.config
            .file_store
            .join(team.to_string())
            .join(&sha256.0)
    }

    /// `team_sync.put_file`.
    // spec: ordin-desktop/components/TeamServer#TSRV_FILE_HASH
    pub async fn put_file(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        sha256: &Sha256Hex,
        bytes: &[u8],
    ) -> Result<(), TeamServerError> {
        self.authorise(team, origin, TeamRole::Member).await?;
        if bytes.len() as u64 > self.config.max_file_bytes {
            return Err(TeamServerError::of("TSRV_FILE_TOO_LARGE"));
        }
        let digest: [u8; 32] = Sha256::digest(bytes).into();
        if Sha256Hex::from_digest(&digest) != *sha256 {
            return Err(TeamServerError::of("TSRV_FILE_HASH"));
        }
        let path = self.file_path(team, sha256);
        if let Some(dir) = path.parent() {
            tokio::fs::create_dir_all(dir)
                .await
                .map_err(|_| TeamServerError::store())?;
        }
        let part = path.with_extension("part");
        tokio::fs::write(&part, bytes)
            .await
            .map_err(|_| TeamServerError::store())?;
        tokio::fs::rename(&part, &path)
            .await
            .map_err(|_| TeamServerError::store())?;
        sqlx::query(
            "INSERT INTO team_core.files (team_id, sha256, bytes, stored_at) VALUES ($1, $2, $3, $4) \
             ON CONFLICT (team_id, sha256) DO NOTHING",
        )
        .bind(team.0)
        .bind(&sha256.0)
        .bind(i64::try_from(bytes.len()).unwrap_or(i64::MAX))
        .bind(Utc::now())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// `team_sync.get_file`: bytes only to members of that team.
    pub async fn get_file(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        sha256: &Sha256Hex,
    ) -> Result<Vec<u8>, TeamServerError> {
        self.authorise(team, origin, TeamRole::Reader).await?;
        let held: Option<i32> =
            sqlx::query_scalar("SELECT 1 FROM team_core.files WHERE team_id = $1 AND sha256 = $2")
                .bind(team.0)
                .bind(&sha256.0)
                .fetch_optional(&self.pool)
                .await?;
        let missing = || {
            let mut e = TeamServerError::of("TSRV_FILE_MISSING");
            e.sha256 = Some(sha256.0.clone());
            e
        };
        held.ok_or_else(missing)?;
        tokio::fs::read(self.file_path(team, sha256))
            .await
            .map_err(|_| missing())
    }

    // ---- moved workspaces (Internal Logic 9) ----

    /// `team_sync.workspaces`.
    pub async fn workspaces(
        &self,
        team: TeamId,
        origin: &CallOrigin,
    ) -> Result<Vec<TeamWorkspace>, TeamServerError> {
        self.authorise(team, origin, TeamRole::Reader).await?;
        let rows = sqlx::query(
            "SELECT workspace_id, name, carrier_state, moved_to FROM team_workspace.workspaces \
             WHERE team_id = $1 ORDER BY name, workspace_id",
        )
        .bind(team.0)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .iter()
            .map(|r| TeamWorkspace {
                workspace_id: WorkspaceId(r.get("workspace_id")),
                name: r.get("name"),
                carrier_state: r.get("carrier_state"),
                moved_to: r.get("moved_to"),
            })
            .collect())
    }

    /// `team_sync.mark_moved`; owner only. With no `to` the workspace is back: it takes changes again.
    // spec: ordin-desktop/components/TeamServer#TS-WR-6
    pub async fn mark_moved(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        workspace: WorkspaceId,
        to: Option<&str>,
    ) -> Result<(), TeamServerError> {
        self.authorise(team, origin, TeamRole::Owner).await?;
        let Some(to) = to else {
            sqlx::query(
                "UPDATE team_workspace.workspaces SET carrier_state = 'active', moved_to = NULL \
                 WHERE team_id = $1 AND workspace_id = $2",
            )
            .bind(team.0)
            .bind(workspace.0)
            .execute(&self.pool)
            .await?;
            tracing::info!(target: "ordin::team_server", team_id = %team, workspace_id = %workspace, "team.workspace_returned");
            return Ok(());
        };
        sqlx::query(
            "INSERT INTO team_workspace.workspaces (team_id, workspace_id, name, carrier_state, moved_to) \
             VALUES ($1, $2, '', 'moved', $3) \
             ON CONFLICT (team_id, workspace_id) DO UPDATE SET carrier_state = 'moved', moved_to = $3",
        )
        .bind(team.0)
        .bind(workspace.0)
        .bind(to)
        .execute(&self.pool)
        .await?;
        tracing::info!(target: "ordin::team_server", team_id = %team, workspace_id = %workspace, "team.workspace_moved");
        Ok(())
    }

    // ---- team memory search (Internal Logic 10) ----

    /// `team_memory.search`: full-text over the team's shared facts of one workspace.
    pub async fn memory_search(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        workspace: WorkspaceId,
        query: &str,
        limit: u32,
    ) -> Result<Vec<SharedFact>, TeamServerError> {
        self.authorise(team, origin, TeamRole::Reader).await?;
        self.require_function(TeamFunction::Memory).await?;
        if limit == 0 || limit > SEARCH_LIMIT || query.trim().is_empty() {
            return Err(TeamServerError::of("SVC_INPUT_INVALID"));
        }
        let rows = sqlx::query(
            "SELECT content, author, at, revision FROM team_memory.facts \
             WHERE team_id = $1 AND workspace_id = $2 AND content IS NOT NULL \
               AND search @@ plainto_tsquery('simple', $3) \
             ORDER BY ts_rank(search, plainto_tsquery('simple', $3)) DESC, revision DESC LIMIT $4",
        )
        .bind(team.0)
        .bind(workspace.0)
        .bind(query)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .iter()
            .map(|r| SharedFact {
                fact: r.get("content"),
                shared_by: r.get("author"),
                shared_at: ts(r.get("at")),
                revision: TeamRevision(r.get("revision")),
            })
            .collect())
    }

    // ---- retention (Internal Logic 11) ----

    /// Deletes replaced versions and activity older than the retention days, and files that neither a
    /// current item nor a kept version references; an item's current row is never deleted.
    // spec: ordin-desktop/components/TeamServer#ORDIN_TEAM_RETENTION_DAYS
    pub async fn retention(&self, now: DateTime<Utc>) -> Result<RetentionReport, TeamServerError> {
        let cutoff = now - ChronoDuration::days(i64::from(self.config.retention_days));
        let mut report = RetentionReport::default();
        for table in ["team_workspace.item_versions", "team_memory.fact_versions"] {
            report.versions += sqlx::query(sqlx::AssertSqlSafe(format!(
                "DELETE FROM {table} WHERE replaced_at < $1"
            )))
            .bind(cutoff)
            .execute(&self.pool)
            .await?
            .rows_affected();
        }
        // A function that keeps replaced rows of its own deletes them here too.
        let policies: Vec<Arc<dyn ConflictPolicy>> =
            lock(&self.policies).values().cloned().collect();
        let mut conn = self.pool.acquire().await?;
        for policy in policies {
            report.versions += policy
                .retain(&mut conn, cutoff)
                .await
                .map_err(|refusal| TeamServerError::of(refusal.code))?;
        }
        drop(conn);
        report.activity = sqlx::query("DELETE FROM team_core.activity WHERE at < $1")
            .bind(cutoff)
            .execute(&self.pool)
            .await?
            .rows_affected();
        // A file is uploaded before the change set that names it (Internal Logic 5), so one stored after
        // the cutoff is kept even when nothing names it yet.
        // spec: ordin-desktop/components/TeamServer#TS-RT-2
        let gone = sqlx::query(
            "DELETE FROM team_core.files f WHERE f.stored_at < $1 AND NOT EXISTS ( \
               SELECT 1 FROM team_workspace.items i WHERE i.team_id = f.team_id AND i.file_sha256 = f.sha256) \
             AND NOT EXISTS ( \
               SELECT 1 FROM team_workspace.item_versions v WHERE v.team_id = f.team_id AND v.file_sha256 = f.sha256) \
             RETURNING team_id, sha256",
        )
        .bind(cutoff)
        .fetch_all(&self.pool)
        .await?;
        for row in &gone {
            let team = TeamId(row.get("team_id"));
            let sha: String = row.get("sha256");
            let _ = tokio::fs::remove_file(self.file_path(team, &Sha256Hex(sha))).await;
        }
        report.files = gone.len() as u64;
        tracing::info!(target: "ordin::team_server", versions = report.versions, activity = report.activity, files = report.files, "team.retention");
        Ok(report)
    }

    /// The daily retention at 03:00 server time, until `shutdown`.
    pub async fn run_retention(self: Arc<Self>, shutdown: tokio_util::sync::CancellationToken) {
        loop {
            let now = chrono::Local::now();
            let today = now
                .date_naive()
                .and_hms_opt(3, 0, 0)
                .and_then(|t| t.and_local_timezone(chrono::Local).earliest());
            let next = match today {
                Some(t) if t > now => t,
                _ => (now.date_naive() + ChronoDuration::days(1))
                    .and_hms_opt(3, 0, 0)
                    .and_then(|t| t.and_local_timezone(chrono::Local).earliest())
                    .unwrap_or(now + ChronoDuration::days(1)),
            };
            let wait = (next - now)
                .to_std()
                .unwrap_or(std::time::Duration::from_secs(3_600));
            tokio::select! {
                _ = shutdown.cancelled() => return,
                _ = tokio::time::sleep(wait) => {}
            }
            if let Err(e) = self.retention(Utc::now()).await {
                tracing::warn!(target: "ordin::team_server", code = e.code, "team.retention_failed");
            }
        }
    }
}

/// The Team Server as the Remote API sees it (RAPI-TS-1 to RAPI-TS-3).
#[async_trait::async_trait]
impl TeamDirectory for TeamServer {
    async fn paired(
        &self,
        desktop_pairing_id: DesktopPairingId,
        pairing_id: DesktopPairingId,
        computer_name: &str,
    ) {
        // A pairing no invitation names joins no team; a lapsed one is logged and joins none.
        if let Err(error) =
            TeamServer::paired(self, desktop_pairing_id, pairing_id, Some(computer_name)).await
        {
            tracing::info!(target: "ordin::team_server", desktop_pairing_id = %desktop_pairing_id, code = error.code, "team.invitation_refused");
        }
    }

    async fn memberships(&self) -> Result<Vec<(DesktopPairingId, TeamId)>, RemoteApiError> {
        let rows: Vec<(uuid::Uuid, uuid::Uuid)> =
            sqlx::query_as("SELECT desktop_pairing_id, team_id FROM team_core.memberships")
                .fetch_all(&self.pool)
                .await
                .map_err(RemoteApiError::from)?;
        Ok(rows
            .into_iter()
            .map(|(p, t)| (DesktopPairingId(p), TeamId(t)))
            .collect())
    }

    async fn revisions_since(
        &self,
        team: TeamId,
        after: TeamRevision,
        limit: u32,
    ) -> Result<Vec<(TeamRevision, TeamFunction)>, RemoteApiError> {
        let rows: Vec<(i64, String)> = sqlx::query_as(
            "SELECT revision, function FROM team_core.activity \
             WHERE team_id = $1 AND revision > $2 ORDER BY revision LIMIT $3",
        )
        .bind(team.0)
        .bind(after.0)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(RemoteApiError::from)?;
        Ok(rows
            .into_iter()
            .filter_map(|(r, f)| Some((TeamRevision(r), function_of_str(&f)?)))
            .collect())
    }
}
