//! A coding run works on a feature branch in the repository's own folder (ProjectService.md,
//! Amendment 2026-12-07, PRJ-FBR-1 to PRJ-FBR-14; ADR-136). Each Gherkin scenario of the amendment
//! is one test under its name.

use std::path::{Path, PathBuf};

use git2::{BranchType, Repository};
use ordin_types::{CodingTaskId, RunId};

use super::support::{
    change_two_places, fixture, rates_file, read, repository, start_request, write, Fixture,
};
use crate::{CodingTaskState, MergeOutcome, Project, ProjectError, StartedTask};

const RATES: &str = "src/rates.rs";

fn open(folder: &Path) -> Repository {
    Repository::open(folder).unwrap()
}

/// The short name of the branch checked out in `folder`.
fn checked_out(folder: &Path) -> String {
    open(folder).head().unwrap().shorthand().unwrap().to_owned()
}

fn head_id(folder: &Path, branch: &str) -> String {
    open(folder)
        .find_branch(branch, BranchType::Local)
        .unwrap()
        .get()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string()
}

fn branch_exists(folder: &Path, branch: &str) -> bool {
    open(folder).find_branch(branch, BranchType::Local).is_ok()
}

fn changed(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "{from:?} is in the fixture");
    text.replacen(from, to, 1)
}

/// A run that changed line 2 of `src/rates.rs` and ended: in review.
async fn reviewed_run(f: &Fixture, project: &Project, name: &str) -> StartedTask {
    let started = f.start_task(project, name).await;
    let folder = f.worktree(&started.task).await;
    write(
        &folder,
        RATES,
        &changed(&read(&folder, RATES), "line 2\n", "line two\n"),
    );
    f.service
        .end_coding_run(started.task.id, RunId::new())
        .await
        .unwrap();
    started
}

async fn state_of(f: &Fixture, task: CodingTaskId) -> CodingTaskState {
    f.service.coding_task(task).await.unwrap().state
}

/// A second repository, `rates-portal`, opened as its own project in the fixture's workspace.
async fn other_project(f: &Fixture) -> (Project, PathBuf) {
    let folder = f.dir.0.join("rates-portal");
    repository(&folder, &[(RATES, rates_file().as_str())]);
    let place = f.place(&folder).await;
    let project = f.service.open_project(place, f.workspace).await.unwrap();
    f.scanned(place).await;
    (project, folder)
}

// Scenario: A run starts on a feature branch in the repository's own folder, with the person's edit
// spec: ordin-desktop/components/ProjectService#PRJ-FBR-2
#[tokio::test]
async fn a_run_starts_on_a_feature_branch_in_the_repository_s_own_folder_with_the_person_s_edit() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let base = head_id(&folder, "main");
    write(&folder, "README.md", "my edit\n");

    let started = f.start_task(&project, "Rates retry").await;
    let task = &started.task;
    assert_eq!(task.branch, "ordin/rates-retry");
    assert_eq!(task.base_branch, "main");
    assert_eq!(task.base_commit, base);
    assert_eq!(task.state, CodingTaskState::Working);
    assert_eq!(task.queued_behind, None);
    assert!(!task.interrupted);
    assert_eq!(
        started.place_id, project.place_id,
        "the project's own place"
    );
    assert_eq!(f.worktree(task).await, folder);
    assert_eq!(checked_out(&folder), "ordin/rates-retry");
    assert_eq!(head_id(&folder, "ordin/rates-retry"), base);
    assert_eq!(
        read(&folder, "README.md"),
        "my edit\n",
        "the edit comes along"
    );
    assert!(!f.data_root.join("worktrees").exists());
    let started_entries = f.entries_of("coding_task_started").await;
    assert_eq!(started_entries.len(), 1);
    assert_eq!(started_entries[0].data["branch"], "ordin/rates-retry");
    assert_eq!(started_entries[0].data["base_branch"], "main");
}

// Scenario: The run's end leaves one commit on the branch
// spec: ordin-desktop/components/ProjectService#PRJ-FBR-4
#[tokio::test]
async fn the_run_s_end_leaves_one_commit_on_the_branch() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let started = f.start_task(&project, "rates-retry").await;
    change_two_places(&folder);
    write(&folder, "src/new.rs", "fn new() {}\n");
    let set = f
        .service
        .end_coding_run(started.task.id, RunId::new())
        .await
        .unwrap();
    assert_eq!(set.entries.len(), 2, "one entry per file");

    assert_eq!(
        state_of(&f, started.task.id).await,
        CodingTaskState::ReadyForReview
    );
    let repo = open(&folder);
    let head = repo
        .find_branch("ordin/rates-retry", BranchType::Local)
        .unwrap()
        .get()
        .peel_to_commit()
        .unwrap();
    assert_eq!(head.parent_count(), 1);
    assert_eq!(
        head.parent_id(0).unwrap().to_string(),
        started.task.base_commit
    );
    let message = head.message().unwrap().to_owned();
    assert!(
        message.starts_with("Add retry to the rates client"),
        "{message}"
    );
    assert!(
        message.trim_end().ends_with(&format!(
            "Co-authored-by: {} <ordin-agent@localhost>",
            started.task.agent_instance_id
        )),
        "{message}"
    );
    assert_eq!(head.author().name().ok(), Some("Asha Rao"));
    assert!(f.service.status(project.id).await.unwrap().is_empty());

    let review = f.service.review(project.id).await.unwrap();
    assert_eq!(review.len(), 1);
    let mut files: Vec<(&str, &str)> = review[0]
        .files
        .iter()
        .map(|file| (file.path.as_str(), file.status.as_str()))
        .collect();
    files.sort();
    assert_eq!(files, [("src/new.rs", "new"), (RATES, "modified")]);
    assert!(review[0].files[0].diff.contains("@@ "));
}

#[test]
fn the_run_s_message_cuts_the_first_line_and_keeps_the_whole_request() {
    use crate::tasks::run_message;
    let short = run_message("Add retry", "agent-1");
    assert_eq!(
        short,
        "Add retry\n\nCo-authored-by: agent-1 <ordin-agent@localhost>"
    );
    let long = "x".repeat(80);
    let message = run_message(&long, "a<b>");
    let lines: Vec<&str> = message.lines().collect();
    assert_eq!(lines[0], "x".repeat(72));
    assert_eq!(lines[2], long);
    assert_eq!(
        lines.last().copied(),
        Some("Co-authored-by: ab <ordin-agent@localhost>")
    );
}

// spec: ordin-desktop/components/ProjectService#PRJ-FBR-4
#[tokio::test]
async fn an_unchanged_run_settles_and_leaves_the_person_s_files() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let base = head_id(&folder, "main");
    let started = f.start_task(&project, "nothing").await;
    let set = f
        .service
        .end_coding_run(started.task.id, RunId::new())
        .await
        .unwrap();
    assert!(set.entries.is_empty());
    assert_eq!(
        state_of(&f, started.task.id).await,
        CodingTaskState::Settled
    );
    assert_eq!(read(&folder, RATES), rates_file());
    assert_eq!(read(&folder, "README.md"), "hello\n");
    assert_eq!(head_id(&folder, "main"), base, "the base is untouched");
    assert_eq!(f.count("SELECT COUNT(*) FROM change_sets").await, 0);
    assert!(f.service.review(project.id).await.unwrap().is_empty());
    // PRJ-FBR-4: back on the base, the empty run branch gone.
    let repo = git2::Repository::open(&folder).unwrap();
    assert_eq!(repo.head().unwrap().shorthand().ok(), Some("main"));
    assert!(repo
        .find_branch(&started.task.branch, git2::BranchType::Local)
        .is_err());
}

// Scenario: A second run in a busy repository waits
// spec: ordin-desktop/components/ProjectService#PRJ-FBR-3
#[tokio::test]
async fn a_second_run_in_a_busy_repository_waits() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let mut starts = f.service.subscribe_task_starts();
    let first = f.start_task(&project, "first").await;
    assert_eq!(starts.recv().await.unwrap(), first.task.id);

    let second = f.start_task(&project, "second").await;
    assert_eq!(second.task.state, CodingTaskState::Waiting);
    assert_eq!(second.task.queued_behind, Some(first.task.id));
    assert!(!branch_exists(&folder, "ordin/second"), "no branch yet");
    let third = f.start_task(&project, "third").await;
    assert_eq!(third.task.queued_behind, Some(second.task.id));
    // Another project's run does not wait on this one.
    let (portal, _) = other_project(&f).await;
    let elsewhere = f.start_task(&portal, "elsewhere").await;
    assert_eq!(elsewhere.task.state, CodingTaskState::Working);
    assert_eq!(starts.recv().await.unwrap(), elsewhere.task.id);

    change_two_places(&folder);
    f.service
        .end_coding_run(first.task.id, RunId::new())
        .await
        .unwrap();
    assert_eq!(starts.recv().await.unwrap(), second.task.id);
    let started = f.service.coding_task(second.task.id).await.unwrap();
    assert_eq!(started.state, CodingTaskState::Working);
    assert_eq!(started.base_branch, "main", "the base of the run ahead");
    assert_eq!(
        started.base_commit,
        head_id(&folder, "ordin/first"),
        "built on the end commit of the run ahead"
    );
    assert_eq!(checked_out(&folder), "ordin/second");
    assert_eq!(state_of(&f, third.task.id).await, CodingTaskState::Waiting);
    let review = f.service.review(project.id).await.unwrap();
    assert_eq!(review.len(), 3);
}

// Scenario: Merge fast-forwards when the base has not moved
// spec: ordin-desktop/components/ProjectService#PRJ-FBR-7
#[tokio::test]
async fn merge_fast_forwards_when_the_base_has_not_moved() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let run = reviewed_run(&f, &project, "rates").await;
    let end = head_id(&folder, "ordin/rates");
    let outcome = f.service.merge_run(run.task.id).await.unwrap();
    assert_eq!(
        outcome,
        MergeOutcome::Merged {
            commit: end.clone(),
            fast_forward: true
        }
    );
    assert_eq!(checked_out(&folder), "main");
    assert_eq!(head_id(&folder, "main"), end);
    assert!(!branch_exists(&folder, "ordin/rates"));
    assert!(read(&folder, RATES).contains("line two\n"));
    assert_eq!(state_of(&f, run.task.id).await, CodingTaskState::Settled);
    let merged = f.entries_of("coding_run_merged").await;
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].data["fast_forward"], true);
}

// Scenario: Merge makes a merge commit when the base moved
// spec: ordin-desktop/components/ProjectService#PRJ-FBR-8
#[tokio::test]
async fn merge_makes_a_merge_commit_when_the_base_moved() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let run = reviewed_run(&f, &project, "rates").await;
    f.service.switch_branch(project.id, "main").await.unwrap();
    write(&folder, "README.md", "moved\n");
    f.service
        .commit(project.id, "Move the base", None, None)
        .await
        .unwrap();
    let outcome = f.service.merge_run(run.task.id).await.unwrap();
    let MergeOutcome::Merged {
        commit,
        fast_forward,
    } = outcome
    else {
        panic!("{outcome:?}");
    };
    assert!(!fast_forward);
    let repo = open(&folder);
    let merge = repo
        .find_commit(git2::Oid::from_str(&commit).unwrap())
        .unwrap();
    assert_eq!(merge.parent_count(), 2);
    assert_eq!(merge.message().ok(), Some("Merge ordin/rates into main"));
    assert_eq!(checked_out(&folder), "main");
    assert_eq!(read(&folder, "README.md"), "moved\n");
    assert!(read(&folder, RATES).contains("line two\n"));
    assert!(!branch_exists(&folder, "ordin/rates"));
    assert_eq!(state_of(&f, run.task.id).await, CodingTaskState::Settled);
}

// Scenario: A conflict stops with both sides
// spec: ordin-desktop/components/ProjectService#PRJ-FBR-7
#[tokio::test]
async fn a_conflict_stops_with_both_sides() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let run = reviewed_run(&f, &project, "rates").await;
    f.service.switch_branch(project.id, "main").await.unwrap();
    write(
        &folder,
        RATES,
        &changed(&read(&folder, RATES), "line 2\n", "line deux\n"),
    );
    f.service
        .commit(project.id, "Mine", None, None)
        .await
        .unwrap();

    let outcome = f.service.merge_run(run.task.id).await.unwrap();
    assert_eq!(
        outcome,
        MergeOutcome::Conflict {
            files: vec![RATES.to_owned()]
        }
    );
    assert_eq!(state_of(&f, run.task.id).await, CodingTaskState::Merging);
    let text = read(&folder, RATES);
    assert!(
        text.contains("line deux") && text.contains("line two"),
        "{text}"
    );
    assert!(text.contains("<<<<<<<"), "{text}");

    // The person resolves the file and commits: that completes the merge.
    write(
        &folder,
        RATES,
        &changed(&rates_file(), "line 2\n", "line both\n"),
    );
    f.service
        .commit(project.id, "Resolve", None, None)
        .await
        .unwrap();
    assert_eq!(state_of(&f, run.task.id).await, CodingTaskState::Settled);
    assert!(!branch_exists(&folder, "ordin/rates"));
    let repo = open(&folder);
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(head.parent_count(), 2);
    assert_eq!(repo.state(), git2::RepositoryState::Clean);
    assert_eq!(checked_out(&folder), "main");
}

// spec: ordin-desktop/components/ProjectService#PRJ-FBR-9
#[tokio::test]
async fn discarding_a_merge_in_progress_aborts_it() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let run = reviewed_run(&f, &project, "rates").await;
    f.service.switch_branch(project.id, "main").await.unwrap();
    let mine = changed(&read(&folder, RATES), "line 2\n", "line deux\n");
    write(&folder, RATES, &mine);
    f.service
        .commit(project.id, "Mine", None, None)
        .await
        .unwrap();
    let outcome = f.service.merge_run(run.task.id).await.unwrap();
    assert!(matches!(outcome, MergeOutcome::Conflict { .. }));

    f.service.discard_run(run.task.id).await.unwrap();
    assert_eq!(read(&folder, RATES), mine);
    assert_eq!(open(&folder).state(), git2::RepositoryState::Clean);
    assert!(!branch_exists(&folder, "ordin/rates"));
    assert_eq!(state_of(&f, run.task.id).await, CodingTaskState::Settled);
}

// Scenario: Undo this change puts one file back
// spec: ordin-desktop/components/ProjectService#PRJ-FBR-6
#[tokio::test]
async fn undo_this_change_puts_one_file_back() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let started = f.start_task(&project, "rates").await;
    change_two_places(&folder);
    write(&folder, "src/new.rs", "fn new() {}\n");
    f.service
        .end_coding_run(started.task.id, RunId::new())
        .await
        .unwrap();

    let error = f
        .service
        .undo_change(started.task.id, "README.md")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PROJ_PATH_NOT_CHANGED");

    f.service
        .undo_change(started.task.id, "src/new.rs")
        .await
        .unwrap();
    assert!(!folder.join("src/new.rs").exists());
    let review = f.service.review(project.id).await.unwrap();
    let files: Vec<&str> = review[0].files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(files, [RATES]);
    let repo = open(&folder);
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(head.message().ok(), Some("Undo change to src/new.rs"));
    assert_eq!(
        state_of(&f, started.task.id).await,
        CodingTaskState::ReadyForReview
    );
    assert_eq!(f.entries_of("coding_change_undone").await.len(), 1);
}

// Scenario: Discard returns to the base branch
// spec: ordin-desktop/components/ProjectService#PRJ-FBR-9
#[tokio::test]
async fn discard_returns_to_the_base_branch() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let base = head_id(&folder, "main");
    let started = f.start_task(&project, "rates").await;
    change_two_places(&folder);
    write(&folder, "src/new.rs", "fn new() {}\n");
    f.service
        .end_coding_run(started.task.id, RunId::new())
        .await
        .unwrap();

    let task = f.service.discard_run(started.task.id).await.unwrap();
    assert_eq!(task.state, CodingTaskState::Settled);
    assert_eq!(checked_out(&folder), "main");
    assert_eq!(head_id(&folder, "main"), base);
    assert_eq!(read(&folder, RATES), rates_file());
    assert!(!folder.join("src/new.rs").exists());
    assert!(!branch_exists(&folder, "ordin/rates"));
    assert_eq!(
        state_of(&f, started.task.id).await,
        CodingTaskState::Settled
    );
    assert_eq!(f.entries_of("coding_run_discarded").await.len(), 1);
    let again = f.service.discard_run(started.task.id).await.unwrap_err();
    assert_eq!(again.code(), "PROJ_TASK_STATE_INVALID");
}

// spec: ordin-desktop/components/ProjectService#PRJ-FBR-12
#[tokio::test]
async fn undo_merge_and_discard_wait_while_another_run_works() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let first = reviewed_run(&f, &project, "first").await;
    // A run in review does not hold the repository: the next one starts at once.
    let second = f.start_task(&project, "second").await;
    assert_eq!(second.task.state, CodingTaskState::Working);
    assert_eq!(checked_out(&folder), "ordin/second");

    let undo = f
        .service
        .undo_change(first.task.id, RATES)
        .await
        .unwrap_err();
    assert!(matches!(undo, ProjectError::TaskStateInvalid));
    let merge = f.service.merge_run(first.task.id).await.unwrap_err();
    assert_eq!(merge.code(), "PROJ_TASK_STATE_INVALID");
    let discard = f.service.discard_run(first.task.id).await.unwrap_err();
    assert_eq!(discard.code(), "PROJ_TASK_STATE_INVALID");
    assert!(branch_exists(&folder, "ordin/first"));
    assert_eq!(
        state_of(&f, first.task.id).await,
        CodingTaskState::ReadyForReview
    );
}

#[tokio::test]
async fn a_working_run_cannot_be_merged_or_discarded() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let started = f.start_task(&project, "busy").await;
    let merge = f.service.merge_run(started.task.id).await.unwrap_err();
    assert_eq!(merge.code(), "PROJ_TASK_STATE_INVALID");
    let discard = f.service.discard_run(started.task.id).await.unwrap_err();
    assert_eq!(discard.code(), "PROJ_TASK_STATE_INVALID");
}

// Scenario: A run interrupted by a restart is offered for review
// spec: ordin-desktop/components/ProjectService#PRJ-FBR-11
#[tokio::test]
async fn a_run_interrupted_by_a_restart_is_offered_for_review() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let started = f.start_task(&project, "cut-off").await;
    change_two_places(&folder);

    f.service.recover_runs().await;
    let task = f.service.coding_task(started.task.id).await.unwrap();
    assert_eq!(task.state, CodingTaskState::ReadyForReview);
    assert!(task.interrupted);
    let repo = open(&folder);
    let head = repo
        .find_branch("ordin/cut-off", BranchType::Local)
        .unwrap()
        .get()
        .peel_to_commit()
        .unwrap();
    assert_eq!(head.parent_id(0).unwrap().to_string(), task.base_commit);
    assert!(f.service.status(project.id).await.unwrap().is_empty());
    let review = f.service.review(project.id).await.unwrap();
    assert_eq!(review[0].files.len(), 1);
}

// spec: ordin-desktop/components/ProjectService#PRJ-FBR-11
#[tokio::test]
async fn an_interrupted_run_that_changed_nothing_settles() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let started = f.start_task(&project, "idle").await;
    f.service.recover_runs().await;
    let task = f.service.coding_task(started.task.id).await.unwrap();
    assert_eq!(task.state, CodingTaskState::Settled);
    assert!(task.interrupted);
}

// spec: ordin-desktop/components/ProjectService#PRJ-FBR-14
#[tokio::test]
async fn a_step_builds_on_the_earlier_step_s_branch() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let first = reviewed_run(&f, &project, "first").await;
    let step_one = read(&folder, RATES);
    let mut req = start_request(&project, "second");
    req.based_on = Some(first.task.id);
    let second = f.service.start_coding_task(req).await.unwrap();
    assert_eq!(second.task.state, CodingTaskState::Working);
    assert_eq!(second.task.branch, "ordin/first");
    assert_eq!(second.task.base_branch, first.task.base_branch);
    assert_eq!(second.task.base_commit, first.task.base_commit);
    assert_eq!(checked_out(&folder), "ordin/first");
    assert_eq!(read(&folder, RATES), step_one);
    assert_eq!(state_of(&f, first.task.id).await, CodingTaskState::Settled);
}

// spec: ordin-desktop/components/ProjectService#PRJ-FBR-14
#[tokio::test]
async fn building_on_a_run_not_in_review_is_refused() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let first = f.start_task(&project, "first").await;
    let mut req = start_request(&project, "second");
    req.based_on = Some(first.task.id);
    let error = f.service.start_coding_task(req).await.unwrap_err();
    assert_eq!(error.code(), "PROJ_TASK_STATE_INVALID");
}

#[tokio::test]
async fn building_on_no_task_is_refused() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let mut req = start_request(&project, "second");
    req.based_on = Some(CodingTaskId::new());
    let error = f.service.start_coding_task(req).await.unwrap_err();
    assert_eq!(error.code(), "PROJ_TASK_NOT_FOUND");
}

#[tokio::test]
async fn building_on_a_task_of_another_project_is_refused() {
    let f = fixture().await;
    let (rates, _) = f.project().await;
    let (portal, _) = other_project(&f).await;
    let other = reviewed_run(&f, &portal, "other").await;
    let mut req = start_request(&rates, "second");
    req.based_on = Some(other.task.id);
    let error = f.service.start_coding_task(req).await.unwrap_err();
    assert_eq!(error.code(), "CODE_BASE_INVALID");
}

/// Migration step 7 on a version-6 database: every task is settled, the ones left working or in
/// review marked interrupted, and the worktree and attempt columns are gone. With `with_change_set`,
/// a change set of the task in review was stored too and is settled.
async fn migrate_a_version_6_database(with_change_set: bool) {
    use ordin_journal::{
        ApplyMode, Datastore, DatastoreConfig, MigrationRegistry, ModuleMigrations,
    };
    use sqlx::Row;
    let dir = super::support::TempDir::new();
    let store = Datastore::open(DatastoreConfig::Sqlite {
        path: dir.0.join("journal.db"),
        backup_dir: dir.0.join("backups"),
    })
    .await
    .unwrap();
    let mut earlier = MigrationRegistry::new();
    earlier
        .register(ModuleMigrations {
            module: crate::ProjectService::MODULE,
            sqlite: &crate::service::SQLITE_STEPS[..6],
            postgres: &[],
        })
        .unwrap();
    earlier
        .apply(&store, ApplyMode::ApplyPending)
        .await
        .unwrap();
    let pool = store.sqlite().unwrap().clone();
    sqlx::query(
        "INSERT INTO projects (id, place_id, workspace_id, display_name, is_git_repository, \
         current_branch, state, opened_at) VALUES ('p1', 'place', 'w', 'Rates', 1, 'main', \
         'opened', 'then')",
    )
    .execute(&pool)
    .await
    .unwrap();
    for (id, state) in [
        ("t-working", "working"),
        ("t-review", "ready_for_review"),
        ("t-aside", "set_aside"),
        ("t-settled", "settled"),
    ] {
        sqlx::query(
            "INSERT INTO coding_tasks (id, origin, project_id, agent_instance_id, request, \
             worktree_path, worktree_place_id, branch, base_branch, base_commit, \
             attempt_group_id, state) VALUES (?1, '{}', 'p1', 'a', 'Do it', '/w', 'wp', \
             'ordin/x', 'main', ?2, 'g', ?3)",
        )
        .bind(id)
        .bind("a".repeat(40))
        .bind(state)
        .execute(&pool)
        .await
        .unwrap();
    }
    if with_change_set {
        sqlx::query(
            "INSERT INTO change_sets (id, coding_task_id, run_id, project_id, state, created_at) \
         VALUES ('s1', 't-review', 'r', 'p1', 'in_review', 'then')",
        )
        .execute(&pool)
        .await
        .unwrap();
    }

    let mut now = MigrationRegistry::new();
    now.register(crate::ProjectService::migrations()).unwrap();
    now.apply(&store, ApplyMode::ApplyPending).await.unwrap();

    let rows = sqlx::query("SELECT id, state, interrupted FROM coding_tasks ORDER BY rowid")
        .fetch_all(&pool)
        .await
        .unwrap();
    let got: Vec<(String, String, i64)> = rows
        .iter()
        .map(|r| (r.get("id"), r.get("state"), r.get("interrupted")))
        .collect();
    let want = [
        ("t-working", "settled", 1),
        ("t-review", "settled", 1),
        ("t-aside", "settled", 0),
        ("t-settled", "settled", 0),
    ];
    assert_eq!(
        got,
        want.map(|(id, state, mark)| (id.to_owned(), state.to_owned(), mark))
    );
    let columns: Vec<String> = sqlx::query("SELECT name FROM pragma_table_info('coding_tasks')")
        .fetch_all(&pool)
        .await
        .unwrap()
        .iter()
        .map(|r| r.get("name"))
        .collect();
    for gone in ["worktree_path", "worktree_place_id", "attempt_group_id"] {
        assert!(!columns.iter().any(|c| c == gone), "{gone}");
    }
    for added in ["queued_behind", "interrupted"] {
        assert!(columns.iter().any(|c| c == added), "{added}");
    }
    if !with_change_set {
        return;
    }
    let set: String = sqlx::query_scalar("SELECT state FROM change_sets WHERE id = 's1'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(set, "settled");
}

// spec: ordin-desktop/components/ProjectService#PRJ-FBR-1
#[tokio::test]
async fn migration_step_7_settles_old_tasks_and_drops_the_worktree_columns() {
    migrate_a_version_6_database(false).await;
}

/// A datastore that ever stored a change set: `change_sets.coding_task_id` refers to `coding_tasks`,
/// and dropping that table with foreign keys on counts each such row as a deferred violation that
/// re-inserting the rows under the new table does not clear, so the step's commit fails.
// spec: ordin-desktop/components/ProjectService#PRJ-FBR-1
#[tokio::test]
async fn migration_step_7_keeps_a_datastore_with_change_sets() {
    migrate_a_version_6_database(true).await;
}

// Scenario: A working task whose queued run the Session Supervisor claimed is not ended at start (SUP-FBR-1)
// spec: ordin-desktop/components/SessionSupervisor#SUP-FBR-1
#[tokio::test]
async fn a_task_claimed_for_a_requeued_run_stays_working() {
    let f = fixture().await;
    let (project, _folder) = f.project().await;
    let started = f.start_task(&project, "requeued").await;
    assert!(f.service.claim_requeued_run(started.task.id).await);
    f.service.recover_runs().await;
    assert_eq!(
        state_of(&f, started.task.id).await,
        CodingTaskState::Working
    );
    let unknown = ordin_types::CodingTaskId::new();
    assert!(!f.service.claim_requeued_run(unknown).await);
}
