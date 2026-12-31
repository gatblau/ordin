//! The Register Service: the local tier's writes and reads (RegisterService.md *Internal Logic* 1 to
//! 9, 12 and 16).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ordin_approval::ApprovalService;
use ordin_journal::{Journal, MigrationStep, ModuleMigrations};
use ordin_server_connector::ServerConnector;
use ordin_types::domain::register::{
    check_relation, rules, CoreType, DraftState, Element, ExtraFieldDecl, LiveRelation, Provenance,
    RegisterRefusal, Relation, RelationEnd, SharedRevision, Tier, WAITS_FOR,
};
use ordin_types::time::Timestamp;
use ordin_types::{AgentInstanceId, ApprovalId, RegisterId, RegisterItemId, WorkspaceId};
use serde_json::{Map, Value};
use sqlx::{AssertSqlSafe, SqlitePool};
use tokio_util::sync::CancellationToken;

use crate::error::RegisterError;
use crate::file::Preview;
use crate::folder::SharedFolders;
use crate::folder_publish::settle_beside;
use crate::folder_reads::Readable;
use crate::model::{
    Choice, ConflictOut, ElementDetail, ElementInput, ElementOut, FieldChoice, HistoryAnswer,
    HistoryVersion, PlanningActor, RegisterAccess, RegisterRead, RegisterReadOf, RegisterStatus,
    RelationInput, RelationOut,
};
use crate::registers::{FirstRegisterName, Register};
use crate::shared::{is_shared, Waiting, DELETED};
use crate::store::{self, Columns, Event, ItemRow, Stored, Write};

pub(crate) const MIGRATIONS: &[MigrationStep] = &[
    (
        1,
        "create register tables",
        include_str!("sql/sqlite_v1.sql"),
    ),
    (
        2,
        "add application portfolio columns",
        include_str!("sql/sqlite_v2.sql"),
    ),
    (
        3,
        "add targets and patterns",
        include_str!("sql/sqlite_v3.sql"),
    ),
    (
        4,
        "keep several named registers",
        include_str!("sql/sqlite_v4.sql"),
    ),
    (5, "add principles", include_str!("sql/sqlite_v5.sql")),
    (
        6,
        "share a register through a repository",
        include_str!("sql/sqlite_v6.sql"),
    ),
    (
        7,
        "keep what another tool last said",
        include_str!("sql/sqlite_v7.sql"),
    ),
];
/// `register.draft_retention_days`.
pub(crate) const RETENTION_DAYS: i64 = 400;
/// `register_registers`: the server, the team, the last pulled revision and when.
type SettingsRow = (Option<String>, Option<String>, i64, Option<String>);
const LOG: &str = "ordin::register";

/// The clock every write reads; a test seam replaces it.
pub type Clock = Arc<dyn Fn() -> Timestamp + Send + Sync>;

pub(crate) struct Inner {
    pub pool: SqlitePool,
    pub journal: Journal,
    pub approvals: Arc<ApprovalService>,
    pub connector: Arc<ServerConnector>,
    pub clock: Mutex<Clock>,
    /// One writer at a time, so a transition reads the state it changes.
    pub write: tokio::sync::Mutex<()>,
    /// The declarations of each register, kept for the tool's argument check, which must not block.
    // spec: ordin-desktop/components/RegisterService#RGS-NR-9
    pub decls: Mutex<HashMap<RegisterId, Vec<ExtraFieldDecl>>>,
    /// One publish, pull or change of team at a time.
    pub team: tokio::sync::Mutex<()>,
    /// The agents' publishes that wait for their cards.
    pub waiting: Mutex<HashMap<ApprovalId, Waiting>>,
    /// The newest revision a team server's event named for each register; none before the first.
    pub newest: Mutex<HashMap<RegisterId, i64>>,
    /// The file last read for each register, until it is imported or too old.
    pub previews: Mutex<HashMap<RegisterId, Preview>>,
    /// The workspaces whose agents and Ordin may use the tool; the program says so at start.
    // spec: ordin-desktop/components/RegisterService#RGS-SW-4
    pub enabled: Mutex<HashSet<WorkspaceId>>,
    /// The registers the program keeps in step, with the changes of each that could not be sent.
    pub in_step: Mutex<HashMap<RegisterId, u32>>,
    /// The folders registers are shared through; the program gives them before `start`.
    pub folders: std::sync::OnceLock<Arc<dyn SharedFolders>>,
    /// Names the first register of a workspace; the program gives it.
    pub first_names: std::sync::OnceLock<Arc<dyn FirstRegisterName>>,
    /// One first register at a time, so that a workspace never gets two.
    pub first: tokio::sync::Mutex<()>,
    /// Set by `start`: folders that come later are not taken.
    pub started: std::sync::OnceLock<()>,
    /// The shared copy that was read last, ready to be read.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-14
    pub readable: tokio::sync::Mutex<Option<Readable>>,
}

/// The person's local architecture registers.
#[derive(Clone)]
pub struct RegisterService {
    pub(crate) inner: Arc<Inner>,
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl Inner {
    fn of(
        pool: SqlitePool,
        journal: Journal,
        approvals: Arc<ApprovalService>,
        connector: Arc<ServerConnector>,
        clock: Clock,
    ) -> Inner {
        Inner {
            pool,
            journal,
            approvals,
            connector,
            clock: Mutex::new(clock),
            write: tokio::sync::Mutex::new(()),
            decls: Mutex::new(HashMap::new()),
            team: tokio::sync::Mutex::new(()),
            waiting: Mutex::new(HashMap::new()),
            newest: Mutex::new(HashMap::new()),
            previews: Mutex::new(HashMap::new()),
            enabled: Mutex::new(HashSet::new()),
            in_step: Mutex::new(HashMap::new()),
            folders: std::sync::OnceLock::new(),
            first_names: std::sync::OnceLock::new(),
            first: tokio::sync::Mutex::new(()),
            started: std::sync::OnceLock::new(),
            readable: tokio::sync::Mutex::new(None),
        }
    }

    /// The same service over another database, to read a register from.
    pub(crate) fn over(pool: SqlitePool, like: &Inner) -> Inner {
        let clock = lock(&like.clock).clone();
        Inner::of(
            pool,
            like.journal.clone(),
            like.approvals.clone(),
            like.connector.clone(),
            clock,
        )
    }

    pub(crate) fn now(&self) -> Timestamp {
        let clock = lock(&self.clock).clone();
        clock()
    }
}

impl RegisterService {
    /// Module `register`, SQLite only.
    // spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-1
    pub fn migrations() -> ModuleMigrations {
        ModuleMigrations {
            module: "register",
            sqlite: MIGRATIONS,
            postgres: &[],
        }
    }

    pub fn new(
        journal: Journal,
        approvals: Arc<ApprovalService>,
        connector: Arc<ServerConnector>,
    ) -> Result<RegisterService, RegisterError> {
        let pool = journal
            .datastore()
            .sqlite()
            .ok_or(RegisterError::Store)?
            .clone();
        let clock: Clock = Arc::new(Timestamp::now);
        Ok(RegisterService {
            inner: Arc::new(Inner::of(pool, journal, approvals, connector, clock)),
        })
    }

    /// Whether Ordin and the agents of a workspace may use the tool. A workspace never named is off.
    // spec: ordin-desktop/components/RegisterService#RGS-SW-4
    pub fn enabled_in(&self, workspace_id: WorkspaceId) -> bool {
        lock(&self.inner.enabled).contains(&workspace_id)
    }

    /// Switches the tool on or off in one workspace. Off is so at once, and then the publish cards that wait
    /// and were asked for from there are withdrawn; nothing else that is stored changes. When a withdrawal
    /// fails the tool is off all the same, and the first failure is returned.
    // spec: ordin-desktop/components/RegisterService#RGS-SW-4
    // spec: ordin-desktop/components/RegisterService#RGS-SW-6
    // spec: ordin-desktop/components/RegisterService#RGS-SW-3
    pub async fn set_enabled_in(
        &self,
        workspace_id: WorkspaceId,
        on: bool,
    ) -> Result<(), RegisterError> {
        let changed = {
            let mut enabled = lock(&self.inner.enabled);
            if on {
                enabled.insert(workspace_id)
            } else {
                enabled.remove(&workspace_id)
            }
        };
        if !changed {
            return Ok(());
        }
        let outcome = if on {
            Ok(())
        } else {
            self.withdraw_cards_of(workspace_id).await
        };
        tracing::info!(target: LOG, workspace_id = %workspace_id, on, "register.enabled_set");
        outcome
    }

    /// Test seam: the clock every write and "today" reads.
    #[doc(hidden)]
    pub fn set_clock(&self, clock: Clock) {
        *lock(&self.inner.clock) = clock;
    }

    /// Internal Logic 1: reads the declarations, logs the counts and runs retention daily until
    /// `cancel`.
    pub async fn start(&self, cancel: CancellationToken) -> Result<(), RegisterError> {
        let _ = self.inner.started.set(());
        self.drop_shown().await?;
        for id in self.ids().await? {
            self.one(id).refresh_decls().await?;
        }
        self.take_back_withdrawn().await?;
        self.listen_for_decisions().await?;
        self.tell_places().await;
        settle_beside(self, cancel.clone());
        let (elements, relations, changes): (i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM register_items WHERE register_id IN (SELECT id FROM register_registers) AND item_kind = 'element' AND state != 'removed'), \
             (SELECT count(*) FROM register_items WHERE register_id IN (SELECT id FROM register_registers) AND item_kind = 'relation' AND state != 'removed'), \
             (SELECT count(*) FROM register_items WHERE register_id IN (SELECT id FROM register_registers) AND state IN ('new','edited','deleted'))",
        )
        .fetch_one(&self.inner.pool)
        .await?;
        tracing::info!(target: LOG, elements, relations, changes, "register_started");
        let service = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = cancel.cancelled() => break,
                    _ = tokio::time::sleep(Duration::from_secs(86_400)) => {
                        if let Err(error) = service.prune().await {
                            tracing::warn!(target: LOG, code = error.code(), "register.prune_failed");
                        }
                    }
                }
            }
        });
        Ok(())
    }

    /// The declarations of each register, and an empty list when there is no register.
    // spec: ordin-desktop/components/RegisterService#RGS-NR-9
    pub(crate) fn cached_decls(&self) -> Vec<Vec<ExtraFieldDecl>> {
        let decls = lock(&self.inner.decls);
        if decls.is_empty() {
            return vec![Vec::new()];
        }
        decls.values().cloned().collect()
    }

    // ---- permissions ----

    /// `register.set_access`: one agent's level in one workspace; `None` removes it.
    pub async fn set_access(
        &self,
        workspace_id: WorkspaceId,
        agent: AgentInstanceId,
        level: Option<RegisterAccess>,
    ) -> Result<(), RegisterError> {
        match level.and_then(RegisterAccess::stored) {
            Some(stored) => {
                sqlx::query(
                    "INSERT INTO register_access (workspace_id, agent_instance_id, level) VALUES (?,?,?) \
                     ON CONFLICT(workspace_id, agent_instance_id) DO UPDATE SET level = excluded.level",
                )
                .bind(workspace_id.to_string())
                .bind(agent.to_string())
                .bind(stored)
                .execute(&self.inner.pool)
                .await?;
            }
            None => {
                sqlx::query(
                    "DELETE FROM register_access WHERE workspace_id = ? AND agent_instance_id = ?",
                )
                .bind(workspace_id.to_string())
                .bind(agent.to_string())
                .execute(&self.inner.pool)
                .await?;
            }
        }
        Ok(())
    }

    /// `register.access`: one agent's level in one workspace.
    // spec: ordin-desktop/components/ServiceApi#SVC-RG-2
    pub async fn access(
        &self,
        workspace_id: WorkspaceId,
        agent: AgentInstanceId,
    ) -> Result<RegisterAccess, RegisterError> {
        let level: Option<(String,)> = sqlx::query_as(
            "SELECT level FROM register_access WHERE workspace_id = ? AND agent_instance_id = ?",
        )
        .bind(workspace_id.to_string())
        .bind(agent.to_string())
        .fetch_optional(&self.inner.pool)
        .await?;
        Ok(level.map_or(RegisterAccess::None, |(l,)| RegisterAccess::from_stored(&l)))
    }

    // ---- retention ----

    /// Internal Logic 16.
    pub async fn prune(&self) -> Result<(), RegisterError> {
        let cutoff =
            Timestamp(self.inner.now().0 - chrono::Duration::days(RETENTION_DAYS)).to_wire();
        let _writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        sqlx::query(
            "DELETE FROM register_versions WHERE recorded_to IS NOT NULL AND recorded_to < ? AND EXISTS \
             (SELECT 1 FROM register_items i WHERE i.register_id = register_versions.register_id AND i.id = register_versions.item_id \
             AND i.state = 'clean' AND i.version > register_versions.version)",
        )
        .bind(&cutoff)
        .execute(&mut *tx)
        .await?;
        // An item that came from another tool is kept with its newest version, so that the next import
        // knows it was deleted here.
        // spec: ordin-desktop/components/RegisterService#RGS-CI-6
        let linked = "EXISTS (SELECT 1 FROM register_links l WHERE l.register_id = i.register_id AND l.item_id = i.id)";
        sqlx::query(AssertSqlSafe(format!(
            "DELETE FROM register_versions WHERE recorded_to IS NOT NULL AND EXISTS \
             (SELECT 1 FROM register_items i WHERE i.register_id = register_versions.register_id AND i.id = register_versions.item_id \
             AND i.state = 'removed' AND i.updated_at < ? AND i.version > register_versions.version AND {linked})"
        )))
        .bind(&cutoff)
        .execute(&mut *tx)
        .await?;
        let removed: Vec<(String, String)> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT register_id, id FROM register_items i WHERE state = 'removed' AND updated_at < ? AND NOT {linked}"
        )))
        .bind(&cutoff)
        .fetch_all(&mut *tx)
        .await?;
        for (register, id) in removed {
            for sql in [
                "DELETE FROM register_versions WHERE register_id = ? AND item_id = ?",
                "DELETE FROM register_conflicts WHERE register_id = ? AND item_id = ?",
                "DELETE FROM register_proposed_deletions WHERE register_id = ? AND item_id = ?",
                "DELETE FROM register_items WHERE register_id = ?1 AND id = ?2 AND NOT EXISTS \
                 (SELECT 1 FROM register_items r WHERE r.register_id = ?1 AND (r.rel_from = ?2 OR r.rel_to = ?2))",
            ] {
                sqlx::query(sql)
                    .bind(&register)
                    .bind(&id)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        crate::planning::prune(&mut tx, &cutoff).await?;
        tx.commit().await?;
        Ok(())
    }
}

impl Register {
    pub(crate) async fn refresh_decls(&self) -> Result<(), RegisterError> {
        let decls = self.declarations().await?;
        lock(&self.inner.decls).insert(self.id, decls);
        Ok(())
    }

    /// Records a Journal event of this register.
    pub(crate) async fn event(&self, kind: &str, mut data: Value) {
        if let Value::Object(data) = &mut data {
            data.insert("register_id".into(), serde_json::json!(self.id));
        }
        if let Err(error) = self.inner.journal.append_event(kind, data).await {
            tracing::warn!(target: LOG, kind, error = %error, "register.event_failed");
        }
    }

    // ---- reads ----

    pub(crate) fn element_out(
        &self,
        row: &ItemRow,
        links: Vec<ordin_types::domain::register::ExternalLink>,
    ) -> Result<ElementOut, RegisterError> {
        let mut element: Element = serde_json::from_str(&row.body)?;
        element.provenance = row.provenance();
        element.external_links = links;
        Ok(ElementOut {
            element,
            meta: row.meta(),
            tier: Tier::Local,
            revision: None,
        })
    }

    pub(crate) fn relation_out(&self, row: &ItemRow) -> Result<RelationOut, RegisterError> {
        let mut relation: Relation = serde_json::from_str(&row.body)?;
        relation.provenance = row.provenance();
        Ok(RelationOut {
            relation,
            meta: row.meta(),
            tier: Tier::Local,
            revision: None,
            conflict: None,
        })
    }

    /// The other side of an item in conflict, with the fields that differ.
    async fn conflict_out(&self, row: &ItemRow) -> Result<Option<ConflictOut>, RegisterError> {
        let found: Option<(String, Option<i64>)> = sqlx::query_as(
            "SELECT theirs, theirs_revision FROM register_conflicts WHERE register_id = ? AND item_id = ?",
        )
        .bind(self.id.to_string())
        .bind(row.id.to_string())
        .fetch_optional(&self.inner.pool)
        .await?;
        found
            .map(|(theirs, revision)| {
                let theirs: Value = serde_json::from_str(&theirs)?;
                let fields = conflict_fields(&serde_json::from_str(&row.body)?, &theirs);
                Ok(ConflictOut {
                    theirs,
                    theirs_revision: revision.map(SharedRevision),
                    fields,
                })
            })
            .transpose()
    }

    pub(crate) async fn links(
        &self,
        id: RegisterItemId,
    ) -> Result<Vec<ordin_types::domain::register::ExternalLink>, RegisterError> {
        let rows: Vec<(String, String, String, Option<String>, String)> = sqlx::query_as(
            "SELECT connector, scope, external_id, external_revision, exchanged_at FROM register_links WHERE register_id = ? AND item_id = ? ORDER BY connector, scope",
        )
        .bind(self.id.to_string())
        .bind(id.to_string())
        .fetch_all(&self.inner.pool)
        .await?;
        rows.into_iter()
            .map(
                |(connector, scope, external_id, external_revision, exchanged_at)| {
                    Ok(ordin_types::domain::register::ExternalLink {
                        connector: ordin_types::domain::register::ConnectorName::try_from(
                            connector,
                        )
                        .map_err(|_| RegisterError::Store)?,
                        scope,
                        external_id,
                        external_revision,
                        exchanged_at: serde_json::from_value(Value::String(exchanged_at))?,
                    })
                },
            )
            .collect()
    }

    pub(crate) async fn live_row(&self, id: RegisterItemId) -> Result<ItemRow, RegisterError> {
        let mut conn = self.inner.pool.acquire().await?;
        match store::load(&mut conn, self.id, id).await? {
            Some(row) if row.state != Stored::Removed => Ok(row),
            _ => Err(RegisterError::NotFound),
        }
    }

    pub async fn get(
        &self,
        tier: Tier,
        id: RegisterItemId,
    ) -> Result<ElementDetail, RegisterError> {
        if is_shared(tier) {
            return match self.read_shared(RegisterRead::Get { id }).await?.answer {
                RegisterReadOf::Get(detail) => Ok(*detail),
                _ => Err(RegisterError::Store),
            };
        }
        let row = self.live_row(id).await?;
        if row.item_kind != "element" {
            return Err(RegisterError::NotFound);
        }
        let element = self.element_out(&row, self.links(id).await?)?;
        let relations = store::load_many(
            &self.inner.pool,
            self.id,
            "item_kind = 'relation' AND state NOT IN ('deleted','removed') AND (rel_from = ? OR rel_to = ?) ORDER BY id",
            &[id.to_string(), id.to_string()],
        )
        .await?;
        let mut found = Vec::with_capacity(relations.len());
        for relation in &relations {
            let mut out = self.relation_out(relation)?;
            out.conflict = self.conflict_out(relation).await?;
            found.push(out);
        }
        Ok(ElementDetail {
            element,
            relations: found,
            conflict: self.conflict_out(&row).await?,
            sources: self.sources(&row).await?,
        })
    }

    /// Internal Logic 9: the versions whose recorded interval overlaps `from` to `to`.
    pub async fn history(
        &self,
        tier: Tier,
        id: RegisterItemId,
        from: Option<chrono::NaiveDate>,
        to: Option<chrono::NaiveDate>,
    ) -> Result<HistoryAnswer, RegisterError> {
        if is_shared(tier) {
            return match self
                .read_shared(RegisterRead::History { id, from, to })
                .await?
                .answer
            {
                RegisterReadOf::History(answer) => Ok(answer),
                _ => Err(RegisterError::Store),
            };
        }
        let sql = match self.live_planning(id).await? {
            Some(_) => {
                "SELECT version, body, recorded_at, recorded_to FROM register_planning_versions WHERE register_id = ?1 AND record_id = ?2 \
             AND (?3 IS NULL OR recorded_to IS NULL OR recorded_to > ?3) AND (?4 IS NULL OR recorded_at <= ?4) ORDER BY recorded_at, version"
            }
            None => {
                self.live_row(id).await?;
                "SELECT version, body, recorded_at, recorded_to FROM register_versions WHERE register_id = ?1 AND item_id = ?2 \
             AND (?3 IS NULL OR recorded_to IS NULL OR recorded_to > ?3) AND (?4 IS NULL OR recorded_at <= ?4) ORDER BY recorded_at, version"
            }
        };
        let lower =
            from.map(|d| Timestamp(d.and_hms_opt(0, 0, 0).unwrap_or_default().and_utc()).to_wire());
        let upper = to.map(|d| Timestamp(crate::model::end_of(d)).to_wire());
        let rows: Vec<(i64, String, String, Option<String>)> = sqlx::query_as(sql)
            .bind(self.id.to_string())
            .bind(id.to_string())
            .bind(lower)
            .bind(upper)
            .fetch_all(&self.inner.pool)
            .await?;
        let versions = rows
            .into_iter()
            .map(|(version, body, at, to)| {
                Ok(HistoryVersion {
                    version: u32::try_from(version).unwrap_or(u32::MAX),
                    body: serde_json::from_str(&body)?,
                    recorded_at: serde_json::from_value(Value::String(at))?,
                    recorded_to: to
                        .map(|t| serde_json::from_value(Value::String(t)))
                        .transpose()?,
                })
            })
            .collect::<Result<_, RegisterError>>()?;
        Ok(HistoryAnswer { tier, id, versions })
    }

    pub async fn status(&self) -> Result<RegisterStatus, RegisterError> {
        let (changes, conflicts): (i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM register_items WHERE register_id = ?1 AND state IN ('new','edited','deleted')) \
             + (SELECT count(*) FROM register_planning WHERE register_id = ?1 AND state IN ('new','edited','deleted')), \
             (SELECT count(*) FROM register_items WHERE register_id = ?1 AND state = 'conflicting') \
             + (SELECT count(*) FROM register_planning WHERE register_id = ?1 AND state = 'conflicting')",
        )
        .bind(self.id.to_string())
        .fetch_one(&self.inner.pool)
        .await?;
        let settings: Option<SettingsRow> =
            sqlx::query_as("SELECT backend_id, team_id, last_pull_revision, last_pull_at FROM register_registers WHERE id = ?")
                .bind(self.id.to_string())
                .fetch_optional(&self.inner.pool)
                .await?;
        // Both are empty when the register is connected to nothing.
        let (backend, team, revision, at) = settings.unwrap_or_default();
        let team = backend.zip(team).and_then(|(backend, team)| {
            let team = ordin_types::TeamId::parse(&team).ok()?;
            Some((backend, team))
        });
        let shared_revision = (revision >= 1).then_some(SharedRevision(revision));
        let last_pull: Option<Timestamp> = at
            .map(|a| serde_json::from_value(Value::String(a)))
            .transpose()?;
        let shared = self.shared_place(last_pull).await?;
        let newest = lock(&self.inner.newest).get(&self.id).copied().unwrap_or(0);
        let pulled = shared_revision.map_or(0, |r| r.0);
        Ok(RegisterStatus {
            newer_revision: (team.is_some() && newest > pulled).then_some(SharedRevision(newest)),
            changes: u32::try_from(changes).unwrap_or(u32::MAX),
            conflicts: u32::try_from(conflicts).unwrap_or(u32::MAX),
            team,
            shared_revision,
            last_pull,
            shared,
        })
    }

    pub async fn declarations(&self) -> Result<Vec<ExtraFieldDecl>, RegisterError> {
        let rows = store::load_many(
            &self.inner.pool,
            self.id,
            "item_kind = 'field_decl' AND state NOT IN ('deleted','removed') ORDER BY id",
            &[],
        )
        .await?;
        rows.iter()
            .map(|r| serde_json::from_str(&r.body).map_err(RegisterError::from))
            .collect()
    }

    // ---- local draft writes ----

    /// Internal Logic 5.
    // spec: ordin-desktop/components/RegisterService#RGS_UNKNOWN_FIELD
    pub async fn upsert_element(
        &self,
        e: ElementInput,
        base: Option<u32>,
        by: Provenance,
    ) -> Result<ElementOut, RegisterError> {
        self.put_element(e, base, by, Sent::Whole).await
    }

    /// Writes an agent's element: of one that exists, only the fields sent change.
    // spec: ordin-desktop/components/RegisterService#RGS-PU-1
    pub(crate) async fn change_element(
        &self,
        e: ElementInput,
        base: Option<u32>,
    ) -> Result<ElementOut, RegisterError> {
        self.put_element(e, base, Provenance::Local, Sent::Changes)
            .await
    }

    async fn put_element(
        &self,
        e: ElementInput,
        base: Option<u32>,
        by: Provenance,
        sent: Sent,
    ) -> Result<ElementOut, RegisterError> {
        let _writer = self.inner.write.lock().await;
        let decls = self.declarations().await?;
        let mut tx = store::begin(&self.inner.pool).await?;
        let previous = match e.id {
            Some(id) => store::load(&mut tx, self.id, id)
                .await?
                .filter(|row| row.state != Stored::Removed),
            None => None,
        };
        if let Some(row) = &previous {
            if row.item_kind != "element" {
                return Err(RegisterError::NotFound);
            }
        }
        if let (Some(base), Some(row)) = (base, &previous) {
            if i64::from(base) != row.version {
                return Err(RegisterError::VersionStale);
            }
        }
        let id = e.id.unwrap_or_default();
        // spec: ordin-desktop/components/RegisterService#RGS-PU-4
        let parent_kept =
            sent == Sent::Changes && previous.is_some() && !e.fields.contains_key("parent");
        let fields = sent.fields(e.fields, previous.as_ref())?;
        if let Some(row) = &previous {
            if row.core_type.as_deref() != Some(rules::core_type_of(&fields)?.as_str()) {
                return Err(RegisterError::CoreFieldNotForType {
                    at: "core_type".into(),
                });
            }
        }
        let element = rules::element(id, &fields, &decls, by.clone())?;
        if !parent_kept {
            self.check_parent(&mut tx, &element).await?;
        }
        let state = store::transition(
            previous.as_ref().map(|r| r.state),
            if previous.is_some() {
                Event::LocalEdit
            } else {
                Event::LocalCreate
            },
        )?;
        let row = self
            .write_element(
                &mut tx,
                previous.as_ref(),
                &element,
                state,
                previous.as_ref().and_then(|r| r.base_revision),
                &by,
            )
            .await?;
        tx.commit().await?;
        self.withdraw_cards().await?;
        tracing::info!(
            register.action = "upsert",
            register.tier = "local",
            register.items = 1,
            "register.written"
        );
        self.event(
            "register_changed",
            serde_json::json!({ "id": id, "state": state.as_str() }),
        )
        .await;
        self.element_out(&row, self.links(id).await?)
    }

    pub(crate) async fn write_element(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        previous: Option<&ItemRow>,
        element: &Element,
        state: Stored,
        base_revision: Option<i64>,
        by: &Provenance,
    ) -> Result<ItemRow, RegisterError> {
        let mut stored = element.clone();
        stored.external_links = Vec::new();
        stored.provenance = by.clone();
        let body = serde_json::to_string(&stored)?;
        let provenance = by.stored();
        let version = store::write(
            tx,
            previous,
            Write {
                register: self.id,
                id: element.id,
                item_kind: "element",
                columns: columns(element),
                body: &body,
                state,
                base_revision,
                provenance: &provenance,
            },
            self.now(),
        )
        .await?;
        Ok(ItemRow {
            id: element.id,
            item_kind: "element".into(),
            core_type: Some(element.core_type.as_str().into()),
            rel_kind: None,
            rel_from: None,
            rel_to: None,
            body,
            state,
            base_revision,
            version,
            provenance,
        })
    }

    async fn check_parent(
        &self,
        conn: &mut sqlx::SqliteConnection,
        element: &Element,
    ) -> Result<(), RegisterError> {
        let Some(parent) = element.parent else {
            return Ok(());
        };
        let live: Vec<(String, Option<String>)> = sqlx::query_as(
            "SELECT id, json_extract(body, '$.parent') FROM register_items \
             WHERE register_id = ? AND item_kind = 'element' AND core_type = ? AND state NOT IN ('deleted','removed')",
        )
        .bind(self.id.to_string())
        .bind(element.core_type.as_str())
        .fetch_all(conn)
        .await?;
        let id = |raw: &str| RegisterItemId::parse(raw).map_err(|_| RegisterError::Store);
        let parents = live
            .iter()
            .map(|(own, parent)| Ok((id(own)?, parent.as_deref().map(id).transpose()?)))
            .collect::<Result<_, RegisterError>>()?;
        Ok(rules::parent(
            element.id,
            element.core_type,
            Some(parent),
            &parents,
        )?)
    }

    /// Internal Logic 6.
    // spec: ordin-desktop/components/RegisterService#RGS_RELATION_NOT_ALLOWED
    pub async fn upsert_relation(
        &self,
        r: RelationInput,
        base: Option<u32>,
        by: Provenance,
    ) -> Result<RelationOut, RegisterError> {
        self.put_relation(r, base, by, Sent::Whole).await
    }

    /// Writes an agent's relation: of one that exists, only the fields sent change.
    // spec: ordin-desktop/components/RegisterService#RGS-PU-1
    pub(crate) async fn change_relation(
        &self,
        r: RelationInput,
        base: Option<u32>,
    ) -> Result<RelationOut, RegisterError> {
        self.put_relation(r, base, Provenance::Local, Sent::Changes)
            .await
    }

    async fn put_relation(
        &self,
        r: RelationInput,
        base: Option<u32>,
        by: Provenance,
        sent: Sent,
    ) -> Result<RelationOut, RegisterError> {
        let _writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        let previous = match r.id {
            Some(id) => store::load(&mut tx, self.id, id)
                .await?
                .filter(|row| row.state != Stored::Removed),
            None => None,
        };
        if let Some(row) = &previous {
            if row.item_kind != "relation" {
                return Err(RegisterError::NotFound);
            }
        }
        if let (Some(base), Some(row)) = (base, &previous) {
            if i64::from(base) != row.version {
                return Err(RegisterError::VersionStale);
            }
        }
        let id = r.id.unwrap_or_default();
        let fields = sent.fields(r.fields, previous.as_ref())?;
        let relation = rules::relation(id, &fields, by.clone())?;
        self.check_relation_ends(&mut tx, &relation).await?;
        let state = store::transition(
            previous.as_ref().map(|r| r.state),
            if previous.is_some() {
                Event::LocalEdit
            } else {
                Event::LocalCreate
            },
        )?;
        let row = self
            .write_relation(
                &mut tx,
                previous.as_ref(),
                &relation,
                state,
                previous.as_ref().and_then(|r| r.base_revision),
                &by,
            )
            .await?;
        tx.commit().await?;
        self.withdraw_cards().await?;
        self.event(
            "register_changed",
            serde_json::json!({ "id": id, "state": state.as_str() }),
        )
        .await;
        self.relation_out(&row)
    }

    pub(crate) async fn check_relation_ends(
        &self,
        conn: &mut sqlx::SqliteConnection,
        relation: &Relation,
    ) -> Result<(), RegisterError> {
        let mut types = Vec::with_capacity(2);
        for end in [relation.from, relation.to] {
            let row = store::load(conn, self.id, end)
                .await?
                .filter(|r| r.state.live());
            let Some(row) = row else {
                return Err(RegisterError::NotFound);
            };
            if row.item_kind != "element" {
                return Err(RegisterError::RelationNotAllowed);
            }
            let core_type: CoreType =
                serde_json::from_value(Value::String(row.core_type.unwrap_or_default()))
                    .map_err(|_| RegisterError::Store)?;
            types.push(core_type);
        }
        let live = store::load_many(
            &mut *conn,
            self.id,
            "item_kind = 'relation' AND state NOT IN ('deleted','removed') AND rel_kind = ? AND rel_from = ? AND id != ?",
            &[relation.kind.0.clone(), relation.from.to_string(), relation.id.to_string()],
        )
        .await?;
        let live: Vec<(String, String)> = live
            .into_iter()
            .map(|row| {
                (
                    row.rel_from.unwrap_or_default(),
                    row.rel_to.unwrap_or_default(),
                )
            })
            .collect();
        let from = relation.from.to_string();
        let to = relation.to.to_string();
        check_relation(
            &relation.kind.0,
            RelationEnd {
                id: from.as_str(),
                core_type: types[0],
            },
            RelationEnd {
                id: to.as_str(),
                core_type: types[1],
            },
            live.iter().map(|(f, t)| LiveRelation {
                kind: relation.kind.0.as_str(),
                from: f.as_str(),
                to: t.as_str(),
            }),
        )
        .map_err(RegisterRefusal::from)?;
        if relation.kind.0 != WAITS_FOR {
            return Ok(());
        }
        let others: Vec<(String, String)> = sqlx::query_as(
            "SELECT rel_from, rel_to FROM register_items WHERE register_id = ? AND item_kind = 'relation' \
             AND state NOT IN ('deleted','removed') AND rel_kind = ? AND id != ?",
        )
        .bind(self.id.to_string())
        .bind(WAITS_FOR)
        .bind(relation.id.to_string())
        .fetch_all(conn)
        .await?;
        let id = |raw: &str| RegisterItemId::parse(raw).map_err(|_| RegisterError::Store);
        let mut waits: HashMap<RegisterItemId, Vec<RegisterItemId>> = HashMap::new();
        for (from, to) in others {
            waits.entry(id(&from)?).or_default().push(id(&to)?);
        }
        let waited_for = |id| waits.get(&id).cloned().unwrap_or_default();
        Ok(rules::waits(relation.from, relation.to, waited_for)?)
    }

    pub(crate) async fn write_relation(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        previous: Option<&ItemRow>,
        relation: &Relation,
        state: Stored,
        base_revision: Option<i64>,
        by: &Provenance,
    ) -> Result<ItemRow, RegisterError> {
        let mut stored = relation.clone();
        stored.provenance = by.clone();
        let body = serde_json::to_string(&stored)?;
        let provenance = by.stored();
        let columns = relation_columns(relation);
        let version = store::write(
            tx,
            previous,
            Write {
                register: self.id,
                id: relation.id,
                item_kind: "relation",
                columns: columns.clone(),
                body: &body,
                state,
                base_revision,
                provenance: &provenance,
            },
            self.now(),
        )
        .await?;
        Ok(ItemRow {
            id: relation.id,
            item_kind: "relation".into(),
            core_type: None,
            rel_kind: columns.rel_kind,
            rel_from: columns.rel_from,
            rel_to: columns.rel_to,
            body,
            state,
            base_revision,
            version,
            provenance,
        })
    }

    /// Internal Logic 7.
    pub async fn delete(&self, id: RegisterItemId) -> Result<(), RegisterError> {
        self.delete_by(id, PlanningActor::Person).await
    }

    /// [`Register::delete`] for the person or for an agent, who may not delete everything a
    /// person may.
    // spec: ordin-desktop/components/RegisterService#RGS-TP-6
    pub(crate) async fn delete_by(
        &self,
        id: RegisterItemId,
        by: PlanningActor,
    ) -> Result<(), RegisterError> {
        let _writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        let state = match self.delete_planning_in(&mut tx, id, by).await? {
            Some(state) => state,
            None => self.delete_in(&mut tx, id).await?,
        };
        tx.commit().await?;
        self.withdraw_cards().await?;
        self.event(
            "register_changed",
            serde_json::json!({ "id": id, "state": state.as_str() }),
        )
        .await;
        Ok(())
    }

    pub(crate) async fn delete_in(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        id: RegisterItemId,
    ) -> Result<Stored, RegisterError> {
        let row = store::load(tx, self.id, id)
            .await?
            .filter(|r| r.state != Stored::Removed)
            .ok_or(RegisterError::NotFound)?;
        let state = store::transition(Some(row.state), Event::LocalDelete)?;
        let now = self.now();
        store::set_state(tx, self.id, id, state, now).await?;
        if row.item_kind == "element" {
            let touching = store::load_many(
                &mut **tx,
                self.id,
                "item_kind = 'relation' AND state IN ('new','clean','edited') AND (rel_from = ? OR rel_to = ?)",
                &[id.to_string(), id.to_string()],
            )
            .await?;
            for relation in touching {
                let to = store::transition(Some(relation.state), Event::LocalDelete)?;
                store::set_state(tx, self.id, relation.id, to, now).await?;
            }
        }
        Ok(state)
    }

    /// Declares (or redeclares) one extra field; a field declaration is a register item.
    pub async fn declare_field(&self, decl: ExtraFieldDecl) -> Result<(), RegisterError> {
        rules::declaration(&decl)?;
        let _writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        let row = self.declaration_row(&mut tx, &decl).await?;
        let previous = row.as_ref().filter(|r| r.state != Stored::Removed);
        let id = row.as_ref().map_or_else(
            || rules::declaration_id(decl.core_type.as_str(), &decl.key.0),
            |r| r.id,
        );
        // spec: ordin-desktop/components/RegisterService#RGS-IO-6
        // spec: ordin-desktop/components/RegisterService#RGS_FIELD_IN_USE
        if self.misfits(&mut tx, &decl).await? {
            return Err(RegisterError::FieldInUse);
        }
        let mut base_revision = previous.and_then(|r| r.base_revision);
        let state = match previous {
            // A declaration in conflict is resolved by declaring the field again.
            Some(r) if r.state == Stored::Draft(DraftState::Conflicting) => {
                let theirs: Option<Option<i64>> = sqlx::query_scalar(
                    "SELECT theirs_revision FROM register_conflicts WHERE register_id = ? AND item_id = ?",
                )
                .bind(self.id.to_string())
                .bind(id.to_string())
                .fetch_optional(&mut *tx)
                .await?;
                base_revision = theirs.flatten().or(base_revision);
                store::clear_conflict(&mut tx, self.id, id).await?;
                store::transition(Some(r.state), Event::Resolve)?
            }
            Some(r) => store::transition(Some(r.state), Event::LocalEdit)?,
            None => store::transition(None, Event::LocalCreate)?,
        };
        let body = serde_json::to_string(&decl)?;
        store::write(
            &mut tx,
            row.as_ref(),
            Write {
                register: self.id,
                id,
                item_kind: "field_decl",
                columns: Columns::default(),
                body: &body,
                state,
                base_revision,
                provenance: "local",
            },
            self.now(),
        )
        .await?;
        tx.commit().await?;
        drop(_writer);
        self.withdraw_cards().await?;
        self.refresh_decls().await?;
        self.event(
            "register_changed",
            serde_json::json!({ "id": id, "state": state.as_str() }),
        )
        .await;
        Ok(())
    }

    /// Internal Logic 12.
    pub async fn resolve(
        &self,
        id: RegisterItemId,
        choices: Vec<FieldChoice>,
    ) -> Result<ElementOut, RegisterError> {
        let _writer = self.inner.write.lock().await;
        let decls = self.declarations().await?;
        let mut tx = store::begin(&self.inner.pool).await?;
        let row = store::load(&mut tx, self.id, id)
            .await?
            .filter(|r| r.state != Stored::Removed)
            .ok_or(RegisterError::NotFound)?;
        // A relation in conflict is resolved in the same way, and the element it starts from is the answer. A
        // field declaration is resolved by declaring the field again.
        // spec: ordin-desktop/components/RegisterService#RGS-WR-7
        if row.item_kind == "field_decl" {
            return Err(RegisterError::NotFound);
        }
        let mut state = store::transition(Some(row.state), Event::Resolve)?;
        let conflict: Option<(String, Option<i64>)> = sqlx::query_as(
            "SELECT theirs, theirs_revision FROM register_conflicts WHERE register_id = ? AND item_id = ?",
        )
        .bind(self.id.to_string())
        .bind(id.to_string())
        .fetch_optional(&mut *tx)
        .await?;
        let (theirs, theirs_revision) = conflict.ok_or(RegisterError::Store)?;
        let mine: Map<String, Value> = serde_json::from_str(&row.body)?;
        let theirs: Value = serde_json::from_str(&theirs)?;
        let base = theirs_revision.or(row.base_revision);
        let merged = merge(&mine, &theirs, &choices)?;
        if merged.is_none() {
            state = Stored::Removed;
        }
        let merged = merged.unwrap_or_default();
        let by = row.provenance();
        if state == Stored::Removed {
            store::settle(&mut tx, self.id, id, state, base, self.now()).await?;
        } else if row.item_kind == "element" {
            let element = rules::element(id, &merged, &decls, by.clone())?;
            self.check_parent(&mut tx, &element).await?;
            self.write_element(&mut tx, Some(&row), &element, state, base, &by)
                .await?;
        } else {
            let relation = rules::relation(id, &merged, by.clone())?;
            self.check_relation_ends(&mut tx, &relation).await?;
            self.write_relation(&mut tx, Some(&row), &relation, state, base, &by)
                .await?;
        }
        store::clear_conflict(&mut tx, self.id, id).await?;
        let answered = match &row.rel_from {
            Some(from) => RegisterItemId::parse(from).map_err(|_| RegisterError::Store)?,
            None => id,
        };
        let answer = store::load(&mut tx, self.id, answered)
            .await?
            .ok_or(RegisterError::Store)?;
        tx.commit().await?;
        self.withdraw_cards().await?;
        self.event(
            "register_changed",
            serde_json::json!({ "id": id, "state": state.as_str() }),
        )
        .await;
        self.element_out(&answer, self.links(answered).await?)
    }
}

/// The fields a person chooses for in a conflict; the one field `deleted` when the other side deleted
/// the item.
pub(crate) fn conflict_fields(mine: &Map<String, Value>, theirs: &Value) -> Vec<String> {
    match theirs {
        Value::Object(theirs) => differing_fields(mine, theirs),
        _ => vec![DELETED.to_owned()],
    }
}

/// What the fields of a write are.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sent {
    /// The whole item: a field left out is cleared.
    // spec: ordin-desktop/components/RegisterService#RGS-PU-6
    Whole,
    /// The changes to it: a field left out stays.
    Changes,
}

impl Sent {
    /// The fields of the whole item this write makes of the stored one.
    fn fields(
        self,
        sent: Map<String, Value>,
        previous: Option<&ItemRow>,
    ) -> Result<Map<String, Value>, RegisterError> {
        if self == Sent::Whole {
            return Ok(sent);
        }
        let stored = match previous {
            Some(row) => serde_json::from_str(&row.body)?,
            None => Map::new(),
        };
        Ok(overlay(stored, sent))
    }
}

/// `sent` laid over `stored`. A `null` stays in the result, where the rules read it as absent and
/// still refuse a field the item does not have. `extra` is merged key by key.
// spec: ordin-desktop/components/RegisterService#RGS-PU-2
// spec: ordin-desktop/components/RegisterService#RGS-PU-3
pub(crate) fn overlay(
    mut stored: Map<String, Value>,
    sent: Map<String, Value>,
) -> Map<String, Value> {
    for (key, value) in sent {
        let value = match (key.as_str(), value) {
            ("extra", Value::Null) => Value::Object(Map::new()),
            ("extra", Value::Object(changes)) => {
                let mut extra = match stored.remove("extra") {
                    Some(Value::Object(extra)) => extra,
                    _ => Map::new(),
                };
                for (key, value) in changes {
                    if value.is_null() {
                        extra.remove(&key);
                    } else {
                        extra.insert(key, value);
                    }
                }
                Value::Object(extra)
            }
            (_, value) => value,
        };
        stored.insert(key, value);
    }
    stored
}

/// The body a person's choices make of the two sides; `None` when they take the other side's deletion.
pub(crate) fn merge(
    mine: &Map<String, Value>,
    theirs: &Value,
    choices: &[FieldChoice],
) -> Result<Option<Map<String, Value>>, RegisterError> {
    if conflict_fields(mine, theirs)
        .iter()
        .any(|field| !choices.iter().any(|c| &c.field == field))
    {
        return Err(RegisterError::ResolveIncomplete);
    }
    let mut merged = mine.clone();
    match theirs {
        Value::Object(theirs) => {
            for choice in choices {
                let value = match &choice.choice {
                    Choice::KeepMine => mine.get(&choice.field).cloned(),
                    Choice::TakeTheirs => theirs.get(&choice.field).cloned(),
                    Choice::Edit { value } => Some(value.clone()),
                };
                match value {
                    Some(value) => merged.insert(choice.field.clone(), value),
                    None => merged.remove(&choice.field),
                };
            }
        }
        // The other side deleted the item (RGS-WR-3): keeping mine publishes it again.
        _ => {
            if choices.iter().any(|c| c.choice == Choice::TakeTheirs) {
                return Ok(None);
            }
        }
    }
    Ok(Some(merged))
}

/// The top-level fields whose values differ between two bodies (the conflict's fields).
pub(crate) fn differing_fields(
    mine: &Map<String, Value>,
    theirs: &Map<String, Value>,
) -> Vec<String> {
    let mut keys: Vec<&String> = mine.keys().chain(theirs.keys()).collect();
    keys.sort();
    keys.dedup();
    keys.into_iter()
        .filter(|k| {
            !matches!(k.as_str(), "id" | "provenance" | "external_links")
                && !crate::planning::WRITTEN.contains(&k.as_str())
        })
        .filter(|k| mine.get(*k) != theirs.get(*k))
        .cloned()
        .collect()
}

/// The columns of a relation (DM-RG-1).
pub(crate) fn relation_columns(relation: &Relation) -> Columns {
    Columns {
        rel_kind: Some(relation.kind.0.clone()),
        rel_from: Some(relation.from.to_string()),
        rel_to: Some(relation.to.to_string()),
        ..Columns::default()
    }
}

/// The planning-view columns of an element (DM-RG-1).
pub(crate) fn columns(element: &Element) -> Columns {
    let enum_text = |v: Value| v.as_str().map(str::to_owned);
    Columns {
        core_type: Some(element.core_type.as_str().into()),
        criticality: Some(element.criticality.as_str().into()),
        radar_ring: element.radar_ring.map(|r| r.as_str().into()),
        radar_quadrant: element.radar_quadrant.map(|q| q.as_str().into()),
        maturity_current: element.maturity_current.map(|m| i64::from(m.score())),
        maturity_target: element.maturity_target.map(|m| i64::from(m.score())),
        maturity_assessed_on: element
            .maturity_assessed_on
            .and_then(|d| enum_text(serde_json::to_value(d).ok()?)),
        business_fit: element.business_fit.map(|f| f.as_str().into()),
        technical_fit: element.technical_fit.map(|f| f.as_str().into()),
        start_date: element
            .start
            .and_then(|d| enum_text(serde_json::to_value(d).ok()?)),
        end_date: element
            .end
            .and_then(|d| enum_text(serde_json::to_value(d).ok()?)),
        ..Columns::default()
    }
}
