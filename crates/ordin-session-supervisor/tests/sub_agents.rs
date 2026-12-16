//! Feature: A parent waits for its sub-agents (SessionSupervisor.md SUP-SA-1 to SUP-SA-5, as
//! corrected 2026-12-16).

mod support;

use ordin_runtime_adapter::RunEndReason;
use ordin_types::domain::runs::RunState;
use ordin_types::RunId;
use ordin_usage_planner::WorkKind;
use support::*;

async fn parent_and_child(
    h: &Harness,
    parent_limits: Option<ordin_runtime_adapter::RunLimits>,
) -> (RunId, RunId) {
    let parent = h.start_local(parent_limits).await;
    h.wait_state(parent, RunState::Running).await;
    let mut delegated = task("review");
    delegated.delegated_by = Some(parent);
    let child = h
        .sup
        .submit_task(delegated, WorkKind::Documents, false, None)
        .await
        .expect("submit");
    h.wait_state(child, RunState::Running).await;
    (parent, child)
}

// Scenario: Happy path — the builder waits for its reviewer
// spec: ordin-desktop/components/SessionSupervisor#SUP-SA-1
// spec: ordin-desktop/components/SessionSupervisor#SUP-SA-2
#[tokio::test]
async fn happy_path_the_parent_waits_for_its_child() {
    let h = Harness::desktop().await;
    let (parent, child) = parent_and_child(&h, limits(3_600, None, 30)).await;
    assert_eq!(h.sup.children(parent).await.expect("children"), vec![child]);
    h.sup.set_waiting(parent, 1);
    assert_eq!(
        h.sup
            .get(parent)
            .await
            .expect("view")
            .waiting_for_sub_agents,
        1
    );
    // The idle timeout is 30 s, the shortest allowed; waiting suspends it.
    tokio::time::sleep(std::time::Duration::from_secs(32)).await;
    assert_eq!(
        h.sup.get(parent).await.expect("view").run.state,
        RunState::Running
    );
    h.local
        .end(child, RunEndReason::Completed, Some("All good."));
    h.wait_state(child, RunState::Completed).await;
    assert!(h.sup.children(parent).await.expect("children").is_empty());
    h.sup.clear_waiting(parent);
    assert_eq!(
        h.sup
            .get(parent)
            .await
            .expect("view")
            .waiting_for_sub_agents,
        0
    );
    let task = h.sup.get(child).await.expect("view").task.expect("a task");
    assert_eq!(task.delegated_by, Some(parent), "the link is stored");
}

// Scenario: Edge — the parent tries to finish first
// spec: ordin-desktop/components/SessionSupervisor#SUP-SA-3
#[tokio::test]
async fn edge_the_parent_tries_to_finish_first() {
    let h = Harness::desktop().await;
    let (parent, child) = parent_and_child(&h, None).await;
    assert!(!h.sup.end_allowed(parent).await);
    h.local.end(child, RunEndReason::Completed, None);
    h.wait_state(child, RunState::Completed).await;
    assert!(h.sup.end_allowed(parent).await);
    let lone = h.start_local(None).await;
    assert!(h.sup.end_allowed(lone).await, "no children, normal end");
}

// Scenario: Error — refused three times
// spec: ordin-desktop/components/SessionSupervisor#SUP-SA-3
// spec: ordin-desktop/components/SessionSupervisor#SUP-SA-4
#[tokio::test]
async fn error_refused_three_times() {
    let h = Harness::desktop().await;
    let (parent, child) = parent_and_child(&h, None).await;
    for _ in 0..3 {
        assert!(!h.sup.end_allowed(parent).await);
    }
    assert!(h.sup.end_allowed(parent).await, "the fourth end goes ahead");
    h.wait_state(child, RunState::Cancelled).await;
    let cancelled = h.entries(child, "sup_run_cancelled").await;
    assert_eq!(cancelled.len(), 1);
    assert!(cancelled[0].to_string().contains("parent_ended"));
}

// Scenario: Error — the parent reaches its time limit
// spec: ordin-desktop/components/SessionSupervisor#SUP-SA-4
#[tokio::test]
async fn error_the_parent_reaches_its_time_limit() {
    let h = Harness::desktop().await;
    let (parent, child) = parent_and_child(&h, limits(2, None, 600)).await;
    h.sup.set_waiting(parent, 1);
    h.wait_state(parent, RunState::StoppedAtLimit).await;
    h.wait_state(child, RunState::Cancelled).await;
    assert_eq!(h.entries(child, "sup_run_cancelled").await.len(), 1);
}

// Scenario: Edge — the parent is cancelled (and, after a restart, interrupted)
// spec: ordin-desktop/components/SessionSupervisor#SUP-SA-5
#[tokio::test]
async fn edge_a_cancelled_parent_takes_its_children() {
    let h = Harness::desktop().await;
    let (parent, child) = parent_and_child(&h, None).await;
    h.sup.cancel(parent).await.expect("cancelled");
    h.wait_state(child, RunState::Cancelled).await;
    assert!(h.sup.children(parent).await.expect("children").is_empty());
}
