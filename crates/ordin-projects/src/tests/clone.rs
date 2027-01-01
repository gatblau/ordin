//! PRJ-CL-4 to PRJ-CL-6: listing and cloning a GitHub repository. A local bare repository stands in
//! for GitHub through `local_remote` (PROJ-SEAM-3); the loopback `trap()` stands in for a host that
//! asks for a credential (PROJ-SEAM-2). No test reaches github.com.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use git2::Repository;

use super::remotes::{file_url, trap};
use super::support::{fixture, repository, Fixture};
use crate::service::lock;
use crate::{CloneId, CloneProgress, CloneState};

const ADDRESS: &str = "https://github.com/acme/portal";

/// A bare repository with `main` (the remote `HEAD`) and `release`, put in place of GitHub, and
/// an empty default parent.
struct Hub {
    bare: PathBuf,
    parent: PathBuf,
}

fn hub(f: &Fixture) -> Hub {
    let bare = f.dir.0.join("portal.git");
    let mut init = git2::RepositoryInitOptions::new();
    init.bare(true).initial_head("main");
    Repository::init_opts(&bare, &init).unwrap();
    let seed = f.dir.0.join("seed");
    let start = repository(&seed, &[("readme.md", "portal\n")]);
    start.remote("origin", bare.to_str().unwrap()).unwrap();
    let mut origin = start.find_remote("origin").unwrap();
    origin
        .push(&["refs/heads/main:refs/heads/main"], None)
        .unwrap();
    origin
        .push(&["refs/heads/main:refs/heads/release"], None)
        .unwrap();
    let parent = f.dir.0.join("code");
    {
        let mut tunables = lock(&f.service.tunables);
        tunables.local_remote = Some(file_url(&bare));
        tunables.clone_parent = Some(parent.clone());
        tunables.clone_retry_gap = Duration::from_millis(10);
    }
    Hub { bare, parent }
}

/// Waits for the clone to end.
async fn ended(f: &Fixture, id: CloneId) -> CloneProgress {
    for _ in 0..600 {
        let progress = f.service.clone_progress(id).unwrap();
        if progress.state != CloneState::Running {
            return progress;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the clone did not end");
}

fn leftovers(parent: &Path) -> Vec<String> {
    std::fs::read_dir(parent)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-4
#[tokio::test]
async fn the_branches_are_listed_with_the_default_first() {
    let f = fixture().await;
    let h = hub(&f);
    let found = f.service.remote_branches(ADDRESS).await.unwrap();
    assert_eq!(found.repository, "acme/portal");
    assert_eq!(found.default_branch, "main");
    assert_eq!(found.branches, ["main", "release"]);
    assert!(!found.truncated);
    assert_eq!(found.default_parent, h.parent.display().to_string());
    assert!(!h.parent.exists(), "nothing is written to disk");
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-4
#[tokio::test]
async fn every_accepted_address_form_and_none_other() {
    let f = fixture().await;
    let _h = hub(&f);
    for good in [
        "https://github.com/acme/portal",
        "https://github.com/acme/portal.git",
        "https://GitHub.com/acme/portal/",
        "git@github.com:acme/portal.git",
        "ssh://git@github.com/acme/portal.git",
    ] {
        let found = f.service.remote_branches(good).await;
        assert_eq!(
            found.map(|b| b.repository).ok().as_deref(),
            Some("acme/portal"),
            "{good}"
        );
    }
    for bad in [
        "https://gitlab.com/acme/portal",
        "http://github.com/acme/portal",
        "https://github.com/acme",
        "https://github.com/acme/portal?tab=readme",
        "acme/portal",
        "",
    ] {
        let error = f.service.remote_branches(bad).await.unwrap_err();
        assert_eq!(error.code(), "PROJ_CLONE_ADDRESS_INVALID", "{bad}");
    }
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-4
#[tokio::test]
async fn an_empty_repository_has_nothing_to_get() {
    let f = fixture().await;
    let bare = f.dir.0.join("empty.git");
    Repository::init_bare(&bare).unwrap();
    lock(&f.service.tunables).local_remote = Some(file_url(&bare));
    lock(&f.service.tunables).clone_parent = Some(f.dir.0.join("code"));
    let error = f.service.remote_branches(ADDRESS).await.unwrap_err();
    assert_eq!(error.code(), "PROJ_CLONE_EMPTY");
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-5
#[tokio::test]
async fn a_branch_is_cloned_into_the_default_folder() {
    let f = fixture().await;
    let h = hub(&f);
    let id = f
        .service
        .start_clone(ADDRESS, "release", None)
        .await
        .unwrap();
    let done = ended(&f, id).await;
    let target = h.parent.join("portal");
    assert_eq!(done.state, CloneState::Done, "{:?}", done.error);
    assert_eq!(
        done.path.as_deref(),
        Some(target.display().to_string().as_str())
    );
    assert!(!done.existing);
    assert!(done.received_objects > 0);
    let repo = Repository::open(&target).unwrap();
    assert_eq!(repo.head().unwrap().shorthand().ok(), Some("release"));
    let origin = repo.find_remote("origin").unwrap();
    assert_eq!(
        origin.url().ok(),
        Some("https://github.com/acme/portal.git")
    );
    assert_eq!(leftovers(&h.parent), ["portal"]);
    let _ = h.bare;
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-5
#[tokio::test]
async fn a_failed_clone_leaves_nothing() {
    let f = fixture().await;
    let h = hub(&f);
    assert!(f.service.remote_branches(ADDRESS).await.is_ok());
    let bare = Repository::open_bare(&h.bare).unwrap();
    bare.find_reference("refs/heads/release")
        .unwrap()
        .delete()
        .unwrap();
    let id = f
        .service
        .start_clone(ADDRESS, "release", None)
        .await
        .unwrap();
    let failed = ended(&f, id).await;
    assert_eq!(failed.state, CloneState::Failed);
    assert_eq!(
        failed.error.map(|e| e.code()),
        Some("PROJ_CLONE_BRANCH_GONE")
    );
    assert!(failed.path.is_none());
    assert!(
        leftovers(&h.parent).is_empty(),
        "{:?}",
        leftovers(&h.parent)
    );
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-5
#[tokio::test]
async fn an_invalid_branch_is_refused_before_anything_starts() {
    let f = fixture().await;
    let h = hub(&f);
    for bad in ["", "a..b", "bad\nname"] {
        let error = f.service.start_clone(ADDRESS, bad, None).await.unwrap_err();
        assert_eq!(error.code(), "PROJ_CLONE_BRANCH_GONE", "{bad:?}");
    }
    assert!(!h.parent.exists());
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-5
#[tokio::test]
async fn a_parent_that_is_relative_missing_or_protected_is_refused() {
    let f = fixture().await;
    let _h = hub(&f);
    let missing = f.dir.0.join("not-here");
    for parent in [
        PathBuf::from("relative/code"),
        missing.clone(),
        f.data_root.clone(),
    ] {
        let error = f
            .service
            .start_clone(ADDRESS, "main", Some(parent.clone()))
            .await
            .unwrap_err();
        assert_eq!(
            error.code(),
            "PROJ_CLONE_TARGET_REFUSED",
            "{}",
            parent.display()
        );
    }
    assert!(!missing.exists());
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-5
#[tokio::test]
async fn a_chosen_parent_is_used_and_must_exist() {
    let f = fixture().await;
    let _h = hub(&f);
    let chosen = f.dir.0.join("mine");
    std::fs::create_dir_all(&chosen).unwrap();
    let id = f
        .service
        .start_clone(ADDRESS, "main", Some(chosen.clone()))
        .await
        .unwrap();
    let done = ended(&f, id).await;
    assert_eq!(done.state, CloneState::Done, "{:?}", done.error);
    assert!(chosen.join("portal").join(".git").exists());
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-5
#[tokio::test]
async fn the_same_repository_already_there_is_used_as_it_is() {
    let f = fixture().await;
    let h = hub(&f);
    let first = f
        .service
        .start_clone(ADDRESS, "release", None)
        .await
        .unwrap();
    assert_eq!(ended(&f, first).await.state, CloneState::Done);
    let again = f.service.start_clone(ADDRESS, "main", None).await.unwrap();
    let done = f.service.clone_progress(again).unwrap();
    assert_eq!(done.state, CloneState::Done);
    assert!(done.existing);
    let repo = Repository::open(h.parent.join("portal")).unwrap();
    assert_eq!(
        repo.head().unwrap().shorthand().ok(),
        Some("release"),
        "branch left as it is"
    );
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-5
#[tokio::test]
async fn something_else_at_the_target_is_taken() {
    let f = fixture().await;
    let h = hub(&f);
    std::fs::create_dir_all(h.parent.join("portal")).unwrap();
    std::fs::write(h.parent.join("portal").join("notes.md"), "mine").unwrap();
    let error = f
        .service
        .start_clone(ADDRESS, "main", None)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PROJ_CLONE_TARGET_TAKEN");

    let other = h.parent.join("portal-other");
    repository(&other, &[("x.md", "x\n")]);
    std::fs::remove_dir_all(h.parent.join("portal")).unwrap();
    std::fs::rename(&other, h.parent.join("portal")).unwrap();
    let error = f
        .service
        .start_clone(ADDRESS, "main", None)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PROJ_CLONE_TARGET_TAKEN");
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-5
#[tokio::test]
async fn a_fourth_clone_or_the_same_target_is_busy() {
    let f = fixture().await;
    let _h = hub(&f);
    // The test runtime has one thread, so no clone runs before the next await.
    let mut ids = Vec::new();
    for n in 0..3 {
        let parent = f.dir.0.join(format!("p{n}"));
        std::fs::create_dir_all(&parent).unwrap();
        ids.push(
            f.service
                .start_clone(ADDRESS, "main", Some(parent))
                .await
                .unwrap(),
        );
    }
    let error = f
        .service
        .start_clone(ADDRESS, "main", None)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PROJ_CLONE_BUSY");
    assert!(error.retryable());
    let same = f
        .service
        .start_clone(ADDRESS, "main", Some(f.dir.0.join("p0")))
        .await
        .unwrap_err();
    assert_eq!(same.code(), "PROJ_CLONE_BUSY");
    for id in ids {
        ended(&f, id).await;
    }
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-6
#[tokio::test]
async fn a_cancelled_clone_leaves_nothing() {
    let f = fixture().await;
    let h = hub(&f);
    let id = f.service.start_clone(ADDRESS, "main", None).await.unwrap();
    // Cancelled before the clone's first progress report.
    f.service.cancel_clone(id).unwrap();
    let progress = ended(&f, id).await;
    assert_eq!(progress.state, CloneState::Cancelled);
    assert!(progress.error.is_none());
    assert!(
        leftovers(&h.parent).is_empty(),
        "{:?}",
        leftovers(&h.parent)
    );
    // An ended clone is left as it is.
    f.service.cancel_clone(id).unwrap();
}

// A host that takes the connection and then sends nothing: libgit2 calls no callback, so only the limit
// ends the clone. A clone the person stopped meanwhile is a stopped one, not a failed one.
// spec: ordin-desktop/components/ProjectService#PRJ-CL-5
#[tokio::test]
async fn a_clone_from_a_silent_host_ends() {
    for cancelled in [false, true] {
        let f = fixture().await;
        let h = hub(&f);
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        {
            let mut tunables = lock(&f.service.tunables);
            tunables.local_remote = Some(format!(
                "http://{}/portal.git",
                silent.local_addr().unwrap()
            ));
            tunables.network_timeout = Duration::from_millis(600);
        }
        let id = f.service.start_clone(ADDRESS, "main", None).await.unwrap();
        if cancelled {
            f.service.cancel_clone(id).unwrap();
        }
        let progress = ended(&f, id).await;
        if cancelled {
            assert_eq!(progress.state, CloneState::Cancelled);
        } else {
            assert_eq!(progress.state, CloneState::Failed);
            assert_eq!(progress.error.unwrap().code(), "PROJ_REMOTE_UNREACHABLE");
        }
        assert!(leftovers(&h.parent).is_empty());
    }
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-6
#[tokio::test]
async fn an_unknown_clone_is_unknown() {
    let f = fixture().await;
    let id = CloneId(uuid::Uuid::now_v7());
    assert_eq!(
        f.service.clone_progress(id).unwrap_err().code(),
        "PROJ_CLONE_UNKNOWN"
    );
    assert_eq!(
        f.service.cancel_clone(id).unwrap_err().code(),
        "PROJ_CLONE_UNKNOWN"
    );
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-6
#[tokio::test]
async fn partial_folders_in_the_default_parent_are_removed_at_start() {
    let f = fixture().await;
    let h = hub(&f);
    std::fs::create_dir_all(h.parent.join(".portal.ordin-partial-0190aaaa")).unwrap();
    std::fs::create_dir_all(h.parent.join("kept")).unwrap();
    f.service.remove_partial_clones();
    assert_eq!(leftovers(&h.parent), ["kept"]);
}

/// Collects every log line written on this thread.
#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Captured {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-4
// spec: ordin-desktop/components/ProjectService#PRJ-CL-5
#[tokio::test]
async fn the_token_is_never_written() {
    let captured = Captured::default();
    let writer = captured.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .with_max_level(tracing::Level::TRACE)
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    // Callsites another test thread met first may be cached as uninterested; ask them again.
    tracing::callsite::rebuild_interest_cache();

    let f = fixture().await;
    let parent = f.dir.0.join("code");
    lock(&f.service.tunables).clone_parent = Some(parent.clone());
    lock(&f.service.tunables).clone_retry_gap = Duration::from_millis(10);
    let host = trap();
    let token = "ghs_trap_secret_token";
    f.service.use_test_host(&host.url, token).unwrap();

    // The trap asks for a credential: once without, once with the token; then it is not found.
    let listed = f.service.remote_branches(ADDRESS).await.unwrap_err();
    assert_eq!(listed.code(), "PROJ_CLONE_NOT_FOUND");
    let id = f.service.start_clone(ADDRESS, "main", None).await.unwrap();
    let failed = ended(&f, id).await;
    assert_eq!(
        failed.error.as_ref().map(|e| e.code()),
        Some("PROJ_CLONE_NOT_FOUND")
    );

    use base64::Engine as _;
    let offered =
        base64::engine::general_purpose::STANDARD.encode(format!("x-access-token:{token}"));
    let requests = host.requests.lock().unwrap().clone();
    assert!(
        requests
            .iter()
            .any(|head| head.contains(&offered.to_lowercase())),
        "the token was offered"
    );
    assert!(
        requests.iter().any(|head| !head.contains("authorization")),
        "the first attempt sent no credential"
    );

    let logs = String::from_utf8_lossy(&captured.0.lock().unwrap()).into_owned();
    // Logs were captured (the journal's own lines at least). Whether the clone task's `clone.ended`
    // reaches this test's scoped subscriber depends on other test threads, so it is not asserted.
    assert!(!logs.is_empty());
    for text in [token, offered.as_str(), "acme", "portal"] {
        assert!(!logs.contains(text), "the logs hold {text}");
        assert!(
            !format!("{failed:?}").contains(text),
            "the progress holds {text}"
        );
    }
    for config in walk(&parent).into_iter().filter(|p| p.ends_with("config")) {
        let text = std::fs::read_to_string(&config).unwrap_or_default();
        assert!(!text.contains(token), "{}", config.display());
    }
    assert!(leftovers(&parent).is_empty());
}

fn walk(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                found.extend(walk(&path));
            } else {
                found.push(path);
            }
        }
    }
    found
}

/// A copy Ordin downloaded, on `main`, at `<parent>/portal`.
async fn downloaded(f: &Fixture) -> (Hub, PathBuf) {
    let h = hub(f);
    let id = f.service.start_clone(ADDRESS, "main", None).await.unwrap();
    let done = ended(f, id).await;
    assert_eq!(done.state, CloneState::Done, "{:?}", done.error);
    let folder = h.parent.join("portal");
    (h, folder)
}

fn commit_in(folder: &Path, file: &str, text: &str) {
    let repo = Repository::open(folder).unwrap();
    std::fs::write(folder.join(file), text).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(file)).unwrap();
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    let who = git2::Signature::now("Sam Lee", "sam@example.org").unwrap();
    repo.commit(Some("HEAD"), &who, &who, "local", &tree, &[&head])
        .unwrap();
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-7
#[tokio::test]
async fn a_finished_clone_is_recorded() {
    let f = fixture().await;
    let (_h, folder) = downloaded(&f).await;
    let facts = f.service.clone_removal_facts(&folder).await.unwrap();
    assert_eq!(
        (facts.downloaded_by_ordin, facts.uncommitted_files),
        (true, 0)
    );
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-8
#[tokio::test]
async fn removal_facts_count_unsaved_work() {
    let f = fixture().await;
    let (_h, folder) = downloaded(&f).await;
    // One stash.
    std::fs::write(folder.join("readme.md"), "stashed\n").unwrap();
    let mut repo = Repository::open(&folder).unwrap();
    let who = git2::Signature::now("Sam Lee", "sam@example.org").unwrap();
    repo.stash_save(&who, "later", None).unwrap();
    drop(repo);
    // One commit not on GitHub.
    commit_in(&folder, "local.md", "mine\n");
    // Two changed files: one edited, one new.
    std::fs::write(folder.join("readme.md"), "edited\n").unwrap();
    std::fs::write(folder.join("new.md"), "new\n").unwrap();
    let facts = f.service.clone_removal_facts(&folder).await.unwrap();
    assert_eq!(
        (
            facts.downloaded_by_ordin,
            facts.uncommitted_files,
            facts.unpushed_commits,
            facts.stashes
        ),
        (true, 2, 1, 1)
    );
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-8
#[tokio::test]
async fn a_copy_whose_origin_changed_is_not_ordins() {
    let f = fixture().await;
    let (_h, folder) = downloaded(&f).await;
    Repository::open(&folder)
        .unwrap()
        .remote_set_url("origin", "https://github.com/acme/other.git")
        .unwrap();
    std::fs::write(folder.join("new.md"), "new\n").unwrap();
    let facts = f.service.clone_removal_facts(&folder).await.unwrap();
    assert!(!facts.downloaded_by_ordin);
    assert_eq!(
        (
            facts.uncommitted_files,
            facts.unpushed_commits,
            facts.stashes
        ),
        (0, 0, 0)
    );
    let error = f.service.delete_downloaded_copy(&folder).await.unwrap_err();
    assert_eq!(error.code(), "PROJ_CLONE_NOT_DOWNLOADED");
    assert!(folder.exists());
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-9
#[tokio::test]
async fn a_chosen_folder_is_never_deleted() {
    let f = fixture().await;
    let folder = f.dir.0.join("portal");
    repository(&folder, &[("readme.md", "mine\n")]);
    Repository::open(&folder)
        .unwrap()
        .remote("origin", "https://github.com/acme/portal.git")
        .unwrap();
    let facts = f.service.clone_removal_facts(&folder).await.unwrap();
    assert!(!facts.downloaded_by_ordin);
    let error = f.service.delete_downloaded_copy(&folder).await.unwrap_err();
    assert_eq!(error.code(), "PROJ_CLONE_NOT_DOWNLOADED");
    assert!(folder.join("readme.md").exists());
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-9
#[tokio::test]
async fn a_downloaded_copy_goes_to_the_bin_and_its_project_closes() {
    let f = fixture().await;
    let (_h, folder) = downloaded(&f).await;
    let place = f.place(&folder).await;
    let project = f.service.open_project(place, f.workspace).await.unwrap();
    f.service.delete_downloaded_copy(&folder).await.unwrap();
    assert!(!folder.exists(), "moved to the bin");
    let closed = f.service.project(project.id).await.unwrap();
    assert_eq!(closed.state, crate::ProjectState::Closed);
    // The row went with it.
    let error = f.service.delete_downloaded_copy(&folder).await.unwrap_err();
    assert_eq!(error.code(), "PROJ_CLONE_NOT_DOWNLOADED");
}

// spec: ordin-desktop/components/ProjectService#PRJ-CL-7
#[tokio::test]
async fn the_v4_migration_adds_the_table_and_keeps_earlier_rows() {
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
            sqlite: &crate::service::SQLITE_STEPS[..3],
            postgres: &[],
        })
        .unwrap();
    earlier
        .apply(&store, ApplyMode::ApplyPending)
        .await
        .unwrap();
    let pool = store.sqlite().unwrap().clone();
    sqlx::query(
        "INSERT INTO language_server_answers (place_id, allowed, repository, answered_at) \
         VALUES ('p', 1, ?1, 'then')",
    )
    .bind("a".repeat(64))
    .execute(&pool)
    .await
    .unwrap();

    let mut now = MigrationRegistry::new();
    now.register(crate::ProjectService::migrations()).unwrap();
    now.apply(&store, ApplyMode::ApplyPending).await.unwrap();
    let kept = sqlx::query("SELECT count(*) AS n FROM language_server_answers")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(kept.get::<i64, _>("n"), 1);
    let rows = sqlx::query("SELECT count(*) AS n FROM downloaded_repositories")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(rows.get::<i64, _>("n"), 0);
}
