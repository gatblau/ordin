//! Plan 14 Phase 3: an agent's run in a plain folder is listed and undone through the public
//! surface, with the real watcher (`notify`), the system bin, and the Journal, Rules Engine and
//! Agent Folder Manager over SQLite. The agent's changes are made on disk by the test, as a shell
//! would.
// spec: ordin-desktop/components/FileService#FS-UR-6

mod support;

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use ordin_files::{AgentWriteTarget, PlaceKind, RunChangeKind, RunId, WriteVersion};
use support::stack::stack;

fn snapshot(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    for entry in std::fs::read_dir(root).unwrap().flatten() {
        let path = entry.path();
        if path.is_file() {
            let name = entry.file_name().to_string_lossy().into_owned();
            out.insert(name, std::fs::read(&path).unwrap());
        }
    }
    out
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shells_changes_seen_by_the_watcher_are_undone_byte_for_byte() {
    let s = stack().await;
    let place = s.place("Documents", PlaceKind::WorkspaceFolder).await;
    let root = std::path::PathBuf::from(&place.path);
    std::fs::write(root.join("a.md"), b"a one").unwrap();
    s.service
        .write_version(WriteVersion {
            place_id: place.id,
            path: "a.md".to_owned(),
            bytes: b"a two".to_vec(),
            origin: ordin_files::FileVersionOrigin::Person,
            expected_hash: None,
        })
        .await
        .unwrap();
    std::fs::write(root.join("c.md"), b"c one").unwrap();
    s.service
        .keep_published_version(place.id, "c.md", b"c one".to_vec())
        .await
        .unwrap();
    s.service.watch(&[place.id]).await.unwrap();
    for _ in 0..200 {
        let c = s.service.coverage(&[place.id]).await.unwrap();
        if c.total >= 2 && c.indexed == c.total {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let before = snapshot(&root);

    let run = RunId::new();
    s.service
        .open_agent_write(run, "Bash", AgentWriteTarget::Anywhere)
        .await
        .unwrap();
    std::fs::write(root.join("a.md"), b"a by a shell").unwrap();
    std::fs::write(root.join("c.md.tmp"), b"scratch").unwrap();
    std::fs::remove_file(root.join("c.md.tmp")).unwrap();
    std::fs::remove_file(root.join("c.md")).unwrap();
    // Let the watcher see the run's changes before the run ends.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    s.service.agent_run_ended(run).await.unwrap();

    let listed = s.service.run_changes(run, 50).await.unwrap();
    let kinds: BTreeMap<&str, RunChangeKind> = listed
        .changes
        .iter()
        .map(|c| (c.path.as_str(), c.kind))
        .collect();
    assert_eq!(
        kinds,
        BTreeMap::from([
            ("a.md", RunChangeKind::Changed),
            ("c.md", RunChangeKind::Deleted)
        ]),
        "{listed:?}"
    );
    let done = s.service.undo_run(run).await.unwrap();
    assert_eq!((done.restored, done.brought_back), (1, 1), "{done:?}");
    assert!(done.skipped.is_empty(), "{done:?}");
    // Behavioural: the folder holds what it held before the run, and nothing else.
    assert_eq!(snapshot(&root), before);
    assert!(!root.join(".git").exists());
    s.service.shutdown().await;
}
