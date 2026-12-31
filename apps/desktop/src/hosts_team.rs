//! The Team Knowledge Service's traits over their owners (OrdinDesktop.md, hub-trait table row 3.41a,
//! and DSK-TW-2): each method delegates one for one, so the program adds no rule of its own.

use std::sync::Arc;

use ordin_catalogue::CatalogueService;
use ordin_identity::{CredError, IdentityService, PersonProfile};
use ordin_knowledge::{
    KnowledgeError, KnowledgeService, TeamPageFile, TeamPageImport, TeamPageImported,
};
use ordin_localisation::Localisation;
use ordin_memory_service::{MemoryError, MemoryService};
use ordin_package_catalogue::{
    AddAgentInput, AddOutcome, AgentMatch, PackageCatalogue, RemoveAgentInput,
};
use ordin_package_inspector::PackageInspector;
use ordin_projects::{
    BranchReviewRules, GitCredential, GithubAccess, GithubError, ProjectService, RepoPermission,
};
use ordin_push::{
    PublishCopyRequest, PushError, PushNotice, PushService, TeamShareProposal, TeamSyncProposal,
};
use ordin_session_supervisor::SessionSupervisor;
use ordin_team_knowledge::{
    TeamAgentError, TeamAgentFiles, TeamAgentFind, TeamAgentFolder, TeamAgentHere, TeamAgents,
    TeamDashboardError, TeamDashboardHere, TeamDashboardIn, TeamDashboards, TeamExportPage,
    TeamImportBatch, TeamImportOutcome, TeamMemory, TeamPages, TeamPush, TeamRepos, TeamRunFacts,
    TeamRuns, TeamRunsError, TeamWorkflowError, TeamWorkflowHere, TeamWorkflows, TeamWorkspaces,
    TEAM_WS_AGENT_NEEDS_IT, TEAM_WS_AGENT_PACK_MISSING, TEAM_WS_AGENT_UNSAFE,
};
use ordin_types::common::AgentRef;
use ordin_types::domain::{
    FolderAccess, FolderGrant, Grantee, PartKind, SourceLink, SourceLinkKind, WorkingCopyItem,
    Workspace,
};
use ordin_types::num::Sha256Hex;
use ordin_types::wire::workflow_file::AgentRepositoryRef;
use ordin_types::{
    AgentInstanceId, ApprovalId, CodedError, DashboardId, KnowledgePageId, MemoryFactId, PlaceId,
    PublishedCopyId, RunId, SourceLinkId, TeamGrantId, TeamShareId, WorkflowId, WorkspaceId,
};
use ordin_workspaces::{
    GrantDecision, LinkLocation, LocalFolderCopied, LocalFolderSurvey, NewPendingGrant,
    OriginReach, PendingGrant, Place, TeamDocumentFile, TeamDocumentsFolder, TeamResultFile,
    WorkspaceError, WorkspaceService,
};

pub struct DesktopTeamMemory {
    pub memory: Arc<MemoryService>,
}

#[async_trait::async_trait]
impl TeamMemory for DesktopTeamMemory {
    async fn export_team(
        &self,
        workspace_id: WorkspaceId,
        cursor: Option<String>,
    ) -> Result<TeamExportPage, MemoryError> {
        self.memory.export_team(workspace_id, cursor).await
    }
    async fn import_team(
        &self,
        workspace_id: WorkspaceId,
        batch: TeamImportBatch,
    ) -> Result<Vec<TeamImportOutcome>, MemoryError> {
        self.memory.import_team(workspace_id, batch).await
    }
    async fn forget_team_fact(
        &self,
        workspace_id: WorkspaceId,
        id: MemoryFactId,
    ) -> Result<(), MemoryError> {
        self.memory.forget_team_fact(workspace_id, id).await
    }
    async fn held_for_check(
        &self,
        workspace_id: WorkspaceId,
    ) -> Result<Vec<MemoryFactId>, MemoryError> {
        self.memory.held_for_check(workspace_id).await
    }
}

pub struct DesktopTeamPages {
    pub knowledge: Arc<KnowledgeService>,
}

#[async_trait::async_trait]
impl TeamPages for DesktopTeamPages {
    async fn export_team_pages(
        &self,
        workspace_id: WorkspaceId,
    ) -> Result<Vec<TeamPageFile>, KnowledgeError> {
        self.knowledge.export_team_pages(workspace_id).await
    }
    async fn import_team_page(
        &self,
        workspace_id: WorkspaceId,
        page: TeamPageImport,
    ) -> Result<TeamPageImported, KnowledgeError> {
        self.knowledge.import_team_page(workspace_id, page).await
    }
    async fn remove_team_page(
        &self,
        workspace_id: WorkspaceId,
        page_id: KnowledgePageId,
    ) -> Result<(), KnowledgeError> {
        self.knowledge.remove_team_page(workspace_id, page_id).await
    }
}

pub struct DesktopTeamPush {
    pub push: Arc<PushService>,
}

#[async_trait::async_trait]
impl TeamPush for DesktopTeamPush {
    async fn propose_team_share(&self, p: TeamShareProposal) -> Result<ApprovalId, PushError> {
        self.push.propose_team_share(p).await
    }
    async fn resend_team_share(
        &self,
        share_id: TeamShareId,
        commit: String,
    ) -> Result<(), PushError> {
        self.push.resend_team_share(share_id, commit).await
    }
    async fn withdraw_team_share(&self, share_id: TeamShareId) -> Result<(), PushError> {
        self.push.withdraw_team_share(share_id).await
    }
    fn subscribe(&self) -> tokio::sync::broadcast::Receiver<PushNotice> {
        self.push.subscribe()
    }
    // spec: ordin-desktop/components/OrdinDesktop#DSK-TW-2
    async fn publish_result(&self, req: PublishCopyRequest) -> Result<PublishedCopyId, PushError> {
        self.push.publish_copy(req).await
    }
    // spec: ordin-desktop/components/OrdinDesktop#DSK-TW-SY-1
    async fn record_team_sync_consent(&self, p: TeamSyncProposal) -> Result<ApprovalId, PushError> {
        self.push.record_team_sync_consent(p).await
    }
    async fn publish_result_standing(
        &self,
        req: PublishCopyRequest,
        standing: ApprovalId,
    ) -> Result<PublishedCopyId, PushError> {
        self.push.publish_copy_standing(req, standing).await
    }
    // spec: ordin-desktop/components/PushService#PSH-SY-2
    async fn propose_team_sync(&self, p: TeamSyncProposal) -> Result<ApprovalId, PushError> {
        self.push.propose_team_sync(p).await
    }
    async fn withdraw_team_sync(&self, ws: WorkspaceId) -> Result<(), PushError> {
        self.push.withdraw_team_sync(ws).await
    }
    async fn standing_approved(&self, standing: ApprovalId) -> bool {
        self.push.standing_approved(standing).await
    }
}

pub struct DesktopTeamWorkspaces {
    pub workspaces: Arc<WorkspaceService>,
}

#[async_trait::async_trait]
impl TeamWorkspaces for DesktopTeamWorkspaces {
    async fn get(&self, id: WorkspaceId) -> Result<Workspace, WorkspaceError> {
        self.workspaces.get(id).await
    }
    async fn source_links(&self, id: WorkspaceId) -> Result<Vec<SourceLink>, WorkspaceError> {
        self.workspaces.source_links(id).await
    }
    async fn add_link(
        &self,
        id: WorkspaceId,
        location: LinkLocation,
        display_name: Option<String>,
    ) -> Result<SourceLink, WorkspaceError> {
        self.workspaces.add_link(id, location, display_name).await
    }
    fn opened(&self) -> tokio::sync::broadcast::Receiver<WorkspaceId> {
        self.workspaces.opened()
    }
    fn deleted(&self) -> tokio::sync::broadcast::Receiver<WorkspaceId> {
        self.workspaces.deleted()
    }
    fn links_removed(&self) -> tokio::sync::broadcast::Receiver<(WorkspaceId, SourceLinkId)> {
        self.workspaces.links_removed()
    }
    async fn create(&self, name: String) -> Result<Workspace, WorkspaceError> {
        self.workspaces.create(name).await
    }
    async fn rename(&self, id: WorkspaceId, name: String) -> Result<Workspace, WorkspaceError> {
        self.workspaces.rename(id, name).await
    }
    async fn principles(
        &self,
        id: WorkspaceId,
    ) -> Result<ordin_workspaces::WorkspacePrinciples, WorkspaceError> {
        self.workspaces.principles(id).await
    }
    // spec: ordin-desktop/components/WorkspaceService#WS-CC-7
    async fn team_repositories(
        &self,
        id: WorkspaceId,
    ) -> Result<Vec<ordin_workspaces::TeamRepository>, WorkspaceError> {
        self.workspaces.team_repositories(id).await
    }
    // spec: ordin-desktop/components/WorkspaceService#WS-PR-8
    async fn set_shared_principles(
        &self,
        id: WorkspaceId,
        principles: Vec<String>,
        boundaries: Vec<String>,
    ) -> Result<ordin_workspaces::WorkspacePrinciples, WorkspaceError> {
        self.workspaces
            .set_shared_principles(id, principles, boundaries)
            .await
    }
    async fn move_to_bin(&self, id: WorkspaceId) -> Result<Workspace, WorkspaceError> {
        self.workspaces.move_to_bin(id).await
    }
    async fn delete_from_bin(&self, id: WorkspaceId) -> Result<(), WorkspaceError> {
        self.workspaces.delete_from_bin(id).await
    }
    async fn remove_link(&self, link: SourceLinkId) -> Result<(), WorkspaceError> {
        self.workspaces.remove_link(link).await
    }
    async fn working_copy_items(
        &self,
        link: SourceLinkId,
    ) -> Result<Vec<WorkingCopyItem>, WorkspaceError> {
        self.workspaces.working_copy_items(link).await
    }
    async fn grants(&self, id: WorkspaceId) -> Result<Vec<FolderGrant>, WorkspaceError> {
        self.workspaces.grants(id).await
    }
    async fn set_grant(
        &self,
        id: WorkspaceId,
        grantee: Grantee,
        place_id: PlaceId,
        access: Option<FolderAccess>,
    ) -> Result<Option<FolderGrant>, WorkspaceError> {
        self.workspaces
            .set_grant(id, grantee, place_id, access)
            .await
    }
    async fn check_origin(
        &self,
        kind: SourceLinkKind,
        origin_location: &str,
    ) -> Result<OriginReach, WorkspaceError> {
        self.workspaces.check_origin(kind, origin_location).await
    }
    async fn add_link_from_origin(
        &self,
        id: WorkspaceId,
        kind: SourceLinkKind,
        origin_location: &str,
        display_name: &str,
    ) -> Result<SourceLink, WorkspaceError> {
        self.workspaces
            .add_link_from_origin(id, kind, origin_location, display_name)
            .await
    }
    async fn make_results_folder(&self, id: WorkspaceId) -> Result<Place, WorkspaceError> {
        self.workspaces.make_results_folder(id).await
    }
    async fn results_folder(&self, id: WorkspaceId) -> Result<Option<PlaceId>, WorkspaceError> {
        self.workspaces.results_folder(id).await
    }
    async fn results_of_run(
        &self,
        id: WorkspaceId,
        run_id: RunId,
    ) -> Result<Vec<String>, WorkspaceError> {
        self.workspaces.results_of_run(id, run_id).await
    }
    async fn unsent_results(&self, id: WorkspaceId) -> Result<Vec<TeamResultFile>, WorkspaceError> {
        self.workspaces.unsent_results(id).await
    }
    async fn read_result(&self, id: WorkspaceId, path: &str) -> Result<Vec<u8>, WorkspaceError> {
        self.workspaces.read_result(id, path).await
    }
    async fn store_team_result(
        &self,
        id: WorkspaceId,
        path: &str,
        bytes: Vec<u8>,
    ) -> Result<Sha256Hex, WorkspaceError> {
        self.workspaces.store_team_result(id, path, bytes).await
    }
    async fn remove_team_result(&self, id: WorkspaceId, path: &str) -> Result<(), WorkspaceError> {
        self.workspaces.remove_team_result(id, path).await
    }
    async fn mark_results_sent(
        &self,
        id: WorkspaceId,
        sent: Vec<(String, Sha256Hex)>,
    ) -> Result<(), WorkspaceError> {
        self.workspaces.mark_results_sent(id, sent).await
    }
    async fn keep_both_results(
        &self,
        id: WorkspaceId,
        path: &str,
        theirs: Vec<u8>,
        mine_to: &str,
    ) -> Result<Sha256Hex, WorkspaceError> {
        self.workspaces
            .keep_both_results(id, path, theirs, mine_to)
            .await
    }
    async fn record_pending_grant(
        &self,
        g: NewPendingGrant,
    ) -> Result<PendingGrant, WorkspaceError> {
        self.workspaces.record_pending_grant(g).await
    }
    async fn pending_grants(&self, id: WorkspaceId) -> Result<Vec<PendingGrant>, WorkspaceError> {
        self.workspaces.pending_grants(id).await
    }
    async fn decide_pending_grant(
        &self,
        grant: TeamGrantId,
        decision: GrantDecision,
    ) -> Result<PendingGrant, WorkspaceError> {
        self.workspaces.decide_pending_grant(grant, decision).await
    }
    async fn end_team(&self, id: WorkspaceId) -> Result<(), WorkspaceError> {
        self.workspaces.end_team(id).await
    }
    // spec: ordin-desktop/components/OrdinDesktop#DSK-TW-2
    async fn resolve_origin(
        &self,
        kind: SourceLinkKind,
        origin_location: &str,
    ) -> Result<LinkLocation, WorkspaceError> {
        self.workspaces.resolve_origin(kind, origin_location).await
    }
    // spec: ordin-desktop/components/OrdinDesktop#DSK-TW-SY-1
    async fn survey_local_folder(
        &self,
        id: WorkspaceId,
        link: SourceLinkId,
    ) -> Result<LocalFolderSurvey, WorkspaceError> {
        self.workspaces.survey_local_folder(id, link).await
    }
    async fn copy_local_folder(
        &self,
        id: WorkspaceId,
        link: SourceLinkId,
        key: &str,
    ) -> Result<LocalFolderCopied, WorkspaceError> {
        self.workspaces.copy_local_folder(id, link, key).await
    }
    async fn make_team_documents_folder(
        &self,
        id: WorkspaceId,
        key: &str,
        name: &str,
    ) -> Result<Place, WorkspaceError> {
        self.workspaces
            .make_team_documents_folder(id, key, name)
            .await
    }
    async fn team_documents_folders(
        &self,
        id: WorkspaceId,
    ) -> Result<Vec<TeamDocumentsFolder>, WorkspaceError> {
        self.workspaces.team_documents_folders(id).await
    }
    async fn unsent_documents(
        &self,
        id: WorkspaceId,
    ) -> Result<Vec<TeamDocumentFile>, WorkspaceError> {
        self.workspaces.unsent_documents(id).await
    }
    async fn read_document(
        &self,
        id: WorkspaceId,
        key: &str,
        path: &str,
    ) -> Result<Vec<u8>, WorkspaceError> {
        self.workspaces.read_document(id, key, path).await
    }
    async fn store_team_document(
        &self,
        id: WorkspaceId,
        key: &str,
        path: &str,
        bytes: Vec<u8>,
    ) -> Result<Sha256Hex, WorkspaceError> {
        self.workspaces
            .store_team_document(id, key, path, bytes)
            .await
    }
    async fn remove_team_document(
        &self,
        id: WorkspaceId,
        key: &str,
        path: &str,
    ) -> Result<(), WorkspaceError> {
        self.workspaces.remove_team_document(id, key, path).await
    }
    async fn mark_documents_sent(
        &self,
        id: WorkspaceId,
        sent: Vec<(String, String, Sha256Hex)>,
    ) -> Result<(), WorkspaceError> {
        self.workspaces.mark_documents_sent(id, sent).await
    }
}

/// A team workspace's dashboards over the Journal (OrdinDesktop.md DSK-TW-SY-5).
pub struct DesktopTeamDashboards {
    pub journal: Arc<ordin_journal::Journal>,
}

/// The Journal's code, unchanged (DSK-TW-SY-5).
fn dashboard_error(e: ordin_journal::JournalError) -> TeamDashboardError {
    TeamDashboardError {
        code: e.code(),
        retryable: e.retryable(),
    }
}

// spec: ordin-desktop/components/OrdinDesktop#DSK-TW-SY-5
#[async_trait::async_trait]
impl TeamDashboards for DesktopTeamDashboards {
    /// Every dashboard of the workspace with its newest report (JA-TD-3); a report made here comes
    /// with `refreshed_by` empty, which the Team Knowledge Service fills (TW-SY-16 step 2).
    async fn list(&self, ws: WorkspaceId) -> Result<Vec<TeamDashboardHere>, TeamDashboardError> {
        let mut out = Vec::new();
        let mut cursor = None;
        loop {
            let page = self
                .journal
                .list_dashboards(ws, cursor)
                .await
                .map_err(dashboard_error)?;
            for d in page.items {
                let newest = self
                    .journal
                    .newest_dashboard_report(d.id)
                    .await
                    .map_err(dashboard_error)?;
                out.push(TeamDashboardHere {
                    dashboard_id: d.id,
                    name: d.name,
                    made_by: d.made_by,
                    inputs: d.inputs,
                    newest,
                });
            }
            match page.next_cursor {
                Some(next) => cursor = Some(next),
                None => return Ok(out),
            }
        }
    }

    async fn keep(
        &self,
        ws: WorkspaceId,
        dashboard: Option<DashboardId>,
        file: TeamDashboardIn,
    ) -> Result<DashboardId, TeamDashboardError> {
        self.journal
            .keep_team_dashboard(
                ws,
                dashboard,
                file.name,
                file.made_by,
                file.inputs,
                file.report,
            )
            .await
            .map(|d| d.id)
            .map_err(dashboard_error)
    }

    async fn remove(&self, dashboard: DashboardId) -> Result<(), TeamDashboardError> {
        self.journal
            .remove_dashboard(dashboard)
            .await
            .map_err(dashboard_error)
    }
}

/// A team workspace's minutes over the Journal (OrdinDesktop.md DSK-TW-SY-6).
pub struct DesktopTeamMinutes {
    pub journal: Arc<ordin_journal::Journal>,
}

/// The Journal's code, unchanged (DSK-TW-SY-6).
fn minutes_error(e: ordin_journal::JournalError) -> ordin_team_knowledge::TeamMinutesError {
    ordin_team_knowledge::TeamMinutesError {
        code: e.code(),
        retryable: e.retryable(),
    }
}

// spec: ordin-desktop/components/OrdinDesktop#DSK-TW-SY-6
#[async_trait::async_trait]
impl ordin_team_knowledge::TeamMinutes for DesktopTeamMinutes {
    async fn list(
        &self,
        ws: WorkspaceId,
    ) -> Result<Vec<ordin_team_knowledge::TeamMinutesHere>, ordin_team_knowledge::TeamMinutesError>
    {
        let mut out = Vec::new();
        let mut cursor = None;
        loop {
            let page = self
                .journal
                .list_minutes(ws, cursor)
                .await
                .map_err(minutes_error)?;
            for s in page.items {
                if let Some(m) = self.journal.minutes(s.id).await.map_err(minutes_error)? {
                    out.push(ordin_team_knowledge::TeamMinutesHere {
                        minutes_id: m.id,
                        title: m.title,
                        source: m.source,
                        source_name: m.source_name,
                        body: m.body,
                        kept_at: m.kept_at,
                        edited_at: m.edited_at,
                    });
                }
            }
            match page.next_cursor {
                Some(next) => cursor = Some(next),
                None => return Ok(out),
            }
        }
    }

    async fn keep(
        &self,
        ws: WorkspaceId,
        existing: Option<ordin_types::MinutesId>,
        file: ordin_team_knowledge::TeamMinutesFile,
    ) -> Result<ordin_types::MinutesId, ordin_team_knowledge::TeamMinutesError> {
        if let Some(id) = existing {
            let current = self
                .journal
                .minutes(id)
                .await
                .map_err(minutes_error)?
                .ok_or(ordin_team_knowledge::TeamMinutesError {
                    code: "JRNL_NOT_FOUND",
                    retryable: false,
                })?;
            self.journal
                .update_minutes_body(id, file.body, current.revision)
                .await
                .map_err(minutes_error)?;
            return Ok(id);
        }
        self.journal
            .keep_minutes(ordin_journal::NewMinutes {
                workspace_id: ws,
                title: file.title,
                source: file.source,
                source_name: file.source_name,
                body: file.body,
                recording: None,
                run_id: None,
            })
            .await
            .map(|m| m.id)
            .map_err(minutes_error)
    }

    async fn remove(
        &self,
        minutes: ordin_types::MinutesId,
    ) -> Result<(), ordin_team_knowledge::TeamMinutesError> {
        self.journal
            .remove_minutes(minutes)
            .await
            .map_err(minutes_error)
    }
}

/// A team workspace's workflows over the Ordin Host's `workflows.*` (OrdinDesktop.md DSK-TW-SY-1;
/// OrdinHost.md OH-TW-SY-1).
pub struct DesktopTeamWorkflows {
    pub host: Arc<ordin_host::OrdinHost>,
}

/// The largest workflow file the Ordin Host reads (OrdinHost.md step 26.2).
const WORKFLOW_FILE_MAX_BYTES: usize = 262_144;

/// The Ordin Host's code, unchanged.
fn workflow_error<E: CodedError>(e: E) -> TeamWorkflowError {
    TeamWorkflowError {
        code: e.code(),
        retryable: e.retryable(),
    }
}

fn file_refused(code: &'static str) -> TeamWorkflowError {
    TeamWorkflowError {
        code,
        retryable: false,
    }
}

/// Step 26.2's reading of a team folder's file: the restricted YAML profile, then the format.
// spec: ordin-desktop/components/OrdinDesktop#DSK-TW-SY-1
fn read_team_workflow(yaml: &str) -> Result<ordin_types::wire::WorkflowFile, TeamWorkflowError> {
    let value: serde_json::Value =
        ordin_types::yaml::read_restricted(yaml, WORKFLOW_FILE_MAX_BYTES).map_err(|e| {
            match e.code() {
                "YAML_TOO_LARGE" => file_refused("WFF_FILE_TOO_LARGE"),
                _ => file_refused("WFF_FILE_MALFORMED"),
            }
        })?;
    let format = value
        .as_object()
        .ok_or(file_refused("WFF_FILE_MALFORMED"))?
        .get("format")
        .and_then(serde_json::Value::as_i64);
    match format {
        Some(f) if f > 3 => Err(file_refused("WFF_FORMAT_NEWER")),
        Some(3) => serde_json::from_value(value).map_err(|_| file_refused("WFF_FILE_MALFORMED")),
        // A team folder holds only what step 25 writes, format 3.
        _ => Err(file_refused("WFF_FORMAT_UNSUPPORTED")),
    }
}

#[async_trait::async_trait]
impl TeamWorkflows for DesktopTeamWorkflows {
    // spec: ordin-desktop/components/OrdinHost#OH-TW-SY-1
    async fn list(&self, ws: WorkspaceId) -> Result<Vec<TeamWorkflowHere>, TeamWorkflowError> {
        let mut out = Vec::new();
        let mut cursor = None;
        loop {
            let page = self
                .host
                .workflows_list(ws, cursor)
                .await
                .map_err(workflow_error)?;
            out.extend(page.items.into_iter().filter_map(|w| {
                w.latest_version.map(|latest_version| TeamWorkflowHere {
                    workflow_id: w.workflow_id,
                    name: w.name,
                    latest_version,
                })
            }));
            match page.next_cursor {
                Some(next) => cursor = Some(next),
                None => return Ok(out),
            }
        }
    }
    async fn export(
        &self,
        workflow: WorkflowId,
        version: u32,
    ) -> Result<String, TeamWorkflowError> {
        let (_, yaml) = self
            .host
            .workflows_export(workflow, version)
            .await
            .map_err(workflow_error)?;
        Ok(yaml)
    }
    async fn take(
        &self,
        ws: WorkspaceId,
        existing: Option<WorkflowId>,
        yaml: String,
        change_note: String,
    ) -> Result<(WorkflowId, u32), TeamWorkflowError> {
        let file = read_team_workflow(&yaml)?;
        match existing {
            None => {
                let (id, _) = self
                    .host
                    .workflows_import(ws, "team.workflow.yaml".to_owned(), yaml)
                    .await
                    .map_err(workflow_error)?;
                let version = self
                    .host
                    .workflows_save(id, None, file, change_note)
                    .await
                    .map_err(workflow_error)?;
                Ok((id, version))
            }
            Some(id) => {
                let latest = self
                    .host
                    .workflows_get(id, None)
                    .await
                    .map_err(workflow_error)?
                    .versions
                    .first()
                    .map(|v| v.version);
                let version = self
                    .host
                    .workflows_save(id, latest, file, change_note)
                    .await
                    .map_err(workflow_error)?;
                Ok((id, version))
            }
        }
    }
    async fn remove(&self, workflow: WorkflowId) -> Result<(), TeamWorkflowError> {
        self.host
            .workflows_remove(workflow, true)
            .await
            .map_err(workflow_error)
    }
}

pub struct DesktopTeamRepos {
    pub projects: Arc<ProjectService>,
    pub identity: Arc<IdentityService>,
}

#[async_trait::async_trait]
impl TeamRepos for DesktopTeamRepos {
    async fn git_credentials(&self, host: &str) -> Result<GitCredential, GithubError> {
        GithubAccess::git_credentials(self.projects.as_ref(), host).await
    }
    async fn repository_permission(
        &self,
        host: &str,
        repository: &str,
    ) -> Result<RepoPermission, GithubError> {
        GithubAccess::repository_permission(self.projects.as_ref(), host, repository).await
    }
    async fn default_branch(&self, host: &str, repository: &str) -> Result<String, GithubError> {
        GithubAccess::default_branch(self.projects.as_ref(), host, repository).await
    }
    async fn branch_review_rules(
        &self,
        host: &str,
        repository: &str,
        branch: &str,
    ) -> Result<BranchReviewRules, GithubError> {
        GithubAccess::branch_review_rules(self.projects.as_ref(), host, repository, branch).await
    }
    async fn review_head(
        &self,
        host: &str,
        repository: &str,
        number: u64,
    ) -> Result<String, GithubError> {
        GithubAccess::pull_request(self.projects.as_ref(), host, repository, number)
            .await
            .map(|v| v.head)
    }
    async fn close_review(
        &self,
        host: &str,
        repository: &str,
        number: u64,
    ) -> Result<(), GithubError> {
        GithubAccess::close(self.projects.as_ref(), host, repository, number).await
    }
    async fn delete_branch(
        &self,
        host: &str,
        repository: &str,
        branch: &str,
    ) -> Result<(), GithubError> {
        GithubAccess::delete_branch(self.projects.as_ref(), host, repository, branch).await
    }
    async fn person(&self) -> Result<PersonProfile, CredError> {
        self.identity.person().await
    }
}

/// `TeamAgents` over the Package Catalogue and the Catalogue Service (DSK-TW-2).
pub struct DesktopTeamAgents {
    pub packages: Arc<PackageCatalogue>,
    pub catalogue: Arc<CatalogueService>,
    pub projects: Arc<ProjectService>,
    pub localisation: Arc<Localisation>,
}

fn agent_error<E: CodedError>(e: E) -> TeamAgentError {
    TeamAgentError {
        code: e.code(),
        retryable: e.retryable(),
    }
}

fn team_source(f: &TeamAgentFolder) -> ordin_catalogue::TeamAgentSource {
    ordin_catalogue::TeamAgentSource {
        host: f.host.clone(),
        repository: f.repository.clone(),
        branch: f.branch.clone(),
        folder: f.folder.clone(),
    }
}

impl DesktopTeamAgents {
    /// The WorkspaceProfile part: at `version`, else at any version.
    async fn part(
        &self,
        repository: &AgentRepositoryRef,
        id: &str,
        version: &str,
    ) -> Result<Option<ordin_types::PartId>, TeamAgentError> {
        let Some(repo) = self
            .catalogue
            .repository_by_ref(repository)
            .await
            .map_err(agent_error)?
        else {
            return Ok(None);
        };
        if let Ok(view) = self
            .catalogue
            .find_part(repo.id, PartKind::WorkspaceProfile, id, Some(version))
            .await
        {
            return Ok(Some(view.part.id));
        }
        Ok(self
            .catalogue
            .find_part(repo.id, PartKind::WorkspaceProfile, id, None)
            .await
            .ok()
            .map(|v| v.part.id))
    }
}

#[async_trait::async_trait]
impl TeamAgents for DesktopTeamAgents {
    async fn agents_in_workspace(
        &self,
        ws: WorkspaceId,
    ) -> Result<Vec<TeamAgentHere>, TeamAgentError> {
        let agents = self
            .packages
            .agents_in_workspace(ws)
            .await
            .map_err(agent_error)?;
        let mut out = Vec::with_capacity(agents.len());
        for a in agents {
            let identity = match self.packages.agent_identity(a.agent_instance_id).await {
                Ok((repository, id, version, _)) => Some((repository, id, version)),
                Err(e) if e.code() == "PKG_TRIAL_NOT_NAMEABLE" => None,
                Err(e) => return Err(agent_error(e)),
            };
            out.push(TeamAgentHere {
                agent_instance_id: a.agent_instance_id,
                display_name: a.display_name,
                identity,
            });
        }
        Ok(out)
    }

    async fn find_agent(
        &self,
        ws: WorkspaceId,
        repository: &AgentRepositoryRef,
        id: &str,
        version: &str,
    ) -> Result<TeamAgentFind, TeamAgentError> {
        match self
            .packages
            .match_workflow_agent(ws, repository, id, version)
            .await
            .map_err(agent_error)?
        {
            AgentMatch::Present {
                agent_instance_id, ..
            } => Ok(TeamAgentFind::Present { agent_instance_id }),
            AgentMatch::OtherVersion {
                agent_instance_id,
                installed_version,
                ..
            } => Ok(TeamAgentFind::OtherVersion {
                agent_instance_id,
                installed_version,
            }),
            AgentMatch::Missing => Ok(match self.part(repository, id, version).await? {
                Some(_) => TeamAgentFind::Available,
                None => TeamAgentFind::NotInYourRepositories,
            }),
        }
    }

    async fn add_agent(
        &self,
        ws: WorkspaceId,
        repository: &AgentRepositoryRef,
        id: &str,
        version: &str,
    ) -> Result<AgentInstanceId, TeamAgentError> {
        let part = self
            .part(repository, id, version)
            .await?
            .ok_or(TeamAgentError {
                code: "CAT_PART_UNKNOWN",
                retryable: false,
            })?;
        // As the Service API fills `agents.add`: the workspace's languages and the interface locale.
        let workspace_languages = self
            .projects
            .workspace_languages(ws)
            .await
            .map_err(agent_error)?;
        let input = AddAgentInput {
            workspace_id: ws,
            agent: part,
            workspace_languages,
            interface_locale: self.localisation.active().locale,
            choices: Vec::new(),
        };
        match self.packages.add(input).await.map_err(agent_error)? {
            AddOutcome::Ready { agent } => Ok(agent.instance.id),
            AddOutcome::Unsafe => Err(TeamAgentError {
                code: TEAM_WS_AGENT_UNSAFE,
                retryable: false,
            }),
            AddOutcome::NeedsItApproval { .. } => Err(TeamAgentError {
                code: TEAM_WS_AGENT_NEEDS_IT,
                retryable: false,
            }),
            AddOutcome::PackMissing { .. } => Err(TeamAgentError {
                code: TEAM_WS_AGENT_PACK_MISSING,
                retryable: false,
            }),
        }
    }

    async fn remove_agent(
        &self,
        ws: WorkspaceId,
        agent: AgentInstanceId,
    ) -> Result<(), TeamAgentError> {
        self.packages
            .remove(RemoveAgentInput {
                agent_instance_id: agent,
                workspace_id: Some(ws),
            })
            .await
            .map_err(agent_error)
    }

    // spec: ordin-desktop/components/OrdinDesktop#DSK-TW-SY-4
    async fn add_team_source(&self, f: &TeamAgentFolder) -> Result<(), TeamAgentError> {
        self.catalogue
            .add_team_source(team_source(f))
            .await
            .map(|_| ())
            .map_err(agent_error)
    }

    // spec: ordin-desktop/components/OrdinDesktop#DSK-TW-SY-4
    async fn remove_team_source(&self, f: &TeamAgentFolder) -> Result<(), TeamAgentError> {
        self.catalogue
            .remove_team_source(team_source(f))
            .await
            .map_err(agent_error)
    }

    // spec: ordin-desktop/components/OrdinDesktop#DSK-TW-SY-4
    async fn refresh_team_source(&self, f: &TeamAgentFolder) -> Result<(), TeamAgentError> {
        let reference = AgentRepositoryRef::Address(team_source(f).address());
        let Some(repo) = self
            .catalogue
            .repository_by_ref(&reference)
            .await
            .map_err(agent_error)?
        else {
            return Err(TeamAgentError {
                code: "CAT_REPOSITORY_UNKNOWN",
                retryable: false,
            });
        };
        self.catalogue
            .fetch_now(Some(repo.id))
            .await
            .map(|_| ())
            .map_err(agent_error)
    }

    // spec: ordin-desktop/components/OrdinDesktop#DSK-TW-SY-4
    async fn find_in_team_source(
        &self,
        f: &TeamAgentFolder,
        id: &str,
        version: &str,
    ) -> Result<TeamAgentFind, TeamAgentError> {
        let reference = AgentRepositoryRef::Address(team_source(f).address());
        Ok(match self.part(&reference, id, version).await? {
            Some(_) => TeamAgentFind::Available,
            None => TeamAgentFind::NotInYourRepositories,
        })
    }

    // spec: ordin-desktop/components/OrdinDesktop#DSK-TW-SY-4
    async fn agent_files(
        &self,
        _ws: WorkspaceId,
        agent: AgentInstanceId,
    ) -> Result<TeamAgentFiles, TeamAgentError> {
        let (repository, id, version, _) = self
            .packages
            .agent_identity(agent)
            .await
            .map_err(agent_error)?;
        let part = self
            .part(&repository, &id, &version)
            .await?
            .ok_or(TeamAgentError {
                code: "CAT_PART_UNKNOWN",
                retryable: false,
            })?;
        let files = self
            .catalogue
            .agent_files(part)
            .await
            .map_err(agent_error)?;
        let format = match files.format {
            ordin_types::domain::agents::AgentFormat::Ordin => "ordin",
            ordin_types::domain::agents::AgentFormat::Apm => "apm",
        };
        Ok(TeamAgentFiles {
            format: format.to_owned(),
            files: files.files.0.into_iter().collect(),
        })
    }
}

/// `TeamRuns` over the Session Supervisor, the Package Catalogue and the Package Inspector
/// (DSK-TW-2; SA-TEAM-TW-03 and SA-TEAM-TW-04).
pub struct DesktopTeamRuns {
    pub supervisor: Arc<SessionSupervisor>,
    pub packages: Arc<PackageCatalogue>,
    pub inspector: Arc<PackageInspector>,
}

#[async_trait::async_trait]
impl TeamRuns for DesktopTeamRuns {
    async fn ended_task(&self, run_id: RunId) -> Result<Option<TeamRunFacts>, TeamRunsError> {
        let view = self
            .supervisor
            .get(run_id)
            .await
            .map_err(|e| TeamRunsError {
                code: e.code(),
                retryable: e.retryable(),
            })?;
        let (Some(task), AgentRef::AgentInstance { agent_instance_id }) =
            (view.task.as_ref(), view.run.agent)
        else {
            return Ok(None);
        };
        let Some(ended_at) = view.run.ended_at else {
            return Ok(None);
        };
        let agent = self
            .packages
            .get(agent_instance_id)
            .await
            .map_err(|e| TeamRunsError {
                code: e.code(),
                retryable: e.retryable(),
            })?;
        let task_title = match &task.command {
            Some(command) => self
                .inspector
                .directory(view.workspace_id)
                .await
                .ok()
                .and_then(|entries| {
                    entries
                        .into_iter()
                        .find(|e| e.agent_instance_id == agent_instance_id)
                        .and_then(|e| e.tasks.into_iter().find(|t| &t.name == command))
                        .and_then(|t| t.title)
                }),
            None => None,
        }
        // SA-TEAM-TW-04, amended 2026-12-15: a task with no command title is named by what was asked.
        .or_else(|| task.summary.clone().filter(|s| !s.trim().is_empty()));
        Ok(Some(TeamRunFacts {
            workspace_id: view.workspace_id,
            agent_instance_id,
            agent_name: agent.instance.display_name,
            task_title,
            state: view.run.state,
            ended_at,
        }))
    }
}
