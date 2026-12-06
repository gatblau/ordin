// At most three coding runs at once (SessionSupervisor.md SUP-CODE-1 to SUP-CODE-5).
mod support;

use std::time::Duration;

use ordin_runtime_adapter::{RunEndReason, RunTarget};
use ordin_types::domain::runs::RunState;
use ordin_types::{AgentInstanceId, CodingTaskId, RunId};
use support::*;

async fn start(h: &Harness, coding: bool) -> RunId {
    let mut req = request(
        RunTarget::AgentInstance {
            agent_instance_id: AgentInstanceId::new(),
        },
        None,
    );
    req.coding_task_id = coding.then(CodingTaskId::new);
    h.sup.start_run(req).await.expect("start")
}

async fn state(h: &Harness, run: RunId) -> RunState {
    h.sup.get(run).await.unwrap().run.state
}

// Scenario: Happy path — the fourth coding run waits and then starts (SUP-CODE-2, SUP-CODE-3)
// Row: A fourth coding run is started while three run
// spec: ordin-desktop/components/SessionSupervisor#SUP-CODE-2
#[tokio::test]
async fn the_fourth_coding_run_waits_and_then_starts() {
    let h = Harness::desktop().await;
    let mut coding = vec![];
    for _ in 0..3 {
        coding.push(start(&h, true).await);
    }
    Node::wait_starts(&h.local, 3).await;
    let fourth = start(&h, true).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(h.local.start_count(), 3);
    assert_eq!(state(&h, fourth).await, RunState::Queued);
    h.local.end(coding[0], RunEndReason::Completed, None);
    Node::wait_starts(&h.local, 4).await;
    h.wait_state(fourth, RunState::Running).await;
}

// Scenario: Edge case — a document task is not held back by waiting coding runs (SUP-CODE-3)
// spec: ordin-desktop/components/SessionSupervisor#SUP-CODE-3
#[tokio::test]
async fn a_document_task_is_not_held_back_by_a_waiting_coding_run() {
    let h = Harness::desktop().await;
    for _ in 0..3 {
        start(&h, true).await;
    }
    Node::wait_starts(&h.local, 3).await;
    let fourth = start(&h, true).await;
    let document = start(&h, false).await;
    h.wait_state(document, RunState::Running).await;
    assert_eq!(state(&h, fourth).await, RunState::Queued);
}

// A non-coding run behind a waiting coding run starts when a local slot frees, and the coding run
// keeps its place (SUP-CODE-3: `launch_waiting` walks the FIFO from its head).
#[tokio::test]
async fn a_waiting_coding_run_keeps_its_place_while_a_run_behind_it_starts() {
    let h = Harness::desktop().await;
    let mut runs = vec![];
    for _ in 0..3 {
        runs.push(start(&h, true).await);
    }
    for _ in 0..5 {
        runs.push(start(&h, false).await);
    }
    Node::wait_starts(&h.local, 8).await;
    let coding = start(&h, true).await;
    let document = start(&h, false).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(state(&h, coding).await, RunState::Queued);
    assert_eq!(state(&h, document).await, RunState::Queued);
    // A document run ends: one local slot frees, the coding slots are still full.
    h.local.end(runs[3], RunEndReason::Completed, None);
    h.wait_state(document, RunState::Running).await;
    assert_eq!(state(&h, coding).await, RunState::Queued);
    // A coding run ends: the waiting coding run starts.
    h.local.end(runs[0], RunEndReason::Completed, None);
    h.wait_state(coding, RunState::Running).await;
}

// Scenario: Edge case — both limits apply (SUP-CODE-2)
#[tokio::test]
async fn both_limits_apply() {
    let h = Harness::desktop().await;
    let mut runs = vec![start(&h, true).await];
    for _ in 0..7 {
        runs.push(start(&h, false).await);
    }
    Node::wait_starts(&h.local, 8).await;
    let coding = start(&h, true).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(state(&h, coding).await, RunState::Queued);
    h.local.end(runs[1], RunEndReason::Completed, None);
    h.wait_state(coding, RunState::Running).await;
}

// Scenario: Error case — cancelling a waiting coding run (SUP-CODE-4)
// Row: A waiting coding run is cancelled
// spec: ordin-desktop/components/SessionSupervisor#SUP-CODE-4
#[tokio::test]
async fn cancelling_a_waiting_coding_run() {
    let h = Harness::desktop().await;
    let mut running = vec![];
    for _ in 0..3 {
        running.push(start(&h, true).await);
    }
    Node::wait_starts(&h.local, 3).await;
    let waiting = start(&h, true).await;
    h.sup.cancel(waiting).await.expect("cancel");
    h.wait_state(waiting, RunState::Cancelled).await;
    for run in running {
        h.wait_state(run, RunState::Running).await;
    }
    assert_eq!(h.local.start_count(), 3);
}

// Row: A waiting coding run is cancelled after it has ended
#[tokio::test]
async fn cancelling_a_coding_run_after_it_has_ended() {
    let h = Harness::desktop().await;
    let run = start(&h, true).await;
    h.wait_state(run, RunState::Running).await;
    h.local.end(run, RunEndReason::Completed, None);
    h.wait_state(run, RunState::Completed).await;
    h.wait_ended_steps(run).await;
    let error = h.sup.cancel(run).await.expect_err("ended");
    assert_eq!(error.code(), "SUP_RUN_ENDED");
}
