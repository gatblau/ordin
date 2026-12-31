//! Which registers the `register` tool reaches for each caller (RegisterService.md RGS-NR-6 and
//! RGS-OR-5).

mod support;

use std::time::{Duration, Instant};

use ordin_mcp_front::{
    CallVia, ProgressSink, ServerName, ToolCallContext, ToolCaller, ToolFailure, ToolKey,
};
use ordin_register::{ElementInput, Need, Register, RegisterAccess};
use ordin_types::domain::register::{ExtraFieldDecl, Provenance, RegisterAt};
use ordin_types::{AgentInstanceId, RegisterItemId, RunId, ToolRequestId, WorkspaceId};
use serde_json::{json, Value};
use support::{rows_of, Rig};

/// A workspace with the register A; B and C are those of other workspaces.
struct Three {
    rig: Rig,
    workspace: WorkspaceId,
    agent: AgentInstanceId,
    a: Held,
    b: Held,
    c: Held,
}

/// A register with an application and a target in it.
struct Held {
    register: Register,
    name: &'static str,
    app: RegisterItemId,
    target: RegisterItemId,
}

async fn held(register: Register, name: &'static str) -> Held {
    let fields = json!({ "core_type": "application", "name": format!("App of {name}") });
    let input = ElementInput {
        id: None,
        fields: fields.as_object().unwrap().clone(),
    };
    let app = register.upsert_element(input, None, Provenance::Local);
    let app = app.await.unwrap().element.id;
    let target = json!({ "kind": "target", "name": "Stage", "date": "2028-12-31" });
    let target = register.upsert_planning(
        serde_json::from_value(target).unwrap(),
        None,
        ordin_register::PlanningActor::Person,
    );
    let target = target.await.unwrap().record.id();
    Held {
        register,
        name,
        app,
        target,
    }
}

impl Three {
    async fn new() -> Three {
        let rig = Rig::new().await;
        let made = |name: &'static str| {
            let registers = rig.registers.clone();
            async move {
                let workspace_id = WorkspaceId::new();
                let made = registers.create(name.into(), Some(workspace_id)).await;
                made.unwrap();
                let at = RegisterAt::Main { workspace_id };
                held(registers.at(at, Need::Change).await.unwrap(), name).await
            }
        };
        let (b, c) = (made("Group standards").await, made("Secret plans").await);
        let a = held(rig.service.clone(), "My architecture").await;
        let workspace = WorkspaceId::new();
        let set = rig.registers.set_workspace(workspace, a.register.id());
        let set = set.await;
        set.unwrap();
        let on = rig.registers.set_enabled_in(workspace, true).await;
        on.unwrap();
        Three {
            rig,
            workspace,
            agent: AgentInstanceId::new(),
            a,
            b,
            c,
        }
    }

    async fn call_as(&self, caller: ToolCaller, arguments: Value) -> Result<Value, ToolFailure> {
        let key = ToolKey {
            server: ServerName::new("register").unwrap(),
            tool: "register".into(),
        };
        let provider = self.rig.registers.tool_provider();
        let checked = provider.check_arguments(&key, &arguments);
        checked.unwrap_or_else(|p| panic!("{arguments}: {} {}", p.at, p.reason));
        let ctx = ToolCallContext {
            run_id: RunId::new(),
            workspace_id: self.workspace,
            agent_instance_id: self.agent,
            caller,
            scope_id: None,
            coding_task_id: None,
            call_id: ToolRequestId::new(),
            correlation_id: "c".into(),
            deadline: Instant::now() + Duration::from_secs(30),
            cancel: tokio_util::sync::CancellationToken::new(),
            progress: ProgressSink::detached(),
            only_needed_parts: false,
            via: CallVia::Harness,
        };
        let answer = provider.call(ctx, &key, arguments).await?;
        let structured = answer.structured.unwrap();
        let text: Value = serde_json::from_str(&answer.text).unwrap();
        assert_eq!(text, structured);
        Ok(structured)
    }

    async fn ask(&self, arguments: Value) -> Result<Value, String> {
        let answer = self.call_as(ToolCaller::Ordin, arguments).await;
        answer.map_err(|f| f.code)
    }
}

/// The arguments of an action, with ids of `of`.
fn arguments(action: &str, of: &Held) -> Value {
    let mut arguments = match action {
        "get" | "history" | "delete" => json!({ "id": of.app }),
        "neighbours" => json!({ "id": of.app, "direction": "both", "depth": 1 }),
        "report" => json!({ "key": "inventory" }),
        "upsert" => json!({ "element": { "id": of.app, "description": "Changed" } }),
        "list_planning" => json!({ "kind": "target" }),
        "get_planning" => json!({ "id": of.target }),
        "upsert_planning" => json!({ "record": { "id": of.target, "description": "Changed" } }),
        "publish" => json!({ "message": "m" }),
        _ => json!({}),
    };
    arguments["action"] = json!(action);
    arguments
}

const READS: [&str; 8] = [
    "search",
    "get",
    "neighbours",
    "history",
    "report",
    "status",
    "list_planning",
    "get_planning",
];
/// The other actions, the delete last.
const OTHERS: [&str; 5] = ["upsert", "upsert_planning", "pull", "publish", "delete"];

// Scenario: Agents — each action, each caller
// spec: ordin-desktop/components/RegisterService#RGS-NR-6
// spec: ordin-desktop/components/RegisterService#RGS-OR-5
#[tokio::test]
async fn each_action_of_each_caller_is_for_the_register_of_its_workspace() {
    use RegisterAccess::{None as Nothing, Read, ReadAndEdit, ReadEditAndAskToPublish};
    let three = Three::new().await;
    let store = &three.rig.store;
    let of = |held: &Held| held.register.id().to_string();
    let others = (
        rows_of(store, &of(&three.b)).await,
        rows_of(store, &of(&three.c)).await,
    );
    for (caller, level) in [
        (ToolCaller::HostedAgent, Nothing),
        (ToolCaller::Agent, Nothing),
        (ToolCaller::Agent, Read),
        (ToolCaller::Agent, ReadAndEdit),
        (ToolCaller::Agent, ReadEditAndAskToPublish),
        (ToolCaller::Ordin, ReadEditAndAskToPublish),
    ] {
        let set = &three.rig.registers;
        let set = set.set_access(three.workspace, three.agent, Some(level));
        set.await.unwrap();
        for action in READS.into_iter().chain(OTHERS) {
            let needs = match action {
                "upsert" | "upsert_planning" | "delete" | "pull" => ReadAndEdit,
                "publish" => ReadEditAndAskToPublish,
                _ => Read,
            };
            // Each delete needs an application of its own.
            let own;
            let mut arguments = arguments(action, &three.a);
            if action == "delete" {
                own = three.rig.el("application", "Short-lived").await;
                arguments["id"] = json!(own);
            }
            let case = format!("{caller:?} {level:?} {arguments}");
            let answer = three.call_as(caller, arguments).await;
            let code = answer.as_ref().err().map(|f| f.code.as_str());
            if level < needs {
                assert_eq!(code, Some("RGS_PERMISSION"), "{case}");
            } else if matches!(action, "pull" | "publish") {
                assert_eq!(code, Some("RGS_NOT_CONNECTED"), "{case}");
            } else {
                let answer = answer.unwrap_or_else(|f| panic!("{case}: {}", f.code));
                let from = json!({ "id": three.a.register.id(), "name": three.a.name });
                assert_eq!(answer["register"], from, "{case}");
                if matches!(action, "search" | "get") {
                    let answer = answer.to_string();
                    assert!(answer.contains("App of My architecture"), "{case}");
                    assert!(!answer.contains("App of Group standards"), "{case}");
                }
            }
        }
    }
    let after = (
        rows_of(store, &of(&three.b)).await,
        rows_of(store, &of(&three.c)).await,
    );
    assert_eq!(after, others);
}

// Scenario: Error path — an agent names a register
// spec: ordin-desktop/components/RegisterService#RGS-OR-5
#[tokio::test]
async fn a_call_that_names_a_register_is_refused_before_it_runs() {
    let three = Three::new().await;
    let provider = three.rig.registers.tool_provider();
    let key = ToolKey {
        server: ServerName::new("register").unwrap(),
        tool: "register".into(),
    };
    let refused = |arguments: Value| provider.check_arguments(&key, &arguments).err();
    let ids = [&three.a, &three.b].map(|of| json!(of.register.id()));
    for action in READS.into_iter().chain(OTHERS) {
        for id in ids.iter().chain([&json!("Secret plans"), &json!(7)]) {
            let mut arguments = arguments(action, &three.a);
            arguments["register"] = id.clone();
            let problem = refused(arguments).unwrap_or_else(|| panic!("{action} {id}"));
            assert_eq!(problem.at, "/register");
            assert_eq!(
                problem.reason,
                "register: the tool works on this workspace's register only."
            );
        }
        // A null names nothing.
        let mut arguments = arguments(action, &three.a);
        arguments["register"] = json!(null);
        assert!(refused(arguments).is_none(), "{action}");
    }
    let gone = refused(json!({ "action": "registers" }));
    assert_eq!(gone.unwrap().at, "/action");
    let schema = &provider.servers()[0].tools[0].input_schema;
    assert_eq!(schema["properties"].get("register"), None);
}

// spec: ordin-desktop/components/RegisterService#RGS-OR-1
#[tokio::test]
async fn an_agents_change_cannot_name_an_item_of_another_register() {
    let three = Three::new().await;
    let before = rows_of(&three.rig.store, &three.a.register.id().to_string()).await;
    let relation = |to: RegisterItemId| json!({ "action": "upsert", "relation": { "kind": "depends_on", "from": three.a.app, "to": to } });
    let missing = three.ask(relation(RegisterItemId::new())).await;
    assert_eq!(missing.as_ref().unwrap_err(), "RGS_NOT_FOUND");
    for other in [&three.b, &three.c] {
        assert_eq!(three.ask(relation(other.app)).await, missing);
    }
    let main = three.a.register.id().to_string();
    assert_eq!(rows_of(&three.rig.store, &main).await, before);
}

// spec: ordin-desktop/components/RegisterService#RGS-OR-5
#[tokio::test]
async fn a_filter_is_checked_again_against_the_register_of_the_call() {
    let mut three = Three::new().await;
    let decl = json!({ "core_type": "application", "key": "hosting", "label": "Hosting", "kind": "string" });
    let decl: ExtraFieldDecl = serde_json::from_value(decl).unwrap();
    three.b.register.declare_field(decl).await.unwrap();
    let filter = json!([{ "field": "extra.hosting", "op": "equals", "value": "cloud" }]);
    let search = json!({ "action": "search", "types": ["application"], "filters": filter });
    let own = three.ask(search.clone()).await;
    assert_eq!(own.unwrap_err(), "RGS_FILTER_FIELD_UNKNOWN");
    three.workspace = WorkspaceId::new();
    let set = &three.rig.registers;
    set.set_enabled_in(three.workspace, true).await.unwrap();
    let set = set.set_workspace(three.workspace, three.b.register.id());
    set.await.unwrap();
    assert_eq!(three.ask(search).await.unwrap()["items"], json!([]));
}

// spec: ordin-desktop/components/RegisterService#RGS-OR-5
#[tokio::test]
async fn a_workspace_without_a_register_has_none_for_its_agents() {
    let mut three = Three::new().await;
    three.workspace = WorkspaceId::new();
    let on = three.rig.registers.set_enabled_in(three.workspace, true);
    on.await.unwrap();
    for action in READS.into_iter().chain(OTHERS) {
        let refused = three.ask(arguments(action, &three.a)).await;
        assert_eq!(refused.unwrap_err(), "RGS_NO_REGISTER", "{action}");
    }
}

// Scenario: Happy path — nobody is offered the tool; Error path — a session from before; Edge case — on again
// spec: ordin-desktop/components/RegisterService#RGS-SW-5
// spec: ordin-desktop/components/RegisterService#RGS-SW-3
#[tokio::test]
async fn switched_off_nobody_has_the_tool_and_on_again_nothing_has_changed() {
    let three = Three::new().await;
    let registers = &three.rig.registers;
    let top = RegisterAccess::ReadEditAndAskToPublish;
    let set = registers.set_access(three.workspace, three.agent, Some(top));
    set.await.unwrap();
    let offered_in = |workspace: WorkspaceId, caller: ToolCaller| {
        let grant = json!({
            "run_id": RunId::new(), "workspace_id": workspace,
            "agent_instance_id": three.agent, "harness": "claude_code", "profile": "desktop",
            "caller": caller,
        });
        let grant: ordin_mcp_front::SessionGrant = serde_json::from_value(grant).unwrap();
        let provider = registers.tool_provider();
        async move {
            let ahead = provider.launched_ahead(&grant);
            let ahead: Vec<_> = ahead.iter().map(|s| s.as_str().to_owned()).collect();
            (provider.offer(&grant).await.unwrap().len(), ahead)
        }
    };
    let offered = |caller: ToolCaller| offered_in(three.workspace, caller);
    let held = || async {
        let mut rows = Vec::new();
        for of in [&three.a, &three.b, &three.c] {
            rows.extend(rows_of(&three.rig.store, &of.register.id().to_string()).await);
        }
        let used = registers.workspace(three.workspace).await.unwrap();
        let level = registers.access(three.workspace, three.agent).await;
        (rows, format!("{used:?}"), level.unwrap())
    };
    let before = held().await;
    let callers = [
        (ToolCaller::Ordin, 1),
        (ToolCaller::Agent, 1),
        (ToolCaller::HostedAgent, 0),
    ];

    // Another workspace with the same register, which stays on.
    let other = WorkspaceId::new();
    let id = three.a.register.id();
    registers.set_workspace(other, id).await.unwrap();
    registers.set_enabled_in(other, true).await.unwrap();

    registers
        .set_enabled_in(three.workspace, false)
        .await
        .unwrap();
    assert!(!registers.enabled_in(three.workspace));
    assert_eq!(offered_in(other, ToolCaller::Ordin).await, (1, vec![]));
    for (caller, _) in callers {
        // Its server is started all the same, but for a caller that never has the tool.
        // spec: ordin-desktop/components/McpFront#MCP-LS-4
        let ahead = match caller {
            ToolCaller::HostedAgent => vec![],
            _ => vec!["register".to_owned()],
        };
        assert_eq!(offered(caller).await, (0, ahead), "{caller:?}");
        for action in READS.into_iter().chain(OTHERS) {
            let refused = three.call_as(caller, arguments(action, &three.a)).await;
            assert_eq!(refused.unwrap_err().code, "RGS_PERMISSION", "{action}");
        }
    }
    // The program is answered as before.
    assert_eq!(registers.list().await.unwrap().len(), 3);
    assert_eq!(held().await, before);

    registers
        .set_enabled_in(three.workspace, true)
        .await
        .unwrap();
    assert_eq!(held().await, before);
    for (caller, tools) in callers {
        assert_eq!(offered(caller).await, (tools, vec![]), "{caller:?}");
    }
    let found = three.ask(json!({ "action": "search" })).await;
    assert_eq!(found.unwrap()["register"]["name"], three.a.name);
}

// Principles through the tool: each action, caller and level, and what stays a person's at every level.
// spec: ordin-desktop/components/RegisterService#RGS-AP-4
// spec: ordin-desktop/components/RegisterService#RGS-AP-5
#[tokio::test]
async fn principles_through_the_tool_by_caller_and_level() {
    use RegisterAccess::{None as Nothing, Read, ReadAndEdit, ReadEditAndAskToPublish};
    let three = Three::new().await;
    let fields = json!({ "kind": "principle", "name": "Buy before build", "statement": "We buy.", "rationale": "r", "test": "t",
        "applies_to": { "types": ["application"] }, "state": "agreed" });
    let principle = three.rig.planned(fields).await;
    let excepted = json!({ "kind": "principle_exception", "principle": principle, "element": three.a.app, "reason": "r", "ends_on": "2028-12-31" });
    for (caller, level) in [
        (ToolCaller::HostedAgent, Nothing),
        (ToolCaller::Agent, Nothing),
        (ToolCaller::Agent, Read),
        (ToolCaller::Agent, ReadAndEdit),
        (ToolCaller::Agent, ReadEditAndAskToPublish),
        (ToolCaller::Ordin, ReadEditAndAskToPublish),
    ] {
        let set = &three.rig.registers;
        let set = set.set_access(three.workspace, three.agent, Some(level));
        set.await.unwrap();
        let call = |arguments: Value| three.call_as(caller, arguments);
        let own = three.rig.el("application", "Judged").await;
        let judged = json!({ "kind": "principle_assessment", "principle": principle, "element": own, "result": "departs",
            "note": "Built here.", "made_by": "person", "made_at": "2020-01-01T00:00:00.000Z" });
        let write = |record: Value| json!({ "action": "upsert_planning", "record": record });
        for (needs, arguments) in [
            (
                Read,
                json!({ "action": "list_planning", "kind": "principle" }),
            ),
            (Read, json!({ "action": "get_planning", "id": principle })),
            (
                Read,
                json!({ "action": "report", "key": "principle_check", "params": { "principle": principle } }),
            ),
            (
                ReadAndEdit,
                write(json!({ "kind": "principle", "name": "Draft", "statement": "s" })),
            ),
        ] {
            let case = format!("{caller:?} {level:?} {arguments}");
            let code = call(arguments).await.err().map(|f| f.code);
            let want = (level < needs).then(|| "RGS_PERMISSION".to_owned());
            assert_eq!(code, want, "{case}");
        }
        let may_write = level >= ReadAndEdit;
        for record in [
            json!({ "id": principle, "state": "draft" }),
            excepted.clone(),
        ] {
            let refused = call(write(record)).await.unwrap_err().code;
            let want = ["RGS_PERMISSION", "RGS_PERSON_ONLY"][usize::from(may_write)];
            assert_eq!(refused, want, "{caller:?} {level:?}");
        }
        if !may_write {
            continue;
        }
        // It is the agent's whatever it says, and one field changes alone.
        let made = call(write(judged)).await.unwrap()["record"].clone();
        assert_eq!(made["made_by"], "agent");
        assert_ne!(made["made_at"], "2020-01-01T00:00:00.000Z");
        let changed = write(json!({ "id": made["id"], "note": "Another." }));
        let changed = call(changed).await.unwrap()["record"].clone();
        let mut want = made.clone();
        want["note"] = json!("Another.");
        want["made_at"] = changed["made_at"].clone();
        assert_eq!(changed, want);
    }
}

// Scenario: The user's request of 2026-12-29 — an agent adds items it was only told about by the tool
// spec: ordin-desktop/components/RegisterService#RGS-PU-8
#[tokio::test]
async fn an_agent_adds_each_kind_of_item_with_the_fields_the_tool_marks() {
    let three = Three::new().await;
    let id = |answer: &Value, of: &str| answer[of]["id"].as_str().unwrap().to_owned();
    let element = |core_type: &str, name: &str| json!({ "action": "upsert", "element": { "core_type": core_type, "name": name } });
    let app = three
        .ask(element("application", "Test Customer Portal"))
        .await
        .unwrap();
    let app = id(&app, "element");
    let capability = three
        .ask(element("business_capability", "Test Customer Service"))
        .await
        .unwrap();
    let capability = id(&capability, "element");
    let relation = json!({ "kind": "supports", "from": app, "to": capability });
    three
        .ask(json!({ "action": "upsert", "relation": relation }))
        .await
        .unwrap();

    let record =
        |record: Value| three.ask(json!({ "action": "upsert_planning", "record": record }));
    let made = record(json!({ "kind": "target", "name": "Next year", "date": "2027-12-31" }))
        .await
        .unwrap();
    let target = id(&made, "record");
    record(json!({ "kind": "target_line", "target": target, "outcome": "keep", "item": app }))
        .await
        .unwrap();
    let made = record(json!({ "kind": "pattern", "name": "Web application" }))
        .await
        .unwrap();
    let pattern = id(&made, "record");
    let role = json!({ "kind": "pattern_role", "pattern": pattern, "name": "Database", "required": true, "expects": "it_component" });
    let role = id(&record(role).await.unwrap(), "record");
    record(json!({ "kind": "pattern_link", "pattern": pattern, "link": "stores_in", "to": role }))
        .await
        .unwrap();
    record(json!({ "kind": "pattern_following", "pattern": pattern, "application": app }))
        .await
        .unwrap();
    let made = record(
        json!({ "kind": "principle", "name": "Buy first", "statement": "Buy before building." }),
    )
    .await
    .unwrap();
    let principle = id(&made, "record");
    record(json!({ "kind": "principle_assessment", "principle": principle, "element": app, "result": "follows" })).await.unwrap();
}

// Scenario: Error path — the wrong name for a field
// spec: ordin-desktop/components/RegisterService#RGS-PU-9
#[tokio::test]
async fn a_refusal_says_what_to_send_instead() {
    let three = Three::new().await;
    let app = three.a.app;
    let cases = [
        (
            json!({ "action": "upsert", "element": { "type": "application", "name": "Test Customer Portal" } }),
            "RGS_UNKNOWN_TYPE",
            "needs core_type, one of: application, ",
        ),
        (
            json!({ "action": "upsert", "element": { "core_type": "application", "name": "A", "title": "B" } }),
            "RGS_UNKNOWN_FIELD",
            "title. Fields of an element: core_type, name, ",
        ),
        (
            json!({ "action": "upsert", "element": { "core_type": "application", "name": "A", "criticality": "huge" } }),
            "RGS_CORE_FIELD_VALUE",
            "criticality",
        ),
        (
            json!({ "action": "upsert", "relation": { "kind": "helps", "from": app, "to": app } }),
            "RGS_RELATION_NOT_ALLOWED",
            "supports: application to business_capability",
        ),
        (
            json!({ "action": "upsert", "relation": { "kind": "depends_on", "from": app, "to": app, "why": "x" } }),
            "RGS_UNKNOWN_FIELD",
            "Fields of a relation: kind, from, to",
        ),
        (
            json!({ "action": "upsert", "name": "A" }),
            "RGS_FILTER_OPERATOR",
            "upsert, which needs either element or relation",
        ),
        (
            json!({ "action": "get" }),
            "RGS_FILTER_OPERATOR",
            "get, which needs id.",
        ),
        (
            json!({ "action": "upsert_planning", "record": { "kind": "goal", "name": "A" } }),
            "RGS_CORE_FIELD_VALUE",
            "record.kind is one of: target, ",
        ),
        (
            json!({ "action": "upsert_planning", "record": { "kind": "target", "name": "A" } }),
            "RGS_CORE_FIELD_VALUE",
            "Fields of target: name*, date*",
        ),
    ];
    for (arguments, code, says) in cases {
        let refused = three
            .call_as(ToolCaller::Ordin, arguments.clone())
            .await
            .unwrap_err();
        assert_eq!(refused.code, code, "{arguments}");
        assert!(
            refused.message.contains(says),
            "{arguments}: {}",
            refused.message
        );
    }
}

// spec: ordin-desktop/components/RegisterService#RGS-PU-9
// Scenario: Error path — a workspace with no register
#[tokio::test]
async fn a_refusal_says_where_the_person_chooses_a_register() {
    let mut three = Three::new().await;
    three.workspace = WorkspaceId::new();
    let on = three.rig.registers.set_enabled_in(three.workspace, true);
    on.await.unwrap();
    let element = json!({ "core_type": "application", "name": "Customer Portal" });
    let refused = three
        .call_as(
            ToolCaller::Ordin,
            json!({ "action": "upsert", "element": element }),
        )
        .await
        .unwrap_err();
    assert_eq!(refused.code, "RGS_NO_REGISTER");
    for says in [
        "no architecture register yet",
        "select Architecture under this workspace",
        "Use this register",
    ] {
        assert!(refused.message.contains(says), "{}", refused.message);
    }
}

/// Names every workspace, or none, as a team that offers its own register has it.
struct Names(Option<&'static str>);
#[async_trait::async_trait]
impl ordin_register::FirstRegisterName for Names {
    async fn first_register_name(&self, _: WorkspaceId) -> Option<String> {
        self.0.map(str::to_owned)
    }
}

async fn without_a_register(name: Option<&'static str>) -> Three {
    let mut three = Three::new().await;
    let names = std::sync::Arc::new(Names(name));
    three.rig.registers.set_first_names(names);
    three.workspace = WorkspaceId::new();
    let on = three.rig.registers.set_enabled_in(three.workspace, true);
    on.await.unwrap();
    three
}

fn portal() -> Value {
    let element = json!({ "core_type": "application", "name": "Customer Portal" });
    json!({ "action": "upsert", "element": element })
}

// spec: ordin-desktop/components/RegisterService#RGS-FR-2
// Scenarios: Happy path — Ordin adds the first item; Edge case — an agent adds it
#[tokio::test]
async fn ordin_makes_the_first_register_when_it_adds_an_item() {
    let three = without_a_register(Some("Payments")).await;
    let refused = three.call_as(ToolCaller::Agent, portal()).await;
    assert!(refused.is_err());
    let read = json!({ "action": "status" });
    let refused = three.call_as(ToolCaller::Ordin, read).await.unwrap_err();
    assert_eq!(refused.code, "RGS_NO_REGISTER");
    assert!(
        refused.message.contains("when Ordin adds the first item"),
        "{}",
        refused.message
    );
    let before = three.rig.registers.workspace(three.workspace).await;
    assert!(before.unwrap().main.is_none(), "reading makes none");

    let added = three.call_as(ToolCaller::Ordin, portal()).await.unwrap();
    assert_eq!(added["register"]["name"], "Payments");
    assert_eq!(added["register"]["made_now"], true);
    let again = three.call_as(ToolCaller::Ordin, portal()).await.unwrap();
    assert_eq!(again["register"]["id"], added["register"]["id"]);
    assert!(again["register"].get("made_now").is_none());
}

// spec: ordin-desktop/components/RegisterService#RGS-FR-1
// Scenarios: Edge case — the name is taken; Edge case — asked twice at once; Edge case — the team offers one
#[tokio::test]
async fn a_workspace_gets_one_first_register_with_a_free_name() {
    let three = without_a_register(Some("group standards")).await;
    let registers = &three.rig.registers;
    let (one, two) = tokio::join!(
        registers.make_first(three.workspace),
        registers.make_first(three.workspace)
    );
    assert_ne!(one.unwrap(), two.unwrap(), "one of the two makes it");
    let used = registers.workspace(three.workspace).await.unwrap().main;
    assert_eq!(used.unwrap().name, "group standards 2");

    let three = without_a_register(None).await;
    let refused = three.rig.registers.make_first(three.workspace).await;
    assert_eq!(refused.unwrap_err().code(), "RGS_NO_REGISTER");
    let refused = three.call_as(ToolCaller::Ordin, portal()).await;
    assert_eq!(refused.unwrap_err().code, "RGS_NO_REGISTER");
}
