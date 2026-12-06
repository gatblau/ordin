//! One question with no tools (RuntimeAdapterInterface.md RA-ASK-1 to RA-ASK-6): the scenarios of
//! *Feature: One question with no tools* and the failures RA-ASK-3 and RA-ASK-4 name, against the
//! fake `claude`.

use std::time::{Duration, Instant};

use ordin_runtime_adapter::{AdapterContext, AdapterError, AskOnce, ModelLevel, RuntimeAdapter};
use tokio_util::sync::CancellationToken;

use super::support::*;

fn question() -> AskOnce {
    AskOnce {
        level: ModelLevel::Smaller,
        instructions: "Answer with one JSON object {\"summary\": ...}.".into(),
        input: "REQUEST:\nRead the Acme supply agreement and flag risky clauses.".into(),
        max_answer_chars: 600,
    }
}

fn ctx_within(within: Duration) -> AdapterContext {
    AdapterContext {
        correlation_id: "ask-1".into(),
        deadline: std::time::Instant::now() + within,
        cancel: CancellationToken::new(),
    }
}

/// The fake's session part for an ask: it answers on standard output once standard input ends.
const ANSWER: &str = r#"cat >/dev/null; say '{"summary": "Flag risky Acme clauses"}'"#;

// spec: ordin-desktop/components/RuntimeAdapterInterface#RA-ASK-1
// spec: ordin-desktop/components/RuntimeAdapterInterface#RA-ASK-4
#[tokio::test]
async fn happy_path_an_answer() {
    let h = Harness::new();
    h.fake.script("session.sh", ANSWER);
    let answer = h
        .adapter()
        .ask_once(&ctx_within(Duration::from_secs(20)), question())
        .await
        .expect("an answer");
    assert_eq!(answer.text, r#"{"summary": "Flag risky Acme clauses"}"#);
    // Run once, at the Smaller model, with no tools, nothing of the person's own and no session.
    assert_eq!(h.fake.session_count(), 1);
    for wanted in [
        &["-p"][..],
        &["--model", "haiku"],
        &["--restricted"],
        &["--strict-mcp-config"],
        &["--tools", ""],
        &["--no-session-persistence"],
        &["--output-format", "text"],
    ] {
        assert!(
            h.fake.has_args(1, wanted),
            "missing {wanted:?} in {:?}",
            h.fake.args(1)
        );
    }
    for unwanted in ["--mcp-config", "--settings", "--session-id", "--resume"] {
        assert!(
            !h.fake.args(1).iter().any(|a| a == unwanted),
            "{unwanted} given"
        );
    }
    // The question went on standard input.
    assert_eq!(
        h.fake.stdin_lines(1).first().map(String::as_str),
        Some("Answer with one JSON object {\"summary\": ...}.")
    );
    // RA-ASK-2: run in a new empty folder that is gone afterwards.
    let cwd = std::fs::read_to_string(h.fake.root().join("cwd.1")).unwrap();
    let cwd = std::path::Path::new(cwd.trim());
    assert!(cwd
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("ordin-ask-"));
    assert!(!cwd.exists(), "the temporary folder is still there");
}

// spec: ordin-desktop/components/RuntimeAdapterInterface#RA-ASK-1
#[tokio::test]
async fn the_answer_is_cut_to_max_answer_chars() {
    let h = Harness::new();
    h.fake
        .script("session.sh", "cat >/dev/null; say '0123456789'");
    let mut req = question();
    req.max_answer_chars = 4;
    let answer = h
        .adapter()
        .ask_once(&ctx_within(Duration::from_secs(20)), req)
        .await
        .unwrap();
    assert_eq!(answer.text, "0123");
}

// spec: ordin-desktop/components/RuntimeAdapterInterface#RA-ASK-3
#[tokio::test]
async fn error_past_the_deadline() {
    let h = Harness::new();
    h.fake
        .script("session.sh", "cat >/dev/null; sleep 30; say late");
    let began = Instant::now();
    let failed = h
        .adapter()
        .ask_once(&ctx_within(Duration::from_millis(500)), question())
        .await;
    assert!(
        matches!(failed, Err(AdapterError::Unreachable)),
        "{failed:?}"
    );
    assert!(began.elapsed() < Duration::from_secs(5));
    // The process was ended.
    let pid: i32 = std::fs::read_to_string(h.fake.root().join("pid.1"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    poll("the harness process to end", || {
        let alive = std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        (!alive).then_some(())
    })
    .await;
}

// spec: ordin-desktop/components/RuntimeAdapterInterface#RA-ASK-3
#[tokio::test]
async fn error_cancelled() {
    let h = Harness::new();
    h.fake
        .script("session.sh", "cat >/dev/null; sleep 30; say late");
    let ctx = ctx_within(Duration::from_secs(20));
    let cancel = ctx.cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        cancel.cancel();
    });
    let failed = h.adapter().ask_once(&ctx, question()).await;
    assert!(
        matches!(failed, Err(AdapterError::Unreachable)),
        "{failed:?}"
    );
}

// spec: ordin-desktop/components/RuntimeAdapterInterface#RA-ASK-4
#[tokio::test]
async fn error_signed_out() {
    let h = Harness::new();
    h.fake.script("session.sh", "cat >/dev/null; exit 1");
    h.fake.script("auth.sh", r#"say '{"loggedIn":false}'"#);
    let failed = h
        .adapter()
        .ask_once(&ctx_within(Duration::from_secs(20)), question())
        .await;
    assert!(matches!(failed, Err(AdapterError::SignedOut)), "{failed:?}");
}

// spec: ordin-desktop/components/RuntimeAdapterInterface#RA-ASK-4
#[tokio::test]
async fn error_a_failed_run_while_signed_in_is_unreachable() {
    let h = Harness::new();
    h.fake.script("session.sh", "cat >/dev/null; exit 1");
    let failed = h
        .adapter()
        .ask_once(&ctx_within(Duration::from_secs(20)), question())
        .await;
    assert!(
        matches!(failed, Err(AdapterError::Unreachable)),
        "{failed:?}"
    );
}

// spec: ordin-desktop/components/RuntimeAdapterInterface#RA-ASK-1
#[tokio::test]
async fn error_a_question_outside_its_bounds_is_refused_before_any_run() {
    let h = Harness::new();
    let adapter = h.adapter();
    let mut empty = question();
    empty.input = String::new();
    let mut long = question();
    long.instructions = "x".repeat(4_001);
    let mut no_answer = question();
    no_answer.max_answer_chars = 0;
    for req in [empty, long, no_answer] {
        let failed = adapter
            .ask_once(&ctx_within(Duration::from_secs(20)), req)
            .await;
        assert!(
            matches!(&failed, Err(AdapterError::InvalidRequest { code }) if code == "RA_INPUT_TOO_LARGE"),
            "{failed:?}"
        );
    }
    assert_eq!(h.fake.session_count(), 0);
}

// spec: ordin-desktop/components/RuntimeAdapterInterface#RA-ASK-6
#[tokio::test]
async fn logging_never_the_question_or_the_answer() {
    let h = Harness::new();
    h.fake.script(
        "session.sh",
        r#"cat >/dev/null; say '{"summary": "Kestrel-ask-answer"}'"#,
    );
    let mut req = question();
    req.input = "REQUEST:\nKestrel-ask-question".into();
    h.adapter()
        .ask_once(&ctx_within(Duration::from_secs(20)), req)
        .await
        .unwrap();
    let lines = poll("the adapter.ask_once line", || {
        let lines = log_lines(&["adapter.ask_once", "claude_code"]);
        (!lines.is_empty()).then_some(lines)
    })
    .await;
    assert!(lines.iter().any(|l| l.contains("answer_chars")));
    assert!(log_lines(&["Kestrel-ask-question"]).is_empty());
    assert!(log_lines(&["Kestrel-ask-answer"]).is_empty());
}
