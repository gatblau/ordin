//! The desktop's three `team.*` commands over the Team Carrier (ServiceApi.md SVC-TS-1; TeamCarrier.md
//! *Public Interface*). `team.move` and `team.open_from_server` are the person's alone (SVC-RL-4), and
//! the Architecture Test allows them here only.

use ordin_service_api::commands::team_server as api;
use ordin_service_api::commands::workspaces::Workspace;
use ordin_service_api::ServiceError;
use ordin_types::WorkspaceId;

use super::DesktopServiceApi;

impl DesktopServiceApi {
    fn carried(
        &self,
    ) -> Result<std::sync::Arc<ordin_team_knowledge::TeamKnowledgeService>, ServiceError> {
        self.handle(&self.modules.team_knowledge)
    }

    // spec: ordin-desktop/components/ServiceApi#SVC-TS-1
    pub(crate) async fn tc_carrier(
        &self,
        i: api::TeamCarrierInput,
    ) -> Result<api::TeamCarrierRef, ServiceError> {
        let carrier = self
            .carried()?
            .carrier(i.workspace_id)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(carrier)
    }

    // spec: ordin-desktop/components/ServiceApi#SVC-TS-1
    pub(crate) async fn tc_move(
        &self,
        i: api::TeamMoveInput,
    ) -> Result<api::TeamMoved, ServiceError> {
        let to = self.restate(i.to)?;
        match self.carried()?.move_workspace(i.workspace_id, to).await {
            Ok(outcome) => self.restate(outcome),
            Err(e) => {
                let moved_to = match e.code {
                    "TCAR_MOVED" => self.moved_to(i.workspace_id).await,
                    _ => None,
                };
                Err(ServiceError {
                    moved_to: moved_to.map(Box::new),
                    ..self.module_error(e)
                })
            }
        }
    }

    /// Where a moved workspace went, in the words of its new carrier (TeamCarrier.md *Error Table*).
    // spec: ordin-desktop/components/TeamCarrier#TCAR_MOVED
    async fn moved_to(&self, ws: WorkspaceId) -> Option<String> {
        let carrier = self.carried().ok()?.carriers().for_workspace(ws).ok()?;
        let status = carrier.status(ws).await.ok()?;
        Some(crate::hosts_team_server::place_of(status.moved_to?))
    }

    // spec: ordin-desktop/components/ServiceApi#SVC-TS-1
    pub(crate) async fn tc_open_from_server(
        &self,
        i: api::TeamOpenFromServerInput,
    ) -> Result<Workspace, ServiceError> {
        let opened = self
            .carried()?
            .open_from_server(i.backend, i.team_id, i.workspace_id)
            .await
            .map_err(|e| self.module_error(e))?;
        let workspace = self
            .handle(&self.modules.workspaces)?
            .get(opened.workspace_id)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(workspace)
    }
}
