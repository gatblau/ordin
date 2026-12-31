//! The `authoring` tool server (§H as amended): offer, argument checks and calls.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ordin_host::PersonTurnSource;
use ordin_journal::{Journal, JournalOptions, SystemClock};
use ordin_mcp_front::{
    CallVia, ProgramProfile, ProgressSink, ServerName, SessionGrant, ToolCallContext, ToolCaller,
    ToolKey, ToolProvider,
};
use ordin_types::domain::HarnessKind;
use ordin_types::{AgentInstanceId, RunId, ToolRequestId};
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use super::Env;
use crate::*;

#[derive(Default)]
struct Turns(AtomicBool);

impl PersonTurnSource for Turns {
    fn person_turn(&self, _run_id: RunId) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

struct Tools {
    env: Env,
    turns: Arc<Turns>,
    provider: AuthoringToolProvider,
    builder: AgentInstanceId,
}

impl Tools {
    async fn new() -> Tools {
        let env = Env::new().await;
        let journal = Journal::start(
            env.store.clone(),
            JournalOptions {
                automatic_pruning: false,
                prune_interval: Duration::from_secs(86_400),
                clock: Arc::new(SystemClock),
            },
        )
        .await
        .expect("journal");
        let turns = Arc::new(Turns::default());
        let runs = env
            .runs_with(
                Arc::new(super::Reviewer::default()),
                AuthoringLimits::default(),
                Duration::from_secs(600),
            )
            .expect("runs");
        let provider = AuthoringToolProvider::new(
            env.interviews.clone(),
            turns.clone(),
            Arc::new(journal),
            runs,
        );
        let builder = AgentInstanceId::new();
        provider.register_builder_instance(builder);
        Tools {
            env,
            turns,
            provider,
            builder,
        }
    }

    fn ctx(&self, instance: AgentInstanceId) -> ToolCallContext {
        ToolCallContext {
            run_id: RunId::new(),
            workspace_id: self.env.workspace,
            agent_instance_id: instance,
            caller: ToolCaller::Agent,
            scope_id: None,
            coding_task_id: None,
            call_id: ToolRequestId::new(),
            correlation_id: "test".to_owned(),
            deadline: Instant::now() + Duration::from_secs(30),
            cancel: CancellationToken::new(),
            progress: ProgressSink::detached(),
            only_needed_parts: false,
            via: CallVia::Harness,
        }
    }

    async fn call(&self, tool: &str, arguments: Value) -> Result<Value, String> {
        self.provider
            .call(self.ctx(self.builder), &key(tool), arguments)
            .await
            .map(|out| out.structured.expect("structured"))
            .map_err(|f| f.code)
    }

    async fn start(&self) -> String {
        let state = self
            .call(
                "interview_start",
                json!({ "kind": "role", "title": "Release manager" }),
            )
            .await
            .expect("start");
        state["description"].as_str().expect("id").to_owned()
    }
}

fn key(tool: &str) -> ToolKey {
    ToolKey {
        server: ServerName::new(SERVER).expect("server"),
        tool: tool.to_owned(),
    }
}

fn grant(instance: AgentInstanceId) -> SessionGrant {
    SessionGrant {
        run_id: RunId::new(),
        workspace_id: ordin_types::WorkspaceId::new(),
        agent_instance_id: instance,
        harness: HarnessKind::ClaudeCode,
        profile: ProgramProfile::Desktop,
        caller: ToolCaller::Agent,
        scope_id: None,
        coding_task_id: None,
        only_servers: None,
    }
}

#[tokio::test]
async fn the_server_lists_the_interview_tools_and_offers_them_to_the_builder_only() {
    let t = Tools::new().await;
    assert_eq!(t.provider.provider_id(), "authoring");
    let servers = t.provider.servers();
    assert_eq!(servers.len(), 1);
    let names: Vec<_> = servers[0].tools.iter().map(|s| s.name.as_str()).collect();
    let all: Vec<_> = INTERVIEW_TOOLS
        .iter()
        .chain(RUN_TOOLS.iter())
        .chain(REVIEWER_TOOLS.iter())
        .copied()
        .collect();
    assert_eq!(names, all);
    for spec in &servers[0].tools {
        assert!(!spec.sandbox_callable);
        assert!(spec.description.chars().count() <= 120, "{}", spec.name);
        assert_eq!(spec.input_schema["additionalProperties"], json!(false));
    }
    let offered = t.provider.offer(&grant(t.builder)).await.expect("offer");
    assert_eq!(offered.len(), INTERVIEW_TOOLS.len() + RUN_TOOLS.len());
    let reviewer = AgentInstanceId::new();
    t.provider.register_reviewer_instance(reviewer);
    let offered: Vec<String> = t
        .provider
        .offer(&grant(reviewer))
        .await
        .expect("offer")
        .into_iter()
        .map(|k| k.tool)
        .collect();
    assert_eq!(offered, REVIEWER_TOOLS);
    let other = t
        .provider
        .offer(&grant(AgentInstanceId::new()))
        .await
        .expect("offer");
    assert!(other.is_empty());
}

#[tokio::test]
async fn error_a_tool_called_from_any_other_session_is_refused() {
    let t = Tools::new().await;
    let failure = t
        .provider
        .call(
            t.ctx(AgentInstanceId::new()),
            &key("interview_start"),
            json!({ "kind": "role", "title": "Someone else" }),
        )
        .await
        .expect_err("refused");
    assert_eq!(failure.code, "AUTHR_TOOL_NOT_OFFERED");
    assert!(t
        .env
        .interviews
        .descriptions(t.env.workspace)
        .await
        .expect("list")
        .is_empty());
}

#[tokio::test]
async fn error_file_contents_and_unknown_fields_are_refused_before_the_call() {
    let t = Tools::new().await;
    let id = t.start().await;
    let long = "x".repeat(MAX_ARGUMENT_CHARS + 1);
    let problem = t
        .provider
        .check_arguments(
            &key("interview_add_document"),
            &json!({ "description": id, "name": "notes", "text": long }),
        )
        .expect_err("too long");
    assert!(problem.reason.starts_with("AUTHR_TOOL_FILE_CONTENT"));
    assert_eq!(problem.at, "/text");
    let problem = t
        .provider
        .check_arguments(
            &key("interview_state"),
            &json!({ "description": id, "content": "x" }),
        )
        .expect_err("file field");
    assert!(problem.reason.starts_with("AUTHR_TOOL_FILE_CONTENT"));
    assert!(t
        .provider
        .check_arguments(
            &key("interview_state"),
            &json!({ "description": id, "extra": 1 })
        )
        .is_err());
    assert!(t
        .provider
        .check_arguments(&key("interview_state"), &json!({ "description": id }))
        .is_ok());
}

#[tokio::test]
async fn behaviour_only_the_persons_turn_confirms_a_section() {
    let t = Tools::new().await;
    let id = t.start().await;
    let args = json!({ "description": id, "section": "voice",
                       "text": "To the board: short and formal", "source": "person" });
    assert_eq!(
        t.call("interview_record", args.clone()).await.unwrap_err(),
        "AUTHR_NOT_CONFIRMED_BY_PERSON"
    );
    t.turns.0.store(true, Ordering::SeqCst);
    let recorded = t.call("interview_record", args).await.expect("record");
    assert_eq!(recorded["evidence"], json!("voice.1"));
    t.turns.0.store(false, Ordering::SeqCst);
    let confirm = json!({ "description": id, "section": "voice" });
    assert_eq!(
        t.call("interview_confirm", confirm.clone())
            .await
            .unwrap_err(),
        "AUTHR_NOT_CONFIRMED_BY_PERSON"
    );
    t.turns.0.store(true, Ordering::SeqCst);
    let state = t.call("interview_confirm", confirm).await.expect("confirm");
    let voice = state["sections"]
        .as_array()
        .expect("sections")
        .iter()
        .find(|s| s["key"] == json!("voice"))
        .expect("voice");
    assert_eq!(voice["state"], json!("complete"));
    assert_eq!(state["next"], json!("identity"));
}

#[tokio::test]
async fn error_a_description_of_another_workspace_is_not_found() {
    let t = Tools::new().await;
    let elsewhere = t
        .env
        .interviews
        .start(
            ordin_types::WorkspaceId::new(),
            DescriptionKind::Duty,
            "Elsewhere",
            None,
        )
        .await
        .expect("start");
    assert_eq!(
        t.call(
            "interview_state",
            json!({ "description": elsewhere.description })
        )
        .await
        .unwrap_err(),
        "AUTHR_DESCRIPTION_NOT_FOUND"
    );
}

// AB-LS-1: the builder finds a saved interview without being given its id.
#[tokio::test]
async fn interview_list_finds_the_saved_interviews_without_an_id() {
    let t = Tools::new().await;
    let id = t.start().await;
    let got = t.call("interview_list", json!({})).await.expect("list");
    let items = got["interviews"].as_array().expect("interviews");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["description"], json!(id));
    assert_eq!(items[0]["title"], json!("Release manager"));
    assert_eq!(items[0]["open_runs"], json!([]));
    assert_eq!(items[0]["recent_runs"], json!([]));
    assert_eq!(
        t.call("interview_list", json!({ "x": 1 }))
            .await
            .unwrap_err(),
        "AUTHR_FIELDS_INVALID"
    );
}

#[tokio::test]
async fn description_get_returns_the_rendered_text() {
    let t = Tools::new().await;
    let id = t.start().await;
    let got = t
        .call("description_get", json!({ "description": id }))
        .await
        .expect("get");
    assert!(got["markdown"]
        .as_str()
        .expect("markdown")
        .starts_with("# Release manager\n"));
}

#[tokio::test]
async fn error_no_tool_waives_or_writes() {
    let t = Tools::new().await;
    for tool in ["waive", "builder_waive", "write_file"] {
        assert_eq!(
            t.call(tool, json!({})).await.unwrap_err(),
            "AUTHR_TOOL_NOT_OFFERED",
            "{tool}"
        );
    }
}
