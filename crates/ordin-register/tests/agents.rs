//! Which registers the `register` tool reaches for each caller (RegisterService.md RGS-NR-6).

mod support;

use std::time::{Duration, Instant};

use ordin_mcp_front::{
    CallVia, ProgressSink, ServerName, ToolCallContext, ToolCaller, ToolFailure, ToolKey,
};
use ordin_register::{ElementInput, Need, Register, RegisterAccess, RegisterChoice};
use ordin_types::domain::register::{ExtraFieldDecl, Provenance, RegisterAt};
use ordin_types::{AgentInstanceId, RegisterId, RegisterItemId, RunId, ToolRequestId, WorkspaceId};
use serde_json::{json, Value};
use support::{rows_of, Rig, FIRST};

/// A workspace with the main register A that shows B; C is in another workspace.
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
        let choice = RegisterChoice {
            main: a.register.id(),
            shown: vec![b.register.id()],
        };
        let set = rig.registers.set_workspace(workspace, choice).await;
        set.unwrap();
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
const OTHERS: [&str; 6] = [
    "registers",
    "upsert",
    "upsert_planning",
    "pull",
    "publish",
    "delete",
];

// Scenario: Agents — each action, each caller, each register
// spec: ordin-desktop/components/RegisterService#RGS-NR-6
#[tokio::test]
async fn each_action_of_each_caller_reaches_the_registers_of_its_workspace() {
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
            let mut unknown = Vec::new();
            // A last, so that its delete comes after the refusals.
            for (held, id) in [
                (&three.c, Some(three.c.register.id())),
                (&three.c, Some(RegisterId::new())),
                (&three.b, Some(three.b.register.id())),
                (&three.a, None),
                (&three.a, Some(three.a.register.id())),
            ] {
                // Each delete needs an application of its own.
                let own;
                let mut arguments = arguments(action, held);
                if action == "delete" && held.name == three.a.name {
                    own = three.rig.el("application", "Short-lived").await;
                    arguments["id"] = json!(own);
                }
                if let Some(id) = id {
                    arguments["register"] = json!(id);
                }
                let case = format!("{caller:?} {level:?} {arguments}");
                let answer = three.call_as(caller, arguments).await;
                let code = answer.as_ref().err().map(|f| f.code.as_str());
                if level < needs {
                    assert_eq!(code, Some("RGS_PERMISSION"), "{case}");
                } else if held.name == three.c.name {
                    assert_eq!(code, Some("RGS_REGISTER_UNKNOWN"), "{case}");
                    let refused = answer.unwrap_err();
                    unknown.push((refused.code, refused.message, refused.retryable));
                } else if held.name == three.b.name && !READS.contains(&action) {
                    assert_eq!(code, Some("RGS_OTHER_REGISTER"), "{case}");
                } else if matches!(action, "pull" | "publish") {
                    assert_eq!(code, Some("RGS_NOT_CONNECTED"), "{case}");
                } else if action == "registers" {
                    let name = |of: &Held| json!({ "id": of.register.id(), "name": of.name });
                    let chosen = json!({ "main": name(&three.a), "shown": [name(&three.b)] });
                    assert_eq!(answer.unwrap(), chosen, "{case}");
                } else {
                    let answer = answer.unwrap_or_else(|f| panic!("{case}: {}", f.code));
                    let from = json!({ "id": held.register.id(), "name": held.name });
                    assert_eq!(answer["register"], from, "{case}");
                    if matches!(action, "search" | "get") {
                        let other = if held.name == three.a.name {
                            &three.b
                        } else {
                            &three.a
                        };
                        let shown = answer.to_string();
                        assert!(shown.contains(&format!("App of {}", held.name)), "{case}");
                        assert!(!shown.contains(&format!("App of {}", other.name)), "{case}");
                    }
                }
            }
            // A register that is hidden and one that does not exist answer alike.
            if let [hidden, missing] = &unknown[..] {
                assert_eq!(hidden, missing);
            }
        }
    }
    let after = (
        rows_of(store, &of(&three.b)).await,
        rows_of(store, &of(&three.c)).await,
    );
    assert_eq!(after, others);
}

// spec: ordin-desktop/components/RegisterService#RGS-NR-6
// spec: ordin-desktop/components/RegisterService#RGS-NR-2
#[tokio::test]
async fn an_agents_change_stays_in_the_main_register() {
    let three = Three::new().await;
    let before = rows_of(&three.rig.store, &three.a.register.id().to_string()).await;
    let relation = |to: RegisterItemId| json!({ "action": "upsert", "relation": { "kind": "depends_on", "from": three.a.app, "to": to } });
    let edit = |id: RegisterItemId| json!({ "action": "upsert", "element": { "id": id, "core_type": "application", "name": "Taken" } });
    let shown = three.ask(relation(three.b.app)).await;
    assert_eq!(shown.unwrap_err(), "RGS_OTHER_REGISTER");
    let shown = three.ask(edit(three.b.app)).await;
    assert_eq!(shown.unwrap_err(), "RGS_OTHER_REGISTER");
    let hidden = three.ask(relation(three.c.app)).await;
    let missing = three.ask(relation(RegisterItemId::new())).await;
    assert_eq!(hidden.as_ref().unwrap_err(), "RGS_NOT_FOUND");
    assert_eq!(hidden, missing);
    let main = three.a.register.id().to_string();
    assert_eq!(rows_of(&three.rig.store, &main).await, before);
}

// spec: ordin-desktop/components/RegisterService#RGS-NR-6
#[tokio::test]
async fn a_filter_is_checked_again_against_the_register_of_the_call() {
    let three = Three::new().await;
    let decl = json!({ "core_type": "application", "key": "hosting", "label": "Hosting", "kind": "string" });
    let decl: ExtraFieldDecl = serde_json::from_value(decl).unwrap();
    three.b.register.declare_field(decl).await.unwrap();
    let filter = json!([{ "field": "extra.hosting", "op": "equals", "value": "cloud" }]);
    let mut search = json!({ "action": "search", "types": ["application"], "filters": filter });
    let main = three.ask(search.clone()).await;
    assert_eq!(main.unwrap_err(), "RGS_FILTER_FIELD_UNKNOWN");
    search["register"] = json!(three.b.register.id());
    assert_eq!(three.ask(search).await.unwrap()["items"], json!([]));
}

// spec: ordin-desktop/components/RegisterService#RGS-NR-6
#[tokio::test]
async fn a_workspace_without_a_main_register_has_none_for_its_agents() {
    let mut three = Three::new().await;
    three.workspace = WorkspaceId::new();
    let registers = three.ask(json!({ "action": "registers" })).await;
    assert_eq!(registers.unwrap(), json!({ "main": null, "shown": [] }));
    for action in READS
        .into_iter()
        .chain(OTHERS)
        .filter(|a| *a != "registers")
    {
        let refused = three.ask(arguments(action, &three.a)).await;
        assert_eq!(refused.unwrap_err(), "RGS_NO_REGISTER", "{action}");
    }
    // An id that is none is refused before the call; a null is no name.
    let provider = three.rig.registers.tool_provider();
    let key = ToolKey {
        server: ServerName::new("register").unwrap(),
        tool: "register".into(),
    };
    for (id, at) in [
        (json!("Secret plans"), Some("/register")),
        (json!(null), None),
    ] {
        let arguments = json!({ "action": "search", "register": id });
        let problem = provider.check_arguments(&key, &arguments).err();
        assert_eq!(problem.map(|p| p.at).as_deref(), at);
    }
    assert_eq!(three.rig.service.id().to_string(), FIRST);
}

// Scenario: Happy path — nobody is offered the tool; Error path — a session from before; Edge case — on again
// spec: ordin-desktop/components/RegisterService#RGS-SW-1
// spec: ordin-desktop/components/RegisterService#RGS-SW-3
#[tokio::test]
async fn switched_off_nobody_has_the_tool_and_on_again_nothing_has_changed() {
    let three = Three::new().await;
    let registers = &three.rig.registers;
    let top = RegisterAccess::ReadEditAndAskToPublish;
    let set = registers.set_access(three.workspace, three.agent, Some(top));
    set.await.unwrap();
    let offered = |caller: ToolCaller| {
        let grant = json!({
            "run_id": RunId::new(), "workspace_id": three.workspace,
            "agent_instance_id": three.agent, "harness": "claude_code", "profile": "desktop",
            "caller": caller,
        });
        let grant: ordin_mcp_front::SessionGrant = serde_json::from_value(grant).unwrap();
        let provider = registers.tool_provider();
        async move { provider.offer(&grant).await.unwrap().len() }
    };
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

    registers.set_enabled(false).await.unwrap();
    assert!(!registers.enabled());
    for (caller, _) in callers {
        assert_eq!(offered(caller).await, 0, "{caller:?}");
        for action in READS.into_iter().chain(OTHERS) {
            let refused = three.call_as(caller, arguments(action, &three.a)).await;
            assert_eq!(refused.unwrap_err().code, "RGS_PERMISSION", "{action}");
        }
    }
    // The program is answered as before.
    assert_eq!(registers.list().await.unwrap().len(), 3);
    assert_eq!(held().await, before);

    registers.set_enabled(true).await.unwrap();
    assert_eq!(held().await, before);
    for (caller, tools) in callers {
        assert_eq!(offered(caller).await, tools, "{caller:?}");
    }
    let found = three.ask(json!({ "action": "search" })).await;
    assert_eq!(found.unwrap()["register"]["name"], three.a.name);
}

// spec: ordin-desktop/components/RegisterService#RGS-SW-2
#[tokio::test]
async fn switching_off_withdraws_the_cards_of_every_register_and_a_failure_leaves_it_off() {
    let three = Three::new().await;
    let pool = three.rig.store.sqlite().unwrap();
    let run = |sql: &'static str| async move { sqlx::query(sql).execute(pool).await.unwrap() };
    let waiting = || async {
        let sql = "SELECT count(*) FROM register_publish_requests WHERE state = 'pending'";
        let count: i64 = sqlx::query_scalar(sql).fetch_one(pool).await.unwrap();
        count
    };
    run("INSERT INTO register_publish_requests SELECT id, id, 'hash', 'run', 'pending', '' FROM register_registers").await;
    let one = "CREATE TRIGGER one_fails BEFORE UPDATE ON register_publish_requests \
               WHEN OLD.register_id = '00000000-0000-7000-8000-000000000001' BEGIN SELECT RAISE(ABORT, 'no'); END";
    run(one).await;
    let refused = three.rig.registers.set_enabled(false).await.unwrap_err();
    assert_eq!(refused.code(), "RGS_STORE");
    assert!(!three.rig.registers.enabled());
    // One that cannot be withdrawn does not keep the others.
    assert_eq!(waiting().await, 1);
    run("DROP TRIGGER one_fails").await;
    three.rig.registers.set_enabled(true).await.unwrap();
    three.rig.registers.set_enabled(false).await.unwrap();
    assert_eq!(waiting().await, 0);
}
