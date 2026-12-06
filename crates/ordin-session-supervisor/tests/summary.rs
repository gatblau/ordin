//! A task's summary and the one question (SessionSupervisor.md SUP-ASK-1 to SUP-ASK-5; D-SUM-1):
//! the Gherkin scenarios, the Error Table rows and the log line. This binary owns its process's log
//! subscriber.

mod support;

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use ordin_runtime_adapter::{AdapterError, AskAnswer, ModelLevel};
use ordin_types::domain::runs::{RunState, Task};
use ordin_types::RunId;
use ordin_usage_planner::WorkKind;
use support::*;
use tracing::field::{Field, Visit};
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::Layer;

fn lines() -> &'static Mutex<Vec<HashMap<String, String>>> {
    static LINES: OnceLock<Mutex<Vec<HashMap<String, String>>>> = OnceLock::new();
    LINES.get_or_init(|| Mutex::new(vec![]))
}

#[derive(Default)]
struct Fields(HashMap<String, String>);

impl Visit for Fields {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.0.insert(field.name().into(), value.into());
    }
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        self.0.insert(field.name().into(), format!("{value:?}"));
    }
}

struct Keep;

impl<S: tracing::Subscriber> Layer<S> for Keep {
    fn on_event(&self, event: &tracing::Event<'_>, _ctx: Context<'_, S>) {
        let mut fields = Fields::default();
        event.record(&mut fields);
        lines().lock().unwrap().push(fields.0);
    }
}

fn install() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        let _ = tracing::subscriber::set_global_default(tracing_subscriber::registry().with(Keep));
    });
}

/// The `supervisor.task_summary` line of `task`.
fn summary_line(task: &Task) -> HashMap<String, String> {
    let id = task.id.to_string();
    lines()
        .lock()
        .unwrap()
        .iter()
        .find(|l| {
            l.get("message").map(String::as_str) == Some("supervisor.task_summary")
                && l.get("task_id") == Some(&id)
        })
        .cloned()
        .expect("a supervisor.task_summary line")
}

const LONG_REQUEST: &str = "Please read the supplier agreement from Acme that I attached.\n\n\
List every clause about termination, liability caps and price changes.\n\n\
Then tell me which of them are risky for us compared with our standard terms.";

fn free_text(text: &str) -> Task {
    let mut t = task("unused");
    t.command = None;
    t.arguments = vec![];
    t.free_text = Some(text.into());
    t
}

fn answer(text: &str) -> Option<Result<AskAnswer, AdapterError>> {
    Some(Ok(AskAnswer { text: text.into() }))
}

async fn submit(h: &Harness, task: Task) -> RunId {
    h.sup
        .submit_task(task, WorkKind::Documents, true, None)
        .await
        .expect("submit")
}

async fn stored_summary(h: &Harness, run: RunId) -> Option<String> {
    h.sup.get(run).await.unwrap().task.unwrap().summary
}

// spec: ordin-desktop/components/SessionSupervisor#SUP-ASK-3
#[tokio::test]
async fn happy_path_a_long_request_gets_a_summary() {
    install();
    let h = Harness::desktop().await;
    *h.local.ask_answer.lock().unwrap() =
        answer(r#"{"summary": "Flag risky clauses in the Acme supply agreement"}"#);
    let task = free_text(LONG_REQUEST);
    let run = submit(&h, task.clone()).await;
    assert_eq!(
        stored_summary(&h, run).await.as_deref(),
        Some("Flag risky clauses in the Acme supply agreement")
    );
    h.wait_state(run, RunState::Running).await;
    let asks = h.local.asks.lock().unwrap().clone();
    assert_eq!(asks.len(), 1);
    assert_eq!(asks[0].level, ModelLevel::Smaller);
    assert_eq!(asks[0].max_answer_chars, 600);
    assert!(asks[0].input.starts_with("REQUEST:\n"));
    assert!(asks[0].input.contains("Acme"));
    let calls = h.calls.lock().unwrap().clone();
    let ask_at = calls.iter().position(|c| c == "ask_once").unwrap();
    let start_at = calls.iter().position(|c| c == "start").unwrap();
    assert!(ask_at < start_at, "asked before the run started: {calls:?}");
    let line = summary_line(&task);
    assert_eq!(line.get("outcome").map(String::as_str), Some("asked"));
}

// spec: ordin-desktop/components/SessionSupervisor#SUP-ASK-3
#[tokio::test]
async fn edge_a_short_request_is_not_asked_about() {
    install();
    let h = Harness::desktop().await;
    *h.local.ask_answer.lock().unwrap() = answer(r#"{"summary": "never used"}"#);
    let task = free_text("Summarise the contract");
    let run = submit(&h, task.clone()).await;
    assert_eq!(stored_summary(&h, run).await, None);
    assert!(h.local.asks.lock().unwrap().is_empty());
    assert_eq!(
        summary_line(&task).get("outcome").map(String::as_str),
        Some("short")
    );
}

// spec: ordin-desktop/components/SessionSupervisor#SUP-ASK-3
#[tokio::test]
async fn error_the_question_times_out() {
    install();
    let h = Harness::desktop().await;
    *h.local.ask_answer.lock().unwrap() = answer(r#"{"summary": "Too late"}"#);
    *h.local.ask_delay.lock().unwrap() = Some(Duration::from_secs(30));
    let task = free_text(LONG_REQUEST);
    let began = Instant::now();
    let run = submit(&h, task.clone()).await;
    let waited = began.elapsed();
    assert!(waited < Duration::from_secs(12), "waited {waited:?}");
    assert_eq!(stored_summary(&h, run).await, None);
    h.wait_state(run, RunState::Running).await;
    assert_eq!(
        summary_line(&task).get("outcome").map(String::as_str),
        Some("none")
    );
}

/// Error Table, row 1: the harness is signed out or offers no `Ask`.
// spec: ordin-desktop/components/SessionSupervisor#SUP-ASK-1
#[tokio::test]
async fn error_table_signed_out_or_no_ask_stores_no_summary() {
    install();
    for failure in [
        Some(Err(AdapterError::SignedOut)),
        Some(Err(AdapterError::Unreachable)),
        // The trait's default: VerbNotOffered { verb: Ask }.
        None,
    ] {
        let h = Harness::desktop().await;
        *h.local.ask_answer.lock().unwrap() = failure;
        let task = free_text(LONG_REQUEST);
        let run = submit(&h, task.clone()).await;
        assert_eq!(stored_summary(&h, run).await, None);
        h.wait_state(run, RunState::Running).await;
        assert_eq!(
            summary_line(&task).get("outcome").map(String::as_str),
            Some("none")
        );
    }
}

/// Error Table, row 2: an answer that is not a valid summary (SUP-ASK-4).
// spec: ordin-desktop/components/SessionSupervisor#SUP-ASK-4
#[tokio::test]
async fn error_table_an_invalid_answer_stores_no_summary() {
    install();
    let too_long = format!(r#"{{"summary": "{}"}}"#, "x".repeat(81));
    for text in [
        "Not JSON at all".to_owned(),
        too_long,
        r#"{"summary": "two\nlines"}"#.to_owned(),
        r#"{"summary": "   "}"#.to_owned(),
        r#"{"title": "no summary field"}"#.to_owned(),
    ] {
        let h = Harness::desktop().await;
        *h.local.ask_answer.lock().unwrap() = answer(&text);
        let run = submit(&h, free_text(LONG_REQUEST)).await;
        assert_eq!(stored_summary(&h, run).await, None, "answer {text:?}");
    }
}

/// The spike (SA-ASK-01) saw answers in a code fence and after other text: the last JSON object
/// with a summary is taken.
// spec: ordin-desktop/components/SessionSupervisor#SUP-ASK-4
#[tokio::test]
async fn happy_path_an_answer_in_a_fence_or_after_text_is_read() {
    install();
    for text in [
        "```json\n{\"summary\": \"Compare the three supplier quotes\"}\n```",
        "I could not do that.\n{\"summary\": \"Compare the three supplier quotes\"}",
    ] {
        let h = Harness::desktop().await;
        *h.local.ask_answer.lock().unwrap() = answer(text);
        let run = submit(&h, free_text(LONG_REQUEST)).await;
        assert_eq!(
            stored_summary(&h, run).await.as_deref(),
            Some("Compare the three supplier quotes")
        );
    }
}

// spec: ordin-desktop/components/SessionSupervisor#SUP-ASK-2
#[tokio::test]
async fn happy_path_a_given_summary_is_kept_and_not_asked_about() {
    install();
    let h = Harness::desktop().await;
    *h.local.ask_answer.lock().unwrap() = answer(r#"{"summary": "never used"}"#);
    let mut task = free_text(LONG_REQUEST);
    task.summary = Some("  Read Acme's supply agreement  ".into());
    let run = submit(&h, task.clone()).await;
    assert_eq!(
        stored_summary(&h, run).await.as_deref(),
        Some("Read Acme's supply agreement")
    );
    assert!(h.local.asks.lock().unwrap().is_empty());
    assert_eq!(
        summary_line(&task).get("outcome").map(String::as_str),
        Some("given")
    );
}

// spec: ordin-desktop/components/SessionSupervisor#SUP-ASK-2
#[tokio::test]
async fn edge_a_given_summary_that_fails_the_checks_is_dropped_not_refused() {
    install();
    let h = Harness::desktop().await;
    *h.local.ask_answer.lock().unwrap() = answer(r#"{"summary": "Flag risky Acme clauses"}"#);
    let mut task = free_text(LONG_REQUEST);
    task.summary = Some("x".repeat(81));
    let run = submit(&h, task).await;
    assert_eq!(
        stored_summary(&h, run).await.as_deref(),
        Some("Flag risky Acme clauses")
    );
    h.wait_state(run, RunState::Running).await;
}

/// SUP-ASK-5: the log line never holds the request or the summary.
// spec: ordin-desktop/components/SessionSupervisor#SUP-ASK-5
#[tokio::test]
async fn logging_the_summary_line_holds_no_text() {
    install();
    let h = Harness::desktop().await;
    *h.local.ask_answer.lock().unwrap() =
        answer(r#"{"summary": "Flag risky clauses in the Acme supply agreement"}"#);
    let task = free_text(LONG_REQUEST);
    submit(&h, task.clone()).await;
    let line = summary_line(&task);
    assert!(line.contains_key("ms"));
    let text = format!("{line:?}");
    assert!(!text.contains("Acme"), "{text}");
}
