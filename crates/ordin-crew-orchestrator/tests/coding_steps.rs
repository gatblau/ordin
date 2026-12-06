//! CrewOrchestrator.md amendment 2026-12-06: coding steps in workflows (CO-CODE-1 to CO-CODE-7),
//! one test per Gherkin scenario and Error Table row.

mod support;

use ordin_crew_orchestrator::{CrewError, CrewStart};
use ordin_types::domain::runs::{CrewRunState, WorkflowStep};
use ordin_types::{PlaceId, ProjectId};
use support::*;

fn coding(position: &str, agent: ordin_types::common::AgentRef, place: PlaceId) -> WorkflowStep {
    let mut s = step(position, agent, "Change the code");
    s.code_in = Some(place);
    WorkflowStep::Agent(s)
}

fn linked(h: &Harness) -> PlaceId {
    let place = PlaceId::new();
    h.host
        .projects
        .lock()
        .unwrap()
        .insert(place, ProjectId::new());
    place
}

async fn refused(h: &Harness, charter: ordin_types::domain::runs::CrewCharter) -> &'static str {
    match h
        .orch
        .start(CrewStart {
            charter,
            inputs: vec![],
            coordinator: TestCoordinator::new(),
            started_by_person: true,
            trigger_id: None,
        })
        .await
    {
        Err(CrewError::CharterInvalid { code }) => code,
        other => panic!("refused, not {:?}", other.map(|_| ())),
    }
}

// Scenario: Happy path — a later step starts from the earlier step's copy (CO-CODE-3)
// spec: ordin-desktop/components/CrewOrchestrator#CO-CODE-3
#[tokio::test]
async fn happy_path_a_later_step_starts_from_the_earlier_steps_copy() {
    let h = Harness::new().await;
    let a = agent();
    let place = linked(&h);
    let c = saved_charter(
        &h,
        &[("coder", a)],
        vec![coding("1", a, place), coding("2", a, place)],
    );
    let id = h.start(c, TestCoordinator::new()).await;
    let run = h.wait_ended(id).await;
    assert_eq!(run.state, CrewRunState::Finished);
    let starts = h.host.coding_starts.lock().unwrap().clone();
    assert_eq!(starts.len(), 2);
    assert_eq!(starts[0].0.based_on, None);
    assert_eq!(
        starts[1].0.based_on,
        Some(starts[0].1),
        "step 2 builds on step 1's task"
    );
    assert!(
        starts[1].0.task_name.ends_with("step 2"),
        "{}",
        starts[1].0.task_name
    );
    // CO-CODE-6: each coding step's run is one of the crew's runs.
    assert_eq!(h.local.start_count(), 2);
}

// Scenario: Edge case — steps at the same time each have their own copy (CO-CODE-3)
// spec: ordin-desktop/components/CrewOrchestrator#CO-CODE-3
#[tokio::test]
async fn edge_case_steps_at_the_same_time_each_have_their_own_copy() {
    let h = Harness::new().await;
    let a = agent();
    let place = linked(&h);
    let mut two = step("2a", a, "Change the code");
    two.code_in = Some(place);
    two.group = Some(2);
    let mut three = step("2b", a, "Change the code too");
    three.code_in = Some(place);
    three.group = Some(2);
    let c = saved_charter(
        &h,
        &[("coder", a)],
        vec![
            coding("1", a, place),
            WorkflowStep::Agent(two),
            WorkflowStep::Agent(three),
        ],
    );
    let id = h.start(c, TestCoordinator::new()).await;
    assert_eq!(h.wait_ended(id).await.state, CrewRunState::Finished);
    let starts = h.host.coding_starts.lock().unwrap().clone();
    assert_eq!(starts.len(), 3);
    let first = starts
        .iter()
        .find(|(s, _)| s.task_name.ends_with("step 1"))
        .unwrap()
        .1;
    for (start, _) in starts
        .iter()
        .filter(|(s, _)| !s.task_name.ends_with("step 1"))
    {
        assert_eq!(start.based_on, Some(first), "neither bases on the other");
    }
}

// Scenario: Error case — a coding step on a remote agent (CO-CODE-1)
// Row: A coding step names a remote agent, an unlinked repository or one not open as a project
// spec: ordin-desktop/components/CrewOrchestrator#CO-CODE-1
#[tokio::test]
async fn error_case_a_coding_step_on_a_remote_agent_is_refused() {
    let h = Harness::new().await;
    let remote = h.remote_agent();
    let place = linked(&h);
    let c = saved_charter(&h, &[("remote", remote)], vec![coding("1", remote, place)]);
    assert_eq!(refused(&h, c).await, "CHRT_CODE_STEP_INVALID");
}

// Row: A coding step names … an unlinked repository or one not open as a project
// spec: ordin-desktop/components/CrewOrchestrator#CO-CODE-1
#[tokio::test]
async fn row_a_coding_step_on_a_repository_not_open_is_refused() {
    let h = Harness::new().await;
    let a = agent();
    let c = saved_charter(&h, &[("coder", a)], vec![coding("1", a, PlaceId::new())]);
    assert_eq!(refused(&h, c).await, "CHRT_CODE_STEP_INVALID");
    assert!(h.host.coding_starts.lock().unwrap().is_empty());
}

// Scenario: Happy path — by default nothing is committed (CO-CODE-5)
// spec: ordin-desktop/components/CrewOrchestrator#CO-CODE-5
#[tokio::test]
async fn happy_path_by_default_nothing_is_committed() {
    let h = Harness::new().await;
    let a = agent();
    let place = linked(&h);
    let c = saved_charter(&h, &[("coder", a)], vec![coding("1", a, place)]);
    let id = h.start(c, TestCoordinator::new()).await;
    assert_eq!(h.wait_ended(id).await.state, CrewRunState::Finished);
    assert_eq!(h.host.coding_starts.lock().unwrap().len(), 1);
    assert!(
        h.host.commits.lock().unwrap().is_empty(),
        "commit_workflow_run is not called"
    );
}

// CO-CODE-5: with the workflow's switch on, the last completed coding task is committed.
// spec: ordin-desktop/components/CrewOrchestrator#CO-CODE-5
#[tokio::test]
async fn happy_path_commit_when_finishes_commits_the_last_completed_task() {
    let h = Harness::new().await;
    *h.host.commit_on.lock().unwrap() = true;
    let a = agent();
    let place = linked(&h);
    let c = saved_charter(
        &h,
        &[("coder", a)],
        vec![coding("1", a, place), coding("2", a, place)],
    );
    let id = h.start(c, TestCoordinator::new()).await;
    assert_eq!(h.wait_ended(id).await.state, CrewRunState::Finished);
    let last = h.host.coding_starts.lock().unwrap()[1].1;
    assert_eq!(h.host.commits.lock().unwrap().clone(), vec![last]);
}

// Row: Committing at the end is refused (checks fail, a switch off)
// spec: ordin-desktop/components/CrewOrchestrator#CO-CODE-5
#[tokio::test]
async fn row_a_refused_commit_leaves_the_changes_waiting_and_says_why() {
    let h = Harness::new().await;
    *h.host.commit_on.lock().unwrap() = true;
    *h.host.commit_refusal.lock().unwrap() = Some("PROJ_WORKFLOW_COMMIT_OFF".to_owned());
    let a = agent();
    let place = linked(&h);
    let c = saved_charter(&h, &[("coder", a)], vec![coding("1", a, place)]);
    let id = h.start(c, TestCoordinator::new()).await;
    let run = h.wait_ended(id).await;
    assert_eq!(run.state, CrewRunState::Finished);
    let reason = run.end_reason.unwrap_or_default();
    assert!(reason.contains("PROJ_WORKFLOW_COMMIT_OFF"), "{reason}");
    assert!(reason.contains("Changes waiting"), "{reason}");
}

// Row: The earlier coding step failed or was skipped
// spec: ordin-desktop/components/CrewOrchestrator#CO-CODE-3
#[tokio::test]
async fn row_a_skipped_earlier_step_is_not_built_on() {
    let h = Harness::new().await;
    let a = agent();
    let place = linked(&h);
    let mut first = step("1", a, "Change the code");
    first.code_in = Some(place);
    first.if_it_fails = ordin_types::domain::runs::IfItFails::SkipIt;
    let c = saved_charter(
        &h,
        &[("coder", a)],
        vec![WorkflowStep::Agent(first), coding("2", a, place)],
    );
    // Step 1's two attempts fail; step 2 runs.
    h.local
        .behave(|_, n| if n < 2 { fails() } else { done("Done.") });
    let id = h.start(c, TestCoordinator::new()).await;
    assert_eq!(h.wait_ended(id).await.state, CrewRunState::Finished);
    let starts = h.host.coding_starts.lock().unwrap().clone();
    let last = starts.last().unwrap();
    assert!(last.0.task_name.ends_with("step 2"));
    assert_eq!(last.0.based_on, None, "a skipped step is not built on");
}
