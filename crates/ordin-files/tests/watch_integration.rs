//! Playbook §7.2, Phase 5: a rename seen by the watcher keeps its history. The real watcher
//! (`notify`) runs on a temporary folder; the Journal, Rules Engine and Agent Folder Manager are the
//! real crates over SQLite. The rename is made on disk by the test, as another app would.

mod support;

use std::time::Duration;

use ordin_files::{FileVersionOrigin, PlaceChangeKind, PlaceKind, WriteVersion};
use support::stack::stack;

#[tokio::test(flavor = "multi_thread")]
async fn a_rename_seen_by_the_watcher_keeps_its_history() {
    let s = stack().await;
    let place = s.place("W", PlaceKind::WorkspaceFolder).await;
    let root = std::path::PathBuf::from(&place.path);
    std::fs::create_dir_all(root.join("knowledge")).unwrap();
    std::fs::write(root.join("knowledge/a.md"), b"first text").unwrap();
    // Version 1 is the file as it was, version 2 the run's write.
    s.service
        .write_version(WriteVersion {
            place_id: place.id,
            path: "knowledge/a.md".to_owned(),
            bytes: b"second text".to_vec(),
            origin: FileVersionOrigin::Person,
            expected_hash: None,
        })
        .await
        .unwrap();
    s.service.watch(&[place.id]).await.unwrap();
    // Wait for the first index build.
    let mut built = false;
    for _ in 0..200 {
        let c = s.service.coverage(&[place.id]).await.unwrap();
        if c.total >= 1 && c.indexed == c.total {
            built = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(built, "the index was built");
    let mut changes = s.service.subscribe_changes();

    // Another app renames the file.
    std::fs::rename(root.join("knowledge/a.md"), root.join("knowledge/b.md")).unwrap();

    let renamed = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let change = changes.recv().await.expect("an open channel");
            if matches!(change.change, PlaceChangeKind::Renamed { .. }) {
                return change;
            }
        }
    })
    .await
    .expect("the watcher reports the rename");

    assert_eq!(renamed.path, "knowledge/b.md");
    assert_eq!(
        renamed.change,
        PlaceChangeKind::Renamed {
            from: "knowledge/a.md".to_owned()
        }
    );
    assert!(!renamed.by_ordin, "another app made the rename");
    assert_eq!(renamed.version, Some(2));
    let at_new = s
        .service
        .versions(place.id, "knowledge/b.md")
        .await
        .unwrap();
    assert_eq!(
        at_new.iter().map(|v| v.version).collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert!(s
        .service
        .versions(place.id, "knowledge/a.md")
        .await
        .unwrap()
        .is_empty());
    // The history is usable: version 1 still gives back the first text.
    let first = s.service.read_version(at_new[0].id).await.unwrap();
    assert_eq!(first.bytes, b"first text");
    // The index follows too: search finds the file under its new name only.
    let found = s.service.search(&[place.id], "second", 5).await.unwrap();
    assert_eq!(found.hits.len(), 1);
    assert_eq!(found.hits[0].path, "knowledge/b.md");
    s.service.shutdown().await;
}

/// Plan 23 Phase 4 (FileService.md FS-FO-9): folder changes made by another app.
async fn watched(
    s: &support::stack::Stack,
    files: &[(&str, &[u8])],
) -> (
    ordin_files::Place,
    std::path::PathBuf,
    tokio::sync::broadcast::Receiver<ordin_files::PlaceChange>,
) {
    let place = s.place("W", PlaceKind::WorkspaceFolder).await;
    let root = std::path::PathBuf::from(&place.path);
    for (path, bytes) in files {
        let abs = root.join(path);
        std::fs::create_dir_all(abs.parent().unwrap()).unwrap();
        std::fs::write(abs, bytes).unwrap();
    }
    s.service.watch(&[place.id]).await.unwrap();
    for _ in 0..200 {
        let c = s.service.coverage(&[place.id]).await.unwrap();
        if c.total >= files.len() as u64 && c.indexed == c.total {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let changes = s.service.subscribe_changes();
    (place, root, changes)
}

/// Every change received within `wait`.
async fn gather(
    changes: &mut tokio::sync::broadcast::Receiver<ordin_files::PlaceChange>,
    wait: Duration,
) -> Vec<ordin_files::PlaceChange> {
    let until = tokio::time::Instant::now() + wait;
    let mut out = Vec::new();
    while let Ok(Ok(change)) = tokio::time::timeout_at(until, changes.recv()).await {
        out.push(change);
    }
    out
}

/// Lets the watcher's debounce of Ordin's own write of `path` run out before the test renames its
/// folder. Ordin announces the write at once, but the watcher still holds the path for
/// `WATCH_DEBOUNCE`; a rename inside that window races it, and the file's half can then be handled
/// on its own, before the folder's, and read as a removal. Three debounces leave room on a busy
/// machine.
async fn ordin_write_settled(
    changes: &mut tokio::sync::broadcast::Receiver<ordin_files::PlaceChange>,
    path: &str,
) {
    let until = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        match tokio::time::timeout_at(until, changes.recv()).await {
            Ok(Ok(change)) if change.path == path && change.by_ordin => break,
            Ok(Ok(_)) => {}
            _ => panic!("Ordin's write of {path} was not announced within 10 s"),
        }
    }
    tokio::time::sleep(ordin_files::WATCH_DEBOUNCE * 3).await;
    while changes.try_recv().is_ok() {}
}

#[tokio::test(flavor = "multi_thread")]
async fn another_app_renames_a_folder() {
    let s = stack().await;
    let (place, root, mut changes) =
        watched(&s, &[("old/a.md", b"alpha"), ("old/sub/b.md", b"beta")]).await;
    s.service
        .write_version(WriteVersion {
            place_id: place.id,
            path: "old/a.md".to_owned(),
            bytes: b"alpha two".to_vec(),
            origin: FileVersionOrigin::Person,
            expected_hash: None,
        })
        .await
        .unwrap();
    let before = s
        .service
        .versions(place.id, "old/a.md")
        .await
        .unwrap()
        .len();
    assert_eq!(before, 2);
    ordin_write_settled(&mut changes, "old/a.md").await;

    std::fs::rename(root.join("old"), root.join("new")).unwrap();
    let started = std::time::Instant::now();
    let mut history = 0;
    while started.elapsed() < Duration::from_secs(2) {
        history = s
            .service
            .versions(place.id, "new/a.md")
            .await
            .unwrap()
            .len();
        if history == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(history, 2, "the history follows within 2 s");

    let seen = gather(&mut changes, Duration::from_secs(2)).await;
    let renamed = |path: &str, from: &str| {
        seen.iter().any(|c| {
            c.path == path
                && c.change
                    == PlaceChangeKind::Renamed {
                        from: from.to_owned(),
                    }
                && !c.by_ordin
        })
    };
    assert!(renamed("new/", "old/"), "{seen:?}");
    assert!(renamed("new/a.md", "old/a.md"), "{seen:?}");
    assert!(renamed("new/sub/b.md", "old/sub/b.md"), "{seen:?}");
    assert!(
        !seen.iter().any(|c| matches!(
            c.change,
            PlaceChangeKind::Removed | PlaceChangeKind::Created
        )),
        "{seen:?}"
    );
    assert!(s
        .service
        .versions(place.id, "old/a.md")
        .await
        .unwrap()
        .is_empty());
    s.service.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn another_app_changes_only_a_folder_s_case() {
    let s = stack().await;
    let (place, root, mut changes) = watched(&s, &[("notes/a.md", b"alpha")]).await;
    s.service
        .write_version(WriteVersion {
            place_id: place.id,
            path: "notes/a.md".to_owned(),
            bytes: b"alpha two".to_vec(),
            origin: FileVersionOrigin::Person,
            expected_hash: None,
        })
        .await
        .unwrap();
    ordin_write_settled(&mut changes, "notes/a.md").await;

    std::fs::rename(root.join("notes"), root.join("Notes")).unwrap();
    let seen = gather(&mut changes, Duration::from_secs(3)).await;

    assert!(
        seen.iter().any(|c| c.path == "Notes/a.md"
            && c.change
                == PlaceChangeKind::Renamed {
                    from: "notes/a.md".to_owned()
                }),
        "{seen:?}"
    );
    assert_eq!(
        s.service
            .versions(place.id, "Notes/a.md")
            .await
            .unwrap()
            .len(),
        2
    );
    s.service.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_created_is_reported_with_slash() {
    let s = stack().await;
    let (_place, root, mut changes) = watched(&s, &[("a.md", b"a")]).await;

    std::fs::create_dir(root.join("made")).unwrap();
    let seen = gather(&mut changes, Duration::from_secs(2)).await;

    assert!(
        seen.iter()
            .any(|c| c.path == "made/" && c.change == PlaceChangeKind::Created && !c.by_ordin),
        "{seen:?}"
    );
    s.service.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_removed_is_reported() {
    let s = stack().await;
    let (_place, root, mut changes) =
        watched(&s, &[("gone/a.md", b"a"), ("gone/sub/b.md", b"b")]).await;

    std::fs::remove_dir_all(root.join("gone")).unwrap();
    let seen = gather(&mut changes, Duration::from_secs(2)).await;

    for path in ["gone/", "gone/a.md", "gone/sub/b.md"] {
        assert!(
            seen.iter()
                .any(|c| c.path == path && c.change == PlaceChangeKind::Removed),
            "{path}: {seen:?}"
        );
    }
    assert!(
        !seen.iter().any(|c| c.path == "gone/sub/"),
        "one change for the removed folder: {seen:?}"
    );
    s.service.shutdown().await;
}

/// FS-WR-1: another writer holds the database past its 5 s limit while files change; once it is
/// free the changes are recorded and told, with no restart.
#[tokio::test(flavor = "multi_thread")]
async fn a_change_made_while_the_database_is_locked_is_recorded_when_it_is_free() {
    let s = stack().await;
    let (place, root, mut changes) = watched(&s, &[("rates.md", b"ten")]).await;
    let pool = s.store.sqlite().expect("SQLite");
    let mut holder = pool.acquire().await.unwrap();
    sqlx::query("BEGIN IMMEDIATE")
        .execute(&mut *holder)
        .await
        .unwrap();
    std::fs::write(root.join("rates.md"), b"eleven").unwrap();
    std::fs::create_dir(root.join("new")).unwrap();
    std::fs::write(root.join("new/plan.md"), b"kestrel").unwrap();
    // The debounce, the 5 s limit, and time for the first try to have failed.
    let while_locked = gather(&mut changes, Duration::from_secs(8)).await;
    assert!(while_locked.is_empty(), "{while_locked:?}");
    sqlx::query("ROLLBACK").execute(&mut *holder).await.unwrap();
    drop(holder);

    let mut seen = Vec::new();
    let until = tokio::time::Instant::now() + Duration::from_secs(20);
    while seen.len() < 3 {
        let change = tokio::time::timeout_at(until, changes.recv())
            .await
            .unwrap_or_else(|_| panic!("only {seen:?} came"))
            .unwrap();
        seen.push((change.path, change.change));
    }
    seen.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        seen,
        [
            ("new/".to_owned(), PlaceChangeKind::Created),
            ("new/plan.md".to_owned(), PlaceChangeKind::Created),
            ("rates.md".to_owned(), PlaceChangeKind::Modified),
        ]
    );
    let found = s.service.search(&[place.id], "kestrel", 5).await.unwrap();
    assert_eq!(found.hits.len(), 1);
    s.service.shutdown().await;
}
