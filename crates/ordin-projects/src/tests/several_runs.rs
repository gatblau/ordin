//! Several coding runs and workflows that change code (ProjectService.md PRJ-MR-1, PRJ-MR-2,
//! PRJ-WFC-1, PRJ-CG-2, PRJ-CG-3; plan 29 Phase 8b).

use ordin_types::{CodingTaskId, RunId};

use std::path::PathBuf;

use super::support::{
    fixture, rates_file, read, repository, start_request, worktree, write, Fixture,
};
use crate::{ChangeEntryState, EntryDecision, Project, ProjectError};

const RATES: &str = "src/rates.rs";

/// A second repository, `rates-portal`, opened as its own project in the fixture's workspace.
async fn other_project(f: &Fixture) -> (Project, PathBuf) {
    let folder = f.dir.0.join("rates-portal");
    repository(&folder, &[(RATES, rates_file().as_str())]);
    let place = f.place(&folder).await;
    let project = f
        .service
        .open_project(place, f.workspace)
        .await
        .expect("open");
    (project, folder)
}

fn changed(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "{from:?} is in the fixture");
    text.replacen(from, to, 1)
}

// Scenario: Happy path — two runs change one file (PRJ-MR-1)
// Scenario: Happy path — overlap marks on both tasks (PRJ-CG-2, PRJ-CG-3)
// spec: ordin-desktop/components/ProjectService#PRJ-CG-3
#[tokio::test]
async fn two_runs_changing_one_file_are_marked_on_both() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let a = f.start_task(&project, "a").await;
    let b = f.start_task(&project, "b").await;
    let text = read(&folder, RATES);
    write(
        &worktree(&a.task),
        RATES,
        &changed(&text, "line 2\n", "line two\n"),
    );
    write(
        &worktree(&b.task),
        RATES,
        &changed(&text, "line 15\n", "line fifteen\n"),
    );
    let set_a = f
        .service
        .end_coding_run(a.task.id, RunId::new())
        .await
        .unwrap();
    let set_b = f
        .service
        .end_coding_run(b.task.id, RunId::new())
        .await
        .unwrap();

    let review = f.service.review(project.id).await.unwrap();
    let of = |id: CodingTaskId| review.iter().find(|r| r.task.id == id).unwrap();
    let marks_a = &of(a.task.id).overlaps;
    assert_eq!(marks_a.len(), set_a.entries.len());
    assert_eq!(marks_a[0].entry_id, set_a.entries[0].id);
    assert_eq!(marks_a[0].also_changed_by, vec![b.task.id]);
    assert!(!marks_a[0].conflicts_with_accepted);
    let marks_b = &of(b.task.id).overlaps;
    assert_eq!(marks_b[0].entry_id, set_b.entries[0].id);
    assert_eq!(marks_b[0].also_changed_by, vec![a.task.id]);
}

// Scenario: Edge case — after one is accepted (PRJ-CG-3)
// Scenario: Edge case — accepting one run's change (PRJ-MR-2)
// spec: ordin-desktop/components/ProjectService#PRJ-MR-2
#[tokio::test]
async fn after_one_is_accepted_the_other_conflicts_with_it() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let a = f.start_task(&project, "a").await;
    let b = f.start_task(&project, "b").await;
    let text = read(&folder, RATES);
    write(
        &worktree(&a.task),
        RATES,
        &changed(&text, "line 2\n", "line two\n"),
    );
    write(
        &worktree(&b.task),
        RATES,
        &changed(&text, "line 2\n", "line deux\n"),
    );
    let set_a = f
        .service
        .end_coding_run(a.task.id, RunId::new())
        .await
        .unwrap();
    f.service
        .end_coding_run(b.task.id, RunId::new())
        .await
        .unwrap();
    for entry in &set_a.entries {
        f.service
            .decide_entry(entry.id, EntryDecision::Accept)
            .await
            .unwrap();
    }
    let review = f.service.review(project.id).await.unwrap();
    let b_review = review.iter().find(|r| r.task.id == b.task.id).unwrap();
    let pending = b_review
        .change_set
        .as_ref()
        .unwrap()
        .entries
        .iter()
        .find(|e| e.state == ChangeEntryState::Pending)
        .expect("B's entry is still pending");
    let mark = b_review
        .overlaps
        .iter()
        .find(|o| o.entry_id == pending.id)
        .expect("B's entry is marked");
    assert!(mark.conflicts_with_accepted);
    // Nothing is applied over the accepted change: the working copy holds A's line.
    assert!(read(&folder, RATES).contains("line two\n"));
    assert!(!read(&folder, RATES).contains("line deux\n"));
}

// A run alone changes nothing another run changes: no marks.
#[tokio::test]
async fn a_run_alone_has_no_marks() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let a = f.start_task(&project, "a").await;
    write(
        &worktree(&a.task),
        RATES,
        &changed(&read(&folder, RATES), "line 2\n", "line two\n"),
    );
    f.service
        .end_coding_run(a.task.id, RunId::new())
        .await
        .unwrap();
    let review = f.service.review(project.id).await.unwrap();
    assert!(review[0].overlaps.is_empty());
    let wire = serde_json::to_value(&review[0]).unwrap();
    assert!(wire.get("overlaps").is_none(), "omitted when empty");
}

// Scenario: Edge case — tasks of another project are not compared (PRJ-CG-3)
#[tokio::test]
async fn tasks_of_another_project_are_not_compared() {
    let f = fixture().await;
    let (rates, rates_folder) = f.project().await;
    let (portal, portal_folder) = other_project(&f).await;
    let a = f.start_task(&rates, "a").await;
    let c = f.start_task(&portal, "c").await;
    write(
        &worktree(&a.task),
        RATES,
        &changed(&read(&rates_folder, RATES), "line 2\n", "line two\n"),
    );
    write(
        &worktree(&c.task),
        RATES,
        &changed(&read(&portal_folder, RATES), "line 2\n", "line deux\n"),
    );
    f.service
        .end_coding_run(a.task.id, RunId::new())
        .await
        .unwrap();
    f.service
        .end_coding_run(c.task.id, RunId::new())
        .await
        .unwrap();
    let review = f.service.review(rates.id).await.unwrap();
    assert!(review.iter().all(|r| r.overlaps.is_empty()));
}

// Scenario: Happy path — a step builds on the earlier step (PRJ-WFC-1)
// spec: ordin-desktop/components/ProjectService#PRJ-WFC-1
#[tokio::test]
async fn a_step_builds_on_the_earlier_step() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let first = f.start_task(&project, "first").await;
    let step_one = changed(&read(&folder, RATES), "line 2\n", "line two\n");
    write(&worktree(&first.task), RATES, &step_one);
    let mut req = start_request(&project, "second", None);
    req.based_on = Some(first.task.id);
    let second = f.service.start_coding_task(req).await.unwrap();
    assert_eq!(read(&worktree(&second.task), RATES), step_one);
    // The earlier task's change was committed to its own branch, inside its own worktree.
    assert_eq!(
        second.task.base_commit,
        git2::Repository::open(worktree(&first.task))
            .unwrap()
            .head()
            .unwrap()
            .peel_to_commit()
            .unwrap()
            .id()
            .to_string()
    );
}

// Row: `based_on` names no task
#[tokio::test]
async fn building_on_no_task_is_refused() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let mut req = start_request(&project, "second", None);
    req.based_on = Some(CodingTaskId::new());
    let error = f.service.start_coding_task(req).await.expect_err("no task");
    assert!(matches!(error, ProjectError::TaskNotFound));
    assert_eq!(error.code(), "PROJ_TASK_NOT_FOUND");
}

// Row: `based_on` names a task of another project
#[tokio::test]
async fn building_on_a_task_of_another_project_is_refused() {
    let f = fixture().await;
    let (rates, _) = f.project().await;
    let (portal, _) = other_project(&f).await;
    let other = f.start_task(&portal, "other").await;
    let mut req = start_request(&rates, "second", None);
    req.based_on = Some(other.task.id);
    let error = f
        .service
        .start_coding_task(req)
        .await
        .expect_err("another project");
    assert_eq!(error.code(), "CODE_BASE_INVALID");
}
