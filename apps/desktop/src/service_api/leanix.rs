//! The `leanix.*` commands (ServiceApi.md SVC-LX-1, SVC-LX-2; OrdinDesktop.md DSK-LX-1 step 4) over
//! the LeanIX Service (row 3.30b). Each method passes its input to the service's method of the same
//! verb and restates the result.
//!
//! Without the `leanix` switch the group is absent from `groups()`, so the Service API refuses
//! every `leanix.*` command with `SVC_NOT_IN_THIS_VERSION` before it reaches this program; the
//! methods below answer the same code if one is reached all the same.

#[cfg(not(feature = "leanix"))]
use ordin_service_api::commands::leanix as api;
#[cfg(not(feature = "leanix"))]
use ordin_service_api::{Done, ServiceError};
#[cfg(not(feature = "leanix"))]
use ordin_types::{Page, WorkspaceId};

#[cfg(not(feature = "leanix"))]
use crate::service_api::DesktopServiceApi;

#[cfg(feature = "leanix")]
mod built {
    use std::sync::Arc;

    use ordin_leanix_service::{LeanixAccess, LeanixChangeId, LeanixService};
    use ordin_service_api::commands::leanix as api;
    use ordin_service_api::{Done, ServiceError};
    use ordin_types::{Page, WorkspaceId};

    use crate::service_api::DesktopServiceApi;

    impl DesktopServiceApi {
        fn leanix(&self) -> Result<Arc<LeanixService>, ServiceError> {
            self.handle(&self.modules.leanix)
        }

        // spec: ordin-desktop/components/ServiceApi#SVC-LX-1
        pub(in crate::service_api) async fn lx_status(
            &self,
        ) -> Result<api::LeanixStatus, ServiceError> {
            let out = self
                .leanix()?
                .status()
                .await
                .map_err(|e| self.module_error(e))?;
            self.restate(out)
        }

        // spec: ordin-desktop/components/ServiceApi#SVC-LX-2
        pub(in crate::service_api) async fn lx_connect(
            &self,
            input: api::LeanixConnectInput,
        ) -> Result<api::LeanixWorkspace, ServiceError> {
            let out = self
                .leanix()?
                .connect(input.address)
                .await
                .map_err(|e| self.module_error(e))?;
            self.restate(out)
        }

        // spec: ordin-desktop/components/ServiceApi#SVC-LX-2
        pub(in crate::service_api) async fn lx_sign_in_again(
            &self,
        ) -> Result<api::LeanixWorkspace, ServiceError> {
            let out = self
                .leanix()?
                .sign_in_again()
                .await
                .map_err(|e| self.module_error(e))?;
            self.restate(out)
        }

        pub(in crate::service_api) async fn lx_disconnect(&self) -> Result<Done, ServiceError> {
            self.leanix()?
                .disconnect()
                .await
                .map_err(|e| self.module_error(e))?;
            Ok(Done {})
        }

        pub(in crate::service_api) async fn lx_set_access(
            &self,
            input: api::LeanixSetAccessInput,
        ) -> Result<Done, ServiceError> {
            let access: Option<LeanixAccess> = self.restate(input.access)?;
            self.leanix()?
                .set_access(input.workspace_id, input.agent_instance_id, access)
                .await
                .map_err(|e| self.module_error(e))?;
            Ok(Done {})
        }

        pub(in crate::service_api) async fn lx_access(
            &self,
            input: api::LeanixAccessInput,
        ) -> Result<Vec<api::LeanixGrant>, ServiceError> {
            let out = self
                .leanix()?
                .access(input.workspace_id)
                .await
                .map_err(|e| self.module_error(e))?;
            self.restate(out)
        }

        pub(in crate::service_api) async fn lx_changes(
            &self,
            input: api::LeanixChangesInput,
        ) -> Result<Page<api::LeanixChangeOut>, ServiceError> {
            let out = self
                .leanix()?
                .changes(input.workspace_id, input.cursor)
                .await
                .map_err(|e| self.module_error(e))?;
            self.restate(out)
        }

        pub(in crate::service_api) async fn lx_try_again(
            &self,
            input: api::LeanixTryAgainInput,
        ) -> Result<api::LeanixTryAgainResult, ServiceError> {
            let change: LeanixChangeId = self.restate(input.change_id)?;
            let approval_id = self
                .leanix()?
                .try_again(input.workspace_id, change)
                .await
                .map_err(|e| self.module_error(e))?;
            Ok(api::LeanixTryAgainResult { approval_id })
        }

        /// DSK-LX-1 step 5: a removed workspace's grants and change rows go with it. A failure is
        /// logged and never stops the removal.
        // spec: ordin-desktop/components/OrdinDesktop#DSK-LX-1
        pub(in crate::service_api) async fn leanix_workspace_removed(&self, id: WorkspaceId) {
            let Some(leanix) = self.modules.leanix.clone() else {
                return;
            };
            if let Err(e) = leanix.workspace_removed(id).await {
                tracing::warn!(
                    component = "desktop",
                    code = ordin_types::CodedError::code(&e),
                    "leanix.workspace_removed_failed"
                );
            }
        }
    }
}

#[cfg(not(feature = "leanix"))]
impl DesktopServiceApi {
    pub(in crate::service_api) async fn lx_status(
        &self,
    ) -> Result<api::LeanixStatus, ServiceError> {
        Err(self.not_answered())
    }
    pub(in crate::service_api) async fn lx_connect(
        &self,
        _input: api::LeanixConnectInput,
    ) -> Result<api::LeanixWorkspace, ServiceError> {
        Err(self.not_answered())
    }
    pub(in crate::service_api) async fn lx_sign_in_again(
        &self,
    ) -> Result<api::LeanixWorkspace, ServiceError> {
        Err(self.not_answered())
    }
    pub(in crate::service_api) async fn lx_disconnect(&self) -> Result<Done, ServiceError> {
        Err(self.not_answered())
    }
    pub(in crate::service_api) async fn lx_set_access(
        &self,
        _input: api::LeanixSetAccessInput,
    ) -> Result<Done, ServiceError> {
        Err(self.not_answered())
    }
    pub(in crate::service_api) async fn lx_access(
        &self,
        _input: api::LeanixAccessInput,
    ) -> Result<Vec<api::LeanixGrant>, ServiceError> {
        Err(self.not_answered())
    }
    pub(in crate::service_api) async fn lx_changes(
        &self,
        _input: api::LeanixChangesInput,
    ) -> Result<Page<api::LeanixChangeOut>, ServiceError> {
        Err(self.not_answered())
    }
    pub(in crate::service_api) async fn lx_try_again(
        &self,
        _input: api::LeanixTryAgainInput,
    ) -> Result<api::LeanixTryAgainResult, ServiceError> {
        Err(self.not_answered())
    }
    /// A build without `leanix` keeps no LeanIX rows.
    pub(in crate::service_api) async fn leanix_workspace_removed(&self, _id: WorkspaceId) {}
}
