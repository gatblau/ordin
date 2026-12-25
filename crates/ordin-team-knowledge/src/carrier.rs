//! The Team Carrier (TeamCarrier.md): the interface through which the sync cycle sends and receives a
//! team workspace's shared items, and the Git carrier, today's team folder behind it with no change.
//!
//! The team server carrier is in `server_carrier.rs`, moving a workspace between carriers in
//! `carrier_move.rs`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use ordin_types::domain::register::{TeamRevision, TeamRole};
use ordin_types::time::Timestamp;
use ordin_types::{BackendId, TeamId, TeamItemId, WorkspaceId};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::error::TeamError;
use crate::server_carrier::ServerCarrier;
use crate::service::{lock, TeamKnowledgeService};
use crate::store::ShareScope;

/// The carrier's errors. The Git carrier returns the Team Knowledge Service's own codes unchanged, so
/// every TW-SY and TW rule still holds (TW-TC-1).
pub type CarrierError = TeamError;

// spec: ordin-desktop/components/TeamCarrier#CarrierRef
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CarrierRef {
    GitFolder {
        /// The remote address.
        repository: String,
        folder: String,
    },
    TeamServer {
        backend: BackendId,
        team_id: TeamId,
        server_name: String,
    },
}

impl CarrierRef {
    /// The `carrier` log field (`git_folder` | `team_server`).
    pub fn label(&self) -> &'static str {
        match self {
            CarrierRef::GitFolder { .. } => "git_folder",
            CarrierRef::TeamServer { .. } => "team_server",
        }
    }
}

// spec: ordin-desktop/components/TeamCarrier#ShareBatch
#[derive(Debug, Clone, PartialEq)]
pub struct ShareBatch {
    pub workspace_id: WorkspaceId,
    pub items: Vec<SharedItem>,
    pub author: String,
    pub agent: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SharedItem {
    pub id: TeamItemId,
    pub kind: SharedItemKind,
    pub content: Option<serde_json::Value>,
    pub file: Option<PathBuf>,
    pub base: Option<CarrierRevision>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SharedItemKind {
    Description,
    Principles,
    Agent,
    Workflow,
    KnowledgePage,
    Document,
    RepositoryAddress,
    Result,
    Dashboard,
    Minutes,
    MemoryFact,
    ActivityEntry,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CarrierRevision {
    Commit(String),
    Team(TeamRevision),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Received {
    pub items: Vec<ReceivedItem>,
    pub revision: CarrierRevision,
    pub replaced: Vec<TeamItemId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReceivedItem {
    pub id: TeamItemId,
    pub kind: SharedItemKind,
    pub content: Option<serde_json::Value>,
    pub file: Option<PathBuf>,
    pub author: String,
    pub at: Timestamp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CarrierStatus {
    pub last_sent: Option<Timestamp>,
    pub last_received: Option<Timestamp>,
    pub revision: Option<CarrierRevision>,
    pub reachable: bool,
    pub moved_to: Option<CarrierRef>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeReason {
    Timer,
    Feed { revision: TeamRevision },
    Stopped,
}

// spec: ordin-desktop/components/TeamCarrier#TeamCarrier
#[async_trait::async_trait]
pub trait TeamCarrier: Send + Sync {
    fn carrier_ref(&self) -> CarrierRef;
    async fn share(&self, batch: ShareBatch) -> Result<CarrierRevision, CarrierError>;
    async fn receive(
        &self,
        workspace_id: WorkspaceId,
        since: Option<CarrierRevision>,
    ) -> Result<Received, CarrierError>;
    async fn status(&self, workspace_id: WorkspaceId) -> Result<CarrierStatus, CarrierError>;
    /// Returns when the carrier has something new: the Git carrier on its ADR-141 timer, the team
    /// server carrier on a feed event.
    async fn wake(&self, workspace_id: WorkspaceId) -> WakeReason;
}

/// The right a move is asked with (Internal Logic 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeamRoleOrGitAccess {
    TeamRole(TeamRole),
    GitWrite(bool),
}

// spec: ordin-desktop/components/TeamCarrier#MoveOutcome
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MoveOutcome {
    pub copied_items: u32,
    pub new_carrier: CarrierRef,
}

/// Each team workspace's carrier, read from `team_carriers` (Internal Logic 1).
pub struct Carriers {
    service: Weak<TeamKnowledgeService>,
    rows: Mutex<HashMap<WorkspaceId, CarrierRef>>,
    /// When each server-carried workspace last received, for the safety timer.
    received_at: Mutex<HashMap<WorkspaceId, Instant>>,
}

impl Carriers {
    pub(crate) fn new(service: Weak<TeamKnowledgeService>) -> Self {
        Carriers {
            service,
            rows: Mutex::new(HashMap::new()),
            received_at: Mutex::new(HashMap::new()),
        }
    }

    /// Reads every stored carrier; called at `run`.
    pub(crate) async fn load(&self, pool: &SqlitePool) -> Result<(), TeamError> {
        let rows: Vec<(String, String)> =
            sqlx::query_as("SELECT workspace_id, carrier FROM team_carriers")
                .fetch_all(pool)
                .await?;
        let mut map = lock(&self.rows);
        for (ws, carrier) in rows {
            let (Ok(ws), Ok(carrier)) = (
                ws.parse::<WorkspaceId>(),
                serde_json::from_str::<CarrierRef>(&carrier),
            ) else {
                continue;
            };
            map.insert(ws, carrier);
        }
        Ok(())
    }

    // spec: ordin-desktop/components/TeamCarrier#for_workspace
    pub fn for_workspace(&self, id: WorkspaceId) -> Result<Arc<dyn TeamCarrier>, CarrierError> {
        // spec: ordin-desktop/components/TeamCarrier#TC-WR-1
        // Internal Logic 1 has the backfill give a row to every workspace shared before
        // this change, but names no step that writes one when a workspace is shared or opened later
        // through the Git paths of ADR-121. A workspace with no row is carried by its team folder,
        // the same rule the backfill applies; the Git carrier then answers TEAM_NOT_ON for a
        // workspace with no team folder, as the sync cycle does today.
        match lock(&self.rows).get(&id) {
            None | Some(CarrierRef::GitFolder { .. }) => Ok(Arc::new(GitCarrier {
                service: self.service.clone(),
            })),
            Some(carrier @ CarrierRef::TeamServer { .. }) => {
                self.team_servers_built()?;
                Ok(Arc::new(ServerCarrier {
                    service: self.service.clone(),
                    carrier: carrier.clone(),
                }))
            }
        }
    }

    // spec: ordin-desktop/components/TeamCarrier#set
    pub async fn set(&self, id: WorkspaceId, carrier: CarrierRef) -> Result<(), CarrierError> {
        if matches!(carrier, CarrierRef::TeamServer { .. }) {
            self.team_servers_built()?;
        }
        let service = self.service.upgrade().ok_or_else(TeamError::datastore)?;
        let pool = service.pool()?;
        let json = serde_json::to_string(&carrier).map_err(|_| TeamError::datastore())?;
        sqlx::query(
            "INSERT INTO team_carriers (workspace_id, carrier, revision, moved_to, updated_at) \
             VALUES (?1, ?2, NULL, NULL, ?3) \
             ON CONFLICT (workspace_id) DO UPDATE SET carrier = ?2, revision = NULL, moved_to = NULL, \
             updated_at = ?3",
        )
        .bind(id.to_string())
        .bind(json)
        .bind(Timestamp::now().to_string())
        .execute(pool)
        .await?;
        lock(&self.rows).insert(id, carrier);
        lock(&self.received_at).remove(&id);
        Ok(())
    }

    /// Moves a workspace to another carrier (Internal Logic 7).
    // spec: ordin-desktop/components/TeamCarrier#move_to
    pub async fn move_to(
        &self,
        id: WorkspaceId,
        to: CarrierRef,
        by_role: TeamRoleOrGitAccess,
    ) -> Result<MoveOutcome, CarrierError> {
        let service = self.service.upgrade().ok_or_else(TeamError::datastore)?;
        service.run_move(id, to, by_role).await
    }

    /// Internal Logic 8: with `team-workspace` off only the Git carrier exists.
    fn team_servers_built(&self) -> Result<(), CarrierError> {
        let service = self.service.upgrade().ok_or_else(TeamError::datastore)?;
        service.servers().map(|_| ())
    }

    pub(crate) fn all(&self) -> Vec<(WorkspaceId, CarrierRef)> {
        lock(&self.rows)
            .iter()
            .map(|(w, c)| (*w, c.clone()))
            .collect()
    }

    /// The workspace is no longer shared; its row goes with the binding's.
    pub(crate) fn forget(&self, id: WorkspaceId) {
        lock(&self.rows).remove(&id);
        lock(&self.received_at).remove(&id);
    }

    /// The revision last received (Data Model).
    pub(crate) async fn received(
        &self,
        id: WorkspaceId,
        revision: &CarrierRevision,
    ) -> Result<(), CarrierError> {
        let service = self.service.upgrade().ok_or_else(TeamError::datastore)?;
        sqlx::query(
            "UPDATE team_carriers SET revision = ?2, updated_at = ?3 WHERE workspace_id = ?1",
        )
        .bind(id.to_string())
        .bind(crate::store::json(revision))
        .bind(Timestamp::now().to_string())
        .execute(service.pool()?)
        .await?;
        lock(&self.received_at).insert(id, Instant::now());
        Ok(())
    }

    pub(crate) fn received_within(&self, id: WorkspaceId, time: Duration) -> bool {
        lock(&self.received_at)
            .get(&id)
            .is_some_and(|at| at.elapsed() < time)
    }

    /// The old carrier is marked moved (Data Model).
    pub(crate) async fn moved(&self, id: WorkspaceId, to: &CarrierRef) -> Result<(), CarrierError> {
        let service = self.service.upgrade().ok_or_else(TeamError::datastore)?;
        sqlx::query(
            "UPDATE team_carriers SET moved_to = ?2, updated_at = ?3 WHERE workspace_id = ?1",
        )
        .bind(id.to_string())
        .bind(crate::store::json(to))
        .bind(Timestamp::now().to_string())
        .execute(service.pool()?)
        .await?;
        Ok(())
    }
}

impl TeamKnowledgeService {
    /// The status both carriers give from the binding.
    pub(crate) async fn carrier_status(
        &self,
        b: &crate::store::Binding,
        revision: Option<CarrierRevision>,
        reachable: bool,
    ) -> Result<CarrierStatus, CarrierError> {
        let row: Option<(Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT b.last_shared_at, c.moved_to FROM team_knowledge_bindings b \
             LEFT JOIN team_carriers c USING (workspace_id) WHERE b.workspace_id = ?1",
        )
        .bind(b.workspace_id.to_string())
        .fetch_optional(self.pool()?)
        .await?;
        let (last_shared, moved_to) = row.unwrap_or_default();
        Ok(CarrierStatus {
            last_sent: crate::store::ts(last_shared),
            last_received: b.last_checked_at,
            revision,
            reachable,
            moved_to: moved_to.and_then(|m| serde_json::from_str(&m).ok()),
        })
    }
}

/// The Git carrier: today's team folder calls, one for one (Internal Logic 3).
pub(crate) struct GitCarrier {
    service: Weak<TeamKnowledgeService>,
}

impl GitCarrier {
    fn service(&self) -> Result<Arc<TeamKnowledgeService>, CarrierError> {
        self.service.upgrade().ok_or_else(TeamError::datastore)
    }
}

fn commit_of(oid: Option<git2::Oid>) -> CarrierRevision {
    CarrierRevision::Commit(oid.map(|o| o.to_string()).unwrap_or_default())
}

#[async_trait::async_trait]
impl TeamCarrier for GitCarrier {
    fn carrier_ref(&self) -> CarrierRef {
        // The workspace's folder is known only per call; the sync cycle reads the stored row for the
        // details screen. An empty GitFolder names the kind.
        CarrierRef::GitFolder {
            repository: String::new(),
            folder: String::new(),
        }
    }

    /// Writes through the existing team-folder file writers, commits and pushes as today. The items
    /// are collected from the workspace's files by the existing share plan (§E), so the batch carries
    /// the workspace, author and agent only.
    // spec: ordin-desktop/components/TeamCarrier#share
    async fn share(&self, batch: ShareBatch) -> Result<CarrierRevision, CarrierError> {
        let service = self.service()?;
        service
            .share_now(batch.workspace_id, ShareScope::All)
            .await?;
        let tip = service.last_tip(batch.workspace_id);
        Ok(commit_of(tip))
    }

    /// Fetches and reads as today (§F): the received items are applied to this desktop's stores by
    /// the existing get, so `items` and `replaced` are left empty.
    // spec: ordin-desktop/components/TeamCarrier#receive
    async fn receive(
        &self,
        workspace_id: WorkspaceId,
        _since: Option<CarrierRevision>,
    ) -> Result<Received, CarrierError> {
        let service = self.service()?;
        let (_, tip) = service.get_now(workspace_id).await?;
        let b = service.bound(workspace_id).await?;
        // The folder moved to a team server: this desktop follows, and receives from there.
        if service.follow_marker(&b, &tip).await? {
            return service
                .carriers
                .for_workspace(workspace_id)?
                .receive(workspace_id, None)
                .await;
        }
        let revision = commit_of(tip.commit);
        service.keep_tip(workspace_id, tip);
        Ok(Received {
            items: Vec::new(),
            revision,
            replaced: Vec::new(),
        })
    }

    async fn status(&self, workspace_id: WorkspaceId) -> Result<CarrierStatus, CarrierError> {
        let service = self.service()?;
        let b = service.bound(workspace_id).await?;
        let reachable = b.last_error_code.as_deref() != Some("TEAM_REMOTE_UNREACHABLE");
        let revision = b.last_checked_commit.clone().map(CarrierRevision::Commit);
        service.carrier_status(&b, revision, reachable).await
    }

    /// The ADR-141 item 3 timer: the get cycle.
    async fn wake(&self, _workspace_id: WorkspaceId) -> WakeReason {
        let Ok(service) = self.service() else {
            return WakeReason::Stopped;
        };
        let cycle = service.timing().cycle;
        drop(service);
        tokio::time::sleep(cycle).await;
        WakeReason::Timer
    }
}
