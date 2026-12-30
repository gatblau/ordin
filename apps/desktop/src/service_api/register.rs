//! The `register.*` commands (ServiceApi.md SVC-RG-1; OrdinDesktop.md DSK-RG-1) over the Register
//! Service. Compiled only with the `register` switch; a build without it has no `register` row, so none
//! of these methods is reached. The Service API's restated types and the service's own have one serde
//! form, so each crosses with `restate`.

use ordin_register::{
    ElementInput, ImportId, Need, PlanningActor, PlanningInput, Register, RegisterAccess,
    RegisterError, RelationInput,
};
use ordin_service_api::commands::register as api;
use ordin_service_api::commands::SavedCopy;
use ordin_service_api::{Done, RefusedItem, ServiceError};
use ordin_types::domain::register::{Provenance, RegisterAt};
use ordin_types::WorkspaceId;

use crate::service_api::{
    DesktopServiceApi, DIALOG_CANCELLED, INPUT_INVALID, INTERNAL, PICKER_UNAVAILABLE,
};

/// The largest register file that is read (DSK-RG-4).
const IMPORT_MAX_BYTES: u64 = 64 * 1024 * 1024;

impl DesktopServiceApi {
    /// A refusal with the items it names: those in conflict, or those that break a rule.
    // spec: ordin-desktop/components/RegisterRuntime#RRT_INVALID
    fn register_error(&self, error: RegisterError) -> ServiceError {
        let (conflicts, items) = match &error {
            RegisterError::ConflictsUnresolved { conflicts } => (conflicts.clone(), Vec::new()),
            RegisterError::Server(refused) => (
                refused.conflicts.clone(),
                refused
                    .items
                    .iter()
                    .map(|(id, reason)| RefusedItem {
                        id: *id,
                        reason: reason.clone(),
                    })
                    .collect(),
            ),
            _ => (Vec::new(), Vec::new()),
        };
        let error = match (&error, &self.modules.localisation) {
            // The one sentence that names something: the register that has the place.
            // spec: ordin-desktop/cross-cutting/ErrorHandling#EH-RG-8
            (RegisterError::FolderTaken { name }, Some(words)) => {
                let name = ordin_localisation::ArgValue::Text(name.clone());
                let named = ordin_localisation::MessageArgs(vec![("name", name)]);
                ServiceError {
                    message: words.error_sentence(error.code(), &named),
                    ..self.module_error(error)
                }
            }
            _ => self.module_error(error),
        };
        ServiceError {
            conflicts: (!conflicts.is_empty()).then(|| Box::new(conflicts)),
            items: (!items.is_empty()).then(|| Box::new(items)),
            ..error
        }
    }

    fn registers(&self) -> Result<ordin_register::RegisterService, ServiceError> {
        self.handle(&self.modules.register)
    }

    /// The register a command is for, when it may do with it what it needs.
    // spec: ordin-desktop/components/ServiceApi#SVC-RG-7
    async fn register(&self, at: RegisterAt, need: Need) -> Result<Register, ServiceError> {
        let register = self.registers()?.at(at, need).await;
        register.map_err(|e| self.module_error(e))
    }

    /// Refuses a workspace that is not there to work in: archived, in the bin or gone.
    // spec: ordin-desktop/components/ServiceApi#SVC-RG-8
    async fn active(&self, workspace_id: WorkspaceId) -> Result<(), ServiceError> {
        let workspaces = self.handle(&self.modules.workspaces)?;
        let active = workspaces
            .list(ordin_workspaces::WorkspaceListFilter::Active)
            .await
            .map_err(|e| self.module_error(e))?;
        if active.iter().any(|w| w.id == workspace_id) {
            Ok(())
        } else {
            Err(self.module_error(RegisterError::RegisterUnknown))
        }
    }

    // spec: ordin-desktop/components/ServiceApi#SVC-RG-8
    pub(in crate::service_api) async fn rg_list(
        &self,
        _input: Done,
    ) -> Result<Vec<api::RegisterSummary>, ServiceError> {
        let list = self.registers()?.list().await;
        self.restate(list.map_err(|e| self.module_error(e))?)
    }

    pub(in crate::service_api) async fn rg_create(
        &self,
        input: api::RegisterCreateInput,
    ) -> Result<api::RegisterSummary, ServiceError> {
        if let Some(workspace_id) = input.main_of {
            self.active(workspace_id).await?;
        }
        let made = self.registers()?.create(input.name, input.main_of).await;
        self.restate(made.map_err(|e| self.module_error(e))?)
    }

    pub(in crate::service_api) async fn rg_rename(
        &self,
        input: api::RegisterRenameInput,
    ) -> Result<api::RegisterSummary, ServiceError> {
        let named = self.registers()?.rename(input.register, input.name).await;
        self.restate(named.map_err(|e| self.module_error(e))?)
    }

    pub(in crate::service_api) async fn rg_contents(
        &self,
        input: api::RegisterContentsInput,
    ) -> Result<api::RegisterContents, ServiceError> {
        let contents = self.registers()?.contents(input.register).await;
        self.restate(contents.map_err(|e| self.module_error(e))?)
    }

    pub(in crate::service_api) async fn rg_delete_register(
        &self,
        input: api::DeleteRegisterInput,
    ) -> Result<Done, ServiceError> {
        let expect = self.restate(input.expect)?;
        self.registers()?
            .delete_register(input.register, expect)
            .await
            .map_err(|e| self.module_error(e))?;
        Ok(Done {})
    }

    pub(in crate::service_api) async fn rg_workspace(
        &self,
        input: api::WorkspaceRegistersInput,
    ) -> Result<api::WorkspaceRegisters, ServiceError> {
        let used = self.registers()?.workspace(input.workspace_id).await;
        self.restate(used.map_err(|e| self.module_error(e))?)
    }

    pub(in crate::service_api) async fn rg_set_workspace(
        &self,
        input: api::SetWorkspaceRegistersInput,
    ) -> Result<api::WorkspaceRegisters, ServiceError> {
        self.active(input.workspace_id).await?;
        let registers = self.registers()?;
        let used = registers
            .set_workspace(input.workspace_id, input.main)
            .await;
        self.restate(used.map_err(|e| self.module_error(e))?)
    }

    pub(in crate::service_api) async fn rg_copy(
        &self,
        input: api::CopyInput,
    ) -> Result<api::Copied, ServiceError> {
        self.active(input.workspace_id).await?;
        let what = self.restate(input.what)?;
        let registers = self.registers()?;
        let copied = registers.copy(input.workspace_id, input.from, what).await;
        self.restate(copied.map_err(|e| self.module_error(e))?)
    }

    pub(in crate::service_api) async fn rg_status(
        &self,
        input: api::RegisterAtInput,
    ) -> Result<api::RegisterStatus, ServiceError> {
        let status = self
            .register(input.at, Need::SetUp)
            .await?
            .status()
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(status)
    }

    pub(in crate::service_api) async fn rg_search(
        &self,
        input: api::SearchInput,
    ) -> Result<api::ElementPage, ServiceError> {
        let page = self
            .register(input.at, Need::Read)
            .await?
            .search(self.restate(input)?)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(page)
    }

    pub(in crate::service_api) async fn rg_get(
        &self,
        input: api::RegisterItemInput,
    ) -> Result<api::ElementDetail, ServiceError> {
        let detail = self
            .register(input.at, Need::Read)
            .await?
            .get(input.tier, input.id)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(detail)
    }

    pub(in crate::service_api) async fn rg_neighbours(
        &self,
        input: api::NeighboursRequest,
    ) -> Result<api::NeighboursAnswer, ServiceError> {
        let answer = self
            .register(input.at, Need::Read)
            .await?
            .neighbours(self.restate(input)?)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(answer)
    }

    pub(in crate::service_api) async fn rg_history(
        &self,
        input: api::HistoryInput,
    ) -> Result<api::HistoryAnswer, ServiceError> {
        let answer = self
            .register(input.at, Need::Read)
            .await?
            .history(input.tier, input.id, input.from, input.to)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(answer)
    }

    pub(in crate::service_api) async fn rg_report(
        &self,
        input: api::ReportRequest,
    ) -> Result<api::ReportAnswer, ServiceError> {
        let answer = self
            .register(input.at, Need::Read)
            .await?
            .report(self.restate(input)?)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(answer)
    }

    pub(in crate::service_api) async fn rg_declarations(
        &self,
        input: api::RegisterAtInput,
    ) -> Result<Vec<api::ExtraFieldDecl>, ServiceError> {
        self.register(input.at, Need::SetUp)
            .await?
            .declarations()
            .await
            .map_err(|e| self.module_error(e))
    }

    pub(in crate::service_api) async fn rg_upsert_element(
        &self,
        input: api::UpsertElementInput,
    ) -> Result<api::ElementOut, ServiceError> {
        let element: ElementInput = self.restate(input.element)?;
        let out = self
            .register(input.at, Need::Change)
            .await?
            .upsert_element(element, input.base, Provenance::Local)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(out)
    }

    pub(in crate::service_api) async fn rg_upsert_relation(
        &self,
        input: api::UpsertRelationInput,
    ) -> Result<api::RelationOut, ServiceError> {
        let relation: RelationInput = self.restate(input.relation)?;
        let out = self
            .register(input.at, Need::Change)
            .await?
            .upsert_relation(relation, input.base, Provenance::Local)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(out)
    }

    pub(in crate::service_api) async fn rg_delete(
        &self,
        input: api::RegisterIdInput,
    ) -> Result<Done, ServiceError> {
        self.register(input.at, Need::Change)
            .await?
            .delete(input.id)
            .await
            .map_err(|e| self.module_error(e))?;
        Ok(Done {})
    }

    pub(in crate::service_api) async fn rg_list_planning(
        &self,
        input: api::ListPlanningInput,
    ) -> Result<api::PlanningPage, ServiceError> {
        let page = self
            .register(input.at, Need::Read)
            .await?
            .list_planning(self.restate(input)?)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(page)
    }

    pub(in crate::service_api) async fn rg_get_planning(
        &self,
        input: api::RegisterItemInput,
    ) -> Result<api::PlanningDetail, ServiceError> {
        let detail = self
            .register(input.at, Need::Read)
            .await?
            .get_planning(input.tier, input.id)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(detail)
    }

    /// The person writes here, never an agent.
    // spec: ordin-desktop/components/ServiceApi#SVC-RG-3
    pub(in crate::service_api) async fn rg_upsert_planning(
        &self,
        input: api::UpsertPlanningInput,
    ) -> Result<api::PlanningOut, ServiceError> {
        let record: PlanningInput = self.restate(input.record)?;
        let out = self
            .register(input.at, Need::Change)
            .await?
            .upsert_planning(record, input.base, PlanningActor::Person)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(out)
    }

    pub(in crate::service_api) async fn rg_resolve_planning(
        &self,
        input: api::ResolveInput,
    ) -> Result<api::PlanningOut, ServiceError> {
        let choices = self.restate(input.choices)?;
        let out = self
            .register(input.at, Need::Change)
            .await?
            .resolve_planning(input.id, choices)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(out)
    }

    pub(in crate::service_api) async fn rg_declare_field(
        &self,
        input: api::DeclareFieldInput,
    ) -> Result<Done, ServiceError> {
        self.register(input.at, Need::SetUp)
            .await?
            .declare_field(input.field)
            .await
            .map_err(|e| self.module_error(e))?;
        Ok(Done {})
    }

    pub(in crate::service_api) async fn rg_resolve(
        &self,
        input: api::ResolveInput,
    ) -> Result<api::ElementOut, ServiceError> {
        let out = self
            .register(input.at, Need::Change)
            .await?
            .resolve(input.id, self.restate(input.choices)?)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(out)
    }

    /// Deprecated: only a build that still has the team server answers it.
    // spec: ordin-desktop/components/ServiceApi#SVC-RG-13
    #[cfg(not(feature = "team-workspace"))]
    pub(in crate::service_api) async fn rg_connect_team(
        &self,
        _input: api::ConnectTeamInput,
    ) -> Result<api::RegisterStatus, ServiceError> {
        Err(self.not_answered())
    }

    #[cfg(feature = "team-workspace")]
    pub(in crate::service_api) async fn rg_connect_team(
        &self,
        input: api::ConnectTeamInput,
    ) -> Result<api::RegisterStatus, ServiceError> {
        let status = self
            .register(input.at, Need::SetUp)
            .await?
            .connect_team(input.backend, input.team_id)
            .await
            .map_err(|e| self.register_error(e))?;
        self.restate(status)
    }

    /// The person's own publish; an agent's comes through the `register` tool and waits for its card.
    pub(in crate::service_api) async fn rg_publish(
        &self,
        input: api::PublishRequest,
    ) -> Result<api::PublishOutcome, ServiceError> {
        let at = input.at;
        let outcome = self
            .register(input.at, Need::Change)
            .await?
            .publish(self.restate(input)?, ordin_register::PublishAsker::Person)
            .await
            .map_err(|e| self.register_error(e))?;
        if matches!(outcome, ordin_register::PublishOutcome::Published { .. }) {
            self.tell_users_of(at).await;
        }
        self.restate(outcome)
    }

    pub(in crate::service_api) async fn rg_pull(
        &self,
        input: api::RegisterAtInput,
    ) -> Result<api::PullOutcome, ServiceError> {
        let outcome = self
            .register(input.at, Need::Change)
            .await?
            .pull()
            .await
            .map_err(|e| self.register_error(e))?;
        self.tell_users_of(input.at).await;
        self.restate(outcome)
    }

    // ---- a register shared through a repository ----

    /// The register `at` means, as the list shows it.
    pub(in crate::service_api) async fn summary_at(
        &self,
        at: RegisterAt,
    ) -> Result<ordin_register::RegisterSummary, RegisterError> {
        let registers = self
            .modules
            .register
            .as_ref()
            .ok_or(RegisterError::RegisterUnknown)?;
        let id = match at {
            RegisterAt::Named { register } => register,
            RegisterAt::Main { workspace_id } => {
                let used = registers.workspace(workspace_id).await?;
                used.main.ok_or(RegisterError::RegisterUnknown)?.id
            }
        };
        let list = registers.list().await?;
        let found = list.into_iter().find(|r| r.id == id);
        found.ok_or(RegisterError::RegisterUnknown)
    }

    /// Open screens of every workspace that uses the register read again.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-15
    pub(in crate::service_api) async fn tell_users_of(&self, at: RegisterAt) {
        let Some(journal) = &self.modules.journal else {
            return;
        };
        let users = match self.summary_at(at).await {
            Ok(register) => register.main_of,
            Err(error) => {
                tracing::warn!(target: "ordin::desktop", code = error.code(), "register.users_unknown");
                return;
            }
        };
        for workspace in users {
            let kind = ordin_types::wire::events::EventKind::WorkspaceChanged.as_str();
            let data = serde_json::json!({ "workspace_id": workspace });
            if journal.append_event(kind, data).await.is_err() {
                tracing::warn!(target: "ordin::desktop", workspace_id = %workspace, "register.event_failed");
            }
        }
    }

    // spec: ordin-desktop/components/ServiceApi#SVC-RG-13
    #[cfg(feature = "team-knowledge")]
    pub(in crate::service_api) async fn rg_look_at_folder(
        &self,
        input: api::LookAtFolderInput,
    ) -> Result<api::FolderLook, ServiceError> {
        let look = self.registers()?.look_at_folder(&input.address).await;
        self.restate(look.map_err(|e| self.register_error(e))?)
    }

    /// A workspace that refuses the address does not undo the connection.
    // spec: ordin-desktop/components/ServiceApi#SVC-RG-13
    #[cfg(feature = "team-knowledge")]
    pub(in crate::service_api) async fn rg_connect_folder(
        &self,
        input: api::ConnectFolderInput,
    ) -> Result<api::RegisterStatus, ServiceError> {
        let register = self.register(input.at, Need::SetUp).await?;
        let status = register.connect_folder(&input.address).await;
        let status = status.map_err(|e| self.register_error(e))?;
        if let (Some(shared), false) = (&status.shared, input.offer_in.is_empty()) {
            match self.summary_at(input.at).await {
                Ok(summary) => {
                    let named = (shared.place.clone(), summary.name);
                    for workspace in input.offer_in {
                        self.name_in_team(workspace, Some(named.clone())).await;
                    }
                }
                Err(error) => {
                    tracing::warn!(target: "ordin::desktop", code = error.code(), "register.not_named");
                }
            }
        }
        self.restate(status)
    }

    /// Names the register, or none, in a team workspace. A refusal is logged.
    #[cfg(feature = "team-knowledge")]
    pub(in crate::service_api) async fn name_in_team(
        &self,
        workspace: WorkspaceId,
        register: Option<(ordin_types::domain::register::FolderPlace, String)>,
    ) {
        let Some(team) = &self.modules.team_knowledge else {
            return;
        };
        if let Err(error) = team.set_team_register(workspace, register).await {
            tracing::warn!(target: "ordin::desktop", workspace_id = %workspace, code = error.code, "register.not_named");
        }
    }

    /// The team workspaces that use the register and name its place name it no longer.
    // spec: ordin-desktop/components/ServiceApi#SVC-RG-13
    #[cfg(feature = "team-knowledge")]
    pub(in crate::service_api) async fn rg_stop_sharing(
        &self,
        input: api::RegisterAtInput,
    ) -> Result<api::RegisterStatus, ServiceError> {
        let register = self.register(input.at, Need::SetUp).await?;
        let before = register.status().await.map_err(|e| self.module_error(e))?;
        let status = register.stop_sharing().await;
        let status = status.map_err(|e| self.register_error(e))?;
        let users = self.summary_at(input.at).await.map(|r| r.main_of);
        if let (Some(shared), Some(team)) = (before.shared, &self.modules.team_knowledge) {
            for workspace in users.unwrap_or_default() {
                let named = team.status(workspace).await.ok();
                let named = named.and_then(|s| s.team_workspace?.register);
                if named.is_some_and(|named| named.place == shared.place) {
                    // Ordin does not share it again by itself.
                    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-18
                    if let Err(error) = team.decline_register(workspace).await {
                        tracing::warn!(target: "ordin::desktop", workspace_id = %workspace, code = error.code, "register.stop_not_kept");
                    }
                    self.name_in_team(workspace, None).await;
                }
            }
        }
        self.restate(status)
    }

    // spec: ordin-desktop/components/ServiceApi#SVC-RG-13
    #[cfg(feature = "team-knowledge")]
    pub(in crate::service_api) async fn rg_check_shared(
        &self,
        input: api::RegisterAtInput,
    ) -> Result<api::RegisterStatus, ServiceError> {
        let register = self.register(input.at, Need::SetUp).await?;
        let status = register.check_shared().await;
        self.restate(status.map_err(|e| self.register_error(e))?)
    }

    // spec: ordin-desktop/components/ServiceApi#SVC-RG-13
    #[cfg(feature = "team-knowledge")]
    pub(in crate::service_api) async fn rg_left_out(
        &self,
        input: api::RegisterAtInput,
    ) -> Result<Vec<api::LeftOutItem>, ServiceError> {
        let register = self.register(input.at, Need::Read).await?;
        register
            .left_out()
            .await
            .map_err(|e| self.register_error(e))
    }

    // spec: ordin-desktop/components/ServiceApi#SVC-RG-13
    #[cfg(feature = "team-knowledge")]
    pub(in crate::service_api) async fn rg_open_shared(
        &self,
        input: api::OpenSharedInput,
    ) -> Result<api::RegisterSummary, ServiceError> {
        self.active(input.workspace_id).await?;
        let opened = self.registers()?;
        let opened = opened.open_shared(input.workspace_id, &input.address).await;
        self.show_opened(input.workspace_id, opened).await
    }

    /// `team_knowledge.accept_register`, for the place the workspace names.
    #[cfg(feature = "team-knowledge")]
    pub(in crate::service_api) async fn open_register_at(
        &self,
        workspace: WorkspaceId,
        place: ordin_types::domain::register::FolderPlace,
    ) -> Result<api::RegisterSummary, ServiceError> {
        self.active(workspace).await?;
        let opened = self.registers()?.open_shared_at(workspace, place).await;
        self.show_opened(workspace, opened).await
    }

    /// A workspace that has a register shows Architecture.
    // spec: ordin-desktop/components/ServiceApi#SVC-RG-13
    #[cfg(feature = "team-knowledge")]
    async fn show_opened(
        &self,
        workspace_id: WorkspaceId,
        opened: Result<ordin_register::RegisterSummary, RegisterError>,
    ) -> Result<api::RegisterSummary, ServiceError> {
        use ordin_service_api::commands::workspaces::{
            WorkspaceFunction, WorkspacesSetFunctionInput,
        };
        let summary = opened.map_err(|e| self.register_error(e))?;
        self.set_workspace_function(WorkspacesSetFunctionInput {
            workspace_id,
            function: WorkspaceFunction::Architecture,
            on: true,
        })
        .await?;
        self.restate(summary)
    }

    /// Whether the workspace's register is the one at the place.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-15
    #[cfg(feature = "team-knowledge")]
    pub(in crate::service_api) async fn uses_register_at(
        &self,
        workspace_id: WorkspaceId,
        place: &ordin_types::domain::register::FolderPlace,
    ) -> bool {
        let Some(registers) = &self.modules.register else {
            return false;
        };
        let Ok(register) = registers
            .at(RegisterAt::Main { workspace_id }, Need::SetUp)
            .await
        else {
            return false;
        };
        let shared = register.status().await.ok().and_then(|s| s.shared);
        shared.is_some_and(|shared| shared.place == *place)
    }

    pub(in crate::service_api) async fn rg_set_access(
        &self,
        input: api::SetAccessInput,
    ) -> Result<Done, ServiceError> {
        let level = input.level.map(|l| match l {
            api::AccessLevel::Read => RegisterAccess::Read,
            api::AccessLevel::ReadAndEdit => RegisterAccess::ReadAndEdit,
            api::AccessLevel::ReadEditAndAskToPublish => RegisterAccess::ReadEditAndAskToPublish,
        });
        self.registers()?
            .set_access(input.workspace_id, input.agent_instance_id, level)
            .await
            .map_err(|e| self.module_error(e))?;
        Ok(Done {})
    }

    // spec: ordin-desktop/components/ServiceApi#SVC-RG-2
    pub(in crate::service_api) async fn rg_access(
        &self,
        input: api::AccessInput,
    ) -> Result<api::AgentAccess, ServiceError> {
        let level = self
            .registers()?
            .access(input.workspace_id, input.agent_instance_id)
            .await
            .map_err(|e| self.module_error(e))?;
        Ok(api::AgentAccess {
            level: match level {
                RegisterAccess::None => None,
                RegisterAccess::Read => Some(api::AccessLevel::Read),
                RegisterAccess::ReadAndEdit => Some(api::AccessLevel::ReadAndEdit),
                RegisterAccess::ReadEditAndAskToPublish => {
                    Some(api::AccessLevel::ReadEditAndAskToPublish)
                }
            },
        })
    }

    pub(in crate::service_api) async fn rg_confirm_deletion(
        &self,
        input: api::ConfirmDeletionInput,
    ) -> Result<Done, ServiceError> {
        self.register(input.at, Need::Change)
            .await?
            .confirm_deletion(input.id, input.confirm)
            .await
            .map_err(|e| self.module_error(e))?;
        Ok(Done {})
    }

    // ---- the register file, deleting many, extra fields and the PDF ----

    /// The register is read before the dialog opens, so the file holds it as it was when the person
    /// asked.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-3
    pub(in crate::service_api) async fn rg_export(
        &self,
        input: api::RegisterExportInput,
    ) -> Result<api::RegisterExported, ServiceError> {
        self.checked_name(&input.file_name)?;
        let file = self
            .register(input.at, Need::SetUp)
            .await?
            .export_file()
            .await
            .map_err(|e| self.module_error(e))?;
        let name = format!("{}.ordin-register.json", input.file_name);
        let saved = self.save_bytes(&name, &file.bytes).await?;
        Ok(api::RegisterExported {
            saved_path: saved.saved_path,
            items: file.items,
        })
    }

    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-4
    pub(in crate::service_api) async fn rg_read_import(
        &self,
        input: api::RegisterAtInput,
    ) -> Result<api::ImportPreview, ServiceError> {
        let register = self.register(input.at, Need::Read).await?;
        let shell = self.handle(&self.modules.shell)?;
        let title = self.words(ordin_localisation::id::REGISTER_IMPORT_PICK);
        let filter = self.words(ordin_localisation::id::REGISTER_IMPORT_FILTER);
        let path = shell
            .pick_file_of(&title, &filter, &["json"])
            .await
            .map_err(|_| self.own_refusal(PICKER_UNAVAILABLE, true))?
            .ok_or_else(|| self.own_refusal(DIALOG_CANCELLED, false))?;
        let bytes = tokio::task::spawn_blocking(move || {
            let size = std::fs::metadata(&path).ok()?.len();
            (size <= IMPORT_MAX_BYTES).then(|| std::fs::read(&path).ok())?
        })
        .await
        .ok()
        .flatten()
        .ok_or_else(|| self.module_error(RegisterError::ImportUnreadable))?;
        let preview = register
            .read_import(bytes)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(preview)
    }

    pub(in crate::service_api) async fn rg_apply_import(
        &self,
        input: api::ApplyImportInput,
    ) -> Result<api::ImportDone, ServiceError> {
        let done = self
            .register(input.at, Need::Change)
            .await?
            .apply_import(ImportId(input.import_id), input.update)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(done)
    }

    pub(in crate::service_api) async fn rg_count_deletion(
        &self,
        input: api::CountDeletionInput,
    ) -> Result<api::DeleteCount, ServiceError> {
        let count = self
            .register(input.at, Need::Read)
            .await?
            .count_deletion(self.restate(input.what)?)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(count)
    }

    pub(in crate::service_api) async fn rg_delete_many(
        &self,
        input: api::DeleteManyInput,
    ) -> Result<api::DeleteCount, ServiceError> {
        let deleted = self
            .register(input.at, Need::Change)
            .await?
            .delete_many(self.restate(input.what)?, self.restate(input.expect)?)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(deleted)
    }

    pub(in crate::service_api) async fn rg_field_use(
        &self,
        input: api::RegisterAtInput,
    ) -> Result<Vec<api::FieldUse>, ServiceError> {
        let fields = self
            .register(input.at, Need::SetUp)
            .await?
            .field_use()
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(fields)
    }

    pub(in crate::service_api) async fn rg_remove_field(
        &self,
        input: api::RemoveFieldInput,
    ) -> Result<Done, ServiceError> {
        self.register(input.at, Need::SetUp)
            .await?
            .remove_field(input.core_type, input.key)
            .await
            .map_err(|e| self.module_error(e))?;
        Ok(Done {})
    }

    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-5
    pub(in crate::service_api) async fn rg_save_pdf(
        &self,
        input: api::SavePdfInput,
    ) -> Result<SavedCopy, ServiceError> {
        self.checked_name(&input.file_name)?;
        self.register(input.at, Need::Read).await?;
        let localisation = self.modules.localisation.clone();
        let part_of = move |part: usize, parts: usize| match &localisation {
            Some(words) => {
                let args = [("part", part.to_string()), ("parts", parts.to_string())];
                let args = args.map(|(name, n)| (name, ordin_localisation::ArgValue::Text(n)));
                super::dashboards::plain(&words.message(
                    ordin_localisation::id::REGISTER_PDF_PART,
                    &ordin_localisation::MessageArgs(args.to_vec()),
                ))
            }
            None => format!("{part} of {parts}"),
        };
        let document = input.document;
        let bytes = tokio::task::spawn_blocking(move || {
            crate::dashboard_export::render_register(&document, &part_of)
        })
        .await
        .map_err(|_| self.refuse(INTERNAL, None))?;
        self.save_bytes(&format!("{}.pdf", input.file_name), &bytes)
            .await
    }

    /// A workspace deleted for good takes its choice of registers and its agents' levels with it. A failure
    /// is logged; the workspace is removed all the same.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-8
    pub(in crate::service_api) async fn register_workspace_removed(&self, id: WorkspaceId) {
        let Some(registers) = self.modules.register.clone() else {
            return;
        };
        if let Err(e) = registers.workspace_removed(id).await {
            tracing::warn!(
                component = "desktop",
                code = e.code(),
                "register.workspace_removed_failed"
            );
        }
    }

    fn checked_name(&self, file_name: &str) -> Result<(), ServiceError> {
        if crate::shell::export_name_valid(file_name) {
            Ok(())
        } else {
            Err(self.refuse(INPUT_INVALID, None))
        }
    }

    /// A title of the file chooser, in the person's language.
    fn words(&self, id: ordin_localisation::MessageId) -> String {
        match &self.modules.localisation {
            Some(words) => words.message(id, &ordin_localisation::MessageArgs::new()),
            None => String::new(),
        }
    }
}

/// A build without `team-knowledge` has no folder of a repository to share through.
// spec: ordin-desktop/components/OrdinDesktop#DSK-RG-15
#[cfg(not(feature = "team-knowledge"))]
mod without_team {
    use super::*;

    macro_rules! not_answered {
        ($($name:ident: $input:ty => $result:ty;)*) => {
            impl DesktopServiceApi {
                $(
                    pub(in crate::service_api) async fn $name(
                        &self,
                        _input: $input,
                    ) -> Result<$result, ServiceError> {
                        Err(self.not_answered())
                    }
                )*
            }
        };
    }

    not_answered! {
        rg_look_at_folder: api::LookAtFolderInput => api::FolderLook;
        rg_connect_folder: api::ConnectFolderInput => api::RegisterStatus;
        rg_stop_sharing: api::RegisterAtInput => api::RegisterStatus;
        rg_check_shared: api::RegisterAtInput => api::RegisterStatus;
        rg_left_out: api::RegisterAtInput => Vec<api::LeftOutItem>;
        rg_open_shared: api::OpenSharedInput => api::RegisterSummary;
        tk_accept_register: api::TeamRegisterInput => api::RegisterSummary;
        tk_decline_register: api::TeamRegisterInput => ordin_service_api::commands::team_knowledge::TeamKnowledgeStatus;
    }
}

/// The import from LeanIX (LeanixImport.md). A build without `leanix` refuses the five commands.
// spec: ordin-desktop/components/ServiceApi#SVC-CI-1
impl DesktopServiceApi {
    #[cfg(feature = "leanix")]
    fn leanix_import(
        &self,
    ) -> Result<std::sync::Arc<ordin_leanix_import::LeanixImport>, ServiceError> {
        self.handle(&self.modules.leanix_import)
    }

    #[cfg(feature = "leanix")]
    pub(in crate::service_api) async fn rg_leanix_choices(
        &self,
        input: api::RegisterAtInput,
    ) -> Result<api::LeanixChoices, ServiceError> {
        let choices = self.leanix_import()?.choices(input.at).await;
        self.restate(choices.map_err(|e| self.module_error(e))?)
    }

    #[cfg(feature = "leanix")]
    pub(in crate::service_api) async fn rg_leanix_read(
        &self,
        input: api::LeanixReadInput,
    ) -> Result<api::LeanixPreview, ServiceError> {
        let read = self.leanix_import()?.read(input.at, input.types).await;
        self.restate(read.map_err(|e| self.module_error(e))?)
    }

    #[cfg(feature = "leanix")]
    pub(in crate::service_api) async fn rg_leanix_progress(
        &self,
        _input: Done,
    ) -> Result<Option<api::LeanixProgress>, ServiceError> {
        self.restate(self.leanix_import()?.progress())
    }

    #[cfg(feature = "leanix")]
    pub(in crate::service_api) async fn rg_leanix_stop(
        &self,
        _input: Done,
    ) -> Result<Done, ServiceError> {
        self.leanix_import()?.stop();
        Ok(Done {})
    }

    #[cfg(feature = "leanix")]
    pub(in crate::service_api) async fn rg_leanix_apply(
        &self,
        input: api::LeanixApplyInput,
    ) -> Result<api::ConnectorDone, ServiceError> {
        self.leanix_import()?;
        let done = self
            .register(input.at, Need::Change)
            .await?
            .apply_change_set(ImportId(input.import_id), self.restate(input.picks)?)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(done)
    }
}

#[cfg(not(feature = "leanix"))]
impl DesktopServiceApi {
    pub(in crate::service_api) async fn rg_leanix_choices(
        &self,
        _input: api::RegisterAtInput,
    ) -> Result<api::LeanixChoices, ServiceError> {
        Err(self.not_answered())
    }

    pub(in crate::service_api) async fn rg_leanix_read(
        &self,
        _input: api::LeanixReadInput,
    ) -> Result<api::LeanixPreview, ServiceError> {
        Err(self.not_answered())
    }

    pub(in crate::service_api) async fn rg_leanix_progress(
        &self,
        _input: Done,
    ) -> Result<Option<api::LeanixProgress>, ServiceError> {
        Err(self.not_answered())
    }

    pub(in crate::service_api) async fn rg_leanix_stop(
        &self,
        _input: Done,
    ) -> Result<Done, ServiceError> {
        Err(self.not_answered())
    }

    pub(in crate::service_api) async fn rg_leanix_apply(
        &self,
        _input: api::LeanixApplyInput,
    ) -> Result<api::ConnectorDone, ServiceError> {
        Err(self.not_answered())
    }
}
