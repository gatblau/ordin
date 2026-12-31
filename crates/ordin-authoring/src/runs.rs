//! Builder runs (AB-13 to AB-22, AB-24): a state machine persisted in the Journal's datastore.
//! Fixed code decides every round transition and every stop; the agent builder supplies parts
//! and the builder reviewer supplies verdicts, both through the authoring tools.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use ordin_agent_model::{DraftModel, ModelPart, PartKind};
use ordin_format_plugins::{AgentFormat, FormatError, FormatPlugins, ReadRequest, VocabularySet};
use ordin_types::time::Timestamp;
use ordin_types::{AgentInstanceId, PartId, RunId, WorkspaceId};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{Row, SqlitePool};

use crate::error::AuthoringError;
use crate::interview::{Interviews, ResultsFolders};
use crate::rules::{self, PlannedPart, ReportFacts, RoundOutcome, StoredVerdict};
use crate::types::*;
use crate::writer::{read_folder, write_files, PartWriter};

/// The part name the whole-agent verdicts are given under, and the cold review's.
pub const AGENT: &str = "agent";
pub const DESCRIPTION: &str = "description";
/// The rounds of a cold review of a description (AB-11).
pub const COLD_REVIEW_ROUNDS: u8 = 2;
/// The file a settled run writes beside its parts (AB-R-26, AB-22).
pub const REPORT_FILE: &str = "run-report.md";

/// One failing check of the Checker over a round's written parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckFailure {
    pub part: String,
    pub check: String,
    /// The Checker's own reason, given to the builder so it can correct the part (AB-PF-4).
    pub detail: String,
}

/// AB-16 step 2: the Checker over the parts a round wrote.
// The program implements this over the Checker; the fixed catalogue of AB-21 runs here regardless.
// spec: ordin-desktop/components/AuthoringService#AB-16a
#[async_trait]
pub trait PartChecks: Send + Sync {
    async fn check(
        &self,
        folder: &Path,
        parts: &[ModelPart],
    ) -> Result<Vec<CheckFailure>, AuthoringError>;
}

/// AB-16a: the Checker over a written folder's parts, as the Catalogue Service's read of a repository
/// holding them checks them (`Checker::check_as_ingested`): the folder's own vocabulary, stage one on
/// every part, the cross-checks and the ingest rules. Each finding of severity failure is one
/// `CheckFailure`, so a run that passes is never refused by *My agents* (AB-MY-4).
// spec: ordin-desktop/components/AuthoringService#AB-16a
// spec: ordin-desktop/components/AuthoringService#AB-MY-4
pub fn ingest_check_failures(parts: &[ModelPart]) -> Vec<CheckFailure> {
    ordin_checker::Checker::check_as_ingested(parts)
        .into_iter()
        .filter(|f| f.severity == ordin_checker::Severity::Failure)
        .map(|f| CheckFailure {
            part: f.part_identifier.unwrap_or_default(),
            check: f.code,
            detail: f.detail,
        })
        .collect()
}

/// AB-MY-1: *My agents* and the workspace's agents, as the program gives them (CatalogueService.md
/// CAT-MY-3; the Package Catalogue's `add`). A catalogue refusal is `AUTHR_FIELDS_INVALID` at
/// `agent` with its code and detail; a failed write is `AUTHR_STORE_FAILED`.
// spec: ordin-desktop/components/AuthoringService#AB-MY-1
#[async_trait]
pub trait LocalAgents: Send + Sync {
    /// Commits the agent in the passed run's `folder` to *My agents* and returns its
    /// WorkspaceProfile's part. AB-MY-7: the committed copy states its draft parts as approved
    /// (CatalogueService.md CAT-MY-8, `add_built_agent`); the run's folder stays as written.
    // spec: ordin-desktop/components/AuthoringService#AB-MY-7
    async fn add(&self, folder: &Path) -> Result<PartId, AuthoringError>;
    /// Adds `agent` to `workspace`; `None` when the person must finish it on the agent's page (a
    /// pack choice or a trust question).
    async fn install(
        &self,
        workspace: WorkspaceId,
        agent: PartId,
    ) -> Result<Option<AgentInstanceId>, AuthoringError>;
}

/// `BuilderRuns::add_to_my_agents` (AB-MY-1).
// spec: ordin-desktop/components/AuthoringService#AB-MY-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddedAgent {
    pub agent: PartId,
    pub instance: Option<AgentInstanceId>,
}

/// One element of a part and the evidence it traces to, or its gap (AB-R-56).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Element {
    pub text: String,
    #[serde(default)]
    pub traces: Vec<EvidenceRef>,
    #[serde(default)]
    pub gap: Option<String>,
}

/// A part the agent builder submits (`builder_submit_parts`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubmittedPart {
    pub part: String,
    pub kind: PartKind,
    /// The kind's form: `{ metadata, spec, text }`.
    pub fields: Value,
    #[serde(default)]
    pub elements: Vec<Element>,
    /// Improve only: the feedback item this change answers.
    #[serde(default)]
    pub feedback: Option<String>,
}

/// Improve only: a feedback item the builder cannot act on, with its reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Declined {
    pub feedback: String,
    pub reason: String,
}

/// One verdict of the reviewer (`review_submit_verdicts`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubmittedVerdict {
    pub part: String,
    pub criterion: String,
    pub pass: bool,
    #[serde(default)]
    pub feedback: String,
    #[serde(default)]
    pub needs_fact: bool,
}

/// The reviewer's reason for a statement a fix removed (AB-20).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemovedReason {
    pub statement: String,
    pub reason: String,
}

/// A part to redraft, with the feedback the builder gets for it (AB-16 step 1, AB-R-38).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Redraft {
    pub part: String,
    pub feedback: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Removed {
    pub statement: String,
    pub part: String,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalEntry {
    pub entry: u16,
    pub feedback: String,
    /// The part the change alters; `None` for an entry the builder cannot act on.
    pub part: Option<String>,
    pub reason: Option<String>,
    pub accepted_at: Option<Timestamp>,
}

/// `authoring.builder_run`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuilderRunView {
    pub id: BuilderRunId,
    pub operation: BuilderOperation,
    pub description: Option<DescriptionId>,
    pub source: Option<String>,
    pub status: RunStatus,
    pub stop_reason: Option<StopReason>,
    pub round: u8,
    pub round_cap: u8,
    pub authority: Option<Authority>,
    pub strategy: Option<LoopStrategy>,
    pub plan: Vec<PlannedPart>,
    /// While drafting: the parts to (re)draft this round.
    pub redraft: Vec<Redraft>,
    pub verdicts: Vec<StoredVerdict>,
    pub open_failures: Vec<PartVerdict>,
    pub waivers: Vec<Waiver>,
    pub removed: Vec<Removed>,
    pub proposals: Vec<ProposalEntry>,
    /// What made the run stop: incomplete sections or the two contradicting items.
    pub stop_detail: Value,
    pub folder: String,
    pub report: String,
    /// AB-13c: while a fix or improve run drafts, every planned part as it now stands, in the shape
    /// `builder_submit_parts` takes: the latest submitted version, else the source's part as the
    /// format reads it. Empty otherwise.
    // spec: ordin-desktop/components/AuthoringService#AB-13c
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub current: Vec<SubmittedPart>,
}

/// `authoring.builder_runs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuilderRunSummary {
    pub id: BuilderRunId,
    /// The description the run builds from; absent for a run with none (SVC-AB-6).
    // spec: ordin-desktop/components/ServiceApi#SVC-AB-6
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<DescriptionId>,
    pub operation: BuilderOperation,
    pub status: RunStatus,
    pub stop_reason: Option<StopReason>,
    pub round: u8,
    pub updated_at: Timestamp,
}

/// What the reviewer receives: the parts, the evidence they cite, the check results and the
/// criteria; never the builder's conversation (AB-19).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReviewPackage {
    pub run: BuilderRunId,
    pub round: u8,
    pub parts: Vec<SubmittedPart>,
    pub evidence: Vec<DescriptionItem>,
    pub description: Option<String>,
    pub checks: Vec<PartVerdict>,
    pub criteria: Vec<rules::CriterionEntry>,
    /// AB-21a: rules Ordin supplies; an element tracing to one is supported, never a gap.
    pub standard_rules: Vec<rules::StandardRule>,
    pub removed: Vec<Removed>,
    /// The parts and `"agent"` (or `"description"`) that need at least one verdict.
    pub needs_verdicts: Vec<String>,
    /// AB-13f: in a fix or improve, the parts in `parts` this round did not change: carried as
    /// they stand so the whole agent is judged; they need no verdict and no resubmission.
    // spec: ordin-desktop/components/AuthoringService#AB-13f
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub carried: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Detail {
    #[serde(default)]
    plan: Vec<PlannedPart>,
    #[serde(default)]
    stop: Value,
    #[serde(default)]
    cold_review: bool,
    #[serde(default)]
    feedback: Option<String>,
    /// Fix and Improve: `(part, statement)` of the source.
    #[serde(default)]
    source_statements: Vec<(String, String)>,
    /// Import: text kept word for word in the `unclassified` part.
    #[serde(default)]
    unclassified: Vec<String>,
    #[serde(default)]
    unmatched: Vec<String>,
    /// AB-16 step 2's failing checks, written with the round record (AB-R-39).
    #[serde(default)]
    pending_checks: Vec<PartVerdict>,
    /// The parts submitted in the current round.
    #[serde(default)]
    changed: Vec<String>,
    #[serde(default)]
    declined: Vec<Declined>,
    /// Improve: the feedback item each submitted part answers, by part name (AB-20).
    #[serde(default)]
    part_feedback: BTreeMap<String, String>,
    /// AB-13g: the interview came from the source run, not from the person; it groups the run
    /// and is not trace evidence.
    #[serde(default)]
    interview_inherited: bool,
}

struct Head {
    id: BuilderRunId,
    workspace: WorkspaceId,
    operation: BuilderOperation,
    description: Option<DescriptionId>,
    source: Option<String>,
    status: RunStatus,
    stop_reason: Option<StopReason>,
    round: u8,
    round_cap: u8,
    authority: Option<Authority>,
    strategy: Option<LoopStrategy>,
    folder: PathBuf,
    reviewer_run: Option<RunId>,
    detail: Detail,
}

/// A source folder read through the format plug-ins.
pub(crate) struct SourceRead {
    pub(crate) parts: Vec<ModelPart>,
    /// The paths no part took.
    unmatched: Vec<String>,
    /// Their text, which Import keeps word for word.
    unclassified: Vec<String>,
}

/// AB-15: the Vocabulary parts a built agent's profile cites (its `category` and its
/// `audience.roles`), one per axis, written beside the parts as the target's starting files
/// (ADR-088) when the folder lacks them. Implemented by the program over the bundled catalogue.
// spec: ordin-desktop/components/AuthoringService#AB-15a
#[async_trait]
pub trait StartingVocabulary: Send + Sync {
    async fn parts(&self) -> Result<Vec<ModelPart>, AuthoringError>;
}

pub struct BuilderRunsDeps {
    pub pool: SqlitePool,
    pub interviews: Arc<Interviews>,
    pub folders: Arc<dyn ResultsFolders>,
    pub model: Arc<dyn DraftModel>,
    pub formats: Arc<FormatPlugins>,
    pub checks: Arc<dyn PartChecks>,
    pub vocabulary: Arc<dyn StartingVocabulary>,
    pub limits: AuthoringLimits,
    /// AB-MY-1: where a passed run's agent is added.
    pub local_agents: Arc<dyn LocalAgents>,
    /// AB-19's ten minutes; shorter only in tests.
    pub reviewer_timeout: std::time::Duration,
}

pub struct BuilderRuns {
    deps: BuilderRunsDeps,
    writer: PartWriter,
}

fn store<T>(r: Result<T, impl std::fmt::Debug>) -> Result<T, AuthoringError> {
    r.map_err(|_| AuthoringError::StoreFailed)
}

fn parse_id(raw: &str) -> Result<uuid::Uuid, AuthoringError> {
    store(uuid::Uuid::parse_str(raw))
}

fn ts(raw: &str) -> Result<Timestamp, AuthoringError> {
    store(serde_json::from_value(Value::String(raw.to_owned())))
}

fn text_of(fields: &Value) -> String {
    let mut out = Vec::new();
    fn leaves(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::String(s) => out.push(s.clone()),
            Value::Array(a) => a.iter().for_each(|x| leaves(x, out)),
            Value::Object(m) => m.values().for_each(|x| leaves(x, out)),
            _ => {}
        }
    }
    leaves(&fields["spec"], &mut out);
    leaves(&fields["text"], &mut out);
    out.join("\n")
}

impl BuilderRuns {
    /// A round cap outside 1–5 is refused (AB-R-35).
    pub fn new(deps: BuilderRunsDeps) -> Result<Arc<Self>, AuthoringError> {
        deps.limits.validate()?;
        let writer = PartWriter::new(deps.formats.clone());
        Ok(Arc::new(Self { deps, writer }))
    }

    fn pool(&self) -> &SqlitePool {
        &self.deps.pool
    }

    /// AB-13, AB-14, AB-15: a new run. A build from an incomplete description, or from one that
    /// contradicts itself about authority, is stored already stopped.
    // spec: ordin-desktop/components/AuthoringService#AB-13
    pub async fn start(
        self: &Arc<Self>,
        workspace: WorkspaceId,
        operation: BuilderOperation,
        description: Option<DescriptionId>,
        source: Option<String>,
        feedback: Option<String>,
    ) -> Result<BuilderRunView, AuthoringError> {
        use BuilderOperation::*;
        // The source is the path of the agent's folder, read through the format plug-ins.
        // spec: ordin-desktop/components/AuthoringService#AB-13a
        let needs_source = matches!(operation, Review | Fix | Import | Improve | AddSkill);
        if needs_source && source.as_deref().map(str::trim).unwrap_or("").is_empty() {
            return Err(AuthoringError::FieldsInvalid { field: "source" });
        }
        // AB-13b: a passed run's id stands for that run's folder.
        // spec: ordin-desktop/components/AuthoringService#AB-13b
        let source = match source {
            Some(text) if matches!(operation, Review | Fix | Improve | AddSkill) => {
                Some(self.source_of(workspace, text).await?)
            }
            other => other,
        };
        // AB-13g: a fix or improvement of a run, named by id or folder, belongs to that run's
        // interview unless a description is given.
        // spec: ordin-desktop/components/AuthoringService#AB-13g
        let stored_description = match (description, source.as_deref()) {
            (None, Some(path)) if matches!(operation, Fix | Improve) => {
                self.description_of_source(workspace, path).await?
            }
            (given, _) => given,
        };
        let needs_description = matches!(operation, Build | BuildSkill | AddSkill);
        let state = match description {
            Some(id) => {
                if self.deps.interviews.workspace_of(id).await? != workspace {
                    return Err(AuthoringError::DescriptionNotFound);
                }
                Some(self.deps.interviews.state(id).await?)
            }
            None if needs_description => {
                return Err(AuthoringError::FieldsInvalid {
                    field: "description",
                })
            }
            None => None,
        };
        if operation == AddSkill && state.as_ref().map(|s| s.kind) != Some(DescriptionKind::Duty) {
            return Err(AuthoringError::FieldsInvalid {
                field: "description",
            });
        }
        if operation == Improve && feedback.as_deref().map(str::trim).unwrap_or("").is_empty() {
            return Err(AuthoringError::FieldsInvalid { field: "feedback" });
        }
        let id = BuilderRunId::new();
        let folder = self.folder_for(workspace, id)?;
        let mut detail = Detail {
            feedback,
            interview_inherited: description.is_none() && stored_description.is_some(),
            ..Detail::default()
        };
        let mut status = RunStatus::Drafting;
        let mut stop_reason = None;
        let (mut authority, mut strategy) = (None, None);
        if let Some(state) = state.as_ref().filter(|_| needs_description) {
            if !state.open_sections.is_empty() {
                status = RunStatus::Stopped;
                stop_reason = Some(StopReason::IncompleteDescription);
                detail.stop = json!({ "incomplete_sections": state.open_sections });
            } else {
                match rules::authority(state) {
                    Err(conflict) => {
                        let (a, b) = *conflict;
                        status = RunStatus::Stopped;
                        stop_reason = Some(StopReason::AuthorityConflict);
                        detail.stop = json!({ "items": [
                            { "evidence": a.evidence, "text": a.text },
                            { "evidence": b.evidence, "text": b.text } ] });
                    }
                    Ok(found) => {
                        let loop_strategy = rules::strategy(state);
                        authority = Some(found);
                        strategy = Some(loop_strategy);
                        detail.plan = rules::part_plan(operation, found, loop_strategy);
                    }
                }
            }
        }
        let mut source_parts = Vec::new();
        if let Some(path) = source.as_deref().filter(|_| needs_source) {
            let SourceRead {
                parts,
                unmatched,
                unclassified,
            } = self.read_source(Path::new(path.trim()))?;
            if operation != AddSkill {
                detail.plan = parts
                    .iter()
                    .map(|p| PlannedPart {
                        name: p.manifest.metadata.id.clone(),
                        kind: p.kind,
                    })
                    .collect();
            }
            if operation == Import && !unclassified.is_empty() {
                detail.plan.push(PlannedPart {
                    name: "unclassified".to_owned(),
                    kind: PartKind::ContextResource,
                });
            }
            if matches!(operation, Fix | Improve) {
                for part in &parts {
                    let fields = self.deps.model.fields_of(part);
                    for s in rules::statements(&text_of(&fields)) {
                        detail
                            .source_statements
                            .push((part.manifest.metadata.id.clone(), s));
                    }
                }
            }
            detail.unmatched = unmatched;
            detail.unclassified = unclassified;
            source_parts = parts;
        }
        let round_cap = if operation == Review {
            1
        } else {
            self.deps.limits.round_cap
        };
        let now = Timestamp::now().to_wire();
        let round = if status == RunStatus::Stopped { 0 } else { 1 };
        let mut tx = self.pool().begin().await?;
        sqlx::query(
            "INSERT INTO builder_runs (id, workspace_id, operation, description_id, source_ref, status, \
             stop_reason, round, round_cap, authority, strategy, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(id.to_string())
        .bind(workspace.to_string())
        .bind(operation.as_str())
        .bind(stored_description.map(|d| d.to_string()))
        .bind(source.as_deref())
        .bind(status.as_str())
        .bind(stop_reason.map(StopReason::as_str))
        .bind(i64::from(round))
        .bind(i64::from(round_cap))
        .bind(authority.map(Authority::as_str))
        .bind(strategy.map(LoopStrategy::as_str))
        .bind(&now)
        .bind(&now)
        .execute(&mut *tx)
        .await?;
        sqlx::query("INSERT INTO builder_run_detail (run_id, folder, detail) VALUES (?, ?, ?)")
            .bind(id.to_string())
            .bind(folder.to_string_lossy().into_owned())
            .bind(store(serde_json::to_string(&detail))?)
            .execute(&mut *tx)
            .await?;
        if operation == Review {
            // A review judges the source as it is: its parts are round 1's, unchanged.
            for part in &source_parts {
                insert_part(
                    &mut tx,
                    id,
                    1,
                    &part.manifest.metadata.id,
                    part.kind,
                    &self.deps.model.fields_of(part),
                    &[],
                )
                .await?;
            }
        }
        tx.commit().await?;
        tracing::info!(component = "authoring", run_id = %id, operation = operation.as_str(), "authoring.builder_start");
        if let Some(reason) = stop_reason {
            tracing::info!(component = "authoring", run_id = %id, reason = reason.as_str(), "authoring.builder_stop");
            self.settle_files(id).await?;
        } else if operation == Review {
            let names: Vec<String> = source_parts
                .iter()
                .map(|p| p.manifest.metadata.id.clone())
                .collect();
            self.set_changed(id, &names, Vec::new()).await?;
            self.review(id).await?;
        }
        self.view(id).await
    }

    /// AB-11: a cold review of a complete description by the builder reviewer; a second call
    /// after the first round's questions runs the second, and last, round.
    // spec: ordin-desktop/components/AuthoringService#AB-11
    pub async fn cold_review(
        self: &Arc<Self>,
        workspace: WorkspaceId,
        description: DescriptionId,
    ) -> Result<BuilderRunView, AuthoringError> {
        if self.deps.interviews.workspace_of(description).await? != workspace {
            return Err(AuthoringError::DescriptionNotFound);
        }
        let state = self.deps.interviews.state(description).await?;
        if !state.ready_for_cold_review {
            return Err(AuthoringError::FieldsInvalid {
                field: "description",
            });
        }
        let open = sqlx::query(
            "SELECT r.id FROM builder_runs r JOIN builder_run_detail d ON d.run_id = r.id \
             WHERE r.description_id = ? AND r.status IN ('drafting','reviewing') \
             AND json_extract(d.detail, '$.cold_review') = 1",
        )
        .bind(description.to_string())
        .fetch_optional(self.pool())
        .await?;
        let id = match open {
            Some(row) => {
                let raw: String = row.try_get("id")?;
                let id = BuilderRunId(parse_id(&raw)?);
                if self.head(id).await?.status == RunStatus::Reviewing {
                    return self.view(id).await;
                }
                id
            }
            None => {
                let id = BuilderRunId::new();
                let now = Timestamp::now().to_wire();
                let folder = self.folder_for(workspace, id)?;
                let detail = Detail {
                    cold_review: true,
                    changed: vec![DESCRIPTION.to_owned()],
                    ..Detail::default()
                };
                let mut tx = self.pool().begin().await?;
                sqlx::query(
                    "INSERT INTO builder_runs (id, workspace_id, operation, description_id, status, round, \
                     round_cap, created_at, updated_at) VALUES (?, ?, 'review', ?, 'drafting', 1, ?, ?, ?)",
                )
                .bind(id.to_string())
                .bind(workspace.to_string())
                .bind(description.to_string())
                .bind(i64::from(COLD_REVIEW_ROUNDS))
                .bind(&now)
                .bind(&now)
                .execute(&mut *tx)
                .await?;
                sqlx::query(
                    "INSERT INTO builder_run_detail (run_id, folder, detail) VALUES (?, ?, ?)",
                )
                .bind(id.to_string())
                .bind(folder.to_string_lossy().into_owned())
                .bind(store(serde_json::to_string(&detail))?)
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
                id
            }
        };
        self.review(id).await?;
        self.view(id).await
    }

    /// AB-16 steps 1 and 2: the builder's parts for this round, written by fixed code and checked.
    // spec: ordin-desktop/components/AuthoringService#AB-16
    pub async fn submit_parts(
        self: &Arc<Self>,
        id: BuilderRunId,
        mut parts: Vec<SubmittedPart>,
        declined: Vec<Declined>,
    ) -> Result<BuilderRunView, AuthoringError> {
        let head = self.head(id).await?;
        let modes = self.working_modes(&head, &parts).await?;
        for part in &mut parts {
            crate::profile::fill_owner(&mut part.fields);
            if part.kind == PartKind::ControlLoop {
                if let Some(strategy) = head.strategy {
                    crate::profile::fill_strategy(&mut part.fields, strategy);
                }
                crate::profile::fill_modes(&mut part.fields, &modes);
            }
        }
        if head.status != RunStatus::Drafting || head.detail.cold_review {
            return Err(AuthoringError::RunNotSettled {
                status: head.status.as_str().to_owned(),
            });
        }
        if parts.is_empty() {
            return Err(AuthoringError::FieldsInvalidAt {
                at: "parts".to_owned(),
                reason: "none were sent".to_owned(),
            });
        }
        // AB-20: every change of an improvement names the feedback item it answers.
        // spec: ordin-desktop/components/AuthoringService#AB-20a
        if head.operation == BuilderOperation::Improve
            && parts.iter().any(|p| {
                p.feedback
                    .as_deref()
                    .map(str::trim)
                    .unwrap_or("")
                    .is_empty()
            })
        {
            return Err(AuthoringError::FieldsInvalid { field: "feedback" });
        }
        let mut allowed: BTreeSet<String> = self
            .redraft(id, &head)
            .await?
            .into_iter()
            .map(|r| r.part)
            .collect();
        // A whole-agent failure is answered by redrafting whichever parts the builder chooses.
        if allowed.remove(AGENT) {
            allowed.extend(head.detail.plan.iter().map(|p| p.name.clone()));
        }
        let mut seen = BTreeSet::new();
        let mut models = Vec::new();
        // AB-PF-2: a refusal names the part and why; nothing is kept and the round is unchanged.
        // spec: ordin-desktop/components/AuthoringService#AB-PF-2
        let refuse = |part: &str, reason: String| AuthoringError::FieldsInvalidAt {
            at: format!("part {part}"),
            reason,
        };
        let kind_name = |kind: PartKind| match serde_json::to_value(kind) {
            Ok(Value::String(kind)) => kind,
            _ => format!("{kind:?}"),
        };
        for part in &parts {
            let Some(planned) = head.detail.plan.iter().find(|p| p.name == part.part) else {
                let names: Vec<&str> = head.detail.plan.iter().map(|p| p.name.as_str()).collect();
                return Err(refuse(
                    &part.part,
                    format!(
                        "not in the run's plan; the plan's parts are {}",
                        names.join(", ")
                    ),
                ));
            };
            if planned.kind != part.kind {
                return Err(refuse(
                    &part.part,
                    format!(
                        "kind {} given; the plan says {}",
                        kind_name(part.kind),
                        kind_name(planned.kind)
                    ),
                ));
            }
            if !allowed.contains(&part.part) {
                return Err(refuse(
                    &part.part,
                    "not to be redrafted this round; see redraft in builder_run_state".to_owned(),
                ));
            }
            if !seen.insert(part.part.clone()) {
                return Err(refuse(&part.part, "sent twice in this call".to_owned()));
            }
            match self.deps.model.part_from_fields(part.kind, &part.fields) {
                Ok(model) => models.push(model),
                Err(error) => {
                    return Err(refuse(
                        &part.part,
                        format!(
                            "fields do not follow the form for {} ({}: {error:?}); see forms in builder_run_state",
                            kind_name(part.kind),
                            error.code()
                        ),
                    ))
                }
            }
        }
        // AB-PF-5: a build's first round carries every planned part, so no round is spent on a
        // trial of a few; checked after each part's own refusal reasons.
        // spec: ordin-desktop/components/AuthoringService#AB-PF-5
        if head.operation == BuilderOperation::Build && head.round == 1 {
            let sent: BTreeSet<&str> = parts.iter().map(|p| p.part.as_str()).collect();
            let missing: Vec<&str> = head
                .detail
                .plan
                .iter()
                .map(|p| p.name.as_str())
                .filter(|name| !sent.contains(name))
                .collect();
            if !missing.is_empty() {
                return Err(AuthoringError::FieldsInvalidAt {
                    at: "parts".to_owned(),
                    reason: format!(
                        "the first round of a build takes every planned part at once; missing: {}",
                        missing.join(", ")
                    ),
                });
            }
        }
        // AB-13c: a fix's first round sends only the parts it changes; every other part of the
        // source is carried into the run unchanged, written and kept as round 1's.
        // spec: ordin-desktop/components/AuthoringService#AB-13c
        let mut carried: Vec<SubmittedPart> = Vec::new();
        if head.operation == BuilderOperation::Fix && head.round == 1 {
            let sent: BTreeSet<String> = parts.iter().map(|p| p.part.clone()).collect();
            // AB-15d: the web access a sent system role declares reaches the carried profile,
            // where Ordin reads it (AB-15c gives a built profile the same).
            // spec: ordin-desktop/components/AuthoringService#AB-15d
            let role_metadata = parts
                .iter()
                .find(|p| p.kind == PartKind::SystemRole)
                .map(|p| p.fields["metadata"].clone());
            if let Some(path) = head.source.as_deref() {
                for part in self.read_source(Path::new(path.trim()))?.parts {
                    let name = part.manifest.metadata.id.clone();
                    if sent.contains(&name) || !head.detail.plan.iter().any(|p| p.name == name) {
                        continue;
                    }
                    let mut fields = self.deps.model.fields_of(&part);
                    let part = match (&role_metadata, part.kind) {
                        (Some(meta), PartKind::WorkspaceProfile) => {
                            if !fields.get("spec").is_some_and(Value::is_object) {
                                fields["spec"] = json!({});
                            }
                            if let Some(spec) = fields["spec"].as_object_mut() {
                                for key in ["webReading", "webSearch"] {
                                    if meta.get(key) == Some(&json!(true)) {
                                        spec.insert(key.to_owned(), json!(true));
                                    } else {
                                        spec.remove(key);
                                    }
                                }
                            }
                            self.deps
                                .model
                                .part_from_fields(part.kind, &fields)
                                .map_err(|_| AuthoringError::StoreFailed)?
                        }
                        // AB-15e: a carried control loop names its modes by identifier too.
                        (_, PartKind::ControlLoop) => {
                            let before = fields.clone();
                            crate::profile::fill_modes(&mut fields, &modes);
                            if fields == before {
                                part
                            } else {
                                self.deps
                                    .model
                                    .part_from_fields(part.kind, &fields)
                                    .map_err(|_| AuthoringError::StoreFailed)?
                            }
                        }
                        _ => part,
                    };
                    carried.push(SubmittedPart {
                        part: name,
                        kind: part.kind,
                        fields,
                        elements: Vec::new(),
                        feedback: None,
                    });
                    models.push(part);
                }
            }
        }
        let with_carried: Vec<SubmittedPart> =
            parts.iter().chain(carried.iter()).cloned().collect();
        // Fixed code writes the parts (Improve writes only what the person accepts), and with them
        // the agent's WorkspaceProfile, which lists every part written so far (AB-15).
        let mut starting: Vec<ModelPart> = Vec::new();
        if head.operation != BuilderOperation::Improve {
            if let Some(profile) = self.profile(&head, &with_carried).await? {
                models.push(profile);
            }
            let vocabulary = self.deps.vocabulary.parts().await?;
            self.writer.write(
                &head.folder,
                AgentFormat::Ordin,
                models.clone(),
                BTreeMap::new(),
                vocabulary.clone(),
            )?;
            // The Checker reads the terms a part cites against the workspace's vocabulary, the same
            // vocabulary the write starts from (AB-PF-4).
            // spec: ordin-desktop/components/AuthoringService#AB-PF-4
            starting = vocabulary;
        }
        // AB-16a: the checks read the folder as written, as *My agents* reads it on install: every
        // part of every round and only the vocabulary the folder carries.
        let written = if head.operation == BuilderOperation::Improve {
            None
        } else {
            Some(self.read_written(&head.folder)?)
        };
        let earlier = self.latest_parts(id).await?;
        let mut failing = self.fixed_checks(&head, &parts).await?;
        // The Checker names a part by its identifier; a verdict names it as the plan does. A finding
        // on the profile, which fixed code composes, belongs to the system role it is built around.
        let planned_name = |identifier: &str| -> String {
            if let Some(p) = parts
                .iter()
                .chain(earlier.iter())
                .find(|p| p.fields["metadata"]["id"].as_str() == Some(identifier))
            {
                return p.part.clone();
            }
            let profile = models.iter().any(|m| {
                m.kind == PartKind::WorkspaceProfile && m.manifest.metadata.id == identifier
            });
            match head
                .detail
                .plan
                .iter()
                .find(|p| p.kind == PartKind::SystemRole)
            {
                Some(role) if profile => role.name.clone(),
                _ => identifier.to_owned(),
            }
        };
        let checked = match written {
            Some(written) => written,
            None => {
                let mut checked = models.clone();
                checked.extend(starting.into_iter().filter(|v| {
                    !models
                        .iter()
                        .any(|m| m.manifest.metadata.id == v.manifest.metadata.id)
                }));
                checked
            }
        };
        for f in self.deps.checks.check(&head.folder, &checked).await? {
            // A finding on a starting vocabulary part is not the builder's to correct.
            if starting_id(&checked, &models, &f.part) {
                continue;
            }
            failing.push(PartVerdict {
                part: planned_name(&f.part),
                criterion: rules::check_criterion(&f.check),
                pass: false,
                feedback: f.detail,
            });
        }
        let mut tx = self.pool().begin().await?;
        for part in parts.iter().chain(carried.iter()) {
            insert_part(
                &mut tx,
                id,
                head.round,
                &part.part,
                part.kind,
                &part.fields,
                &part.elements,
            )
            .await?;
        }
        tx.commit().await?;
        let names: Vec<String> = parts.iter().map(|p| p.part.clone()).collect();
        let mut detail = head.detail.clone();
        detail.pending_checks = failing;
        detail.changed = names;
        detail.declined = declined;
        for part in &parts {
            if let Some(feedback) = &part.feedback {
                detail
                    .part_feedback
                    .insert(part.part.clone(), feedback.trim().to_owned());
            }
        }
        self.save_detail(id, &detail).await?;
        self.update_removed(id, &head).await?;
        if head.operation == BuilderOperation::Improve {
            self.store_proposals(id, &head).await?;
        }
        self.review(id).await?;
        self.view(id).await
    }

    /// AB-15: the built agent's WorkspaceProfile over the latest parts of every round, this round's
    /// replacing earlier ones; `None` for a run whose plan has no system role (a skill) or carries
    /// a profile of its own (a fix or import of an agent that has one).
    // spec: ordin-desktop/components/AuthoringService#AB-15a
    async fn profile(
        &self,
        head: &Head,
        parts: &[SubmittedPart],
    ) -> Result<Option<ModelPart>, AuthoringError> {
        let has = |kind: PartKind| head.detail.plan.iter().any(|p| p.kind == kind);
        if !has(PartKind::SystemRole) || has(PartKind::WorkspaceProfile) {
            return Ok(None);
        }
        let mut latest: BTreeMap<String, SubmittedPart> = self
            .latest_parts(head.id)
            .await?
            .into_iter()
            .map(|p| (p.part.clone(), p))
            .collect();
        for part in parts {
            latest.insert(part.part.clone(), part.clone());
        }
        let members: Vec<crate::profile::Member> = head
            .detail
            .plan
            .iter()
            .filter_map(|planned| latest.get(&planned.name))
            .filter_map(|p| {
                p.fields["metadata"]["id"]
                    .as_str()
                    .map(|id| crate::profile::Member {
                        kind: p.kind,
                        id: id.to_owned(),
                    })
            })
            .collect();
        let role = latest.values().find(|p| p.kind == PartKind::SystemRole);
        let role_text = |key: &str| {
            role.and_then(|r| r.fields["metadata"][key].as_str())
                .unwrap_or("")
                .to_owned()
        };
        let (name, purpose) = match head.description {
            Some(d) => {
                let state = self.deps.interviews.state(d).await?;
                let purpose = state
                    .section(SectionKey::Identity)
                    .and_then(|s| s.items.iter().find(|i| i.superseded_by.is_none()))
                    .map(|i| i.text.clone())
                    .unwrap_or_default();
                (state.title, purpose)
            }
            None => (role_text("name"), role_text("description")),
        };
        let name = if name.trim().is_empty() {
            "Agent".to_owned()
        } else {
            name
        };
        let authority = head.authority.unwrap_or(Authority::RoutesOnly);
        let role_metadata = role
            .map(|r| r.fields["metadata"].clone())
            .unwrap_or(Value::Null);
        crate::profile::profile_part(
            self.deps.model.as_ref(),
            &name,
            &purpose,
            authority,
            &members,
            &role_metadata,
        )
        .map(Some)
    }

    /// AB-19: what the reviewer judges this round.
    pub async fn drafts(&self, id: BuilderRunId) -> Result<ReviewPackage, AuthoringError> {
        let head = self.head(id).await?;
        // AB-13f: a fix or improve is judged as a whole agent: every planned part as it stands,
        // the ones this round did not change marked as carried.
        // spec: ordin-desktop/components/AuthoringService#AB-13f
        let whole = matches!(
            head.operation,
            BuilderOperation::Fix | BuilderOperation::Improve
        );
        let all: Vec<SubmittedPart> = if whole {
            self.current_parts(&head).await?
        } else {
            self.latest_parts(id).await?
        };
        let (parts, rest): (Vec<SubmittedPart>, Vec<SubmittedPart>) = all
            .into_iter()
            .partition(|p| head.detail.changed.contains(&p.part));
        let carried: Vec<String> = if whole {
            rest.iter().map(|p| p.part.clone()).collect()
        } else {
            Vec::new()
        };
        let (evidence, description) = match head.description {
            Some(d) => {
                let state = self.deps.interviews.state(d).await?;
                let cited: BTreeSet<&EvidenceRef> = parts
                    .iter()
                    .flat_map(|p| p.elements.iter().flat_map(|e| &e.traces))
                    .collect();
                let items = state
                    .sections
                    .iter()
                    .flat_map(|s| s.items.iter())
                    .filter(|i| head.detail.cold_review || cited.contains(&i.evidence))
                    .cloned()
                    .collect();
                (
                    items,
                    head.detail
                        .cold_review
                        .then(|| crate::render::render(&state)),
                )
            }
            None => (Vec::new(), None),
        };
        let mut needs: Vec<String> = head.detail.changed.clone();
        if !head.detail.cold_review {
            needs.push(AGENT.to_owned());
        }
        let mut parts = parts;
        if whole {
            parts.extend(rest);
        }
        Ok(ReviewPackage {
            run: id,
            round: head.round,
            parts,
            evidence,
            description,
            checks: head.detail.pending_checks.clone(),
            criteria: rules::criteria().to_vec(),
            standard_rules: rules::standard_rules().to_vec(),
            removed: self.removed(id).await?,
            needs_verdicts: needs,
            carried,
        })
    }

    /// AB-16 steps 3 and 4, AB-17: the reviewer's verdicts end the round; the round record is
    /// written once, with them.
    // spec: ordin-desktop/components/AuthoringService#AB-19
    pub async fn submit_verdicts(
        self: &Arc<Self>,
        id: BuilderRunId,
        reviewer_run: RunId,
        verdicts: Vec<SubmittedVerdict>,
        reasons: Vec<RemovedReason>,
    ) -> Result<BuilderRunView, AuthoringError> {
        let head = self.head(id).await?;
        if head.status != RunStatus::Reviewing {
            return Err(AuthoringError::RunNotSettled {
                status: head.status.as_str().to_owned(),
            });
        }
        if head.reviewer_run.is_some_and(|r| r != reviewer_run) {
            return Err(AuthoringError::ToolNotOffered);
        }
        if let Some(v) = verdicts
            .iter()
            .find(|v| !rules::known_criterion(&v.criterion))
        {
            return Err(AuthoringError::UnknownCriterion {
                criterion: v.criterion.clone(),
            });
        }
        let package = self.drafts(id).await?;
        let judged: BTreeSet<&str> = verdicts.iter().map(|v| v.part.as_str()).collect();
        if package
            .needs_verdicts
            .iter()
            .any(|p| !judged.contains(p.as_str()))
            || verdicts.iter().any(|v| {
                !package.needs_verdicts.contains(&v.part) && !package.carried.contains(&v.part)
            })
            || verdicts.iter().any(|v| v.feedback.chars().count() > 1_000)
        {
            return Err(AuthoringError::FieldsInvalid { field: "verdicts" });
        }
        let mut all: Vec<(PartVerdict, bool)> = head
            .detail
            .pending_checks
            .iter()
            .map(|v| (v.clone(), false))
            .collect();
        for v in &verdicts {
            all.push((
                PartVerdict {
                    part: v.part.clone(),
                    criterion: v.criterion.clone(),
                    pass: v.pass,
                    feedback: v.feedback.clone(),
                },
                v.needs_fact,
            ));
        }
        let mut tx = self.pool().begin().await?;
        for r in &reasons {
            sqlx::query("UPDATE builder_removed SET reason = ? WHERE run_id = ? AND statement = ?")
                .bind(&r.reason)
                .bind(id.to_string())
                .bind(&r.statement)
                .execute(&mut *tx)
                .await?;
        }
        let unexplained: i64 = sqlx::query(
            "SELECT count(*) AS n FROM builder_removed WHERE run_id = ? AND (reason IS NULL OR trim(reason) = '')",
        )
        .bind(id.to_string())
        .fetch_one(&mut *tx)
        .await?
        .try_get("n")?;
        if unexplained > 0 {
            all.push((
                PartVerdict {
                    part: AGENT.to_owned(),
                    criterion: rules::check_criterion("preserve:reason"),
                    pass: false,
                    feedback: String::new(),
                },
                false,
            ));
        }
        for (v, needs_fact) in &all {
            sqlx::query(
                "INSERT OR REPLACE INTO builder_verdicts (run_id, round, part, criterion, pass, feedback, needs_fact) \
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(id.to_string())
            .bind(i64::from(head.round))
            .bind(&v.part)
            .bind(&v.criterion)
            .bind(v.pass)
            .bind(&v.feedback)
            .bind(*needs_fact)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        let stored = self.verdicts(id).await?;
        let waived = self.waived(id).await?;
        let redrafted = self.redrafted_parts(id, head.round).await?;
        let outcome = rules::after_round(head.round, head.round_cap, &stored, &waived, &redrafted);
        let failed: Vec<String> = rules::open_failures(&stored, &waived)
            .into_iter()
            .map(|v| v.part)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        tracing::info!(component = "authoring", run_id = %id, round = head.round, failed_parts = failed.len(), "authoring.builder_round");
        match outcome {
            RoundOutcome::Passed => self.finish(id, RunStatus::Passed, None).await?,
            RoundOutcome::Stopped(reason) => {
                self.finish(id, RunStatus::Stopped, Some(reason)).await?
            }
            RoundOutcome::NextRound => {
                sqlx::query(
                    "UPDATE builder_runs SET status = 'drafting', round = round + 1, updated_at = ? WHERE id = ?",
                )
                .bind(Timestamp::now().to_wire())
                .bind(id.to_string())
                .execute(self.pool())
                .await?;
                let mut detail = head.detail.clone();
                detail.pending_checks.clear();
                detail.changed = if head.detail.cold_review {
                    vec![DESCRIPTION.to_owned()]
                } else {
                    Vec::new()
                };
                self.save_detail(id, &detail).await?;
            }
        }
        if head.detail.cold_review {
            let left: Vec<String> = rules::open_failures(&stored, &waived)
                .into_iter()
                .map(|v| v.feedback)
                .filter(|f| !f.trim().is_empty())
                .collect();
            if let (Some(d), true) = (head.description, self.head(id).await?.status.settled()) {
                // AB-11: findings left after the last cold-review round are open, never evidence.
                self.deps.interviews.set_open_findings(d, &left).await?;
            }
        }
        self.view(id).await
    }

    /// AB-18: only the person waives, through the Service API; never a tool.
    // spec: ordin-desktop/components/AuthoringService#AB-18
    pub async fn waive(
        &self,
        id: BuilderRunId,
        part: &str,
        criterion: &str,
    ) -> Result<BuilderRunView, AuthoringError> {
        let head = self.head(id).await?;
        if !head.status.settled() {
            return Err(AuthoringError::RunNotSettled {
                status: head.status.as_str().to_owned(),
            });
        }
        let stored = self.verdicts(id).await?;
        if !stored
            .iter()
            .any(|v| !v.verdict.pass && v.verdict.part == part && v.verdict.criterion == criterion)
        {
            return Err(AuthoringError::FieldsInvalid { field: "criterion" });
        }
        sqlx::query(
            "INSERT OR IGNORE INTO builder_waivers (run_id, part, criterion, waived_at) VALUES (?, ?, ?, ?)",
        )
        .bind(id.to_string())
        .bind(part)
        .bind(criterion)
        .bind(Timestamp::now().to_wire())
        .execute(self.pool())
        .await?;
        // *Chosen here*: a stopped run whose every open failure is now waived has passed (AB-17's
        // first rule, "fails only waived criteria").
        if head.status == RunStatus::Stopped
            && head.stop_reason != Some(StopReason::IncompleteDescription)
            && head.stop_reason != Some(StopReason::AuthorityConflict)
            && head.stop_reason != Some(StopReason::ReviewerUnavailable)
            && rules::open_failures(&stored, &self.waived(id).await?).is_empty()
        {
            self.finish(id, RunStatus::Passed, None).await?;
        } else {
            self.settle_files(id).await?;
        }
        self.view(id).await
    }

    /// AB-20: only the entries the person accepts are applied; each is written by fixed code.
    pub async fn accept_proposal(
        &self,
        id: BuilderRunId,
        entries: &[u16],
    ) -> Result<BuilderRunView, AuthoringError> {
        let head = self.head(id).await?;
        if !head.status.settled() {
            return Err(AuthoringError::RunNotSettled {
                status: head.status.as_str().to_owned(),
            });
        }
        let proposals = self.proposals(id).await?;
        let latest = self.latest_parts(id).await?;
        let mut models = Vec::new();
        for n in entries {
            let entry = proposals
                .iter()
                .find(|p| p.entry == *n)
                .ok_or(AuthoringError::FieldsInvalid { field: "entries" })?;
            let part = entry
                .part
                .as_ref()
                .and_then(|name| latest.iter().find(|p| &p.part == name))
                .ok_or(AuthoringError::FieldsInvalid { field: "entries" })?;
            models.push(
                self.deps
                    .model
                    .part_from_fields(part.kind, &part.fields)
                    .map_err(|_| AuthoringError::FieldsInvalid { field: "entries" })?,
            );
        }
        let vocabulary = self.deps.vocabulary.parts().await?;
        self.writer.write(
            &head.folder,
            AgentFormat::Ordin,
            models,
            BTreeMap::new(),
            vocabulary,
        )?;
        let now = Timestamp::now().to_wire();
        for n in entries {
            sqlx::query(
                "UPDATE builder_proposals SET accepted_at = ? WHERE run_id = ? AND entry = ?",
            )
            .bind(&now)
            .bind(id.to_string())
            .bind(i64::from(*n))
            .execute(self.pool())
            .await?;
        }
        self.view(id).await
    }

    /// `authoring.builder_runs`, newest first.
    pub async fn runs(
        &self,
        workspace: WorkspaceId,
    ) -> Result<Vec<BuilderRunSummary>, AuthoringError> {
        let rows = sqlx::query(
            "SELECT id, description_id, operation, status, stop_reason, round, updated_at FROM builder_runs \
             WHERE workspace_id = ? ORDER BY updated_at DESC, id DESC",
        )
        .bind(workspace.to_string())
        .fetch_all(self.pool())
        .await?;
        rows.iter()
            .map(|r| {
                let id: String = r.try_get("id")?;
                let description: Option<String> = r.try_get("description_id")?;
                let op: String = r.try_get("operation")?;
                let status: String = r.try_get("status")?;
                let stop: Option<String> = r.try_get("stop_reason")?;
                let round: i64 = r.try_get("round")?;
                let at: String = r.try_get("updated_at")?;
                Ok(BuilderRunSummary {
                    id: BuilderRunId(parse_id(&id)?),
                    description: description
                        .map(|d| parse_id(&d).map(DescriptionId))
                        .transpose()?,
                    operation: store(op.parse())?,
                    status: store(status.parse())?,
                    stop_reason: stop.map(|s| store(s.parse())).transpose()?,
                    round: store(u8::try_from(round))?,
                    updated_at: ts(&at)?,
                })
            })
            .collect()
    }

    /// AB-LS-1: the workspace's runs still drafting or reviewing, latest first.
    // spec: ordin-desktop/components/AuthoringService#AB-LS-1
    pub async fn open_runs(&self, workspace: WorkspaceId) -> Result<Vec<Value>, AuthoringError> {
        let rows = sqlx::query(
            "SELECT id, description_id, operation, status, round, round_cap FROM builder_runs \
             WHERE workspace_id = ? AND status IN ('drafting','reviewing') ORDER BY updated_at DESC, id",
        )
        .bind(workspace.to_string())
        .fetch_all(self.pool())
        .await?;
        rows.iter()
            .map(|row| {
                let id: String = row.try_get("id")?;
                let description: Option<String> = row.try_get("description_id")?;
                let operation: String = row.try_get("operation")?;
                let status: String = row.try_get("status")?;
                let round: i64 = row.try_get("round")?;
                let cap: i64 = row.try_get("round_cap")?;
                Ok(serde_json::json!({ "run": id, "description": description, "operation": operation,
                                       "status": status, "round": round, "round_cap": cap }))
            })
            .collect()
    }

    /// AB-MY-1: a passed build or fix of `workspace` is committed to *My agents* and added to the
    /// workspace. Anything else is `AUTHR_RUN_NOT_SETTLED` and nothing is written.
    // spec: ordin-desktop/components/AuthoringService#AB-MY-1
    pub async fn add_to_my_agents(
        &self,
        run: BuilderRunId,
        workspace: WorkspaceId,
    ) -> Result<AddedAgent, AuthoringError> {
        let head = self.head(run).await?;
        if head.workspace != workspace
            || !matches!(
                head.operation,
                BuilderOperation::Build | BuilderOperation::Fix
            )
            || head.status != RunStatus::Passed
        {
            return Err(AuthoringError::RunNotSettled {
                status: head.status.as_str().to_owned(),
            });
        }
        // AB-MY-5: only the interview's newest passed build or fix is added; an older one would
        // install the files a later fix replaced.
        // spec: ordin-desktop/components/AuthoringService#AB-MY-5
        // AB-13g: a run with no interview is compared within its source run's interview.
        let description = match (head.description, head.source.as_deref()) {
            (None, Some(path)) => self.description_of_source(workspace, path).await?,
            (given, _) => given,
        };
        if let Some(newer) = self.newer_passed_run(run, description).await? {
            return Err(AuthoringError::FieldsInvalidAt {
                at: "run".to_owned(),
                reason: newer.0.to_string().chars().take(8).collect(),
            });
        }
        let agent = self.deps.local_agents.add(&head.folder).await?;
        let instance = self.deps.local_agents.install(workspace, agent).await?;
        tracing::info!(
            component = "authoring",
            run_id = %run,
            installed = instance.is_some(),
            "authoring.added_to_my_agents"
        );
        Ok(AddedAgent { agent, instance })
    }

    /// AB-MY-5: the newest passed build or fix run of `run`'s interview that is newer than `run`
    /// (by `updated_at`, then id), if any. A run with no interview has none.
    async fn newer_passed_run(
        &self,
        run: BuilderRunId,
        description: Option<DescriptionId>,
    ) -> Result<Option<BuilderRunId>, AuthoringError> {
        let Some(description) = description else {
            return Ok(None);
        };
        let row = sqlx::query(
            "SELECT n.id FROM builder_runs n JOIN builder_runs r ON r.id = ? \
             WHERE n.workspace_id = r.workspace_id AND n.description_id = ? AND n.id <> r.id \
             AND n.status = 'passed' AND n.operation IN ('build','fix') \
             AND (n.updated_at > r.updated_at OR (n.updated_at = r.updated_at AND n.id > r.id)) \
             ORDER BY n.updated_at DESC, n.id DESC LIMIT 1",
        )
        .bind(run.to_string())
        .bind(description.to_string())
        .fetch_optional(self.pool())
        .await?;
        row.map(|r| {
            let id: String = r.try_get("id")?;
            Ok(BuilderRunId(parse_id(&id)?))
        })
        .transpose()
    }

    /// AB-13g: the interview of `workspace`'s run whose folder is `source`, if `source` is a
    /// run's folder and that run has one.
    // spec: ordin-desktop/components/AuthoringService#AB-13g
    async fn description_of_source(
        &self,
        workspace: WorkspaceId,
        source: &str,
    ) -> Result<Option<DescriptionId>, AuthoringError> {
        let path = Path::new(source.trim());
        let Some(uuid) = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| uuid::Uuid::parse_str(n).ok())
        else {
            return Ok(None);
        };
        let run = BuilderRunId(uuid);
        if self.folder_for(workspace, run).ok().as_deref() != Some(path) {
            return Ok(None);
        }
        match self.head(run).await {
            Ok(head) if head.workspace == workspace => Ok(head.description),
            Ok(_) | Err(AuthoringError::FieldsInvalid { .. }) => Ok(None),
            Err(other) => Err(other),
        }
    }

    /// AB-13b: `source` as given, or, when it is the id of a passed run of `workspace` that wrote
    /// an agent or skill, that run's folder. The id of another workspace's run, or of a run not
    /// passed, is `AUTHR_FIELDS_INVALID` at `source` with the reason.
    // spec: ordin-desktop/components/AuthoringService#AB-13b
    async fn source_of(
        &self,
        workspace: WorkspaceId,
        source: String,
    ) -> Result<String, AuthoringError> {
        use BuilderOperation::*;
        let refused = |reason: &str| AuthoringError::FieldsInvalidAt {
            at: "source".to_owned(),
            reason: reason.to_owned(),
        };
        // AB-13e: a unique short prefix of a run id names the whole run.
        let run = match uuid::Uuid::parse_str(source.trim()) {
            Ok(uuid) => BuilderRunId(uuid),
            Err(_) => match self
                .run_by_prefix(workspace, source.trim(), "source")
                .await?
            {
                Some(run) => run,
                // AB-13h: text that is no folder path may be the agent's interview title.
                None => match self.interview_named(workspace, source.trim()).await? {
                    Some((id, title)) => self.latest_passed_of(workspace, &id, &title).await?,
                    None => return Ok(source),
                },
            },
        };
        let head = match self.head(run).await {
            Ok(head) => head,
            Err(AuthoringError::FieldsInvalid { .. }) => {
                // AB-13h: a full id that is an interview names its latest passed run.
                let id = run.0.to_string();
                let title: Option<String> = sqlx::query_scalar(
                    "SELECT title FROM descriptions WHERE workspace_id = ? AND id = ?",
                )
                .bind(workspace.to_string())
                .bind(&id)
                .fetch_optional(self.pool())
                .await?;
                let Some(title) = title else {
                    return Err(refused("no builder run has this id"));
                };
                let latest = self.latest_passed_of(workspace, &id, &title).await?;
                self.head(latest).await?
            }
            Err(other) => return Err(other),
        };
        let run = head.id;
        if head.workspace != workspace {
            return Err(refused("that run belongs to another workspace"));
        }
        if !matches!(
            head.operation,
            Build | Fix | Improve | BuildSkill | AddSkill
        ) {
            return Err(refused("that run did not write an agent or a skill"));
        }
        if head.status != RunStatus::Passed {
            return Err(refused("that run has not passed"));
        }
        Ok(self
            .folder_for(workspace, run)?
            .to_string_lossy()
            .into_owned())
    }

    /// AB-13h: the interview of `workspace` whose title is `text`, ignoring case and a trailing
    /// " agent"; `None` for a folder path or when no title matches.
    // spec: ordin-desktop/components/AuthoringService#AB-13h
    async fn interview_named(
        &self,
        workspace: WorkspaceId,
        text: &str,
    ) -> Result<Option<(String, String)>, AuthoringError> {
        if text.is_empty() || text.contains('/') || text.contains('\\') || text.starts_with('~') {
            return Ok(None);
        }
        let bare = |t: &str| {
            let t = t.trim().to_lowercase();
            t.strip_suffix(" agent").map(str::to_owned).unwrap_or(t)
        };
        let wanted = bare(text);
        let rows = sqlx::query("SELECT id, title FROM descriptions WHERE workspace_id = ?")
            .bind(workspace.to_string())
            .fetch_all(self.pool())
            .await?;
        for row in &rows {
            let title: String = row.try_get("title")?;
            if bare(&title) == wanted {
                return Ok(Some((row.try_get("id")?, title)));
            }
        }
        Ok(None)
    }

    /// AB-13h: the latest passed run of the interview `id` that wrote an agent or a skill.
    // spec: ordin-desktop/components/AuthoringService#AB-13h
    async fn latest_passed_of(
        &self,
        workspace: WorkspaceId,
        id: &str,
        title: &str,
    ) -> Result<BuilderRunId, AuthoringError> {
        let run: Option<String> = sqlx::query_scalar(
            "SELECT id FROM builder_runs WHERE workspace_id = ? AND description_id = ? \
             AND status = 'passed' AND operation IN ('build','fix','improve','build_skill','add_skill') \
             ORDER BY updated_at DESC, id DESC LIMIT 1",
        )
        .bind(workspace.to_string())
        .bind(id)
        .fetch_optional(self.pool())
        .await?;
        match run {
            Some(run) => Ok(BuilderRunId(parse_id(&run)?)),
            None => Err(AuthoringError::FieldsInvalidAt {
                at: "source".to_owned(),
                reason: format!("{title} has no passed run yet"),
            }),
        }
    }

    /// AB-SF-1: the folder of `workspace`'s run, `<results folder>/agent-builder/<run id>`, for
    /// **Show in folder**. A run of another workspace, or a folder not yet on disk, is
    /// `AUTHR_FIELDS_INVALID` at `run`; the folder is never created here.
    // spec: ordin-desktop/components/AuthoringService#AB-SF-1
    pub async fn run_folder(
        &self,
        run: BuilderRunId,
        workspace: WorkspaceId,
    ) -> Result<PathBuf, AuthoringError> {
        let head = self.head(run).await?;
        if head.workspace != workspace {
            return Err(AuthoringError::FieldsInvalid { field: "run" });
        }
        let folder = self.folder_for(workspace, run)?;
        if !folder.is_dir() {
            return Err(AuthoringError::FieldsInvalid { field: "run" });
        }
        Ok(folder)
    }

    /// AB-13e: the run of `workspace` whose id is `text` in full, or starts with `text` when
    /// `text` is a short id (at least 8 hexadecimal characters, hyphens as in the id). `None`
    /// when `text` is not in that form or no run matches; several matches are
    /// `AUTHR_FIELDS_INVALID` at `at`, listing them.
    // spec: ordin-desktop/components/AuthoringService#AB-13e
    pub async fn run_by_prefix(
        &self,
        workspace: WorkspaceId,
        text: &str,
        at: &str,
    ) -> Result<Option<BuilderRunId>, AuthoringError> {
        let text = text.trim().to_ascii_lowercase();
        if let Ok(uuid) = uuid::Uuid::parse_str(&text) {
            return Ok(Some(BuilderRunId(uuid)));
        }
        let hex = text.chars().filter(char::is_ascii_hexdigit).count();
        if hex < 8 || text.len() > 36 || !text.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
            return Ok(None);
        }
        let rows = sqlx::query(
            "SELECT id FROM builder_runs WHERE workspace_id = ? AND substr(id, 1, ?) = ? \
             ORDER BY updated_at DESC, id LIMIT 11",
        )
        .bind(workspace.to_string())
        .bind(i64::try_from(text.len()).unwrap_or(36))
        .bind(&text)
        .fetch_all(self.pool())
        .await?;
        let ids = rows
            .iter()
            .map(|r| r.try_get::<String, _>("id"))
            .collect::<Result<Vec<_>, _>>()?;
        match ids.as_slice() {
            [] => Ok(None),
            [one] => Ok(Some(BuilderRunId(parse_id(one)?))),
            several => Err(AuthoringError::FieldsInvalidAt {
                at: at.to_owned(),
                reason: format!(
                    "{text} matches several runs, give more of the id: {}",
                    several.join(", ")
                ),
            }),
        }
    }

    /// AB-LS-2: the workspace's latest finished runs (passed, stopped or abandoned), at most
    /// `per_description` for each description (runs with no description count as one group),
    /// latest first.
    // spec: ordin-desktop/components/AuthoringService#AB-LS-2
    pub async fn recent_runs(
        &self,
        workspace: WorkspaceId,
        per_description: usize,
    ) -> Result<Vec<Value>, AuthoringError> {
        let rows = sqlx::query(
            "SELECT id, description_id, operation, status, stop_reason, round, updated_at FROM builder_runs \
             WHERE workspace_id = ? AND status IN ('passed','stopped','abandoned') \
             ORDER BY updated_at DESC, id DESC",
        )
        .bind(workspace.to_string())
        .fetch_all(self.pool())
        .await?;
        let mut counts: std::collections::HashMap<Option<String>, usize> = Default::default();
        let mut out = Vec::new();
        for row in &rows {
            let description: Option<String> = row.try_get("description_id")?;
            let seen = counts.entry(description.clone()).or_default();
            if *seen >= per_description {
                continue;
            }
            *seen += 1;
            let id: String = row.try_get("id")?;
            let operation: String = row.try_get("operation")?;
            let status: String = row.try_get("status")?;
            let stop: Option<String> = row.try_get("stop_reason")?;
            let round: i64 = row.try_get("round")?;
            let at: String = row.try_get("updated_at")?;
            out.push(
                serde_json::json!({ "run": id, "description": description, "operation": operation,
                                         "status": status, "stop_reason": stop, "round": round,
                                         "updated_at": at }),
            );
        }
        Ok(out)
    }

    pub async fn workspace_of(&self, id: BuilderRunId) -> Result<WorkspaceId, AuthoringError> {
        Ok(self.head(id).await?.workspace)
    }

    /// AB-PF-1: for each kind in the plan, the form its `fields` must follow, keyed by the kind as
    /// `builder_submit_parts` takes it.
    // spec: ordin-desktop/components/AuthoringService#AB-PF-1
    pub fn forms(&self, plan: &[PlannedPart]) -> Value {
        let mut forms = serde_json::Map::new();
        for part in plan {
            if let Ok(Value::String(kind)) = serde_json::to_value(part.kind) {
                forms
                    .entry(kind)
                    .or_insert_with(|| self.deps.model.form(part.kind));
            }
        }
        Value::Object(forms)
    }

    /// AB-24: a run is resumed by its recorded status and round only.
    // spec: ordin-desktop/components/AuthoringService#AB-24
    pub async fn view(&self, id: BuilderRunId) -> Result<BuilderRunView, AuthoringError> {
        let head = self.head(id).await?;
        let verdicts = self.verdicts(id).await?;
        let waivers = self.waivers(id).await?;
        let waived = self.waived(id).await?;
        let removed = self.removed(id).await?;
        let redraft = if head.status == RunStatus::Drafting {
            self.redraft(id, &head).await?
        } else {
            Vec::new()
        };
        let report = self.report(&head, &verdicts, &waivers, &removed).await?;
        let current = if head.status == RunStatus::Drafting
            && matches!(
                head.operation,
                BuilderOperation::Fix | BuilderOperation::Improve
            ) {
            self.current_parts(&head).await?
        } else {
            Vec::new()
        };
        Ok(BuilderRunView {
            id,
            operation: head.operation,
            description: head.description,
            source: head.source.clone(),
            status: head.status,
            stop_reason: head.stop_reason,
            round: head.round,
            round_cap: head.round_cap,
            authority: head.authority,
            strategy: head.strategy,
            plan: head.detail.plan.clone(),
            redraft,
            open_failures: rules::open_failures(&verdicts, &waived),
            verdicts,
            waivers,
            removed,
            proposals: self.proposals(id).await?,
            stop_detail: head.detail.stop.clone(),
            folder: head.folder.to_string_lossy().into_owned(),
            report,
            current,
        })
    }

    /// AB-13c: every planned part of a fix or improve run as it now stands: the latest submitted
    /// version, else the source's part read through the format plug-ins. Nothing is copied or
    /// stored; a source no longer readable gives only the submitted parts.
    // spec: ordin-desktop/components/AuthoringService#AB-13c
    async fn current_parts(&self, head: &Head) -> Result<Vec<SubmittedPart>, AuthoringError> {
        let mut by_name: BTreeMap<String, SubmittedPart> = BTreeMap::new();
        if let Some(path) = head.source.as_deref() {
            if let Ok(read) = self.read_source(Path::new(path.trim())) {
                for part in &read.parts {
                    let name = part.manifest.metadata.id.clone();
                    by_name.insert(
                        name.clone(),
                        SubmittedPart {
                            part: name,
                            kind: part.kind,
                            fields: self.deps.model.fields_of(part),
                            elements: Vec::new(),
                            feedback: None,
                        },
                    );
                }
            }
        }
        for part in self.latest_parts(head.id).await? {
            by_name.insert(part.part.clone(), part);
        }
        Ok(head
            .detail
            .plan
            .iter()
            .filter_map(|p| by_name.remove(&p.name))
            .collect())
    }

    /// The reviewer did not start, or gave no verdict in time (AB-19).
    pub async fn reviewer_unavailable(
        &self,
        id: BuilderRunId,
        round: u8,
    ) -> Result<(), AuthoringError> {
        let head = self.head(id).await?;
        if head.status == RunStatus::Reviewing && head.round == round {
            tracing::warn!(component = "authoring", run_id = %id, "authoring.reviewer_unavailable");
            self.finish(
                id,
                RunStatus::Stopped,
                Some(StopReason::ReviewerUnavailable),
            )
            .await?;
        }
        Ok(())
    }

    // ---- internals ----

    /// `<results folder>/agent-builder/<run id>`: the run's output location (AB-R-50).
    fn folder_for(
        &self,
        workspace: WorkspaceId,
        id: BuilderRunId,
    ) -> Result<PathBuf, AuthoringError> {
        let results = self
            .deps
            .folders
            .results_folder(workspace)
            .ok_or(AuthoringError::StoreFailed)?;
        Ok(results.join("agent-builder").join(id.to_string()))
    }

    /// The parts of a source folder, the paths no part took, and their text (Import keeps it).
    /// The run's folder as written, read as the Catalogue Service reads a *My agents* commit: the
    /// Ordin format twice, the second time with the vocabulary the first read found.
    // spec: ordin-desktop/components/AuthoringService#AB-16a
    fn read_written(&self, folder: &Path) -> Result<Vec<ModelPart>, AuthoringError> {
        let tree = read_folder(folder)?;
        let plugin = self.deps.formats.get(ordin_format_plugins::FormatId::Ordin);
        let request = |vocabulary| ReadRequest {
            publisher: "local".to_owned(),
            vocabulary,
            source_label: "builder run".to_owned(),
        };
        let unreadable = |e: FormatError| {
            tracing::error!(
                component = "authoring",
                code = e.code(),
                "authoring.written_unreadable"
            );
            AuthoringError::StoreFailed
        };
        let first = plugin
            .read(&tree, &request(VocabularySet::default()))
            .map_err(unreadable)?;
        let vocabularies: Vec<&ModelPart> = first
            .parts
            .iter()
            .filter(|p| p.kind == PartKind::Vocabulary)
            .collect();
        let vocabulary = VocabularySet::from_parts(&vocabularies).unwrap_or_default();
        Ok(plugin
            .read(&tree, &request(vocabulary))
            .map_err(unreadable)?
            .parts)
    }

    /// The identifiers of the run's working modes: those sent now, those of earlier rounds, and, in
    /// a fix's first round, the source's.
    async fn working_modes(
        &self,
        head: &Head,
        parts: &[SubmittedPart],
    ) -> Result<Vec<String>, AuthoringError> {
        let mut out: Vec<String> = parts
            .iter()
            .chain(self.latest_parts(head.id).await?.iter())
            .filter(|p| p.kind == PartKind::OperatingMode)
            .filter_map(|p| p.fields["metadata"]["id"].as_str().map(str::to_owned))
            .collect();
        if head.operation == BuilderOperation::Fix && head.round == 1 {
            if let Some(path) = head.source.as_deref() {
                if let Ok(source) = self.read_source(Path::new(path.trim())) {
                    out.extend(
                        source
                            .parts
                            .iter()
                            .filter(|p| p.kind == PartKind::OperatingMode)
                            .map(|p| p.manifest.metadata.id.clone()),
                    );
                }
            }
        }
        out.sort();
        out.dedup();
        Ok(out)
    }

    pub(crate) fn read_source(&self, path: &Path) -> Result<SourceRead, AuthoringError> {
        let tree = read_folder(path)?;
        if tree.0.is_empty() {
            return Err(AuthoringError::FieldsInvalid { field: "source" });
        }
        let request = ReadRequest {
            publisher: "local".to_owned(),
            vocabulary: VocabularySet::default(),
            source_label: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        };
        let (_, outcome) = self
            .deps
            .formats
            .read_any(&tree, &request)
            .map_err(|e| match e {
                FormatError::NotRecognised => AuthoringError::FormatNotRecognised,
                other => {
                    tracing::error!(
                        component = "authoring",
                        code = other.code(),
                        "authoring.import_failed"
                    );
                    AuthoringError::StoreFailed
                }
            })?;
        let unmatched: Vec<String> = outcome
            .mapping_report
            .items
            .iter()
            .map(|i| i.source_path.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let unclassified = unmatched
            .iter()
            .filter_map(|p| tree.0.get(p))
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .filter(|t| !t.trim().is_empty())
            .collect();
        Ok(SourceRead {
            parts: outcome.parts,
            unmatched,
            unclassified,
        })
    }

    async fn head(&self, id: BuilderRunId) -> Result<Head, AuthoringError> {
        let row = sqlx::query(
            "SELECT r.workspace_id, r.operation, r.description_id, r.source_ref, r.status, r.stop_reason, \
             r.round, r.round_cap, r.authority, r.strategy, d.folder, d.reviewer_run_id, d.detail \
             FROM builder_runs r JOIN builder_run_detail d ON d.run_id = r.id WHERE r.id = ?",
        )
        .bind(id.to_string())
        .fetch_optional(self.pool())
        .await?
        .ok_or(AuthoringError::FieldsInvalid { field: "run" })?;
        let ws: String = row.try_get("workspace_id")?;
        let op: String = row.try_get("operation")?;
        let desc: Option<String> = row.try_get("description_id")?;
        let status: String = row.try_get("status")?;
        let stop: Option<String> = row.try_get("stop_reason")?;
        let round: i64 = row.try_get("round")?;
        let cap: i64 = row.try_get("round_cap")?;
        let authority: Option<String> = row.try_get("authority")?;
        let strategy: Option<String> = row.try_get("strategy")?;
        let folder: String = row.try_get("folder")?;
        let reviewer: Option<String> = row.try_get("reviewer_run_id")?;
        let detail: String = row.try_get("detail")?;
        Ok(Head {
            id,
            workspace: store(WorkspaceId::parse(&ws))?,
            operation: store(op.parse())?,
            description: desc.map(|d| parse_id(&d).map(DescriptionId)).transpose()?,
            source: row.try_get("source_ref")?,
            status: store(status.parse())?,
            stop_reason: stop.map(|s| store(s.parse())).transpose()?,
            round: store(u8::try_from(round))?,
            round_cap: store(u8::try_from(cap))?,
            authority: authority.map(|a| store(a.parse())).transpose()?,
            strategy: strategy.map(|s| store(s.parse())).transpose()?,
            folder: PathBuf::from(folder),
            reviewer_run: reviewer.map(|r| store(RunId::parse(&r))).transpose()?,
            detail: store(serde_json::from_str(&detail))?,
        })
    }

    async fn save_detail(&self, id: BuilderRunId, detail: &Detail) -> Result<(), AuthoringError> {
        sqlx::query("UPDATE builder_run_detail SET detail = ? WHERE run_id = ?")
            .bind(store(serde_json::to_string(detail))?)
            .bind(id.to_string())
            .execute(self.pool())
            .await?;
        Ok(())
    }

    async fn set_changed(
        &self,
        id: BuilderRunId,
        names: &[String],
        pending: Vec<PartVerdict>,
    ) -> Result<(), AuthoringError> {
        let mut detail = self.head(id).await?.detail;
        detail.changed = names.to_vec();
        detail.pending_checks = pending;
        self.save_detail(id, &detail).await
    }

    /// AB-SA-2: the round waits for its review. The builder asks its sub-agent `reviewer` through
    /// `delegate`, naming this run; `builder_run_state` answers `next: "review"` meanwhile. No
    /// verdict within the time limit stops the run with `ReviewerUnavailable`.
    // spec: ordin-desktop/components/AuthoringService#AB-SA-2
    async fn review(self: &Arc<Self>, id: BuilderRunId) -> Result<(), AuthoringError> {
        let head = self.head(id).await?;
        sqlx::query("UPDATE builder_runs SET status = 'reviewing', updated_at = ? WHERE id = ?")
            .bind(Timestamp::now().to_wire())
            .bind(id.to_string())
            .execute(self.pool())
            .await?;
        sqlx::query("UPDATE builder_run_detail SET reviewer_run_id = NULL WHERE run_id = ?")
            .bind(id.to_string())
            .execute(self.pool())
            .await?;
        let this = Arc::clone(self);
        let (round, wait) = (head.round, self.deps.reviewer_timeout);
        tokio::spawn(async move {
            tokio::time::sleep(wait).await;
            if let Err(e) = this.reviewer_unavailable(id, round).await {
                tracing::error!(component = "authoring", run_id = %id, code = e.code(), "authoring.reviewer_timeout_failed");
            }
        });
        Ok(())
    }

    async fn finish(
        &self,
        id: BuilderRunId,
        status: RunStatus,
        reason: Option<StopReason>,
    ) -> Result<(), AuthoringError> {
        sqlx::query(
            "UPDATE builder_runs SET status = ?, stop_reason = ?, updated_at = ? WHERE id = ?",
        )
        .bind(status.as_str())
        .bind(reason.map(StopReason::as_str))
        .bind(Timestamp::now().to_wire())
        .bind(id.to_string())
        .execute(self.pool())
        .await?;
        if let Some(r) = reason {
            tracing::info!(component = "authoring", run_id = %id, reason = r.as_str(), "authoring.builder_stop");
        }
        self.settle_files(id).await
    }

    /// The report beside the parts, rewritten whenever a settled run changes.
    async fn settle_files(&self, id: BuilderRunId) -> Result<(), AuthoringError> {
        let head = self.head(id).await?;
        let verdicts = self.verdicts(id).await?;
        let waivers = self.waivers(id).await?;
        let removed = self.removed(id).await?;
        let report = self.report(&head, &verdicts, &waivers, &removed).await?;
        std::fs::create_dir_all(&head.folder).map_err(|_| AuthoringError::StoreFailed)?;
        write_files(
            &head.folder,
            &BTreeMap::from([(REPORT_FILE.to_owned(), report.into_bytes())]),
        )
    }

    async fn report(
        &self,
        head: &Head,
        verdicts: &[StoredVerdict],
        waivers: &[Waiver],
        removed: &[Removed],
    ) -> Result<String, AuthoringError> {
        let parts: Vec<String> = head.detail.plan.iter().map(|p| p.name.clone()).collect();
        let removed: Vec<(String, String, Option<String>)> = removed
            .iter()
            .map(|r| (r.statement.clone(), r.part.clone(), r.reason.clone()))
            .collect();
        let gaps: Vec<String> = self
            .latest_parts(head.id)
            .await
            .unwrap_or_default()
            .iter()
            .flat_map(|p| p.elements.iter().filter_map(|e| e.gap.clone()))
            .collect();
        let mut unmatched = head.detail.unmatched.clone();
        unmatched.extend(
            head.detail
                .declined
                .iter()
                .map(|d| format!("{}: {}", d.feedback, d.reason)),
        );
        Ok(rules::render_report(&ReportFacts {
            operation: head.operation,
            status: head.status,
            stop_reason: head.stop_reason,
            parts: &parts,
            verdicts,
            waivers,
            removed: &removed,
            unmatched: &unmatched,
            gaps: &gaps,
            folder: &head.folder.to_string_lossy(),
        }))
    }

    /// AB-16 step 1, AB-R-38: round 1 drafts every planned part; later rounds only the parts
    /// that failed, each with its feedback, and every earlier feedback for a part redrafted twice.
    async fn redraft(&self, id: BuilderRunId, head: &Head) -> Result<Vec<Redraft>, AuthoringError> {
        if head.round <= 1 {
            return Ok(head
                .detail
                .plan
                .iter()
                .map(|p| Redraft {
                    part: p.name.clone(),
                    feedback: head.detail.feedback.iter().cloned().collect(),
                })
                .collect());
        }
        let verdicts = self.verdicts(id).await?;
        let waived = self.waived(id).await?;
        let last = head.round - 1;
        let failing: BTreeSet<String> = verdicts
            .iter()
            .filter(|v| v.round == last && !v.verdict.pass)
            .filter(|v| !waived.contains(&(v.verdict.part.clone(), v.verdict.criterion.clone())))
            .map(|v| v.verdict.part.clone())
            .filter(|p| p == AGENT || head.detail.plan.iter().any(|x| &x.name == p))
            .collect();
        let mut out = Vec::new();
        for part in failing {
            let drafts = self.draft_count(id, &part).await?;
            let feedback = verdicts
                .iter()
                .filter(|v| v.verdict.part == part && !v.verdict.pass)
                .filter(|v| v.round == last || drafts >= 2)
                .map(|v| {
                    if v.verdict.feedback.is_empty() {
                        v.verdict.criterion.clone()
                    } else {
                        format!("{}: {}", v.verdict.criterion, v.verdict.feedback)
                    }
                })
                .collect();
            out.push(Redraft { part, feedback });
        }
        Ok(out)
    }

    async fn draft_count(&self, id: BuilderRunId, part: &str) -> Result<i64, AuthoringError> {
        Ok(
            sqlx::query("SELECT count(*) AS n FROM builder_parts WHERE run_id = ? AND part = ?")
                .bind(id.to_string())
                .bind(part)
                .fetch_one(self.pool())
                .await?
                .try_get("n")?,
        )
    }

    /// Parts submitted in this round that were also drafted in an earlier round.
    async fn redrafted_parts(
        &self,
        id: BuilderRunId,
        round: u8,
    ) -> Result<BTreeSet<String>, AuthoringError> {
        let rows = sqlx::query(
            "SELECT DISTINCT a.part FROM builder_parts a JOIN builder_parts b \
             ON a.run_id = b.run_id AND a.part = b.part AND b.round < a.round WHERE a.run_id = ? AND a.round = ?",
        )
        .bind(id.to_string())
        .bind(i64::from(round))
        .fetch_all(self.pool())
        .await?;
        let mut out = BTreeSet::new();
        for r in rows {
            out.insert(r.try_get::<String, _>("part")?);
        }
        Ok(out)
    }

    /// The latest submitted version of every part.
    async fn latest_parts(&self, id: BuilderRunId) -> Result<Vec<SubmittedPart>, AuthoringError> {
        let rows = sqlx::query(
            "SELECT part, kind, fields, elements FROM builder_parts p WHERE run_id = ?1 \
             AND round = (SELECT max(round) FROM builder_parts q WHERE q.run_id = ?1 AND q.part = p.part) ORDER BY part",
        )
        .bind(id.to_string())
        .fetch_all(self.pool())
        .await?;
        rows.iter()
            .map(|r| {
                let kind: String = r.try_get("kind")?;
                let fields: String = r.try_get("fields")?;
                let elements: String = r.try_get("elements")?;
                Ok(SubmittedPart {
                    part: r.try_get("part")?,
                    kind: store(serde_json::from_value(Value::String(kind)))?,
                    fields: store(serde_json::from_str(&fields))?,
                    elements: store(serde_json::from_str(&elements))?,
                    feedback: None,
                })
            })
            .collect()
    }

    /// AB-21: the fixed catalogue over the submitted parts.
    async fn fixed_checks(
        &self,
        head: &Head,
        parts: &[SubmittedPart],
    ) -> Result<Vec<PartVerdict>, AuthoringError> {
        // AB-13g: an inherited interview is not trace evidence for the fix's parts.
        let evidence = head
            .description
            .filter(|_| !head.detail.interview_inherited);
        let known: Option<BTreeSet<EvidenceRef>> = match evidence {
            Some(d) => Some(
                self.deps
                    .interviews
                    .state(d)
                    .await?
                    .sections
                    .iter()
                    .flat_map(|s| s.items.iter().map(|i| i.evidence.clone()))
                    // AB-21a: a standard safety rule is a known source.
                    .chain(
                        rules::standard_rules()
                            .iter()
                            .map(|r| EvidenceRef(r.id.clone())),
                    )
                    .collect(),
            ),
            None => None,
        };
        let mut out = Vec::new();
        let mut named = Vec::new();
        let mut fail = |part: &str, id: &str| {
            out.push(PartVerdict {
                part: part.to_owned(),
                criterion: rules::check_criterion(id),
                pass: false,
                feedback: String::new(),
            })
        };
        for part in parts {
            let text = text_of(&part.fields);
            if text.trim().is_empty() && part.elements.is_empty() {
                fail(&part.part, "part:empty");
            }
            if let Some(known) = &known {
                let untraced = part.elements.is_empty()
                    || part.elements.iter().any(|e| {
                        e.traces.is_empty()
                            && e.gap.as_deref().map(str::trim).unwrap_or("").is_empty()
                    });
                if untraced {
                    fail(&part.part, "trace:element");
                }
                if part
                    .elements
                    .iter()
                    .flat_map(|e| &e.traces)
                    .any(|t| !known.contains(t))
                {
                    fail(&part.part, "trace:unknown");
                }
            }
            if let Some(re) = rules::check("part:internal-names")
                .and_then(|c| c.pattern.as_deref())
                .and_then(|p| regex::Regex::new(p).ok())
            {
                let all = std::iter::once(text.as_str())
                    .chain(part.elements.iter().map(|e| e.text.as_str()))
                    .collect::<Vec<_>>()
                    .join("\n");
                if re.is_match(&all) {
                    fail(&part.part, "part:internal-names");
                }
            }
            // AB-21b: a `builtin` binding names a tool Ordin really gives an agent.
            // spec: ordin-desktop/components/AuthoringService#AB-21b
            if part.kind == PartKind::ToolBinding {
                let unknown = rules::unknown_builtin_tools(&part.fields);
                if !unknown.is_empty() {
                    named.push(PartVerdict {
                        part: part.part.clone(),
                        criterion: rules::check_criterion("tool:unknown"),
                        pass: false,
                        feedback: rules::unknown_tool_feedback(&unknown),
                    });
                }
            }
            if part.part == "unclassified" {
                let kept = head
                    .detail
                    .unclassified
                    .iter()
                    .all(|t| text.contains(t.as_str()));
                if !kept {
                    fail(&part.part, "import:unclassified");
                }
            }
        }
        if head.authority == Some(Authority::ChangesSystems) {
            let latest = self.latest_parts(head.id).await?;
            let has_rule = parts.iter().chain(latest.iter()).any(|p| {
                p.part == "rule-propose-shared-changes" && !text_of(&p.fields).trim().is_empty()
            });
            if !has_rule {
                fail(AGENT, "agent:shared-changes");
            }
        }
        out.extend(named);
        Ok(out)
    }

    /// AB-20: every source statement absent from the result is listed as removed.
    async fn update_removed(&self, id: BuilderRunId, head: &Head) -> Result<(), AuthoringError> {
        if head.detail.source_statements.is_empty() {
            return Ok(());
        }
        let latest = self.latest_parts(id).await?;
        let mut present: BTreeSet<String> = BTreeSet::new();
        let submitted: BTreeSet<&str> = latest.iter().map(|p| p.part.as_str()).collect();
        for p in &latest {
            present.extend(rules::statements(&text_of(&p.fields)));
        }
        // A part never resubmitted keeps its source text.
        for (part, s) in &head.detail.source_statements {
            if !submitted.contains(part.as_str()) {
                present.insert(s.clone());
            }
        }
        let mut tx = self.pool().begin().await?;
        for (part, s) in &head.detail.source_statements {
            if present.contains(s) {
                sqlx::query("DELETE FROM builder_removed WHERE run_id = ? AND statement = ?")
                    .bind(id.to_string())
                    .bind(s)
                    .execute(&mut *tx)
                    .await?;
            } else {
                sqlx::query(
                    "INSERT OR IGNORE INTO builder_removed (run_id, statement, part) VALUES (?, ?, ?)",
                )
                .bind(id.to_string())
                .bind(s)
                .bind(part)
                .execute(&mut *tx)
                .await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }

    /// AB-20: one proposal entry per changed part, naming the feedback item it answers, then one
    /// per item the builder declined, with its reason.
    // spec: ordin-desktop/components/AuthoringService#AB-20
    // spec: ordin-desktop/components/AuthoringService#AB-20a
    async fn store_proposals(&self, id: BuilderRunId, head: &Head) -> Result<(), AuthoringError> {
        let latest = self.latest_parts(id).await?;
        let mut tx = self.pool().begin().await?;
        sqlx::query("DELETE FROM builder_proposals WHERE run_id = ?")
            .bind(id.to_string())
            .execute(&mut *tx)
            .await?;
        let detail: Detail = store(serde_json::from_str(
            &sqlx::query("SELECT detail FROM builder_run_detail WHERE run_id = ?")
                .bind(id.to_string())
                .fetch_one(&mut *tx)
                .await?
                .try_get::<String, _>("detail")?,
        ))?;
        let whole = head.detail.feedback.clone().unwrap_or_default();
        let mut entry: i64 = 0;
        for p in &latest {
            entry += 1;
            let feedback = detail.part_feedback.get(&p.part).unwrap_or(&whole);
            sqlx::query(
                "INSERT INTO builder_proposals (run_id, entry, feedback, part) VALUES (?, ?, ?, ?)",
            )
            .bind(id.to_string())
            .bind(entry)
            .bind(feedback)
            .bind(&p.part)
            .execute(&mut *tx)
            .await?;
        }
        for d in &detail.declined {
            entry += 1;
            sqlx::query(
                "INSERT INTO builder_proposals (run_id, entry, feedback, reason) VALUES (?, ?, ?, ?)",
            )
            .bind(id.to_string())
            .bind(entry)
            .bind(&d.feedback)
            .bind(&d.reason)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn proposals(&self, id: BuilderRunId) -> Result<Vec<ProposalEntry>, AuthoringError> {
        let rows = sqlx::query(
            "SELECT entry, feedback, part, reason, accepted_at FROM builder_proposals WHERE run_id = ? ORDER BY entry",
        )
        .bind(id.to_string())
        .fetch_all(self.pool())
        .await?;
        rows.iter()
            .map(|r| {
                let entry: i64 = r.try_get("entry")?;
                let at: Option<String> = r.try_get("accepted_at")?;
                Ok(ProposalEntry {
                    entry: store(u16::try_from(entry))?,
                    feedback: r.try_get("feedback")?,
                    part: r.try_get("part")?,
                    reason: r.try_get("reason")?,
                    accepted_at: at.map(|a| ts(&a)).transpose()?,
                })
            })
            .collect()
    }

    async fn verdicts(&self, id: BuilderRunId) -> Result<Vec<StoredVerdict>, AuthoringError> {
        let rows = sqlx::query(
            "SELECT round, part, criterion, pass, feedback, needs_fact FROM builder_verdicts \
             WHERE run_id = ? ORDER BY round, part, criterion",
        )
        .bind(id.to_string())
        .fetch_all(self.pool())
        .await?;
        rows.iter()
            .map(|r| {
                let round: i64 = r.try_get("round")?;
                Ok(StoredVerdict {
                    round: store(u8::try_from(round))?,
                    verdict: PartVerdict {
                        part: r.try_get("part")?,
                        criterion: r.try_get("criterion")?,
                        pass: r.try_get("pass")?,
                        feedback: r.try_get("feedback")?,
                    },
                    needs_fact: r.try_get("needs_fact")?,
                })
            })
            .collect()
    }

    async fn waivers(&self, id: BuilderRunId) -> Result<Vec<Waiver>, AuthoringError> {
        let rows = sqlx::query(
            "SELECT part, criterion, waived_at FROM builder_waivers WHERE run_id = ? ORDER BY waived_at, part",
        )
        .bind(id.to_string())
        .fetch_all(self.pool())
        .await?;
        rows.iter()
            .map(|r| {
                let at: String = r.try_get("waived_at")?;
                Ok(Waiver {
                    part: r.try_get("part")?,
                    criterion: r.try_get("criterion")?,
                    by_person_at: ts(&at)?,
                })
            })
            .collect()
    }

    async fn waived(&self, id: BuilderRunId) -> Result<BTreeSet<(String, String)>, AuthoringError> {
        Ok(self
            .waivers(id)
            .await?
            .into_iter()
            .map(|w| (w.part, w.criterion))
            .collect())
    }

    async fn removed(&self, id: BuilderRunId) -> Result<Vec<Removed>, AuthoringError> {
        let rows = sqlx::query(
            "SELECT statement, part, reason FROM builder_removed WHERE run_id = ? ORDER BY part, statement",
        )
        .bind(id.to_string())
        .fetch_all(self.pool())
        .await?;
        rows.iter()
            .map(|r| {
                Ok(Removed {
                    statement: r.try_get("statement")?,
                    part: r.try_get("part")?,
                    reason: r.try_get("reason")?,
                })
            })
            .collect()
    }
}

async fn insert_part(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    id: BuilderRunId,
    round: u8,
    part: &str,
    kind: PartKind,
    fields: &Value,
    elements: &[Element],
) -> Result<(), AuthoringError> {
    let kind = store(serde_json::to_value(kind))?;
    sqlx::query(
        "INSERT OR REPLACE INTO builder_parts (run_id, round, part, kind, fields, elements) VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(id.to_string())
    .bind(i64::from(round))
    .bind(part)
    .bind(kind.as_str().unwrap_or_default())
    .bind(store(serde_json::to_string(fields))?)
    .bind(store(serde_json::to_string(elements))?)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// True when `id` names a part that was checked only as the starting vocabulary.
fn starting_id(checked: &[ModelPart], models: &[ModelPart], id: &str) -> bool {
    checked
        .iter()
        .any(|c| c.manifest.metadata.id == id && c.kind == PartKind::Vocabulary)
        && !models.iter().any(|m| m.manifest.metadata.id == id)
}
