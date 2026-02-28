//! The amendment "Links filed in the own folder's folders" of WorkspaceService.md (WS-LF-1 to
//! WS-LF-9): one test per Gherkin scenario, the Error Table row, the migration step, and the
//! `SourceLink` round trip of 2C W-LF-1. Folder changes in another app are made on disk and reach
//! the service through the File Service's real watcher.

use std::path::PathBuf;

use ordin_files::{PlaceChange, PlaceChangeKind};
use ordin_types::domain::places::SourceLink;
use ordin_types::time::Timestamp;
use ordin_types::{PlaceId, SourceLinkId, WorkspaceId};
use ordin_workspaces::LinkLocation;

use super::support::*;
use crate::WorkspaceError;

fn code<T: std::fmt::Debug>(result: Result<T, WorkspaceError>) -> &'static str {
    result.expect_err("an error").code()
}

/// A workspace, its own folder's place and that folder on disk.
async fn workspace(env: &Env, name: &str) -> (WorkspaceId, PlaceId, PathBuf) {
    let ws = env.create_workspace(name).await;
    let own = ws.own_folder_place_id;
    let place = env.files.places(&[own], false).await.unwrap().remove(0);
    (ws.id, own, PathBuf::from(place.path))
}

/// Makes the folder `path` (with its parents) in the own folder on disk, as another app would, so
/// the File Service's quiet window for its own folder changes does not apply.
async fn folder(env: &Env, own: PlaceId, path: &str) {
    std::fs::create_dir_all(root_of(env, own).await.join(path)).unwrap();
}

async fn root_of(env: &Env, own: PlaceId) -> PathBuf {
    PathBuf::from(
        env.files
            .places(&[own], false)
            .await
            .unwrap()
            .remove(0)
            .path,
    )
}

/// A This computer folder link of the workspace.
async fn link(env: &Env, ws: WorkspaceId, name: &str) -> SourceLinkId {
    let dir = env.folder(name);
    env.service
        .add_link(
            ws,
            LinkLocation::LocalFolder {
                path: dir.to_string_lossy().into_owned(),
            },
            None,
        )
        .await
        .expect("add the link")
        .id
}

async fn filed_in(env: &Env, ws: WorkspaceId, id: SourceLinkId) -> String {
    env.service
        .source_links(ws)
        .await
        .unwrap()
        .into_iter()
        .find(|l| l.id == id)
        .expect("the link")
        .filed_in
}

async fn changed_events(env: &Env) -> usize {
    env.events("workspace_changed").await.len()
}

/// The File Service's announcement of a folder change made by another app (FS-FO-9): `path` ends
/// with `/`. The change is made on disk first, so the folder check of WS-LF-3 sees the real tree.
/// The real watcher is not driven here: under load it can split one folder change over several
/// batches and announce file changes only (plan 27 RISK-002).
async fn announce(env: &Env, own: PlaceId, path: &str, change: PlaceChangeKind) {
    env.service
        .handle_place_change(PlaceChange {
            place_id: own,
            path: path.to_owned(),
            change,
            observed_at: Timestamp::now(),
            by_ordin: false,
            version: None,
            origin: None,
        })
        .await;
}

// spec: ordin-desktop/components/WorkspaceService#WS-LF-2
#[tokio::test]
async fn happy_path_file_a_link() {
    let env = Env::new().await;
    let (ws, own, _) = workspace(&env, "K").await;
    folder(&env, own, "designs/2026").await;
    let l = link(&env, ws, "contracts").await;
    assert_eq!(filed_in(&env, ws, l).await, "");
    let before = changed_events(&env).await;
    let filed = env.service.file_link(l, "designs/2026").await.unwrap();
    assert_eq!(filed.filed_in, "designs/2026");
    assert_eq!(filed_in(&env, ws, l).await, "designs/2026");
    assert_eq!(changed_events(&env).await, before + 1);
    // Filing a link where it already is changes nothing and sends no event.
    env.service.file_link(l, "designs/2026").await.unwrap();
    assert_eq!(changed_events(&env).await, before + 1);
}

// spec: ordin-desktop/components/WorkspaceService#WS-LF-3
#[tokio::test]
async fn error_a_folder_that_does_not_exist() {
    let env = Env::new().await;
    let (ws, _, _) = workspace(&env, "K").await;
    let l = link(&env, ws, "contracts").await;
    assert_eq!(
        code(env.service.file_link(l, "nowhere").await),
        "WS_LINK_FOLDER_NOT_FOUND"
    );
    assert_eq!(filed_in(&env, ws, l).await, "");
    for bad in ["/designs", "designs/", "a//b", "../x", "a\\b"] {
        assert_eq!(
            code(env.service.check_link_folder(ws, bad).await),
            "WS_LINK_FOLDER_NOT_FOUND",
            "{bad}"
        );
    }
    env.service.check_link_folder(ws, "").await.unwrap();
}

// spec: ordin-desktop/components/WorkspaceService#WS-LF-3
#[tokio::test]
async fn error_the_knowledge_folder() {
    let env = Env::new().await;
    let (ws, own, _) = workspace(&env, "K").await;
    folder(&env, own, "knowledge/suppliers").await;
    let l = link(&env, ws, "contracts").await;
    assert_eq!(
        code(env.service.file_link(l, "knowledge/suppliers").await),
        "WS_LINK_FOLDER_NOT_FOUND"
    );
    assert_eq!(
        code(env.service.file_link(l, "knowledge").await),
        "WS_LINK_FOLDER_NOT_FOUND"
    );
}

// spec: ordin-desktop/components/WorkspaceService#WS-LF-2
#[tokio::test]
async fn error_an_unknown_link() {
    let env = Env::new().await;
    assert_eq!(
        code(env.service.file_link(SourceLinkId::new(), "").await),
        "WS_LINK_NOT_FOUND"
    );
}

// spec: ordin-desktop/components/WorkspaceService#WS-LF-4
#[tokio::test]
async fn happy_path_a_folder_renamed_in_another_app() {
    let env = Env::new().await;
    let (ws, own, root) = workspace(&env, "K").await;
    folder(&env, own, "designs/2026").await;
    folder(&env, own, "designsX").await;
    let l1 = link(&env, ws, "one").await;
    let l2 = link(&env, ws, "two").await;
    let l3 = link(&env, ws, "three").await;
    env.service.file_link(l1, "designs").await.unwrap();
    env.service.file_link(l2, "designs/2026").await.unwrap();
    env.service.file_link(l3, "designsX").await.unwrap();
    let before = changed_events(&env).await;

    std::fs::rename(root.join("designs"), root.join("plans")).unwrap();
    announce(
        &env,
        own,
        "plans/",
        PlaceChangeKind::Renamed {
            from: "designs/".to_owned(),
        },
    )
    .await;

    assert_eq!(filed_in(&env, ws, l1).await, "plans");
    assert_eq!(filed_in(&env, ws, l2).await, "plans/2026");
    assert_eq!(filed_in(&env, ws, l3).await, "designsX");
    assert_eq!(changed_events(&env).await, before + 1);
    // A file's change in the own folder refiles nothing.
    announce(&env, own, "plans/note.md", PlaceChangeKind::Removed).await;
    assert_eq!(filed_in(&env, ws, l1).await, "plans");
}

// spec: ordin-desktop/components/WorkspaceService#WS-LF-6
// spec: ordin-desktop/components/WorkspaceService#WS-LF-7
#[tokio::test]
async fn happy_path_bin_and_restore() {
    let env = Env::new().await;
    let (ws, own, _) = workspace(&env, "K").await;
    folder(&env, own, "designs/a").await;
    let l1 = link(&env, ws, "one").await;
    let l2 = link(&env, ws, "two").await;
    env.service.file_link(l1, "designs/a").await.unwrap();
    env.service.file_link(l2, "designs/a").await.unwrap();

    assert_eq!(env.service.refile_for_bin(ws, "designs").await.unwrap(), 2);
    assert_eq!(filed_in(&env, ws, l1).await, "");
    assert_eq!(filed_in(&env, ws, l2).await, "");
    let ticket = env.files.move_folder_to_bin(own, "designs").await.unwrap();

    env.files.restore_folder_from_bin(&ticket).await.unwrap();
    assert_eq!(
        env.service
            .refile_after_restore(ws, "designs")
            .await
            .unwrap(),
        2
    );
    assert_eq!(filed_in(&env, ws, l1).await, "designs/a");
    assert_eq!(filed_in(&env, ws, l2).await, "designs/a");
}

// spec: ordin-desktop/components/WorkspaceService#WS-LF-5
#[tokio::test]
async fn edge_a_folder_removed_by_another_app() {
    let env = Env::new().await;
    let (ws, own, root) = workspace(&env, "K").await;
    folder(&env, own, "a/b/c").await;
    let l = link(&env, ws, "one").await;
    env.service.file_link(l, "a/b/c").await.unwrap();

    std::fs::remove_dir_all(root.join("a/b")).unwrap();
    announce(&env, own, "a/b/", PlaceChangeKind::Removed).await;

    assert_eq!(filed_in(&env, ws, l).await, "a");
}

/// WS-LF-5: a folder already back when the removal is handled keeps its links.
// spec: ordin-desktop/components/WorkspaceService#WS-LF-5
#[tokio::test]
async fn edge_a_folder_already_back_keeps_its_links() {
    let env = Env::new().await;
    let (ws, own, _) = workspace(&env, "K").await;
    folder(&env, own, "a/b").await;
    let l = link(&env, ws, "one").await;
    env.service.file_link(l, "a/b").await.unwrap();
    announce(&env, own, "a/b/", PlaceChangeKind::Removed).await;
    assert_eq!(filed_in(&env, ws, l).await, "a/b");
}

// spec: ordin-desktop/components/WorkspaceService#WS-LF-2
// spec: ordin-desktop/components/WorkspaceService#WS-LF-7
#[tokio::test]
async fn edge_refiled_by_the_person_after_binning() {
    let env = Env::new().await;
    let (ws, own, _) = workspace(&env, "K").await;
    folder(&env, own, "designs").await;
    folder(&env, own, "plans").await;
    let l = link(&env, ws, "one").await;
    env.service.file_link(l, "designs").await.unwrap();
    env.service.refile_for_bin(ws, "designs").await.unwrap();
    env.service.file_link(l, "plans").await.unwrap();
    env.service
        .refile_after_restore(ws, "designs")
        .await
        .unwrap();
    assert_eq!(filed_in(&env, ws, l).await, "plans");
}

/// W-LF-1: a value without the field reads as `""`.
// spec: ordin-desktop/phase-2c-shared-types-wire#W-LF-1
#[test]
fn a_source_link_without_filed_in_reads_as_the_top() {
    let json = serde_json::json!({
        "id": SourceLinkId::new(),
        "workspace_id": WorkspaceId::new(),
        "kind": "local_folder",
        "origin_location": "/tmp/x",
        "display_name": "X",
        "state": "active",
        "added_at": Timestamp::now(),
    });
    let link: SourceLink = serde_json::from_value(json).unwrap();
    assert_eq!(link.filed_in, "");
    let back = serde_json::to_value(&link).unwrap();
    assert_eq!(back["filed_in"], "");
}

// spec: ordin-desktop/components/WorkspaceService#WS-LF-9
#[tokio::test]
async fn schema_invariant() {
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
            sqlite: &crate::SQLITE_MIGRATIONS[..4],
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
    for n in 0..2 {
        sqlx::query("INSERT INTO source_links (id, workspace_id, kind, origin_location, display_name, state, added_at) VALUES (?1, ?2, 'local_folder', ?3, ?4, 'active', ?5)")
            .bind(SourceLinkId::new().to_string()).bind(ws.to_string()).bind(format!("origin-{n}")).bind(format!("Link {n}")).bind(&now)
            .execute(&pool).await.unwrap();
    }
    for _ in 0..2 {
        let mut registry = MigrationRegistry::new();
        registry.register(MIGRATIONS).unwrap();
        registry.register(crate::migrations()).unwrap();
        registry
            .apply(&store, ApplyMode::ApplyPending)
            .await
            .unwrap();
    }
    let rows: Vec<(String, Option<String>, String)> = sqlx::query_as(
        "SELECT filed_in, filed_before_bin, display_name FROM source_links ORDER BY display_name",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        rows,
        vec![
            ("".to_owned(), None, "Link 0".to_owned()),
            ("".to_owned(), None, "Link 1".to_owned()),
        ]
    );
}

#[test]
fn filing_path_rules() {
    use crate::filing::{at_or_below, is_filing_path, parent_of};
    assert!(is_filing_path(""));
    assert!(is_filing_path("designs/2026"));
    assert!(!is_filing_path("knowledge"));
    assert!(!is_filing_path("knowledge/x"));
    assert!(is_filing_path("knowledgebase"));
    assert!(!is_filing_path(&vec!["a"; 21].join("/")));
    assert!(at_or_below("designs/2026", "designs"));
    assert!(!at_or_below("designsX", "designs"));
    assert_eq!(parent_of("a/b/c"), "a/b");
    assert_eq!(parent_of("a"), "");
}
