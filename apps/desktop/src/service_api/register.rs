//! The `register.*` commands (ServiceApi.md SVC-RG-1; OrdinDesktop.md DSK-RG-1) over the Register
//! Service. Compiled only with the `register` switch; a build without it has no `register` row, so none
//! of these methods is reached. The Service API's restated types and the service's own have one serde
//! form, so each crosses with `restate`.

use ordin_register::{ElementInput, RegisterAccess, RegisterError, RelationInput};
use ordin_service_api::commands::register as api;
use ordin_service_api::{Done, RefusedItem, ServiceError};
use ordin_types::domain::register::Provenance;

use crate::service_api::DesktopServiceApi;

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

    fn register(&self) -> Result<ordin_register::RegisterService, ServiceError> {
        self.handle(&self.modules.register)
    }

    pub(in crate::service_api) async fn rg_status(
        &self,
        _input: Done,
    ) -> Result<api::RegisterStatus, ServiceError> {
        let status = self
            .register()?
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
            .register()?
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
            .register()?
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
            .register()?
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
            .register()?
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
            .register()?
            .report(self.restate(input)?)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(answer)
    }

    pub(in crate::service_api) async fn rg_declarations(
        &self,
        _input: Done,
    ) -> Result<Vec<api::ExtraFieldDecl>, ServiceError> {
        self.register()?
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
            .register()?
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
            .register()?
            .upsert_relation(relation, input.base, Provenance::Local)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(out)
    }

    pub(in crate::service_api) async fn rg_delete(
        &self,
        input: api::RegisterIdInput,
    ) -> Result<Done, ServiceError> {
        self.register()?
            .delete(input.id)
            .await
            .map_err(|e| self.module_error(e))?;
        Ok(Done {})
    }

    pub(in crate::service_api) async fn rg_declare_field(
        &self,
        input: api::ExtraFieldDecl,
    ) -> Result<Done, ServiceError> {
        self.register()?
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
            .register()?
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
            .register()?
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
            .register()?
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
            .register()?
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
        self.register()?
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
            .register()?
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
        self.register()?
            .confirm_deletion(input.id, input.confirm)
            .await
            .map_err(|e| self.module_error(e))?;
        Ok(Done {})
    }
}
