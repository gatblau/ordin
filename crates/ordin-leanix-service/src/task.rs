//! The approval task (LeanixService.md §7) and crash reconciliation (§1 steps 3 and 4).

use std::sync::{Arc, Weak};

use ordin_journal::{EventSink, JournalEvent, NewExternalAction};
use ordin_leanix::{FactSheetId, GraphqlName, Patch, PatchOp, WriteError};
use ordin_types::domain::runs::{ApprovalState, ExternalActionKind, ExternalActionState};
use ordin_types::ExternalActionKey;
use serde_json::{json, Map, Value};

use crate::error::code;
use crate::store::{self, ChangeKind, ChangeRow};
use crate::types::ChangeState;
use crate::Inner;

/// `approval_decided`'s data; other fields are not read.
#[derive(serde::Deserialize)]
struct ApprovalDecided {
    approval_id: ordin_types::ApprovalId,
    state: ApprovalState,
}

/// The Journal sink that carries `approval_decided` to the service.
pub(crate) struct ApprovalSink {
    pub inner: Weak<Inner>,
}

#[async_trait::async_trait]
impl EventSink for ApprovalSink {
    fn name(&self) -> &'static str {
        "leanix_service"
    }

    async fn deliver(&self, event: &JournalEvent) {
        if event.kind != "approval_decided" {
            return;
        }
        let Ok(decided) = serde_json::from_value::<ApprovalDecided>(event.data.clone()) else {
            return;
        };
        if let Some(inner) = self.inner.upgrade() {
            inner.on_decided(decided.approval_id, decided.state).await;
        }
    }

    async fn lagged(&self, _next_seq: u64) {
        tracing::warn!(target: "ordin_leanix_service", "leanix_service.events_lagged");
        if let Some(inner) = self.inner.upgrade() {
            inner.catch_up().await;
        }
    }
}

/// The patches a stored body holds, rebuilt with their checks.
fn stored_patches(body: &str) -> Option<Vec<Patch>> {
    let raw: Vec<Value> = serde_json::from_str(body).ok()?;
    raw.iter()
        .map(|p| {
            let op = match p.get("op")?.as_str()? {
                "add" => PatchOp::Add,
                "replace" => PatchOp::Replace,
                "remove" => PatchOp::Remove,
                _ => return None,
            };
            Some(Patch {
                op,
                path: p.get("path")?.as_str()?.to_owned(),
                value: p.get("value").and_then(Value::as_str).map(str::to_owned),
            })
        })
        .collect()
}

impl Inner {
    /// §7 step 1, for one decided approval.
    pub(crate) async fn on_decided(
        self: &Arc<Self>,
        approval_id: ordin_types::ApprovalId,
        state: ApprovalState,
    ) {
        let Ok(Some(row)) = store::change_by_approval(&self.pool, approval_id).await else {
            return;
        };
        if row.state != ChangeState::WaitingForYou {
            return;
        }
        match state {
            ApprovalState::Pending => {}
            ApprovalState::Rejected | ApprovalState::Expired => {
                let (to, kind, summary) = if state == ApprovalState::Rejected {
                    (
                        ChangeState::Rejected,
                        "leanix_change_rejected",
                        "The person declined a LeanIX change.",
                    )
                } else {
                    (
                        ChangeState::Expired,
                        "leanix_change_expired",
                        "A LeanIX change's approval expired.",
                    )
                };
                if matches!(store::decide(&self.pool, row.id, to).await, Ok(true)) {
                    self.entry(
                        kind,
                        row.workspace_id,
                        Some(row.run_id),
                        summary,
                        json!({ "change_id": row.id }),
                    )
                    .await;
                }
            }
            ApprovalState::Approved => self.apply(row).await,
        }
    }

    /// §7 steps 2 to 4: sent once, never again after an unknown outcome.
    async fn apply(&self, row: ChangeRow) {
        if !matches!(
            store::decide(&self.pool, row.id, ChangeState::Applying).await,
            Ok(true)
        ) {
            return;
        }
        let finish = |state, result: Option<String>, code: Option<&str>, detail: Option<String>| {
            let pool = self.pool.clone();
            let id = row.id;
            let code = code.map(str::to_owned);
            async move {
                let _ = store::finish(
                    &pool,
                    id,
                    state,
                    result.as_deref(),
                    code.as_deref(),
                    detail.as_deref(),
                )
                .await;
            }
        };
        let workspace = match self.adapter.workspace().await {
            Ok(Some(ws)) => ws,
            _ => {
                finish(
                    ChangeState::NotSent,
                    None,
                    Some("LEANIX_NOT_CONNECTED"),
                    None,
                )
                .await;
                return;
            }
        };
        let base = format!("leanix:{}/{}", workspace.host, workspace.workspace);
        let destination = match row.kind {
            ChangeKind::ChangeFactSheet => format!(
                "{base}/fact_sheet/{}",
                row.target_id.clone().unwrap_or_default()
            ),
            ChangeKind::CreateFactSheet => format!("{base}/fact_sheet/new"),
            ChangeKind::CopyReport => format!("{base}/report/new"),
        };
        let Some(send) = Send::of(&row) else {
            finish(
                ChangeState::NotSent,
                None,
                Some(code::STORE_UNAVAILABLE),
                None,
            )
            .await;
            return;
        };
        let key = ExternalActionKey::new();
        let begun = self
            .journal
            .begin_external_action(NewExternalAction {
                action_key: key,
                run_id: Some(row.run_id),
                kind: ExternalActionKind::LeanixChange,
                destination,
            })
            .await;
        if begun.is_err()
            || store::set_action_key(&self.pool, row.id, key)
                .await
                .is_err()
        {
            finish(
                ChangeState::NotSent,
                None,
                Some(code::STORE_UNAVAILABLE),
                None,
            )
            .await;
            if begun.is_ok() {
                let _ = self.journal.refuse_external_action(key).await;
            }
            return;
        }
        let sent: Result<Value, WriteError> = match send {
            Send::Create {
                fs_type,
                name,
                patches,
            } => self
                .adapter
                .create_fact_sheet(&fs_type, &name, &patches)
                .await
                .map(|r| json!({ "id": r.id.0, "name": r.name, "type": r.fs_type, "rev": r.rev })),
            Send::Update { id, rev, patches } => self
                .adapter
                .update_fact_sheet(&id, rev, &patches)
                .await
                .map(|r| json!({ "id": r.id.0, "name": r.name, "type": r.fs_type, "rev": r.rev })),
            Send::Bookmark { body } => self
                .adapter
                .create_bookmark(&body)
                .await
                .map(|r| json!({ "id": r.get("id"), "name": r.get("name") })),
        };
        let data = json!({ "change_id": row.id, "kind": row.kind.as_str() });
        match sent {
            Ok(result) => {
                finish(ChangeState::Applied, Some(result.to_string()), None, None).await;
                let _ = self.journal.confirm_external_action(key).await;
                self.entry(
                    "leanix_change_applied",
                    row.workspace_id,
                    Some(row.run_id),
                    "A LeanIX change was applied.",
                    data,
                )
                .await;
            }
            Err(WriteError::Refused(e)) => {
                finish(ChangeState::Refused, None, Some(e.code), e.detail.clone()).await;
                let _ = self.journal.refuse_external_action(key).await;
                self.entry(
                    "leanix_change_refused",
                    row.workspace_id,
                    Some(row.run_id),
                    "LeanIX refused a change.",
                    json!({ "change_id": row.id, "code": e.code }),
                )
                .await;
            }
            Err(WriteError::NotSent(e)) => {
                finish(ChangeState::NotSent, None, Some(e.code), None).await;
                let _ = self.journal.refuse_external_action(key).await;
            }
            Err(WriteError::UnknownOutcome) => {
                // The external action stays `sent`; the Journal's start-up recovery marks it.
                finish(ChangeState::UnknownOutcome, None, None, None).await;
                self.entry(
                    "leanix_change_unknown_outcome",
                    row.workspace_id,
                    Some(row.run_id),
                    "A LeanIX change may or may not have been applied; it is never sent again.",
                    data,
                )
                .await;
            }
        }
    }

    /// §1 step 3: rows left `applying` by a crash are settled from the journal; never sent again.
    pub(crate) async fn reconcile(&self) -> usize {
        let Ok(rows) = store::changes_in_state(&self.pool, ChangeState::Applying).await else {
            return 0;
        };
        let mut done = 0;
        for row in rows {
            let action = match row.action_key {
                Some(key) => self.journal.external_action(key).await.ok().flatten(),
                None => None,
            };
            let state = match action.map(|a| a.state) {
                Some(ExternalActionState::Confirmed) => ChangeState::Applied,
                Some(ExternalActionState::Refused) => ChangeState::Refused,
                _ => ChangeState::UnknownOutcome,
            };
            let _ = store::finish(&self.pool, row.id, state, None, None, None).await;
            if state == ChangeState::UnknownOutcome {
                self.entry(
                    "leanix_change_unknown_outcome",
                    row.workspace_id,
                    Some(row.run_id),
                    "A LeanIX change may or may not have been applied; it is never sent again.",
                    json!({ "change_id": row.id, "kind": row.kind.as_str() }),
                )
                .await;
            }
            done += 1;
        }
        done
    }

    /// §1 step 4: decisions made while the program was closed.
    pub(crate) async fn catch_up(self: &Arc<Self>) -> usize {
        let Ok(rows) = store::changes_in_state(&self.pool, ChangeState::WaitingForYou).await else {
            return 0;
        };
        let waiting = rows.len();
        for row in rows {
            if let Ok(record) = self.approvals.get(row.approval_id).await {
                if record.state != ApprovalState::Pending {
                    self.on_decided(row.approval_id, record.state).await;
                }
            }
        }
        waiting
    }
}

/// What an approved change sends.
enum Send {
    Create {
        fs_type: GraphqlName,
        name: String,
        patches: Vec<Patch>,
    },
    Update {
        id: FactSheetId,
        rev: Option<i64>,
        patches: Vec<Patch>,
    },
    Bookmark {
        body: Map<String, Value>,
    },
}

impl Send {
    fn of(row: &ChangeRow) -> Option<Send> {
        Some(match row.kind {
            ChangeKind::CreateFactSheet => Send::Create {
                fs_type: GraphqlName(row.fs_type.clone()?),
                name: row.target_name.clone(),
                patches: stored_patches(&row.body)?,
            },
            ChangeKind::ChangeFactSheet => Send::Update {
                id: FactSheetId(row.target_id.clone()?),
                rev: row.rev,
                patches: stored_patches(&row.body)?,
            },
            ChangeKind::CopyReport => Send::Bookmark {
                body: serde_json::from_str(&row.body).ok()?,
            },
        })
    }
}
