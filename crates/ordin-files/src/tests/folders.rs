//! The person creates, renames and bins folders (FileService.md FS-FO-1 to FS-FO-9), one test per
//! scenario.

use super::support::*;
use crate::types::WriteVersion;
use crate::{FileVersionOrigin, Place, PlaceKind};

async fn write(fx: &Fixture, place: &Place, path: &str, bytes: &[u8]) {
    fx.service
        .write_version(WriteVersion {
            place_id: place.id,
            path: path.to_owned(),
            bytes: bytes.to_vec(),
            origin: FileVersionOrigin::Person,
            expected_hash: None,
        })
        .await
        .unwrap();
}

async fn numbers(fx: &Fixture, place: &Place, path: &str) -> Vec<u32> {
    fx.service
        .versions(place.id, path)
        .await
        .unwrap()
        .iter()
        .map(|v| v.version)
        .collect()
}

#[tokio::test]
async fn happy_path_a_nested_folder() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    std::fs::create_dir_all(fx.root(&p).join("designs")).unwrap();

    let entry = fx
        .service
        .create_folder(p.id, "designs/", "2026")
        .await
        .unwrap();

    assert!(fx.root(&p).join("designs/2026").is_dir());
    assert!(entry.is_folder);
    assert_eq!(entry.path, "designs/2026/");
    assert_eq!(entry.name, "2026");
    assert_eq!(entry.place_id, p.id);
}

/// A folder made in an indexed place is listed at once, with any parent made with it: the place is
/// listed from its index, and the watcher is quiet on the new path.
#[tokio::test]
async fn a_new_folder_is_listed_at_once_in_an_indexed_place() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.service.watch(&[p.id]).await.unwrap();
    wait_ready(&fx, &p).await;
    fx.service
        .create_folder(p.id, "", "confluence")
        .await
        .unwrap();
    fx.service.create_folder(p.id, "a/b", "c").await.unwrap();
    let names =
        |items: Vec<crate::FileEntry>| items.into_iter().map(|e| e.path).collect::<Vec<_>>();
    let top = fx
        .service
        .list_folder(p.id, "", crate::FolderSort::NameAsc, None)
        .await
        .unwrap();
    assert_eq!(names(top.items), vec!["a/", "confluence/"]);
    let below = fx
        .service
        .list_folder(p.id, "a/b/", crate::FolderSort::NameAsc, None)
        .await
        .unwrap();
    assert_eq!(names(below.items), vec!["a/b/c/"]);
}

#[tokio::test]
async fn missing_parent_folders_are_created_too() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::PersonsFolder).await;
    let entry = fx.service.create_folder(p.id, "a/b", "c").await.unwrap();
    assert_eq!(entry.path, "a/b/c/");
    assert!(fx.root(&p).join("a/b/c").is_dir());
}

#[tokio::test]
async fn error_a_name_already_there() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    std::fs::create_dir_all(fx.root(&p).join("designs/2026")).unwrap();
    fx.put(&p, "designs/2026/a.md", b"a");

    let error = fx
        .service
        .create_folder(p.id, "designs/", "2026")
        .await
        .unwrap_err();

    assert_eq!(error.code(), "FILE_MOVE_NAME_TAKEN");
    assert!(fx.root(&p).join("designs/2026/a.md").exists());
}

#[tokio::test]
async fn error_a_name_that_is_not_allowed() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    for name in [
        "a/b", "..", "CON", "notes.", ".hidden", "", "a:b", "lpt1.txt",
    ] {
        let error = fx.service.create_folder(p.id, "", name).await.unwrap_err();
        assert_eq!(error.code(), "FILE_NAME_INVALID", "{name:?}");
    }
    assert_eq!(std::fs::read_dir(fx.root(&p)).unwrap().count(), 0);
}

#[tokio::test]
async fn error_a_linked_page() {
    let fx = fixture().await;
    let w = fx.place("W", PlaceKind::WorkingCopy).await;
    let error = fx.service.create_folder(w.id, "", "x").await.unwrap_err();
    assert_eq!(error.code(), "FILE_FOLDER_PLACE_REFUSED");
    let error = fx.service.rename_entry(w.id, "x", "y").await.unwrap_err();
    assert_eq!(error.code(), "FILE_FOLDER_PLACE_REFUSED");
}

#[tokio::test]
async fn error_an_unknown_place_or_a_path_outside() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    let error = fx
        .service
        .create_folder(crate::PlaceId::new(), "", "x")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "FILE_PLACE_NOT_FOUND");
    let error = fx
        .service
        .create_folder(p.id, "../up", "x")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "FILE_PATH_ESCAPES_PLACE");
    let error = fx.service.rename_entry(p.id, "", "x").await.unwrap_err();
    assert_eq!(
        error.code(),
        "FILE_NAME_INVALID",
        "the root can't be renamed"
    );
}

#[tokio::test]
async fn error_too_deep() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    let at_limit = vec!["d"; crate::MAX_FOLDER_DEPTH - 1].join("/");
    fx.service
        .create_folder(p.id, &at_limit, "last")
        .await
        .unwrap();
    let too_deep = format!("{at_limit}/last");
    let error = fx
        .service
        .create_folder(p.id, &too_deep, "x")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "FILE_FOLDER_TOO_DEEP");
}

#[tokio::test]
async fn error_the_knowledge_folder() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "knowledge/a.md", b"a");
    let error = fx
        .service
        .rename_entry(p.id, "knowledge/", "wiki")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "FILE_FOLDER_KEPT");
    // Folders under it are like any other.
    fx.service
        .create_folder(p.id, "knowledge", "suppliers")
        .await
        .unwrap();
    let moved = fx
        .service
        .rename_entry(p.id, "knowledge/suppliers/", "vendors")
        .await
        .unwrap();
    assert_eq!(moved.path, "knowledge/vendors/");
    // In a person's folder, a folder called knowledge is an ordinary one.
    let mine = fx.place("M", PlaceKind::PersonsFolder).await;
    fx.put(&mine, "knowledge/a.md", b"a");
    let moved = fx
        .service
        .rename_entry(mine.id, "knowledge", "wiki")
        .await
        .unwrap();
    assert_eq!(moved.path, "wiki/");
}

#[tokio::test]
async fn rename_keeps_history() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "old/a.md", b"v1");
    write(&fx, &p, "old/a.md", b"v2").await;
    write(&fx, &p, "old/a.md", b"v3").await;
    assert_eq!(numbers(&fx, &p, "old/a.md").await, vec![1, 2, 3]);

    let moved = fx.service.rename_entry(p.id, "old/", "new").await.unwrap();

    assert_eq!(moved.path, "new/");
    assert_eq!(numbers(&fx, &p, "new/a.md").await, vec![1, 2, 3]);
    assert!(numbers(&fx, &p, "old/a.md").await.is_empty());
    assert!(!fx.root(&p).join("old").exists());
    assert_eq!(std::fs::read(fx.root(&p).join("new/a.md")).unwrap(), b"v3");
    let journal = fx.entries("file_renamed_by_person").await;
    assert_eq!(journal.len(), 1);
    assert_eq!(journal[0].data["files"], 1);
    assert!(fx.entries("file_moved_by_person").await.is_empty());
}

#[tokio::test]
async fn a_file_is_renamed_in_its_folder() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "notes/a.md", b"a");
    write(&fx, &p, "notes/a.md", b"b").await;
    let moved = fx
        .service
        .rename_entry(p.id, "notes/a.md", "b.md")
        .await
        .unwrap();
    assert_eq!(moved.path, "notes/b.md");
    assert_eq!(numbers(&fx, &p, "notes/b.md").await, vec![1, 2]);
}

#[tokio::test]
async fn the_same_name_changes_nothing() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "old/a.md", b"a");
    let moved = fx.service.rename_entry(p.id, "old", "old").await.unwrap();
    assert_eq!(moved.path, "old/");
    assert!(fx.entries("file_renamed_by_person").await.is_empty());
}

#[tokio::test]
async fn a_name_already_there_refuses_the_rename() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "old/a.md", b"a");
    fx.put(&p, "new/b.md", b"b");
    let error = fx
        .service
        .rename_entry(p.id, "old", "new")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "FILE_MOVE_NAME_TAKEN");
    assert!(fx.root(&p).join("old/a.md").exists());
    let error = fx
        .service
        .rename_entry(p.id, "old", "a:b")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "FILE_NAME_INVALID");
}

#[tokio::test]
async fn edge_a_change_of_case_only() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "notes/a.md", b"v1");
    write(&fx, &p, "notes/a.md", b"v2").await;

    let moved = fx
        .service
        .rename_entry(p.id, "notes/", "Notes")
        .await
        .unwrap();

    assert_eq!(moved.path, "Notes/");
    let names: Vec<String> = std::fs::read_dir(fx.root(&p))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["Notes".to_owned()]);
    assert_eq!(numbers(&fx, &p, "Notes/a.md").await, vec![1, 2]);
}

// FS-FO-7, FS-FO-8: bin and restore a folder.

fn bytes(fx: &Fixture, place: &Place, path: &str) -> Vec<u8> {
    std::fs::read(fx.root(place).join(path)).unwrap()
}

#[tokio::test]
async fn bin_and_restore_round_trip() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "old/a.md", b"alpha");
    write(&fx, &p, "old/a.md", b"alpha two").await;
    fx.put(&p, "old/sub/b.md", b"beta");
    std::fs::create_dir_all(fx.root(&p).join("old/empty")).unwrap();
    let mut changes = fx.service.subscribe_changes();

    let ticket = fx.service.move_folder_to_bin(p.id, "old/").await.unwrap();

    assert!(!fx.root(&p).join("old").exists());
    assert_eq!(ticket.path, "old/");
    assert_eq!(
        ticket
            .files
            .iter()
            .map(|t| t.path.as_str())
            .collect::<Vec<_>>(),
        vec!["old/a.md", "old/sub/b.md"]
    );
    assert_eq!(ticket.folders, vec!["old/", "old/empty/", "old/sub/"]);
    let mut removed = Vec::new();
    for _ in 0..3 {
        removed.push(next_change(&mut changes).await);
    }
    removed.sort_by(|a, b| a.path.cmp(&b.path));
    assert_eq!(
        removed.iter().map(|c| c.path.as_str()).collect::<Vec<_>>(),
        vec!["old/", "old/a.md", "old/sub/b.md"]
    );
    assert!(removed
        .iter()
        .all(|c| c.change == crate::PlaceChangeKind::Removed && c.by_ordin));
    let journal = fx.entries("folder_moved_to_bin").await;
    assert_eq!(journal.len(), 1);
    assert_eq!(journal[0].data["files"], 2);
    // The history rows stay.
    assert_eq!(numbers(&fx, &p, "old/a.md").await, vec![1, 2]);

    let entry = fx.service.restore_folder_from_bin(&ticket).await.unwrap();

    assert_eq!(entry.path, "old/");
    assert!(entry.is_folder);
    assert_eq!(bytes(&fx, &p, "old/a.md"), b"alpha two");
    assert_eq!(bytes(&fx, &p, "old/sub/b.md"), b"beta");
    assert!(fx.root(&p).join("old/empty").is_dir());
}

#[tokio::test]
async fn an_edit_made_outside_is_kept_before_binning() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    write(&fx, &p, "old/a.md", b"recorded").await;
    std::fs::write(fx.root(&p).join("old/a.md"), b"edited outside").unwrap();
    let ticket = fx.service.move_folder_to_bin(p.id, "old").await.unwrap();
    fx.service.restore_folder_from_bin(&ticket).await.unwrap();
    assert_eq!(bytes(&fx, &p, "old/a.md"), b"edited outside");
}

#[tokio::test]
async fn error_an_agent_is_writing_inside() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    let abs = fx.put(&p, "old/a.md", b"a");
    let run = ordin_types::RunId::new();
    fx.service
        .open_agent_write(run, "Write", crate::AgentWriteTarget::File(abs))
        .await
        .unwrap();

    let error = fx
        .service
        .move_folder_to_bin(p.id, "old/")
        .await
        .unwrap_err();

    assert_eq!(error.code(), "FILE_MOVE_IN_USE");
    match error {
        crate::FileError::MoveInUse { by_run } => assert_eq!(by_run, run),
        other => panic!("{other:?}"),
    }
    assert!(fx.root(&p).join("old/a.md").exists());
}

#[tokio::test]
async fn error_too_many_files() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    let big = fx.root(&p).join("big");
    std::fs::create_dir_all(&big).unwrap();
    for n in 0..=crate::FOLDER_BIN_MAX_FILES {
        std::fs::write(big.join(format!("{n}.txt")), b"x").unwrap();
    }

    let error = fx
        .service
        .move_folder_to_bin(p.id, "big/")
        .await
        .unwrap_err();

    assert_eq!(error.code(), "FILE_FOLDER_TOO_LARGE");
    match error {
        crate::FileError::FolderTooLarge { files } => assert_eq!(files, 5_001),
        other => panic!("{other:?}"),
    }
    assert!(big.join("0.txt").exists());
    assert!(fx
        .service
        .versions(p.id, "big/0.txt")
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn error_the_knowledge_folder_is_not_binned() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "knowledge/a.md", b"a");
    let error = fx
        .service
        .move_folder_to_bin(p.id, "knowledge/")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "FILE_FOLDER_KEPT");
    fx.put(&p, "knowledge/suppliers/b.md", b"b");
    fx.service
        .move_folder_to_bin(p.id, "knowledge/suppliers/")
        .await
        .unwrap();
    assert!(!fx.root(&p).join("knowledge/suppliers").exists());
}

#[tokio::test]
async fn error_no_bin_moves_nothing() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "old/a.md", b"a");
    *fx.bin.available.lock().unwrap() = false;
    let error = fx
        .service
        .move_folder_to_bin(p.id, "old/")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "FILE_BIN_UNAVAILABLE");
    assert!(fx.root(&p).join("old/a.md").exists());
}

#[tokio::test]
async fn error_restore_over_an_existing_path() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "old/a.md", b"a");
    let ticket = fx.service.move_folder_to_bin(p.id, "old/").await.unwrap();
    fx.put(&p, "old/other.md", b"new");

    let error = fx
        .service
        .restore_folder_from_bin(&ticket)
        .await
        .unwrap_err();

    assert_eq!(error.code(), "FILE_RESTORE_TARGET_EXISTS");
    assert!(!fx.root(&p).join("old/a.md").exists());
    assert_eq!(bytes(&fx, &p, "old/other.md"), b"new");
}

#[tokio::test]
async fn restore_where_one_version_copy_is_missing() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "old/a.md", b"alpha");
    fx.put(&p, "old/b.md", b"beta");
    let ticket = fx.service.move_folder_to_bin(p.id, "old/").await.unwrap();
    let gone = fx
        .service
        .versions(p.id, "old/a.md")
        .await
        .unwrap()
        .pop()
        .unwrap();
    std::fs::remove_file(crate::versions::copy_path(
        &fx.service.versions_dir,
        &gone.hash.0,
    ))
    .unwrap();

    fx.service.restore_folder_from_bin(&ticket).await.unwrap();

    assert!(!fx.root(&p).join("old/a.md").exists());
    assert_eq!(bytes(&fx, &p, "old/b.md"), b"beta");
}

#[tokio::test]
async fn restore_where_every_version_copy_is_missing() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "old/a.md", b"alpha");
    let ticket = fx.service.move_folder_to_bin(p.id, "old/").await.unwrap();
    let gone = fx
        .service
        .versions(p.id, "old/a.md")
        .await
        .unwrap()
        .pop()
        .unwrap();
    std::fs::remove_file(crate::versions::copy_path(
        &fx.service.versions_dir,
        &gone.hash.0,
    ))
    .unwrap();

    let error = fx
        .service
        .restore_folder_from_bin(&ticket)
        .await
        .unwrap_err();

    assert_eq!(error.code(), "FILE_VERSION_COPY_MISSING");
    assert!(
        !fx.root(&p).join("old").exists(),
        "the created folders are removed"
    );
}

#[tokio::test]
async fn ordin_s_own_folder_changes_are_announced() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    let mut changes = fx.service.subscribe_changes();
    fx.service.create_folder(p.id, "", "made").await.unwrap();
    let made = next_change(&mut changes).await;
    assert_eq!(made.path, "made/");
    assert_eq!(made.change, crate::PlaceChangeKind::Created);
    assert!(made.by_ordin);

    fx.put(&p, "old/a.md", b"a");
    fx.service.rename_entry(p.id, "old", "new").await.unwrap();
    let mut seen = Vec::new();
    for _ in 0..2 {
        seen.push(next_change(&mut changes).await);
    }
    assert!(seen.iter().any(|c| c.path == "new/"
        && c.change
            == crate::PlaceChangeKind::Renamed {
                from: "old/".to_owned()
            }));
    assert!(seen.iter().any(|c| c.path == "new/a.md"
        && c.change
            == crate::PlaceChangeKind::Renamed {
                from: "old/a.md".to_owned()
            }));
}

// ---- Folders of groups and the listing for agents (FS-GR-1, FS-GR-3)

async fn top_level(fx: &Fixture, place: &Place, folder: &str) -> Vec<String> {
    fx.service
        .list_folder(place.id, folder, crate::FolderSort::NameAsc, None)
        .await
        .unwrap()
        .items
        .into_iter()
        .map(|e| e.path)
        .collect()
}

// spec: ordin-desktop/components/FileService#FS-GR-1
#[tokio::test]
async fn an_empty_folder_is_removed() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.service.watch(&[p.id]).await.unwrap();
    wait_ready(&fx, &p).await;
    fx.service
        .create_folder(p.id, "", "confluence")
        .await
        .unwrap();
    let mut changes = fx.service.subscribe_changes();

    fx.service
        .remove_empty_folder(p.id, "confluence")
        .await
        .unwrap();

    assert!(!fx.root(&p).join("confluence").exists());
    let removed = next_change(&mut changes).await;
    assert_eq!(removed.path, "confluence/");
    assert_eq!(removed.change, crate::PlaceChangeKind::Removed);
    assert!(removed.by_ordin);
    assert!(
        no_change(&mut changes, std::time::Duration::from_millis(1_500)).await,
        "the watcher does not announce it a second time"
    );
    assert!(
        top_level(&fx, &p, "").await.is_empty(),
        "its index row is gone"
    );
}

// spec: ordin-desktop/components/FileService#FS-GR-1
#[tokio::test]
async fn error_a_folder_with_a_hidden_file() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "a/.DS_Store", b"x");

    let error = fx.service.remove_empty_folder(p.id, "a").await.unwrap_err();

    assert_eq!(error.code(), "FILE_FOLDER_NOT_EMPTY");
    assert!(
        fx.root(&p).join("a/.DS_Store").is_file(),
        "the folder stays"
    );
}

// spec: ordin-desktop/components/FileService#FS-GR-1
#[tokio::test]
async fn remove_empty_folder_refusals() {
    let fx = fixture().await;
    let own = fx.place("Own", PlaceKind::WorkspaceFolder).await;
    let persons = fx.place("Mine", PlaceKind::PersonsFolder).await;
    std::fs::create_dir_all(fx.root(&own).join("knowledge/notes")).unwrap();
    std::fs::create_dir_all(fx.root(&persons).join("empty")).unwrap();

    let code = |r: Result<(), crate::FileError>| r.unwrap_err().code();
    assert_eq!(
        code(fx.service.remove_empty_folder(persons.id, "empty").await),
        "FILE_FOLDER_PLACE_REFUSED"
    );
    assert!(fx.root(&persons).join("empty").is_dir());
    for kept in ["", "/", "knowledge", "knowledge/notes"] {
        assert_eq!(
            code(fx.service.remove_empty_folder(own.id, kept).await),
            "FILE_FOLDER_KEPT",
            "{kept:?}"
        );
    }
    assert!(fx.root(&own).join("knowledge/notes").is_dir());
    assert_eq!(
        code(fx.service.remove_empty_folder(own.id, "missing").await),
        "FILE_NOT_FOUND"
    );
    fx.put(&own, "file.md", b"x");
    assert_eq!(
        code(fx.service.remove_empty_folder(own.id, "file.md").await),
        "FILE_NOT_FOUND"
    );
}

// spec: ordin-desktop/components/FileService#FS-GR-3
#[tokio::test]
async fn the_listing_is_never_listed() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "a.md", b"a");
    // Listed from disk before the place is indexed.
    fx.service
        .write_listing(p.id, b"# Documents in this workspace\n".to_vec())
        .await
        .unwrap();
    assert_eq!(
        std::fs::read(fx.root(&p).join(".ordin/groups.md")).unwrap(),
        b"# Documents in this workspace\n"
    );
    assert_eq!(top_level(&fx, &p, "").await, vec!["a.md"]);

    // Listed from the index, through a rescan and a second write the watcher sees.
    let mut changes = fx.service.subscribe_changes();
    fx.service.watch(&[p.id]).await.unwrap();
    wait_ready(&fx, &p).await;
    fx.service
        .write_listing(
            p.id,
            b"# Documents in this workspace\n\n## (top)\n".to_vec(),
        )
        .await
        .unwrap();
    assert!(
        no_change(&mut changes, std::time::Duration::from_millis(1_500)).await,
        "no PlaceChange for the listing"
    );
    assert_eq!(top_level(&fx, &p, "").await, vec!["a.md"]);
    let names: Vec<String> = std::fs::read_dir(fx.root(&p).join(".ordin"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["groups.md"], "no temporary file is left");
    let hits = fx.service.search(&[p.id], "groups", 10).await.unwrap();
    assert!(hits.hits.is_empty(), "the listing is not searched");
}

// spec: ordin-desktop/components/FileService#FS-GR-3
#[tokio::test]
async fn write_listing_refusals() {
    let fx = fixture().await;
    let own = fx.place("Own", PlaceKind::WorkspaceFolder).await;
    let persons = fx.place("Mine", PlaceKind::PersonsFolder).await;
    let refused = fx
        .service
        .write_listing(persons.id, b"x".to_vec())
        .await
        .unwrap_err();
    assert_eq!(refused.code(), "FILE_FOLDER_PLACE_REFUSED");
    assert!(!fx.root(&persons).join(".ordin").exists());
    let large = fx
        .service
        .write_listing(own.id, vec![b'x'; 1024 * 1024 + 1])
        .await
        .unwrap_err();
    assert_eq!(large.code(), "FILE_TOO_LARGE");
    fx.service
        .write_listing(own.id, vec![b'x'; 1024 * 1024])
        .await
        .unwrap();
}

/// Only the own folder root's `.ordin` is Ordin's: a person's `.ordin` folder deeper down, or in
/// their own folder, is indexed and listed as any other folder.
// spec: ordin-desktop/components/FileService#FS-GR-3
#[tokio::test]
async fn a_persons_ordin_folder_elsewhere_is_not_hidden() {
    let fx = fixture().await;
    let own = fx.place("Own", PlaceKind::WorkspaceFolder).await;
    let persons = fx.place("Mine", PlaceKind::PersonsFolder).await;
    fx.put(&own, "a/.ordin/notes.md", b"n");
    fx.put(&persons, ".ordin/notes.md", b"n");
    fx.service.watch(&[own.id, persons.id]).await.unwrap();
    wait_ready(&fx, &own).await;
    wait_ready(&fx, &persons).await;
    fx.service
        .write_listing(own.id, b"x".to_vec())
        .await
        .unwrap();

    assert_eq!(top_level(&fx, &own, "").await, vec!["a/"]);
    assert_eq!(top_level(&fx, &own, "a").await, vec!["a/.ordin/"]);
    assert_eq!(
        top_level(&fx, &own, "a/.ordin").await,
        vec!["a/.ordin/notes.md"]
    );
    assert_eq!(top_level(&fx, &persons, "").await, vec![".ordin/"]);
}

// spec: ordin-desktop/components/FileService#FS-ND-1
#[tokio::test]
async fn a_new_document_without_an_ending_is_markdown_and_the_persons() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    std::fs::create_dir_all(fx.root(&p).join("meetings")).unwrap();
    let entry = fx
        .service
        .create_document(p.id, "meetings/", "monday")
        .await
        .unwrap();
    assert_eq!(entry.path, "meetings/monday.md");
    assert_eq!((entry.kind.as_str(), entry.size_bytes), ("md", 0));
    assert!(entry.has_versions);
    assert_eq!(
        std::fs::read(fx.root(&p).join("meetings/monday.md")).unwrap(),
        b""
    );
    let versions: Vec<String> =
        sqlx::query_scalar("SELECT origin FROM file_versions WHERE path = 'meetings/monday.md'")
            .fetch_all(fx.pool())
            .await
            .unwrap();
    assert_eq!(versions.len(), 1);
    assert!(versions[0].contains("person"), "{versions:?}");
    // An ending has a letter, so the number of a plan is none.
    let plan = fx
        .service
        .create_document(p.id, "", "Plan 1.2")
        .await
        .unwrap();
    assert_eq!(plan.path, "Plan 1.2.md");
    let prices = fx
        .service
        .create_document(p.id, "", "prices.CSV")
        .await
        .unwrap();
    assert_eq!(prices.kind, "csv");
}

// spec: ordin-desktop/components/FileService#FS-ND-3
#[tokio::test]
async fn a_new_document_never_overwrites() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::PersonsFolder).await;
    let (a, b) = tokio::join!(
        fx.service.create_document(p.id, "", "monday"),
        fx.service.create_document(p.id, "", "monday")
    );
    let refused = match (a, b) {
        (Ok(_), Err(e)) | (Err(e), Ok(_)) => e,
        other => panic!("one document and one refusal, not {other:?}"),
    };
    assert_eq!(refused.code(), "FILE_MOVE_NAME_TAKEN");
    fx.put(&p, "tuesday.md", b"what was said");
    let error = fx
        .service
        .create_document(p.id, "", "Tuesday.md")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "FILE_MOVE_NAME_TAKEN");
    assert_eq!(
        std::fs::read(fx.root(&p).join("tuesday.md")).unwrap(),
        b"what was said"
    );
    // A document that was moved to the Bin leaves its name free.
    fx.service.move_to_bin(p.id, "monday.md").await.unwrap();
    fx.service
        .create_document(p.id, "", "monday")
        .await
        .unwrap();
}

// spec: ordin-desktop/components/FileService#FS-ND-2
#[tokio::test]
async fn a_new_document_that_cannot_be_made_leaves_nothing() {
    let fx = fixture().await;
    let own = fx.place("P", PlaceKind::WorkspaceFolder).await;
    let copy = fx.place("C", PlaceKind::WorkingCopy).await;
    std::fs::create_dir_all(fx.root(&own).join("knowledge")).unwrap();
    for (place, folder, name, code) in [
        (&own, "", "offer.docx", "FILE_NEW_KIND_UNSUPPORTED"),
        (&own, "", "page.html", "FILE_NEW_KIND_UNSUPPORTED"),
        (&own, "", "a/b", "FILE_NAME_INVALID"),
        (&own, "", "notes.", "FILE_NAME_INVALID"),
        (&own, "", "CON", "FILE_NAME_INVALID"),
        (&own, "knowledge/", "page", "FILE_FOLDER_KEPT"),
        (&own, "gone/", "monday", "FILE_WRITE_FAILED"),
        (&own, "../up", "monday", "FILE_PATH_ESCAPES_PLACE"),
        (&copy, "", "monday", "FILE_FOLDER_PLACE_REFUSED"),
    ] {
        let error = fx
            .service
            .create_document(place.id, folder, name)
            .await
            .unwrap_err();
        assert_eq!(error.code(), code, "{folder}{name}");
    }
    let left: Vec<_> = std::fs::read_dir(fx.root(&own)).unwrap().collect();
    assert_eq!(left.len(), 1, "only the knowledge folder: {left:?}");
}

// Scenario: Edge case - a file with the line ends of Windows
// spec: ordin-desktop/components/FileService#FS-ND-4
#[tokio::test]
async fn a_saved_text_document_keeps_its_line_ends() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::PersonsFolder).await;
    for (name, before, after) in [
        ("prices.csv", "a,1\r\nb,2\r\n", "a,1\r\nb,3\r\n"),
        ("plain.csv", "a,1\nb,2\n", "a,1\nb,3\n"),
        ("mixed.csv", "a,1\r\nb,2\n", "a,1\nb,3\n"),
        ("empty.csv", "", "a,1\nb,3\n"),
    ] {
        fx.put(&p, name, before.as_bytes());
        fx.service
            .save_person_edit(p.id, name, b"a,1\nb,3\n".to_vec())
            .await
            .unwrap();
        let saved = std::fs::read_to_string(fx.root(&p).join(name)).unwrap();
        assert_eq!(saved, after, "{name}");
    }
}
