//! The `register.*` commands (ServiceApi.md SVC-RG-1; OrdinDesktop.md DSK-RG-1) over the Register
//! Service. Compiled only with the `register` switch; a build without it has no `register` row, so none
//! of these methods is reached. The Service API's restated types and the service's own have one serde
//! form, so each crosses with `restate`.

use ordin_register::{
    ElementInput, ImportId, PlanningActor, PlanningInput, RegisterAccess, RegisterError,
    RelationInput,
};
use ordin_service_api::commands::register as api;
use ordin_service_api::commands::SavedCopy;
use ordin_service_api::{Done, RefusedItem, ServiceError};
use ordin_types::domain::register::Provenance;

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
        ServiceError {
            conflicts: (!conflicts.is_empty()).then(|| Box::new(conflicts)),
            items: (!items.is_empty()).then(|| Box::new(items)),
            ..self.module_error(error)
        }
    }

    fn registers(&self) -> Result<ordin_register::RegisterService, ServiceError> {
        self.handle(&self.modules.register)
    }

    /// The register a command is for: the one there was, until each command says which it means.
    async fn register(&self) -> Result<ordin_register::Register, ServiceError> {
        self.registers()?
            .adopted()
            .await
            .map_err(|e| self.module_error(e))
    }

    pub(in crate::service_api) async fn rg_status(
        &self,
        _input: Done,
    ) -> Result<api::RegisterStatus, ServiceError> {
        let status = self
            .register()
            .await?
            .status()
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(status)
    }

    pub(in crate::service_api) async fn rg_search(
        &self,
        input: api::SearchRequest,
    ) -> Result<api::ElementPage, ServiceError> {
        let page = self
            .register()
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
            .register()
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
            .register()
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
            .register()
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
            .register()
            .await?
            .report(self.restate(input)?)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(answer)
    }

    pub(in crate::service_api) async fn rg_declarations(
        &self,
        _input: Done,
    ) -> Result<Vec<api::ExtraFieldDecl>, ServiceError> {
        self.register()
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
            .register()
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
            .register()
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
        self.register()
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
            .register()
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
            .register()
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
            .register()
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
            .register()
            .await?
            .resolve_planning(input.id, choices)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(out)
    }

    pub(in crate::service_api) async fn rg_declare_field(
        &self,
        input: api::ExtraFieldDecl,
    ) -> Result<Done, ServiceError> {
        self.register()
            .await?
            .declare_field(input)
            .await
            .map_err(|e| self.module_error(e))?;
        Ok(Done {})
    }

    pub(in crate::service_api) async fn rg_resolve(
        &self,
        input: api::ResolveInput,
    ) -> Result<api::ElementOut, ServiceError> {
        let out = self
            .register()
            .await?
            .resolve(input.id, self.restate(input.choices)?)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(out)
    }

    pub(in crate::service_api) async fn rg_connect_team(
        &self,
        input: api::ConnectTeamInput,
    ) -> Result<api::RegisterStatus, ServiceError> {
        let status = self
            .register()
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
        let outcome = self
            .register()
            .await?
            .publish(self.restate(input)?, ordin_register::PublishAsker::Person)
            .await
            .map_err(|e| self.register_error(e))?;
        self.restate(outcome)
    }

    pub(in crate::service_api) async fn rg_pull(
        &self,
        _input: Done,
    ) -> Result<api::PullOutcome, ServiceError> {
        let outcome = self
            .register()
            .await?
            .pull()
            .await
            .map_err(|e| self.register_error(e))?;
        self.restate(outcome)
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
        self.register()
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
            .register()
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
        _input: Done,
    ) -> Result<api::ImportPreview, ServiceError> {
        let register = self.register().await?;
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
            .register()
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
            .register()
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
            .register()
            .await?
            .delete_many(self.restate(input.what)?, self.restate(input.expect)?)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(deleted)
    }

    pub(in crate::service_api) async fn rg_field_use(
        &self,
        _input: Done,
    ) -> Result<Vec<api::FieldUse>, ServiceError> {
        let fields = self
            .register()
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
        self.register()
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
        let localisation = self.modules.localisation.clone();
        let part_of = move |part: usize, parts: usize| match &localisation {
            Some(words) => {
                let args = [("part", part.to_string()), ("parts", parts.to_string())];
                let args = args.map(|(name, n)| (name, ordin_localisation::ArgValue::Text(n)));
                words.message(
                    ordin_localisation::id::REGISTER_PDF_PART,
                    &ordin_localisation::MessageArgs(args.to_vec()),
                )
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
