//! The amendment "The Documents tree as groups" of WorkspaceService.md (WS-GR-1 to WS-GR-13): one
//! test per Gherkin scenario, the Error Table rows, the listing's format, the migration step, and
//! the round trips of 2C W-GR-1 and W-GR-2. Real SQLite and the real File Service on a temporary
//! folder; a change made in another app is made on disk and then announced, as in `link_filing`.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::time::Duration;

use ordin_files::{PlaceChange, PlaceChangeKind};
use ordin_types::domain::places::SourceLinkKind;
use ordin_types::time::Timestamp;
use ordin_types::{PlaceId, SourceLinkId, WorkspaceId};
use ordin_workspaces::{GroupBinTicket, GroupEntry, LinkLocation};

use super::support::*;
use crate::groups::{render_listing, ListedLink};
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

/// `folder_made` of the row at `path`; `None` when there is no row.
async fn folder_made(env: &Env, ws: WorkspaceId, path: &str) -> Option<i64> {
    sqlx::query_scalar(
        "SELECT folder_made FROM document_groups WHERE workspace_id = ?1 AND path = ?2",
    )
    .bind(ws.to_string())
    .bind(path)
    .fetch_optional(&env.pool)
    .await
    .unwrap()
}

async fn rows(env: &Env, ws: WorkspaceId) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM document_groups WHERE workspace_id = ?1")
        .bind(ws.to_string())
        .fetch_one(&env.pool)
        .await
        .unwrap()
}

/// The File Service's announcement of a change; `by_ordin` false is another app's change.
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

fn entry(path: &str, has_folder: bool) -> GroupEntry {
    GroupEntry {
        path: path.to_owned(),
        name: path.rsplit('/').next().unwrap().to_owned(),
        has_folder,
    }
}

// spec: ordin-desktop/components/WorkspaceService#WS-GR-2
// spec: ordin-desktop/components/WorkspaceService#WS-GR-3
// spec: ordin-desktop/components/WorkspaceService#WS-GR-4
#[tokio::test]
async fn happy_path_a_group_of_links_has_no_folder_on_disk() {
    let env = Env::new().await;
    let (ws, _, root) = workspace(&env, "K").await;
    let made = env
        .service
        .create_group(ws, "", "confluence")
        .await
        .unwrap();
    assert_eq!(made, entry("confluence", false));
    assert!(!root.join("confluence").exists());
    assert_eq!(
        env.service.groups(ws, "").await.unwrap(),
        vec![entry("confluence", false)]
    );
    let c = link(&env, ws, "contracts").await;
    env.service.file_link(c, "confluence").await.unwrap();
    assert_eq!(filed_in(&env, ws, c).await, "confluence");
    // A group below a group of links, sorted by name lower-cased.
    env.service
        .create_group(ws, "confluence", "b")
        .await
        .unwrap();
    env.service
        .create_group(ws, "confluence", "A")
        .await
        .unwrap();
    assert_eq!(
        env.service.groups(ws, "confluence").await.unwrap(),
        vec![entry("confluence/A", false), entry("confluence/b", false)]
    );
}

// spec: ordin-desktop/components/WorkspaceService#WS-GR-2
#[tokio::test]
async fn error_a_group_that_is_already_there() {
    let env = Env::new().await;
    let (ws, _, root) = workspace(&env, "K").await;
    std::fs::create_dir_all(root.join("designs")).unwrap();
    assert_eq!(
        code(env.service.create_group(ws, "", "designs").await),
        "WS_GROUP_EXISTS"
    );
    std::fs::write(root.join("notes.md"), b"x").unwrap();
    assert_eq!(
        code(env.service.create_group(ws, "", "notes.md").await),
        "WS_GROUP_EXISTS"
    );
    env.service.create_group(ws, "", "wiki").await.unwrap();
    assert_eq!(
        code(env.service.create_group(ws, "", "wiki").await),
        "WS_GROUP_EXISTS"
    );
}

/// The Error Table rows `WS_GROUP_NOT_FOUND` and `WS_FILE_NAME_INVALID` of WS-GR-2 to WS-GR-7.
// spec: ordin-desktop/components/WorkspaceService#WS-GR-2
// spec: ordin-desktop/cross-cutting/ErrorHandling#EH-GR-1
#[tokio::test]
async fn error_no_group_and_a_refused_name() {
    let env = Env::new().await;
    let (ws, _, _) = workspace(&env, "K").await;
    assert_eq!(
        code(env.service.create_group(ws, "nowhere", "x").await),
        "WS_GROUP_NOT_FOUND"
    );
    assert_eq!(
        code(env.service.groups(ws, "nowhere").await),
        "WS_GROUP_NOT_FOUND"
    );
    for call in [
        env.service
            .ensure_group_folder(ws, "nowhere")
            .await
            .map(|_| ()),
        env.service
            .rename_group(ws, "nowhere", "x")
            .await
            .map(|_| ()),
        env.service.bin_group(ws, "nowhere").await.map(|_| ()),
    ] {
        assert_eq!(code(call), "WS_GROUP_NOT_FOUND");
    }
    for bad in ["", "a/b", ".hidden", "con", "knowledge"] {
        assert_eq!(
            code(env.service.create_group(ws, "", bad).await),
            "WS_FILE_NAME_INVALID",
            "{bad:?}"
        );
    }
    env.service.create_group(ws, "", "wiki").await.unwrap();
    assert_eq!(
        code(env.service.rename_group(ws, "wiki", "a:b").await),
        "WS_FILE_NAME_INVALID"
    );
    assert_eq!(
        code(env.service.create_group(WorkspaceId::new(), "", "x").await),
        "WS_NOT_FOUND"
    );
}

// spec: ordin-desktop/components/WorkspaceService#WS-GR-5
#[tokio::test]
async fn happy_path_the_first_own_file_makes_the_folder() {
    let env = Env::new().await;
    let (ws, _, root) = workspace(&env, "K").await;
    env.service
        .create_group(ws, "", "confluence")
        .await
        .unwrap();
    env.service
        .ensure_group_folder(ws, "confluence")
        .await
        .unwrap();
    assert!(root.join("confluence").is_dir());
    assert_eq!(folder_made(&env, ws, "confluence").await, Some(1));
    assert_eq!(env.service.groups(ws, "").await.unwrap(), vec![]);
    // A group below another group of links: both folders are made, top first.
    env.service.create_group(ws, "", "a").await.unwrap();
    env.service.create_group(ws, "a", "b").await.unwrap();
    env.service.ensure_group_folder(ws, "a/b").await.unwrap();
    assert!(root.join("a").join("b").is_dir());
    assert_eq!(folder_made(&env, ws, "a").await, Some(1));
    assert_eq!(folder_made(&env, ws, "a/b").await, Some(1));
    // A folder already on disk is left as it is.
    env.service.ensure_group_folder(ws, "a/b").await.unwrap();
}

// spec: ordin-desktop/components/WorkspaceService#WS-GR-9
#[tokio::test]
async fn happy_path_the_folder_goes_with_the_last_own_file() {
    let env = Env::new().await;
    let (ws, own, root) = workspace(&env, "K").await;
    env.service
        .create_group(ws, "", "confluence")
        .await
        .unwrap();
    env.service
        .ensure_group_folder(ws, "confluence")
        .await
        .unwrap();
    std::fs::write(root.join("confluence").join("a.md"), b"a").unwrap();
    std::fs::remove_file(root.join("confluence").join("a.md")).unwrap();

    announce(&env, own, "confluence/a.md", PlaceChangeKind::Removed).await;

    assert!(!root.join("confluence").exists());
    assert_eq!(folder_made(&env, ws, "confluence").await, Some(0));
    assert_eq!(
        env.service.groups(ws, "").await.unwrap(),
        vec![entry("confluence", false)]
    );
}

/// WS-GR-9: a folder that still holds something stays, and nothing above it is tried.
// spec: ordin-desktop/components/WorkspaceService#WS-GR-9
#[tokio::test]
async fn edge_a_folder_that_still_holds_a_file_stays() {
    let env = Env::new().await;
    let (ws, own, root) = workspace(&env, "K").await;
    env.service.create_group(ws, "", "a").await.unwrap();
    env.service.create_group(ws, "a", "b").await.unwrap();
    env.service.ensure_group_folder(ws, "a/b").await.unwrap();
    std::fs::write(root.join("a").join("b").join("keep.md"), b"k").unwrap();
    std::fs::write(root.join("a").join("b").join("gone.md"), b"g").unwrap();
    std::fs::remove_file(root.join("a").join("b").join("gone.md")).unwrap();

    announce(&env, own, "a/b/gone.md", PlaceChangeKind::Removed).await;

    assert!(root.join("a").join("b").is_dir());
    assert_eq!(folder_made(&env, ws, "a/b").await, Some(1));
    assert_eq!(folder_made(&env, ws, "a").await, Some(1));
}

// spec: ordin-desktop/components/WorkspaceService#WS-GR-9
#[tokio::test]
async fn edge_a_folder_ordin_did_not_make_stays() {
    let env = Env::new().await;
    let (_, own, root) = workspace(&env, "K").await;
    std::fs::create_dir_all(root.join("plans")).unwrap();
    std::fs::write(root.join("plans").join("b.md"), b"b").unwrap();
    std::fs::remove_file(root.join("plans").join("b.md")).unwrap();

    announce(&env, own, "plans/b.md", PlaceChangeKind::Removed).await;

    assert!(root.join("plans").is_dir());
}

// spec: ordin-desktop/components/WorkspaceService#WS-GR-6
#[tokio::test]
async fn happy_path_renaming_a_group_of_links() {
    let env = Env::new().await;
    let (ws, _, root) = workspace(&env, "K").await;
    env.service
        .create_group(ws, "", "confluence")
        .await
        .unwrap();
    env.service
        .create_group(ws, "confluence", "2026")
        .await
        .unwrap();
    let c = link(&env, ws, "contracts").await;
    env.service.file_link(c, "confluence").await.unwrap();

    let renamed = env
        .service
        .rename_group(ws, "confluence", "wiki")
        .await
        .unwrap();

    assert_eq!(renamed, entry("wiki", false));
    assert_eq!(
        env.service.groups(ws, "").await.unwrap(),
        vec![entry("wiki", false)]
    );
    assert_eq!(
        env.service.groups(ws, "wiki").await.unwrap(),
        vec![entry("wiki/2026", false)]
    );
    assert_eq!(filed_in(&env, ws, c).await, "wiki");
    assert!(!root.join("wiki").exists());
    // A group already at the new path.
    env.service.create_group(ws, "", "other").await.unwrap();
    assert_eq!(
        code(env.service.rename_group(ws, "other", "wiki").await),
        "WS_GROUP_EXISTS"
    );
}

/// WS-GR-6 with a folder on disk: the folder is renamed first, then the rows and the links.
// spec: ordin-desktop/components/WorkspaceService#WS-GR-6
#[tokio::test]
async fn happy_path_renaming_a_group_with_a_folder() {
    let env = Env::new().await;
    let (ws, _, root) = workspace(&env, "K").await;
    std::fs::create_dir_all(root.join("designs")).unwrap();
    let c = link(&env, ws, "contracts").await;
    env.service.file_link(c, "designs").await.unwrap();

    let renamed = env
        .service
        .rename_group(ws, "designs", "plans")
        .await
        .unwrap();

    assert_eq!(renamed, entry("plans", true));
    assert!(root.join("plans").is_dir());
    assert!(!root.join("designs").exists());
    assert_eq!(filed_in(&env, ws, c).await, "plans");
}

// spec: ordin-desktop/components/WorkspaceService#WS-GR-7
// spec: ordin-desktop/components/WorkspaceService#WS-GR-8
#[tokio::test]
async fn happy_path_bin_and_restore_a_group() {
    let env = Env::new().await;
    let (ws, _, root) = workspace(&env, "K").await;
    std::fs::create_dir_all(root.join("designs")).unwrap();
    std::fs::write(root.join("designs").join("a.md"), b"a").unwrap();
    env.service
        .create_group(ws, "designs", "links")
        .await
        .unwrap();
    let c = link(&env, ws, "contracts").await;
    env.service.file_link(c, "designs").await.unwrap();

    let ticket = env.service.bin_group(ws, "designs").await.unwrap();

    assert!(ticket.folder_ticket.is_some());
    assert!(!root.join("designs").exists());
    assert_eq!(filed_in(&env, ws, c).await, "");
    assert_eq!(
        code(env.service.check_link_folder(ws, "designs").await),
        "WS_LINK_FOLDER_NOT_FOUND"
    );
    assert_eq!(
        code(env.service.check_link_folder(ws, "designs/links").await),
        "WS_LINK_FOLDER_NOT_FOUND"
    );

    let back = env.service.restore_group(ticket.clone()).await.unwrap();

    assert_eq!(back, entry("designs", true));
    assert!(root.join("designs").join("a.md").is_file());
    assert_eq!(filed_in(&env, ws, c).await, "designs");
    env.service
        .check_link_folder(ws, "designs/links")
        .await
        .unwrap();
    // Restoring again: the group is already there.
    assert_eq!(
        code(env.service.restore_group(ticket).await),
        "WS_GROUP_EXISTS"
    );
}

/// WS-GR-7 and WS-GR-8 for a group of links: no folder ticket.
// spec: ordin-desktop/components/WorkspaceService#WS-GR-7
// spec: ordin-desktop/components/WorkspaceService#WS-GR-8
#[tokio::test]
async fn happy_path_bin_and_restore_a_group_of_links() {
    let env = Env::new().await;
    let (ws, _, _) = workspace(&env, "K").await;
    env.service
        .create_group(ws, "", "confluence")
        .await
        .unwrap();
    let c = link(&env, ws, "contracts").await;
    env.service.file_link(c, "confluence").await.unwrap();

    let ticket = env.service.bin_group(ws, "confluence").await.unwrap();
    assert_eq!(ticket.folder_ticket, None);
    assert_eq!(env.service.groups(ws, "").await.unwrap(), vec![]);
    assert_eq!(filed_in(&env, ws, c).await, "");

    env.service.restore_group(ticket).await.unwrap();
    assert_eq!(
        env.service.groups(ws, "").await.unwrap(),
        vec![entry("confluence", false)]
    );
    assert_eq!(filed_in(&env, ws, c).await, "confluence");
}

// spec: ordin-desktop/components/WorkspaceService#WS-GR-10
#[tokio::test]
async fn edge_a_folder_removed_in_finder() {
    let env = Env::new().await;
    let (ws, own, root) = workspace(&env, "K").await;
    env.service.create_group(ws, "", "old").await.unwrap();
    env.service.ensure_group_folder(ws, "old").await.unwrap();
    let c = link(&env, ws, "contracts").await;
    env.service.file_link(c, "old").await.unwrap();

    std::fs::remove_dir_all(root.join("old")).unwrap();
    announce(&env, own, "old/", PlaceChangeKind::Removed).await;

    assert_eq!(rows(&env, ws).await, 0);
    assert_eq!(filed_in(&env, ws, c).await, "");
}

/// WS-GR-10: a folder renamed in another app re-prefixes the rows at or below it.
// spec: ordin-desktop/components/WorkspaceService#WS-GR-10
#[tokio::test]
async fn edge_a_folder_renamed_in_finder() {
    let env = Env::new().await;
    let (ws, own, root) = workspace(&env, "K").await;
    std::fs::create_dir_all(root.join("designs")).unwrap();
    env.service
        .create_group(ws, "designs", "links")
        .await
        .unwrap();
    let c = link(&env, ws, "contracts").await;
    env.service.file_link(c, "designs/links").await.unwrap();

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

    assert_eq!(
        env.service.groups(ws, "plans").await.unwrap(),
        vec![entry("plans/links", false)]
    );
    assert_eq!(filed_in(&env, ws, c).await, "plans/links");
}

// spec: ordin-desktop/components/WorkspaceService#WS-GR-8
#[tokio::test]
async fn a_group_left_in_the_bin_goes_when_the_bin_is_emptied() {
    let env = Env::new().await;
    let (ws, _, _) = workspace(&env, "K").await;
    env.service
        .create_group(ws, "", "confluence")
        .await
        .unwrap();
    env.service.bin_group(ws, "confluence").await.unwrap();
    assert_eq!(rows(&env, ws).await, 1);
    env.service.empty_bin().await.unwrap();
    assert_eq!(rows(&env, ws).await, 0);
}

// spec: ordin-desktop/components/WorkspaceService#WS-GR-11
#[tokio::test]
async fn happy_path_the_listing_for_agents() {
    let env = Env::new().await;
    let (ws, own, root) = workspace(&env, "K").await;
    env.service
        .create_group(ws, "", "confluence")
        .await
        .unwrap();
    let c = link(&env, ws, "contracts").await;
    let place = env
        .service
        .source_links(ws)
        .await
        .unwrap()
        .into_iter()
        .find(|l| l.id == c)
        .and_then(|l| l.place_id)
        .expect("a This computer link has a place");
    let place_path = env
        .files
        .places(&[place], false)
        .await
        .unwrap()
        .remove(0)
        .path;

    // `file_link` sends `workspace_changed`.
    env.service.file_link(c, "confluence").await.unwrap();

    let listing = root.join(".ordin").join("groups.md");
    let wanted = format!("- {} (This computer): {place_path}", "contracts");
    let mut text = String::new();
    for _ in 0..30 {
        text = std::fs::read_to_string(&listing).unwrap_or_default();
        if text.contains("## confluence\n") && text.contains(&wanted) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(text.contains("## confluence\n"), "{text}");
    assert!(
        text.lines()
            .any(|l| l.starts_with("- ") && l.ends_with(&place_path)),
        "{text}"
    );
    // The listing is never one of the own folder's entries.
    let top = env
        .files
        .list_folder(own, "", ordin_files::FolderSort::NameAsc, None)
        .await
        .unwrap();
    assert!(top.items.iter().all(|e| !e.path.starts_with(".ordin")));
}

// spec: ordin-desktop/components/WorkspaceService#WS-GR-11
#[test]
fn the_listing_format() {
    let root = "/home/asha/ordin/K";
    let mut groups = BTreeMap::new();
    groups.insert("designs/2026".to_owned(), true);
    groups.insert("b".to_owned(), false);
    groups.insert("a".to_owned(), false);
    let mut links: HashMap<String, Vec<ListedLink>> = HashMap::new();
    links.insert(
        String::new(),
        vec![ListedLink {
            name: "KAN-7".to_owned(),
            kind: SourceLinkKind::JiraIssue,
            location: "https://acme.atlassian.net/browse/KAN-7".to_owned(),
        }],
    );
    links.insert(
        "designs/2026".to_owned(),
        vec![
            ListedLink {
                name: "zeta".to_owned(),
                kind: SourceLinkKind::ConfluenceLocation,
                location: "/home/asha/ordin/Linked copies/z".to_owned(),
            },
            ListedLink {
                name: "Alpha\nnext".to_owned(),
                kind: SourceLinkKind::LocalFolder,
                location: "/home/asha/alpha".to_owned(),
            },
        ],
    );
    let folder = PathBuf::from(root)
        .join("designs")
        .join("2026")
        .to_string_lossy()
        .into_owned();
    let expected = format!(
        "# Documents in this workspace\n\
         \n\
         Written by Ordin. Each heading is a folder of the Documents tree; under it are the documents it holds and where each is on this computer.\n\
         \n\
         ## (top)\n\
         - KAN-7 (Jira): https://acme.atlassian.net/browse/KAN-7\n\
         \n\
         ## a\n\
         \n\
         ## b\n\
         \n\
         ## designs/2026\n\
         - Your files: {folder}\n\
         - Alpha next (This computer): /home/asha/alpha\n\
         - zeta (Confluence): /home/asha/ordin/Linked copies/z\n"
    );
    assert_eq!(render_listing(root, &groups, &mut links), expected);
    // No `## (top)` when no link is at the top; no *Your files* line without a folder.
    let mut none = HashMap::new();
    let text = render_listing(root, &groups, &mut none);
    assert!(!text.contains("## (top)"));
    assert_eq!(text.matches("- Your files:").count(), 1);
}

// spec: ordin-desktop/components/WorkspaceService#WS-GR-12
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
            sqlite: &crate::SQLITE_MIGRATIONS[..5],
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
        sqlx::query("INSERT INTO source_links (id, workspace_id, kind, origin_location, display_name, state, added_at, filed_in) VALUES (?1, ?2, 'local_folder', ?3, ?4, 'active', ?5, 'designs')")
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
    let groups: i64 = sqlx::query_scalar("SELECT count(*) FROM document_groups")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(groups, 0);
    let filed: Vec<String> =
        sqlx::query_scalar("SELECT filed_in FROM source_links ORDER BY display_name")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(filed, vec!["designs".to_owned(), "designs".to_owned()]);
}

/// 2C W-GR-1 and W-GR-2: a round trip through JSON gives the same value; `folder_ticket` is absent
/// when `None`.
// spec: ordin-desktop/phase-2c-shared-types-wire#W-GR-1
// spec: ordin-desktop/phase-2c-shared-types-wire#W-GR-2
#[test]
fn round_trips() {
    let group = entry("designs/2026", true);
    let json = serde_json::to_value(&group).unwrap();
    assert_eq!(json["has_folder"], true);
    assert_eq!(serde_json::from_value::<GroupEntry>(json).unwrap(), group);
    let ticket = GroupBinTicket {
        workspace_id: WorkspaceId::new(),
        path: "confluence".to_owned(),
        folder_ticket: None,
    };
    let json = serde_json::to_value(&ticket).unwrap();
    assert!(json.get("folder_ticket").is_none());
    assert_eq!(
        serde_json::from_value::<GroupBinTicket>(json).unwrap(),
        ticket
    );
}
