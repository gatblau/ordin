//! JR-LX-1 (ADR-148): the `leanix_change` external action and migration step 7, on SQLite and on
//! PostgreSQL 18. The PostgreSQL test needs a reachable container runtime (`DOCKER_HOST`).

mod support;

use ordin_journal::{
    ApplyMode, Datastore, MigrationRegistry, ModuleMigrations, NewExternalAction, MIGRATIONS,
};
use ordin_types::domain::runs::{ExternalActionKind, ExternalActionState};
use ordin_types::{ExternalActionKey, RunId};
use support::{applied, count, exec, open_sqlite, pg, sqlite_journal, TempDir};

fn leanix(key: ExternalActionKey) -> NewExternalAction {
    NewExternalAction {
        action_key: key,
        run_id: Some(RunId::new()),
        kind: ExternalActionKind::LeanixChange,
        destination: "leanix:xx-1.leanix.net/AcmeWs/fact_sheet/new".to_owned(),
    }
}

// Scenario: Happy path — a leanix_change action is begun and confirmed
#[tokio::test]
async fn happy_path_a_leanix_change_action_is_begun_and_confirmed() {
    let f = sqlite_journal().await;
    let key = ExternalActionKey::new();
    f.journal.begin_external_action(leanix(key)).await.unwrap();
    let done = f.journal.confirm_external_action(key).await.unwrap();
    assert_eq!(done.state, ExternalActionState::Confirmed);
    assert_eq!(done.kind, ExternalActionKind::LeanixChange);
}

// Scenario: Error path — an unsettled action becomes an unknown outcome at start
#[tokio::test]
async fn error_path_an_unsettled_leanix_change_becomes_an_unknown_outcome_at_start() {
    let f = sqlite_journal().await;
    let key = ExternalActionKey::new();
    f.journal.begin_external_action(leanix(key)).await.unwrap();
    assert_eq!(f.journal.recover_external_actions().await.unwrap(), 1);
    let stored = f.journal.external_action(key).await.unwrap().unwrap();
    assert_eq!(stored.state, ExternalActionState::UnknownOutcome);
}

async fn migrate_to_step_6(store: &Datastore) {
    let mut registry = MigrationRegistry::new();
    registry
        .register(ModuleMigrations {
            module: "journal",
            sqlite: &MIGRATIONS.sqlite[..6],
            postgres: &MIGRATIONS.postgres[..6],
        })
        .unwrap();
    registry
        .apply(store, ApplyMode::ApplyPending)
        .await
        .unwrap();
}

const V6_ROWS: &str = "INSERT INTO external_actions \
     (action_key, run_id, kind, destination, state, sent_at, confirmed_at) VALUES \
     ('0192f0e0-0000-7000-8000-000000000001', NULL, 'telegram_post', 'chat-1', 'confirmed', \
      '2026-01-10T09:00:00.000Z', '2026-01-10T09:00:01.000Z'), \
     ('0192f0e0-0000-7000-8000-000000000002', NULL, 'handover_written', 'PROJ-1', 'sent', \
      '2026-01-10T09:01:00.000Z', NULL), \
     ('0192f0e0-0000-7000-8000-000000000003', NULL, 'email_send', 'a@acme.test', 'refused', \
      '2026-01-10T09:02:00.000Z', NULL)";

const ALL_ROWS: &str =
    "SELECT CAST(action_key AS TEXT) || '|' || coalesce(CAST(run_id AS TEXT), '') || '|' \
     || kind || '|' || destination || '|' || state || '|' || CAST(sent_at AS TEXT) || '|' \
     || coalesce(CAST(confirmed_at AS TEXT), '') FROM external_actions ORDER BY action_key";

async fn rows(store: &Datastore) -> Vec<String> {
    match store {
        Datastore::Sqlite(pool) => sqlx::query_scalar(ALL_ROWS).fetch_all(pool).await.unwrap(),
        Datastore::Postgres(pool) => sqlx::query_scalar(ALL_ROWS).fetch_all(pool).await.unwrap(),
    }
}

async fn assert_step_7_keeps_rows(store: &Datastore, before: Vec<String>) {
    let versions: Vec<i64> = applied(store).await.into_iter().map(|(_, v)| v).collect();
    assert_eq!(versions.last(), Some(&7));
    assert_eq!(rows(store).await, before, "the 3 rows are unchanged");
    exec(
        store,
        "INSERT INTO external_actions (action_key, run_id, kind, destination, state, sent_at) \
         VALUES ('0192f0e0-0000-7000-8000-000000000009', NULL, 'leanix_change', 'leanix:x', 'sent', \
         '2026-01-10T09:03:00.000Z')",
    )
    .await;
    assert_eq!(
        count(
            store,
            "SELECT COUNT(*) FROM external_actions WHERE kind = 'leanix_change'"
        )
        .await,
        1
    );
}

// Scenario: Edge case — the v7 migration keeps every earlier row
#[tokio::test]
async fn edge_case_the_v7_migration_keeps_every_earlier_row() {
    let dir = TempDir::new();
    let store = open_sqlite(&dir).await;
    migrate_to_step_6(&store).await;
    exec(&store, V6_ROWS).await;
    let before = rows(&store).await;
    assert_eq!(before.len(), 3);
    support::migrate(&store).await;
    assert_step_7_keeps_rows(&store, before).await;
    assert_eq!(
        count(
            &store,
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name IN \
             ('external_actions_run','external_actions_state','external_actions_kind')"
        )
        .await,
        3,
        "the indexes are kept"
    );
}

// Scenario: Edge case — the v7 migration keeps every earlier row, on PostgreSQL
#[tokio::test]
async fn edge_case_the_v7_migration_keeps_every_earlier_row_on_postgres() {
    let store = pg::open_url(pg::empty_database().await).await;
    migrate_to_step_6(&store).await;
    exec(&store, V6_ROWS).await;
    let before = rows(&store).await;
    support::migrate(&store).await;
    assert_step_7_keeps_rows(&store, before).await;
}
