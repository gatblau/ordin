//! Calls into other modules: traits owned here and implemented by the program over each owner (D3).
//! Each keeps its owner's exact signature, so the program's implementation is a direct delegation
//! (TeamKnowledgeService.md *Shared Context* §2 and the team workspace amendment's Shared Context 3).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ordin_identity::{CredError, PersonProfile};
use ordin_knowledge::{KnowledgeError, TeamPageFile, TeamPageImport, TeamPageImported};
use ordin_memory_service::{MemoryError, TeamExportPage, TeamImportBatch, TeamImportOutcome};
use ordin_projects::{BranchReviewRules, GitCredential, GithubError, RepoPermission};
use ordin_push::{PublishCopyRequest, PushError, PushNotice, TeamShareProposal, TeamSyncProposal};
use ordin_types::domain::register::{
    TeamChangeSet, TeamFunction, TeamPullPage, TeamRevision, TeamRole,
};
use ordin_types::domain::{
    FolderAccess, FolderGrant, Grantee, RunState, SourceLink, SourceLinkKind, WorkingCopyItem,
    Workspace,
};
use ordin_types::num::Sha256Hex;
use ordin_types::time::Timestamp;
use ordin_types::wire::workflow_file::AgentRepositoryRef;
use ordin_types::{
    AgentInstanceId, ApprovalId, BackendId, DashboardId, KnowledgePageId, MemoryFactId, PlaceId,
    PublishedCopyId, RunId, ServerConnectionId, SourceLinkId, TeamGrantId, TeamId, TeamShareId,
    WorkflowId, WorkspaceId,
};
use ordin_workspaces::{
    GrantDecision, LinkLocation, LocalFolderCopied, LocalFolderSurvey, NewPendingGrant,
    OriginReach, PendingGrant, Place, TeamDocumentFile, TeamDocumentsFolder, TeamResultFile,
    WorkspaceError, WorkspacePrinciples,
};

/// MemoryService (MemoryService.md, amendment January 2026 — Team knowledge).
#[async_trait::async_trait]
pub trait TeamMemory: Send + Sync {
    async fn export_team(
        &self,
        workspace_id: WorkspaceId,
        cursor: Option<String>,
    ) -> Result<TeamExportPage, MemoryError>;
    async fn import_team(
        &self,
        workspace_id: WorkspaceId,
        batch: TeamImportBatch,
    ) -> Result<Vec<TeamImportOutcome>, MemoryError>;
    async fn forget_team_fact(
        &self,
        workspace_id: WorkspaceId,
        id: MemoryFactId,
    ) -> Result<(), MemoryError>;
    async fn held_for_check(
        &self,
        workspace_id: WorkspaceId,
    ) -> Result<Vec<MemoryFactId>, MemoryError>;
}

/// KnowledgeService (KnowledgeService.md, amendment January 2026 — Team knowledge).
#[async_trait::async_trait]
pub trait TeamPages: Send + Sync {
    async fn export_team_pages(
        &self,
        workspace_id: WorkspaceId,
    ) -> Result<Vec<TeamPageFile>, KnowledgeError>;
    async fn import_team_page(
        &self,
        workspace_id: WorkspaceId,
        page: TeamPageImport,
    ) -> Result<TeamPageImported, KnowledgeError>;
    async fn remove_team_page(
        &self,
        workspace_id: WorkspaceId,
        page_id: KnowledgePageId,
    ) -> Result<(), KnowledgeError>;
}

/// PushService (PushService.md, amendment January 2026 — Team knowledge shares; PS-TW-1).
#[async_trait::async_trait]
pub trait TeamPush: Send + Sync {
    async fn propose_team_share(&self, p: TeamShareProposal) -> Result<ApprovalId, PushError>;
    async fn resend_team_share(
        &self,
        share_id: TeamShareId,
        commit: String,
    ) -> Result<(), PushError>;
    async fn withdraw_team_share(&self, share_id: TeamShareId) -> Result<(), PushError>;
    fn subscribe(&self) -> tokio::sync::broadcast::Receiver<PushNotice>;
    // spec: ordin-desktop/components/PushService#PS-TW-2
    async fn publish_result(&self, req: PublishCopyRequest) -> Result<PublishedCopyId, PushError>;
    // spec: ordin-desktop/components/PushService#PSH-SY-6
    async fn record_team_sync_consent(&self, p: TeamSyncProposal) -> Result<ApprovalId, PushError>;
    // spec: ordin-desktop/components/PushService#PSH-SY-3
    async fn publish_result_standing(
        &self,
        req: PublishCopyRequest,
        standing: ApprovalId,
    ) -> Result<PublishedCopyId, PushError>;
    /// Raises a team workspace's standing card, or answers the one still waiting: the first share of
    /// a workspace carried by a team server, which sends no Git commit.
    // spec: ordin-desktop/components/PushService#PSH-SY-2
    async fn propose_team_sync(&self, p: TeamSyncProposal) -> Result<ApprovalId, PushError>;
    /// Withdraws the standing card still waiting, if any.
    async fn withdraw_team_sync(&self, ws: WorkspaceId) -> Result<(), PushError>;
    /// The standing approval is still an approved team-sync approval (PSH-SY-1).
    async fn standing_approved(&self, standing: ApprovalId) -> bool;
}

/// The team servers this desktop is paired with, through the program over the Server Connector
/// (TeamCarrier.md *Shared Context*; ServerConnector.md SC-TS-1 to SC-TS-3).
// spec: ordin-desktop/components/TeamCarrier#TeamCarrier
#[async_trait::async_trait]
pub trait TeamServers: Send + Sync {
    /// The connected team servers with this person's teams; a server that is not connected is absent.
    async fn team_servers(&self) -> Vec<TeamServerHere>;
    async fn publish(
        &self,
        backend: BackendId,
        team: TeamId,
        change_set: TeamChangeSet,
    ) -> Result<TeamRevision, TeamServerCallError>;
    async fn pull(
        &self,
        backend: BackendId,
        team: TeamId,
        since: TeamRevision,
        cursor: Option<String>,
    ) -> Result<TeamPullPage, TeamServerCallError>;
    async fn upload(
        &self,
        backend: BackendId,
        team: TeamId,
        sha256: &Sha256Hex,
        path: &Path,
    ) -> Result<(), TeamServerCallError>;
    async fn download(
        &self,
        backend: BackendId,
        team: TeamId,
        sha256: &Sha256Hex,
        to: &Path,
    ) -> Result<(), TeamServerCallError>;
    async fn workspaces(
        &self,
        backend: BackendId,
        team: TeamId,
    ) -> Result<Vec<TeamServerWorkspace>, TeamServerCallError>;
    /// `team_sync.mark_moved`; with no `to` the workspace is back and takes changes again.
    async fn mark_moved(
        &self,
        backend: BackendId,
        team: TeamId,
        workspace: WorkspaceId,
        to: Option<String>,
    ) -> Result<(), TeamServerCallError>;
    /// `team_memory.search`: the facts as shared, best first.
    async fn search_memory(
        &self,
        backend: BackendId,
        team: TeamId,
        workspace: WorkspaceId,
        query: &str,
        limit: u32,
    ) -> Result<Vec<serde_json::Value>, TeamServerCallError>;
    /// The `team_revision` events of every connected team server.
    fn feed(&self) -> tokio::sync::broadcast::Receiver<TeamFeed>;
}

/// One connected team server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamServerHere {
    pub connection: ServerConnectionId,
    pub backend: BackendId,
    pub name: String,
    pub teams: Vec<TeamServerTeam>,
    pub functions: Vec<TeamFunction>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamServerTeam {
    pub team_id: TeamId,
    pub team_name: String,
    pub role: TeamRole,
}

/// One workspace a team server carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamServerWorkspace {
    pub workspace_id: WorkspaceId,
    pub name: String,
    pub moved: bool,
    /// Where it went, as its owner stated it.
    pub moved_to: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TeamFeed {
    pub backend: BackendId,
    pub team_id: TeamId,
    pub revision: TeamRevision,
}

/// A team server's own `TSRV_*` code, or the Server Connector's code when it was not reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamServerCallError {
    pub code: String,
    pub retryable: bool,
}

/// WorkspaceService (and WorkspaceService.md WS-TW-1 to WS-TW-7 for the team workspace).
#[async_trait::async_trait]
pub trait TeamWorkspaces: Send + Sync {
    async fn get(&self, id: WorkspaceId) -> Result<Workspace, WorkspaceError>;
    async fn source_links(&self, id: WorkspaceId) -> Result<Vec<SourceLink>, WorkspaceError>;
    async fn add_link(
        &self,
        id: WorkspaceId,
        location: LinkLocation,
        display_name: Option<String>,
    ) -> Result<SourceLink, WorkspaceError>;
    fn opened(&self) -> tokio::sync::broadcast::Receiver<WorkspaceId>;
    fn deleted(&self) -> tokio::sync::broadcast::Receiver<WorkspaceId>;
    /// Amendment January 2026 (ADR-103): each removed link.
    fn links_removed(&self) -> tokio::sync::broadcast::Receiver<(WorkspaceId, SourceLinkId)>;
    // The team workspace additions (existing methods of the Workspace Service).
    async fn create(&self, name: String) -> Result<Workspace, WorkspaceError>;
    async fn rename(&self, id: WorkspaceId, name: String) -> Result<Workspace, WorkspaceError>;
    /// WorkspaceService.md WS-PR-3: the lists and the switch (the switch is never shared).
    // spec: ordin-desktop/components/WorkspaceService#WS-PR-8
    async fn principles(&self, id: WorkspaceId) -> Result<WorkspacePrinciples, WorkspaceError>;
    /// WorkspaceService.md WS-PR-8: the team's lists replace this computer's; the switch is untouched.
    async fn set_shared_principles(
        &self,
        id: WorkspaceId,
        principles: Vec<String>,
        boundaries: Vec<String>,
    ) -> Result<WorkspacePrinciples, WorkspaceError>;
    /// WorkspaceService.md WS-CC-7: the linked repository folders named by their remote address.
    // spec: ordin-desktop/components/WorkspaceService#WS-CC-7
    async fn team_repositories(
        &self,
        id: WorkspaceId,
    ) -> Result<Vec<ordin_workspaces::TeamRepository>, WorkspaceError>;
    async fn move_to_bin(&self, id: WorkspaceId) -> Result<Workspace, WorkspaceError>;
    async fn delete_from_bin(&self, id: WorkspaceId) -> Result<(), WorkspaceError>;
    async fn remove_link(&self, link: SourceLinkId) -> Result<(), WorkspaceError>;
    async fn working_copy_items(
        &self,
        link: SourceLinkId,
    ) -> Result<Vec<WorkingCopyItem>, WorkspaceError>;
    async fn grants(&self, id: WorkspaceId) -> Result<Vec<FolderGrant>, WorkspaceError>;
    async fn set_grant(
        &self,
        id: WorkspaceId,
        grantee: Grantee,
        place_id: PlaceId,
        access: Option<FolderAccess>,
    ) -> Result<Option<FolderGrant>, WorkspaceError>;
    // WorkspaceService.md WS-TW-1 to WS-TW-7 (added).
    async fn check_origin(
        &self,
        kind: SourceLinkKind,
        origin_location: &str,
    ) -> Result<OriginReach, WorkspaceError>;
    async fn add_link_from_origin(
        &self,
        id: WorkspaceId,
        kind: SourceLinkKind,
        origin_location: &str,
        display_name: &str,
    ) -> Result<SourceLink, WorkspaceError>;
    async fn make_results_folder(&self, id: WorkspaceId) -> Result<Place, WorkspaceError>;
    async fn results_folder(&self, id: WorkspaceId) -> Result<Option<PlaceId>, WorkspaceError>;
    async fn results_of_run(
        &self,
        id: WorkspaceId,
        run_id: RunId,
    ) -> Result<Vec<String>, WorkspaceError>;
    async fn unsent_results(&self, id: WorkspaceId) -> Result<Vec<TeamResultFile>, WorkspaceError>;
    async fn read_result(&self, id: WorkspaceId, path: &str) -> Result<Vec<u8>, WorkspaceError>;
    async fn store_team_result(
        &self,
        id: WorkspaceId,
        path: &str,
        bytes: Vec<u8>,
    ) -> Result<Sha256Hex, WorkspaceError>;
    async fn remove_team_result(&self, id: WorkspaceId, path: &str) -> Result<(), WorkspaceError>;
    async fn mark_results_sent(
        &self,
        id: WorkspaceId,
        sent: Vec<(String, Sha256Hex)>,
    ) -> Result<(), WorkspaceError>;
    async fn keep_both_results(
        &self,
        id: WorkspaceId,
        path: &str,
        theirs: Vec<u8>,
        mine_to: &str,
    ) -> Result<Sha256Hex, WorkspaceError>;
    async fn record_pending_grant(
        &self,
        g: NewPendingGrant,
    ) -> Result<PendingGrant, WorkspaceError>;
    async fn pending_grants(&self, id: WorkspaceId) -> Result<Vec<PendingGrant>, WorkspaceError>;
    async fn decide_pending_grant(
        &self,
        grant: TeamGrantId,
        decision: GrantDecision,
    ) -> Result<PendingGrant, WorkspaceError>;
    async fn end_team(&self, id: WorkspaceId) -> Result<(), WorkspaceError>;
    /// WorkspaceService.md WS-TW-6 step 3: where a team workspace's results are published (TW-G step 3).
    // spec: ordin-desktop/components/WorkspaceService#WS-TW-6
    async fn resolve_origin(
        &self,
        kind: SourceLinkKind,
        origin_location: &str,
    ) -> Result<LinkLocation, WorkspaceError>;
    // WorkspaceService.md WS-SY-1 to WS-SY-6 (amendment 2026-12-12, ADR-141).
    // spec: ordin-desktop/components/WorkspaceService#WS-SY-2
    async fn survey_local_folder(
        &self,
        id: WorkspaceId,
        link: SourceLinkId,
    ) -> Result<LocalFolderSurvey, WorkspaceError>;
    // spec: ordin-desktop/components/WorkspaceService#WS-SY-3
    async fn copy_local_folder(
        &self,
        id: WorkspaceId,
        link: SourceLinkId,
        key: &str,
    ) -> Result<LocalFolderCopied, WorkspaceError>;
    // spec: ordin-desktop/components/WorkspaceService#WS-SY-1
    async fn make_team_documents_folder(
        &self,
        id: WorkspaceId,
        key: &str,
        name: &str,
    ) -> Result<Place, WorkspaceError>;
    async fn team_documents_folders(
        &self,
        id: WorkspaceId,
    ) -> Result<Vec<TeamDocumentsFolder>, WorkspaceError>;
    // spec: ordin-desktop/components/WorkspaceService#WS-SY-4
    async fn unsent_documents(
        &self,
        id: WorkspaceId,
    ) -> Result<Vec<TeamDocumentFile>, WorkspaceError>;
    async fn read_document(
        &self,
        id: WorkspaceId,
        key: &str,
        path: &str,
    ) -> Result<Vec<u8>, WorkspaceError>;
    // spec: ordin-desktop/components/WorkspaceService#WS-SY-5
    async fn store_team_document(
        &self,
        id: WorkspaceId,
        key: &str,
        path: &str,
        bytes: Vec<u8>,
    ) -> Result<Sha256Hex, WorkspaceError>;
    async fn remove_team_document(
        &self,
        id: WorkspaceId,
        key: &str,
        path: &str,
    ) -> Result<(), WorkspaceError>;
    async fn mark_documents_sent(
        &self,
        id: WorkspaceId,
        sent: Vec<(String, String, Sha256Hex)>,
    ) -> Result<(), WorkspaceError>;
}

/// The workflows of a workspace, through the program over the Ordin Host (OrdinDesktop.md
/// DSK-TW-SY-1; the TW-SY amendment's Shared Context 2).
// spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-1
#[async_trait::async_trait]
pub trait TeamWorkflows: Send + Sync {
    /// Saved workflows only (`latest_version` is `Some`).
    async fn list(&self, ws: WorkspaceId) -> Result<Vec<TeamWorkflowHere>, TeamWorkflowError>;
    /// The YAML of `version`, as OrdinHost.md step 25 writes it.
    async fn export(&self, workflow: WorkflowId, version: u32)
        -> Result<String, TeamWorkflowError>;
    /// A colleague's file taken in: a new workflow when `existing` is None, else a new version of it.
    async fn take(
        &self,
        ws: WorkspaceId,
        existing: Option<WorkflowId>,
        yaml: String,
        change_note: String,
    ) -> Result<(WorkflowId, u32), TeamWorkflowError>;
    async fn remove(&self, workflow: WorkflowId) -> Result<(), TeamWorkflowError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamWorkflowHere {
    pub workflow_id: WorkflowId,
    pub name: String,
    pub latest_version: u32,
}

/// The Ordin Host's `OH_*` or `WFF_*` code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamWorkflowError {
    pub code: &'static str,
    pub retryable: bool,
}

/// The dashboards of a workspace, through the program over the Journal (OrdinDesktop.md
/// DSK-TW-SY-5; TW-SY-16 to TW-SY-19).
// spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-16
#[async_trait::async_trait]
pub trait TeamDashboards: Send + Sync {
    async fn list(&self, ws: WorkspaceId) -> Result<Vec<TeamDashboardHere>, TeamDashboardError>;
    /// Writes a dashboard got from the team: a new one when `dashboard` is `None`, else replaces its
    /// name, source, inputs and team report (JournalAndArtefactStore.md JA-TD-2). Returns its id.
    async fn keep(
        &self,
        ws: WorkspaceId,
        dashboard: Option<DashboardId>,
        file: TeamDashboardIn,
    ) -> Result<DashboardId, TeamDashboardError>;
    async fn remove(&self, dashboard: DashboardId) -> Result<(), TeamDashboardError>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct TeamDashboardHere {
    pub dashboard_id: DashboardId,
    pub name: String,
    pub made_by: ordin_types::domain::runs::DashboardSource,
    pub inputs: Vec<ordin_types::common::InputUsed>,
    /// The newest of its refreshes' reports and its team report, by `as_of` (JA-TD-3).
    pub newest: Option<ordin_journal::TeamReport>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TeamDashboardIn {
    pub name: String,
    pub made_by: ordin_types::domain::runs::DashboardSource,
    pub inputs: Vec<ordin_types::common::InputUsed>,
    pub report: Option<ordin_journal::TeamReport>,
}

/// The Journal's `JRNL_*` code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamDashboardError {
    pub code: &'static str,
    pub retryable: bool,
}

/// The minutes of a workspace, through the program over the Journal (OrdinDesktop.md
/// DSK-TW-SY-6; TW-SY-31, TW-SY-32).
// spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-31
#[async_trait::async_trait]
pub trait TeamMinutes: Send + Sync {
    async fn list(&self, ws: WorkspaceId) -> Result<Vec<TeamMinutesHere>, TeamMinutesError>;
    /// Writes minutes got from the team: new ones when `existing` is `None`, else the body of the
    /// existing ones. Returns their id.
    async fn keep(
        &self,
        ws: WorkspaceId,
        existing: Option<ordin_types::MinutesId>,
        file: crate::files::TeamMinutesFile,
    ) -> Result<ordin_types::MinutesId, TeamMinutesError>;
    async fn remove(&self, minutes: ordin_types::MinutesId) -> Result<(), TeamMinutesError>;
}

/// One meeting's minutes on this computer.
#[derive(Debug, Clone, PartialEq)]
pub struct TeamMinutesHere {
    pub minutes_id: ordin_types::MinutesId,
    pub title: String,
    pub source: ordin_types::wire::minutes::MinutesSource,
    pub source_name: String,
    pub body: String,
    pub kept_at: Timestamp,
    pub edited_at: Option<Timestamp>,
}

/// The Journal's code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamMinutesError {
    pub code: &'static str,
    pub retryable: bool,
}

/// ProjectService as GithubAccess (ProjectService.md, "Repository hosts in process"), and
/// IdentityAndCredentials.
#[async_trait::async_trait]
pub trait TeamRepos: Send + Sync {
    async fn git_credentials(&self, host: &str) -> Result<GitCredential, GithubError>;
    async fn repository_permission(
        &self,
        host: &str,
        repository: &str,
    ) -> Result<RepoPermission, GithubError>;
    async fn default_branch(&self, host: &str, repository: &str) -> Result<String, GithubError>;
    async fn branch_review_rules(
        &self,
        host: &str,
        repository: &str,
        branch: &str,
    ) -> Result<BranchReviewRules, GithubError>;
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-26
    /// The branch a leftover review request came from.
    async fn review_head(
        &self,
        host: &str,
        repository: &str,
        number: u64,
    ) -> Result<String, GithubError>;
    /// Closes a leftover review request without merging it.
    async fn close_review(
        &self,
        host: &str,
        repository: &str,
        number: u64,
    ) -> Result<(), GithubError>;
    /// Deletes a branch ordin made (ProjectService.md PRJ-DH-10).
    async fn delete_branch(
        &self,
        host: &str,
        repository: &str,
        branch: &str,
    ) -> Result<(), GithubError>;
    async fn person(&self) -> Result<PersonProfile, CredError>;
}

/// The agents of a workspace, through the program over the Package Catalogue and the Catalogue
/// Service (the team workspace amendment, Shared Context 3).
#[async_trait::async_trait]
pub trait TeamAgents: Send + Sync {
    async fn agents_in_workspace(
        &self,
        ws: WorkspaceId,
    ) -> Result<Vec<TeamAgentHere>, TeamAgentError>;
    async fn find_agent(
        &self,
        ws: WorkspaceId,
        repository: &AgentRepositoryRef,
        id: &str,
        version: &str,
    ) -> Result<TeamAgentFind, TeamAgentError>;
    async fn add_agent(
        &self,
        ws: WorkspaceId,
        repository: &AgentRepositoryRef,
        id: &str,
        version: &str,
    ) -> Result<AgentInstanceId, TeamAgentError>;
    async fn remove_agent(
        &self,
        ws: WorkspaceId,
        agent: AgentInstanceId,
    ) -> Result<(), TeamAgentError>;
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-15
    // (CatalogueService.md CAT-TA-2 to CAT-TA-4.) `folder` names the binding's own folder:
    // (host, repository, branch, folder) as in the binding row.
    async fn add_team_source(&self, folder: &TeamAgentFolder) -> Result<(), TeamAgentError>;
    async fn remove_team_source(&self, folder: &TeamAgentFolder) -> Result<(), TeamAgentError>;
    async fn refresh_team_source(&self, folder: &TeamAgentFolder) -> Result<(), TeamAgentError>;
    /// `NotInYourRepositories` answers of `find_agent` are asked again here (TW-SY-15 step 4).
    async fn find_in_team_source(
        &self,
        folder: &TeamAgentFolder,
        id: &str,
        version: &str,
    ) -> Result<TeamAgentFind, TeamAgentError>;
    async fn agent_files(
        &self,
        ws: WorkspaceId,
        agent: AgentInstanceId,
    ) -> Result<TeamAgentFiles, TeamAgentError>;
}

/// One team workspace's folder of its team repository (TW-SY-15).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamAgentFolder {
    pub host: String,
    pub repository: String,
    pub branch: String,
    pub folder: String,
}

/// An agent's files for `agents/<format>/` (TW-SY-15; CatalogueService.md CAT-TA-4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamAgentFiles {
    /// `"ordin"` or `"apm"`.
    pub format: String,
    /// Path below `agents/<format>/` → bytes.
    pub files: Vec<(String, Vec<u8>)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TeamAgentHere {
    pub agent_instance_id: AgentInstanceId,
    pub display_name: String,
    /// None for a trial of the person's own draft (PKG_TRIAL_NOT_NAMEABLE): it stays here.
    pub identity: Option<(AgentRepositoryRef, String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TeamAgentFind {
    Present {
        agent_instance_id: AgentInstanceId,
    },
    OtherVersion {
        agent_instance_id: AgentInstanceId,
        installed_version: String,
    },
    Available,
    NotInYourRepositories,
}

/// The owner's `PKG_*` or `CAT_*` code, or a `TEAM_WS_AGENT_*` code of this crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamAgentError {
    pub code: &'static str,
    pub retryable: bool,
}

/// Ended task runs, through the program over the Session Supervisor, the Package Catalogue and the
/// Package Inspector.
#[async_trait::async_trait]
pub trait TeamRuns: Send + Sync {
    /// None when the run is not one SA-TEAM-TW-03 names.
    async fn ended_task(&self, run_id: RunId) -> Result<Option<TeamRunFacts>, TeamRunsError>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct TeamRunFacts {
    pub workspace_id: WorkspaceId,
    pub agent_instance_id: AgentInstanceId,
    pub agent_name: String,
    pub task_title: Option<String>,
    pub state: RunState,
    pub ended_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamRunsError {
    pub code: &'static str,
    pub retryable: bool,
}

/// What the service is built from (Public Interface; the team workspace amendment adds `agents`
/// and `runs`).
pub struct TeamKnowledgeDeps {
    pub journal: Arc<ordin_journal::Journal>,
    pub memory: Arc<dyn TeamMemory>,
    pub pages: Arc<dyn TeamPages>,
    pub push: Arc<dyn TeamPush>,
    pub workspaces: Arc<dyn TeamWorkspaces>,
    pub repos: Arc<dyn TeamRepos>,
    pub agents: Arc<dyn TeamAgents>,
    pub runs: Arc<dyn TeamRuns>,
    /// The TW-SY amendment (ADR-141): the workspace's workflows travel in the team folder.
    pub workflows: Arc<dyn TeamWorkflows>,
    /// TW-SY-16 (ADR-141 revision 0.99.2): the workspace's dashboards travel in the team folder.
    pub dashboards: Arc<dyn TeamDashboards>,
    /// TW-SY-31: the minutes a person chose to share travel in the team folder.
    pub minutes: Arc<dyn TeamMinutes>,
    /// `None` with `team-workspace` off: only the Git carrier exists.
    pub servers: Option<Arc<dyn TeamServers>>,
    /// `<data root>/team-knowledge`
    pub clones_dir: PathBuf,
}
