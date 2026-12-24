//! The `register.*` commands (ServiceApi.md SVC-RG-1; OrdinDesktop.md DSK-RG-1) over the Register
//! Service. Compiled only with the `register` switch; a build without it has no `register` row, so none
//! of these methods is reached. The Service API's restated types and the service's own have one serde
//! form, so each crosses with `restate`.

use ordin_register::{ElementInput, RegisterAccess, RelationInput};
use ordin_service_api::commands::register as api;
use ordin_service_api::{Done, ServiceError};
use ordin_types::domain::register::Provenance;

use crate::service_api::DesktopServiceApi;

impl DesktopServiceApi {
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

    /// The shared tier arrives with the Register Runtime (RegisterService.md Internal Logic 10, 11);
    /// until a team can be connected, `connect_team`, `publish` and `pull` answer that none is.
    pub(in crate::service_api) async fn rg_connect_team(
        &self,
        _input: api::ConnectTeamInput,
    ) -> Result<api::RegisterStatus, ServiceError> {
        self.register()?;
        Err(self.module_error(ordin_register::RegisterError::NotConnected))
    }

    pub(in crate::service_api) async fn rg_publish(
        &self,
        _input: api::PublishRequest,
    ) -> Result<api::PublishOutcome, ServiceError> {
        self.register()?;
        Err(self.module_error(ordin_register::RegisterError::NotConnected))
    }

    pub(in crate::service_api) async fn rg_pull(
        &self,
        _input: Done,
    ) -> Result<api::PullOutcome, ServiceError> {
        self.register()?;
        Err(self.module_error(ordin_register::RegisterError::NotConnected))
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
