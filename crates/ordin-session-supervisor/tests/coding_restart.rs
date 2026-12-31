// A run's row keeps its coding task (SessionSupervisor.md SUP-CODE-6 to SUP-CODE-8).
mod support;

use std::time::Duration;

use ordin_runtime_adapter::RunTarget;
use ordin_session_supervisor::ProgramKind;
use ordin_types::domain::runs::RunState;
use ordin_types::{AgentInstanceId, CodingTaskId, RunId};
use ordin_usage_planner::WorkKind;
use support::*;

async fn start_coding(node: &Node) -> RunId {
    let mut req = request(
        RunTarget::AgentInstance {
            agent_instance_id: AgentInstanceId::new(),
        },
        None,
    );
    req.coding_task_id = Some(CodingTaskId::new());
    node.sup.start_run(req).await.expect("start")
}

async fn stored(h: &Harness, run: RunId) -> Option<String> {
    sqlx::query_scalar::<_, Option<String>>("SELECT coding_task_id FROM runs WHERE id = ?")
        .bind(run.to_string())
        .fetch_one(h.pool())
        .await
        .expect("row")
}

/// Three coding runs run, and a fourth coding task waits; the program then restarts.
async fn restart_with_a_waiting_coding_task(h: &Harness, coding: CodingTaskId) -> (Node, RunId) {
    for _ in 0..3 {
        start_coding(h).await;
    }
    Node::wait_starts(&h.local, 3).await;
    let waiting = h
        .sup
        .submit_task(
            task("compare-quotes"),
            WorkKind::Documents,
            false,
            Some(coding),
        )
        .await
        .expect("submit");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        h.sup.get(waiting).await.unwrap().run.state,
        RunState::Queued
    );
    let restarted = h.another(config(ProgramKind::Desktop, "desktop"));
    (restarted, waiting)
}

// Scenario: Happy path — a queued coding run keeps its coding task across a restart (SUP-CODE-7, SUP-CODE-8)
// spec: ordin-desktop/components/SessionSupervisor#SUP-CODE-8
#[tokio::test]
async fn a_queued_coding_run_keeps_its_coding_task_across_a_restart() {
    let h = Harness::desktop().await;
    let coding = CodingTaskId::new();
    let (restarted, waiting) = restart_with_a_waiting_coding_task(&h, coding).await;
    assert_eq!(stored(&h, waiting).await, Some(coding.to_string()));
    restarted.sup.recover().await.unwrap();
    restarted.wait_state(waiting, RunState::Running).await;
    let starts = restarted.local.starts.lock().unwrap();
    let start = starts
        .iter()
        .find(|s| s.run_id == waiting)
        .expect("started");
    assert_eq!(start.coding_task_id, Some(coding));
}

// Scenario: Edge case — three coding runs before a restart keep a fourth waiting after it (SUP-CODE-8)
// spec: ordin-desktop/components/SessionSupervisor#SUP-CODE-8
#[tokio::test]
async fn a_coding_run_read_back_at_restart_counts_against_three() {
    let h = Harness::desktop().await;
    let (restarted, waiting) = restart_with_a_waiting_coding_task(&h, CodingTaskId::new()).await;
    restarted.sup.recover().await.unwrap();
    restarted.wait_state(waiting, RunState::Running).await;
    // The re-queued run is one of three: two more start, a third waits.
    start_coding(&restarted).await;
    start_coding(&restarted).await;
    Node::wait_starts(&restarted.local, 3).await;
    let fourth = start_coding(&restarted).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(restarted.local.start_count(), 3);
    assert_eq!(
        restarted.sup.get(fourth).await.unwrap().run.state,
        RunState::Queued
    );
}

// Scenario: Edge case — a run with no coding task is unaffected (SUP-CODE-8)
// spec: ordin-desktop/components/SessionSupervisor#SUP-CODE-7
#[tokio::test]
async fn a_run_with_no_coding_task_stores_none() {
    let h = Harness::desktop().await;
    let document = h.submit("compare-quotes").await;
    let coding = start_coding(&h).await;
    assert_eq!(stored(&h, document).await, None);
    assert!(stored(&h, coding).await.is_some());
}

// Scenario: Edge case — a row stored before the column reads as no coding task (SUP-CODE-6)
// spec: ordin-desktop/components/SessionSupervisor#SUP-CODE-6
#[tokio::test]
async fn a_row_with_no_coding_task_reads_back_as_none() {
    let h = Harness::desktop().await;
    let (restarted, waiting) = restart_with_a_waiting_coding_task(&h, CodingTaskId::new()).await;
    sqlx::query("UPDATE runs SET coding_task_id = NULL WHERE id = ?")
        .bind(waiting.to_string())
        .execute(h.pool())
        .await
        .unwrap();
    restarted.sup.recover().await.unwrap();
    restarted.wait_state(waiting, RunState::Running).await;
    let starts = restarted.local.starts.lock().unwrap();
    let start = starts
        .iter()
        .find(|s| s.run_id == waiting)
        .expect("started");
    assert_eq!(start.coding_task_id, None);
}

// Scenario: Happy path — a coding run's view names its coding task (SUP-CODE-9)
// spec: ordin-desktop/components/SessionSupervisor#SUP-CODE-9
#[tokio::test]
async fn a_coding_runs_view_names_its_coding_task() {
    let h = Harness::desktop().await;
    let coding = CodingTaskId::new();
    let mut req = request(
        RunTarget::AgentInstance {
            agent_instance_id: AgentInstanceId::new(),
        },
        None,
    );
    req.coding_task_id = Some(coding);
    let run = h.sup.start_run(req).await.expect("start");
    assert_eq!(h.sup.get(run).await.unwrap().coding_task_id, Some(coding));
}

// Scenario: Edge case — a run with no coding task leaves the field out (SUP-CODE-9)
// spec: ordin-desktop/components/SessionSupervisor#SUP-CODE-9
#[tokio::test]
async fn a_run_with_no_coding_task_leaves_the_field_out() {
    let h = Harness::desktop().await;
    let run = h
        .sup
        .start_run(request(
            RunTarget::AgentInstance {
                agent_instance_id: AgentInstanceId::new(),
            },
            None,
        ))
        .await
        .expect("start");
    let view = h.sup.get(run).await.unwrap();
    assert_eq!(view.coding_task_id, None);
    let json = serde_json::to_value(&view).unwrap();
    assert!(json.get("coding_task_id").is_none());
}

/// SUP-FBR-1: a stand-in for the Project Service that keeps only the tasks it was told are working.
struct Claim(std::collections::HashSet<CodingTaskId>);

#[async_trait::async_trait]
impl ordin_session_supervisor::CodingTaskClaim for Claim {
    async fn claim(&self, task: CodingTaskId) -> bool {
        self.0.contains(&task)
    }
}

// Scenario: Edge case — a queued coding run whose coding task ended is not started again (SUP-FBR-1)
// spec: ordin-desktop/components/SessionSupervisor#SUP-FBR-1
#[tokio::test]
async fn a_queued_coding_run_whose_task_ended_is_not_started_again() {
    let h = Harness::desktop().await;
    let coding = CodingTaskId::new();
    let (restarted, waiting) = restart_with_a_waiting_coding_task(&h, coding).await;
    restarted
        .sup
        .set_coding_task_claim(std::sync::Arc::new(Claim(Default::default())));
    restarted.sup.recover().await.unwrap();
    restarted.wait_state(waiting, RunState::Interrupted).await;
    assert!(restarted
        .local
        .starts
        .lock()
        .unwrap()
        .iter()
        .all(|s| s.run_id != waiting));
}

// Scenario: Happy path — a queued coding run whose task is still working is claimed and started (SUP-FBR-1)
// spec: ordin-desktop/components/SessionSupervisor#SUP-FBR-1
#[tokio::test]
async fn a_queued_coding_run_whose_task_still_works_is_started_again() {
    let h = Harness::desktop().await;
    let coding = CodingTaskId::new();
    let (restarted, waiting) = restart_with_a_waiting_coding_task(&h, coding).await;
    restarted
        .sup
        .set_coding_task_claim(std::sync::Arc::new(Claim([coding].into_iter().collect())));
    restarted.sup.recover().await.unwrap();
    restarted.wait_state(waiting, RunState::Running).await;
}
