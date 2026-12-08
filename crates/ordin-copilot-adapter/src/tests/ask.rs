//! One question with no tools (CPA-ASK-1 to CPA-ASK-3): the Gherkin scenarios and the rules, over
//! the scripted `CopilotPort`.

use std::sync::atomic::Ordering;
use std::time::Duration;

use ordin_runtime_adapter::{
    AdapterContext, AdapterError, AskAnswer, AskOnce, ModelLevel, RuntimeAdapter,
};
use tokio_util::sync::CancellationToken;

use super::support::*;
use crate::ask::{remove_session_leftovers, NO_TOOLS};
use crate::port::{CopilotEvent, GateAnswer};
use crate::testkit::ScriptedCopilotPort;

fn question(max: u32) -> AskOnce {
    AskOnce {
        level: ModelLevel::Smaller,
        instructions: "Name the subject.".into(),
        input: "REQUEST:\nThe Acme agreement".into(),
        max_answer_chars: max,
    }
}

fn ctx_within(within: Duration) -> AdapterContext {
    AdapterContext {
        correlation_id: "ask:test".to_owned(),
        deadline: std::time::Instant::now() + within,
        cancel: CancellationToken::new(),
    }
}

fn offered() -> Harness {
    let h = Harness::new();
    h.adapter.offer_ask();
    h
}

/// Asks in the background; the test answers as the CLI would once the session exists.
fn ask_in_background(
    h: &Harness,
    within: Duration,
    max: u32,
) -> tokio::task::JoinHandle<Result<AskAnswer, AdapterError>> {
    let adapter = h.adapter.clone_for_test();
    tokio::spawn(async move { adapter.ask_once(&ctx_within(within), question(max)).await })
}

async fn session(h: &Harness) -> String {
    poll("the session", || {
        (!h.script().sent_texts().is_empty()).then(|| "sess_1".to_owned())
    })
    .await
}

// spec: ordin-desktop/components/CopilotLocalAdapter#SA-ASK-02
#[tokio::test]
async fn on_since_the_spike_confirmed_it() {
    // No `offer_ask`: the compiled switch alone offers the verb.
    let h = Harness::new();
    let asking = ask_in_background(&h, Duration::from_secs(10), 600);
    let session_id = session(&h).await;
    h.script().emit(
        &session_id,
        CopilotEvent::TurnEnded {
            final_text: Some("Acme".into()),
        },
    );
    assert_eq!(asking.await.unwrap().expect("an answer").text, "Acme");
}

/// A home holding the saved state of this ask's session and of another session.
fn state_with(ids: &[&str]) -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new();
    let state = dir.0.join(".copilot").join("session-state");
    let locks = state.join(".session-operation-locks");
    std::fs::create_dir_all(&locks).unwrap();
    for id in ids {
        std::fs::create_dir_all(state.join(id).join("inner")).unwrap();
        std::fs::write(state.join(id).join("inner").join("events.jsonl"), "{}").unwrap();
        std::fs::write(locks.join(format!("{id}.lock")), "").unwrap();
    }
    (dir, state)
}

// spec: ordin-desktop/components/CopilotLocalAdapter#CPA-ASK-3
#[test]
fn the_sessions_leftovers_are_removed_and_no_others() {
    let (_dir, state) = state_with(&["sess_1", "sess_other"]);
    remove_session_leftovers(&state, "sess_1");
    assert!(!state.join("sess_1").exists());
    assert!(!state.join(".session-operation-locks/sess_1.lock").exists());
    assert!(state.join("sess_other/inner/events.jsonl").exists());
    assert!(state
        .join(".session-operation-locks/sess_other.lock")
        .exists());
    assert!(state.join(".session-operation-locks").is_dir());
}

// spec: ordin-desktop/components/CopilotLocalAdapter#CPA-ASK-3
#[test]
fn missing_leftovers_are_fine() {
    let (_dir, state) = state_with(&["sess_other"]);
    remove_session_leftovers(&state, "sess_1");
    remove_session_leftovers(&state.join("absent"), "sess_1");
    assert!(state.join("sess_other").exists());
    assert!(state
        .join(".session-operation-locks/sess_other.lock")
        .exists());
}

// spec: ordin-desktop/components/CopilotLocalAdapter#CPA-ASK-3
#[test]
fn an_id_that_is_not_a_plain_name_removes_nothing() {
    let (_dir, state) = state_with(&["sess_other"]);
    for id in [
        "",
        ".",
        "..",
        "../session-state",
        "sess_other/inner",
        "a\\b",
    ] {
        remove_session_leftovers(&state, id);
    }
    assert!(state.join("sess_other/inner/events.jsonl").exists());
    assert!(state
        .join(".session-operation-locks/sess_other.lock")
        .exists());
}

// spec: ordin-desktop/components/CopilotLocalAdapter#CPA-ASK-1
// spec: ordin-desktop/components/CopilotLocalAdapter#CPA-ASK-3
#[tokio::test]
async fn happy_path_an_answer() {
    let h = offered();
    let asking = ask_in_background(&h, Duration::from_secs(10), 5);
    let session_id = session(&h).await;
    h.script().emit(
        &session_id,
        CopilotEvent::AssistantText {
            text: "thinking".into(),
        },
    );
    h.script().emit(
        &session_id,
        CopilotEvent::TurnEnded {
            final_text: Some("  Acme agreement  ".into()),
        },
    );
    let answer = asking.await.unwrap().expect("an answer");
    assert_eq!(answer.text, "Acme ", "cut to max_answer_chars");

    let created = h.script().created.lock().unwrap().clone();
    assert_eq!(created.len(), 1);
    assert_eq!(
        created[0].0, None,
        "Smaller maps to Copilot's automatic selection"
    );
    assert_eq!(created[0].1, serde_json::json!({}), "no MCP server");
    let gates = h.script().gates(&session_id).unwrap();
    assert!(gates.host_tools.is_empty(), "no declared tool");
    assert_eq!(
        h.script().sent_texts(),
        vec!["Name the subject.\n\nREQUEST:\nThe Acme agreement".to_owned()]
    );
    // The working folder is a new empty folder, not the agent folder, removed afterwards.
    let started = h.script().started.lock().unwrap().clone();
    assert_eq!(started.len(), 1);
    let folder = started[0].working_folder.clone();
    assert!(folder
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("ordin-ask-"));
    poll("the server stopped and the folder removed", || {
        (h.script().stopped.load(Ordering::SeqCst) == 1 && !folder.exists()).then_some(())
    })
    .await;
    assert_eq!(
        h.script().aborted.load(Ordering::SeqCst),
        1,
        "the session is ended"
    );
    expect_log(&["adapter.ask_once", "copilot_cli"]).await;
}

// spec: ordin-desktop/components/CopilotLocalAdapter#CPA-ASK-2
#[tokio::test]
async fn edge_the_model_tries_a_tool() {
    let h = offered();
    let asking = ask_in_background(&h, Duration::from_secs(10), 600);
    let session_id = session(&h).await;
    let gates = h.script().gates(&session_id).unwrap();
    let refused = GateAnswer::Deny {
        reason: NO_TOOLS.to_owned(),
    };
    for gate in [&gates.permission, &gates.pre_tool_use] {
        assert_eq!(
            gate.decide("glob", serde_json::json!({"pattern": "**"}), None)
                .await,
            refused
        );
    }
    // Nothing reached the hook relay or the Rules Engine: the session is not a run.
    assert!(h.hooks.messages().is_empty());
    h.script().emit(
        &session_id,
        CopilotEvent::TurnEnded {
            final_text: Some("Acme".into()),
        },
    );
    assert_eq!(asking.await.unwrap().unwrap().text, "Acme");
}

// spec: ordin-desktop/components/CopilotLocalAdapter#CPA-ASK-3
#[tokio::test]
async fn error_past_the_deadline() {
    let h = offered();
    let began = std::time::Instant::now();
    let error = h
        .adapter
        .ask_once(&ctx_within(Duration::from_millis(300)), question(600))
        .await
        .expect_err("no answer in time");
    assert!(matches!(error, AdapterError::Unreachable), "{error:?}");
    assert!(began.elapsed() < Duration::from_secs(3));
    assert_eq!(
        h.script().aborted.load(Ordering::SeqCst),
        1,
        "the session is ended"
    );
    poll("the server stopped", || {
        (h.script().stopped.load(Ordering::SeqCst) == 1).then_some(())
    })
    .await;
}

// spec: ordin-desktop/components/CopilotLocalAdapter#CPA-ASK-3
#[tokio::test]
async fn a_signed_out_cli_is_signed_out() {
    let h = Harness::with(ScriptedCopilotPort::default(), |_| {});
    h.adapter.offer_ask();
    let error = h
        .adapter
        .ask_once(&ctx_within(Duration::from_secs(10)), question(600))
        .await
        .expect_err("signed out");
    assert!(matches!(error, AdapterError::SignedOut), "{error:?}");
    assert!(h.script().created.lock().unwrap().is_empty());
}

// spec: ordin-desktop/components/CopilotLocalAdapter#CPA-ASK-3
#[tokio::test]
async fn a_session_error_is_unreachable() {
    let h = offered();
    let asking = ask_in_background(&h, Duration::from_secs(10), 600);
    let session_id = session(&h).await;
    h.script().emit(
        &session_id,
        CopilotEvent::Error {
            message: "model failed".into(),
        },
    );
    let error = asking.await.unwrap().expect_err("an error");
    assert!(matches!(error, AdapterError::Unreachable), "{error:?}");
}

#[tokio::test]
async fn a_question_out_of_bounds_is_refused() {
    let h = offered();
    let error = h
        .adapter
        .ask_once(&ctx_within(Duration::from_secs(10)), question(0))
        .await
        .expect_err("refused");
    assert!(
        matches!(error, AdapterError::InvalidRequest { .. }),
        "{error:?}"
    );
    assert!(h.script().started.lock().unwrap().is_empty());
}
