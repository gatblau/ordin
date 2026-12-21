//! The LeanIX Service: the nine LeanIX tools on the MCP Front server `leanix`, the check-only run
//! before each Fact Sheet card, the approval task that sends each approved change once, and the
//! `leanix.*` Service API methods (LeanixService.md; ADR-148, ADR-149).
#![forbid(unsafe_code)]

mod ask;
mod change;
mod error;
mod store;
mod task;
mod tools;
mod types;

pub use ask::StateChange;
pub use change::{Change, PhaseIn};
pub use error::{LeanixServiceError, ALL_CODES};
pub use types::{
    ChangeState, LeanixAccess, LeanixChangeId, LeanixChangeOut, LeanixGrant, LeanixStatus,
};

use std::sync::{Arc, Mutex, PoisonError};

use ordin_approval::ApprovalService;
use ordin_journal::{Journal, MigrationStep, ModuleMigrations, NewJournalEntry, SubscriptionId};
use ordin_leanix::{LeanixAdapter, LeanixAddress, LeanixWorkspace};
use ordin_mcp_front::{ProgramProfile, ServerName, ToolProvider, ToolRegistry};
use ordin_types::paging::{Cursor, Page, PAGE_SIZE};
use ordin_types::{AgentInstanceId, ApprovalId, RunId, WorkspaceId};
use serde_json::{json, Value};
use sqlx::SqlitePool;

use crate::ask::AskError;
use crate::error::code;

/// The module this crate's migrations register under.
pub const MODULE_NAME: &str = "leanix_service";

const SQLITE_MIGRATIONS: &[MigrationStep] = &[(
    1,
    "leanix grants and changes",
    include_str!("sql/sqlite_v1.sql"),
)];

pub struct LeanixServiceDeps {
    pub adapter: Arc<LeanixAdapter>,
    pub approvals: Arc<ApprovalService>,
    pub journal: Journal,
    /// For `tools_changed("leanix")`.
    pub registry: Arc<dyn ToolRegistry>,
    /// Desktop only.
    pub program: ProgramProfile,
    /// The agent's display name on a card's last line (LXS-AN-1).
    pub agent_names: Arc<dyn AgentNames>,
}

/// The display name of an agent installed in a workspace, given by the program from the Package
/// Inspector's directory. `None` when the agent is not found or the lookup fails.
// spec: ordin-desktop/components/LeanixService#LXS-AN-1
#[async_trait::async_trait]
pub trait AgentNames: Send + Sync {
    async fn display_name(
        &self,
        workspace_id: WorkspaceId,
        agent: AgentInstanceId,
    ) -> Option<String>;
}

/// The shared state of the service, its provider and its approval task.
pub(crate) struct Inner {
    pub adapter: Arc<LeanixAdapter>,
    pub approvals: Arc<ApprovalService>,
    pub journal: Journal,
    pub registry: Arc<dyn ToolRegistry>,
    pub agent_names: Arc<dyn AgentNames>,
    pub pool: SqlitePool,
    subscription: Mutex<Option<SubscriptionId>>,
}

impl Inner {
    /// A card's last line (§5 step 5): "Asked by Ordin", the agent's display name, or "Drafted by
    /// an agent" when the name is not found.
    // spec: ordin-desktop/components/LeanixService#LXS-AN-1
    pub(crate) async fn drafter(
        &self,
        by_ordin: bool,
        workspace_id: WorkspaceId,
        agent: AgentInstanceId,
    ) -> String {
        if by_ordin {
            return ask::drafter_line(None);
        }
        let name = self.agent_names.display_name(workspace_id, agent).await;
        ask::drafter_line(Some(name.as_deref().unwrap_or("an agent")))
    }

    /// Appends one journal entry; a failure is logged, never fatal. Fields are ids, kinds, counts
    /// and codes only.
    pub(crate) async fn entry(
        &self,
        kind: &str,
        ws: WorkspaceId,
        run_id: Option<RunId>,
        summary: &str,
        data: Value,
    ) {
        let appended = self
            .journal
            .append_entry(NewJournalEntry {
                kind: kind.to_owned(),
                component: "leanix_service".to_owned(),
                run_id,
                crew_run_id: None,
                workspace_id: Some(ws),
                summary: summary.to_owned(),
                data,
            })
            .await;
        if appended.is_err() {
            tracing::warn!(target: "ordin_leanix_service", kind = kind, "leanix_service.entry_failed");
        }
    }

    fn tools_changed(&self) {
        if let Ok(name) = ServerName::new(tools::SERVER) {
            self.registry.tools_changed(&name);
        }
    }
}

pub struct LeanixService {
    inner: Arc<Inner>,
}

impl LeanixService {
    pub fn migrations() -> ModuleMigrations {
        ModuleMigrations {
            module: MODULE_NAME,
            sqlite: SQLITE_MIGRATIONS,
            postgres: &[],
        }
    }

    /// Refuses any program but Desktop (LXS_PROGRAM_UNSUPPORTED). Subscribes the approval task,
    /// then runs crash reconciliation (§1).
    pub async fn start(deps: LeanixServiceDeps) -> Result<Arc<Self>, LeanixServiceError> {
        if deps.program != ProgramProfile::Desktop {
            tracing::error!(target: "ordin_leanix_service", "leanix_service.start_refused");
            return Err(LeanixServiceError::Internal {
                code: code::PROGRAM_UNSUPPORTED,
            });
        }
        let pool =
            deps.journal
                .datastore()
                .sqlite()
                .cloned()
                .ok_or(LeanixServiceError::Internal {
                    code: code::PROGRAM_UNSUPPORTED,
                })?;
        let inner = Arc::new(Inner {
            adapter: deps.adapter,
            approvals: deps.approvals,
            journal: deps.journal,
            registry: deps.registry,
            agent_names: deps.agent_names,
            pool,
            subscription: Mutex::new(None),
        });
        let sink = Arc::new(task::ApprovalSink {
            inner: Arc::downgrade(&inner),
        });
        let id = inner.journal.subscribe(sink);
        *inner
            .subscription
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(id);
        let reconciled = inner.reconcile().await;
        let waiting = inner.catch_up().await;
        tracing::info!(
            target: "ordin_leanix_service",
            waiting = waiting,
            reconciled = reconciled,
            "leanix_service.started"
        );
        Ok(Arc::new(LeanixService { inner }))
    }

    /// Stops the approval task.
    pub async fn shutdown(&self) {
        let id = self
            .inner
            .subscription
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(id) = id {
            self.inner.journal.unsubscribe(id);
        }
    }

    pub fn tool_provider(self: &Arc<Self>) -> Arc<dyn ToolProvider> {
        Arc::new(tools::LeanixTools {
            inner: Arc::clone(&self.inner),
        })
    }

    /// `leanix.status`: the connected workspace and whether it needs sign-in. No network call.
    pub async fn status(&self) -> Result<LeanixStatus, LeanixServiceError> {
        let workspace = self
            .inner
            .adapter
            .workspace()
            .await
            .map_err(|e| LeanixServiceError::from_adapter(&e))?;
        let needs_sign_in = match workspace {
            Some(_) => self
                .inner
                .adapter
                .needs_sign_in()
                .await
                .map_err(|e| LeanixServiceError::from_adapter(&e))?,
            None => false,
        };
        Ok(LeanixStatus {
            workspace,
            needs_sign_in,
        })
    }

    /// `leanix.connect`: checks the address, then opens the LeanIX sign-in window (§8).
    pub async fn connect(&self, address: String) -> Result<LeanixWorkspace, LeanixServiceError> {
        LeanixAddress::parse(&address).map_err(|e| LeanixServiceError::from_adapter(&e))?;
        let ws = self
            .inner
            .adapter
            .connect(&address)
            .await
            .map_err(|e| LeanixServiceError::from_adapter(&e))?;
        self.inner.tools_changed();
        self.journal_only(
            "leanix_connected",
            "A LeanIX workspace was connected.",
            json!({ "host": ws.host, "workspace": ws.workspace }),
        )
        .await;
        Ok(ws)
    }

    /// `leanix.sign_in_again`: opens the LeanIX sign-in window for the kept address (§8).
    pub async fn sign_in_again(&self) -> Result<LeanixWorkspace, LeanixServiceError> {
        let ws = self
            .inner
            .adapter
            .sign_in_again()
            .await
            .map_err(|e| LeanixServiceError::from_adapter(&e))?;
        self.inner.tools_changed();
        self.journal_only(
            "leanix_signed_in_again",
            "The person signed in to LeanIX again.",
            json!({ "host": ws.host }),
        )
        .await;
        Ok(ws)
    }

    /// `leanix.disconnect`: after `identity.sign_out`, forgets both passes and removes the window's
    /// storage. Grants and change rows stay.
    pub async fn disconnect(&self) -> Result<(), LeanixServiceError> {
        let forgotten = self.inner.adapter.forget_session().await;
        self.inner.tools_changed();
        forgotten.map_err(|e| LeanixServiceError::from_adapter(&e))
    }

    /// `leanix.set_access`: one agent's permission in one workspace; None removes it.
    pub async fn set_access(
        &self,
        ws: WorkspaceId,
        agent: AgentInstanceId,
        access: Option<LeanixAccess>,
    ) -> Result<(), LeanixServiceError> {
        store::set_grant(&self.inner.pool, ws, agent, access).await?;
        self.inner.tools_changed();
        self.inner
            .entry(
                "leanix_access_set",
                ws,
                None,
                "An agent's LeanIX permission was changed.",
                json!({ "agent_instance_id": agent, "access": access }),
            )
            .await;
        Ok(())
    }

    /// `leanix.access`: every agent permission in a workspace.
    pub async fn access(&self, ws: WorkspaceId) -> Result<Vec<LeanixGrant>, LeanixServiceError> {
        store::grants(&self.inner.pool, ws).await
    }

    /// `leanix.changes`: a workspace's changes, newest first, 100 a page.
    pub async fn changes(
        &self,
        ws: WorkspaceId,
        cursor: Option<String>,
    ) -> Result<Page<LeanixChangeOut>, LeanixServiceError> {
        let bad = || LeanixServiceError::refused("SRV_BAD_CURSOR");
        let after = match cursor {
            None => None,
            Some(text) => {
                let c: Cursor = serde_json::from_value(Value::String(text)).map_err(|_| bad())?;
                Some(c.decode::<(String, String)>().map_err(|_| bad())?)
            }
        };
        let mut rows =
            store::changes_page(&self.inner.pool, ws, after, PAGE_SIZE as i64 + 1).await?;
        let more = rows.len() > PAGE_SIZE;
        rows.truncate(PAGE_SIZE);
        let next_cursor = rows
            .last()
            .filter(|_| more)
            .map(|r| Cursor::encode(&(r.asked_at.to_wire(), r.id.0.to_string())));
        Ok(Page {
            items: rows
                .into_iter()
                .map(|r| LeanixChangeOut {
                    change_id: r.id,
                    kind: r.kind.as_str().to_owned(),
                    target_name: r.target_name,
                    state: r.state,
                    asked_at: r.asked_at,
                    decided_at: r.decided_at,
                    reason: r.reason_detail.or(r.reason_code),
                })
                .collect(),
            next_cursor,
        })
    }

    /// `leanix.try_again`: a new card for a change in `refused` or `not_sent` (§7 step 6).
    pub async fn try_again(
        &self,
        ws: WorkspaceId,
        change: LeanixChangeId,
    ) -> Result<ApprovalId, LeanixServiceError> {
        let row = store::change(&self.inner.pool, change)
            .await?
            .filter(|r| r.workspace_id == ws)
            .ok_or(LeanixServiceError::refused(code::CHANGE_NOT_FOUND))?;
        if !matches!(row.state, ChangeState::Refused | ChangeState::NotSent) {
            return Err(LeanixServiceError::refused(code::CHANGE_NOT_RETRYABLE));
        }
        match self.inner.ask_again(&row).await {
            Ok(asked) => Ok(asked.approval_id),
            Err(AskError::Service(e)) => Err(e),
            Err(AskError::Adapter(e)) => Err(LeanixServiceError::from_adapter(&e)),
            Err(AskError::CheckRefused(_)) => Err(LeanixServiceError::refused(code::CHECK_REFUSED)),
        }
    }

    /// Called by the desktop program when a workspace is removed: deletes its grants and change rows.
    pub async fn workspace_removed(&self, ws: WorkspaceId) -> Result<(), LeanixServiceError> {
        store::remove_workspace(&self.inner.pool, ws).await
    }

    /// An entry with no workspace (connect and sign-in belong to the person, not a workspace).
    async fn journal_only(&self, kind: &str, summary: &str, data: Value) {
        let appended = self
            .inner
            .journal
            .append_entry(NewJournalEntry {
                kind: kind.to_owned(),
                component: "leanix_service".to_owned(),
                run_id: None,
                crew_run_id: None,
                workspace_id: None,
                summary: summary.to_owned(),
                data,
            })
            .await;
        if appended.is_err() {
            tracing::warn!(target: "ordin_leanix_service", kind = kind, "leanix_service.entry_failed");
        }
    }
}
