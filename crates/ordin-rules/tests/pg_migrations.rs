//! The module's PostgreSQL slice against a real PostgreSQL 18 container (plan 01, "PostgreSQL 18 in
//! tests"): module `rules` applies from an empty database, a second apply changes nothing, and the six
//! tables exist empty with their checks. One container for this binary; its data folder is on tmpfs
//! and it runs with `fsync=off`, safe only because the data is thrown away. The image is pinned.
//! Needs a reachable container runtime (`DOCKER_HOST`); a test fails, never skips, when there is none.
//! The container is removed when the test process ends, however it ends (`keep_until_process_ends`).

use ordin_journal::{
    ApplyMode, DatabaseUrl, Datastore, DatastoreConfig, MigrationRegistry, MIGRATIONS,
};
use ordin_rules::RulesEngine;
use sqlx::{AssertSqlSafe, Connection, PgConnection};
use testcontainers::core::{IntoContainerPort, Mount, WaitFor};
use testcontainers::runners::AsyncRunner;
use testcontainers::{GenericImage, ImageExt};

const IMAGE: &str = "postgres";
const TAG: &str = "18.6";
const PASSWORD: &str = "ordin-test";
const READY: &str = "database system is ready to accept connections";

const TABLES: [&str; 7] = [
    "rules_control_starts",
    "rules_control_messages",
    "rules_control_locks",
    "rules_intake_places",
    "rules_run_facts",
    "rules_approved_calls",
    "rules_task_approvals",
];

/// The `application_name` of the connection that keeps the container alive.
const KEEPER: &str = "ordin-test-keeper";

/// The container's command: PostgreSQL through the image's own entrypoint, watched by a shell loop that
/// stops it once the keeper connection (`keep_until_process_ends`) has come (its database
/// `ordin_keeper_seen` exists) and gone, or when it has not
/// come within five minutes. The container is started with `auto_remove`, so Docker removes it as soon as
/// it stops. The arguments after the script name are PostgreSQL's command line.
const WATCHED_POSTGRES: &str = "docker-entrypoint.sh \"$@\" & pg=$!; seen=0; waited=0; \
    while kill -0 $pg 2>/dev/null; do sleep 1; waited=$((waited+1)); \
    n=$(psql -U postgres -h /var/run/postgresql -tAc \"SELECT (SELECT count(*) FROM pg_database WHERE datname = 'ordin_keeper_seen') || ':' || \
    (SELECT count(*) FROM pg_stat_activity WHERE application_name = 'ordin-test-keeper')\" 2>/dev/null); \
    case $n in 1:0) break;; 1:*) seen=1;; esac; \
    [ $seen = 0 ] && [ $waited -ge 300 ] && break; done; kill -INT $pg 2>/dev/null; wait $pg";

/// Keeps one connection to the container open for as long as this test process lives. When the process
/// ends, however it ends (a normal exit, a failed test, Ctrl-C, a kill), the kernel closes the
/// connection; the container sees it go, stops PostgreSQL and is removed by Docker. Nothing runs on the
/// host after the process, so it works the same when the tests run inside a container with no `docker`
/// command.
fn keep_until_process_ends(host: &str, port: u16) {
    let url =
        format!("postgres://postgres:{PASSWORD}@{host}:{port}/postgres?application_name={KEEPER}");
    let (connected, wait) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("the keeper's runtime");
        runtime.block_on(async move {
            let mut conn = PgConnection::connect(&url)
                .await
                .expect("the keeper's connection");
            // Marks that the keeper came, so a test binary that ends within the watcher's first poll
            // is still seen to have gone.
            sqlx::raw_sql(AssertSqlSafe("CREATE DATABASE ordin_keeper_seen"))
                .execute(&mut conn)
                .await
                .expect("the keeper's mark");
            let _ = connected.send(());
            // Held, never dropped, until the process ends.
            let _conn = conn;
            std::future::pending::<()>().await;
        });
    });
    wait.recv().expect("the keeper connected");
}

async fn exec(store: &Datastore, sql: &str) -> Result<(), sqlx::Error> {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
        .execute(store.postgres().expect("PostgreSQL"))
        .await
        .map(|_| ())
}

#[tokio::test]
async fn the_rules_module_applies_on_postgresql_18() {
    let container = GenericImage::new(IMAGE, TAG)
        .with_entrypoint("sh")
        .with_exposed_port(5432.tcp())
        .with_wait_for(WaitFor::message_on_stderr(READY))
        .with_wait_for(WaitFor::message_on_stdout(READY))
        .with_env_var("POSTGRES_PASSWORD", PASSWORD)
        .with_mount(Mount::tmpfs_mount("/var/lib/postgresql"))
        .with_host_config_modifier(|config| config.auto_remove = Some(true))
        .with_cmd([
            "-c",
            WATCHED_POSTGRES,
            "sh",
            "postgres",
            "-c",
            "fsync=off",
            "-c",
            "synchronous_commit=off",
        ])
        .start()
        .await
        .unwrap_or_else(|error| {
            panic!(
                "cannot start the PostgreSQL test container ({IMAGE}:{TAG}): {error}. Is the \
                 container runtime running, and does DOCKER_HOST point at its socket? DOCKER_HOST \
                 is currently {:?}.",
                std::env::var("DOCKER_HOST").ok()
            )
        });
    let host = container.get_host().await.expect("host").to_string();
    let port = container
        .get_host_port_ipv4(5432.tcp())
        .await
        .expect("mapped port");
    // A killed test process never drops `container`; the keeper's connection then closes and the
    // container stops and is removed (plan 01 FU-164).
    keep_until_process_ends(&host, port);
    let store = Datastore::open(DatastoreConfig::Postgres {
        url: DatabaseUrl::new(format!(
            "postgres://postgres:{PASSWORD}@{host}:{port}/postgres"
        )),
        max_connections: 4,
    })
    .await
    .expect("open the PostgreSQL datastore");

    let mut registry = MigrationRegistry::new();
    registry.register(MIGRATIONS).unwrap();
    registry.register(RulesEngine::migrations()).unwrap();
    let report = registry
        .apply(&store, ApplyMode::ApplyPending)
        .await
        .expect("the migrations apply");
    assert!(report
        .applied
        .contains(&(RulesEngine::MODULE.to_owned(), 1)));
    let again = registry
        .apply(&store, ApplyMode::ApplyPending)
        .await
        .unwrap();
    assert!(again.applied.is_empty(), "applying again changes nothing");

    for table in TABLES {
        let n: i64 =
            sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT COUNT(*) FROM {table}")))
                .fetch_one(store.postgres().unwrap())
                .await
                .unwrap_or_else(|e| panic!("{table}: {e}"));
        assert_eq!(n, 0, "{table} holds no rows");
    }
    // The keys and checks hold: a second holder of one lock, a digest that is not SHA-256 and a
    // start kind outside the three are refused.
    assert!(exec(
        &store,
        "INSERT INTO rules_control_locks (key, holder, expires_at) VALUES ('duty:x', 'r', now())"
    )
    .await
    .is_ok());
    assert!(exec(
        &store,
        "INSERT INTO rules_control_locks (key, holder, expires_at) VALUES ('duty:x', 'r2', now())"
    )
    .await
    .is_err());
    let digest = "a".repeat(64);
    let message = |digest: &str| {
        format!("INSERT INTO rules_control_messages (scope, asker, digest, seen_at) VALUES ('s', 'a', '{digest}', now())")
    };
    assert!(exec(&store, &message(&digest)).await.is_ok());
    assert!(exec(&store, &message("nothex")).await.is_err());
    let start = |kind: &str| {
        format!("INSERT INTO rules_control_starts (kind, key, period_seconds, window_start, starts) VALUES ('{kind}', 'k', 60, now(), 1)")
    };
    assert!(exec(&store, &start("scope")).await.is_ok());
    assert!(exec(&store, &start("person")).await.is_err());
    store.close().await;
}
