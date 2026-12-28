//! Which functions a workspace shows (WorkspaceService.md WS-FN-1 to WS-FN-5; DatabaseMigrations.md
//! DM-WS-1, DM-WS-2), through the public interface on a real SQLite file.

mod support;

use ordin_journal::{
    ApplyMode, Datastore, DatastoreConfig, MigrationRegistry, ModuleMigrations, MIGRATIONS,
};
use ordin_workspaces::WorkspaceFunction::{
    Agents, Architecture, Dashboards, Email, Knowledge, Minutes,
};
use support::*;

// Scenario: Happy path — one workspace only
// spec: ordin-desktop/components/WorkspaceService#WS-FN-1
// spec: ordin-desktop/components/WorkspaceService#WS-FN-2
// spec: ordin-desktop/components/WorkspaceService#WS-FN-3
#[tokio::test]
async fn happy_path_one_workspace_only() {
    let env = Env::new().await;
    let one = env.create_workspace("One").await.id;
    let two = env.create_workspace("Two").await.id;
    assert_eq!(
        env.service.functions(one).await.unwrap(),
        [Agents, Dashboards, Knowledge]
    );
    // A new workspace needs no first value.
    assert_eq!(env.service.undecided_functions().await.unwrap(), []);
    for function in [Minutes, Architecture] {
        env.service.set_function(one, function, true).await.unwrap();
    }
    assert_eq!(
        env.service.functions(one).await.unwrap(),
        [Agents, Architecture, Dashboards, Minutes, Knowledge]
    );
    assert_eq!(
        env.service.functions(two).await.unwrap(),
        [Agents, Dashboards, Knowledge]
    );
    env.service.set_function(one, Minutes, false).await.unwrap();
    assert_eq!(
        env.service.functions(one).await.unwrap(),
        [Agents, Architecture, Dashboards, Knowledge]
    );
}

// Scenario: Edge case — decided once
// spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-WS-1
// spec: ordin-desktop/components/WorkspaceService#WS-FN-4
#[tokio::test]
async fn edge_case_decided_once() {
    let env = Env::new().await;
    let pool = env.journal.datastore().sqlite().unwrap().clone();
    let old = env.create_workspace("Old").await.id;
    let other = env.create_workspace("Other").await.id;
    sqlx::query("INSERT INTO workspace_functions_undecided SELECT id FROM workspaces")
        .execute(&pool)
        .await
        .unwrap();
    // Until it has its first value everything is shown but what the person hid.
    env.service.set_function(old, Email, false).await.unwrap();
    let shown = env.service.functions(old).await.unwrap();
    assert!(shown.len() == 7 && !shown.contains(&Email));
    let decide = [Email, Minutes];
    env.service.decide_functions(old, &decide).await.unwrap();
    assert_eq!(
        env.service.functions(old).await.unwrap(),
        [Agents, Dashboards, Minutes, Knowledge]
    );
    assert_eq!(env.service.undecided_functions().await.unwrap(), [other]);
    env.service.set_function(old, Minutes, false).await.unwrap();
    env.service.decide_functions(old, &decide).await.unwrap();
    assert_eq!(
        env.service.functions(old).await.unwrap(),
        [Agents, Dashboards, Knowledge]
    );
}

// Scenario: Happy path — agents hidden, and shown again
// spec: ordin-desktop/components/WorkspaceService#WS-FN-5
#[tokio::test]
async fn agents_and_dashboards_are_shown_until_they_are_hidden() {
    let env = Env::new().await;
    let one = env.create_workspace("One").await.id;
    let two = env.create_workspace("Two").await.id;
    env.service.set_function(one, Agents, false).await.unwrap();
    assert_eq!(
        env.service.functions(one).await.unwrap(),
        [Dashboards, Knowledge]
    );
    assert_eq!(
        env.service.functions(two).await.unwrap(),
        [Agents, Dashboards, Knowledge]
    );
    env.service.set_function(one, Agents, true).await.unwrap();
    assert_eq!(
        env.service.functions(one).await.unwrap(),
        [Agents, Dashboards, Knowledge]
    );
}

// Scenario: Error path — an archived workspace
// spec: ordin-desktop/components/WorkspaceService#WS-FN-2
#[tokio::test]
async fn error_path_an_archived_workspace() {
    let env = Env::new().await;
    let id = env.create_workspace("One").await.id;
    env.service.archive(id).await.unwrap();
    let refused = env.service.set_function(id, Minutes, true).await;
    assert_eq!(refused.unwrap_err().code(), "WS_NOT_ACTIVE");
    assert_eq!(
        env.service.functions(id).await.unwrap(),
        [Agents, Dashboards, Knowledge]
    );
    let unknown = ordin_workspaces::WorkspaceId::new();
    let refused = env.service.functions(unknown).await;
    assert_eq!(refused.unwrap_err().code(), "WS_NOT_FOUND");
}

// spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-WS-1
#[tokio::test]
async fn the_step_lists_the_workspaces_that_were_there() {
    let dir = TempDir::new();
    let store = Datastore::open(DatastoreConfig::Sqlite {
        path: dir.path().join("journal.db"),
        backup_dir: dir.path().join("backups"),
    })
    .await
    .unwrap();
    let steps = ordin_workspaces::migrations();
    let mut before = MigrationRegistry::new();
    before.register(MIGRATIONS).unwrap();
    before
        .register(ModuleMigrations {
            module: ordin_workspaces::MODULE_NAME,
            sqlite: &steps.sqlite[..9],
            postgres: &[],
        })
        .unwrap();
    before.apply(&store, ApplyMode::ApplyPending).await.unwrap();
    let pool = store.sqlite().unwrap();
    sqlx::query(
        "INSERT INTO workspaces (id, name, name_key, own_folder_place_id, state, created_at) \
         VALUES ('w', 'A', 'a', 'p', 'active', '2026-12-12T10:00:00.000Z')",
    )
    .execute(pool)
    .await
    .unwrap();
    let mut now = MigrationRegistry::new();
    now.register(MIGRATIONS).unwrap();
    now.register(steps).unwrap();
    now.apply(&store, ApplyMode::ApplyPending).await.unwrap();
    let listed: Vec<String> =
        sqlx::query_scalar("SELECT workspace_id FROM workspace_functions_undecided")
            .fetch_all(pool)
            .await
            .unwrap();
    assert_eq!(listed, ["w"]);
}

// A computer that has step 10 already keeps what was chosen.
// spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-WS-2
#[tokio::test]
async fn the_step_for_agents_and_dashboards_keeps_every_choice() {
    let env = Env::new().await;
    let pool = env.journal.datastore().sqlite().unwrap().clone();
    let id = env.create_workspace("One").await.id;
    env.service.set_function(id, Minutes, true).await.unwrap();
    env.service
        .set_function(id, Architecture, false)
        .await
        .unwrap();
    let before: Vec<(String, String, i64, String)> =
        sqlx::query_as("SELECT * FROM workspace_functions ORDER BY function")
            .fetch_all(&pool)
            .await
            .unwrap();
    sqlx::raw_sql(ordin_workspaces::migrations().sqlite[10].2)
        .execute(&pool)
        .await
        .unwrap();
    let after: Vec<(String, String, i64, String)> =
        sqlx::query_as("SELECT * FROM workspace_functions ORDER BY function")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!((before.len(), before), (after.len(), after));
    env.service
        .set_function(id, Dashboards, false)
        .await
        .unwrap();
    assert_eq!(
        env.service.functions(id).await.unwrap(),
        [Agents, Minutes, Knowledge]
    );
}
