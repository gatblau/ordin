//! ID-PG-4: every store test runs twice, against a SQLite file and against `postgres:18.6` in
//! testcontainers, from one shared body per scenario. The bodies take a `CredentialPool` and see only
//! the `CredentialStore` interface, as the service does.

use std::sync::Arc;

use ordin_types::domain::identity::CredentialKind;
use ordin_types::time::Timestamp;
use ordin_types::{CodedError as _, CredentialId};
use sqlx::postgres::PgPoolOptions;
use sqlx::Row as _;

use super::harness::{migrated_pool, temp_dir};
use super::pg;
use crate::error::code;
use crate::service::new_row;
use crate::store::{self, CredentialPool, CredentialStore, Meta, Row};
use crate::POSTGRES_MIGRATIONS;

async fn sqlite() -> CredentialPool {
    CredentialPool::Sqlite(migrated_pool(&temp_dir()).await)
}

// spec: ordin-desktop/components/IdentityAndCredentials#ID-PG-4
/// An empty PostgreSQL database with this crate's PostgreSQL steps applied, one transaction each.
async fn postgres() -> CredentialPool {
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
    CredentialPool::Postgres(pool)
}

fn github(label: &str) -> Row {
    let now = Timestamp::from_unix_millis(Timestamp::now().unix_millis()).expect("now");
    new_row(
        CredentialId::new(),
        CredentialKind::Github,
        label.to_owned(),
        now,
        None,
        Meta {
            provider_host: "github.com".to_owned(),
            scopes: vec!["repo".to_owned(), "read:org".to_owned()],
            needs_sign_in: false,
            refused_at: None,
            last_error_code: None,
            display_name: Some("Octo Cat".to_owned()),
        },
    )
}

/// Saved, listed, marked, refreshed and revoked: the same results on either engine.
async fn round_trip(pool: CredentialPool) {
    let store: Arc<dyn CredentialStore> = store::open(pool);
    let row = github("octo");
    store.upsert(&row, true).await.expect("insert");
    assert_eq!(store.load_active().await.expect("load"), vec![row.clone()]);
    assert_eq!(
        store.state_of(row.credential.id).await.expect("state"),
        Some("active".to_owned())
    );

    let refused = Timestamp::from_unix_millis(1_700_000_000_000).expect("time");
    store
        .mark_needs_sign_in(row.credential.id, code::SIGN_IN_REQUIRED, Some(refused))
        .await
        .expect("mark");
    let loaded = store.load_active().await.expect("load");
    assert!(loaded[0].meta.needs_sign_in);
    assert_eq!(loaded[0].meta.refused_at, Some(refused));
    assert_eq!(
        loaded[0].meta.last_error_code.as_deref(),
        Some(code::SIGN_IN_REQUIRED)
    );

    let expires = Timestamp::from_unix_millis(1_800_000_000_000).expect("time");
    let refreshed = Timestamp::from_unix_millis(1_750_000_000_000).expect("time");
    store
        .record_refresh(row.credential.id, Some(expires), refreshed)
        .await
        .expect("refresh");
    let loaded = store.load_active().await.expect("load");
    assert_eq!(loaded[0].credential.expires_at, Some(expires));
    assert_eq!(loaded[0].credential.refreshed_at, Some(refreshed));

    // An update clears the sign-in mark, as C.10 says.
    let mut updated = loaded[0].clone();
    updated.credential.account_label = "octo-renamed".to_owned();
    store.upsert(&updated, false).await.expect("update");
    let loaded = store.load_active().await.expect("load");
    assert_eq!(loaded[0].credential.account_label, "octo-renamed");
    assert!(!loaded[0].meta.needs_sign_in);

    store.revoke(row.credential.id).await.expect("revoke");
    assert!(store.load_active().await.expect("load").is_empty());
    assert_eq!(
        store.state_of(row.credential.id).await.expect("state"),
        Some("revoked".to_owned())
    );
    assert_eq!(
        store.state_of(CredentialId::new()).await.expect("state"),
        None
    );
}

/// A second active row of the same kind and label is refused by `credentials_active_kind_label`;
/// through the store it answers what the SQLite store answers (`CRED_DUPLICATE`), and a revoked row
/// frees the label.
async fn duplicate_active(pool: CredentialPool) {
    let store = store::open(pool);
    let first = github("octo");
    store.upsert(&first, true).await.expect("first");
    let second = github("octo");
    let refused = store.upsert(&second, true).await.expect_err("duplicate");
    assert_eq!(refused.code(), code::DUPLICATE);
    assert_eq!(
        store.load_active().await.expect("load"),
        vec![first.clone()]
    );
    store.revoke(first.credential.id).await.expect("revoke");
    store.upsert(&second, true).await.expect("label free again");
}

#[tokio::test]
async fn round_trip_on_sqlite() {
    round_trip(sqlite().await).await;
}

#[tokio::test]
async fn round_trip_on_postgres() {
    round_trip(postgres().await).await;
}

#[tokio::test]
async fn duplicate_active_on_sqlite() {
    duplicate_active(sqlite().await).await;
}

#[tokio::test]
async fn duplicate_active_on_postgres() {
    duplicate_active(postgres().await).await;
}

/// Scenario *Happy path — a credential saved on PostgreSQL*: `identity.credentials` holds one active
/// row of kind "github".
#[tokio::test]
async fn a_saved_credential_is_one_active_github_row_in_the_identity_schema() {
    let pool = postgres().await;
    let CredentialPool::Postgres(pg) = pool.clone() else {
        unreachable!()
    };
    store::open(pool)
        .upsert(&github("octo"), true)
        .await
        .expect("insert");
    let rows = sqlx::query("SELECT kind, state FROM identity.credentials")
        .fetch_all(&pg)
        .await
        .expect("select");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get::<String, _>("kind"), "github");
    assert_eq!(rows[0].get::<String, _>("state"), "active");
}

/// Scenario *Error path — a duplicate active credential*: the unique index refuses a second active
/// row written outside the store.
#[tokio::test]
async fn the_unique_index_refuses_a_second_active_row_on_postgres() {
    let pool = postgres().await;
    let CredentialPool::Postgres(pg) = pool.clone() else {
        unreachable!()
    };
    let row = github("octo");
    store::open(pool).upsert(&row, true).await.expect("insert");
    let second = sqlx::query(
        "INSERT INTO identity.credentials (id, kind, account_label, keychain_ref, state, created_at) \
         VALUES ($1, 'github', 'octo', 'credential/github/x', 'active', now())",
    )
    .bind(CredentialId::new().0)
    .execute(&pg)
    .await
    .expect_err("refused");
    assert!(second
        .as_database_error()
        .is_some_and(|d| d.is_unique_violation()));
}
