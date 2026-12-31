//! The amendment "Copied local folders of a team workspace (ADR-141)" of WorkspaceService.md: one
//! test per row of its Error Table, one per Gherkin scenario, the 50 MiB and 500 MiB edges, the link
//! replacement, the end of a team workspace (WS-SY-6) and the migration test of step 8 (WS-SY-7).

use ordin_files::{PlaceChange, PlaceChangeKind};
use ordin_types::domain::places::{FolderAccess, Grantee};
use ordin_types::time::Timestamp;
use ordin_types::{AgentInstanceId, PlaceId, SourceLinkId, WorkspaceId};

use super::support::*;
use crate::{
    LinkLocation, WorkspaceError, TEAM_DOCUMENTS_FOLDER_MAX_BYTES, TEAM_DOCUMENT_MAX_BYTES,
};

fn code<T: std::fmt::Debug>(result: Result<T, WorkspaceError>) -> &'static str {
    result.expect_err("an error").code()
}

fn key() -> String {
    uuid::Uuid::now_v7().to_string()
}

/// A team workspace: a workspace with its results folder.
async fn team(env: &Env, name: &str) -> ordin_workspaces::Workspace {
    let ws = env.create_workspace(name).await;
    env.service.make_results_folder(ws.id).await.unwrap();
    ws
}

/// A file of `len` bytes; sparse when large, so no test writes hundreds of MiB.
fn file_of(dir: &std::path::Path, name: &str, len: u64) {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    let file = std::fs::File::create(path).unwrap();
    file.set_len(len).unwrap();
}

/// A local folder `name` holding `files` (path, bytes), linked to `ws`.
async fn linked(
    env: &Env,
    ws: WorkspaceId,
    name: &str,
    files: &[(&str, u64)],
) -> (SourceLinkId, PlaceId, std::path::PathBuf) {
    let dir = env.folder(name);
    for (path, len) in files {
        file_of(&dir, path, *len);
    }
    let link = env
        .service
        .add_link(
            ws,
            LinkLocation::LocalFolder {
                path: dir.to_string_lossy().into_owned(),
            },
            None,
        )
        .await
        .unwrap();
    (link.id, link.place_id.unwrap(), dir)
}

async fn dir_of(env: &Env, place: PlaceId) -> std::path::PathBuf {
    std::path::PathBuf::from(env.files.place(place).await.unwrap().path)
}

fn changed(place: PlaceId, path: &str, change: PlaceChangeKind) -> PlaceChange {
    PlaceChange {
        place_id: place,
        path: path.to_owned(),
        change,
        observed_at: Timestamp::now(),
        by_ordin: false,
        version: None,
        origin: None,
    }
}

const MIB: u64 = 1024 * 1024;

// ---- Error Table (rows added)

#[tokio::test]
async fn ws_folder_too_large_for_a_folder_over_500_mib() {
    let env = Env::new().await;
    let ws = team(&env, "A").await;
    // 51 files of 10 MiB: 510 MiB, each under the 50 MiB limit.
    let files: Vec<(String, u64)> = (0..51)
        .map(|n| (format!("s{n:02}.pdf"), 10 * MIB))
        .collect();
    let refs: Vec<(&str, u64)> = files.iter().map(|(p, l)| (p.as_str(), *l)).collect();
    let (link, _, _) = linked(&env, ws.id, "Scans", &refs).await;
    let survey = env.service.survey_local_folder(ws.id, link).await.unwrap();
    assert!(survey.folder_too_large);
    assert_eq!(
        code(env.service.copy_local_folder(ws.id, link, &key()).await),
        "WS_FOLDER_TOO_LARGE"
    );
}

#[tokio::test]
async fn ws_documents_folder_not_found_for_an_unknown_key() {
    let env = Env::new().await;
    let ws = team(&env, "A").await;
    let k = key();
    assert_eq!(
        code(env.service.read_document(ws.id, &k, "a.md").await),
        "WS_DOCUMENTS_FOLDER_NOT_FOUND"
    );
    assert_eq!(
        code(
            env.service
                .store_team_document(ws.id, &k, "a.md", b"a".to_vec())
                .await
        ),
        "WS_DOCUMENTS_FOLDER_NOT_FOUND"
    );
    assert_eq!(
        code(env.service.remove_team_document(ws.id, &k, "a.md").await),
        "WS_DOCUMENTS_FOLDER_NOT_FOUND"
    );
    assert_eq!(
        code(
            env.service
                .mark_documents_sent(
                    ws.id,
                    vec![(
                        k.clone(),
                        "a.md".to_owned(),
                        crate::Sha256Hex("0".repeat(64))
                    )]
                )
                .await
        ),
        "WS_DOCUMENTS_FOLDER_NOT_FOUND"
    );
}

#[tokio::test]
async fn ws_not_team_for_a_documents_folder_of_a_workspace_with_no_results_folder() {
    let env = Env::new().await;
    let ws = env.create_workspace("A").await;
    assert_eq!(
        code(
            env.service
                .make_team_documents_folder(ws.id, &key(), "Contracts")
                .await
        ),
        "WS_NOT_TEAM"
    );
    let (link, _, _) = linked(&env, ws.id, "Contracts", &[("a.md", 1)]).await;
    assert_eq!(
        code(env.service.copy_local_folder(ws.id, link, &key()).await),
        "WS_NOT_TEAM"
    );
}

#[tokio::test]
async fn ws_result_path_invalid_for_a_path_that_breaks_the_rule() {
    let env = Env::new().await;
    let ws = team(&env, "A").await;
    let k = key();
    env.service
        .make_team_documents_folder(ws.id, &k, "Contracts")
        .await
        .unwrap();
    for bad in ["", "/a.md", ".hidden", "a/CON.txt", "a:b.md"] {
        assert_eq!(
            code(
                env.service
                    .store_team_document(ws.id, &k, bad, b"a".to_vec())
                    .await
            ),
            "WS_RESULT_PATH_INVALID",
            "{bad}"
        );
        assert_eq!(
            code(env.service.read_document(ws.id, &k, bad).await),
            "WS_RESULT_PATH_INVALID",
            "{bad}"
        );
        assert_eq!(
            code(env.service.remove_team_document(ws.id, &k, bad).await),
            "WS_RESULT_PATH_INVALID",
            "{bad}"
        );
    }
}

#[tokio::test]
async fn ws_file_too_large_for_a_document_from_the_team_over_50_mib() {
    let env = Env::new().await;
    let ws = team(&env, "A").await;
    let k = key();
    env.service
        .make_team_documents_folder(ws.id, &k, "Contracts")
        .await
        .unwrap();
    let over = vec![0u8; (TEAM_DOCUMENT_MAX_BYTES + 1) as usize];
    assert_eq!(
        code(
            env.service
                .store_team_document(ws.id, &k, "big.bin", over)
                .await
        ),
        "WS_FILE_TOO_LARGE"
    );
    let at = vec![0u8; TEAM_DOCUMENT_MAX_BYTES as usize];
    env.service
        .store_team_document(ws.id, &k, "edge.bin", at)
        .await
        .unwrap();
}

#[tokio::test]
async fn ws_files_failed_and_src_name_invalid_for_the_documents_folder() {
    let env = Env::new().await;
    let ws = team(&env, "A").await;
    assert_eq!(
        code(
            env.service
                .make_team_documents_folder(ws.id, "short", "Contracts")
                .await
        ),
        "SRC_NAME_INVALID"
    );
    assert_eq!(
        code(
            env.service
                .make_team_documents_folder(ws.id, &key(), "")
                .await
        ),
        "SRC_NAME_INVALID"
    );
    let k = key();
    env.service
        .make_team_documents_folder(ws.id, &k, "Contracts")
        .await
        .unwrap();
    // Reading a document that is not there is the File Service's failure.
    assert_eq!(
        code(env.service.read_document(ws.id, &k, "missing.md").await),
        "WS_FILES_FAILED"
    );
}

#[tokio::test]
async fn ws_link_not_found_for_a_link_that_is_not_an_active_local_folder_of_the_workspace() {
    let env = Env::new().await;
    let a = team(&env, "A").await;
    let b = team(&env, "B").await;
    let (link, _, _) = linked(&env, a.id, "Contracts", &[("a.md", 1)]).await;
    assert_eq!(
        code(env.service.survey_local_folder(b.id, link).await),
        "WS_LINK_NOT_FOUND"
    );
    assert_eq!(
        code(
            env.service
                .survey_local_folder(a.id, SourceLinkId::new())
                .await
        ),
        "WS_LINK_NOT_FOUND"
    );
}

// ---- Acceptance Criteria

// spec: ordin-desktop/components/WorkspaceService#WS-SY-3
#[tokio::test]
async fn happy_path_a_local_folder_is_copied_and_its_grants_follow() {
    let env = Env::new().await;
    let ws = team(&env, "W").await;
    let (link, link_place, dir) =
        linked(&env, ws.id, "Contracts", &[("a.md", 10), ("sub/b.md", 20)]).await;
    let analyst = Grantee::AgentInstance {
        agent_instance_id: AgentInstanceId::new(),
    };
    env.service
        .set_grant(
            ws.id,
            analyst,
            link_place,
            Some(FolderAccess::ReadAndChange),
        )
        .await
        .unwrap();
    let k = key();
    let copied = env
        .service
        .copy_local_folder(ws.id, link, &k)
        .await
        .unwrap();
    assert_eq!(copied.copied, 2);
    assert!(copied.left_here.is_empty());
    assert_eq!(copied.place.friendly_name, "Contracts");
    // The team documents folder holds both files, unsent.
    let folders = env.service.team_documents_folders(ws.id).await.unwrap();
    assert_eq!(folders.len(), 1);
    assert_eq!(folders[0].key, k);
    assert_eq!(folders[0].place_id, copied.place.id);
    let team_dir = dir_of(&env, copied.place.id).await;
    assert!(team_dir.join("a.md").is_file());
    assert!(team_dir.join("sub/b.md").is_file());
    let unsent = env.service.unsent_documents(ws.id).await.unwrap();
    let paths: Vec<_> = unsent.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["a.md", "sub/b.md"]);
    assert!(unsent.iter().all(|f| !f.removed && f.key == k));
    // The grant follows.
    let grants = env.service.grants(ws.id).await.unwrap();
    assert!(grants.iter().any(|g| g.place_id == copied.place.id
        && g.grantee == analyst
        && g.access == FolderAccess::ReadAndChange));
    assert!(!grants.iter().any(|g| g.place_id == link_place));
    // The link is removed and the folder on disk is unchanged.
    let state: Option<String> = sqlx::query_scalar("SELECT state FROM source_links WHERE id = ?1")
        .bind(link.to_string())
        .fetch_optional(&env.pool)
        .await
        .unwrap();
    assert_ne!(state.as_deref(), Some("active"));
    assert_eq!(std::fs::metadata(dir.join("a.md")).unwrap().len(), 10);
    assert_eq!(std::fs::metadata(dir.join("sub/b.md")).unwrap().len(), 20);
    assert_eq!(env.entries("local_folder_copied").await.len(), 1);
}

// spec: ordin-desktop/components/WorkspaceService#WS-SY-3
#[tokio::test]
async fn error_a_folder_over_500_mib_leaves_the_link_unchanged() {
    let env = Env::new().await;
    let ws = team(&env, "W").await;
    let files: Vec<(String, u64)> = (0..62)
        .map(|n| (format!("scan{n:02}.tif"), 10 * MIB))
        .collect();
    let refs: Vec<(&str, u64)> = files.iter().map(|(p, l)| (p.as_str(), *l)).collect();
    let (link, _, _) = linked(&env, ws.id, "Scans", &refs).await;
    assert_eq!(
        code(env.service.copy_local_folder(ws.id, link, &key()).await),
        "WS_FOLDER_TOO_LARGE"
    );
    let state: String = sqlx::query_scalar("SELECT state FROM source_links WHERE id = ?1")
        .bind(link.to_string())
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert_eq!(state, "active");
    assert!(env
        .service
        .team_documents_folders(ws.id)
        .await
        .unwrap()
        .is_empty());
}

// spec: ordin-desktop/components/WorkspaceService#WS-SY-5
#[tokio::test]
async fn edge_a_file_from_the_team_is_not_sent_back() {
    let env = Env::new().await;
    let ws = team(&env, "W").await;
    let k = key();
    let place = env
        .service
        .make_team_documents_folder(ws.id, &k, "Contracts")
        .await
        .unwrap();
    env.service
        .store_team_document(ws.id, &k, "terms.md", b"terms".to_vec())
        .await
        .unwrap();
    // The change the store causes, if the watcher reports it, is ignored.
    env.service
        .handle_place_change(changed(place.id, "terms.md", PlaceChangeKind::Modified))
        .await;
    assert!(env
        .service
        .unsent_documents(ws.id)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        env.service
            .read_document(ws.id, &k, "terms.md")
            .await
            .unwrap(),
        b"terms"
    );
}

// spec: ordin-desktop/components/WorkspaceService#WS-SY-4
#[tokio::test]
async fn edge_a_file_removed_here_is_sent_as_a_removal() {
    let env = Env::new().await;
    let ws = team(&env, "W").await;
    let k = key();
    let place = env
        .service
        .make_team_documents_folder(ws.id, &k, "Contracts")
        .await
        .unwrap();
    let dir = dir_of(&env, place.id).await;
    std::fs::write(dir.join("terms.md"), b"mine").unwrap();
    env.service
        .handle_place_change(changed(place.id, "terms.md", PlaceChangeKind::Created))
        .await;
    let unsent = env.service.unsent_documents(ws.id).await.unwrap();
    assert_eq!(unsent.len(), 1);
    env.service
        .mark_documents_sent(
            ws.id,
            vec![(k.clone(), "terms.md".to_owned(), unsent[0].sha256.clone())],
        )
        .await
        .unwrap();
    assert!(env
        .service
        .unsent_documents(ws.id)
        .await
        .unwrap()
        .is_empty());
    std::fs::remove_file(dir.join("terms.md")).unwrap();
    env.service
        .handle_place_change(changed(place.id, "terms.md", PlaceChangeKind::Removed))
        .await;
    let unsent = env.service.unsent_documents(ws.id).await.unwrap();
    assert_eq!(unsent.len(), 1);
    assert_eq!(unsent[0].path, "terms.md");
    assert!(unsent[0].removed);
    assert_eq!(unsent[0].size_bytes, 0);
    // A removal that is sent deletes the row.
    env.service
        .mark_documents_sent(
            ws.id,
            vec![(k, "terms.md".to_owned(), unsent[0].sha256.clone())],
        )
        .await
        .unwrap();
    assert!(env
        .service
        .unsent_documents(ws.id)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        env.scalar("SELECT count(*) FROM team_document_files").await,
        0
    );
}

// ---- Internal Logic

// The plan's behavioural check: a 3-file folder with one 60 MiB file copies 2 files and reports the
// third as staying on this computer.
// spec: ordin-desktop/components/WorkspaceService#WS-SY-2
#[tokio::test]
async fn a_file_over_50_mib_stays_on_this_computer() {
    let env = Env::new().await;
    let ws = team(&env, "W").await;
    let (link, _, _) = linked(
        &env,
        ws.id,
        "Contracts",
        &[("a.md", 5), ("b.md", 7), ("video.mp4", 60 * MIB)],
    )
    .await;
    let survey = env.service.survey_local_folder(ws.id, link).await.unwrap();
    assert_eq!(survey.files, 2);
    assert_eq!(survey.total_bytes, 12);
    assert_eq!(survey.too_large, vec![("video.mp4".to_owned(), 60 * MIB)]);
    assert!(!survey.folder_too_large);
    let copied = env
        .service
        .copy_local_folder(ws.id, link, &key())
        .await
        .unwrap();
    assert_eq!(copied.copied, 2);
    assert_eq!(copied.left_here, vec!["video.mp4".to_owned()]);
    assert!(!dir_of(&env, copied.place.id)
        .await
        .join("video.mp4")
        .exists());
}

// The 50 MiB edge: 50 MiB is copied, 50 MiB + 1 byte is not; the 500 MiB edge: exactly 500 MiB is
// not too large.
// spec: ordin-desktop/components/WorkspaceService#WS-SY-2
#[tokio::test]
async fn the_50_mib_and_500_mib_limits_at_the_edge() {
    let env = Env::new().await;
    let ws = team(&env, "W").await;
    let (link, _, _) = linked(
        &env,
        ws.id,
        "Edge",
        &[
            ("at.bin", TEAM_DOCUMENT_MAX_BYTES),
            ("over.bin", TEAM_DOCUMENT_MAX_BYTES + 1),
        ],
    )
    .await;
    let copied = env
        .service
        .copy_local_folder(ws.id, link, &key())
        .await
        .unwrap();
    assert_eq!(copied.copied, 1);
    assert_eq!(copied.left_here, vec!["over.bin".to_owned()]);
    let team_dir = dir_of(&env, copied.place.id).await;
    assert_eq!(
        std::fs::metadata(team_dir.join("at.bin")).unwrap().len(),
        TEAM_DOCUMENT_MAX_BYTES
    );
    // Ten files of 50 MiB: exactly 500 MiB is allowed, one more byte is not.
    let files: Vec<(String, u64)> = (0..10).map(|n| (format!("f{n}.bin"), 50 * MIB)).collect();
    let refs: Vec<(&str, u64)> = files.iter().map(|(p, l)| (p.as_str(), *l)).collect();
    let (full, _, _) = linked(&env, ws.id, "Full", &refs).await;
    let survey = env.service.survey_local_folder(ws.id, full).await.unwrap();
    assert_eq!(survey.total_bytes, TEAM_DOCUMENTS_FOLDER_MAX_BYTES);
    assert!(!survey.folder_too_large);
    let mut over: Vec<(&str, u64)> = refs.clone();
    over.push(("extra.bin", 1));
    let (more, _, _) = linked(&env, ws.id, "Over", &over).await;
    let survey = env.service.survey_local_folder(ws.id, more).await.unwrap();
    assert_eq!(survey.total_bytes, TEAM_DOCUMENTS_FOLDER_MAX_BYTES + 1);
    assert!(survey.folder_too_large);
}

// spec: ordin-desktop/components/WorkspaceService#WS-SY-2
#[tokio::test]
async fn an_unshareable_path_is_left_here_and_never_copied() {
    let env = Env::new().await;
    let ws = team(&env, "W").await;
    let (link, _, _) = linked(&env, ws.id, "Notes", &[("a.md", 1), ("con.txt", 1)]).await;
    let copied = env
        .service
        .copy_local_folder(ws.id, link, &key())
        .await
        .unwrap();
    assert_eq!(copied.copied, 1);
    assert_eq!(copied.left_here, vec!["con.txt".to_owned()]);
}

// spec: ordin-desktop/components/WorkspaceService#WS-SY-1
#[tokio::test]
async fn the_documents_folder_is_made_once_and_renamed_when_its_name_changes() {
    let env = Env::new().await;
    let ws = team(&env, "W").await;
    let k = key();
    let first = env
        .service
        .make_team_documents_folder(ws.id, &k, "Contracts")
        .await
        .unwrap();
    let again = env
        .service
        .make_team_documents_folder(ws.id, &k, "Supplier contracts")
        .await
        .unwrap();
    assert_eq!(first.id, again.id);
    assert_eq!(again.friendly_name, "Supplier contracts");
    let folders = env.service.team_documents_folders(ws.id).await.unwrap();
    assert_eq!(folders.len(), 1);
    assert_eq!(folders[0].name, "Supplier contracts");
    assert!(env
        .service
        .places(ws.id)
        .await
        .unwrap()
        .iter()
        .any(|p| p.id == first.id));
    assert_eq!(env.entries("team_documents_folder_made").await.len(), 1);
}

// spec: ordin-desktop/components/WorkspaceService#WS-SY-4
#[tokio::test]
async fn a_renamed_document_is_a_removal_and_a_new_file() {
    let env = Env::new().await;
    let ws = team(&env, "W").await;
    let k = key();
    env.service
        .make_team_documents_folder(ws.id, &k, "Contracts")
        .await
        .unwrap();
    let place = env.service.team_documents_folders(ws.id).await.unwrap()[0].place_id;
    env.service
        .store_team_document(ws.id, &k, "old.md", b"x".to_vec())
        .await
        .unwrap();
    let dir = dir_of(&env, place).await;
    std::fs::rename(dir.join("old.md"), dir.join("new.md")).unwrap();
    env.service
        .handle_place_change(changed(
            place,
            "new.md",
            PlaceChangeKind::Renamed {
                from: "old.md".to_owned(),
            },
        ))
        .await;
    let unsent = env.service.unsent_documents(ws.id).await.unwrap();
    let seen: Vec<_> = unsent
        .iter()
        .map(|f| (f.path.as_str(), f.removed))
        .collect();
    assert_eq!(seen, [("new.md", false), ("old.md", true)]);
}

// spec: ordin-desktop/components/WorkspaceService#WS-SY-5
#[tokio::test]
async fn a_document_the_team_removed_goes_to_the_bin() {
    let env = Env::new().await;
    let ws = team(&env, "W").await;
    let k = key();
    let place = env
        .service
        .make_team_documents_folder(ws.id, &k, "Contracts")
        .await
        .unwrap();
    env.service
        .store_team_document(ws.id, &k, "a.md", b"a".to_vec())
        .await
        .unwrap();
    env.service
        .remove_team_document(ws.id, &k, "a.md")
        .await
        .unwrap();
    assert!(!dir_of(&env, place.id).await.join("a.md").exists());
    assert_eq!(
        env.scalar("SELECT count(*) FROM team_document_files").await,
        0
    );
}

// spec: ordin-desktop/components/WorkspaceService#WS-SY-6
#[tokio::test]
async fn ending_a_team_workspace_keeps_the_documents_folder_as_an_ordinary_folder() {
    let env = Env::new().await;
    let ws = team(&env, "W").await;
    let k = key();
    let place = env
        .service
        .make_team_documents_folder(ws.id, &k, "Contracts")
        .await
        .unwrap();
    env.service
        .store_team_document(ws.id, &k, "a.md", b"a".to_vec())
        .await
        .unwrap();
    env.service.end_team(ws.id).await.unwrap();
    assert!(env
        .service
        .team_documents_folders(ws.id)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        env.scalar("SELECT count(*) FROM team_document_files").await,
        0
    );
    assert!(env
        .service
        .places(ws.id)
        .await
        .unwrap()
        .iter()
        .any(|p| p.id == place.id));
    assert!(dir_of(&env, place.id).await.join("a.md").is_file());
}

// spec: ordin-desktop/components/WorkspaceService#WS-SY-6
#[tokio::test]
async fn delete_from_bin_deletes_the_team_documents_rows() {
    let env = Env::new().await;
    let ws = team(&env, "W").await;
    let k = key();
    env.service
        .make_team_documents_folder(ws.id, &k, "Contracts")
        .await
        .unwrap();
    env.service
        .store_team_document(ws.id, &k, "a.md", b"a".to_vec())
        .await
        .unwrap();
    env.service.move_to_bin(ws.id).await.unwrap();
    env.service.delete_from_bin(ws.id).await.unwrap();
    assert_eq!(
        env.scalar("SELECT count(*) FROM team_documents_folders")
            .await,
        0
    );
    assert_eq!(
        env.scalar("SELECT count(*) FROM team_document_files").await,
        0
    );
}

// Data Model: a database at step 7 with a workspace and a link keeps every row after step 8, which
// adds the two tables.
// spec: ordin-desktop/components/WorkspaceService#WS-SY-7
#[tokio::test]
async fn migration_step_8_keeps_every_row() {
    use ordin_journal::{
        ApplyMode, Datastore, DatastoreConfig, MigrationRegistry, ModuleMigrations, MIGRATIONS,
    };
    let dir = TempDir::new();
    let store = Datastore::open(DatastoreConfig::Sqlite {
        path: dir.path().join("journal.db"),
        backup_dir: dir.path().join("backups"),
    })
    .await
    .unwrap();
    let mut registry = MigrationRegistry::new();
    registry.register(MIGRATIONS).unwrap();
    registry
        .register(ModuleMigrations {
            module: crate::MODULE_NAME,
            sqlite: &crate::SQLITE_MIGRATIONS[..7],
            postgres: &[],
        })
        .unwrap();
    registry
        .apply(&store, ApplyMode::ApplyPending)
        .await
        .unwrap();
    let pool = store.sqlite().unwrap().clone();
    let ws = WorkspaceId::new();
    let now = Timestamp::now().to_wire();
    sqlx::query("INSERT INTO workspaces (id, name, name_key, own_folder_place_id, state, created_at) VALUES (?1, 'A', 'a', ?2, 'active', ?3)")
        .bind(ws.to_string()).bind(PlaceId::new().to_string()).bind(&now).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO source_links (id, workspace_id, kind, origin_location, display_name, state, added_at) VALUES (?1, ?2, 'local_folder', '/x', 'X', 'active', ?3)")
        .bind(SourceLinkId::new().to_string()).bind(ws.to_string()).bind(&now).execute(&pool).await.unwrap();
    let mut registry = MigrationRegistry::new();
    registry.register(MIGRATIONS).unwrap();
    registry.register(crate::migrations()).unwrap();
    registry
        .apply(&store, ApplyMode::ApplyPending)
        .await
        .unwrap();
    let count = |sql: &'static str| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, i64>(sql)
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    assert_eq!(count("SELECT count(*) FROM workspaces").await, 1);
    assert_eq!(count("SELECT count(*) FROM source_links").await, 1);
    for table in ["team_documents_folders", "team_document_files"] {
        let found: i64 = sqlx::query_scalar("SELECT count(*) FROM sqlite_master WHERE name = ?1")
            .bind(table)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(found, 1, "{table}");
    }
    // A key that is not 36 characters is refused by the table.
    let refused = sqlx::query("INSERT INTO team_documents_folders (workspace_id, key, place_id, name, created_at) VALUES (?1, 'short', 'p', 'N', ?2)")
        .bind(ws.to_string()).bind(&now).execute(&pool).await;
    assert!(refused.is_err());
    assert!(sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(&pool)
        .await
        .unwrap()
        .is_empty());
}
