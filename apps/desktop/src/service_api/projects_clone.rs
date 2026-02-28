//! The six clone commands (ServiceApi.md SVC-CL-1 to SVC-CL-7 of the 2026-02-28 clone amendment;
//! ProjectService.md PRJ-CL-1 to PRJ-CL-9): a GitHub repository downloaded to this computer, and
//! the checks that read workspaces, which the Project Service does not.

use std::path::{Path, PathBuf};

use ordin_service_api::commands::projects::{
    CloneId, CloneProgress, CloneRemovalFacts, CloneState, ProjectsCancelCloneInput,
    ProjectsCloneProgressInput, ProjectsCloneRemovalFactsInput, ProjectsDeleteDownloadedCopyInput,
    ProjectsRemoteBranchesInput, ProjectsStartCloneInput, ProjectsStartCloneResult, RemoteBranches,
};
use ordin_service_api::{Done, ServiceError};
use ordin_types::domain::{SourceLink, SourceLinkKind};
use ordin_workspaces::WorkspaceListFilter;

use super::DesktopServiceApi;

/// `PROJ_CLONE_STILL_LINKED` (ErrorHandling.md EH-CL-1; owner: the Service API).
const STILL_LINKED: &str = "PROJ_CLONE_STILL_LINKED";

/// The owner's clone id from its text; text that is not one is an unknown clone.
fn owner_id(id: &CloneId) -> Result<ordin_projects::CloneId, ordin_projects::ProjectError> {
    id.0.parse()
        .map(ordin_projects::CloneId)
        .map_err(|_| ordin_projects::ProjectError::CloneUnknown)
}

fn plain(path: &str) -> PathBuf {
    ordin_types::paths::plain_form(PathBuf::from(path))
}

impl DesktopServiceApi {
    // spec: ordin-desktop/components/ServiceApi#SVC-CL-1
    pub(super) async fn projects_remote_branches(
        &self,
        input: ProjectsRemoteBranchesInput,
    ) -> Result<RemoteBranches, ServiceError> {
        let m = self.handle(&self.modules.projects)?;
        let out = m
            .remote_branches(&input.address)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(out)
    }

    // spec: ordin-desktop/components/ServiceApi#SVC-CL-2
    pub(super) async fn projects_start_clone(
        &self,
        input: ProjectsStartCloneInput,
    ) -> Result<ProjectsStartCloneResult, ServiceError> {
        let m = self.handle(&self.modules.projects)?;
        let parent = input.parent.filter(|p| !p.is_empty()).map(PathBuf::from);
        let id = m
            .start_clone(&input.address, &input.branch, parent)
            .await
            .map_err(|e| self.module_error(e))?;
        Ok(ProjectsStartCloneResult {
            clone_id: CloneId(id.0.to_string()),
        })
    }

    // spec: ordin-desktop/components/ServiceApi#SVC-CL-3
    pub(super) fn projects_clone_progress(
        &self,
        input: ProjectsCloneProgressInput,
    ) -> Result<CloneProgress, ServiceError> {
        let m = self.handle(&self.modules.projects)?;
        let id = owner_id(&input.clone_id).map_err(|e| self.module_error(e))?;
        let p = m.clone_progress(id).map_err(|e| self.module_error(e))?;
        let state = match p.state {
            ordin_projects::CloneState::Running => CloneState::Running,
            ordin_projects::CloneState::Done => CloneState::Done,
            ordin_projects::CloneState::Failed => CloneState::Failed,
            ordin_projects::CloneState::Cancelled => CloneState::Cancelled,
        };
        Ok(CloneProgress {
            state,
            received_objects: p.received_objects,
            total_objects: p.total_objects,
            received_bytes: p.received_bytes,
            path: p.path,
            existing: p.existing,
            error: p.error.map(|e| self.module_error(e)),
        })
    }

    // spec: ordin-desktop/components/ServiceApi#SVC-CL-3
    pub(super) fn projects_cancel_clone(
        &self,
        input: ProjectsCancelCloneInput,
    ) -> Result<Done, ServiceError> {
        let m = self.handle(&self.modules.projects)?;
        let id = owner_id(&input.clone_id).map_err(|e| self.module_error(e))?;
        m.cancel_clone(id).map_err(|e| self.module_error(e))?;
        Ok(Done {})
    }

    /// Every link of every workspace `filter` names.
    async fn links_of(&self, filter: WorkspaceListFilter) -> Result<Vec<SourceLink>, ServiceError> {
        let w = self.handle(&self.modules.workspaces)?;
        let mut links = Vec::new();
        for workspace in w.list(filter).await.map_err(|e| self.module_error(e))? {
            links.extend(
                w.source_links(workspace.id)
                    .await
                    .map_err(|e| self.module_error(e))?,
            );
        }
        Ok(links)
    }

    // spec: ordin-desktop/components/ServiceApi#SVC-CL-4
    pub(super) async fn projects_clone_removal_facts(
        &self,
        input: ProjectsCloneRemovalFactsInput,
    ) -> Result<CloneRemovalFacts, ServiceError> {
        let mut links = self.links_of(WorkspaceListFilter::NotInBin).await?;
        links.extend(self.links_of(WorkspaceListFilter::InBin).await?);
        let link = links
            .into_iter()
            .find(|link| link.id == input.source_link_id)
            .ok_or_else(|| self.refuse("WS_LINK_NOT_FOUND", None))?;
        if link.kind != SourceLinkKind::GitRepositoryFolder {
            return Ok(CloneRemovalFacts {
                downloaded_by_ordin: false,
                uncommitted_files: 0,
                unpushed_commits: 0,
                stashes: 0,
            });
        }
        let m = self.handle(&self.modules.projects)?;
        let facts = m
            .clone_removal_facts(Path::new(&link.origin_location))
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(facts)
    }

    // spec: ordin-desktop/components/ServiceApi#SVC-CL-5
    pub(super) async fn projects_delete_downloaded_copy(
        &self,
        input: ProjectsDeleteDownloadedCopyInput,
    ) -> Result<Done, ServiceError> {
        let path = plain(&input.path);
        let linked = self
            .links_of(WorkspaceListFilter::NotInBin)
            .await?
            .into_iter()
            .any(|link| {
                link.kind == SourceLinkKind::GitRepositoryFolder
                    && plain(&link.origin_location) == path
            });
        if linked {
            return Err(self.refuse(STILL_LINKED, None));
        }
        let m = self.handle(&self.modules.projects)?;
        m.delete_downloaded_copy(&path)
            .await
            .map_err(|e| self.module_error(e))?;
        Ok(Done {})
    }
}
