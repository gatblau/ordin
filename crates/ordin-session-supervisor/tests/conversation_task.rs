//! Feature: The task of a held conversation starts a conversation run (SessionSupervisor.md
//! SUP-DC-1).

mod support;

use ordin_types::domain::runs::RunState;
use ordin_usage_planner::WorkKind;
use support::*;

// spec: ordin-desktop/components/SessionSupervisor#SUP-DC-1
#[tokio::test]
async fn a_conversation_task_is_stored_and_starts_a_conversation_run() {
    let h = Harness::desktop().await;
    let mut held = task("build");
    held.conversation = true;
    let run = h
        .sup
        .submit_task(held, WorkKind::Documents, false, None)
        .await
        .expect("submit");
    h.wait_state(run, RunState::Running).await;
    let plain = h
        .sup
        .submit_task(task("review"), WorkKind::Documents, false, None)
        .await
        .expect("submit");
    h.wait_state(plain, RunState::Running).await;
    let starts = h.local.starts.lock().unwrap().clone();
    let of = |id| starts.iter().find(|s| s.run_id == id).expect("started");
    assert!(of(run).conversation);
    assert!(!of(plain).conversation);
    let stored = h.sup.get(run).await.expect("view").task.expect("a task");
    assert!(stored.conversation, "the column is read back");
}
