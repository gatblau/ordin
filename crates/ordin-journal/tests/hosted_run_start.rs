//! Migration step 5 (ADR-135): an external action stored as `wrightrun_run_start` by an earlier
//! version is kept as `hosted_run_start`, on SQLite and on PostgreSQL 18. The PostgreSQL test needs a
//! reachable container runtime (`DOCKER_HOST`).

mod support;

use ordin_journal::{ApplyMode, Datastore, MigrationRegistry, ModuleMigrations, MIGRATIONS};
use support::{applied, count, exec, open_sqlite, pg, TempDir};

async fn migrate_to_step_4(store: &Datastore) {
    let mut registry = MigrationRegistry::new();
    registry
        .register(ModuleMigrations {
            module: "journal",
            sqlite: &MIGRATIONS.sqlite[..4],
            postgres: &MIGRATIONS.postgres[..4],
        })
        .unwrap();
    registry
        .apply(store, ApplyMode::ApplyPending)
        .await
        .unwrap();
}

const EARLIER_ROWS: &str = "INSERT INTO external_actions \
     (action_key, run_id, kind, destination, state, sent_at, confirmed_at) VALUES \
     ('0192f0e0-0000-7000-8000-000000000001', NULL, 'wrightrun_run_start', 'hosted', 'sent', \
      '2026-01-10T09:00:00.000Z', NULL), \
     ('0192f0e0-0000-7000-8000-000000000002', NULL, 'slack_post', '#sales', 'refused', \
      '2026-01-10T09:01:00.000Z', NULL)";

async fn assert_step_5_renamed(store: &Datastore) {
    let versions: Vec<i64> = applied(store).await.into_iter().map(|(_, v)| v).collect();
    assert_eq!(versions, [1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(
        count(
            store,
            "SELECT COUNT(*) FROM external_actions WHERE kind = 'hosted_run_start' \
             AND destination = 'hosted' AND state = 'sent'"
        )
        .await,
        1
    );
    assert_eq!(
        count(
            store,
            "SELECT COUNT(*) FROM external_actions WHERE kind = 'slack_post' AND state = 'refused'"
        )
        .await,
        1,
        "other kinds are unchanged"
    );
    assert_eq!(
        count(
            store,
            "SELECT COUNT(*) FROM external_actions WHERE kind = 'wrightrun_run_start'"
        )
        .await,
        0
    );
}

// Scenario: Edge — migration step 5 renames the stored hosted run start (ADR-135)
#[tokio::test]
async fn edge_migration_step_5_renames_the_stored_hosted_run_start() {
    let dir = TempDir::new();
    let store = open_sqlite(&dir).await;
    migrate_to_step_4(&store).await;
    exec(&store, EARLIER_ROWS).await;

    support::migrate(&store).await;

    assert_step_5_renamed(&store).await;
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
    // The earlier name is refused from now on.
    let Datastore::Sqlite(pool) = &store else {
        unreachable!()
    };
    let refused = sqlx::raw_sql(
        "INSERT INTO external_actions (action_key, run_id, kind, destination, state, sent_at) \
         VALUES ('0192f0e0-0000-7000-8000-000000000009', NULL, 'wrightrun_run_start', 'hosted', \
         'sent', '2026-01-10T09:02:00.000Z')",
    )
    .execute(pool)
    .await;
    assert!(refused.is_err());
}

// Scenario: Edge — migration step 5 renames the stored hosted run start, on PostgreSQL
#[tokio::test]
async fn edge_migration_step_5_renames_the_stored_hosted_run_start_on_postgres() {
    let store = pg::open_url(pg::empty_database().await).await;
    migrate_to_step_4(&store).await;
    exec(&store, EARLIER_ROWS).await;

    support::migrate(&store).await;

    assert_step_5_renamed(&store).await;
}
