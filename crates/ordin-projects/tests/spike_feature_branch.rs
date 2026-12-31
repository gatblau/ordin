//! Plan 34 Phase 2 spike (assumption A1): git2 can do what ADR-136 needs in the person's own folder —
//! create `ordin/<task>` at `HEAD` and switch to it carrying uncommitted edits (as `git switch -c`),
//! commit on it, fast-forward the base, make a merge commit when the base moved, and detect a conflict.

use std::path::{Path, PathBuf};

use git2::{build::CheckoutBuilder, BranchType, Repository, Signature};

fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ordin-spike-fb-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn sig() -> Signature<'static> {
    Signature::now("Asha", "asha@example.com").unwrap()
}

fn commit_all(repo: &Repository, message: &str) -> git2::Oid {
    let mut index = repo.index().unwrap();
    index
        .add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None)
        .unwrap();
    index.update_all(["*"].iter(), None).unwrap();
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let parents: Vec<git2::Commit> = match repo.head() {
        Ok(h) => vec![h.peel_to_commit().unwrap()],
        Err(_) => vec![],
    };
    let refs: Vec<&git2::Commit> = parents.iter().collect();
    repo.commit(Some("HEAD"), &sig(), &sig(), message, &tree, &refs)
        .unwrap()
}

fn init(dir: &Path) -> Repository {
    let repo = Repository::init(dir).unwrap();
    repo.set_head("refs/heads/main").unwrap();
    std::fs::write(dir.join("a.txt"), "one\ntwo\nthree\n").unwrap();
    std::fs::write(dir.join("notes.md"), "notes\n").unwrap();
    commit_all(&repo, "first");
    repo
}

/// `git switch -c <name>`: a branch at HEAD, checked out safely so the working tree is untouched.
fn switch_new(repo: &Repository, name: &str) {
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    repo.branch(name, &head, false).unwrap();
    let obj = repo.revparse_single(&format!("refs/heads/{name}")).unwrap();
    repo.checkout_tree(&obj, Some(CheckoutBuilder::new().safe()))
        .unwrap();
    repo.set_head(&format!("refs/heads/{name}")).unwrap();
}

fn switch(repo: &Repository, name: &str) {
    let obj = repo.revparse_single(&format!("refs/heads/{name}")).unwrap();
    repo.checkout_tree(&obj, Some(CheckoutBuilder::new().safe()))
        .unwrap();
    repo.set_head(&format!("refs/heads/{name}")).unwrap();
}

#[test]
fn uncommitted_edits_come_onto_the_feature_branch() {
    let dir = scratch();
    let repo = init(&dir);
    std::fs::write(dir.join("notes.md"), "notes\nmine\n").unwrap();
    switch_new(&repo, "ordin/x");
    assert_eq!(repo.head().unwrap().shorthand().ok(), Some("ordin/x"));
    assert_eq!(
        std::fs::read_to_string(dir.join("notes.md")).unwrap(),
        "notes\nmine\n"
    );
    // The run's work, then one commit on the branch.
    std::fs::write(dir.join("b.txt"), "agent\n").unwrap();
    let end = commit_all(
        &repo,
        "Add b\n\nCo-authored-by: Agent <ordin-agent@localhost>",
    );
    let main = repo
        .find_branch("main", BranchType::Local)
        .unwrap()
        .get()
        .peel_to_commit()
        .unwrap();
    assert_eq!(
        repo.find_commit(end).unwrap().parent_id(0).unwrap(),
        main.id()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn merge_fast_forwards_when_the_base_did_not_move() {
    let dir = scratch();
    let repo = init(&dir);
    switch_new(&repo, "ordin/x");
    std::fs::write(dir.join("b.txt"), "agent\n").unwrap();
    let end = commit_all(&repo, "Add b");
    switch(&repo, "main");
    let theirs = repo.find_annotated_commit(end).unwrap();
    let (analysis, _) = repo.merge_analysis(&[&theirs]).unwrap();
    assert!(analysis.is_fast_forward());
    // Finding: the files must be checked out at the target first and the ref moved after; moving the
    // ref and then `checkout_head(safe)` leaves the new files out, as the index still holds the old tree.
    let target = repo.find_object(end, None).unwrap();
    repo.checkout_tree(&target, Some(CheckoutBuilder::new().safe()))
        .unwrap();
    let mut main = repo.find_reference("refs/heads/main").unwrap();
    main.set_target(end, "fast-forward").unwrap();
    repo.find_branch("ordin/x", BranchType::Local)
        .unwrap()
        .delete()
        .unwrap();
    assert!(dir.join("b.txt").exists());
    assert!(repo.find_branch("ordin/x", BranchType::Local).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_moved_base_gets_a_merge_commit_and_a_conflict_is_detected() {
    let dir = scratch();
    let repo = init(&dir);
    switch_new(&repo, "ordin/x");
    std::fs::write(dir.join("b.txt"), "agent\n").unwrap();
    std::fs::write(dir.join("a.txt"), "one\nTWO-agent\nthree\n").unwrap();
    let end = commit_all(&repo, "Agent");
    switch(&repo, "main");
    std::fs::write(dir.join("c.txt"), "person\n").unwrap();
    commit_all(&repo, "Person");

    // Clean merge: no overlap yet.
    let theirs = repo.find_annotated_commit(end).unwrap();
    let (analysis, _) = repo.merge_analysis(&[&theirs]).unwrap();
    assert!(analysis.is_normal() && !analysis.is_fast_forward());
    let ours = repo.head().unwrap().peel_to_commit().unwrap();
    let their_commit = repo.find_commit(end).unwrap();
    let mut idx = repo.merge_commits(&ours, &their_commit, None).unwrap();
    assert!(!idx.has_conflicts());
    let tree = repo.find_tree(idx.write_tree_to(&repo).unwrap()).unwrap();
    let merged = repo
        .commit(
            Some("HEAD"),
            &sig(),
            &sig(),
            "Merge ordin/x into main",
            &tree,
            &[&ours, &their_commit],
        )
        .unwrap();
    assert_eq!(repo.find_commit(merged).unwrap().parent_count(), 2);

    // A conflict: both sides change line 2, merged into the working tree as `git merge` does.
    switch_new(&repo, "ordin/y");
    std::fs::write(dir.join("a.txt"), "one\ny-agent\nthree\n").unwrap();
    let y = commit_all(&repo, "Agent y");
    switch(&repo, "main");
    std::fs::write(dir.join("a.txt"), "one\nperson\nthree\n").unwrap();
    commit_all(&repo, "Person a");
    let theirs = repo.find_annotated_commit(y).unwrap();
    repo.merge(
        &[&theirs],
        None,
        Some(
            CheckoutBuilder::new()
                .allow_conflicts(true)
                .conflict_style_merge(true),
        ),
    )
    .unwrap();
    let idx = repo.index().unwrap();
    assert!(idx.has_conflicts());
    let text = std::fs::read_to_string(dir.join("a.txt")).unwrap();
    assert!(text.contains("<<<<<<<") && text.contains("person") && text.contains("y-agent"));
    // Abort: back to main's head, clean.
    repo.cleanup_state().unwrap();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    repo.reset(head.as_object(), git2::ResetType::Hard, None)
        .unwrap();
    // Finding (Windows): checkout honours the person's `core.autocrlf`, so compare without CR.
    assert_eq!(
        std::fs::read_to_string(dir.join("a.txt"))
            .unwrap()
            .replace("\r\n", "\n"),
        "one\nperson\nthree\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
