//! The `register` tool on the MCP Front (RegisterService.md *Internal Logic* 2 and 3, and the
//! permission table of *Public Interface*).

use async_trait::async_trait;
use ordin_mcp_front::{
    ArgumentProblem, ServerName, ServerSpec, SessionGrant, ToolCallContext, ToolCaller,
    ToolFailure, ToolKey, ToolOutput, ToolProvider, ToolSpec,
};
use ordin_types::domain::register::query::check_filters;
use ordin_types::domain::register::{RegisterAt, RegisterRefusal, Tier};
use ordin_types::{RegisterItemId, RunId};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::error::RegisterError;
use crate::model::{
    ElementInput, ListPlanning, NeighboursRequest, PlanningActor, PlanningInput, PublishAsker,
    PublishRequest, RegisterAccess, RelationInput, ReportKey, ReportRequest, SearchRequest,
};
use crate::registers::Need;
use crate::service::RegisterService;
use crate::tool_text;

const SERVER: &str = "register";
const TOOL: &str = "register";

pub(crate) struct RegisterTool {
    pub service: RegisterService,
}

pub(crate) const ACTIONS: &[&str] = &[
    "search",
    "get",
    "neighbours",
    "history",
    "report",
    "status",
    "upsert",
    "delete",
    "pull",
    "publish",
    "list_planning",
    "get_planning",
    "upsert_planning",
];

pub(crate) const REPORTS: [ReportKey; 17] = [
    ReportKey::Inventory,
    ReportKey::Completeness,
    ReportKey::Landscape,
    ReportKey::Changes,
    ReportKey::LifecycleHorizon,
    ReportKey::Radar,
    ReportKey::Roadmap,
    ReportKey::MaturityGap,
    ReportKey::DependencyImpact,
    ReportKey::Duplication,
    ReportKey::TechnologyOverlap,
    ReportKey::Portfolio,
    ReportKey::Matrix,
    ReportKey::TargetGap,
    ReportKey::PatternCheck,
    ReportKey::TargetView,
    ReportKey::PrincipleCheck,
];

/// The lowest level each action needs.
pub(crate) fn needs(action: &str) -> RegisterAccess {
    match action {
        "upsert" | "upsert_planning" | "delete" | "pull" => RegisterAccess::ReadAndEdit,
        "publish" => RegisterAccess::ReadEditAndAskToPublish,
        _ => RegisterAccess::Read,
    }
}

// spec: ordin-desktop/components/RegisterService#RGS-PU-7
fn spec() -> ToolSpec {
    ToolSpec {
        name: TOOL.into(),
        description: "Read and edit the architecture register: elements, relations, reports, targets, patterns, principles and changes.".into(),
        input_schema: tool_text::input_schema(),
        argument_form: "register(action: search|get|neighbours|history|report|status|upsert|delete|pull|publish|list_planning|get_planning|upsert_planning, tier?, id?, …)".into(),
        sandbox_callable: false,
        plain: "Can read and edit the architecture register.".into(),
    }
}

fn problem(at: &str, reason: &str) -> ArgumentProblem {
    ArgumentProblem {
        at: at.into(),
        reason: reason.into(),
    }
}

/// A refusal of a call, with what the agent sent, so that it says what to send instead.
fn failure(error: RegisterError, sent: &Value) -> ToolFailure {
    ToolFailure {
        code: error.code().into(),
        message: tool_text::refusal(&error, sent),
        retryable: error.retryable(),
    }
}

#[derive(Deserialize)]
struct Upsert {
    #[serde(default)]
    element: Option<ElementInput>,
    #[serde(default)]
    relation: Option<RelationInput>,
    #[serde(default)]
    base: Option<u32>,
}

#[derive(Deserialize)]
struct UpsertPlanning {
    record: PlanningInput,
    #[serde(default)]
    base: Option<u32>,
}

#[derive(Deserialize)]
struct IdArgs {
    #[serde(default = "local")]
    tier: Tier,
    id: RegisterItemId,
    #[serde(default)]
    from: Option<chrono::NaiveDate>,
    #[serde(default)]
    to: Option<chrono::NaiveDate>,
}

fn local() -> Tier {
    Tier::Local
}

fn parse<T: for<'de> Deserialize<'de>>(mut arguments: Value) -> Result<T, RegisterError> {
    if let Value::Object(map) = &mut arguments {
        map.remove("action");
        map.remove("register");
        map.entry("tier").or_insert(json!("local"));
    }
    serde_json::from_value(arguments)
        .map_err(|_| RegisterError::FilterOperator { at: String::new() })
}

fn output(value: impl serde::Serialize) -> Result<ToolOutput, ToolFailure> {
    let structured =
        serde_json::to_value(value).map_err(|_| failure(RegisterError::Store, &Value::Null))?;
    Ok(ToolOutput {
        text: structured.to_string(),
        structured: Some(structured),
    })
}

impl RegisterTool {
    async fn level(&self, ctx: &ToolCallContext) -> Result<RegisterAccess, RegisterError> {
        match ctx.caller {
            ToolCaller::Ordin => Ok(RegisterAccess::ReadEditAndAskToPublish),
            ToolCaller::HostedAgent => Ok(RegisterAccess::None),
            _ => {
                self.service
                    .access(ctx.workspace_id, ctx.agent_instance_id)
                    .await
            }
        }
    }

    async fn run(
        &self,
        ctx: &ToolCallContext,
        action: &str,
        arguments: Value,
    ) -> Result<ToolOutput, RegisterError> {
        let wrap = |r: Result<ToolOutput, ToolFailure>| r.map_err(|_| RegisterError::Store);
        // Always the register of the call's workspace; no argument says otherwise.
        // spec: ordin-desktop/components/RegisterService#RGS-OR-5
        let at = RegisterAt::Main {
            workspace_id: ctx.workspace_id,
        };
        let need = match needs(action) {
            RegisterAccess::Read => Need::Read,
            _ => Need::Change,
        };
        // Ordin adds an item because the person asked for it, so a missing register is made first.
        // spec: ordin-desktop/components/RegisterService#RGS-FR-2
        let adds = matches!(action, "upsert" | "upsert_planning");
        let mut made = false;
        let found = match self.service.at(at, need).await {
            Err(RegisterError::NoRegister) if adds && ctx.caller == ToolCaller::Ordin => {
                made = self.service.make_first(ctx.workspace_id).await?;
                self.service.at(at, need).await
            }
            found => found,
        };
        let s = &found?;
        let name = s.name(&mut *s.inner.pool.acquire().await?).await?;
        let mut answer = match action {
            "search" => wrap(output(s.search(parse::<SearchRequest>(arguments)?).await?)),
            "get" => {
                let a: IdArgs = parse(arguments)?;
                wrap(output(s.get(a.tier, a.id).await?))
            }
            "neighbours" => wrap(output(
                s.neighbours(parse::<NeighboursRequest>(arguments)?).await?,
            )),
            "history" => {
                let a: IdArgs = parse(arguments)?;
                wrap(output(s.history(a.tier, a.id, a.from, a.to).await?))
            }
            "report" => wrap(output(s.report(parse::<ReportRequest>(arguments)?).await?)),
            "status" => wrap(output(s.status().await?)),
            "upsert" => {
                let a: Upsert = parse(arguments)?;
                match (a.element, a.relation) {
                    (Some(e), None) => wrap(output(s.change_element(e, a.base).await?)),
                    (None, Some(r)) => wrap(output(s.change_relation(r, a.base).await?)),
                    _ => Err(RegisterError::FilterOperator {
                        at: "/element".into(),
                    }),
                }
            }
            "delete" => {
                let a: IdArgs = parse(arguments)?;
                s.delete_by(a.id, PlanningActor::Agent).await?;
                wrap(output(json!({})))
            }
            "list_planning" => wrap(output(
                s.list_planning(parse::<ListPlanning>(arguments)?).await?,
            )),
            "get_planning" => {
                let a: IdArgs = parse(arguments)?;
                wrap(output(s.get_planning(a.tier, a.id).await?))
            }
            // The caller of a tool is an agent, Ordin included; no argument says otherwise.
            // spec: ordin-desktop/components/RegisterService#RGS-TP-6
            "upsert_planning" => {
                let a: UpsertPlanning = parse(arguments)?;
                wrap(output(
                    s.upsert_planning(a.record, a.base, PlanningActor::Agent)
                        .await?,
                ))
            }
            "pull" => wrap(output(s.pull().await?)),
            // Nobody is asked about what goes by itself.
            // spec: ordin-desktop/components/RegisterService#RGS-PU-10
            "publish" if crate::service::lock(&s.inner.in_step).contains_key(&s.id) => {
                wrap(output(json!({
                    "outcome": "sent_by_itself",
                    "note": "This workspace is kept in step with the team: Ordin sends the changes a few minutes after the last one. Nothing has to be published or approved.",
                })))
            }
            "publish" => {
                let request: PublishRequest = parse(arguments)?;
                if !(1..=500).contains(&request.message.chars().count()) {
                    return Err(RegisterError::FilterOperator {
                        at: "/message".into(),
                    });
                }
                let asker = PublishAsker::Agent {
                    run_id: ctx.run_id,
                    // The card and the change set name the agent, and a tool call carries only its id: Ordin is
                    // named, any other agent is "an agent".
                    // spec: ordin-desktop/components/RegisterService#RGS-WR-9
                    agent_name: match ctx.caller {
                        ToolCaller::Ordin => "Ordin".to_owned(),
                        _ => "an agent".to_owned(),
                    },
                    workspace_id: ctx.workspace_id,
                };
                wrap(output(s.publish(request, asker).await?))
            }
            _ => Err(RegisterError::FilterOperator {
                at: "/action".into(),
            }),
        }?;
        // Every answer says which register it is of.
        // spec: ordin-desktop/components/RegisterService#RGS-NR-6
        if let Some(Value::Object(fields)) = &mut answer.structured {
            let mut register = json!({ "id": s.id, "name": name });
            if made {
                register["made_now"] = json!(true);
            }
            fields.insert("register".into(), register);
        }
        if let Some(structured) = &answer.structured {
            answer.text = structured.to_string();
        }
        Ok(answer)
    }
}

#[async_trait]
impl ToolProvider for RegisterTool {
    fn provider_id(&self) -> &'static str {
        "ordin-register"
    }

    fn servers(&self) -> Vec<ServerSpec> {
        match ServerName::new(SERVER) {
            Ok(name) => vec![ServerSpec {
                name,
                tools: vec![spec()],
            }],
            Err(_) => Vec::new(),
        }
    }

    /// Internal Logic 2.
    // spec: ordin-desktop/components/RegisterService#RGS-SW-5
    async fn offer(&self, grant: &SessionGrant) -> Result<Vec<ToolKey>, ToolFailure> {
        if !self.service.enabled_in(grant.workspace_id) {
            return Ok(Vec::new());
        }
        let level = match grant.caller {
            ToolCaller::Ordin => RegisterAccess::ReadEditAndAskToPublish,
            ToolCaller::HostedAgent => RegisterAccess::None,
            _ => self
                .service
                .access(grant.workspace_id, grant.agent_instance_id)
                .await
                .map_err(|error| failure(error, &Value::Null))?,
        };
        if level == RegisterAccess::None {
            return Ok(Vec::new());
        }
        let server =
            ServerName::new(SERVER).map_err(|_| failure(RegisterError::Store, &Value::Null))?;
        Ok(vec![ToolKey {
            server,
            tool: TOOL.into(),
        }])
    }

    /// While the register is switched off its server is started all the same, so that switching it on gives an
    /// open session the tool.
    // spec: ordin-desktop/components/McpFront#MCP-LS-4
    fn launched_ahead(&self, grant: &SessionGrant) -> Vec<ServerName> {
        if self.service.enabled_in(grant.workspace_id) || grant.caller == ToolCaller::HostedAgent {
            return Vec::new();
        }
        ServerName::new(SERVER).into_iter().collect()
    }

    /// Internal Logic 3.
    // spec: ordin-desktop/components/RegisterService#RGS_FILTER_FIELD_UNKNOWN
    fn check_arguments(&self, _key: &ToolKey, arguments: &Value) -> Result<(), ArgumentProblem> {
        let action = arguments
            .get("action")
            .and_then(Value::as_str)
            .ok_or_else(|| problem("/action", "action: one of the register's actions."))?;
        if !ACTIONS.contains(&action) {
            return Err(problem("/action", "action: one of the register's actions."));
        }
        // Ignored, it would let a write land in a register the caller did not mean.
        // spec: ordin-desktop/components/RegisterService#RGS-OR-5
        if arguments.get("register").is_some_and(|r| !r.is_null()) {
            let reason = "register: the tool works on this workspace's register only.";
            return Err(problem("/register", reason));
        }
        if let Some(depth) = arguments.get("depth") {
            if !depth.as_u64().is_some_and(|d| (1..=3).contains(&d)) {
                return Err(problem("/depth", "depth: 1 to 3."));
            }
        }
        if let Some(limit) = arguments.get("limit") {
            if !limit.as_u64().is_some_and(|l| (1..=200).contains(&l)) {
                return Err(problem("/limit", "limit: 1 to 200."));
            }
        }
        if let Some(text) = arguments.get("text").and_then(Value::as_str) {
            if text.chars().count() > 200 {
                return Err(problem("/text", "text: at most 200 characters."));
            }
        }
        if let Some(filters) = arguments.get("filters") {
            let filters: Vec<crate::model::Filter> = serde_json::from_value(filters.clone())
                .map_err(|_| problem("/filters", "filters: field, op and value each."))?;
            if filters.len() > 10 {
                return Err(problem("/filters", "filters: at most 10."));
            }
            let types: Vec<ordin_types::domain::register::CoreType> = arguments
                .get("types")
                .and_then(|t| serde_json::from_value(t.clone()).ok())
                .unwrap_or_default();
            // A field that any register declares passes: the call checks it again against its own.
            let mut refused = None;
            for decls in self.service.cached_decls() {
                match check_filters(&filters, &types, &decls) {
                    Ok(_) => return Ok(()),
                    Err(error) => refused = Some(error),
                }
            }
            return Err(match refused {
                Some(RegisterRefusal::FilterFieldUnknown { at }) => {
                    problem(&at, "RGS_FILTER_FIELD_UNKNOWN")
                }
                Some(RegisterRefusal::FilterOperator { at }) => problem(&at, "RGS_FILTER_OPERATOR"),
                Some(other) => problem("/filters", other.code()),
                None => problem("/filters", "filters: field, op and value each."),
            });
        }
        Ok(())
    }

    async fn call(
        &self,
        ctx: ToolCallContext,
        _key: &ToolKey,
        arguments: Value,
    ) -> Result<ToolOutput, ToolFailure> {
        let action = arguments
            .get("action")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let sent = arguments.clone();
        let outcome = async {
            // From a session that was offered the tool before it was switched off.
            // spec: ordin-desktop/components/RegisterService#RGS-SW-5
            if !self.service.enabled_in(ctx.workspace_id) {
                return Err(RegisterError::Permission);
            }
            let level = self.level(&ctx).await?;
            if level < needs(&action) {
                return Err(RegisterError::Permission);
            }
            self.run(&ctx, &action, arguments).await
        }
        .await;
        let code = outcome.as_ref().err().map_or("ok", RegisterError::code);
        tracing::info!(
            register.action = action.as_str(),
            outcome = code,
            correlation_id = ctx.correlation_id.as_str(),
            "register_tool_call"
        );
        outcome.map_err(|error| failure(error, &sent))
    }

    async fn session_closed(&self, _run_id: RunId) {}
}
