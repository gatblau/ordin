//! Plan 34 Phase 2 spike (assumption A2): the File Service's watcher reports a file that another
//! process (standing in for an agent's harness) creates and changes in a watched repository folder.

mod support;

use std::time::Duration;

use ordin_files::{PlaceChangeKind, PlaceKind};
use support::stack::stack;

#[tokio::test(flavor = "multi_thread")]
async fn another_process_writing_in_a_watched_folder_is_reported() {
    let s = stack().await;
    let place = s.place("ping", PlaceKind::WorkingCopy).await;
    let root = std::path::PathBuf::from(&place.path);
    s.service.watch(&[place.id]).await.unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    let mut changes = s.service.subscribe_changes();

    let status = if cfg!(windows) {
        std::process::Command::new("cmd")
            .args(["/d", "/c", "echo package main> main.go"])
            .current_dir(&root)
            .status()
    } else {
        std::process::Command::new("sh")
            .args(["-c", "printf 'package main\\n' > main.go"])
            .current_dir(&root)
            .status()
    }
    .unwrap();
    assert!(status.success());

    let seen = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let c = changes.recv().await.expect("an open channel");
            if c.path == "main.go" {
                return c;
            }
        }
    })
    .await
    .expect("the watcher reports the other process's write");
    assert!(matches!(
        seen.change,
        PlaceChangeKind::Created | PlaceChangeKind::Modified
    ));
    assert!(!seen.by_ordin);
}
