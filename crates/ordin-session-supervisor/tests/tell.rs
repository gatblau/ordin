//! Feature: Tell a running run (SessionSupervisor.md SUP-TELL-1 to SUP-TELL-4).

mod support;

use ordin_runtime_adapter::{AdapterKind, AdapterVerb, PauseReason, RunEndReason, RunEvent};
use ordin_session_supervisor::{ProgramKind, SupervisorError};
use ordin_types::domain::runs::RunState;
use ordin_types::RunId;
use support::*;

async fn running(h: &Harness) -> RunId {
    let run = h.start_local(None).await;
    h.wait_state(run, RunState::Running).await;
    run
}

// Scenario: Happy path — the adapter is told (SUP-TELL-2)
// spec: ordin-desktop/components/SessionSupervisor#SUP-TELL-2
#[tokio::test]
async fn happy_path_the_adapter_is_told() {
    let h = Harness::desktop().await;
    let run = running(&h).await;
    h.sup.tell(run, "use casual").await.expect("told");
    assert_eq!(
        h.local.tells.lock().unwrap().as_slice(),
        &[(run, "use casual".to_owned())]
    );
    let told = h.entries(run, "run_told").await;
    assert_eq!(told.len(), 1);
    assert!(
        !told[0].to_string().contains("use casual"),
        "the journal holds run_told without the text"
    );
}

// Scenario: Error case — a paused run (SUP-TELL-2, SUP-TELL-3)
// Row: The run is paused or not live here
// spec: ordin-desktop/components/SessionSupervisor#SUP-TELL-3
#[tokio::test]
async fn error_a_paused_run_is_not_running() {
    let h = Harness::desktop().await;
    let run = running(&h).await;
    h.local.push(
        run,
        RunEvent::Paused {
            reason: PauseReason::Person {
                question: "Which file?".into(),
            },
        },
    );
    h.wait_state(run, RunState::Paused).await;
    let error = h.sup.tell(run, "the first").await.unwrap_err();
    assert!(matches!(error, SupervisorError::RunNotRunning), "{error:?}");
    assert_eq!(error.code(), "SUP_RUN_NOT_RUNNING");
    assert!(!error.retryable());
    assert!(h.local.tells.lock().unwrap().is_empty());
}

// Scenario: Error case — an adapter without tell (SUP-TELL-2)
// Row: Agent profile, or the adapter does not offer `Tell`
#[tokio::test]
async fn error_an_adapter_without_tell() {
    let h = Harness::desktop().await;
    let run = h.start_remote(AdapterKind::SlackThread).await;
    h.wait_state(run, RunState::Running).await;
    let error = h.sup.tell(run, "use casual").await.unwrap_err();
    assert!(
        matches!(error, SupervisorError::VerbNotOffered(AdapterVerb::Tell)),
        "{error:?}"
    );
    assert_eq!(error.code(), "SUP_VERB_NOT_OFFERED");
}

// Row: Agent profile, or the adapter does not offer `Tell` (the agent profile)
#[tokio::test]
async fn error_the_agent_profile_offers_no_tell() {
    let h = Harness::agent(ProgramKind::AgentSingle, "runs-1").await;
    let error = h.sup.tell(RunId::new(), "use casual").await.unwrap_err();
    assert!(
        matches!(error, SupervisorError::VerbNotOffered(AdapterVerb::Tell)),
        "{error:?}"
    );
}

// Row: Text empty or over 4,000 characters
#[tokio::test]
async fn error_the_text_is_empty_or_too_long() {
    let h = Harness::desktop().await;
    let run = running(&h).await;
    for text in [String::new(), "x".repeat(4_001)] {
        let error = h.sup.tell(run, &text).await.unwrap_err();
        assert_eq!(error.code(), "SUP_TELL_TEXT_INVALID");
    }
    h.sup
        .tell(run, &"x".repeat(4_000))
        .await
        .expect("4,000 is allowed");
}

// Row: The run has ended
#[tokio::test]
async fn error_the_run_has_ended() {
    let h = Harness::desktop().await;
    let run = running(&h).await;
    h.local.end(run, RunEndReason::Completed, Some("done"));
    h.wait_state(run, RunState::Completed).await;
    let error = h.sup.tell(run, "too late").await.unwrap_err();
    assert!(matches!(error, SupervisorError::RunEnded), "{error:?}");
}

// SUP-TELL-2 (3): a run with no row is not found.
#[tokio::test]
async fn error_an_unknown_run_is_not_found() {
    let h = Harness::desktop().await;
    let error = h.sup.tell(RunId::new(), "hello").await.unwrap_err();
    assert!(matches!(error, SupervisorError::RunNotFound), "{error:?}");
}
