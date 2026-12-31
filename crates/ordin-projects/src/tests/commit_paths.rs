//! PRJ-CP-1: commit the chosen files. One test per Gherkin scenario (same name) and per row of the
//! amendment's error table, with the edges the amendment states.

use std::path::Path;

use ordin_types::RunId;

use super::support::{change_two_places, fixture, write, Fixture};
use crate::error::ProjectError;
use crate::Project;

/// The paths the newest commit changed against its parent, sorted.
fn committed_paths(folder: &Path) -> Vec<String> {
    let repo = git2::Repository::open(folder).unwrap();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    let parent = head.parent(0).unwrap();
    let diff = repo
        .diff_tree_to_tree(
            Some(&parent.tree().unwrap()),
            Some(&head.tree().unwrap()),
            None,
        )
        .unwrap();
    let mut paths: Vec<String> = diff
        .deltas()
        .filter_map(|delta| {
            delta
                .new_file()
                .path()
                .or(delta.old_file().path())
                .map(|path| path.to_string_lossy().into_owned())
        })
        .collect();
    paths.sort();
    paths
}

fn head_commit(folder: &Path) -> String {
    let repo = git2::Repository::open(folder).unwrap();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    head.id().to_string()
}

async fn status_of(f: &Fixture, project: &Project, path: &str) -> Option<String> {
    f.service
        .status(project.id)
        .await
        .unwrap()
        .into_iter()
        .find(|entry| entry.path == path)
        .map(|entry| entry.status)
}

fn paths(names: &[&str]) -> Option<Vec<String>> {
    Some(names.iter().map(|name| (*name).to_owned()).collect())
}

#[tokio::test]
async fn happy_path_two_of_three_changed_files_committed() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    write(&folder, "a.rs", "a\n");
    write(&folder, "c.rs", "c\n");
    {
        let repo = git2::Repository::open(&folder).unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new("a.rs")).unwrap();
        index.add_path(Path::new("c.rs")).unwrap();
        index.write().unwrap();
        let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
        let parent = repo.head().unwrap().peel_to_commit().unwrap();
        let signature = repo.signature().unwrap();
        repo.commit(
            Some("HEAD"),
            &signature,
            &signature,
            "Seed",
            &tree,
            &[&parent],
        )
        .unwrap();
    }
    write(&folder, "a.rs", "a changed\n");
    write(&folder, "c.rs", "c changed\n");
    write(&folder, "b.rs", "b\n");

    let summary = f
        .service
        .commit(project.id, "Fix rates", paths(&["a.rs", "b.rs"]), None)
        .await
        .unwrap();

    assert_eq!(summary.subject, "Fix rates");
    assert_eq!(summary.author, "Asha Rao");
    assert_eq!(committed_paths(&folder), vec!["a.rs", "b.rs"]);
    assert_eq!(
        status_of(&f, &project, "c.rs").await.as_deref(),
        Some("modified")
    );
    assert_eq!(status_of(&f, &project, "a.rs").await, None);
    assert_eq!(status_of(&f, &project, "b.rs").await, None);
}

#[tokio::test]
async fn error_a_path_that_has_not_changed() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    write(&folder, "src/rates.rs", "changed\n");
    let before = head_commit(&folder);
    let error = f
        .service
        .commit(project.id, "No", paths(&["README.md"]), None)
        .await
        .unwrap_err();
    assert!(matches!(error, ProjectError::PathNotChanged));
    assert_eq!(error.code(), "PROJ_PATH_NOT_CHANGED");
    assert!(!error.retryable());
    assert_eq!(head_commit(&folder), before);
    assert_eq!(
        status_of(&f, &project, "src/rates.rs").await.as_deref(),
        Some("modified")
    );
}

#[tokio::test]
async fn proj_path_not_changed_for_a_path_outside_the_repository() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    write(&folder, "README.md", "changed\n");
    let before = head_commit(&folder);
    for outside in ["../README.md", "/etc/passwd", "src/../README.md", ""] {
        let error = f
            .service
            .commit(project.id, "No", paths(&[outside]), None)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "PROJ_PATH_NOT_CHANGED", "{outside}");
    }
    assert_eq!(head_commit(&folder), before);
}

#[tokio::test]
async fn proj_nothing_to_commit_for_an_empty_list() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    write(&folder, "README.md", "changed\n");
    let before = head_commit(&folder);
    let error = f
        .service
        .commit(project.id, "No", Some(Vec::new()), None)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PROJ_NOTHING_TO_COMMIT");
    assert_eq!(head_commit(&folder), before);
}

#[tokio::test]
async fn a_deleted_file_is_committed_as_its_removal() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    std::fs::remove_file(folder.join("README.md")).unwrap();
    write(&folder, "src/rates.rs", "changed\n");
    f.service
        .commit(project.id, "Drop the readme", paths(&["README.md"]), None)
        .await
        .unwrap();
    assert_eq!(committed_paths(&folder), vec!["README.md"]);
    let repo = git2::Repository::open(&folder).unwrap();
    let tree = repo.head().unwrap().peel_to_tree().unwrap();
    assert!(tree.get_path(Path::new("README.md")).is_err());
    assert_eq!(status_of(&f, &project, "README.md").await, None);
    assert_eq!(
        status_of(&f, &project, "src/rates.rs").await.as_deref(),
        Some("modified")
    );
}

#[tokio::test]
async fn a_change_staged_on_another_path_stays_staged() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    write(&folder, "README.md", "staged\n");
    {
        let repo = git2::Repository::open(&folder).unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new("README.md")).unwrap();
        index.write().unwrap();
    }
    write(&folder, "new.txt", "new\n");
    f.service
        .commit(project.id, "Only the new file", paths(&["new.txt"]), None)
        .await
        .unwrap();
    assert_eq!(committed_paths(&folder), vec!["new.txt"]);
    let repo = git2::Repository::open(&folder).unwrap();
    let status = repo.status_file(Path::new("README.md")).unwrap();
    assert!(status.is_index_modified(), "{status:?}");
}

#[tokio::test]
async fn edge_a_pending_entry_on_another_file_does_not_hold_it() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let started = f.start_task(&project, "waiting").await;
    change_two_places(&f.worktree(&started.task).await);
    f.service
        .end_coding_run(started.task.id, RunId::new())
        .await
        .unwrap();
    // New runs store no change set (ADR-136); an earlier version's pending entry on the file.
    super::error_table::legacy_change_set(
        &f,
        started.task.id,
        project.id,
        &[("src/rates.rs", "@@ -2 +2 @@\n-line 2\n+line two\n")],
    )
    .await;
    write(&folder, "a.rs", "a\n");
    f.service
        .commit(project.id, "Add a", paths(&["a.rs"]), None)
        .await
        .unwrap();
    assert_eq!(committed_paths(&folder), vec!["a.rs"]);
}

#[tokio::test]
async fn a_pending_entry_on_a_chosen_file_holds_it() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let started = f.start_task(&project, "waiting").await;
    change_two_places(&f.worktree(&started.task).await);
    f.service
        .end_coding_run(started.task.id, RunId::new())
        .await
        .unwrap();
    // New runs store no change set (ADR-136); an earlier version's pending entry on the file.
    super::error_table::legacy_change_set(
        &f,
        started.task.id,
        project.id,
        &[("src/rates.rs", "@@ -2 +2 @@\n-line 2\n+line two\n")],
    )
    .await;
    write(&folder, "src/rates.rs", "mine\n");
    let before = head_commit(&folder);
    let error = f
        .service
        .commit(project.id, "No", paths(&["src/rates.rs"]), None)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PROJ_UNDECIDED_CHANGES");
    assert_eq!(head_commit(&folder), before);
}
