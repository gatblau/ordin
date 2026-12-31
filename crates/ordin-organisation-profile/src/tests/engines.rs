//! OP-PG-4: every store test runs twice, against a SQLite file and against `postgres:18.6` in
//! testcontainers, from one shared body per scenario. The bodies drive the service over a
//! `ProfilePool`, so they see only what a caller sees.

use std::sync::Arc;
use std::time::Duration;

use ordin_types::time::Timestamp;
use ordin_types::OrganisationProfileId;
use serde_json::json;
use sqlx::postgres::PgPoolOptions;
use sqlx::Row as _;

use super::pg;
use super::support::{
    document, migrated_pool, settle, write_installer, Key, Site, TempRoot, TestClock,
};
use crate::store::{self, ProfilePool};
use crate::{
    InstallerSettings, OrganisationProfileDocument, OrganisationProfileService, ProfileError,
    ProfileMode, ProfileOptions, ProfileState, RefreshOutcome, RemoteAgentStatus,
    POSTGRES_MIGRATIONS,
};

async fn sqlite(root: &TempRoot) -> ProfilePool {
    ProfilePool::Sqlite(migrated_pool(root.path()).await)
}

// spec: ordin-desktop/components/OrganisationProfile#OP-PG-4
/// An empty PostgreSQL database with this crate's PostgreSQL steps applied, one transaction each.
async fn postgres(_root: &TempRoot) -> ProfilePool {
    let url = pg::empty_database().await;
    let pool = PgPoolOptions::new()
        .max_connections(4)
        .connect(&url)
        .await
        .expect("connect");
    for (_, _, sql) in POSTGRES_MIGRATIONS {
        let mut tx = pool.begin().await.expect("begin");
        sqlx::raw_sql(*sql).execute(&mut *tx).await.expect("step");
        tx.commit().await.expect("commit");
    }
    ProfilePool::Postgres(pool)
}

async fn start(
    root: &TempRoot,
    pool: ProfilePool,
    clock: Arc<TestClock>,
) -> OrganisationProfileService {
    OrganisationProfileService::start(
        ProfileMode::Read {
            pool,
            data_root: root.path().to_path_buf(),
            http: reqwest::Client::new(),
            build_defaults: InstallerSettings::default(),
        },
        ProfileOptions {
            refresh_interval: Duration::from_secs(3600),
            clock,
        },
    )
    .await
    .expect("start")
}

fn hosted(name: &str, address: &str) -> serde_json::Value {
    json!({"name": name, "route": "hosted_agent", "address": address,
           "identity": {"issuer": "https://idp.example.com", "client_id": "c", "audience": "a"}})
}

/// Activation, replacement, the remote agent sync and a restart from the cached profile: the same
/// results on either engine.
async fn activation_and_sync(pool: ProfilePool, root: TempRoot) {
    let site = Site::new().await;
    let key = Key::k1();
    site.serve(
        &document(
            "1.0.0",
            json!({"remote_agents": [hosted("Alpha", "https://a.example.com"),
                                     hosted("Beta", "https://b.example.com")]}),
        ),
        &key,
    )
    .await;
    write_installer(root.path(), &site.url(), &[&key]);
    let clock = TestClock::new();
    let service = start(&root, pool.clone(), clock.clone()).await;
    settle(&service).await;
    assert_eq!(service.status().state, ProfileState::Active);
    assert_eq!(service.status().active_version.as_deref(), Some("1.0.0"));
    let agents = service.remote_agents().await.expect("agents");
    assert_eq!(
        agents
            .iter()
            .map(|a| a.display_name.as_str())
            .collect::<Vec<_>>(),
        vec!["Alpha", "Beta"]
    );
    let alpha = agents[0].id;
    service
        .mark_remote_agent_enabled(alpha)
        .await
        .expect("enable");
    assert_eq!(
        service.remote_agent(alpha).await.expect("alpha").status,
        RemoteAgentStatus::Enabled
    );

    // 1.1.0 moves Alpha and drops Beta: Alpha is listed again, Beta withdrawn.
    site.serve(
        &document(
            "1.1.0",
            json!({"remote_agents": [hosted("Alpha", "https://a2.example.com")]}),
        ),
        &key,
    )
    .await;
    clock.advance(Duration::from_secs(1));
    assert_eq!(
        service.refresh().await.expect("refresh"),
        RefreshOutcome::Activated {
            profile_version: "1.1.0".into()
        }
    );
    let agents = service.remote_agents().await.expect("agents");
    assert_eq!(agents.len(), 2);
    assert_eq!(agents[0].status, RemoteAgentStatus::Listed);
    assert_eq!(
        agents[0].deployment_address.as_deref(),
        Some("https://a2.example.com")
    );
    assert_eq!(agents[1].status, RemoteAgentStatus::Withdrawn);

    // The same document again is no change.
    clock.advance(Duration::from_secs(1));
    assert!(!matches!(
        service.refresh().await.expect("refresh"),
        RefreshOutcome::Activated { .. }
    ));
    service.shutdown().await;

    // A restart with the address gone offline uses the cached, active row.
    drop(site);
    let again = start(&root, pool, clock).await;
    assert_eq!(again.status().active_version.as_deref(), Some("1.1.0"));
    again.shutdown().await;
}

/// Activation of a row that is not `verified` is refused and rolled back on either engine.
async fn unverified_activation(pool: ProfilePool) {
    let store = store::open(pool);
    let id = OrganisationProfileId::new();
    store
        .insert_fetched(
            id,
            "h..s",
            &"d".repeat(64),
            "/tmp/profile",
            Timestamp::now(),
        )
        .await
        .expect("insert");
    let doc: OrganisationProfileDocument =
        serde_json::from_slice(&document("1.0.0", json!({}))).expect("document");
    let error = store
        .activate(id, &doc, Timestamp::now())
        .await
        .expect_err("refused");
    assert!(matches!(error, ProfileError::UnverifiedActivation));
    assert!(store.active_row().await.expect("active").is_none());
    let row = store
        .row_by_digest(&"d".repeat(64))
        .await
        .expect("digest")
        .expect("row");
    assert_eq!(row.state, "fetched");
    assert_eq!(row.id, id.to_string());
    store.delete_unfinished(&row.id).await.expect("delete");
    assert!(store
        .row_by_digest(&"d".repeat(64))
        .await
        .expect("digest")
        .is_none());
}

#[tokio::test]
async fn activation_and_sync_on_sqlite() {
    let root = TempRoot::new();
    activation_and_sync(sqlite(&root).await, root).await;
}

#[tokio::test]
async fn activation_and_sync_on_postgres() {
    let root = TempRoot::new();
    activation_and_sync(postgres(&root).await, root).await;
}

#[tokio::test]
async fn unverified_activation_on_sqlite() {
    let root = TempRoot::new();
    unverified_activation(sqlite(&root).await).await;
}

#[tokio::test]
async fn unverified_activation_on_postgres() {
    let root = TempRoot::new();
    unverified_activation(postgres(&root).await).await;
}

/// Scenario *Happy path — activation on PostgreSQL*: exactly one row in state "active".
#[tokio::test]
async fn activation_leaves_one_active_row_in_the_organisation_profile_schema() {
    let root = TempRoot::new();
    let pool = postgres(&root).await;
    let ProfilePool::Postgres(pg) = pool.clone() else {
        unreachable!()
    };
    let site = Site::new().await;
    site.serve(&document("1.0.0", json!({})), &Key::k1()).await;
    write_installer(root.path(), &site.url(), &[&Key::k1()]);
    let service = start(&root, pool, TestClock::new()).await;
    settle(&service).await;
    let rows = sqlx::query("SELECT state FROM organisation_profile.organisation_profiles")
        .fetch_all(&pg)
        .await
        .expect("select");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get::<String, _>("state"), "active");
    service.shutdown().await;
}

/// Scenario *Error path — a second active row is refused on PostgreSQL*: the unique index
/// `organisation_profiles_one_active` refuses a second `active` row written outside the activation
/// transaction.
#[tokio::test]
async fn the_unique_index_refuses_a_second_active_row_on_postgres() {
    let root = TempRoot::new();
    let pool = postgres(&root).await;
    let ProfilePool::Postgres(pg) = pool.clone() else {
        unreachable!()
    };
    let site = Site::new().await;
    site.serve(&document("1.0.0", json!({})), &Key::k1()).await;
    write_installer(root.path(), &site.url(), &[&Key::k1()]);
    let service = start(&root, pool, TestClock::new()).await;
    settle(&service).await;
    let refused = sqlx::query(
        "INSERT INTO organisation_profile.organisation_profiles (id, profile_version, signature, \
         document_digest, cached_path, state, fetched_at, verified_at, activated_at) \
         VALUES ($1, '9.9.9', 'h..s', $2, '/tmp/p', 'active', now(), now(), now())",
    )
    .bind(OrganisationProfileId::new().0)
    .bind("e".repeat(64))
    .execute(&pg)
    .await
    .expect_err("refused");
    assert!(refused
        .as_database_error()
        .is_some_and(|d| d.is_unique_violation()));
    service.shutdown().await;
}
