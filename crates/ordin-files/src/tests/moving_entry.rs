//! The person moves a file or folder (FileService.md FS-MV-1 to FS-MV-7), one test per scenario.

use ordin_types::RunId;

use super::support::*;
use crate::types::{MoveEntry, OnClash, WriteVersion};
use crate::{AgentWriteTarget, FileVersionOrigin, Place, PlaceKind};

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

fn mv(from: &Place, path: &str, to: &Place, folder: &str, on_clash: OnClash) -> MoveEntry {
    MoveEntry {
        from_place: from.id,
        from: path.to_owned(),
        to_place: to.id,
        to_folder: folder.to_owned(),
        on_clash,
    }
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

async fn code(fx: &Fixture, m: MoveEntry) -> &'static str {
    fx.service.move_entry(m).await.unwrap_err().code()
}

#[tokio::test]
async fn happy_path_a_file_moves_to_another_folder_and_keeps_its_versions() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "notes/a.md", b"v1");
    write(&fx, &p, "notes/a.md", b"v2").await;
    write(&fx, &p, "notes/a.md", b"v3").await;
    std::fs::create_dir_all(fx.root(&p).join("designs")).unwrap();

    let moved = fx
        .service
        .move_entry(mv(&p, "notes/a.md", &p, "designs/", OnClash::Ask))
        .await
        .unwrap();

    assert_eq!(
        (moved.place_id, moved.path.as_str()),
        (p.id, "designs/a.md")
    );
    assert_eq!(numbers(&fx, &p, "designs/a.md").await, vec![1, 2, 3]);
    assert!(numbers(&fx, &p, "notes/a.md").await.is_empty());
    assert!(!fx.root(&p).join("notes/a.md").exists());
    assert_eq!(
        std::fs::read(fx.root(&p).join("designs/a.md")).unwrap(),
        b"v3"
    );
    let entry = fx.entries("file_moved_by_person").await;
    assert_eq!(entry.len(), 1);
    assert_eq!(entry[0].data["files"], 1);
    assert_eq!(entry[0].data["versions"], 3);
    assert!(!entry[0].data.to_string().contains("a.md"), "no path text");
}

#[tokio::test]
async fn happy_path_between_two_places() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    let q = fx.place("Q", PlaceKind::PersonsFolder).await;
    fx.put(&p, "a.md", b"v1");
    write(&fx, &p, "a.md", b"v2").await;

    let moved = fx
        .service
        .move_entry(mv(&p, "a.md", &q, "", OnClash::Ask))
        .await
        .unwrap();

    assert_eq!((moved.place_id, moved.path.as_str()), (q.id, "a.md"));
    assert_eq!(numbers(&fx, &q, "a.md").await, vec![1, 2]);
    assert!(numbers(&fx, &p, "a.md").await.is_empty());
    assert!(fx.root(&q).join("a.md").exists());
}

#[tokio::test]
async fn happy_path_a_folder_with_its_files() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "old/x.md", b"x1");
    write(&fx, &p, "old/x.md", b"x2").await;
    // y has no version yet: it gets its baseline before the move.
    fx.put(&p, "old/sub/y.md", b"y1");

    let moved = fx
        .service
        .move_entry(mv(&p, "old/", &p, "archive/", OnClash::Ask))
        .await
        .unwrap();

    assert_eq!(moved.path, "archive/old/");
    assert_eq!(numbers(&fx, &p, "archive/old/x.md").await, vec![1, 2]);
    assert_eq!(numbers(&fx, &p, "archive/old/sub/y.md").await, vec![1]);
    assert!(!fx.root(&p).join("old").exists());
    assert_eq!(
        std::fs::read(fx.root(&p).join("archive/old/sub/y.md")).unwrap(),
        b"y1"
    );
}

#[tokio::test]
async fn error_a_name_already_there_asked() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "a.md", b"moving");
    fx.put(&p, "designs/a.md", b"staying");

    let err = fx
        .service
        .move_entry(mv(&p, "a.md", &p, "designs/", OnClash::Ask))
        .await
        .unwrap_err();

    assert!(matches!(&err, crate::FileError::MoveNameTaken { name } if name == "a.md"));
    assert_eq!(std::fs::read(fx.root(&p).join("a.md")).unwrap(), b"moving");
    assert_eq!(
        std::fs::read(fx.root(&p).join("designs/a.md")).unwrap(),
        b"staying"
    );
}

#[tokio::test]
async fn edge_keep_both() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "a.md", b"moving");
    fx.put(&p, "designs/a.md", b"staying");
    // Versions with no file count as taken too: (2) is skipped.
    write(&fx, &p, "designs/a (2).md", b"old").await;
    std::fs::remove_file(fx.root(&p).join("designs/a (2).md")).unwrap();

    let moved = fx
        .service
        .move_entry(mv(&p, "a.md", &p, "designs/", OnClash::KeepBoth))
        .await
        .unwrap();

    assert_eq!(moved.path, "designs/a (3).md");
    assert_eq!(
        std::fs::read(fx.root(&p).join("designs/a (3).md")).unwrap(),
        b"moving"
    );
    assert_eq!(
        std::fs::read(fx.root(&p).join("designs/a.md")).unwrap(),
        b"staying"
    );
}

#[tokio::test]
async fn error_a_refused_place() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "a.md", b"a");
    for kind in [
        PlaceKind::WorkingCopy,
        PlaceKind::AgentFolder,
        PlaceKind::CodingTaskWorktree,
    ] {
        let w = fx.place(&format!("{kind:?}"), kind).await;
        assert_eq!(
            code(&fx, mv(&p, "a.md", &w, "", OnClash::Ask)).await,
            "FILE_MOVE_PLACE_REFUSED"
        );
        fx.put(&w, "b.md", b"b");
        assert_eq!(
            code(&fx, mv(&w, "b.md", &p, "", OnClash::Ask)).await,
            "FILE_MOVE_PLACE_REFUSED"
        );
    }
    assert!(fx.root(&p).join("a.md").exists());
}

#[tokio::test]
async fn error_a_code_repositorys_folder() {
    let fx = fixture().await;
    let r = fx.place("R", PlaceKind::PersonsFolder).await;
    std::fs::create_dir_all(fx.root(&r).join(".git")).unwrap();
    fx.put(&r, "src/a.go", b"package a");

    assert_eq!(
        code(&fx, mv(&r, "src/a.go", &r, "lib/", OnClash::Ask)).await,
        "FILE_MOVE_PLACE_REFUSED"
    );
    assert!(fx.root(&r).join("src/a.go").exists());
}

#[tokio::test]
async fn error_an_agent_is_writing_it() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    let abs = fx.put(&p, "a.md", b"a");
    fx.put(&p, "old/b.md", b"b");
    let abs_b = fx.root(&p).join("old/b.md");
    let run = RunId::new();
    fx.service
        .open_agent_write(run, "Write", AgentWriteTarget::File(abs))
        .await
        .unwrap();
    fx.service
        .open_agent_write(run, "Write", AgentWriteTarget::File(abs_b))
        .await
        .unwrap();

    let err = fx
        .service
        .move_entry(mv(&p, "a.md", &p, "designs/", OnClash::Ask))
        .await
        .unwrap_err();
    assert!(matches!(err, crate::FileError::MoveInUse { by_run } if by_run == run));
    // A file under a moved folder counts.
    assert_eq!(
        code(&fx, mv(&p, "old/", &p, "designs/", OnClash::Ask)).await,
        "FILE_MOVE_IN_USE"
    );
    assert!(fx.root(&p).join("a.md").exists());

    // A claim over every path refuses every move while it is open.
    let other = RunId::new();
    fx.service.agent_run_ended(run).await.unwrap();
    fx.put(&p, "c.md", b"c");
    fx.service
        .open_agent_write(other, "Bash", AgentWriteTarget::Anywhere)
        .await
        .unwrap();
    assert_eq!(
        code(&fx, mv(&p, "c.md", &p, "designs/", OnClash::Ask)).await,
        "FILE_MOVE_IN_USE"
    );
}

#[tokio::test]
async fn error_a_folder_into_itself() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "old/sub/y.md", b"y");
    for target in ["old/sub/", "old/"] {
        assert_eq!(
            code(&fx, mv(&p, "old/", &p, target, OnClash::Ask)).await,
            "FILE_MOVE_INTO_ITSELF"
        );
    }
    assert!(fx.root(&p).join("old/sub/y.md").exists());
}

#[tokio::test]
async fn edges_of_paths() {
    let fx = fixture().await;
    let p = fx.place("P", PlaceKind::WorkspaceFolder).await;
    fx.put(&p, "notes/a.md", b"a");
    // The folder it is already in: nothing happens.
    let same = fx
        .service
        .move_entry(mv(&p, "notes/a.md", &p, "notes", OnClash::Ask))
        .await
        .unwrap();
    assert_eq!(same.path, "notes/a.md");
    assert!(fx.entries("file_moved_by_person").await.is_empty());
    for (from, folder, want) in [
        ("gone.md", "", "FILE_NOT_FOUND"),
        ("notes/a.md", "../x", "FILE_PATH_ESCAPES_PLACE"),
        ("", "x", "FVER_PATH_INVALID"),
    ] {
        assert_eq!(
            code(&fx, mv(&p, from, &p, folder, OnClash::Ask)).await,
            want,
            "{from} → {folder}"
        );
    }
    let mut unknown = mv(&p, "notes/a.md", &p, "", OnClash::Ask);
    unknown.to_place = crate::PlaceId::new();
    assert_eq!(code(&fx, unknown).await, "FILE_PLACE_NOT_FOUND");
    // A missing target folder is created.
    let moved = fx
        .service
        .move_entry(mv(&p, "notes/a.md", &p, "new/deep", OnClash::Ask))
        .await
        .unwrap();
    assert_eq!(moved.path, "new/deep/a.md");
}
