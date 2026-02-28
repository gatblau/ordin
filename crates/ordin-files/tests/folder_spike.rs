//! Plan 23 Phase 1 (spike): what `notify` and `trash` do with whole folders on this platform.
//! Each test prints what it observes and asserts nothing about the event shape; run with
//! `cargo test -p ordin-files --test folder_spike -- --ignored --nocapture --test-threads=1`.
//! The findings decide how much of FS-FO-9 Phase 4 builds, and whether FS-FO-7 can bin a folder
//! in one call.

mod support;

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use notify::{RecursiveMode, Watcher};
use ordin_files::{PlaceChange, PlaceKind};
use support::stack::stack;
use tokio::sync::broadcast;

/// Starts a raw `notify` watcher on `root`, the same kind the File Service uses.
fn raw_watcher(root: &Path) -> (notify::RecommendedWatcher, mpsc::Receiver<notify::Event>) {
    let (tx, rx) = mpsc::channel();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(event) = res {
            let _ = tx.send(event);
        }
    })
    .expect("a watcher");
    watcher
        .watch(root, RecursiveMode::Recursive)
        .expect("watching the root");
    (watcher, rx)
}

fn show_raw(label: &str, root: &Path, rx: &mpsc::Receiver<notify::Event>) {
    println!("--- raw notify events: {label}");
    let until = Instant::now() + Duration::from_secs(2);
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        match rx.recv_timeout(left) {
            Ok(event) => {
                let paths: Vec<String> = event
                    .paths
                    .iter()
                    .map(|p| {
                        p.strip_prefix(root)
                            .unwrap_or(p)
                            .to_string_lossy()
                            .into_owned()
                    })
                    .collect();
                println!("  {:?} {:?}", event.kind, paths);
            }
            Err(_) => break,
        }
    }
}

async fn show_changes(label: &str, changes: &mut broadcast::Receiver<PlaceChange>) {
    println!("--- PlaceChange: {label}");
    let until = tokio::time::Instant::now() + Duration::from_secs(4);
    loop {
        match tokio::time::timeout_at(until, changes.recv()).await {
            Ok(Ok(c)) => println!("  {:?} {} by_ordin={}", c.change, c.path, c.by_ordin),
            Ok(Err(broadcast::error::RecvError::Lagged(n))) => println!("  (lagged {n})"),
            _ => break,
        }
    }
}

async fn watched_place(
    s: &support::stack::Stack,
) -> (
    ordin_files::Place,
    PathBuf,
    broadcast::Receiver<PlaceChange>,
) {
    let place = s.place("W", PlaceKind::WorkspaceFolder).await;
    let root = PathBuf::from(&place.path);
    std::fs::create_dir_all(root.join("old/sub")).unwrap();
    std::fs::write(root.join("old/a.md"), b"alpha").unwrap();
    std::fs::write(root.join("old/sub/b.md"), b"beta").unwrap();
    s.service.watch(&[place.id]).await.unwrap();
    for _ in 0..200 {
        let c = s.service.coverage(&[place.id]).await.unwrap();
        if c.total >= 2 && c.indexed == c.total {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let changes = s.service.subscribe_changes();
    (place, root, changes)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "spike: prints observations"]
async fn spike_folder_create_rename_remove() {
    println!("=== platform: {}", std::env::consts::OS);
    let s = stack().await;
    let (place, root, mut changes) = watched_place(&s).await;
    let (_raw, rx) = raw_watcher(&root);

    std::fs::create_dir(root.join("made")).unwrap();
    show_raw("create empty folder `made`", &root, &rx);
    show_changes("create empty folder `made`", &mut changes).await;

    std::fs::rename(root.join("old"), root.join("new")).unwrap();
    show_raw("rename `old` -> `new`", &root, &rx);
    show_changes("rename `old` -> `new`", &mut changes).await;
    let history = s.service.versions(place.id, "new/a.md").await;
    println!("  versions(new/a.md) = {:?}", history.map(|v| v.len()));

    std::fs::remove_dir_all(root.join("new")).unwrap();
    show_raw("remove `new` (with files)", &root, &rx);
    show_changes("remove `new` (with files)", &mut changes).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "spike: prints observations"]
async fn spike_case_only_folder_rename() {
    println!("=== platform: {}", std::env::consts::OS);
    let s = stack().await;
    let (_place, root, mut changes) = watched_place(&s).await;
    let (_raw, rx) = raw_watcher(&root);

    let direct = std::fs::rename(root.join("old"), root.join("Old"));
    println!("--- direct case-only rename result: {direct:?}");
    show_raw("rename `old` -> `Old`", &root, &rx);
    show_changes("rename `old` -> `Old`", &mut changes).await;
    let names: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    println!("  names on disk now: {names:?}");
}

#[test]
#[ignore = "spike: prints observations"]
fn spike_bin_a_folder() {
    println!("=== platform: {}", std::env::consts::OS);
    let base = std::env::temp_dir().join(format!("ordin-bin-spike-{}", std::process::id()));
    let folder = base.join("to-bin");
    std::fs::create_dir_all(folder.join("sub/empty")).unwrap();
    std::fs::write(folder.join("a.md"), b"alpha").unwrap();
    std::fs::write(folder.join("sub/b.md"), b"beta").unwrap();

    #[allow(unused_mut)]
    let mut context = trash::TrashContext::new();
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        context.set_delete_method(DeleteMethod::NsFileManager);
    }
    let started = Instant::now();
    let result = context.delete(&folder);
    println!(
        "--- trash delete of a folder with a sub-folder: {:?} in {:?}; still on disk: {}",
        result.as_ref().map(|_| ()).map_err(|e| e.to_string()),
        started.elapsed(),
        folder.exists()
    );
    let _ = std::fs::remove_dir_all(&base);
}
