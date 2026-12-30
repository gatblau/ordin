//! OH-DC-1 to OH-DC-8: a direct conversation with an agent and the builder reviewer's run. One test
//! per Gherkin scenario of the amendment, by its name, and one per Error Table row it adds, over a
//! real SQLite host store and the testkit's scripted supervisor (plan 44, Phase 5). The tests that
//! call `hand_to_agent` run only under the `authoring` switch, which offers the tool.
#![cfg_attr(not(feature = "authoring"), allow(unused_imports, dead_code))]

use std::sync::Arc;

use ordin_journal::{ApplyMode, DatastoreConfig, MigrationRegistry, ModuleMigrations, MIGRATIONS};
use ordin_runtime_adapter::{RunEnd, RunEndReason};
use ordin_service_api::commands::ordin::{ConversationMessage, MessageAuthor, MessageKind};
use ordin_types::{AgentInstanceId, RunId, WorkspaceId};
use serde_json::{json, Value};

use super::support::*;
use crate::types::PersonTurnSource;
use crate::OrdinHost;

const BRIEF: &str = "Interview the person about the agent they want.\nThe person's words: Make me an agent that drafts supplier letters.";

fn entries(f: &Fixture, kind: &str) -> Vec<Value> {
    f.journal
        .entries
        .lock()
        .unwrap()
        .iter()
        .filter(|e| e.kind == kind)
        .map(|e| e.data.clone())
        .collect()
}

/// The workspace's current conversation, every message.
async fn messages(f: &Fixture) -> Vec<ConversationMessage> {
    let id = f
        .host
        .open_conversation(f.ws)
        .await
        .expect("the conversation");
    f.host
        .read_conversation(id, None)
        .await
        .expect("the conversation reads")
        .items
}

/// Waits up to two seconds for a message by the held agent, saying `text` when given.
async fn agent_said(f: &Fixture, text: Option<&str>) -> bool {
    for _ in 0..200 {
        if messages(f)
            .await
            .iter()
            .any(|m| m.author == MessageAuthor::Agent && text.is_none_or(|t| m.text == t))
        {
            return true;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    false
}

/// Waits a little for anything the host would have done; used where nothing must happen.
async fn settle() {
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
}

/// An installed agent; `direct`: its package declares `conversation: direct`.
fn installed(f: &Fixture, name: &str, direct: bool) -> DirectoryAgent {
    let a = agent(name);
    f.inspector.agents.lock().unwrap().push(a.clone());
    if direct {
        f.inspector.direct.lock().unwrap().push(a.agent_instance_id);
    }
    a
}

/// The turns sent to `run`, in order.
fn turns_to(f: &Fixture, run: RunId) -> Vec<String> {
    f.supervisor
        .turns
        .lock()
        .unwrap()
        .iter()
        .filter(|(r, _)| *r == run)
        .map(|(_, t)| t.clone())
        .collect()
}

/// Ordin's conversation open and the agent builder holding it: `(fixture, Ordin's run, the held run)`.
#[cfg(feature = "authoring")]
async fn held() -> (Fixture, RunId, RunId) {
    let f = fixture().await;
    let builder = installed(&f, "Agent builder", true);
    let ordin_run = f.open().await;
    f.tool(
        "hand_to_agent",
        json!({ "agent": builder.agent_instance_id.to_string(), "brief": BRIEF }),
    )
    .await
    .expect("the conversation is handed over");
    let held_run = *f.supervisor.task_runs.lock().unwrap().last().unwrap();
    (f, ordin_run, held_run)
}

/// The held agent answers each turn it is sent with `reply`; every other run answers "Ready.".
fn agent_replies(f: &Fixture, held_run: RunId, reply: &'static str) {
    f.supervisor.respond(Arc::new(move |run_id, _| {
        Box::pin(async move {
            if run_id == held_run {
                Some(reply.to_owned())
            } else {
                Some("Ready.".to_owned())
            }
        })
    }));
}

// ---------------------------------------------------------------- Gherkin scenarios

// Scenario: Happy path — hand over and talk
// spec: ordin-desktop/components/OrdinHost#OH-DC-1
// spec: ordin-desktop/components/OrdinHost#OH-DC-2
// spec: ordin-desktop/components/OrdinHost#OH-DC-3
#[cfg(feature = "authoring")]
#[tokio::test]
async fn happy_path_hand_over_and_talk() {
    let (f, ordin_run, held_run) = held().await;
    let shown = messages(&f).await;
    assert!(
        shown.iter().any(|m| m.author == MessageAuthor::System
            && m.kind == Some(MessageKind::DirectStart)
            && m.text.starts_with("You're now talking to Agent builder.")),
        "{shown:?}"
    );
    agent_replies(&f, held_run, "Which section next?");
    let to_ordin_before = turns_to(&f, ordin_run).len();
    f.say("Start with the letters it drafts.", vec![]).await;
    assert_eq!(
        turns_to(&f, held_run),
        vec!["Start with the letters it drafts.".to_owned()]
    );
    assert!(agent_said(&f, Some("Which section next?")).await);
    let agent_message = messages(&f)
        .await
        .into_iter()
        .find(|m| m.author == MessageAuthor::Agent)
        .unwrap();
    assert_eq!(agent_message.agent_name.as_deref(), Some("Agent builder"));
    assert_eq!(
        serde_json::to_value(&agent_message).unwrap()["author"],
        "agent"
    );
    // Nothing the person said reached Ordin's run.
    assert_eq!(turns_to(&f, ordin_run).len(), to_ordin_before);
    let handed = entries(&f, "conversation_handed");
    assert_eq!(handed.len(), 1);
    assert_eq!(handed[0]["run_id"], json!(held_run));
    assert_eq!(f.count("SELECT count(*) FROM ordin_held").await, 1);
}

// Scenario: Edge — Ordin does not answer for the person
// spec: ordin-desktop/components/OrdinHost#OH-DC-4
#[cfg(feature = "authoring")]
#[tokio::test]
async fn edge_ordin_does_not_answer_for_the_person() {
    let (f, _, held_run) = held().await;
    *f.workspaces.principles.lock().unwrap() = Some(ordin_workspaces::WorkspacePrinciples {
        workspace_id: f.ws,
        principles: vec!["Keep it short".to_owned()],
        boundaries: vec![],
        autonomy_on: true,
        changed_at: None,
    });
    f.supervisor.pause(held_run, "Which section next?");
    assert!(agent_said(&f, Some("Which section next?")).await);
    settle().await;
    assert!(entries(&f, "task_autonomous_choice").is_empty());
    // OH-DR-6's request for options never went to the held run.
    assert!(turns_to(&f, held_run).is_empty());
}

// Scenario: Edge — return by phrase
// spec: ordin-desktop/components/OrdinHost#OH-DC-5
#[cfg(feature = "authoring")]
#[tokio::test]
async fn edge_return_by_phrase() {
    let (f, ordin_run, held_run) = held().await;
    // The agent's last message is longer than 1,000 characters, in sentences.
    let long: &'static str = Box::leak(
        "The description has its purpose and its first two tasks. "
            .repeat(30)
            .into_boxed_str(),
    );
    f.supervisor.pause(held_run, long);
    assert!(agent_said(&f, None).await);
    f.say("Back to Ordin", vec![]).await;
    // The message is not sent to the agent; the held run is cancelled.
    assert!(turns_to(&f, held_run).is_empty());
    assert!(f.supervisor.cancelled.lock().unwrap().contains(&held_run));
    assert!(f.host.held(f.ws).is_none());
    assert_eq!(f.count("SELECT count(*) FROM ordin_held").await, 0);
    let turn = turns_to(&f, ordin_run)
        .into_iter()
        .find(|t| t.starts_with("The person was talking to Agent builder."))
        .expect("Ordin's fixed host turn");
    let summary = turn
        .strip_prefix("The person was talking to Agent builder. ")
        .and_then(|rest| rest.split(" Saved: ").next())
        .unwrap();
    assert!(summary.chars().count() <= 1_000, "{}", summary.len());
    assert!(summary.ends_with('.'));
    assert!(turn.ends_with("Saved: nothing."));
    let returned = entries(&f, "conversation_returned");
    assert_eq!(returned[0]["reason"], "person_phrase");
    assert!(messages(&f)
        .await
        .iter()
        .any(|m| m.author == MessageAuthor::System
            && m.kind == Some(MessageKind::DirectEnd)
            && m.text == "You're back with Ordin."));
}

// Scenario: Error — an agent without the declaration
// spec: ordin-desktop/components/OrdinHost#OH-DC-1
#[cfg(feature = "authoring")]
#[tokio::test]
async fn error_an_agent_without_the_declaration() {
    let f = fixture().await;
    let writer = installed(&f, "Letter writer", false);
    f.open().await;
    let refused = f
        .tool(
            "hand_to_agent",
            json!({ "agent": writer.agent_instance_id.to_string(), "brief": BRIEF }),
        )
        .await
        .expect_err("a mediated agent is refused");
    assert_eq!(refused.code, "OH_AGENT_NOT_DIRECT");
    assert!(f.supervisor.task_runs.lock().unwrap().is_empty());
    assert!(f.host.held(f.ws).is_none());
}

// Scenario: Error — two hand-overs
// spec: ordin-desktop/components/OrdinHost#OH-DC-1
// spec: ordin-desktop/components/OrdinHost#OH-DC-7
#[cfg(feature = "authoring")]
#[tokio::test]
async fn error_two_hand_overs() {
    let (f, _, _) = held().await;
    let other = installed(&f, "Skill builder", true);
    let refused = f
        .tool(
            "hand_to_agent",
            json!({ "agent": other.agent_instance_id.to_string(), "brief": BRIEF }),
        )
        .await
        .expect_err("the conversation is already held");
    assert_eq!(refused.code, "OH_CONVERSATION_HELD");
    assert_eq!(f.supervisor.task_runs.lock().unwrap().len(), 1);
}

// Scenario: Edge — person_turn
// spec: ordin-desktop/components/OrdinHost#OH-DC-6
#[cfg(feature = "authoring")]
#[tokio::test]
async fn edge_person_turn() {
    let (f, _, held_run) = held().await;
    // The held run stays silent after the person's message, so its turn stays the person's.
    f.supervisor
        .respond(Arc::new(|_, _| Box::pin(async move { None })));
    assert!(!f.host.person_turn(held_run));
    f.say("Start with the letters it drafts.", vec![]).await;
    assert!(f.host.person_turn(held_run));
    // Any other run is never the person's turn.
    assert!(!f.host.person_turn(RunId::new()));
    f.supervisor.pause(held_run, "Which section next?");
    let host = f.host.clone();
    assert!(eventually(|| !host.person_turn(held_run)).await);
}

// ---------------------------------------------------------------- Error Table rows

// Row: `hand_to_agent` for an agent without the declaration → OH_AGENT_NOT_DIRECT; Ordin uses
// `delegate`.
// spec: ordin-desktop/components/OrdinHost#OH-DC-1
#[cfg(feature = "authoring")]
#[tokio::test]
async fn row_oh_agent_not_direct_and_delegate_still_reaches_the_agent() {
    let f = fixture().await;
    let writer = installed(&f, "Letter writer", false);
    f.open().await;
    let refused = f
        .tool(
            "hand_to_agent",
            json!({ "agent": writer.agent_instance_id.to_string(), "brief": BRIEF }),
        )
        .await
        .expect_err("refused");
    assert_eq!(refused.code, "OH_AGENT_NOT_DIRECT");
    assert!(!refused.retryable);
    f.tool(
        "delegate",
        json!({ "agent": writer.agent_instance_id.to_string(), "brief": BRIEF }),
    )
    .await
    .expect("delegate starts the task");
    assert_eq!(f.supervisor.task_runs.lock().unwrap().len(), 1);
    assert!(f.host.held(f.ws).is_none());
}

// Row: `hand_to_agent` while the conversation is held → OH_CONVERSATION_HELD.
// spec: ordin-desktop/components/OrdinHost#OH-DC-1
#[cfg(feature = "authoring")]
#[tokio::test]
async fn row_oh_conversation_held() {
    let (f, _, held_run) = held().await;
    let builder = f.host.held(f.ws).unwrap().agent_instance_id;
    let refused = f
        .tool(
            "hand_to_agent",
            json!({ "agent": builder.to_string(), "brief": BRIEF }),
        )
        .await
        .expect_err("refused");
    assert_eq!(refused.code, "OH_CONVERSATION_HELD");
    assert_eq!(f.host.held(f.ws).unwrap().run_id, held_run);
}

// Row: `ordin.return_to_ordin` when nothing holds the conversation → OH_CONVERSATION_NOT_HELD;
// nothing changes.
// spec: ordin-desktop/components/OrdinHost#OH-DC-5
#[tokio::test]
async fn row_oh_conversation_not_held() {
    let f = fixture().await;
    f.open().await;
    let before = messages(&f).await.len();
    let refused = f
        .host
        .return_to_ordin(f.ws)
        .await
        .expect_err("nothing is held");
    assert_eq!(refused.code(), "OH_CONVERSATION_NOT_HELD");
    assert_eq!(refused.message(), "You're already talking to Ordin.");
    assert_eq!(messages(&f).await.len(), before);
    assert!(entries(&f, "conversation_returned").is_empty());
    assert!(f.supervisor.cancelled.lock().unwrap().is_empty());
}

// Row: the held run cannot be resumed with the person's text → message kept; the conversation
// returns with `AgentRunEnded`; OH_DEPENDENCY_FAILED logged.
// spec: ordin-desktop/components/OrdinHost#OH-DC-3
#[cfg(feature = "authoring")]
#[tokio::test]
async fn row_held_run_cannot_be_resumed() {
    init_logging();
    let (f, _, held_run) = held().await;
    f.f.once("supervisor.resume_with_decision", "SUP_RUN_ENDED", false);
    f.say("Start with the letters it drafts.", vec![]).await;
    assert!(f.host.held(f.ws).is_none());
    assert!(!f.host.person_turn(held_run));
    let returned = entries(&f, "conversation_returned");
    assert_eq!(returned.len(), 1);
    assert_eq!(returned[0]["reason"], "agent_run_ended");
    assert!(messages(&f).await.iter().any(
        |m| m.author == MessageAuthor::Person && m.text == "Start with the letters it drafts."
    ));
    assert!(!log_lines("ordin_host.held_run_not_resumed").is_empty());
}

// ---------------------------------------------------------------- behaviour

// OH-DC-5: **Back to Ordin** returns with `PersonAction`, cancelling the held run.
// spec: ordin-desktop/components/OrdinHost#OH-DC-5
#[cfg(feature = "authoring")]
#[tokio::test]
async fn back_to_ordin_returns_the_conversation() {
    let (f, ordin_run, held_run) = held().await;
    let held_changed = |f: &Fixture| -> Vec<serde_json::Value> {
        f.journal
            .events
            .lock()
            .unwrap()
            .iter()
            .filter(|(kind, _)| kind == "conversation_held_changed")
            .map(|(_, data)| data.clone())
            .collect()
    };
    // SVC-AB-3: the hand-over named the agent.
    assert_eq!(held_changed(&f)[0]["agent_name"], "Agent builder");
    f.host.return_to_ordin(f.ws).await.expect("returned");
    // spec: ordin-desktop/components/ServiceApi#SVC-AB-3
    let last = held_changed(&f)
        .last()
        .cloned()
        .expect("an event on return");
    assert!(last.get("agent_name").is_none(), "{last}");
    assert_eq!(last["workspace_id"], f.ws.to_string());
    assert!(f.supervisor.cancelled.lock().unwrap().contains(&held_run));
    assert_eq!(
        entries(&f, "conversation_returned")[0]["reason"],
        "person_action"
    );
    assert!(turns_to(&f, ordin_run)
        .iter()
        .any(|t| t == "The person was talking to Agent builder. Saved: nothing."));
    // The person's messages go to Ordin again once the conversation is back.
    f.say("What next?", vec![]).await;
    let supervisor = f.supervisor.clone();
    assert!(
        eventually(|| supervisor
            .turns
            .lock()
            .unwrap()
            .iter()
            .any(|(r, t)| *r == ordin_run && t == "What next?"))
        .await
    );
}

// OH-DC-5: the agent's run ending with a final message returns with `AgentFinished`, naming what
// it saved.
// spec: ordin-desktop/components/OrdinHost#OH-DC-5
#[cfg(feature = "authoring")]
#[tokio::test]
async fn the_agent_finishing_returns_the_conversation() {
    let (f, ordin_run, held_run) = held().await;
    f.journal
        .artefact_names
        .lock()
        .unwrap()
        .push("supplier-letters/description.md".to_owned());
    f.supervisor.end_with(
        held_run,
        RunEnd {
            reason: RunEndReason::Completed,
            final_message: Some("The description is saved.".to_owned()),
            artefacts: vec![],
        },
    );
    let journal = f.journal.clone();
    assert!(
        eventually(|| journal
            .entries
            .lock()
            .unwrap()
            .iter()
            .any(|e| e.kind == "conversation_returned"))
        .await
    );
    assert!(f.host.held(f.ws).is_none());
    let returned = entries(&f, "conversation_returned");
    assert_eq!(returned[0]["reason"], "agent_finished");
    assert!(!f.supervisor.cancelled.lock().unwrap().contains(&held_run));
    let supervisor = f.supervisor.clone();
    assert!(
        eventually(|| supervisor.turns.lock().unwrap().iter().any(|(r, t)| *r == ordin_run
            && t == "The person was talking to Agent builder. The description is saved. Saved: supplier-letters/description.md."))
        .await,
        "{:?}",
        turns_to(&f, ordin_run)
    );
}

// OH-DC-7: a crew never holds the conversation.
// spec: ordin-desktop/components/OrdinHost#OH-DC-7
#[cfg(feature = "authoring")]
#[tokio::test]
async fn hand_to_agent_is_refused_inside_a_crew_run() {
    let f = fixture().await;
    let builder = installed(&f, "Agent builder", true);
    f.open().await;
    if let Some(conv) = crate::host::lock(&f.host.state).convs.get_mut(&f.ws) {
        conv.pending = Some(crate::host::Pending {
            expect: crate::host::Expect::Round,
            got: crate::host::PendingCalls::default(),
        });
    }
    let refused = f
        .tool(
            "hand_to_agent",
            json!({ "agent": builder.agent_instance_id.to_string(), "brief": BRIEF }),
        )
        .await
        .expect_err("refused inside a crew run");
    assert_eq!(refused.code, "OH_INPUT_INVALID");
    assert!(f.host.held(f.ws).is_none());
}

// OH-DC-7: starting fresh while held returns the conversation first.
// spec: ordin-desktop/components/OrdinHost#OH-DC-7
#[cfg(feature = "authoring")]
#[tokio::test]
async fn starting_fresh_while_held_returns_first() {
    let (f, _, held_run) = held().await;
    f.host
        .start_fresh(f.ws, vec![])
        .await
        .expect("started fresh");
    assert!(f.host.held(f.ws).is_none());
    assert!(f.supervisor.cancelled.lock().unwrap().contains(&held_run));
    assert_eq!(
        entries(&f, "conversation_returned")[0]["reason"],
        "person_action"
    );
}

// OH-DC-7 and plan 44 Phase 5 *Risks*: the app quits mid-hold; on the next start `ordin_held` is
// read, its run is found ended, and the conversation returns with `AgentRunEnded`.
// spec: ordin-desktop/components/OrdinHost#OH-DC-7
#[cfg(feature = "authoring")]
#[tokio::test]
async fn restart_mid_hold_returns_with_agent_run_ended() {
    let (f, _, held_run) = held().await;
    let ws = f.ws;
    f.shutdown.cancel();
    f.host.background.cancel();
    let Fakes {
        journal,
        supervisor,
        ports,
        ..
    } = Fakes::new();
    let restarted = OrdinHost::with_ports(config(), policy(), ports, f.pool.clone());
    let shutdown = tokio_util::sync::CancellationToken::new();
    restarted
        .start(shutdown.clone())
        .await
        .expect("the host starts again");
    assert!(
        eventually(|| journal
            .entries
            .lock()
            .unwrap()
            .iter()
            .any(|e| e.kind == "conversation_returned"))
        .await
    );
    let returned: Vec<Value> = journal
        .entries
        .lock()
        .unwrap()
        .iter()
        .filter(|e| e.kind == "conversation_returned")
        .map(|e| e.data.clone())
        .collect();
    assert_eq!(returned[0]["reason"], "agent_run_ended");
    assert_eq!(returned[0]["run_id"], json!(held_run));
    assert!(restarted.held(ws).is_none());
    assert!(!restarted.person_turn(held_run));
    // The run had ended, so nothing was cancelled.
    assert!(supervisor.cancelled.lock().unwrap().is_empty());
    assert_eq!(f.count("SELECT count(*) FROM ordin_held").await, 0);
    shutdown.cancel();
    restarted.background.cancel();
}

// OH-DC-1: `hand_to_agent` is in Ordin's tool table only under the `authoring` switch.
// spec: ordin-desktop/components/OrdinHost#OH-DC-1
#[test]
fn hand_to_agent_is_offered_only_under_the_authoring_switch() {
    let listed = crate::tools::specs(None)
        .iter()
        .any(|s| s.name == "hand_to_agent");
    assert_eq!(listed, cfg!(feature = "authoring"));
}

// Data Model: the `ordin_messages` rebuild keeps every row on a populated copy, and the new
// author and table take rows.
// spec: ordin-desktop/components/OrdinHost#OH-DC-2
// spec: ordin-desktop/components/OrdinHost#OH-DC-3
#[tokio::test]
async fn migration_0005_keeps_every_row() {
    init_logging();
    let dir = TempDir::new();
    let store = ordin_journal::Datastore::open(DatastoreConfig::Sqlite {
        path: dir.0.join("data").join("journal.db"),
        backup_dir: dir.0.join("data").join("backups"),
    })
    .await
    .unwrap();
    let all = OrdinHost::migrations();
    let mut first = MigrationRegistry::new();
    first.register(MIGRATIONS).unwrap();
    first
        .register(ModuleMigrations {
            module: all.module,
            sqlite: &all.sqlite[..4],
            postgres: &[],
        })
        .unwrap();
    first
        .apply(&store, ApplyMode::ApplyPending)
        .await
        .expect("0001 to 0004");
    let pool = store.sqlite().cloned().unwrap();
    let ws = WorkspaceId::new();
    let conv = crate::ids::ConversationId::new();
    sqlx::query(
        "INSERT INTO ordin_conversations (id, workspace_id, run_id, state, started_at) \
         VALUES (?, ?, ?, 'current', '2026-12-01T10:00:00Z')",
    )
    .bind(conv.to_string())
    .bind(ws.to_string())
    .bind(RunId::new().to_string())
    .execute(&pool)
    .await
    .unwrap();
    for n in 1..=30i64 {
        let (author, kind, from_menu) = match n % 3 {
            0 => ("system", Some("slack_turn"), None),
            1 => ("person", None, Some("ask_about")),
            _ => ("ordin", None, None),
        };
        sqlx::query(
            "INSERT INTO ordin_messages (conversation_id, seq, author, kind, text, block_id, at, from_menu) \
             VALUES (?, ?, ?, ?, ?, NULL, '2026-12-01T10:30:00Z', ?)",
        )
        .bind(conv.to_string())
        .bind(n)
        .bind(author)
        .bind(kind)
        .bind(format!("message {n}"))
        .bind(from_menu)
        .execute(&pool)
        .await
        .unwrap();
    }
    for n in 0..6 {
        sqlx::query(
            "INSERT INTO ordin_blocks (block_id, conversation_id, workspace_id, author, body, waiting, closed, shown_at) \
             VALUES (?, ?, ?, 'ordin', '{}', ?, 0, '2026-12-01T10:30:00Z')",
        )
        .bind(ordin_types::BlockId::new().to_string())
        .bind(conv.to_string())
        .bind(ws.to_string())
        .bind(i64::from(n % 2 == 0))
        .execute(&pool)
        .await
        .unwrap();
    }
    type Row = (i64, String, Option<String>, String, Option<String>);
    let read = |pool: sqlx::SqlitePool| async move {
        sqlx::query_as::<_, Row>(
            "SELECT seq, author, kind, text, from_menu FROM ordin_messages ORDER BY seq",
        )
        .fetch_all(&pool)
        .await
        .unwrap()
    };
    let blocks = |pool: sqlx::SqlitePool| async move {
        sqlx::query_as::<_, (String, String, i64)>(
            "SELECT block_id, author, waiting FROM ordin_blocks ORDER BY block_id",
        )
        .fetch_all(&pool)
        .await
        .unwrap()
    };
    let before = read(pool.clone()).await;
    let blocks_before = blocks(pool.clone()).await;
    let mut second = MigrationRegistry::new();
    second.register(MIGRATIONS).unwrap();
    second.register(all).unwrap();
    second
        .apply(&store, ApplyMode::ApplyPending)
        .await
        .expect("0005_direct_conversation");
    assert_eq!(read(pool.clone()).await, before);
    assert_eq!(blocks(pool.clone()).await, blocks_before);
    let count = |sql: &'static str| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, i64>(sql)
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    assert_eq!(count("SELECT count(*) FROM ordin_messages").await, 30);
    assert_eq!(
        count("SELECT count(*) FROM ordin_messages WHERE agent_name IS NOT NULL").await,
        0
    );
    assert_eq!(
        count("SELECT count(*) FROM pragma_foreign_key_check").await,
        0
    );
    // The rebuilt table takes an agent's message, with its name; a name on any other author is
    // refused.
    sqlx::query(
        "INSERT INTO ordin_messages (conversation_id, seq, author, text, at, agent_name) \
         VALUES (?, 31, 'agent', 'Which section next?', '2026-12-01T11:00:00Z', 'Agent builder')",
    )
    .bind(conv.to_string())
    .execute(&pool)
    .await
    .expect("an agent's message");
    assert!(sqlx::query(
        "INSERT INTO ordin_messages (conversation_id, seq, author, text, at, agent_name) \
         VALUES (?, 32, 'ordin', 'Done.', '2026-12-01T11:00:00Z', 'Agent builder')",
    )
    .bind(conv.to_string())
    .execute(&pool)
    .await
    .is_err());
    sqlx::query(
        "INSERT INTO ordin_held (workspace_id, agent_instance_id, agent_name, run_id, since) \
         VALUES (?, ?, 'Agent builder', ?, '2026-12-01T11:00:00Z')",
    )
    .bind(ws.to_string())
    .bind(AgentInstanceId::new().to_string())
    .bind(RunId::new().to_string())
    .execute(&pool)
    .await
    .expect("a held conversation");
    assert!(sqlx::query(
        "INSERT INTO ordin_held (workspace_id, agent_instance_id, agent_name, run_id, since) \
         VALUES (?, ?, 'Agent builder', ?, '2026-12-01T11:00:00Z')",
    )
    .bind(ws.to_string())
    .bind(AgentInstanceId::new().to_string())
    .bind(RunId::new().to_string())
    .execute(&pool)
    .await
    .is_err());
}

// ---------------------------------------------------------------- the agent builder's acceptance

// OH-DC-10: who holds the conversation is read, and nothing changes by reading it.
// spec: ordin-desktop/components/OrdinHost#OH-DC-10
#[cfg(feature = "authoring")]
#[tokio::test]
async fn held_conversation_names_the_agent_until_it_returns() {
    let (f, _, _) = held().await;
    let held = f.host.held_conversation(f.ws).expect("held");
    assert_eq!(held.agent_name, "Agent builder");
    assert_eq!(f.host.held_conversation(f.ws), Some(held));
    f.host.return_to_ordin(f.ws).await.expect("returned");
    assert!(f.host.held_conversation(f.ws).is_none());
    assert!(f.host.held_conversation(WorkspaceId::new()).is_none());
}

// Criterion 1 (hand-over), journey through Ordin's tool and the held run: one hand-over message,
// then the builder's first question labelled with its name; the journal's hand-over names the
// builder's instance. Ordin choosing the builder for "interview me about my role" is the
// coordinator evaluation `hands-over-to-the-agent-builder.yaml`; here its tool call stands for it.
// spec: ordin-desktop/components/OrdinHost#OH-DC-1
// spec: ordin-desktop/components/OrdinHost#OH-DC-2
// spec: ordin-desktop/components/OrdinHost#OH-DC-3
#[cfg(feature = "authoring")]
#[tokio::test]
async fn criterion_01_hand_over_then_the_builders_first_question_by_name() {
    let f = fixture().await;
    let builder = installed(&f, "Agent builder", true);
    f.open().await;
    f.tool(
        "hand_to_agent",
        json!({ "agent": builder.agent_instance_id.to_string(), "brief": BRIEF }),
    )
    .await
    .expect("handed over");
    let held_run = *f.supervisor.task_runs.lock().unwrap().last().unwrap();
    f.supervisor.pause(held_run, "What is the role called?");
    assert!(agent_said(&f, Some("What is the role called?")).await);
    let shown = messages(&f).await;
    let starts: Vec<_> = shown
        .iter()
        .filter(|m| m.kind == Some(MessageKind::DirectStart))
        .collect();
    assert_eq!(starts.len(), 1, "one hand-over message");
    let start_at = shown
        .iter()
        .position(|m| m.kind == Some(MessageKind::DirectStart));
    let question_at = shown.iter().position(|m| m.author == MessageAuthor::Agent);
    assert!(start_at < question_at, "the hand-over comes first");
    let question = &shown[question_at.unwrap()];
    assert_eq!(question.agent_name.as_deref(), Some("Agent builder"));
    let handed = entries(&f, "conversation_handed");
    assert_eq!(handed.len(), 1);
    assert_eq!(
        handed[0]["agent_instance_id"],
        json!(builder.agent_instance_id)
    );
}

// Criterion 2 (no answering for the person): with answering on, the builder's question reaches the
// person, Ordin answers nothing and the held run is sent nothing.
// spec: ordin-desktop/components/OrdinHost#OH-DC-4
#[cfg(feature = "authoring")]
#[tokio::test]
async fn criterion_02_no_answer_for_the_person_while_the_builder_holds_the_conversation() {
    let (f, _, held_run) = held().await;
    *f.workspaces.principles.lock().unwrap() = Some(ordin_workspaces::WorkspacePrinciples {
        workspace_id: f.ws,
        principles: vec!["Keep it short".to_owned()],
        boundaries: vec![],
        autonomy_on: true,
        changed_at: None,
    });
    for question in ["Which section next?", "Who reads its reports?"] {
        f.supervisor.pause(held_run, question);
        assert!(agent_said(&f, Some(question)).await);
    }
    settle().await;
    assert!(entries(&f, "task_autonomous_choice").is_empty());
    assert!(entries(&f, "task_paused").is_empty());
    assert!(
        turns_to(&f, held_run).is_empty(),
        "the answer count stays 0"
    );
}

// Criterion 3 (return): by the person's action, and by a message asking for Ordin at a later turn,
// control returns; Ordin's next turn is a summary of at most 1,000 characters naming the saved
// description, and carries none of the conversation's words.
// spec: ordin-desktop/components/OrdinHost#OH-DC-5
// spec: ordin-desktop/components/OrdinHost#OH-DC-12
#[cfg(feature = "authoring")]
#[tokio::test]
async fn criterion_03_return_by_action_or_by_asking_for_ordin_with_a_summary() {
    for by_phrase in [false, true] {
        let (f, ordin_run, held_run) = held().await;
        *f.journal.artefact_names.lock().unwrap() =
            vec!["Release manager.role-description.md".to_owned()];
        agent_replies(&f, held_run, "The identity section is done.");
        f.say("It ships the monthly release.", vec![]).await;
        assert!(agent_said(&f, Some("The identity section is done.")).await);
        if by_phrase {
            f.say("ordin", vec![]).await;
        } else {
            f.host.return_to_ordin(f.ws).await.expect("returned");
        }
        assert!(f.host.held_conversation(f.ws).is_none());
        let turn = turns_to(&f, ordin_run)
            .into_iter()
            .find(|t| t.starts_with("The person was talking to Agent builder."))
            .expect("Ordin's return turn");
        assert!(turn.chars().count() <= 1_100, "{turn}");
        assert!(
            turn.ends_with("Saved: Release manager.role-description.md."),
            "{turn}"
        );
        assert!(
            !turn.contains("It ships the monthly release."),
            "no transcript"
        );
        let reason = if by_phrase {
            "person_phrase"
        } else {
            "person_action"
        };
        assert_eq!(entries(&f, "conversation_returned")[0]["reason"], reason);
    }
}

// OH-DC-14: the held conversation's task is a conversation, so its run pauses after each turn
// instead of ending; a task handed out with `delegate` is not.
// spec: ordin-desktop/components/OrdinHost#OH-DC-14
#[cfg(feature = "authoring")]
#[tokio::test]
async fn the_held_conversations_task_is_a_conversation() {
    let (f, _ordin_run, _held_run) = held().await;
    let tasks = f.supervisor.tasks.lock().unwrap();
    let (task, ..) = tasks.last().expect("the held run's task");
    assert!(task.conversation);
    assert!(tasks.iter().rev().skip(1).all(|(t, ..)| !t.conversation));
}

// 0006 keeps every row with its agent's name, and takes a message of 16,384 characters.
// spec: ordin-desktop/components/OrdinHost#OH-ANS-4
#[tokio::test]
async fn migration_0006_keeps_every_row_and_takes_longer_messages() {
    init_logging();
    let dir = TempDir::new();
    let store = ordin_journal::Datastore::open(DatastoreConfig::Sqlite {
        path: dir.0.join("data").join("journal.db"),
        backup_dir: dir.0.join("data").join("backups"),
    })
    .await
    .unwrap();
    let all = OrdinHost::migrations();
    let mut first = MigrationRegistry::new();
    first.register(MIGRATIONS).unwrap();
    first
        .register(ModuleMigrations {
            module: all.module,
            sqlite: &all.sqlite[..5],
            postgres: &[],
        })
        .unwrap();
    first
        .apply(&store, ApplyMode::ApplyPending)
        .await
        .expect("0001 to 0005");
    let pool = store.sqlite().cloned().unwrap();
    let conv = crate::ids::ConversationId::new();
    sqlx::query(
        "INSERT INTO ordin_conversations (id, workspace_id, run_id, state, started_at) \
         VALUES (?, ?, ?, 'current', '2026-12-30T10:00:00Z')",
    )
    .bind(conv.to_string())
    .bind(WorkspaceId::new().to_string())
    .bind(RunId::new().to_string())
    .execute(&pool)
    .await
    .unwrap();
    let insert = |seq: i64, author: &'static str, agent: Option<&'static str>, chars: usize| {
        sqlx::query(
            "INSERT INTO ordin_messages (conversation_id, seq, author, text, at, agent_name) \
             VALUES (?, ?, ?, ?, '2026-12-30T10:30:00Z', ?)",
        )
        .bind(conv.to_string())
        .bind(seq)
        .bind(author)
        .bind("é".repeat(chars))
        .bind(agent)
    };
    insert(1, "person", None, 8_000)
        .execute(&pool)
        .await
        .unwrap();
    insert(2, "agent", Some("Agent builder"), 10)
        .execute(&pool)
        .await
        .unwrap();
    assert!(
        insert(3, "person", None, 8_001)
            .execute(&pool)
            .await
            .is_err(),
        "0005 refuses it"
    );
    type Row = (i64, String, String, String, Option<String>);
    let read = |pool: sqlx::SqlitePool| async move {
        sqlx::query_as::<_, Row>(
            "SELECT seq, author, text, at, agent_name FROM ordin_messages ORDER BY seq",
        )
        .fetch_all(&pool)
        .await
        .unwrap()
    };
    let before = read(pool.clone()).await;
    let mut second = MigrationRegistry::new();
    second.register(MIGRATIONS).unwrap();
    second.register(all).unwrap();
    second
        .apply(&store, ApplyMode::ApplyPending)
        .await
        .expect("0006_longer_messages");
    assert_eq!(read(pool.clone()).await, before);
    insert(3, "person", None, 16_384)
        .execute(&pool)
        .await
        .expect("a longer message");
    assert!(insert(4, "person", None, 16_385)
        .execute(&pool)
        .await
        .is_err());
}
