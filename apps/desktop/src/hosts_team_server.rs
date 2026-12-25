//! The Team Carrier's way to the connected team servers (OrdinDesktop.md DSK-RG-1; ServerConnector.md
//! SC-TS-1 to SC-TS-3): each method is one command through the Server Connector, and the `team_revision`
//! events the Command Bridge delivers become the carrier's feed.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use ordin_command_bridge::CommandBridge;
use ordin_knowledge_query_client::{TeamServersToAsk, TeamToAsk};
use ordin_server_connector::{ConnectorError, FileCallError, ServerConnector, ServiceError};
use ordin_service_api::commands::team_server as api;
use ordin_service_api::ServiceEvent;
use ordin_team_knowledge::{
    CarrierRef, TeamFeed, TeamKnowledgeService, TeamServerCallError, TeamServerHere,
    TeamServerTeam, TeamServerWorkspace, TeamServers,
};
use ordin_types::domain::register::{TeamChangeSet, TeamFunction, TeamPullPage, TeamRevision};
use ordin_types::num::Sha256Hex;
use ordin_types::{BackendId, CodedError, TeamId, WorkspaceId};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use tokio::sync::broadcast;

/// TeamCarrier.md *Internal Logic* 4: one publish; a page of a pull is given the same.
const CALL_WAIT: Duration = Duration::from_secs(30);
/// Many teams may move at once; a listener that falls behind reads everything on its next wake.
const FEED_CAPACITY: usize = 256;

pub struct DesktopTeamServers {
    connector: Arc<ServerConnector>,
    feed: broadcast::Sender<TeamFeed>,
}

fn unreachable(error: &ConnectorError) -> TeamServerCallError {
    TeamServerCallError {
        code: error.code().to_owned(),
        retryable: true,
    }
}

fn refused(error: &ServiceError) -> TeamServerCallError {
    TeamServerCallError {
        code: error.code.clone(),
        retryable: ordin_types::error_registry::lookup(&error.code).is_some_and(|e| e.retryable),
    }
}

/// A file that could not be read here, or arrived changed, is tried again at the next sync.
fn file_error(error: &FileCallError) -> TeamServerCallError {
    match error {
        FileCallError::Refused(e) => refused(e),
        FileCallError::Connector(e) => unreachable(e),
        FileCallError::Disk | FileCallError::Changed => unreachable(&ConnectorError::BadAnswer),
    }
}

impl DesktopTeamServers {
    pub fn new(connector: Arc<ServerConnector>) -> Arc<DesktopTeamServers> {
        Arc::new(DesktopTeamServers {
            connector,
            feed: broadcast::channel(FEED_CAPACITY).0,
        })
    }

    async fn call<T: DeserializeOwned>(
        &self,
        backend: BackendId,
        command: &str,
        input: Value,
    ) -> Result<T, TeamServerCallError> {
        let answer = self
            .connector
            .send_named(backend, command, input, CALL_WAIT)
            .await
            .map_err(|e| unreachable(&e))?
            .map_err(|e| refused(&e))?;
        serde_json::from_value(answer).map_err(|_| unreachable(&ConnectorError::BadAnswer))
    }

    /// Passes every `team_revision` the Bridge delivers to the carriers, until the Bridge closes.
    // spec: ordin-desktop/components/ServerConnector#SC-TS-3
    pub fn follow(self: &Arc<Self>, bridge: &CommandBridge) {
        let mut events = bridge.subscribe_all();
        let feed = self.feed.clone();
        tokio::spawn(async move {
            loop {
                match events.recv().await {
                    Ok(env) => {
                        if let ServiceEvent::TeamRevision {
                            team_id, revision, ..
                        } = &env.event
                        {
                            // No carrier listening is not an error.
                            let _ = feed.send(TeamFeed {
                                backend: env.backend,
                                team_id: *team_id,
                                revision: *revision,
                            });
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(broadcast::error::RecvError::Closed) => return,
                }
            }
        });
    }
}

/// The Knowledge Query Client's way to the same servers: every team whose server has the function
/// `knowledge` on.
pub struct TeamQuestions(pub Arc<ServerConnector>);

// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-7
#[async_trait::async_trait]
impl TeamServersToAsk for TeamQuestions {
    async fn teams(&self) -> Vec<TeamToAsk> {
        let views = self.0.team_servers().await.unwrap_or_default();
        views
            .into_iter()
            .filter(|v| v.functions.contains(&TeamFunction::Knowledge))
            .flat_map(|v| {
                let backend = v.backend;
                v.teams.into_iter().map(move |t| TeamToAsk {
                    backend,
                    team_id: t.team_id,
                    name: t.team_name,
                })
            })
            .collect()
    }

    async fn ask(
        &self,
        team: &TeamToAsk,
        body: String,
        within: Duration,
    ) -> Option<reqwest::Response> {
        self.0
            .ask_knowledge(team.backend, team.team_id, body, within)
            .await
            .ok()
    }
}

#[async_trait::async_trait]
impl TeamServers for DesktopTeamServers {
    async fn team_servers(&self) -> Vec<TeamServerHere> {
        let views = self.connector.team_servers().await.unwrap_or_default();
        views
            .into_iter()
            .map(|v| TeamServerHere {
                connection: v.connection,
                backend: v.backend,
                name: v.name,
                teams: v
                    .teams
                    .into_iter()
                    .map(|t| TeamServerTeam {
                        team_id: t.team_id,
                        team_name: t.team_name,
                        role: t.role,
                    })
                    .collect(),
                functions: v.functions,
            })
            .collect()
    }

    async fn publish(
        &self,
        backend: BackendId,
        team: TeamId,
        change_set: TeamChangeSet,
    ) -> Result<TeamRevision, TeamServerCallError> {
        let input = json!({ "team_id": team, "change_set": change_set });
        let out: api::TeamSyncPublished = self.call(backend, "team_sync.publish", input).await?;
        Ok(out.revision)
    }

    async fn pull(
        &self,
        backend: BackendId,
        team: TeamId,
        since: TeamRevision,
        cursor: Option<String>,
    ) -> Result<TeamPullPage, TeamServerCallError> {
        let mut input = json!({ "team_id": team, "since": since });
        if let Some(cursor) = cursor {
            input["cursor"] = Value::String(cursor);
        }
        self.call(backend, "team_sync.pull", input).await
    }

    async fn upload(
        &self,
        backend: BackendId,
        team: TeamId,
        sha256: &Sha256Hex,
        path: &Path,
    ) -> Result<(), TeamServerCallError> {
        let sent = self.connector.upload(backend, team, sha256, path).await;
        sent.map_err(|e| file_error(&e))
    }

    async fn download(
        &self,
        backend: BackendId,
        team: TeamId,
        sha256: &Sha256Hex,
        to: &Path,
    ) -> Result<(), TeamServerCallError> {
        let got = self.connector.download(backend, team, sha256, to).await;
        got.map_err(|e| file_error(&e))
    }

    async fn workspaces(
        &self,
        backend: BackendId,
        team: TeamId,
    ) -> Result<Vec<TeamServerWorkspace>, TeamServerCallError> {
        let input = json!({ "team_id": team });
        let rows: Vec<api::TeamSyncWorkspace> =
            self.call(backend, "team_sync.workspaces", input).await?;
        Ok(rows
            .into_iter()
            .map(|w| TeamServerWorkspace {
                workspace_id: w.workspace_id,
                name: w.name,
                moved: w.carrier_state == api::TeamSyncCarrierState::Moved,
                moved_to: w.moved_to,
            })
            .collect())
    }

    async fn mark_moved(
        &self,
        backend: BackendId,
        team: TeamId,
        workspace: WorkspaceId,
        to: Option<String>,
    ) -> Result<(), TeamServerCallError> {
        let mut input = json!({ "team_id": team, "workspace_id": workspace });
        if let Some(to) = to {
            input["to"] = Value::String(to);
        }
        let _: Value = self.call(backend, "team_sync.mark_moved", input).await?;
        Ok(())
    }

    async fn search_memory(
        &self,
        backend: BackendId,
        team: TeamId,
        workspace: WorkspaceId,
        query: &str,
        limit: u32,
    ) -> Result<Vec<Value>, TeamServerCallError> {
        let input =
            json!({ "team_id": team, "workspace_id": workspace, "query": query, "limit": limit });
        let found: Vec<api::TeamFact> = self.call(backend, "team_memory.search", input).await?;
        Ok(found.into_iter().map(|f| f.fact).collect())
    }

    fn feed(&self) -> broadcast::Receiver<TeamFeed> {
        self.feed.subscribe()
    }
}

/// The Catalogue Service's way to the agents of a workspace a team server carries: they are read from the
/// workspace's own copy on this computer (TeamKnowledgeService.md TW-SY-15).
// spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-15
pub struct DesktopTeamMirrors(pub std::sync::Weak<TeamKnowledgeService>);

#[async_trait::async_trait]
impl ordin_catalogue::TeamMirrors for DesktopTeamMirrors {
    async fn mirror(&self, host: &str, repository: &str) -> Option<std::path::PathBuf> {
        self.0.upgrade()?.mirror_of(host, repository).await
    }
}

/// Where a moved workspace went, in words a screen can show.
pub fn place_of(carrier: CarrierRef) -> String {
    match carrier {
        CarrierRef::GitFolder { repository, .. } => repository,
        CarrierRef::TeamServer { server_name, .. } => server_name,
    }
}
