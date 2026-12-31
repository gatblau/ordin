//! FS-UR-1 to FS-UR-7: a run's changes in a plain folder are recorded, listed and undone. Real
//! SQLite and a real temporary folder; the bin is the fixture's folder.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use ordin_types::time::Timestamp;
use ordin_types::{FolderGrantId, RunId, WorkspaceId};

use super::support::*;
use crate::{
    AgentInstanceId, AgentWriteTarget, FileVersionOrigin, FolderAccess, FolderGrant, Grantee,
    Place, PlaceKind, RunChangeKind,
};

/// Every file under `root` with its SHA-256, by place-relative path.
fn snapshot(root: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let rel = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(
                    rel,
                    crate::versions::hash_of(&std::fs::read(&path).unwrap()),
                );
            }
        }
    }
    out
}

/// A shell's run: opens the run's wide claim, lets `work` change the disk, then ends the run.
async fn shell_run(fx: &Fixture, run: RunId, work: impl FnOnce()) {
    fx.service
        .open_agent_write(run, "Bash", AgentWriteTarget::Anywhere)
        .await
        .unwrap();
    work();
    fx.service.agent_run_ended(run).await.unwrap();
}

/// A place holding files with history, its index built.
async fn place_with_history(fx: &Fixture, kind: PlaceKind) -> Place {
    let place = fx.place("P", kind).await;
    fx.put(&place, "a.md", b"a one");
    fx.service
        .write_person_edit(place.id, "a.md", b"a two".to_vec())
        .await
        .unwrap();
    fx.put(&place, "c.md", b"c one");
    fx.service
        .baseline_pub(place.id, "c.md", b"c one".to_vec())
        .await
        .unwrap();
    fx.service.rescan_place(place.id).await.unwrap();
    place
}

fn kind_of(changes: &crate::RunChanges, path: &str) -> RunChangeKind {
    changes
        .changes
        .iter()
        .find(|c| c.path == path)
        .unwrap_or_else(|| panic!("{path} is listed"))
        .kind
}

fn bin_count(fx: &Fixture) -> usize {
    std::fs::read_dir(&fx.bin.folder).map_or(0, |d| d.count())
}

async fn grant(fx: &Fixture, place: &Place) {
    let workspace_id = WorkspaceId::new();
    fx.service
        .publish_grants(
            workspace_id,
            vec![FolderGrant {
                id: FolderGrantId::new(),
                workspace_id,
                grantee: Grantee::AgentInstance {
                    agent_instance_id: AgentInstanceId::new(),
                },
                place_id: place.id,
                access: FolderAccess::ReadAndChange,
                granted_at: Timestamp::now(),
            }],
        )
        .await
        .unwrap();
}

async fn wait_baselined(fx: &Fixture, n: usize) {
    for _ in 0..200 {
        if fx.entries("files_baselined").await.len() >= n {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the baseline walk did not finish in time");
}

// spec: ordin-desktop/components/FileService#FS-UR-1
// spec: ordin-desktop/components/FileService#FS-UR-6
#[tokio::test]
async fn happy_path_edit_create_and_delete_are_undone_byte_for_byte() {
    let fx = fixture().await;
    let place = place_with_history(&fx, PlaceKind::WorkspaceFolder).await;
    let root = fx.root(&place);
    let before = snapshot(&root);
    let run = RunId::new();
    shell_run(&fx, run, || {
        std::fs::write(root.join("a.md"), b"a by the agent").unwrap();
        std::fs::write(root.join("b.md"), b"b new").unwrap();
        std::fs::remove_file(root.join("c.md")).unwrap();
    })
    .await;
    let listed = fx.service.run_changes(run, 50).await.unwrap();
    assert_eq!(listed.total, 3);
    assert!(!listed.too_many);
    assert_eq!(kind_of(&listed, "a.md"), RunChangeKind::Changed);
    assert_eq!(kind_of(&listed, "b.md"), RunChangeKind::Created);
    assert_eq!(kind_of(&listed, "c.md"), RunChangeKind::Deleted);
    assert!(listed
        .changes
        .iter()
        .all(|c| c.not_undoable.is_none() && !c.undone));
    let done = fx.service.undo_run(run).await.unwrap();
    assert_eq!((done.restored, done.binned, done.brought_back), (1, 1, 1));
    assert!(done.skipped.is_empty());
    assert_eq!(std::fs::read(root.join("a.md")).unwrap(), b"a two");
    assert_eq!(std::fs::read(root.join("c.md")).unwrap(), b"c one");
    assert_eq!(bin_count(&fx), 1);
    // Behavioural: every file is as it was before the run, and nothing else is in the folder.
    assert_eq!(snapshot(&root), before);
    assert!(!root.join(".git").exists());
    let listed = fx.service.run_changes(run, 50).await.unwrap();
    assert!(listed.changes.iter().all(|c| c.undone));
    assert_eq!(fx.entries("run_undone").await.len(), 1);
}

// spec: ordin-desktop/components/FileService#FS-UR-2
#[tokio::test]
async fn happy_path_a_path_tools_edit_of_a_file_with_no_history() {
    let fx = fixture().await;
    let place = fx.place("P", PlaceKind::PersonsFolder).await;
    let abs = fx.put(&place, "notes.md", b"the person's notes");
    fx.service.rescan_place(place.id).await.unwrap();
    let run = RunId::new();
    let claim = fx
        .service
        .open_agent_write(run, "Edit", AgentWriteTarget::File(abs.clone()))
        .await
        .unwrap()
        .unwrap();
    let kept = fx.service.versions(place.id, "notes.md").await.unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].origin, FileVersionOrigin::Person);
    std::fs::write(&abs, b"the agent's notes").unwrap();
    fx.service.settle_agent_write(&claim).await.unwrap();
    let versions = fx.service.versions(place.id, "notes.md").await.unwrap();
    assert_eq!(versions.len(), 2);
    assert!(matches!(&versions[1].origin, FileVersionOrigin::Run { run_id, .. } if *run_id == run));
    fx.service.agent_run_ended(run).await.unwrap();
    let done = fx.service.undo_run(run).await.unwrap();
    assert_eq!(done.restored, 1);
    assert_eq!(std::fs::read(&abs).unwrap(), b"the person's notes");
}

#[tokio::test]
async fn happy_path_a_path_tools_new_file_is_binned() {
    let fx = fixture().await;
    let place = fx.place("P", PlaceKind::PersonsFolder).await;
    fx.service.rescan_place(place.id).await.unwrap();
    let root = fx.root(&place);
    let before = snapshot(&root);
    let run = RunId::new();
    let abs = root.join("new.md");
    let claim = fx
        .service
        .open_agent_write(run, "Write", AgentWriteTarget::File(abs.clone()))
        .await
        .unwrap()
        .unwrap();
    std::fs::write(&abs, b"made by the agent").unwrap();
    fx.service.settle_agent_write(&claim).await.unwrap();
    fx.service.agent_run_ended(run).await.unwrap();
    let listed = fx.service.run_changes(run, 50).await.unwrap();
    assert_eq!(kind_of(&listed, "new.md"), RunChangeKind::Created);
    assert_eq!(listed.changes[0].before_version_id, None);
    let done = fx.service.undo_run(run).await.unwrap();
    assert_eq!(done.binned, 1);
    assert_eq!(snapshot(&root), before);
}

// spec: ordin-desktop/components/FileService#FS-UR-1
#[tokio::test]
async fn happy_path_a_shells_rename_of_a_file_with_history() {
    let fx = fixture().await;
    let place = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&place, "old.md", b"old one");
    fx.service
        .write_person_edit(place.id, "old.md", b"old two".to_vec())
        .await
        .unwrap();
    fx.service.rescan_place(place.id).await.unwrap();
    let root = fx.root(&place);
    let before = snapshot(&root);
    let run = RunId::new();
    fx.service
        .open_agent_write(run, "Bash", AgentWriteTarget::Anywhere)
        .await
        .unwrap();
    std::fs::rename(root.join("old.md"), root.join("new.md")).unwrap();
    // The watcher's batch, as it reports a rename.
    fx.service
        .process_batch(place.id, vec!["old.md".into(), "new.md".into()])
        .await
        .unwrap();
    fx.service.agent_run_ended(run).await.unwrap();
    let listed = fx.service.run_changes(run, 50).await.unwrap();
    assert_eq!(listed.total, 2);
    assert_eq!(kind_of(&listed, "old.md"), RunChangeKind::Deleted);
    assert_eq!(kind_of(&listed, "new.md"), RunChangeKind::Created);
    let done = fx.service.undo_run(run).await.unwrap();
    assert_eq!(
        (done.binned, done.brought_back),
        (1, 1),
        "{:?}",
        done.skipped
    );
    assert_eq!(std::fs::read(root.join("old.md")).unwrap(), b"old two");
    assert_eq!(snapshot(&root), before);
}

// spec: ordin-desktop/components/FileService#FS-UR-3
#[tokio::test]
async fn happy_path_the_baseline_keeps_a_file_before_a_shell_changes_it() {
    let fx = fixture().await;
    let place = fx.place("Docs", PlaceKind::PersonsFolder).await;
    fx.put(&place, "plan.docx", b"the person's plan");
    fx.service.rescan_place(place.id).await.unwrap();
    grant(&fx, &place).await;
    wait_baselined(&fx, 1).await;
    let kept = fx.service.versions(place.id, "plan.docx").await.unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].origin, FileVersionOrigin::Person);
    let root = fx.root(&place);
    let run = RunId::new();
    shell_run(&fx, run, || {
        std::fs::write(root.join("plan.docx"), b"rewritten by a shell").unwrap();
    })
    .await;
    let listed = fx.service.run_changes(run, 50).await.unwrap();
    assert_eq!(kind_of(&listed, "plan.docx"), RunChangeKind::Changed);
    assert_eq!(listed.changes[0].not_undoable, None);
    fx.service.undo_run(run).await.unwrap();
    assert_eq!(
        std::fs::read(root.join("plan.docx")).unwrap(),
        b"the person's plan"
    );
}

#[tokio::test]
async fn happy_path_a_new_file_in_a_baseline_place_keeps_version_one() {
    let fx = fixture().await;
    let place = fx.place("Docs", PlaceKind::PersonsFolder).await;
    fx.service.rescan_place(place.id).await.unwrap();
    grant(&fx, &place).await;
    wait_baselined(&fx, 1).await;
    fx.put(&place, "later.md", b"written by the person");
    fx.service
        .process_batch(place.id, vec!["later.md".into()])
        .await
        .unwrap();
    let kept = fx.service.versions(place.id, "later.md").await.unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].origin, FileVersionOrigin::Person);
}

// spec: ordin-desktop/components/FileService#FS-UR-3
#[tokio::test]
async fn edge_case_a_file_above_50_mib_is_not_kept() {
    let fx = fixture().await;
    let place = fx.place("Docs", PlaceKind::PersonsFolder).await;
    let big = fx.put(&place, "video.mov", b"");
    std::fs::File::options()
        .write(true)
        .open(&big)
        .unwrap()
        .set_len(60 * 1024 * 1024)
        .unwrap();
    fx.service.rescan_place(place.id).await.unwrap();
    grant(&fx, &place).await;
    wait_baselined(&fx, 1).await;
    assert!(fx
        .service
        .versions(place.id, "video.mov")
        .await
        .unwrap()
        .is_empty());
    let run = RunId::new();
    shell_run(&fx, run, || {
        std::fs::write(&big, b"cut down by a shell").unwrap();
    })
    .await;
    assert!(fx
        .service
        .versions(place.id, "video.mov")
        .await
        .unwrap()
        .is_empty());
    let listed = fx.service.run_changes(run, 50).await.unwrap();
    assert_eq!(kind_of(&listed, "video.mov"), RunChangeKind::Changed);
    assert_eq!(
        listed.changes[0].not_undoable.as_deref(),
        Some("FILE_NOT_KEPT_BEFORE_RUN")
    );
    let done = fx.service.undo_run(run).await.unwrap();
    assert_eq!(done.skipped[0].code, "FILE_NOT_KEPT_BEFORE_RUN");
}

// spec: ordin-desktop/components/FileService#FS-UR-4
#[test]
fn edge_case_an_ordinary_file_is_not_online_only() {
    let dir = TempDir::new();
    let path = dir.0.join("report.pdf");
    std::fs::write(&path, b"here").unwrap();
    let meta = std::fs::metadata(&path).unwrap();
    assert!(!crate::run_undo::online_only(&meta));
}

// spec: ordin-desktop/components/FileService#FS-UR-6
#[tokio::test]
async fn edge_case_the_person_changed_the_file_after_the_run() {
    let fx = fixture().await;
    let place = place_with_history(&fx, PlaceKind::WorkspaceFolder).await;
    let root = fx.root(&place);
    let run = RunId::new();
    shell_run(&fx, run, || {
        std::fs::write(root.join("a.md"), b"a by the agent").unwrap();
    })
    .await;
    fx.service
        .write_person_edit(place.id, "a.md", b"a by the person".to_vec())
        .await
        .unwrap();
    let listed = fx.service.run_changes(run, 50).await.unwrap();
    assert_eq!(
        listed.changes[0].not_undoable.as_deref(),
        Some("FILE_CHANGED_SINCE_RUN")
    );
    let done = fx.service.undo_run(run).await.unwrap();
    assert_eq!(done.restored, 0);
    assert_eq!(done.skipped.len(), 1);
    assert_eq!(done.skipped[0].path, "a.md");
    assert_eq!(done.skipped[0].code, "FILE_CHANGED_SINCE_RUN");
    assert_eq!(
        std::fs::read(root.join("a.md")).unwrap(),
        b"a by the person"
    );
}

// spec: ordin-desktop/components/FileService#FS-UR-6
#[tokio::test]
async fn edge_case_undo_twice() {
    let fx = fixture().await;
    let place = place_with_history(&fx, PlaceKind::WorkspaceFolder).await;
    let root = fx.root(&place);
    let run = RunId::new();
    shell_run(&fx, run, || {
        std::fs::write(root.join("a.md"), b"a by the agent").unwrap();
        std::fs::write(root.join("b.md"), b"b new").unwrap();
    })
    .await;
    fx.service.undo_run(run).await.unwrap();
    let again = fx.service.undo_run(run).await.unwrap();
    assert_eq!(
        (again.restored, again.binned, again.brought_back),
        (0, 0, 0)
    );
    assert!(again.skipped.is_empty());
}

// spec: ordin-desktop/components/FileService#FS-UR-1
#[tokio::test]
async fn edge_case_a_file_whose_existence_could_not_be_told_is_never_binned() {
    let fx = fixture().await;
    let place = fx.place("P", PlaceKind::WorkspaceFolder).await;
    sqlx::query("UPDATE places SET index_state = 'building' WHERE id = ?1")
        .bind(place.id.to_string())
        .execute(fx.pool())
        .await
        .unwrap();
    let root = fx.root(&place);
    let run = RunId::new();
    shell_run(&fx, run, || {
        std::fs::write(root.join("x.txt"), b"there all along, or not").unwrap();
    })
    .await;
    let listed = fx.service.run_changes(run, 50).await.unwrap();
    assert_eq!(kind_of(&listed, "x.txt"), RunChangeKind::Changed);
    assert_eq!(
        listed.changes[0].not_undoable.as_deref(),
        Some("FILE_NOT_KEPT_BEFORE_RUN")
    );
    fx.service.undo_run(run).await.unwrap();
    assert!(root.join("x.txt").exists());
    assert_eq!(bin_count(&fx), 0);
}

#[tokio::test]
async fn edge_case_a_coding_place_records_nothing() {
    let fx = fixture().await;
    let place = place_with_history(&fx, PlaceKind::WorkingCopy).await;
    let root = fx.root(&place);
    let run = RunId::new();
    shell_run(&fx, run, || {
        std::fs::write(root.join("a.md"), b"a by the agent").unwrap();
    })
    .await;
    assert_eq!(fx.service.run_changes(run, 50).await.unwrap().total, 0);
}

// spec: ordin-desktop/components/FileService#FS-UR-6
#[tokio::test]
async fn error_path_the_run_is_still_writing() {
    let fx = fixture().await;
    let place = place_with_history(&fx, PlaceKind::WorkspaceFolder).await;
    let root = fx.root(&place);
    let run = RunId::new();
    fx.service
        .open_agent_write(run, "Bash", AgentWriteTarget::Anywhere)
        .await
        .unwrap();
    std::fs::write(root.join("a.md"), b"a by the agent").unwrap();
    fx.service.rescan_place(place.id).await.unwrap();
    let error = fx.service.undo_run(run).await.unwrap_err();
    assert_eq!(error.code(), "FILE_RUN_STILL_WRITING");
    assert!(error.retryable());
    assert_eq!(std::fs::read(root.join("a.md")).unwrap(), b"a by the agent");
}

// spec: ordin-desktop/components/FileService#FS-UR-1
#[tokio::test]
async fn error_path_too_many_changes() {
    let fx = fixture().await;
    let place = place_with_history(&fx, PlaceKind::WorkspaceFolder).await;
    let run = RunId::new();
    // RUN_CHANGES_MAX rows, then one change more through the real path.
    let now = Timestamp::now().to_wire();
    let mut tx = fx.pool().begin().await.unwrap();
    for n in 0..crate::RUN_CHANGES_MAX {
        sqlx::query(
            "INSERT INTO run_file_changes (run_id, place_id, path, before, after_hash, \
                                           first_seen_at, last_seen_at) \
             VALUES (?1, ?2, ?3, 'absent', NULL, ?4, ?4)",
        )
        .bind(run.to_string())
        .bind(place.id.to_string())
        .bind(format!("gen/{n}.o"))
        .bind(&now)
        .execute(&mut *tx)
        .await
        .unwrap();
    }
    tx.commit().await.unwrap();
    let root = fx.root(&place);
    shell_run(&fx, run, || {
        std::fs::write(root.join("a.md"), b"a by the agent").unwrap();
    })
    .await;
    let listed = fx.service.run_changes(run, 50).await.unwrap();
    assert!(listed.too_many);
    assert!(listed.changes.iter().all(|c| c.path != "a.md"));
    let error = fx.service.undo_run(run).await.unwrap_err();
    assert_eq!(error.code(), "FILE_RUN_TOO_MANY_CHANGES");
    assert_eq!(std::fs::read(root.join("a.md")).unwrap(), b"a by the agent");
}

// spec: ordin-desktop/components/FileService#FS-UR-5
#[tokio::test]
async fn error_path_a_limit_outside_1_to_200() {
    let fx = fixture().await;
    for limit in [0, 201] {
        let error = fx
            .service
            .run_changes(RunId::new(), limit)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "FILE_LIMIT_INVALID");
    }
}

// spec: ordin-desktop/components/FileService#FS-UR-7
#[tokio::test]
async fn pruning_keeps_the_version_a_change_names_and_drops_old_records() {
    let fx = fixture().await;
    let place = place_with_history(&fx, PlaceKind::WorkspaceFolder).await;
    tokio::time::sleep(Duration::from_millis(5)).await;
    let before_run = Timestamp::now();
    tokio::time::sleep(Duration::from_millis(5)).await;
    let root = fx.root(&place);
    let run = RunId::new();
    shell_run(&fx, run, || {
        std::fs::write(root.join("a.md"), b"a by the agent").unwrap();
    })
    .await;
    let named = fx.service.run_changes(run, 50).await.unwrap().changes[0]
        .before_version_id
        .unwrap();
    // Version 2 is older than the cutoff and not the latest, but the record names it.
    fx.service.prune_versions(before_run).await.unwrap();
    assert!(fx.service.read_version(named).await.is_ok());
    assert_eq!(fx.service.run_changes(run, 50).await.unwrap().total, 1);
    tokio::time::sleep(Duration::from_millis(5)).await;
    fx.service.prune_versions(Timestamp::now()).await.unwrap();
    assert_eq!(fx.service.run_changes(run, 50).await.unwrap().total, 0);
    assert!(fx.service.read_version(named).await.is_err());
}

// A `saveTo` write is one of the run's changes: an edited file is listed as changed, a new one is
// listed too, and Undo puts the edited file back (SBX-SAVE-2 with FS-UR-1).
// spec: ordin-desktop/components/Sandbox#SBX-SAVE-2
// spec: ordin-desktop/components/FileService#FS-UR-1
#[tokio::test]
async fn a_save_to_write_is_recorded_as_the_runs_change() {
    let fx = fixture().await;
    let place = place_with_history(&fx, PlaceKind::WorkspaceFolder).await;
    let agent = AgentInstanceId::new();
    let workspace_id = WorkspaceId::new();
    fx.service
        .publish_grants(
            workspace_id,
            vec![FolderGrant {
                id: FolderGrantId::new(),
                workspace_id,
                grantee: Grantee::AgentInstance {
                    agent_instance_id: agent,
                },
                place_id: place.id,
                access: FolderAccess::ReadAndChange,
                granted_at: Timestamp::now(),
            }],
        )
        .await
        .unwrap();
    let run = RunId::new();
    let write = |path: &str, bytes: &[u8]| crate::WriteVersion {
        place_id: place.id,
        path: path.to_owned(),
        bytes: bytes.to_vec(),
        origin: FileVersionOrigin::Run {
            run_id: run,
            tool: "python_sandbox".to_owned(),
        },
        expected_hash: None,
    };
    fx.service
        .write_for_agent(agent, workspace_id, write("a.md", b"a by the script"))
        .await
        .unwrap();
    fx.service
        .write_for_agent(agent, workspace_id, write("charts/chart.png", b"PNG"))
        .await
        .unwrap();
    let listed = fx.service.run_changes(run, 50).await.unwrap();
    assert_eq!(listed.total, 2, "{listed:?}");
    assert_eq!(kind_of(&listed, "a.md"), RunChangeKind::Changed);
    assert!(listed.changes.iter().any(|c| c.path == "charts/chart.png"));
    fx.service.undo_run(run).await.unwrap();
    assert_eq!(
        std::fs::read(fx.root(&place).join("a.md")).unwrap(),
        b"a two"
    );
}
