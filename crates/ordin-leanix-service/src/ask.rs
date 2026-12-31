//! Building a change's card, the check-only run, and asking (LeanixService.md §5, §6).

use ordin_approval::ApprovalRequest;
use ordin_leanix::{
    BookmarkId, FactSheetId, FactSheetRead, GraphqlName, LeanixError, LeanixWorkspace, Lifecycle,
};
use ordin_types::time::Timestamp;
use ordin_types::wire::approval::{AffectedItem, ApprovalAsker, ApprovalContent, RejectStyle};
use ordin_types::wire::rules::ActionProposal;
use ordin_types::{ApprovalId, RunId, WorkspaceId};
use serde_json::{json, Map, Value};

use crate::change::{self, Change};
use crate::error::{code, cut_chars, LeanixServiceError};
use crate::store::{self, ChangeKind, ChangeRow};
use crate::types::{ChangeState, LeanixChangeId};
use crate::Inner;

/// A report copy's state change: a JSON Pointer inside `state` and its new value.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateChange {
    pub pointer: String,
    pub value: Value,
}

/// What a Fact Sheet change is about.
#[derive(Debug, Clone)]
pub(crate) enum Target {
    Create { fs_type: GraphqlName, name: String },
    Change { id: FactSheetId, rev: Option<i64> },
}

/// Why asking failed.
#[derive(Debug)]
pub(crate) enum AskError {
    Service(LeanixServiceError),
    Adapter(LeanixError),
    /// LeanIX refused the check-only run; LeanIX's own text.
    CheckRefused(String),
}

impl From<LeanixServiceError> for AskError {
    fn from(e: LeanixServiceError) -> Self {
        AskError::Service(e)
    }
}

/// A card that was asked: the change row and its approval.
pub(crate) struct Asked {
    pub change_id: LeanixChangeId,
    pub approval_id: ApprovalId,
}

/// Who asked, for the card's last line.
pub(crate) fn drafter_line(agent_name: Option<&str>) -> String {
    match agent_name {
        Some(name) => format!("Drafted by {name}"),
        None => "Asked by Ordin".to_owned(),
    }
}

fn unreadable(e: LeanixError, target: bool) -> AskError {
    if target && e.code == "LEANIX_NOT_FOUND" {
        AskError::Service(LeanixServiceError::refused(code::TARGET_NOT_FOUND))
    } else {
        AskError::Service(LeanixServiceError::Unavailable {
            code: code::CURRENT_UNREADABLE,
        })
    }
}

fn base_read(id: &FactSheetId) -> FactSheetRead {
    FactSheetRead {
        id: id.clone(),
        fs_type: None,
        fields: Vec::new(),
        relations: Vec::new(),
        lifecycle: false,
    }
}

impl Inner {
    async fn connected(&self) -> Result<LeanixWorkspace, AskError> {
        match self.adapter.workspace().await {
            Ok(Some(ws)) => Ok(ws),
            Ok(None) => Err(AskError::Adapter(LeanixError {
                code: "LEANIX_NOT_CONNECTED",
                detail: None,
                retryable: false,
            })),
            Err(e) => Err(AskError::Adapter(e)),
        }
    }

    /// §5 and §6 for `leanix_create_fact_sheet` and `leanix_change_fact_sheet`.
    pub(crate) async fn ask_fact_sheet(
        &self,
        run_id: RunId,
        ws: WorkspaceId,
        last_line: String,
        target: Target,
        changes: Vec<Change>,
    ) -> Result<Asked, AskError> {
        let workspace = self.connected().await?;
        change::check(&changes)?;
        if matches!(target, Target::Change { .. }) && changes.is_empty() {
            return Err(LeanixServiceError::refused(code::CHANGE_EMPTY).into());
        }
        let patches = change::patches(&changes)?;
        // §5 step 3: the relation targets' names.
        let mut targets = Vec::new();
        for c in &changes {
            if let Change::AddRelation { target_id, .. } = c {
                let fs = self
                    .adapter
                    .fact_sheet(&base_read(target_id))
                    .await
                    .map_err(|e| unreadable(e, true))?;
                targets.push(fs.name);
            }
        }
        let wants_lifecycle = changes
            .iter()
            .any(|c| matches!(c, Change::ReplaceLifecycle { .. }));
        let (kind, name, fs_type, rev, target_id, current): (
            ChangeKind,
            String,
            String,
            Option<i64>,
            Option<String>,
            Option<Lifecycle>,
        ) = match &target {
            Target::Create { fs_type, name } => (
                ChangeKind::CreateFactSheet,
                name.clone(),
                fs_type.0.clone(),
                None,
                None,
                None,
            ),
            Target::Change { id, rev } => {
                let base = self
                    .adapter
                    .fact_sheet(&base_read(id))
                    .await
                    .map_err(|e| unreadable(e, false))?;
                let current = if wants_lifecycle {
                    let with = FactSheetRead {
                        fs_type: Some(GraphqlName(base.fs_type.clone())),
                        lifecycle: true,
                        ..base_read(id)
                    };
                    self.adapter
                        .fact_sheet(&with)
                        .await
                        .map_err(|e| unreadable(e, false))?
                        .lifecycle
                } else {
                    None
                };
                // §5 step 4: the read revision when a lifecycle is replaced and none was given.
                let rev = rev.or(wants_lifecycle.then_some(base.rev));
                (
                    ChangeKind::ChangeFactSheet,
                    base.name,
                    base.fs_type,
                    rev,
                    Some(id.0.clone()),
                    current,
                )
            }
        };
        let lines = change::lines(&changes, &targets, current.as_ref());
        let summary = change::changes_text(&lines, &last_line);
        // §5 step 6: the check-only run, with exactly what the approval will send.
        let checked = match &target {
            Target::Create { fs_type, name } => {
                self.adapter
                    .check_create_fact_sheet(fs_type, name, &patches)
                    .await
            }
            Target::Change { id, .. } => {
                self.adapter
                    .check_update_fact_sheet(id, rev, &patches)
                    .await
            }
        };
        if let Err(e) = checked {
            if e.code == "LEANIX_GRAPHQL_ERROR" {
                self.entry(
                    "leanix_change_check_refused",
                    ws,
                    Some(run_id),
                    "LeanIX refused a change's check-only run, so nothing was asked.",
                    json!({ "kind": kind.as_str(), "change_count": changes.len() }),
                )
                .await;
                return Err(AskError::CheckRefused(e.detail.unwrap_or_default()));
            }
            return Err(AskError::Adapter(e));
        }
        let words = change::type_words(&fs_type);
        let (question, verb) = match kind {
            ChangeKind::CreateFactSheet => (
                format!("Create {fs_type} {name} in LeanIX?"),
                "Create in LeanIX",
            ),
            _ => (format!("Change {name} in LeanIX?"), "Change in LeanIX"),
        };
        let body = serde_json::to_string(&patches).map_err(|_| LeanixServiceError::Internal {
            code: code::STORE_UNAVAILABLE,
        })?;
        let pretty = serde_json::to_string_pretty(&patches).unwrap_or_else(|_| body.clone());
        let card = Card {
            question,
            verb,
            label: format!("{words} · {name}"),
            summary,
            content: pretty,
        };
        self.ask(
            run_id,
            ws,
            &workspace,
            card,
            NewRow {
                kind,
                target_id,
                target_name: name,
                fs_type: Some(fs_type),
                rev,
                body,
            },
            changes.len(),
        )
        .await
    }

    /// §6 step 2: `leanix_copy_report`. No check-only run: LeanIX offers none for a bookmark.
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn ask_copy(
        &self,
        run_id: RunId,
        ws: WorkspaceId,
        last_line: String,
        template_id: &BookmarkId,
        name: &str,
        state_changes: &[StateChange],
        only_me: bool,
    ) -> Result<Asked, AskError> {
        let workspace = self.connected().await?;
        let template = self
            .adapter
            .bookmark(template_id)
            .await
            .map_err(AskError::Adapter)?;
        let source = template
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("the report")
            .to_owned();
        let mut copy: Map<String, Value> = template;
        copy.remove("id");
        copy.insert("name".to_owned(), json!(name));
        for sc in state_changes {
            let slot = copy
                .get_mut("state")
                .and_then(|s| s.pointer_mut(&sc.pointer))
                .ok_or(LeanixServiceError::refused(code::STATE_PATH_NOT_FOUND))?;
            *slot = sc.value.clone();
        }
        if only_me {
            for key in ["permittedReadUserIds", "permittedWriteUserIds"] {
                if copy.contains_key(key) {
                    copy.insert(key.to_owned(), json!([]));
                }
            }
        }
        let mut lines = vec![format!("A new report named {name}, copied from {source}")];
        lines.extend(
            state_changes
                .iter()
                .map(|sc| format!("Changes the setting {}", sc.pointer)),
        );
        lines.push(if only_me {
            "Who can see it: only you".to_owned()
        } else {
            format!("Who can see it: the same people as {source}")
        });
        let summary = change::changes_text(&lines, &last_line);
        let mut shown = copy.clone();
        shown.remove("state");
        let body = Value::Object(copy).to_string();
        let card = Card {
            question: format!("Save a copy of {source} as {name} in LeanIX?"),
            verb: "Save copy in LeanIX",
            label: format!("Report · {name}"),
            summary,
            content: serde_json::to_string_pretty(&shown).unwrap_or_default(),
        };
        self.ask(
            run_id,
            ws,
            &workspace,
            card,
            NewRow {
                kind: ChangeKind::CopyReport,
                target_id: Some(template_id.0.clone()),
                target_name: name.to_owned(),
                fs_type: None,
                rev: None,
                body,
            },
            state_changes.len(),
        )
        .await
    }

    /// Asks again for a stored change: a new card and a new row (`try_again`, §7 step 6).
    pub(crate) async fn ask_again(&self, row: &ChangeRow) -> Result<Asked, AskError> {
        let last_line = row
            .summary
            .lines()
            .last()
            .map(str::to_owned)
            .unwrap_or_else(|| drafter_line(None));
        match row.kind {
            ChangeKind::CopyReport => {
                let workspace = self.connected().await?;
                let body: Map<String, Value> =
                    serde_json::from_str(&row.body).map_err(|_| LeanixServiceError::Internal {
                        code: code::STORE_UNAVAILABLE,
                    })?;
                let mut shown = body.clone();
                shown.remove("state");
                // The source's name is in the summary's first line, which `copy_report` writes.
                let prefix = format!("A new report named {}, copied from ", row.target_name);
                let source = row
                    .summary
                    .lines()
                    .next()
                    .and_then(|l| l.strip_prefix(&prefix))
                    .unwrap_or("the report");
                let card = Card {
                    question: format!("Save a copy of {source} as {} in LeanIX?", row.target_name),
                    verb: "Save copy in LeanIX",
                    label: format!("Report · {}", row.target_name),
                    summary: row.summary.clone(),
                    content: serde_json::to_string_pretty(&shown).unwrap_or_default(),
                };
                self.ask(
                    row.run_id,
                    row.workspace_id,
                    &workspace,
                    card,
                    NewRow {
                        kind: row.kind,
                        target_id: row.target_id.clone(),
                        target_name: row.target_name.clone(),
                        fs_type: None,
                        rev: None,
                        body: row.body.clone(),
                    },
                    0,
                )
                .await
            }
            kind => {
                let stored: Vec<Value> =
                    serde_json::from_str(&row.body).map_err(|_| LeanixServiceError::Internal {
                        code: code::STORE_UNAVAILABLE,
                    })?;
                let changes =
                    change::changes_from_patches(&stored).ok_or(LeanixServiceError::Internal {
                        code: code::STORE_UNAVAILABLE,
                    })?;
                let lifecycle = changes
                    .iter()
                    .any(|c| matches!(c, Change::ReplaceLifecycle { .. }));
                let target = match kind {
                    ChangeKind::CreateFactSheet => Target::Create {
                        fs_type: GraphqlName(row.fs_type.clone().unwrap_or_default()),
                        name: row.target_name.clone(),
                    },
                    _ => Target::Change {
                        id: FactSheetId(row.target_id.clone().unwrap_or_default()),
                        // A lifecycle card is rebuilt from LeanIX's current phases and revision.
                        rev: if lifecycle { None } else { row.rev },
                    },
                };
                self.ask_fact_sheet(row.run_id, row.workspace_id, last_line, target, changes)
                    .await
            }
        }
    }

    /// §6 steps 1 and 3: the approval request, then the row and the journal entry.
    #[allow(clippy::too_many_arguments)]
    async fn ask(
        &self,
        run_id: RunId,
        ws: WorkspaceId,
        workspace: &LeanixWorkspace,
        card: Card,
        new: NewRow,
        change_count: usize,
    ) -> Result<Asked, AskError> {
        let affects = vec![AffectedItem::Record { label: card.label }];
        let request = ApprovalRequest {
            workspace_id: ws,
            asked_by: ApprovalAsker::Run { run_id },
            question: cut_chars(&card.question, 120),
            verb: card.verb.to_owned(),
            where_line: format!("LeanIX · {}", workspace.workspace),
            affects: affects.clone(),
            changes: card.summary.clone(),
            content: Some(ApprovalContent::Message {
                // LeanixService.md §6 names "See the exact change", but the Approval Service accepts
                // only the fixed labels of 11 §5.5 (APPR_CONTENT_LABEL_INVALID otherwise); the
                // owner's rule wins. Recorded for the spec catch-up (plan 45 FU-008).
                label: "See the changes".to_owned(),
                text: card.content,
                destination_note: None,
            }),
            reject_style: RejectStyle::NotNow,
            show_details: true,
            proposal: ActionProposal {
                action: "leanix_change".to_owned(),
                destination: format!("leanix:{}/{}", workspace.host, workspace.workspace),
                affects,
                consequence: cut_chars(&card.summary, 2000),
            },
            asker: None,
            leaves_company: false,
            for_task: false,
        };
        let approval = self.approvals.request(request).await.map_err(|e| {
            tracing::warn!(
                target: "ordin_leanix_service",
                code = ordin_types::CodedError::code(&e),
                "leanix_service.approval_failed"
            );
            LeanixServiceError::Unavailable {
                code: code::APPROVAL_UNAVAILABLE,
            }
        })?;
        let row = ChangeRow {
            id: LeanixChangeId::new(),
            workspace_id: ws,
            run_id,
            kind: new.kind,
            target_id: new.target_id,
            target_name: cut_chars(&new.target_name, 255),
            fs_type: new.fs_type,
            rev: new.rev,
            body: new.body,
            summary: card.summary,
            approval_id: approval.approval_id,
            state: ChangeState::WaitingForYou,
            action_key: None,
            result: None,
            reason_code: None,
            reason_detail: None,
            asked_at: Timestamp::now(),
            decided_at: None,
        };
        store::insert_change(&self.pool, &row).await?;
        self.entry(
            "leanix_change_asked",
            ws,
            Some(run_id),
            "A LeanIX change is waiting for the person's approval.",
            json!({ "change_id": row.id, "kind": row.kind.as_str(), "change_count": change_count }),
        )
        .await;
        Ok(Asked {
            change_id: row.id,
            approval_id: approval.approval_id,
        })
    }
}

struct Card {
    question: String,
    verb: &'static str,
    label: String,
    summary: String,
    content: String,
}

struct NewRow {
    kind: ChangeKind,
    target_id: Option<String>,
    target_name: String,
    fs_type: Option<String>,
    rev: Option<i64>,
    body: String,
}
