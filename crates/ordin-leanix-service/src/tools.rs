//! The MCP Front provider: server `leanix` and its nine tools (LeanixService.md §2 to §4).

use std::sync::Arc;

use ordin_leanix::{
    BookmarkId, BookmarkType, FactSheetId, FactSheetList, FactSheetRead, GraphqlName,
};
use ordin_mcp_front::{
    ArgumentProblem, ProgramProfile, ServerName, ServerSpec, SessionGrant, ToolCallContext,
    ToolCaller, ToolFailure, ToolKey, ToolOutput, ToolProvider, ToolSpec,
};
use ordin_types::{AgentInstanceId, RunId, WorkspaceId};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use crate::ask::{AskError, Asked, StateChange, Target};
use crate::change::{self, Change};
use crate::error::{adapter_failure, code, cut_chars, failure, refused, service_failure};
use crate::store;
use crate::types::{LeanixAccess, LeanixChangeId};
use crate::Inner;

pub(crate) const SERVER: &str = "leanix";
const DATA_MODEL: &str = "leanix_data_model";
const READ_FACT_SHEET: &str = "leanix_read_fact_sheet";
const LIST_FACT_SHEETS: &str = "leanix_list_fact_sheets";
const LIST_REPORTS: &str = "leanix_list_reports";
const READ_REPORT: &str = "leanix_read_report";
const CREATE_FACT_SHEET: &str = "leanix_create_fact_sheet";
const CHANGE_FACT_SHEET: &str = "leanix_change_fact_sheet";
const COPY_REPORT: &str = "leanix_copy_report";
const CHANGE_STATUS: &str = "leanix_change_status";

/// The four read tools and `leanix_change_status`.
const READ_SET: [&str; 5] = [
    DATA_MODEL,
    READ_FACT_SHEET,
    LIST_FACT_SHEETS,
    LIST_REPORTS,
    READ_REPORT,
];
const ALL: [&str; 9] = [
    DATA_MODEL,
    READ_FACT_SHEET,
    LIST_FACT_SHEETS,
    LIST_REPORTS,
    READ_REPORT,
    CREATE_FACT_SHEET,
    CHANGE_FACT_SHEET,
    COPY_REPORT,
    CHANGE_STATUS,
];

/// The tool result cap: 1 MiB of JSON text.
const MAX_RESULT_BYTES: usize = 1024 * 1024;

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct NoArguments {}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadArgs {
    id: FactSheetId,
    #[serde(rename = "type", default)]
    fs_type: Option<GraphqlName>,
    #[serde(default)]
    fields: Vec<GraphqlName>,
    #[serde(default)]
    relations: Vec<GraphqlName>,
    #[serde(default)]
    lifecycle: bool,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ListArgs {
    #[serde(rename = "type")]
    fs_type: GraphqlName,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    limit: Option<u32>,
    #[serde(default)]
    cursor: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ReportsArgs {
    #[serde(default)]
    kind: Option<BookmarkType>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ReportArgs {
    id: BookmarkId,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateArgs {
    #[serde(rename = "type")]
    fs_type: GraphqlName,
    name: String,
    #[serde(default)]
    changes: Vec<Change>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangeArgs {
    id: FactSheetId,
    #[serde(default)]
    rev: Option<i64>,
    #[serde(default)]
    changes: Vec<Change>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CopyArgs {
    template_id: BookmarkId,
    name: String,
    #[serde(default)]
    state_changes: Vec<StateChange>,
    #[serde(default)]
    only_me: Option<bool>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusArgs {
    change_id: LeanixChangeId,
}

fn problem(at: impl Into<String>, reason: &str) -> ArgumentProblem {
    tracing::debug!(target: "ordin_leanix_service", code = code::ARGS_INVALID, "leanix_service.arguments_refused");
    ArgumentProblem {
        at: at.into(),
        reason: cut_chars(reason, 300),
    }
}

fn parse<T: DeserializeOwned>(tool: &str, arguments: &Value) -> Result<T, ArgumentProblem> {
    let value = if arguments.is_null() {
        json!({})
    } else {
        arguments.clone()
    };
    serde_json::from_value(value).map_err(|e| {
        problem(
            "",
            &format!("the arguments do not fit the form of {tool}: {e}"),
        )
    })
}

fn name_ok(at: &str, n: &GraphqlName) -> Result<(), ArgumentProblem> {
    let b = n.0.as_bytes();
    let ok = (1..=64).contains(&b.len())
        && (b[0] == b'_' || b[0].is_ascii_alphabetic())
        && b.iter().all(|c| *c == b'_' || c.is_ascii_alphanumeric());
    if ok {
        Ok(())
    } else {
        Err(problem(
            at,
            "a LeanIX name: a letter or _, then letters, digits or _, at most 64.",
        ))
    }
}

fn uuid_ok(at: &str, id: &str) -> Result<(), ArgumentProblem> {
    let b = id.as_bytes();
    let ok = b.len() == 36
        && b.iter().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => *c == b'-',
            _ => c.is_ascii_digit() || (b'a'..=b'f').contains(c),
        });
    if ok {
        Ok(())
    } else {
        Err(problem(
            at,
            "an id: a lower-case UUID such as 6a1f0c2e-1b2c-4d3e-8f90-0123456789ab.",
        ))
    }
}

fn chars_ok(at: &str, text: &str, min: usize, max: usize) -> Result<(), ArgumentProblem> {
    let n = text.chars().count();
    if (min..=max).contains(&n) && !text.chars().any(char::is_control) {
        Ok(())
    } else {
        Err(problem(
            at,
            &format!("{min} to {max} characters, with no control characters."),
        ))
    }
}

fn changes_ok(changes: &[Change]) -> Result<(), ArgumentProblem> {
    if changes.len() > 50 {
        return Err(problem("/changes", "at most 50 changes."));
    }
    for (i, c) in changes.iter().enumerate() {
        match c {
            Change::SetField { field, .. } | Change::ClearField { field } => {
                name_ok(&format!("/changes/{i}/field"), field)?
            }
            Change::AddRelation {
                relation,
                target_id,
            } => {
                name_ok(&format!("/changes/{i}/relation"), relation)?;
                uuid_ok(&format!("/changes/{i}/target_id"), &target_id.0)?;
            }
            Change::ReplaceLifecycle { phases } => {
                if phases.len() > 5 {
                    return Err(problem(format!("/changes/{i}/phases"), "at most 5 phases."));
                }
                for (j, p) in phases.iter().enumerate() {
                    if change::date_of(&p.start_date).is_none() {
                        return Err(problem(
                            format!("/changes/{i}/phases/{j}/start_date"),
                            "a real date written YYYY-MM-DD.",
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

/// The checked arguments of one tool.
enum Args {
    DataModel,
    Read(ReadArgs),
    List(ListArgs),
    Reports(ReportsArgs),
    Report(ReportArgs),
    Create(CreateArgs),
    Change(ChangeArgs),
    Copy(CopyArgs),
    Status(StatusArgs),
}

/// §3 step 2: deserialise and check every bound; the same check is `check_arguments`.
fn check(tool: &str, arguments: &Value) -> Result<Args, ArgumentProblem> {
    Ok(match tool {
        DATA_MODEL => {
            parse::<NoArguments>(tool, arguments)?;
            Args::DataModel
        }
        READ_FACT_SHEET => {
            let a: ReadArgs = parse(tool, arguments)?;
            uuid_ok("/id", &a.id.0)?;
            if let Some(t) = &a.fs_type {
                name_ok("/type", t)?;
            }
            if a.fields.len() > 30 {
                return Err(problem("/fields", "at most 30 field names."));
            }
            if a.relations.len() > 10 {
                return Err(problem("/relations", "at most 10 relation names."));
            }
            for (i, f) in a.fields.iter().enumerate() {
                name_ok(&format!("/fields/{i}"), f)?;
            }
            for (i, r) in a.relations.iter().enumerate() {
                name_ok(&format!("/relations/{i}"), r)?;
            }
            Args::Read(a)
        }
        LIST_FACT_SHEETS => {
            let a: ListArgs = parse(tool, arguments)?;
            name_ok("/type", &a.fs_type)?;
            if let Some(t) = &a.text {
                chars_ok("/text", t.trim(), 1, 200)?;
            }
            if a.limit.is_some_and(|l| !(1..=100).contains(&l)) {
                return Err(problem("/limit", "1 to 100."));
            }
            if let Some(c) = &a.cursor {
                chars_ok("/cursor", c, 1, 1024)?;
            }
            Args::List(a)
        }
        LIST_REPORTS => Args::Reports(parse(tool, arguments)?),
        READ_REPORT => {
            let a: ReportArgs = parse(tool, arguments)?;
            uuid_ok("/id", &a.id.0)?;
            Args::Report(a)
        }
        CREATE_FACT_SHEET => {
            let a: CreateArgs = parse(tool, arguments)?;
            name_ok("/type", &a.fs_type)?;
            chars_ok("/name", &a.name, 1, 255)?;
            changes_ok(&a.changes)?;
            Args::Create(a)
        }
        CHANGE_FACT_SHEET => {
            let a: ChangeArgs = parse(tool, arguments)?;
            uuid_ok("/id", &a.id.0)?;
            changes_ok(&a.changes)?;
            Args::Change(a)
        }
        COPY_REPORT => {
            let a: CopyArgs = parse(tool, arguments)?;
            uuid_ok("/template_id", &a.template_id.0)?;
            chars_ok("/name", &a.name, 1, 255)?;
            if a.state_changes.len() > 20 {
                return Err(problem("/state_changes", "at most 20 setting changes."));
            }
            for (i, sc) in a.state_changes.iter().enumerate() {
                if !sc.pointer.starts_with('/') || !(1..=512).contains(&sc.pointer.chars().count())
                {
                    return Err(problem(
                        format!("/state_changes/{i}/pointer"),
                        "a JSON Pointer of 1 to 512 characters, starting with /.",
                    ));
                }
                if sc.value.to_string().len() > 16 * 1024 {
                    return Err(problem(
                        format!("/state_changes/{i}/value"),
                        "at most 16 KiB.",
                    ));
                }
            }
            Args::Copy(a)
        }
        CHANGE_STATUS => Args::Status(parse(tool, arguments)?),
        _ => return Err(problem("", "the leanix server has no tool of that name.")),
    })
}

fn schema(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}

fn change_schema() -> Value {
    json!({
        "type": "array",
        "maxItems": 50,
        "items": { "type": "object", "required": ["kind"], "properties": {
            "kind": { "enum": ["set_field", "clear_field", "add_relation", "replace_lifecycle"] },
            "field": { "type": "string" }, "value": {},
            "relation": { "type": "string" }, "target_id": { "type": "string" },
            "phases": { "type": "array", "maxItems": 5, "items": { "type": "object",
                "required": ["phase", "start_date"], "additionalProperties": false, "properties": {
                "phase": { "enum": ["plan", "phaseIn", "active", "phaseOut", "endOfLife"] },
                "start_date": { "type": "string", "description": "YYYY-MM-DD" } } } }
        } }
    })
}

fn tool(name: &str, description: &str, input_schema: Value, form: &str, read: bool) -> ToolSpec {
    ToolSpec {
        name: name.to_owned(),
        description: description.to_owned(),
        input_schema,
        argument_form: form.to_owned(),
        sandbox_callable: read,
        plain: if read {
            "Can read the LeanIX workspace you connected.".to_owned()
        } else {
            "Can ask you to approve changes in LeanIX.".to_owned()
        },
    }
}

fn output(value: Value) -> Result<ToolOutput, ToolFailure> {
    let text = value.to_string();
    if text.len() > MAX_RESULT_BYTES {
        return Err(refused(code::RESULT_TOO_LARGE));
    }
    Ok(ToolOutput {
        text,
        structured: Some(value),
    })
}

fn asked(result: Result<Asked, AskError>) -> Result<ToolOutput, ToolFailure> {
    match result {
        Ok(a) => output(
            json!({ "change_id": a.change_id, "approval_id": a.approval_id, "state": "waiting_for_you" }),
        ),
        Err(AskError::Service(e)) => Err(service_failure(&e)),
        Err(AskError::Adapter(e)) => Err(adapter_failure(&e)),
        Err(AskError::CheckRefused(detail)) => Err(ToolFailure {
            code: code::CHECK_REFUSED.to_owned(),
            message: cut_chars(
                &format!("LeanIX refused this change, so nothing was asked: {detail}"),
                300,
            ),
            retryable: false,
        }),
    }
}

/// The provider registered with the MCP Front.
pub(crate) struct LeanixTools {
    pub inner: Arc<Inner>,
}

impl Inner {
    /// §2 step 3: the tools a caller may use in a workspace; empty when LeanIX is not connected.
    pub(crate) async fn allowed(
        &self,
        caller: &ToolCaller,
        ws: WorkspaceId,
        agent: AgentInstanceId,
    ) -> Vec<&'static str> {
        if !matches!(self.adapter.workspace().await, Ok(Some(_))) {
            return Vec::new();
        }
        match caller {
            ToolCaller::Ordin => ALL.to_vec(),
            ToolCaller::HostedAgent => Vec::new(),
            ToolCaller::Agent | ToolCaller::CrewMember { .. } => {
                match store::grant(&self.pool, ws, agent).await {
                    Ok(Some(LeanixAccess::ReadAndChange)) => ALL.to_vec(),
                    Ok(Some(LeanixAccess::Read)) => {
                        READ_SET.iter().copied().chain([CHANGE_STATUS]).collect()
                    }
                    Ok(None) => Vec::new(),
                    Err(_) => {
                        tracing::warn!(target: "ordin_leanix_service", "leanix_service.grant_lookup_failed");
                        Vec::new()
                    }
                }
            }
        }
    }

    async fn status_of(
        &self,
        ws: WorkspaceId,
        args: StatusArgs,
    ) -> Result<ToolOutput, ToolFailure> {
        let row = store::change(&self.pool, args.change_id)
            .await
            .map_err(|e| service_failure(&e))?
            .filter(|r| r.workspace_id == ws)
            .ok_or_else(|| refused(code::CHANGE_NOT_FOUND))?;
        let result = row
            .result
            .as_deref()
            .and_then(|r| serde_json::from_str::<Value>(r).ok())
            .unwrap_or(Value::Null);
        let reason = row.reason_detail.clone().or(row.reason_code.clone());
        output(
            json!({ "change_id": row.id, "state": row.state, "result": result, "reason": reason }),
        )
    }
}

#[async_trait::async_trait]
impl ToolProvider for LeanixTools {
    fn provider_id(&self) -> &'static str {
        "leanix"
    }

    fn servers(&self) -> Vec<ServerSpec> {
        let Ok(name) = ServerName::new(SERVER) else {
            return Vec::new();
        };
        let id = json!({ "type": "string", "description": "A lower-case UUID." });
        let name_s = json!({ "type": "string" });
        vec![ServerSpec {
            name,
            tools: vec![
                tool(DATA_MODEL, "Read the connected LeanIX workspace's data model: Fact Sheet types, fields and relations.", schema(json!({}), &[]), "leanix_data_model()", true),
                tool(READ_FACT_SHEET, "Read one LeanIX Fact Sheet, with the fields, relations and lifecycle you name.",
                    schema(json!({ "id": id, "type": name_s, "fields": { "type": "array", "maxItems": 30, "items": name_s },
                        "relations": { "type": "array", "maxItems": 10, "items": name_s }, "lifecycle": { "type": "boolean" } }), &["id"]),
                    "leanix_read_fact_sheet(id, type?, fields?: ≤30 names, relations?: ≤10 names, lifecycle?: bool)", true),
                tool(LIST_FACT_SHEETS, "List LeanIX Fact Sheets of one type, a page at a time.",
                    schema(json!({ "type": name_s, "text": { "type": "string", "maxLength": 200 },
                        "limit": { "type": "integer", "minimum": 1, "maximum": 100 }, "cursor": { "type": "string" } }), &["type"]),
                    "leanix_list_fact_sheets(type, text?: 1–200, limit?: 1–100, cursor?)", true),
                tool(LIST_REPORTS, "List saved LeanIX reports and other bookmarks.",
                    schema(json!({ "kind": { "enum": ["INVENTORY", "REPORTING", "VISUALIZER", "DASHBOARD", "INVENTORY_EXPORT"] } }), &[]),
                    "leanix_list_reports(kind?: REPORTING by default)", true),
                tool(READ_REPORT, "Read one saved LeanIX report, with its settings as LeanIX keeps them.",
                    schema(json!({ "id": id }), &["id"]), "leanix_read_report(id)", true),
                tool(CREATE_FACT_SHEET, "Ask the person to create a LeanIX Fact Sheet; LeanIX checks it first, and nothing changes until they approve.",
                    schema(json!({ "type": name_s, "name": { "type": "string", "maxLength": 255 }, "changes": change_schema() }), &["type", "name"]),
                    "leanix_create_fact_sheet(type, name: 1–255, changes?: ≤50 × {kind, …})", false),
                tool(CHANGE_FACT_SHEET, "Ask the person to change a LeanIX Fact Sheet; LeanIX checks it first, and nothing changes until they approve.",
                    schema(json!({ "id": id, "rev": { "type": "integer" }, "changes": change_schema() }), &["id", "changes"]),
                    "leanix_change_fact_sheet(id, rev?, changes: 1–50 × {kind, …})", false),
                tool(COPY_REPORT, "Ask the person to save a copy of a LeanIX report under a new name; nothing changes until they approve.",
                    schema(json!({ "template_id": id, "name": { "type": "string", "maxLength": 255 },
                        "state_changes": { "type": "array", "maxItems": 20, "items": { "type": "object", "required": ["pointer", "value"],
                            "additionalProperties": false, "properties": { "pointer": { "type": "string" }, "value": {} } } },
                        "only_me": { "type": "boolean" } }), &["template_id", "name"]),
                    "leanix_copy_report(template_id, name: 1–255, state_changes?: ≤20 × {pointer, value}, only_me?: bool)", false),
                tool(CHANGE_STATUS, "See whether a LeanIX change you asked for was approved and applied.",
                    schema(json!({ "change_id": id }), &["change_id"]), "leanix_change_status(change_id)", true),
            ],
        }]
    }

    async fn offer(&self, grant: &SessionGrant) -> Result<Vec<ToolKey>, ToolFailure> {
        if grant.profile != ProgramProfile::Desktop {
            return Ok(Vec::new());
        }
        let Ok(server) = ServerName::new(SERVER) else {
            return Ok(Vec::new());
        };
        Ok(self
            .inner
            .allowed(&grant.caller, grant.workspace_id, grant.agent_instance_id)
            .await
            .into_iter()
            .map(|tool| ToolKey {
                server: server.clone(),
                tool: tool.to_owned(),
            })
            .collect())
    }

    fn check_arguments(&self, key: &ToolKey, arguments: &Value) -> Result<(), ArgumentProblem> {
        check(&key.tool, arguments).map(|_| ())
    }

    async fn call(
        &self,
        ctx: ToolCallContext,
        key: &ToolKey,
        arguments: Value,
    ) -> Result<ToolOutput, ToolFailure> {
        let inner = &self.inner;
        // §3 step 1.
        if !matches!(inner.adapter.workspace().await, Ok(Some(_))) {
            return Err(failure("LEANIX_NOT_CONNECTED", false));
        }
        let allowed = inner
            .allowed(&ctx.caller, ctx.workspace_id, ctx.agent_instance_id)
            .await;
        if !allowed.contains(&key.tool.as_str()) {
            return Err(refused(code::NOT_GRANTED));
        }
        let args = check(&key.tool, &arguments).map_err(|p| ToolFailure {
            code: "MCP_ARGUMENTS_INVALID".to_owned(),
            message: p.reason,
            retryable: false,
        })?;
        let adapter = &inner.adapter;
        let by_ordin = matches!(ctx.caller, ToolCaller::Ordin);
        let agent = ctx.agent_instance_id;
        let last = || inner.drafter(by_ordin, ctx.workspace_id, agent);
        let run: RunId = ctx.run_id;
        let ws = ctx.workspace_id;
        match args {
            Args::DataModel => match adapter.data_model().await {
                Ok(v) => output(json!({ "data_model": v })),
                Err(e) => Err(adapter_failure(&e)),
            },
            Args::Read(a) => {
                let req = FactSheetRead {
                    id: a.id,
                    fs_type: a.fs_type,
                    fields: a.fields,
                    relations: a.relations,
                    lifecycle: a.lifecycle,
                };
                match adapter.fact_sheet(&req).await {
                    Ok(fs) => output(json!({ "fact_sheet": fs })),
                    Err(e) => Err(adapter_failure(&e)),
                }
            }
            Args::List(a) => {
                let req = FactSheetList {
                    fs_type: a.fs_type,
                    text: a.text,
                    first: a.limit.unwrap_or(50),
                    after: a.cursor,
                };
                match adapter.fact_sheets(&req).await {
                    Ok(p) => {
                        output(json!({ "items": p.items, "total": p.total, "cursor": p.next }))
                    }
                    Err(e) => Err(adapter_failure(&e)),
                }
            }
            Args::Reports(a) => match adapter
                .bookmarks(Some(a.kind.unwrap_or(BookmarkType::Reporting)))
                .await
            {
                Ok(r) => output(json!({ "reports": r })),
                Err(e) => Err(adapter_failure(&e)),
            },
            Args::Report(a) => match adapter.bookmark(&a.id).await {
                Ok(r) => output(json!({ "report": r })),
                Err(e) => Err(adapter_failure(&e)),
            },
            Args::Create(a) => asked(
                inner
                    .ask_fact_sheet(
                        run,
                        ws,
                        last().await,
                        Target::Create {
                            fs_type: a.fs_type,
                            name: a.name,
                        },
                        a.changes,
                    )
                    .await,
            ),
            Args::Change(a) => asked(
                inner
                    .ask_fact_sheet(
                        run,
                        ws,
                        last().await,
                        Target::Change {
                            id: a.id,
                            rev: a.rev,
                        },
                        a.changes,
                    )
                    .await,
            ),
            Args::Copy(a) => asked(
                inner
                    .ask_copy(
                        run,
                        ws,
                        last().await,
                        &a.template_id,
                        &a.name,
                        &a.state_changes,
                        a.only_me.unwrap_or(true),
                    )
                    .await,
            ),
            Args::Status(a) => inner.status_of(ws, a).await,
        }
    }

    async fn session_closed(&self, _run_id: RunId) {}
}
