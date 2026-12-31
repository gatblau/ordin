//! The one question goes to a harness that can answer it (SessionSupervisor.md SUP-ASK-6): the
//! Gherkin scenarios and the Error Table rows, with two fake local adapters.

mod support;

use std::time::Duration;

use ordin_runtime_adapter::{
    AdapterError, AdapterKind, AdapterVerb, AskAnswer, AskOnce, ModelLevel,
};
use ordin_session_supervisor::{ProgramKind, SupervisorError};
use ordin_types::WorkspaceId;
use support::*;

fn question() -> AskOnce {
    AskOnce {
        level: ModelLevel::Smaller,
        instructions: "Name the subject.".into(),
        input: "REQUEST:\nThe Acme agreement".into(),
        max_answer_chars: 600,
    }
}

/// A desktop whose local harness is the Copilot command line, which does not offer Ask; the
/// harness's `local` adapter is Claude Code, the other local harness.
async fn copilot_first() -> (Harness, std::sync::Arc<TestAdapter>) {
    let mut cfg = config(ProgramKind::Desktop, "desktop");
    cfg.local_adapter = AdapterKind::CopilotLocal;
    let h = Harness::with(cfg).await;
    let copilot = TestAdapter::new(AdapterKind::CopilotLocal, &[], h.calls.clone());
    h.sup.register_adapter(copilot.clone()).unwrap();
    (h, copilot)
}

async fn ask(h: &Harness) -> Result<AskAnswer, SupervisorError> {
    h.sup
        .ask_once(WorkspaceId::new(), question(), Duration::from_secs(10))
        .await
}

// spec: ordin-desktop/components/SessionSupervisor#SUP-ASK-6
#[tokio::test]
async fn happy_path_claude_code_answers_for_copilot() {
    let (h, copilot) = copilot_first().await;
    *h.local.ask_answer.lock().unwrap() = Some(Ok(AskAnswer {
        text: "Acme agreement".into(),
    }));
    let answer = ask(&h).await.expect("Claude Code answers");
    assert_eq!(answer.text, "Acme agreement");
    assert_eq!(copilot.asks.lock().unwrap().len(), 1);
    let asked = h.local.asks.lock().unwrap().clone();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].input, question().input);
}

// spec: ordin-desktop/components/SessionSupervisor#SUP-ASK-6
#[tokio::test]
async fn error_no_harness_can_answer() {
    let (h, _copilot) = copilot_first().await;
    *h.local.ask_answer.lock().unwrap() = Some(Err(AdapterError::SignedOut));
    let began = std::time::Instant::now();
    let error = ask(&h).await.expect_err("nobody answers");
    assert!(
        matches!(
            error,
            SupervisorError::Adapter(AdapterError::VerbNotOffered {
                verb: AdapterVerb::Ask
            })
        ),
        "{error:?}"
    );
    assert!(began.elapsed() < Duration::from_secs(1), "returned at once");
}

// spec: ordin-desktop/components/SessionSupervisor#SUP-ASK-6
#[tokio::test]
async fn a_signed_out_first_harness_falls_back_too() {
    let h = Harness::desktop().await;
    let copilot = TestAdapter::new(AdapterKind::CopilotLocal, &[], h.calls.clone());
    h.sup.register_adapter(copilot.clone()).unwrap();
    *h.local.ask_answer.lock().unwrap() = Some(Err(AdapterError::SignedOut));
    *copilot.ask_answer.lock().unwrap() = Some(Ok(AskAnswer {
        text: "From Copilot".into(),
    }));
    assert_eq!(ask(&h).await.unwrap().text, "From Copilot");
}

// spec: ordin-desktop/components/SessionSupervisor#SUP-ASK-6
#[tokio::test]
async fn the_other_harness_not_installed_keeps_the_first_error() {
    let h = Harness::desktop().await;
    *h.local.ask_answer.lock().unwrap() = Some(Err(AdapterError::SignedOut));
    let error = ask(&h).await.expect_err("only Claude Code, signed out");
    assert!(
        matches!(error, SupervisorError::Adapter(AdapterError::SignedOut)),
        "{error:?}"
    );
}

// spec: ordin-desktop/components/SessionSupervisor#SUP-ASK-6
#[tokio::test]
async fn any_other_first_error_is_returned_without_a_second_try() {
    let (h, copilot) = copilot_first().await;
    *copilot.ask_answer.lock().unwrap() = Some(Err(AdapterError::Unreachable));
    *h.local.ask_answer.lock().unwrap() = Some(Ok(AskAnswer {
        text: "never".into(),
    }));
    let error = ask(&h).await.expect_err("unreachable stands");
    assert!(
        matches!(error, SupervisorError::Adapter(AdapterError::Unreachable)),
        "{error:?}"
    );
    assert!(h.local.asks.lock().unwrap().is_empty());
}

// spec: ordin-desktop/components/SessionSupervisor#SUP-ASK-6
#[tokio::test]
async fn the_second_harness_shares_the_ten_second_bound() {
    let (h, _copilot) = copilot_first().await;
    *h.local.ask_answer.lock().unwrap() = Some(Ok(AskAnswer {
        text: "late".into(),
    }));
    *h.local.ask_delay.lock().unwrap() = Some(Duration::from_secs(30));
    let began = std::time::Instant::now();
    let error = h
        .sup
        .ask_once(WorkspaceId::new(), question(), Duration::from_millis(300))
        .await
        .expect_err("past the bound");
    assert!(
        matches!(error, SupervisorError::Adapter(AdapterError::Deadline)),
        "{error:?}"
    );
    assert!(began.elapsed() < Duration::from_secs(2));
}
