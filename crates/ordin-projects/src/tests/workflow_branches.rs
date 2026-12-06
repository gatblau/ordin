//! A workflow run's branch (ProjectService.md PRJ-WFC-2 to PRJ-WFC-6, PRJ-CG-4 to PRJ-CG-9; plan 29
//! Phase 8b, FU-020).

use std::sync::Arc;
use std::time::Duration;

use ordin_approval::PressOrigin;
use ordin_types::domain::runs::ApprovalState;
use ordin_types::wire::approval::{ApprovalPress, PressDecision};
use ordin_types::{CodingTaskId, CrewRunId, PlaceId, RunId, WorkspaceId};

use super::support::{fixture, read, worktree, write, Fixture};
use crate::{
    CommitWorkflowRun, Project, ProjectError, StartedTask, WorkflowBranchState, WorkflowCommitGate,
};

const RATES: &str = "src/rates.rs";

/// The workspace's switch as the Workspace Service would answer it.
struct Gate(Result<bool, String>);

#[async_trait::async_trait]
impl WorkflowCommitGate for Gate {
    async fn workflow_commit_allowed(&self, _: WorkspaceId, _: PlaceId) -> Result<bool, String> {
        self.0.clone()
    }
}

fn with_gate(f: &Fixture, allowed: Result<bool, String>) {
    f.service
        .set_workflow_ports(f.approvals.clone(), Arc::new(Gate(allowed)));
}

/// A task whose worktree changed `RATES` and whose run ended.
async fn changed_task(f: &Fixture, project: &Project, name: &str) -> StartedTask {
    let folder = f.service.place_folder(project.place_id).await.unwrap();
    let task = f.start_task(project, name).await;
    let text = read(&folder, RATES);
    write(&worktree(&task.task), RATES, &format!("{text}// {name}\n"));
    f.service
        .end_coding_run(task.task.id, RunId::new())
        .await
        .unwrap();
    task
}

fn commit(task: CodingTaskId, on: bool) -> CommitWorkflowRun {
    CommitWorkflowRun {
        crew_run_id: CrewRunId::new(),
        coding_task_id: task,
        workflow_name: "Nightly tidy".to_owned(),
        workflow_commit_on: on,
    }
}

fn set_origin(folder: &std::path::Path) {
    git2::Repository::open(folder)
        .unwrap()
        .remote("origin", "https://github.com/acme/rates.git")
        .unwrap();
}

/// The one pending card, once it appears.
async fn pending(f: &Fixture) -> ordin_approval::ApprovalRecord {
    for _ in 0..500 {
        if let Some(first) = f
            .approvals
            .list_pending(None, None)
            .await
            .unwrap()
            .items
            .into_iter()
            .next()
        {
            return first;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no card was asked for");
}

async fn branch_state(
    f: &Fixture,
    project: &Project,
    branch: &str,
) -> (WorkflowBranchState, Option<String>) {
    let row = crate::store::workflow_branch(&f.service.pool, project.id, branch)
        .await
        .unwrap()
        .unwrap();
    (row.branch.state, row.branch.last_error)
}

// Scenario: Happy path — both switches on, the checks pass: the run commits to its own branch
// spec: ordin-desktop/components/ProjectService#PRJ-WFC-2
// spec: ordin-desktop/components/ProjectService#PRJ-CG-4
#[tokio::test]
async fn both_switches_on_commits_to_the_runs_own_branch_and_holds_it_back() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    with_gate(&f, Ok(true));
    let task = changed_task(&f, &project, "tidy").await;

    let branch = f
        .service
        .commit_workflow_run(commit(task.task.id, true))
        .await
        .unwrap();

    let day = &ordin_types::time::Timestamp::now().to_wire()[..10];
    assert_eq!(branch, format!("workflow/nightly-tidy/{day}"));
    let repo = git2::Repository::open(&folder).unwrap();
    assert!(repo.find_branch(&branch, git2::BranchType::Local).is_ok());
    // The engineer's branch is not moved.
    assert_ne!(repo.head().unwrap().shorthand().unwrap(), branch);
    let review = f.service.review(project.id).await.unwrap();
    assert!(review.iter().all(|r| r.task.id != task.task.id));
    let listed = f.service.workflow_branches(project.id).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].branch, branch);
    assert_eq!(listed[0].state, WorkflowBranchState::Waiting);
}

// Scenario: Error case — the workflow's switch is off (PRJ-WFC-3)
// spec: ordin-desktop/components/ProjectService#PRJ-WFC-3
#[tokio::test]
async fn the_workflows_switch_off_commits_nothing() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    with_gate(&f, Ok(true));
    let task = changed_task(&f, &project, "tidy").await;

    let error = f
        .service
        .commit_workflow_run(commit(task.task.id, false))
        .await
        .unwrap_err();

    assert_eq!(error.code(), "PROJ_WORKFLOW_COMMIT_OFF");
    let review = f.service.review(project.id).await.unwrap();
    assert!(review.iter().any(|r| r.task.id == task.task.id));
    assert!(f
        .service
        .workflow_branches(project.id)
        .await
        .unwrap()
        .is_empty());
}

// Scenario: Error case — the workspace's switch is off at commit time (PRJ-CG-8)
// spec: ordin-desktop/components/ProjectService#PRJ-CG-8
#[tokio::test]
async fn the_workspaces_switch_off_at_commit_time_commits_nothing() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    with_gate(&f, Ok(false));
    let task = changed_task(&f, &project, "tidy").await;

    let error = f
        .service
        .commit_workflow_run(commit(task.task.id, true))
        .await
        .unwrap_err();

    assert!(matches!(error, ProjectError::WorkflowCommitOff));
    let review = f.service.review(project.id).await.unwrap();
    assert!(review.iter().any(|r| r.task.id == task.task.id));
}

// Row: the workspace's switch cannot be read → PROJ_DATASTORE_UNAVAILABLE (PRJ-CG-8 step 3)
#[tokio::test]
async fn a_switch_that_cannot_be_read_is_datastore_unavailable() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    with_gate(&f, Err("down".to_owned()));
    let task = changed_task(&f, &project, "tidy").await;

    let error = f
        .service
        .commit_workflow_run(commit(task.task.id, true))
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PROJ_DATASTORE_UNAVAILABLE");
}

// Row: the program has not set the ports yet → refused as off
#[tokio::test]
async fn no_switch_set_yet_is_refused_as_off() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let task = changed_task(&f, &project, "tidy").await;
    let error = f
        .service
        .commit_workflow_run(commit(task.task.id, true))
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PROJ_WORKFLOW_COMMIT_OFF");
}

// Row: unknown task → PROJ_TASK_NOT_FOUND (PRJ-CG-8 step 1, PRJ-CG-9)
// spec: ordin-desktop/components/ProjectService#PRJ-CG-9
#[tokio::test]
async fn an_unknown_task_is_not_found() {
    let f = fixture().await;
    with_gate(&f, Ok(true));
    let error = f
        .service
        .commit_workflow_run(commit(CodingTaskId::new(), true))
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PROJ_TASK_NOT_FOUND");
    let error = f
        .service
        .coding_task(CodingTaskId::new())
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PROJ_TASK_NOT_FOUND");
}

// Scenario: Error case — checks fail (PRJ-WFC-4)
// spec: ordin-desktop/components/ProjectService#PRJ-WFC-4
#[tokio::test]
async fn a_failing_check_commits_nothing_and_the_changes_wait() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    with_gate(&f, Ok(true));
    f.service
        .set_check_commands(project.id, vec!["false".to_owned()])
        .await
        .unwrap();
    let task = changed_task(&f, &project, "tidy").await;

    let error = f
        .service
        .commit_workflow_run(commit(task.task.id, true))
        .await
        .unwrap_err();

    assert!(
        matches!(&error, ProjectError::WorkflowChecksFailed { check } if check == "false"),
        "{error:?}"
    );
    let repo = git2::Repository::open(&folder).unwrap();
    assert!(repo
        .branches(Some(git2::BranchType::Local))
        .unwrap()
        .all(|b| !b
            .unwrap()
            .0
            .name()
            .unwrap()
            .unwrap()
            .starts_with("workflow/")));
    let review = f.service.review(project.id).await.unwrap();
    assert!(review.iter().any(|r| r.task.id == task.task.id));
}

// Scenario: Happy path — bring a workflow branch in (PRJ-CG-5)
// spec: ordin-desktop/components/ProjectService#PRJ-CG-5
#[tokio::test]
async fn bringing_a_branch_in_lists_its_task_for_review_again() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    with_gate(&f, Ok(true));
    let task = changed_task(&f, &project, "tidy").await;
    let branch = f
        .service
        .commit_workflow_run(commit(task.task.id, true))
        .await
        .unwrap();

    let review = f
        .service
        .bring_in_workflow_branch(project.id, &branch)
        .await
        .unwrap();

    assert_eq!(review.task.id, task.task.id);
    assert!(review.change_set.is_some());
    let listed = f.service.review(project.id).await.unwrap();
    assert!(listed.iter().any(|r| r.task.id == task.task.id));
    assert!(f
        .service
        .workflow_branches(project.id)
        .await
        .unwrap()
        .is_empty());
    // The branch itself is left as it is.
    let repo = git2::Repository::open(&folder).unwrap();
    assert!(repo.find_branch(&branch, git2::BranchType::Local).is_ok());
    let again = f
        .service
        .bring_in_workflow_branch(project.id, &branch)
        .await
        .unwrap_err();
    assert_eq!(again.code(), "PROJ_WORKFLOW_BRANCH_NOT_FOUND");
}

// Row: bring in, push or remove names no workflow branch → PROJ_WORKFLOW_BRANCH_NOT_FOUND
#[tokio::test]
async fn an_unknown_branch_is_not_found_everywhere() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    set_origin(&folder);
    with_gate(&f, Ok(true));
    let missing = "workflow/none/2026-12-06";
    for error in [
        f.service
            .bring_in_workflow_branch(project.id, missing)
            .await
            .unwrap_err(),
        f.service
            .push_workflow_branch(project.id, missing)
            .await
            .unwrap_err(),
        f.service
            .remove_workflow_branch(project.id, missing, true)
            .await
            .unwrap_err(),
    ] {
        assert_eq!(error.code(), "PROJ_WORKFLOW_BRANCH_NOT_FOUND");
    }
}

// Scenario: Security — pushing a workflow branch always asks (PRJ-CG-6, PRJ-WFC-6)
// Scenario: Error case — the person rejects the push (PRJ-CG-6)
// spec: ordin-desktop/components/ProjectService#PRJ-CG-6
// spec: ordin-desktop/components/ProjectService#PRJ-WFC-6
#[tokio::test]
async fn pushing_always_asks_and_a_rejection_keeps_the_branch_here() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    set_origin(&folder);
    with_gate(&f, Ok(true));
    let task = changed_task(&f, &project, "tidy").await;
    let branch = f
        .service
        .commit_workflow_run(commit(task.task.id, true))
        .await
        .unwrap();

    let approval = f
        .service
        .push_workflow_branch(project.id, &branch)
        .await
        .unwrap();

    let card = pending(&f).await;
    assert_eq!(card.card.approval_id, approval);
    assert_eq!(card.state, ApprovalState::Pending);
    assert_eq!(card.card.verb, "Push");
    assert!(card.card.question.contains(&branch));
    assert_eq!(
        branch_state(&f, &project, &branch).await,
        (WorkflowBranchState::PushAsked, None)
    );
    // A second push asks nothing new.
    let again = f
        .service
        .push_workflow_branch(project.id, &branch)
        .await
        .unwrap();
    assert_eq!(again, approval);
    assert_eq!(
        f.approvals
            .list_pending(None, None)
            .await
            .unwrap()
            .items
            .len(),
        1
    );

    f.approvals
        .decide(
            ApprovalPress {
                card_ref: card.card.buttons.reject.clone(),
                decision: PressDecision::Reject,
            },
            PressOrigin::LocalScreen,
        )
        .await
        .unwrap();
    let mut seen = None;
    for _ in 0..500 {
        let now = branch_state(&f, &project, &branch).await;
        if now.0 == WorkflowBranchState::Waiting {
            seen = Some(now);
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(
        seen,
        Some((
            WorkflowBranchState::Waiting,
            Some("PROJ_PUSH_DENIED".to_owned())
        ))
    );
}

// Row: the repository has no remote → PROJ_REMOTE_UNREACHABLE
#[tokio::test]
async fn a_repository_with_no_remote_cannot_be_pushed() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    with_gate(&f, Ok(true));
    let task = changed_task(&f, &project, "tidy").await;
    let branch = f
        .service
        .commit_workflow_run(commit(task.task.id, true))
        .await
        .unwrap();
    let error = f
        .service
        .push_workflow_branch(project.id, &branch)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PROJ_REMOTE_UNREACHABLE");
}

// Scenario: Error case — remove without confirmation (PRJ-CG-7)
// spec: ordin-desktop/components/ProjectService#PRJ-CG-7
#[tokio::test]
async fn removing_without_confirmation_changes_nothing() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    with_gate(&f, Ok(true));
    let task = changed_task(&f, &project, "tidy").await;
    let branch = f
        .service
        .commit_workflow_run(commit(task.task.id, true))
        .await
        .unwrap();

    let error = f
        .service
        .remove_workflow_branch(project.id, &branch, false)
        .await
        .unwrap_err();

    assert_eq!(error.code(), "PROJ_REMOVE_NOT_CONFIRMED");
    let repo = git2::Repository::open(&folder).unwrap();
    assert!(repo.find_branch(&branch, git2::BranchType::Local).is_ok());
    assert_eq!(
        f.service.workflow_branches(project.id).await.unwrap().len(),
        1
    );
}

// Scenario: Happy path — remove a workflow branch (PRJ-CG-7)
#[tokio::test]
async fn removing_a_branch_deletes_it_here_and_sets_its_task_aside() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    with_gate(&f, Ok(true));
    let task = changed_task(&f, &project, "tidy").await;
    let branch = f
        .service
        .commit_workflow_run(commit(task.task.id, true))
        .await
        .unwrap();

    f.service
        .remove_workflow_branch(project.id, &branch, true)
        .await
        .unwrap();

    let repo = git2::Repository::open(&folder).unwrap();
    assert!(repo.find_branch(&branch, git2::BranchType::Local).is_err());
    assert!(f
        .service
        .workflow_branches(project.id)
        .await
        .unwrap()
        .is_empty());
    let task = f.service.coding_task(task.task.id).await.unwrap();
    assert_eq!(task.state, crate::CodingTaskState::SetAside);
    assert!(!worktree(&task).exists());
}

// Row: the engineer's working copy has the branch checked out → PROJ_BRANCH_IN_USE
#[tokio::test]
async fn a_branch_checked_out_in_the_working_copy_is_not_removed() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    with_gate(&f, Ok(true));
    let task = changed_task(&f, &project, "tidy").await;
    let branch = f
        .service
        .commit_workflow_run(commit(task.task.id, true))
        .await
        .unwrap();
    let repo = git2::Repository::open(&folder).unwrap();
    repo.set_head(&format!("refs/heads/{branch}")).unwrap();

    let error = f
        .service
        .remove_workflow_branch(project.id, &branch, true)
        .await
        .unwrap_err();

    assert_eq!(error.code(), "PROJ_BRANCH_IN_USE");
}
