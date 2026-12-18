//! §H as amended for the agent builder: the MCP server `authoring`, offered only to the agent
//! builder's agent instance. Every result is structured JSON from fixed code; no tool writes a
//! file, and no tool waives (AB-18).

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use ordin_host::PersonTurnSource;
use ordin_journal::{Journal, NewJournalEntry};
use ordin_mcp_front::{
    ArgumentProblem, ServerName, ServerSpec, SessionGrant, ToolCallContext, ToolFailure, ToolKey,
    ToolOutput, ToolProvider, ToolSpec,
};
use ordin_types::{AgentInstanceId, RunId};

use crate::error::AuthoringError;
use crate::interview::Interviews;
use crate::render::render;
use crate::runs::{
    BuilderRunView, BuilderRuns, Declined, RemovedReason, SubmittedPart, SubmittedVerdict,
};
use crate::types::*;

/// The provider id and its one server.
pub const PROVIDER_ID: &str = "authoring";
pub const SERVER: &str = "authoring";

/// §H3: any string longer than this is refused as file content (ADR-085).
pub const MAX_ARGUMENT_CHARS: usize = 16_384;
/// §H3: field names that carry file contents.
const FILE_FIELDS: [&str; 4] = ["content", "file", "files", "body_text"];

/// The interview tools of the agent builder's session (AB-1 to AB-12).
pub const INTERVIEW_TOOLS: [&str; 8] = [
    "interview_start",
    "interview_state",
    "interview_record",
    "interview_confirm",
    "interview_add_document",
    "interview_refused",
    "description_get",
    "interview_list",
];

/// The builder-run tools of the agent builder's session (AB-11, AB-13 to AB-17).
pub const RUN_TOOLS: [&str; 5] = [
    "cold_review_start",
    "builder_run_start",
    "builder_submit_parts",
    "builder_run_state",
    "builder_add_to_my_agents",
];

/// The builder reviewer's only tools (AB-19); both read or judge, neither writes a part.
pub const REVIEWER_TOOLS: [&str; 2] = ["review_get_drafts", "review_submit_verdicts"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Builder,
    Reviewer,
}

impl Role {
    fn tools(self) -> Vec<&'static str> {
        match self {
            Role::Builder => INTERVIEW_TOOLS
                .iter()
                .chain(RUN_TOOLS.iter())
                .copied()
                .collect(),
            Role::Reviewer => REVIEWER_TOOLS.to_vec(),
        }
    }
}

/// The authoring tool provider; the program registers it with the MCP Front before `start`.
// spec: ordin-desktop/components/AuthoringService#SA-RECON-06
pub struct AuthoringToolProvider {
    interviews: Arc<Interviews>,
    turns: Arc<dyn PersonTurnSource>,
    journal: Arc<Journal>,
    runs: Arc<BuilderRuns>,
    builders: Mutex<HashSet<AgentInstanceId>>,
    reviewers: Mutex<HashSet<AgentInstanceId>>,
}

impl AuthoringToolProvider {
    fn run_output(&self, view: &BuilderRunView) -> ToolOutput {
        run_output(view, self.runs.forms(&view.plan))
    }

    pub fn new(
        interviews: Arc<Interviews>,
        turns: Arc<dyn PersonTurnSource>,
        journal: Arc<Journal>,
        runs: Arc<BuilderRuns>,
    ) -> Self {
        Self {
            interviews,
            turns,
            journal,
            runs,
            builders: Mutex::new(HashSet::new()),
            reviewers: Mutex::new(HashSet::new()),
        }
    }

    /// Marks an agent instance as the bundled agent builder's.
    // The program calls this for every installed agent builder, at start and on each workspace
    // opening.
    // spec: ordin-desktop/components/AuthoringService#AB-19a
    pub fn register_builder_instance(&self, instance: AgentInstanceId) {
        lock(&self.builders).insert(instance);
    }

    /// Marks an agent instance as the builder reviewer's: the sub-agent named `reviewer` of an
    /// installed agent builder. The program calls it for each one it finds, as it does
    /// `register_builder_instance`.
    // spec: ordin-desktop/components/AuthoringService#AB-SA-2
    pub fn register_reviewer_instance(&self, instance: AgentInstanceId) {
        lock(&self.reviewers).insert(instance);
    }

    /// An instance registered as both is treated as neither: the reviewer never writes (AB-19).
    fn role(&self, instance: AgentInstanceId) -> Option<Role> {
        let builder = lock(&self.builders).contains(&instance);
        let reviewer = lock(&self.reviewers).contains(&instance);
        match (builder, reviewer) {
            (true, false) => Some(Role::Builder),
            (false, true) => Some(Role::Reviewer),
            _ => None,
        }
    }

    /// The run must belong to the calling session's workspace.
    /// AB-13e: `run` may be the full id or a unique short prefix of it.
    async fn own_run(
        &self,
        ctx: &ToolCallContext,
        run: &str,
    ) -> Result<BuilderRunId, AuthoringError> {
        let Some(id) = self
            .runs
            .run_by_prefix(ctx.workspace_id, run, "run")
            .await?
        else {
            return Err(AuthoringError::FieldsInvalid { field: "run" });
        };
        if self.runs.workspace_of(id).await? == ctx.workspace_id {
            Ok(id)
        } else {
            Err(AuthoringError::FieldsInvalid { field: "run" })
        }
    }

    fn server() -> Option<ServerName> {
        ServerName::new(SERVER).ok()
    }

    async fn journal_call(&self, ctx: &ToolCallContext, tool: &str, arguments: &Value) {
        let digest = Sha256::digest(arguments.to_string().as_bytes());
        let entry = NewJournalEntry {
            kind: "authoring_tool_call".to_owned(),
            component: "authoring".to_owned(),
            run_id: Some(ctx.run_id),
            crew_run_id: None,
            workspace_id: Some(ctx.workspace_id),
            summary: format!("An authoring tool was called: {tool}."),
            data: json!({ "tool": tool, "arguments_sha256": format!("{digest:x}") }),
        };
        if let Err(error) = self.journal.append_entry(entry).await {
            tracing::warn!(component = "authoring", error = %error, "authoring.tool_call_not_journalled");
        }
    }

    /// The description must belong to the calling session's workspace.
    async fn owned(
        &self,
        ctx: &ToolCallContext,
        id: DescriptionId,
    ) -> Result<DescriptionId, AuthoringError> {
        if self.interviews.workspace_of(id).await? == ctx.workspace_id {
            Ok(id)
        } else {
            Err(AuthoringError::DescriptionNotFound)
        }
    }

    async fn dispatch(
        &self,
        ctx: &ToolCallContext,
        tool: &str,
        arguments: Value,
    ) -> Result<ToolOutput, AuthoringError> {
        let turn = Turn {
            person_turn: self.turns.person_turn(ctx.run_id),
        };
        match tool {
            "interview_start" => {
                let a: StartArgs = parse(arguments)?;
                let state = self
                    .interviews
                    .start(ctx.workspace_id, a.kind, &a.title, a.resume)
                    .await?;
                Ok(state_output(&state))
            }
            "interview_state" => {
                let a: DescriptionArgs = parse(arguments)?;
                let id = self.owned(ctx, a.description).await?;
                Ok(state_output(&self.interviews.state(id).await?))
            }
            "interview_record" => {
                let a: RecordArgs = parse(arguments)?;
                let id = self.owned(ctx, a.description).await?;
                let source = match a.source {
                    RecordSource::Person => ItemSource::Person,
                    RecordSource::ExplicitNone => ItemSource::ExplicitNone,
                };
                let recorded = self
                    .interviews
                    .record(turn, id, a.section, &a.text, source, a.supersedes)
                    .await?;
                Ok(ToolOutput {
                    text: format!("Recorded as {}.", recorded.evidence),
                    structured: Some(json!({
                        "evidence": recorded.evidence,
                        "state": recorded.state,
                        "next": recorded.state.next,
                    })),
                })
            }
            "interview_confirm" => {
                let a: SectionArgs = parse(arguments)?;
                let id = self.owned(ctx, a.description).await?;
                Ok(state_output(
                    &self.interviews.confirm(turn, id, a.section).await?,
                ))
            }
            "interview_add_document" => {
                let a: DocumentArgs = parse(arguments)?;
                let id = self.owned(ctx, a.description).await?;
                Ok(state_output(
                    &self
                        .interviews
                        .add_document(id, &a.name, &a.text, a.filed)
                        .await?,
                ))
            }
            "interview_refused" => {
                let a: SectionArgs = parse(arguments)?;
                let id = self.owned(ctx, a.description).await?;
                Ok(state_output(&self.interviews.refused(id, a.section).await?))
            }
            "description_get" => {
                let a: DescriptionArgs = parse(arguments)?;
                let id = self.owned(ctx, a.description).await?;
                let state = self.interviews.state(id).await?;
                Ok(ToolOutput {
                    text: format!("The description \"{}\".", state.title),
                    structured: Some(json!({ "state": state, "markdown": render(&state) })),
                })
            }
            // spec: ordin-desktop/components/AuthoringService#AB-LS-1
            "interview_list" => {
                let _: ListArgs = parse(arguments)?;
                let open = self.runs.open_runs(ctx.workspace_id).await?;
                // spec: ordin-desktop/components/AuthoringService#AB-LS-2
                let recent = self.runs.recent_runs(ctx.workspace_id, 10).await?;
                let items: Vec<Value> = self
                    .interviews
                    .descriptions(ctx.workspace_id)
                    .await?
                    .into_iter()
                    .map(|d| {
                        let runs: Vec<&Value> = open
                            .iter()
                            .filter(|r| r["description"] == json!(d.id))
                            .collect();
                        let finished: Vec<&Value> = recent
                            .iter()
                            .filter(|r| r["description"] == json!(d.id))
                            .collect();
                        json!({ "description": d.id, "kind": d.kind, "title": d.title,
                                "status": d.status, "updated_at": d.updated_at, "open_runs": runs,
                                "recent_runs": finished })
                    })
                    .collect();
                Ok(ToolOutput {
                    text: format!("{} saved interview(s) in this workspace.", items.len()),
                    structured: Some(json!({ "interviews": items })),
                })
            }
            "cold_review_start" => {
                let a: DescriptionArgs = parse(arguments)?;
                let id = self.owned(ctx, a.description).await?;
                Ok(self.run_output(&self.runs.cold_review(ctx.workspace_id, id).await?))
            }
            "builder_run_start" => {
                let a: RunStartArgs = parse(arguments)?;
                Ok(self.run_output(
                    &self
                        .runs
                        .start(
                            ctx.workspace_id,
                            a.operation,
                            a.description,
                            a.source,
                            a.feedback,
                        )
                        .await?,
                ))
            }
            "builder_submit_parts" => {
                let a: SubmitArgs = parse(arguments)?;
                let id = self.own_run(ctx, &a.run).await?;
                Ok(self.run_output(&self.runs.submit_parts(id, a.parts, a.declined).await?))
            }
            "builder_run_state" => {
                let a: RunArgs = parse(arguments)?;
                let id = self.own_run(ctx, &a.run).await?;
                Ok(self.run_output(&self.runs.view(id).await?))
            }
            // spec: ordin-desktop/components/AuthoringService#AB-MY-8
            "builder_add_to_my_agents" => {
                let a: RunArgs = parse(arguments)?;
                let id = self.own_run(ctx, &a.run).await?;
                if !turn.person_turn {
                    return Err(AuthoringError::FieldsInvalidAt {
                        at: "run".to_owned(),
                        reason: "only the person can add an agent: ask them".to_owned(),
                    });
                }
                let added = self.runs.add_to_my_agents(id, ctx.workspace_id).await?;
                Ok(ToolOutput {
                    text: "Added to My agents.".to_owned(),
                    structured: Some(json!({ "agent": added.agent, "instance": added.instance })),
                })
            }
            _ => Err(AuthoringError::ToolNotOffered),
        }
    }

    async fn dispatch_review(
        &self,
        ctx: &ToolCallContext,
        tool: &str,
        arguments: Value,
    ) -> Result<ToolOutput, AuthoringError> {
        match tool {
            "review_get_drafts" => {
                let a: RunArgs = parse(arguments)?;
                let id = self.own_run(ctx, &a.run).await?;
                let package = self.runs.drafts(id).await?;
                Ok(ToolOutput {
                    text: format!(
                        "Round {}: {} parts to judge.",
                        package.round,
                        package.parts.len()
                    ),
                    structured: serde_json::to_value(&package).ok(),
                })
            }
            "review_submit_verdicts" => {
                let a: VerdictArgs = parse(arguments)?;
                let id = self.own_run(ctx, &a.run).await?;
                Ok(self.run_output(
                    &self
                        .runs
                        .submit_verdicts(id, ctx.run_id, a.verdicts, a.removed_reasons)
                        .await?,
                ))
            }
            _ => Err(AuthoringError::ToolNotOffered),
        }
    }
}

fn run_output(view: &BuilderRunView, forms: Value) -> ToolOutput {
    let what = match (view.status, view.stop_reason) {
        (RunStatus::Stopped, Some(r)) => format!("Stopped: {}.", r.as_str()),
        (status, _) => format!(
            "Round {} of {}: {}.",
            view.round,
            view.round_cap,
            status.as_str()
        ),
    };
    // The report is for the person's screens; the builder gets the state. It never gets the run's
    // folder: Ordin reads the agent and hands the parts over in `current` (AB-13d).
    // spec: ordin-desktop/components/AuthoringService#AB-13d
    ToolOutput {
        text: what,
        structured: Some(json!({
            "run": view.id, "operation": view.operation, "status": view.status,
            "stop_reason": view.stop_reason, "stop_detail": view.stop_detail,
            "round": view.round, "round_cap": view.round_cap,
            "authority": view.authority, "strategy": view.strategy,
            "plan": view.plan, "redraft": view.redraft, "open_failures": view.open_failures,
            // AB-PF-1: the form each planned kind's `fields` must follow.
            // spec: ordin-desktop/components/AuthoringService#AB-PF-1
            "forms": forms,
            // AB-13c: a fix or improve run's parts as they stand, so the builder needs no file access.
            // spec: ordin-desktop/components/AuthoringService#AB-13c
            "current": (!view.current.is_empty()).then(|| view.current.iter().map(|p| json!({
                "part": p.part, "kind": p.kind, "fields": p.fields, "elements": p.elements,
            })).collect::<Vec<_>>()),
            // AB-SA-2: while the round waits for its review, the builder delegates to its
            // sub-agent `reviewer` with this run's id.
            // spec: ordin-desktop/components/AuthoringService#AB-SA-2
            "next": (view.status == RunStatus::Reviewing).then_some("review"),
        })),
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn state_output(state: &InterviewState) -> ToolOutput {
    let next = state
        .next
        .map(|k| format!(" Next: {}.", k.as_str()))
        .unwrap_or_default();
    ToolOutput {
        text: format!(
            "{} of {} required sections complete.{next}",
            state.kind.required().len() - state.open_sections.len(),
            state.kind.required().len()
        ),
        structured: serde_json::to_value(state).ok(),
    }
}

// spec: ordin-desktop/components/AuthoringService#AB-PF-2
fn parse<T: DeserializeOwned>(arguments: Value) -> Result<T, AuthoringError> {
    serde_json::from_value(arguments).map_err(|e| AuthoringError::FieldsInvalidAt {
        at: "arguments".to_owned(),
        reason: e.to_string().chars().take(300).collect(),
    })
}

fn failure(error: &AuthoringError) -> ToolFailure {
    let message = match error {
        AuthoringError::DescriptionExists { existing } => {
            format!("A description with this title exists already: {existing}.")
        }
        AuthoringError::DescriptionNotFound => "No such description in this workspace.".to_owned(),
        AuthoringError::NotConfirmedByPerson { section } => format!(
            "Only the person can confirm or answer for {}; read it back and wait for their reply.",
            section.as_str()
        ),
        AuthoringError::DescriptionTooLarge { limit } => {
            format!("The description would pass its limit of {limit}.")
        }
        AuthoringError::ToolNotOffered => "This tool is not offered to this session.".to_owned(),
        AuthoringError::FieldsInvalid { field } => {
            format!("The {field} are not in the stated form.")
        }
        AuthoringError::FieldsInvalidAt { at, reason } => {
            format!("Refused, nothing was kept and the round is unchanged: {at}: {reason}")
        }
        other => format!("The call failed ({}).", other.code()),
    };
    ToolFailure {
        code: error.code().to_owned(),
        message,
        retryable: error.retryable(),
    }
}

// The tools' arguments: typed, unknown fields refused.

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartArgs {
    kind: DescriptionKind,
    #[serde(default)]
    title: String,
    #[serde(default)]
    resume: Option<DescriptionId>,
}

/// `interview_list` takes no arguments.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListArgs {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DescriptionArgs {
    description: DescriptionId,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum RecordSource {
    Person,
    ExplicitNone,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordArgs {
    description: DescriptionId,
    section: SectionKey,
    text: String,
    source: RecordSource,
    #[serde(default)]
    supersedes: Option<EvidenceRef>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionArgs {
    description: DescriptionId,
    section: SectionKey,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RunStartArgs {
    operation: BuilderOperation,
    #[serde(default)]
    description: Option<DescriptionId>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    feedback: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RunArgs {
    run: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SubmitArgs {
    run: String,
    parts: Vec<SubmittedPart>,
    #[serde(default)]
    declined: Vec<Declined>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VerdictArgs {
    run: String,
    verdicts: Vec<SubmittedVerdict>,
    #[serde(default)]
    removed_reasons: Vec<RemovedReason>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DocumentArgs {
    description: DescriptionId,
    name: String,
    text: String,
    #[serde(default)]
    filed: Vec<FiledExcerpt>,
}

/// §H3: a call that carries file contents is refused before anything else.
fn file_content(value: &Value, at: &str) -> Option<ArgumentProblem> {
    let refused = |at: String| ArgumentProblem {
        at,
        reason: "AUTHR_TOOL_FILE_CONTENT: file contents are never passed to an authoring tool."
            .to_owned(),
    };
    match value {
        Value::String(s) if s.chars().count() > MAX_ARGUMENT_CHARS => Some(refused(at.to_owned())),
        Value::Object(map) => map.iter().find_map(|(k, v)| {
            let here = format!("{at}/{k}");
            if FILE_FIELDS.contains(&k.as_str()) {
                Some(refused(here))
            } else {
                file_content(v, &here)
            }
        }),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .find_map(|(i, v)| file_content(v, &format!("{at}/{i}"))),
        _ => None,
    }
}

fn typed<T: DeserializeOwned>(arguments: &Value) -> Result<(), ArgumentProblem> {
    serde_json::from_value::<T>(arguments.clone())
        .map(|_| ())
        .map_err(|e| ArgumentProblem {
            at: String::new(),
            reason: e.to_string().chars().take(300).collect(),
        })
}

fn schema(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

fn section_keys() -> Value {
    json!({ "type": "string", "enum": SectionKey::ALL.iter().map(|k| k.as_str()).collect::<Vec<_>>() })
}

fn tool(name: &str, description: &str, input_schema: Value, form: &str, plain: &str) -> ToolSpec {
    ToolSpec {
        name: name.to_owned(),
        description: description.to_owned(),
        input_schema,
        argument_form: form.to_owned(),
        sandbox_callable: false,
        plain: plain.to_owned(),
    }
}

fn interview_specs() -> Vec<ToolSpec> {
    let id = json!({ "type": "string", "format": "uuid" });
    vec![
        tool(
            "interview_start",
            "Start an interview for a role or duty description, or resume a saved one.",
            schema(
                json!({ "kind": { "type": "string", "enum": ["role", "duty"] },
                        "title": { "type": "string", "maxLength": 120 },
                        "resume": id }),
                &["kind"],
            ),
            "interview_start(kind: role|duty, title: 1–120 chars, resume?: description id)",
            "Can start or resume an interview about the person's work.",
        ),
        tool(
            "interview_state",
            "The description's section states and the next section to ask about.",
            schema(json!({ "description": id }), &["description"]),
            "interview_state(description: id)",
            "Can read where an interview stands.",
        ),
        tool(
            "interview_record",
            "Record one answer of the person under the section it belongs to.",
            schema(
                json!({ "description": id, "section": section_keys(),
                        "text": { "type": "string", "minLength": 1, "maxLength": 2000 },
                        "source": { "type": "string", "enum": ["person", "explicit_none"] },
                        "supersedes": { "type": "string" } }),
                &["description", "section", "text", "source"],
            ),
            "interview_record(description: id, section: key, text: 1–2000 chars, source: person|explicit_none, supersedes?: evidence)",
            "Can record the person's answers.",
        ),
        tool(
            "interview_confirm",
            "Mark a section confirmed after the person agreed with its read-back.",
            schema(json!({ "description": id, "section": section_keys() }), &["description", "section"]),
            "interview_confirm(description: id, section: key)",
            "Can mark a section the person confirmed.",
        ),
        tool(
            "interview_add_document",
            "Add a document the person shared, filed by section, as data only.",
            schema(
                json!({ "description": id, "name": { "type": "string", "maxLength": 120 },
                        "text": { "type": "string", "maxLength": MAX_ARGUMENT_CHARS },
                        "filed": { "type": "array", "items": {
                            "type": "object", "additionalProperties": false,
                            "required": ["section", "text"],
                            "properties": { "section": section_keys(),
                                            "text": { "type": "string", "maxLength": 2000 } } } } }),
                &["description", "name", "text"],
            ),
            "interview_add_document(description: id, name: 1–120 chars, text, filed?: [{section, text}])",
            "Can file a document the person shared.",
        ),
        tool(
            "interview_refused",
            "Note that the person declined to answer about a section.",
            schema(json!({ "description": id, "section": section_keys() }), &["description", "section"]),
            "interview_refused(description: id, section: key)",
            "Can note a question the person declined.",
        ),
        tool(
            "description_get",
            "The description's states and its rendered text.",
            schema(json!({ "description": id }), &["description"]),
            "description_get(description: id)",
            "Can read a saved description.",
        ),
        tool(
            "interview_list",
            "Saved interviews, latest first, with open and recent finished runs and their status. Use it before asking for an id.",
            schema(json!({}), &[]),
            "interview_list()",
            "Can list the interviews saved in this workspace.",
        ),
    ]
}

fn run_specs() -> Vec<ToolSpec> {
    let id = json!({ "type": "string", "format": "uuid" });
    let run = json!({ "type": "string", "description": "A run id, in full or its first 8 or more characters." });
    let operations = json!({ "type": "string", "enum": ["build", "build_skill", "review", "fix", "import", "improve", "add_skill"] });
    let element = json!({ "type": "object", "additionalProperties": false, "required": ["text"],
        "properties": { "text": { "type": "string" }, "traces": { "type": "array", "items": { "type": "string" } },
                        "gap": { "type": "string" } } });
    let part = json!({ "type": "object", "additionalProperties": false, "required": ["part", "kind", "fields"],
        "properties": { "part": { "type": "string" }, "kind": { "type": "string" }, "fields": { "type": "object" },
                        "elements": { "type": "array", "items": element }, "feedback": { "type": "string" } } });
    let declined = json!({ "type": "array", "items": { "type": "object", "additionalProperties": false,
        "required": ["feedback", "reason"],
        "properties": { "feedback": { "type": "string" }, "reason": { "type": "string" } } } });
    let verdict = json!({ "type": "object", "additionalProperties": false, "required": ["part", "criterion", "pass"],
        "properties": { "part": { "type": "string" }, "criterion": { "type": "string" }, "pass": { "type": "boolean" },
                        "feedback": { "type": "string", "maxLength": 1000 }, "needs_fact": { "type": "boolean" } } });
    let reasons = json!({ "type": "array", "items": { "type": "object", "additionalProperties": false,
        "required": ["statement", "reason"],
        "properties": { "statement": { "type": "string" }, "reason": { "type": "string" } } } });
    vec![
        tool(
            "cold_review_start",
            "Ask the independent reviewer to read a complete description cold.",
            schema(json!({ "description": id }), &["description"]),
            "cold_review_start(description: id)",
            "Can ask for a cold review of a description.",
        ),
        tool(
            "builder_run_start",
            "Start a build, review, fix, import, improve or add-skill run.",
            schema(
                json!({ "operation": operations, "description": id, "source": { "type": "string", "description": "The agent's name (its interview title: Ordin takes its latest passed run), a passed run id in full or its first 8 or more characters, or a folder." },
                        "feedback": { "type": "string", "maxLength": 8000 } }),
                &["operation"],
            ),
            "builder_run_start(operation, description?: id, source?: folder or passed run id, feedback?: text)",
            "Can start a run that builds or repairs an agent.",
        ),
        tool(
            "builder_submit_parts",
            "Submit this round's parts, fields as `forms` says; a fix sends only changed parts. A refusal names the part.",
            schema(
                json!({ "run": run, "parts": { "type": "array", "minItems": 1, "items": part },
                        "declined": declined }),
                &["run", "parts"],
            ),
            "builder_submit_parts(run: id, parts: [{part, kind, fields, elements, feedback?}], declined?: [{feedback, reason}])",
            "Can hand in the parts it drafted.",
        ),
        tool(
            "builder_run_state",
            "The run's round, plan, redrafts and failures; for a fix or improve, `current` has each part to copy and change.",
            schema(json!({ "run": run }), &["run"]),
            "builder_run_state(run: id)",
            "Can read where a run stands.",
        ),
        tool(
            "builder_add_to_my_agents",
            "Add a passed run's agent to My agents, as the person's Add to my agents button does. Only when the person's latest message asks for it.",
            schema(json!({ "run": run }), &["run"]),
            "builder_add_to_my_agents(run: id)",
            "Can add a passed agent to My agents when the person asks.",
        ),
        tool(
            "review_get_drafts",
            "The parts to judge (in a fix, unchanged parts too, listed in `carried`), the checks and the criteria.",
            schema(json!({ "run": run }), &["run"]),
            "review_get_drafts(run: id)",
            "Can read the drafts it is asked to judge.",
        ),
        tool(
            "review_submit_verdicts",
            "Give a verdict per part and criterion, once per round.",
            schema(
                json!({ "run": run, "verdicts": { "type": "array", "items": verdict },
                        "removed_reasons": reasons }),
                &["run", "verdicts"],
            ),
            "review_submit_verdicts(run: id, verdicts: [{part, criterion, pass, feedback?, needs_fact?}], removed_reasons?)",
            "Can give its verdicts.",
        ),
    ]
}

#[async_trait]
impl ToolProvider for AuthoringToolProvider {
    fn provider_id(&self) -> &'static str {
        PROVIDER_ID
    }

    fn servers(&self) -> Vec<ServerSpec> {
        Self::server()
            .map(|name| {
                vec![ServerSpec {
                    name,
                    tools: interview_specs().into_iter().chain(run_specs()).collect(),
                }]
            })
            .unwrap_or_default()
    }

    // spec: ordin-desktop/components/AuthoringService#AB-19
    async fn offer(&self, grant: &SessionGrant) -> Result<Vec<ToolKey>, ToolFailure> {
        let (Some(server), Some(role)) = (Self::server(), self.role(grant.agent_instance_id))
        else {
            return Ok(Vec::new());
        };
        Ok(role
            .tools()
            .iter()
            .map(|t| ToolKey {
                server: server.clone(),
                tool: (*t).to_owned(),
            })
            .collect())
    }

    fn check_arguments(&self, key: &ToolKey, arguments: &Value) -> Result<(), ArgumentProblem> {
        if let Some(problem) = file_content(arguments, "") {
            return Err(problem);
        }
        match key.tool.as_str() {
            "interview_start" => typed::<StartArgs>(arguments),
            "interview_state" | "description_get" => typed::<DescriptionArgs>(arguments),
            "interview_list" => typed::<ListArgs>(arguments),
            "interview_record" => typed::<RecordArgs>(arguments),
            "interview_confirm" | "interview_refused" => typed::<SectionArgs>(arguments),
            "interview_add_document" => typed::<DocumentArgs>(arguments),
            "cold_review_start" => typed::<DescriptionArgs>(arguments),
            "builder_run_start" => typed::<RunStartArgs>(arguments),
            "builder_submit_parts" => typed::<SubmitArgs>(arguments),
            "builder_run_state" | "review_get_drafts" | "builder_add_to_my_agents" => {
                typed::<RunArgs>(arguments)
            }
            "review_submit_verdicts" => typed::<VerdictArgs>(arguments),
            // `call` answers an unknown tool with its own code.
            _ => Ok(()),
        }
    }

    async fn call(
        &self,
        ctx: ToolCallContext,
        key: &ToolKey,
        arguments: Value,
    ) -> Result<ToolOutput, ToolFailure> {
        let Some(role) = self
            .role(ctx.agent_instance_id)
            .filter(|r| r.tools().contains(&key.tool.as_str()))
        else {
            return Err(failure(&AuthoringError::ToolNotOffered));
        };
        if let Some(problem) = file_content(&arguments, "") {
            return Err(ToolFailure {
                code: "AUTHR_TOOL_FILE_CONTENT".to_owned(),
                message: problem.reason,
                retryable: false,
            });
        }
        self.journal_call(&ctx, &key.tool, &arguments).await;
        let deadline = tokio::time::Instant::from_std(ctx.deadline);
        tokio::select! {
            _ = ctx.cancel.cancelled() => Err(ToolFailure {
                code: "AUTHR_STORE_FAILED".to_owned(),
                message: "The call was cancelled.".to_owned(),
                retryable: true,
            }),
            _ = tokio::time::sleep_until(deadline) => Err(ToolFailure {
                code: "AUTHR_STORE_FAILED".to_owned(),
                message: "The call ran past its deadline.".to_owned(),
                retryable: true,
            }),
            result = async {
                match role {
                    Role::Builder => self.dispatch(&ctx, &key.tool, arguments).await,
                    Role::Reviewer => self.dispatch_review(&ctx, &key.tool, arguments).await,
                }
            } => result.map_err(|e| failure(&e)),
        }
    }

    async fn session_closed(&self, _run_id: RunId) {}
}
