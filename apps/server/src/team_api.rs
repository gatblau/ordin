//! The team profile's `ServiceApi` (ServiceApi.md SVC-TS-1): the greeting, the approvals, and the
//! remote team modules answered through the Team Server. Every other command answers
//! `SVC_NOT_IN_THIS_VERSION`.

use std::sync::{Arc, OnceLock, Weak};

use base64::Engine as _;
use ordin_approval::{ApprovalService, PressOrigin};
use ordin_journal::Journal;
use ordin_localisation::{Localisation, MessageArgs};
use ordin_register_runtime::{RegisterRuntime, RegisterRuntimeError};
use ordin_service_api::commands::{BackendProfile, ServiceHello};
use ordin_service_api::{
    CallContext, CallOrigin, Done, ErrorSentences, RefusedItem, ServiceApi, ServiceApiVersion,
    ServiceError,
};
use ordin_team_knowledge_server::TeamKnowledgeServer;
use ordin_team_server::{TeamServer, TeamServerError};
use ordin_types::domain::register::SharedRevision;
use ordin_types::error::CodedError;
use ordin_types::num::Sha256Hex;
use ordin_types::{BackendId, Cursor, RepairAction};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::SVC_NOT_IN_THIS_VERSION;

/// The groups this backend answers; sorted.
const GROUPS: &[&str] = &[
    "approval",
    "register_shared",
    "service",
    "team",
    "team_knowledge",
    "team_memory",
    "team_sync",
];

/// The Service API's `ErrorSentences` over Localisation (SA-RECON-07).
pub struct ServerErrorSentences {
    pub localisation: Arc<Localisation>,
}

impl ErrorSentences for ServerErrorSentences {
    fn sentence(&self, code: &str) -> String {
        self.localisation.error_sentence(code, &MessageArgs::new())
    }

    fn action(&self, _code: &str) -> Option<RepairAction> {
        None
    }
}

pub struct TeamServiceApi {
    pub server_name: String,
    pub journal: Journal,
    pub approvals: Arc<ApprovalService>,
    pub sentences: Arc<dyn ErrorSentences>,
    /// Set once the Team Server is open. The Remote API holds this value and the Team Server holds
    /// the Remote API, so it is held weakly.
    team: OnceLock<Weak<TeamServer>>,
    /// Set with the Team Server, which the runtime holds; held weakly for the same reason.
    register: OnceLock<Weak<RegisterRuntime>>,
    knowledge: OnceLock<Weak<TeamKnowledgeServer>>,
}

impl TeamServiceApi {
    pub fn new(
        server_name: String,
        journal: Journal,
        approvals: Arc<ApprovalService>,
        sentences: Arc<dyn ErrorSentences>,
    ) -> TeamServiceApi {
        TeamServiceApi {
            server_name,
            journal,
            approvals,
            sentences,
            team: OnceLock::new(),
            register: OnceLock::new(),
            knowledge: OnceLock::new(),
        }
    }

    pub fn set_team_server(&self, team: &Arc<TeamServer>) {
        let _ = self.team.set(Arc::downgrade(team));
    }

    pub fn set_register(&self, register: &Arc<RegisterRuntime>) {
        let _ = self.register.set(Arc::downgrade(register));
    }

    pub fn set_knowledge(&self, knowledge: &Arc<TeamKnowledgeServer>) {
        let _ = self.knowledge.set(Arc::downgrade(knowledge));
    }

    fn knowledge(&self) -> Result<Arc<TeamKnowledgeServer>, ServiceError> {
        self.knowledge
            .get()
            .and_then(Weak::upgrade)
            .ok_or_else(|| self.refuse("TSRV_STORE"))
    }

    fn refuse(&self, code: &str) -> ServiceError {
        ServiceError {
            code: code.to_owned(),
            message: self.sentences.sentence(code),
            action: self.sentences.action(code),
            reference: None,
            held_by_run: None,
            can_start: None,
            oldest: None,
            moved_to: None,
            sha256: None,
            conflicts: None,
            items: None,
        }
    }

    fn module_error<E: CodedError>(&self, error: &E) -> ServiceError {
        ServiceError {
            action: error.repair(),
            ..self.refuse(error.code())
        }
    }

    /// The refusal with the details its Error Table row adds (`oldest`, `moved_to`, `sha256`).
    // spec: ordin-desktop/components/TeamServer#TS-WR-3
    fn team_error(&self, error: TeamServerError) -> ServiceError {
        ServiceError {
            oldest: error.oldest.map(Box::new),
            moved_to: error.moved_to.clone().map(Box::new),
            sha256: error.sha256.clone().map(|sha| Box::new(Sha256Hex(sha))),
            ..self.module_error(&error)
        }
    }

    fn register(&self) -> Result<Arc<RegisterRuntime>, ServiceError> {
        self.register
            .get()
            .and_then(Weak::upgrade)
            .ok_or_else(|| self.refuse("TSRV_STORE"))
    }

    /// The refusal with `conflicts` or `items` (RegisterRuntime.md *Error Table*).
    // spec: ordin-desktop/components/RegisterRuntime#RRT_STALE_BASE
    // spec: ordin-desktop/components/RegisterRuntime#RRT_INVALID
    fn register_error(&self, error: RegisterRuntimeError) -> ServiceError {
        let items: Vec<RefusedItem> = error
            .items
            .iter()
            .map(|(id, reason)| RefusedItem {
                id: *id,
                reason: (*reason).to_owned(),
            })
            .collect();
        ServiceError {
            conflicts: (!error.conflicts.is_empty()).then(|| Box::new(error.conflicts.clone())),
            items: (!items.is_empty()).then(|| Box::new(items)),
            ..self.module_error(&error)
        }
    }

    fn team(&self) -> Result<Arc<TeamServer>, ServiceError> {
        self.team
            .get()
            .and_then(Weak::upgrade)
            .ok_or_else(|| self.refuse("TSRV_STORE"))
    }

    /// One value in the serde form of another (a module type and its restated twin).
    fn restate<A: Serialize, B: DeserializeOwned>(&self, value: A) -> Result<B, ServiceError> {
        serde_json::to_value(value)
            .and_then(serde_json::from_value)
            .map_err(|_| self.refuse("SVC_INTERNAL"))
    }

    /// Internal Logic 8.2's origin: the desktop a press came from.
    fn press_origin(ctx: &CallContext) -> PressOrigin {
        match &ctx.origin {
            CallOrigin::LocalScreens => PressOrigin::LocalScreen,
            CallOrigin::PairedDesktop { computer_name, .. } => PressOrigin::PairedDesktop {
                computer_name: computer_name.clone(),
            },
        }
    }
}

/// One arm per command this backend answers; any other falls to the last arm.
macro_rules! answer {
    ($api:ident, $ctx:ident, $input:ident, service_hello) => {
        Ok(ServiceHello {
            api_version: ServiceApiVersion::CURRENT,
            backend: BackendId($api.journal.backend_uuid()),
            backend_name: $api.server_name.clone(),
            profile: BackendProfile::Team,
            last_seq: $api.journal.last_seq(),
            groups: GROUPS.iter().map(|g| (*g).to_owned()).collect(),
        })
    };
    ($api:ident, $ctx:ident, $input:ident, approval_decide) => {{
        let origin = TeamServiceApi::press_origin($ctx);
        let decided = $api.approvals.decide($input, origin).await;
        $api.restate(decided.map_err(|e| $api.module_error(&e))?)
    }};
    ($api:ident, $ctx:ident, $input:ident, approval_list_pending) => {{
        let page = $api
            .approvals
            .list_pending($input.workspace_id, $input.cursor)
            .await;
        $api.restate(page.map_err(|e| $api.module_error(&e))?)
    }};
    ($api:ident, $ctx:ident, $input:ident, approval_get) => {{
        let record = $api.approvals.get($input.approval_id).await;
        $api.restate(record.map_err(|e| $api.module_error(&e))?)
    }};
    ($api:ident, $ctx:ident, $input:ident, team_mine) => {
        match &$ctx.origin {
            CallOrigin::PairedDesktop {
                desktop_pairing_id, ..
            } => {
                let teams = $api.team()?.mine(*desktop_pairing_id).await;
                $api.restate(teams.map_err(|e| $api.team_error(e))?)
            }
            CallOrigin::LocalScreens => Ok(Vec::new()),
        }
    };
    ($api:ident, $ctx:ident, $input:ident, team_members) => {{
        let members = $api.team()?.members($input.team_id, &$ctx.origin).await;
        $api.restate(members.map_err(|e| $api.team_error(e))?)
    }};
    ($api:ident, $ctx:ident, $input:ident, team_invite) => {{
        let invited = $api
            .team()?
            .invite($input.team_id, &$ctx.origin, $input.role)
            .await;
        $api.restate(invited.map_err(|e| $api.team_error(e))?)
    }};
    ($api:ident, $ctx:ident, $input:ident, team_set_role) => {{
        $api.team()?
            .set_role(
                $input.team_id,
                &$ctx.origin,
                $input.desktop_pairing_id,
                $input.role,
            )
            .await
            .map_err(|e| $api.team_error(e))?;
        Ok(Done::default())
    }};
    ($api:ident, $ctx:ident, $input:ident, team_remove) => {{
        $api.team()?
            .remove($input.team_id, &$ctx.origin, $input.desktop_pairing_id)
            .await
            .map_err(|e| $api.team_error(e))?;
        Ok(Done::default())
    }};
    ($api:ident, $ctx:ident, $input:ident, team_activity) => {{
        let cursor: Option<String> = match &$input.cursor {
            Some(cursor) => Some(cursor.decode().map_err(|e| $api.module_error(&e))?),
            None => None,
        };
        let page = $api
            .team()?
            .activity($input.team_id, &$ctx.origin, cursor.as_deref())
            .await
            .map_err(|e| $api.team_error(e))?;
        Ok(ordin_types::Page {
            items: $api.restate(page.rows)?,
            next_cursor: page.next.map(|next| Cursor::encode(&next)),
        })
    }};
    ($api:ident, $ctx:ident, $input:ident, team_sync_publish) => {{
        let (revision, replaced) = $api
            .team()?
            .apply_change_set($input.team_id, &$ctx.origin, $input.change_set)
            .await
            .map_err(|e| $api.team_error(e))?;
        Ok(ordin_service_api::commands::team_server::TeamSyncPublished { revision, replaced })
    }};
    ($api:ident, $ctx:ident, $input:ident, team_sync_pull) => {
        $api.team()?
            .pull(
                $input.team_id,
                &$ctx.origin,
                $input.since,
                $input.function,
                $input.cursor.as_deref(),
            )
            .await
            .map_err(|e| $api.team_error(e))
    };
    ($api:ident, $ctx:ident, $input:ident, team_sync_put_file) => {{
        let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode($input.bytes_b64.trim_end_matches('='))
            .map_err(|_| $api.refuse("SVC_INPUT_INVALID"))?;
        $api.team()?
            .put_file($input.team_id, &$ctx.origin, &$input.sha256, &bytes)
            .await
            .map_err(|e| $api.team_error(e))?;
        Ok(Done::default())
    }};
    ($api:ident, $ctx:ident, $input:ident, team_sync_get_file) => {{
        let bytes = $api
            .team()?
            .get_file($input.team_id, &$ctx.origin, &$input.sha256)
            .await
            .map_err(|e| $api.team_error(e))?;
        Ok(ordin_service_api::commands::team_server::TeamSyncFile {
            bytes_b64: base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes),
        })
    }};
    ($api:ident, $ctx:ident, $input:ident, team_sync_workspaces) => {{
        let found = $api.team()?.workspaces($input.team_id, &$ctx.origin).await;
        $api.restate(found.map_err(|e| $api.team_error(e))?)
    }};
    ($api:ident, $ctx:ident, $input:ident, team_sync_mark_moved) => {{
        $api.team()?
            .mark_moved(
                $input.team_id,
                &$ctx.origin,
                $input.workspace_id,
                $input.to.as_deref(),
            )
            .await
            .map_err(|e| $api.team_error(e))?;
        Ok(Done::default())
    }};
    ($api:ident, $ctx:ident, $input:ident, team_memory_search) => {{
        let found = $api
            .team()?
            .memory_search(
                $input.team_id,
                &$ctx.origin,
                $input.workspace_id,
                &$input.query,
                $input.limit,
            )
            .await;
        $api.restate(found.map_err(|e| $api.team_error(e))?)
    }};
    ($api:ident, $ctx:ident, $input:ident, register_shared_publish) => {{
        let revision = $api
            .register()?
            .publish($input.team_id, &$ctx.origin, $input.change_set)
            .await
            .map_err(|e| $api.register_error(e))?;
        $api.restate(serde_json::json!({ "revision": revision }))
    }};
    ($api:ident, $ctx:ident, $input:ident, register_shared_pull) => {{
        let page = $api
            .register()?
            .pull(
                $input.team_id,
                &$ctx.origin,
                SharedRevision($input.since.0),
                $input.cursor.as_deref(),
            )
            .await
            .map_err(|e| $api.register_error(e))?;
        $api.restate(page)
    }};
    ($api:ident, $ctx:ident, $input:ident, register_shared_pull_planning) => {{
        let page = $api
            .register()?
            .pull_planning(
                $input.team_id,
                &$ctx.origin,
                SharedRevision($input.since.0),
                SharedRevision($input.until.0),
                $input.cursor.as_deref(),
            )
            .await
            .map_err(|e| $api.register_error(e))?;
        $api.restate(page)
    }};
    ($api:ident, $ctx:ident, $input:ident, register_shared_read) => {{
        let request = serde_json::from_value($input.request)
            .map_err(|_| $api.refuse("SVC_INPUT_INVALID"))?;
        let answer = $api
            .register()?
            .read($input.team_id, &$ctx.origin, request)
            .await
            .map_err(|e| $api.register_error(e))?;
        $api.restate(answer)
    }};
    ($api:ident, $ctx:ident, $input:ident, team_knowledge_sources) => {
        $api.knowledge()?
            .sources($input.team_id, &$ctx.origin)
            .await
            .map_err(|e| $api.module_error(&e))
    };
    ($api:ident, $ctx:ident, $input:ident, team_knowledge_add_source) => {
        $api.knowledge()?
            .add_source(
                $input.team_id,
                &$ctx.origin,
                $input.source,
                $input.readable_by_every_member,
                $input.credential,
            )
            .await
            .map_err(|e| $api.module_error(&e))
    };
    ($api:ident, $ctx:ident, $input:ident, team_knowledge_remove_source) => {{
        $api.knowledge()?
            .remove_source($input.team_id, &$ctx.origin, $input.source_id)
            .await
            .map_err(|e| $api.module_error(&e))?;
        Ok(Done::default())
    }};
    ($api:ident, $ctx:ident, $input:ident, team_knowledge_set_nightly_check) => {{
        $api.knowledge()?
            .set_nightly_check($input.team_id, &$ctx.origin, $input.on)
            .await
            .map_err(|e| $api.module_error(&e))?;
        Ok(Done::default())
    }};
    ($api:ident, $ctx:ident, $input:ident, $other:ident) => {
        Err($api.refuse(SVC_NOT_IN_THIS_VERSION))
    };
}

macro_rules! team_methods {
    ($( ($module:ident, $verb:ident, $method:ident, $input:ty, $result:ty, $scope:ident, $effect:ident); )*) => {
        // spec: ordin-desktop/components/ServiceApi#SVC-TS-1
        #[async_trait::async_trait]
        impl ServiceApi for TeamServiceApi {
            $(
                #[allow(unused_variables)]
                async fn $method(
                    &self,
                    ctx: &CallContext,
                    input: $input,
                ) -> Result<$result, ServiceError> {
                    answer!(self, ctx, input, $method)
                }
            )*

            fn groups(&self) -> &'static [&'static str] {
                GROUPS
            }
        }
    };
}

ordin_service_api::for_each_command!(team_methods);
