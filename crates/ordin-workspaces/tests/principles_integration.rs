//! A workspace's principles, boundaries and autonomy switch (WorkspaceService.md WS-PR-1 to WS-PR-7)
//! through the public interface on a real SQLite file: one test per Gherkin scenario, named after it,
//! and the migration from step 8 to step 9 (WS-PR-2, amended 2026-12-12).

mod support;

use ordin_journal::{
    ApplyMode, Datastore, DatastoreConfig, MigrationRegistry, ModuleMigrations, MIGRATIONS,
};
use ordin_workspaces::{WorkspaceDeps, WorkspaceService};
use support::*;

fn texts(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

// Scenario: Happy path — saved in order and read back after a restart (WS-PR-3, WS-PR-4)
// spec: ordin-desktop/components/WorkspaceService#WS-PR-3
// spec: ordin-desktop/components/WorkspaceService#WS-PR-4
#[tokio::test]
async fn happy_path_saved_in_order_and_read_back_after_a_restart() {
    let env = Env::new().await;
    let ws = env.create_workspace("Suppliers").await;
    let saved = env
        .service
        .set_principles(
            ws.id,
            texts(&["Customers first", "Keep it short"]),
            texts(&["Never promise dates"]),
        )
        .await
        .unwrap();
    assert!(saved.changed_at.is_some());

    let again = WorkspaceService::new(WorkspaceDeps {
        journal: env.journal.as_ref().clone(),
        rules: env.rules.clone(),
        files: env.files.clone(),
        sharepoint: env.sharepoint.clone(),
        confluence: env.confluence.clone(),
        jira: env.jira.clone(),
        data_root: env.data_root.clone(),
        documents_dir: env.documents.clone(),
        on_server: false,
    })
    .await
    .unwrap();
    let read = again.principles(ws.id).await.unwrap();
    assert_eq!(
        read.principles,
        texts(&["Customers first", "Keep it short"])
    );
    assert_eq!(read.boundaries, texts(&["Never promise dates"]));
    // No switch row was written, so it reads on (WS-DR-1).
    assert!(read.autonomy_on);
}

// Scenario: Edge case — an upgraded workspace (WS-PR-2)
// Data Model: a store at step 8 holding one workspace keeps it after step 9, which adds two tables.
// spec: ordin-desktop/components/WorkspaceService#WS-PR-2
#[tokio::test]
async fn edge_case_an_upgraded_workspace() {
    let dir = TempDir::new();
    let store = Datastore::open(DatastoreConfig::Sqlite {
        path: dir.path().join("journal.db"),
        backup_dir: dir.path().join("backups"),
    })
    .await
    .unwrap();
    let steps = ordin_workspaces::migrations();
    assert_eq!(steps.sqlite.len(), 11);
    assert_eq!(steps.sqlite[8].0, 9);
    let mut registry = MigrationRegistry::new();
    registry.register(MIGRATIONS).unwrap();
    registry
        .register(ModuleMigrations {
            module: ordin_workspaces::MODULE_NAME,
            sqlite: &steps.sqlite[..8],
            postgres: &[],
        })
        .unwrap();
    registry
        .apply(&store, ApplyMode::ApplyPending)
        .await
        .unwrap();
    let pool = store.sqlite().unwrap().clone();
    let ws = ordin_workspaces::WorkspaceId::new();
    sqlx::query(
        "INSERT INTO workspaces (id, name, name_key, own_folder_place_id, state, created_at) \
         VALUES (?1, 'A', 'a', ?2, 'active', '2026-12-12T10:00:00.000Z')",
    )
    .bind(ws.to_string())
    .bind(ordin_workspaces::PlaceId::new().to_string())
    .execute(&pool)
    .await
    .unwrap();

    let mut registry = MigrationRegistry::new();
    registry.register(MIGRATIONS).unwrap();
    registry.register(ordin_workspaces::migrations()).unwrap();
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
    assert_eq!(count("SELECT count(*) FROM workspace_principles").await, 0);
    assert_eq!(count("SELECT count(*) FROM workspace_autonomy").await, 0);
    assert!(sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(&pool)
        .await
        .unwrap()
        .is_empty());

    // And through the service: an existing workspace reads empty lists and the switch on (WS-DR-1).
    let env = Env::new().await;
    let fresh = env.create_workspace("Upgraded").await;
    let read = env.service.principles(fresh.id).await.unwrap();
    assert!(read.principles.is_empty() && read.boundaries.is_empty());
    assert!(read.autonomy_on);
    assert_eq!(read.changed_at, None);
}

// Scenario: A new workspace answers for the person (WS-DR-1)
// spec: ordin-desktop/components/WorkspaceService#WS-DR-1
#[tokio::test]
async fn happy_path_a_new_workspace_answers_for_the_person() {
    let env = Env::new().await;
    let ws = env.create_workspace("Suppliers").await;
    let read = env.service.principles(ws.id).await.unwrap();
    assert!(read.autonomy_on);
    assert!(read.principles.is_empty());
}

// Scenario: Turning it on with no principle succeeds (WS-DR-2)
// spec: ordin-desktop/components/WorkspaceService#WS-DR-2
#[tokio::test]
async fn happy_path_turning_it_on_with_no_principle_succeeds() {
    let env = Env::new().await;
    let ws = env.create_workspace("Suppliers").await;
    env.service.set_autonomy(ws.id, false).await.unwrap();
    let on = env.service.set_autonomy(ws.id, true).await.unwrap();
    assert!(on.autonomy_on);
    assert!(on.principles.is_empty());
    assert!(env.service.principles(ws.id).await.unwrap().autonomy_on);
}

// Scenario: Turning it off is kept (WS-DR-1)
// spec: ordin-desktop/components/WorkspaceService#WS-DR-1
#[tokio::test]
async fn happy_path_turning_it_off_is_kept() {
    let env = Env::new().await;
    let ws = env.create_workspace("Suppliers").await;
    let off = env.service.set_autonomy(ws.id, false).await.unwrap();
    assert!(!off.autonomy_on);
    assert!(!env.service.principles(ws.id).await.unwrap().autonomy_on);
}

// Scenario: Removing the last principle leaves the switch as it is (WS-DR-2)
// spec: ordin-desktop/components/WorkspaceService#WS-DR-2
#[tokio::test]
async fn happy_path_removing_the_last_principle_leaves_the_switch() {
    let env = Env::new().await;
    let ws = env.create_workspace("Suppliers").await;
    env.service
        .set_principles(ws.id, texts(&["Customers first"]), Vec::new())
        .await
        .unwrap();
    env.service.set_autonomy(ws.id, true).await.unwrap();
    let left = env
        .service
        .set_principles(ws.id, Vec::new(), Vec::new())
        .await
        .unwrap();
    assert!(left.autonomy_on);
    env.service.set_autonomy(ws.id, false).await.unwrap();
    let still_off = env
        .service
        .set_principles(ws.id, Vec::new(), Vec::new())
        .await
        .unwrap();
    assert!(!still_off.autonomy_on);
}

// Scenario: Error case — too long (WS-PR-4)
// spec: ordin-desktop/components/WorkspaceService#WS-PR-4
#[tokio::test]
async fn error_case_too_long() {
    let env = Env::new().await;
    let ws = env.create_workspace("Suppliers").await;
    env.service
        .set_principles(ws.id, texts(&["Customers first"]), texts(&["No dates"]))
        .await
        .unwrap();
    for (principles, boundaries) in [
        (vec!["x".repeat(301)], Vec::new()),
        (Vec::new(), vec!["   ".to_owned()]),
        (vec!["p".to_owned(); 21], Vec::new()),
    ] {
        let err = env
            .service
            .set_principles(ws.id, principles, boundaries)
            .await
            .unwrap_err();
        assert_eq!(err.code(), "WS_PRINCIPLES_INVALID");
    }
    let read = env.service.principles(ws.id).await.unwrap();
    assert_eq!(read.principles, texts(&["Customers first"]));
    assert_eq!(read.boundaries, texts(&["No dates"]));
    // 300 characters and 20 items are kept, trimmed.
    let ok = env
        .service
        .set_principles(
            ws.id,
            vec![format!("  {}  ", "y".repeat(300))],
            vec!["b".to_owned(); 20],
        )
        .await
        .unwrap();
    assert_eq!(ok.principles, vec!["y".repeat(300)]);
    assert_eq!(ok.boundaries.len(), 20);
}

// Scenario: Error case — a workspace in the Bin (WS-PR-4, WS-PR-5)
// spec: ordin-desktop/components/WorkspaceService#WS-PR-4
// spec: ordin-desktop/components/WorkspaceService#WS-PR-5
#[tokio::test]
async fn error_case_a_workspace_in_the_bin() {
    let env = Env::new().await;
    let ws = env.create_workspace("Suppliers").await;
    env.service.move_to_bin(ws.id).await.unwrap();
    let err = env
        .service
        .set_principles(ws.id, texts(&["Customers first"]), Vec::new())
        .await
        .unwrap_err();
    assert_eq!(err.code(), "WS_NOT_ACTIVE");
    let err = env.service.set_autonomy(ws.id, false).await.unwrap_err();
    assert_eq!(err.code(), "WS_NOT_ACTIVE");
    // Any state may be read (WS-PR-3); an unknown workspace is not found.
    assert!(env.service.principles(ws.id).await.is_ok());
    let err = env
        .service
        .principles(ordin_workspaces::WorkspaceId::new())
        .await
        .unwrap_err();
    assert_eq!(err.code(), "WS_NOT_FOUND");
}

// WS-PR-8: the team's lists replace this computer's with WS-PR-4's checks; the switch is untouched.
// spec: ordin-desktop/components/WorkspaceService#WS-PR-8
#[tokio::test]
async fn happy_path_the_teams_lists_leave_the_switch_as_it_is() {
    let env = Env::new().await;
    let ws = env.create_workspace("Suppliers").await;
    env.service.set_autonomy(ws.id, false).await.unwrap();
    let taken = env
        .service
        .set_shared_principles(ws.id, texts(&["Safety first"]), texts(&["No spend"]))
        .await
        .unwrap();
    assert_eq!(taken.principles, texts(&["Safety first"]));
    assert_eq!(taken.boundaries, texts(&["No spend"]));
    assert!(!taken.autonomy_on, "syncing never turns the switch on");
    let refused = env
        .service
        .set_shared_principles(ws.id, vec!["x".repeat(301)], Vec::new())
        .await
        .unwrap_err();
    assert_eq!(refused.code(), "WS_PRINCIPLES_INVALID");
}
