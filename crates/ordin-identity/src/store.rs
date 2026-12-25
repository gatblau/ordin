//! The two tables of this crate in the journal database (Data Model) and their migration steps, behind
//! one store interface with a SQLite and a PostgreSQL implementation (ID-PG-1). Every query is
//! parameterised; no SQL text is built from a value (SA-DB-01).

use ordin_types::domain::identity::{Credential, CredentialKind, CredentialState};
use ordin_types::time::parse_rfc3339_ms_utc;
use ordin_types::time::Timestamp;
use ordin_types::CredentialId;
use std::sync::Arc;

use sqlx::{PgPool, Row as _, SqlitePool};

use crate::error::{code, CredError};

/// Step 1: the two tables, exactly as the Data Model states them.
// spec: ordin-desktop/components/IdentityAndCredentials#SA-RECON-01
pub(crate) const MIGRATION_1_SQL: &str = r#"CREATE TABLE credentials (
    id            TEXT PRIMARY KEY CHECK (length(id) = 36),
    kind          TEXT NOT NULL CHECK (kind IN ('github','oidc','slack','confluence','microsoft','google',
                     'mail_server_single_sign_on','mail_server_password','mail_server_app_password','gitlab')),
    account_label TEXT NOT NULL CHECK (length(account_label) BETWEEN 1 AND 254),
    keychain_ref  TEXT NOT NULL CHECK (length(keychain_ref) BETWEEN 1 AND 255),
    expires_at    TEXT,
    state         TEXT NOT NULL CHECK (state IN ('active','revoked')),
    created_at    TEXT NOT NULL,
    refreshed_at  TEXT
);
CREATE UNIQUE INDEX credentials_active_kind_label ON credentials(kind, account_label) WHERE state = 'active';

-- chosen here: non-secret sign-in health and granted scopes
CREATE TABLE credential_meta (
    credential_id   TEXT PRIMARY KEY REFERENCES credentials(id) ON DELETE CASCADE,
    provider_host   TEXT NOT NULL CHECK (length(provider_host) BETWEEN 1 AND 255),
    scopes          TEXT NOT NULL DEFAULT '[]',          -- JSON array of strings
    needs_sign_in   INTEGER NOT NULL DEFAULT 0 CHECK (needs_sign_in IN (0,1)),
    refused_at      TEXT,
    last_error_code TEXT CHECK (last_error_code IS NULL OR length(last_error_code) <= 64),
    display_name    TEXT CHECK (display_name IS NULL OR length(display_name) BETWEEN 1 AND 254)
);
"#;

/// Step 2 (amended January 2026, ADR-106): the kind `CHECK` widened by `jira`, a widening rebuild under
/// DatabaseMigrations rule 12a. `credential_meta` is copied and dropped before `credentials`, so no
/// `ON DELETE CASCADE` fires; the renames carry its reference to the new `credentials`.
pub(crate) const MIGRATION_2_SQL: &str = r#"CREATE TABLE credentials_v2 (
    id            TEXT PRIMARY KEY CHECK (length(id) = 36),
    kind          TEXT NOT NULL CHECK (kind IN ('github','oidc','slack','confluence','microsoft','google',
                     'mail_server_single_sign_on','mail_server_password','mail_server_app_password','gitlab','jira')),
    account_label TEXT NOT NULL CHECK (length(account_label) BETWEEN 1 AND 254),
    keychain_ref  TEXT NOT NULL CHECK (length(keychain_ref) BETWEEN 1 AND 255),
    expires_at    TEXT,
    state         TEXT NOT NULL CHECK (state IN ('active','revoked')),
    created_at    TEXT NOT NULL,
    refreshed_at  TEXT
);
CREATE TABLE credential_meta_v2 (
    credential_id   TEXT PRIMARY KEY REFERENCES credentials_v2(id) ON DELETE CASCADE,
    provider_host   TEXT NOT NULL CHECK (length(provider_host) BETWEEN 1 AND 255),
    scopes          TEXT NOT NULL DEFAULT '[]',
    needs_sign_in   INTEGER NOT NULL DEFAULT 0 CHECK (needs_sign_in IN (0,1)),
    refused_at      TEXT,
    last_error_code TEXT CHECK (last_error_code IS NULL OR length(last_error_code) <= 64),
    display_name    TEXT CHECK (display_name IS NULL OR length(display_name) BETWEEN 1 AND 254)
);
INSERT INTO credentials_v2 SELECT id, kind, account_label, keychain_ref, expires_at, state, created_at, refreshed_at FROM credentials;
INSERT INTO credential_meta_v2 SELECT credential_id, provider_host, scopes, needs_sign_in, refused_at, last_error_code, display_name FROM credential_meta;
DROP TABLE credential_meta;
DROP TABLE credentials;
ALTER TABLE credentials_v2 RENAME TO credentials;
ALTER TABLE credential_meta_v2 RENAME TO credential_meta;
CREATE UNIQUE INDEX credentials_active_kind_label ON credentials(kind, account_label) WHERE state = 'active';
"#;

/// Step 3 (ID-LX-5, added 2026-12-21): the kind `CHECK` widened by `leanix`, the same widening rebuild
/// as step 2 under DatabaseMigrations rule 12a; every row is kept.
// spec: ordin-desktop/components/IdentityAndCredentials#ID-LX-5
pub(crate) const MIGRATION_3_SQL: &str = r#"CREATE TABLE credentials_v3 (
    id            TEXT PRIMARY KEY CHECK (length(id) = 36),
    kind          TEXT NOT NULL CHECK (kind IN ('github','oidc','slack','confluence','microsoft','google',
                     'mail_server_single_sign_on','mail_server_password','mail_server_app_password','gitlab','jira',
                     'leanix')),
    account_label TEXT NOT NULL CHECK (length(account_label) BETWEEN 1 AND 254),
    keychain_ref  TEXT NOT NULL CHECK (length(keychain_ref) BETWEEN 1 AND 255),
    expires_at    TEXT,
    state         TEXT NOT NULL CHECK (state IN ('active','revoked')),
    created_at    TEXT NOT NULL,
    refreshed_at  TEXT
);
CREATE TABLE credential_meta_v3 (
    credential_id   TEXT PRIMARY KEY REFERENCES credentials_v3(id) ON DELETE CASCADE,
    provider_host   TEXT NOT NULL CHECK (length(provider_host) BETWEEN 1 AND 255),
    scopes          TEXT NOT NULL DEFAULT '[]',
    needs_sign_in   INTEGER NOT NULL DEFAULT 0 CHECK (needs_sign_in IN (0,1)),
    refused_at      TEXT,
    last_error_code TEXT CHECK (last_error_code IS NULL OR length(last_error_code) <= 64),
    display_name    TEXT CHECK (display_name IS NULL OR length(display_name) BETWEEN 1 AND 254)
);
INSERT INTO credentials_v3 SELECT id, kind, account_label, keychain_ref, expires_at, state, created_at, refreshed_at FROM credentials;
INSERT INTO credential_meta_v3 SELECT credential_id, provider_host, scopes, needs_sign_in, refused_at, last_error_code, display_name FROM credential_meta;
DROP TABLE credential_meta;
DROP TABLE credentials;
ALTER TABLE credentials_v3 RENAME TO credentials;
ALTER TABLE credential_meta_v3 RENAME TO credential_meta;
CREATE UNIQUE INDEX credentials_active_kind_label ON credentials(kind, account_label) WHERE state = 'active';
"#;

/// PostgreSQL step 1 (ID-PG-3): both tables in the schema `identity`, in the shape SQLite reaches
/// after its step 2.
// spec: ordin-desktop/components/IdentityAndCredentials#ID-PG-3
pub(crate) const POSTGRES_MIGRATION_1_SQL: &str = r#"CREATE SCHEMA identity;
CREATE TABLE identity.credentials (
    id            UUID PRIMARY KEY,
    kind          TEXT NOT NULL CONSTRAINT credentials_kind_check CHECK (kind IN ('github','oidc','slack','confluence','microsoft','google',
                     'mail_server_single_sign_on','mail_server_password','mail_server_app_password','gitlab','jira')),
    account_label TEXT NOT NULL CHECK (char_length(account_label) BETWEEN 1 AND 254),
    keychain_ref  TEXT NOT NULL CHECK (char_length(keychain_ref) BETWEEN 1 AND 255),
    expires_at    TIMESTAMPTZ,
    state         TEXT NOT NULL CHECK (state IN ('active','revoked')),
    created_at    TIMESTAMPTZ NOT NULL,
    refreshed_at  TIMESTAMPTZ
);
CREATE UNIQUE INDEX credentials_active_kind_label ON identity.credentials (kind, account_label) WHERE state = 'active';
CREATE TABLE identity.credential_meta (
    credential_id   UUID PRIMARY KEY REFERENCES identity.credentials(id) ON DELETE CASCADE,
    provider_host   TEXT NOT NULL CHECK (char_length(provider_host) BETWEEN 1 AND 255),
    scopes          JSONB NOT NULL DEFAULT '[]'::jsonb CHECK (jsonb_typeof(scopes) = 'array'),
    needs_sign_in   BOOLEAN NOT NULL DEFAULT FALSE,
    refused_at      TIMESTAMPTZ,
    last_error_code TEXT CHECK (last_error_code IS NULL OR char_length(last_error_code) <= 64),
    display_name    TEXT CHECK (display_name IS NULL OR char_length(display_name) BETWEEN 1 AND 254)
);
"#;

/// The non-secret sign-in health of one credential (`credential_meta`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Meta {
    pub provider_host: String,
    pub scopes: Vec<String>,
    pub needs_sign_in: bool,
    pub refused_at: Option<Timestamp>,
    pub last_error_code: Option<String>,
    pub display_name: Option<String>,
}

/// One `credentials` row with its `credential_meta` row.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Row {
    pub credential: Credential,
    pub meta: Meta,
}

pub(crate) fn kind_str(kind: CredentialKind) -> &'static str {
    match kind {
        CredentialKind::Github => "github",
        CredentialKind::Gitlab => "gitlab",
        CredentialKind::Oidc => "oidc",
        CredentialKind::Slack => "slack",
        CredentialKind::Confluence => "confluence",
        CredentialKind::Microsoft => "microsoft",
        CredentialKind::Google => "google",
        CredentialKind::MailServerSingleSignOn => "mail_server_single_sign_on",
        CredentialKind::MailServerPassword => "mail_server_password",
        CredentialKind::MailServerAppPassword => "mail_server_app_password",
        CredentialKind::Jira => "jira",
        CredentialKind::Leanix => "leanix",
    }
}

fn kind_from(raw: &str) -> Option<CredentialKind> {
    serde_json::from_value(serde_json::Value::from(raw)).ok()
}

fn store_failed<E>(_: E) -> CredError {
    CredError::of(code::STORE_FAILED)
}

fn ts(raw: Option<String>) -> Result<Option<Timestamp>, CredError> {
    raw.map(|text| parse_rfc3339_ms_utc(&text).map(Timestamp))
        .transpose()
        .map_err(store_failed)
}

fn wire(t: Option<Timestamp>) -> Option<String> {
    t.map(|t| t.to_wire())
}

const SELECT: &str =
    "SELECT c.id, c.kind, c.account_label, c.keychain_ref, c.expires_at, c.state, \
     c.created_at, c.refreshed_at, m.provider_host, m.scopes, m.needs_sign_in, m.refused_at, \
     m.last_error_code, m.display_name \
     FROM credentials c JOIN credential_meta m ON m.credential_id = c.id WHERE c.state = 'active'";

/// The datastore the program hands over, built from the pool inside the Journal's `Datastore`
/// (ID-PG-1). This crate keeps its single edge to `ordin-types`, so it owns this enum.
#[derive(Clone)]
pub enum CredentialPool {
    Sqlite(SqlitePool),
    Postgres(PgPool),
}

impl From<SqlitePool> for CredentialPool {
    fn from(pool: SqlitePool) -> Self {
        CredentialPool::Sqlite(pool)
    }
}

impl From<PgPool> for CredentialPool {
    fn from(pool: PgPool) -> Self {
        CredentialPool::Postgres(pool)
    }
}

/// Every read and write of `credentials` and `credential_meta` (ID-PG-1). The service never names
/// the engine; it holds one of these.
// spec: ordin-desktop/components/IdentityAndCredentials#ID-PG-1
#[async_trait::async_trait]
pub(crate) trait CredentialStore: Send + Sync {
    /// A.3: every active row with its meta row.
    async fn load_active(&self) -> Result<Vec<Row>, CredError>;
    /// C.10: inserts a new row or updates the row of the same id, with its meta row, in one
    /// transaction. A unique-index violation among active rows is `CRED_DUPLICATE`.
    // spec: ordin-desktop/components/IdentityAndCredentials#ID-WR-2
    async fn upsert(&self, row: &Row, is_new: bool) -> Result<(), CredError>;
    /// Marks a credential `needs_sign_in` with its reason (A.4, E.3, E.4, F.3).
    async fn mark_needs_sign_in(
        &self,
        id: CredentialId,
        last_error_code: &str,
        refused_at: Option<Timestamp>,
    ) -> Result<(), CredError>;
    /// E.4: a refresh sets `expires_at` and `refreshed_at`.
    async fn record_refresh(
        &self,
        id: CredentialId,
        expires_at: Option<Timestamp>,
        refreshed_at: Timestamp,
    ) -> Result<(), CredError>;
    /// G.2: `state='revoked'`.
    async fn revoke(&self, id: CredentialId) -> Result<(), CredError>;
    /// The stored state of any row, active or revoked; None when the id is unknown.
    async fn state_of(&self, id: CredentialId) -> Result<Option<String>, CredError>;
}

/// The store of the engine behind `pool`.
pub(crate) fn open(pool: CredentialPool) -> Arc<dyn CredentialStore> {
    match pool {
        CredentialPool::Sqlite(pool) => Arc::new(SqliteCredentialStore(pool)),
        CredentialPool::Postgres(pool) => Arc::new(PostgresCredentialStore(pool)),
    }
}

/// The desktop's and the personal server's store: the tables in the Journal's SQLite file.
pub(crate) struct SqliteCredentialStore(SqlitePool);

/// The team server's store: the tables in the schema `identity` of its PostgreSQL database.
pub(crate) struct PostgresCredentialStore(PgPool);

fn unique_or_failed(e: &sqlx::Error) -> CredError {
    let unique = e
        .as_database_error()
        .is_some_and(|d| d.is_unique_violation());
    CredError::of(if unique {
        code::DUPLICATE
    } else {
        code::STORE_FAILED
    })
}

#[async_trait::async_trait]
impl CredentialStore for SqliteCredentialStore {
    /// A.3: every active row with its meta row.
    async fn load_active(&self) -> Result<Vec<Row>, CredError> {
        let rows = sqlx::query(SELECT)
            .fetch_all(&self.0)
            .await
            .map_err(store_failed)?;
        rows.iter().map(read_row).collect()
    }

    /// C.10: inserts a new row or updates the row of the same id, with its meta row, in one transaction.
    /// A unique-index violation on `(kind, account_label)` among active rows is `CRED_DUPLICATE`.
    async fn upsert(&self, row: &Row, is_new: bool) -> Result<(), CredError> {
        let c = &row.credential;
        let m = &row.meta;
        let scopes = serde_json::to_string(&m.scopes).map_err(store_failed)?;
        let mut tx = self.0.begin().await.map_err(store_failed)?;
        let written = if is_new {
            sqlx::query(
                "INSERT INTO credentials (id, kind, account_label, keychain_ref, expires_at, state, created_at, refreshed_at) \
                 VALUES (?, ?, ?, ?, ?, 'active', ?, ?)",
            )
            .bind(c.id.to_string())
            .bind(kind_str(c.kind))
            .bind(&c.account_label)
            .bind(&c.keychain_ref)
            .bind(wire(c.expires_at))
            .bind(c.created_at.to_wire())
            .bind(wire(c.refreshed_at))
            .execute(&mut *tx)
            .await
        } else {
            sqlx::query(
                "UPDATE credentials SET kind = ?, account_label = ?, keychain_ref = ?, expires_at = ?, refreshed_at = ? \
                 WHERE id = ?",
            )
            .bind(kind_str(c.kind))
            .bind(&c.account_label)
            .bind(&c.keychain_ref)
            .bind(wire(c.expires_at))
            .bind(wire(c.refreshed_at))
            .bind(c.id.to_string())
            .execute(&mut *tx)
            .await
        };
        if let Err(e) = written {
            return Err(unique_or_failed(&e));
        }
        sqlx::query(
            "INSERT INTO credential_meta (credential_id, provider_host, scopes, needs_sign_in, refused_at, last_error_code, display_name) \
             VALUES (?, ?, ?, 0, NULL, ?, ?) \
             ON CONFLICT (credential_id) DO UPDATE SET provider_host = excluded.provider_host, scopes = excluded.scopes, \
             needs_sign_in = 0, refused_at = NULL, display_name = excluded.display_name",
        )
        .bind(c.id.to_string())
        .bind(&m.provider_host)
        .bind(scopes)
        .bind(&m.last_error_code)
        .bind(&m.display_name)
        .execute(&mut *tx)
        .await
        .map_err(store_failed)?;
        tx.commit().await.map_err(store_failed)
    }

    /// Marks a credential `needs_sign_in` with its reason (A.4, E.3, E.4, F.3).
    async fn mark_needs_sign_in(
        &self,
        id: CredentialId,
        last_error_code: &str,
        refused_at: Option<Timestamp>,
    ) -> Result<(), CredError> {
        sqlx::query(
            "UPDATE credential_meta SET needs_sign_in = 1, last_error_code = ?, \
             refused_at = COALESCE(?, refused_at) WHERE credential_id = ?",
        )
        .bind(last_error_code)
        .bind(wire(refused_at))
        .bind(id.to_string())
        .execute(&self.0)
        .await
        .map_err(store_failed)?;
        Ok(())
    }

    /// E.4: a refresh sets `expires_at` and `refreshed_at`.
    async fn record_refresh(
        &self,
        id: CredentialId,
        expires_at: Option<Timestamp>,
        refreshed_at: Timestamp,
    ) -> Result<(), CredError> {
        sqlx::query("UPDATE credentials SET expires_at = ?, refreshed_at = ? WHERE id = ?")
            .bind(wire(expires_at))
            .bind(refreshed_at.to_wire())
            .bind(id.to_string())
            .execute(&self.0)
            .await
            .map_err(store_failed)?;
        Ok(())
    }

    /// G.2: `state='revoked'`.
    async fn revoke(&self, id: CredentialId) -> Result<(), CredError> {
        sqlx::query("UPDATE credentials SET state = 'revoked' WHERE id = ?")
            .bind(id.to_string())
            .execute(&self.0)
            .await
            .map_err(store_failed)?;
        Ok(())
    }

    /// The stored state of any row, active or revoked; None when the id is unknown.
    async fn state_of(&self, id: CredentialId) -> Result<Option<String>, CredError> {
        let row = sqlx::query("SELECT state FROM credentials WHERE id = ?")
            .bind(id.to_string())
            .fetch_optional(&self.0)
            .await
            .map_err(store_failed)?;
        row.map(|r| r.try_get::<String, _>("state").map_err(store_failed))
            .transpose()
    }
}

fn read_row(row: &sqlx::sqlite::SqliteRow) -> Result<Row, CredError> {
    let get = |name: &str| row.try_get::<String, _>(name).map_err(store_failed);
    let opt = |name: &str| row.try_get::<Option<String>, _>(name).map_err(store_failed);
    let id = CredentialId::parse(&get("id")?).map_err(store_failed)?;
    let kind = kind_from(&get("kind")?).ok_or_else(|| CredError::of(code::STORE_FAILED))?;
    let scopes: Vec<String> = serde_json::from_str(&get("scopes")?).map_err(store_failed)?;
    let needs: i64 = row.try_get("needs_sign_in").map_err(store_failed)?;
    Ok(Row {
        credential: Credential {
            id,
            kind,
            account_label: get("account_label")?,
            keychain_ref: get("keychain_ref")?,
            expires_at: ts(opt("expires_at")?)?,
            state: CredentialState::Active,
            created_at: ts(Some(get("created_at")?))?
                .ok_or_else(|| CredError::of(code::STORE_FAILED))?,
            refreshed_at: ts(opt("refreshed_at")?)?,
        },
        meta: Meta {
            provider_host: get("provider_host")?,
            scopes,
            needs_sign_in: needs == 1,
            refused_at: ts(opt("refused_at")?)?,
            last_error_code: opt("last_error_code")?,
            display_name: opt("display_name")?,
        },
    })
}

const PG_SELECT: &str =
    "SELECT c.id, c.kind, c.account_label, c.keychain_ref, c.expires_at, c.state, \
     c.created_at, c.refreshed_at, m.provider_host, m.scopes::text AS scopes, m.needs_sign_in, \
     m.refused_at, m.last_error_code, m.display_name \
     FROM identity.credentials c JOIN identity.credential_meta m ON m.credential_id = c.id \
     WHERE c.state = 'active'";

fn pg_ts(t: Option<Timestamp>) -> Option<chrono::DateTime<chrono::Utc>> {
    t.map(|t| t.0)
}

fn read_pg_row(row: &sqlx::postgres::PgRow) -> Result<Row, CredError> {
    let get = |name: &str| row.try_get::<String, _>(name).map_err(store_failed);
    let opt = |name: &str| row.try_get::<Option<String>, _>(name).map_err(store_failed);
    let at = |name: &str| {
        row.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>(name)
            .map(|t| t.map(Timestamp))
            .map_err(store_failed)
    };
    let id: uuid::Uuid = row.try_get("id").map_err(store_failed)?;
    let kind = kind_from(&get("kind")?).ok_or_else(|| CredError::of(code::STORE_FAILED))?;
    let scopes: Vec<String> = serde_json::from_str(&get("scopes")?).map_err(store_failed)?;
    let needs: bool = row.try_get("needs_sign_in").map_err(store_failed)?;
    Ok(Row {
        credential: Credential {
            id: CredentialId(id),
            kind,
            account_label: get("account_label")?,
            keychain_ref: get("keychain_ref")?,
            expires_at: at("expires_at")?,
            state: CredentialState::Active,
            created_at: at("created_at")?.ok_or_else(|| CredError::of(code::STORE_FAILED))?,
            refreshed_at: at("refreshed_at")?,
        },
        meta: Meta {
            provider_host: get("provider_host")?,
            scopes,
            needs_sign_in: needs,
            refused_at: at("refused_at")?,
            last_error_code: opt("last_error_code")?,
            display_name: opt("display_name")?,
        },
    })
}

// spec: ordin-desktop/components/IdentityAndCredentials#ID-PG-1
#[async_trait::async_trait]
impl CredentialStore for PostgresCredentialStore {
    async fn load_active(&self) -> Result<Vec<Row>, CredError> {
        let rows = sqlx::query(PG_SELECT)
            .fetch_all(&self.0)
            .await
            .map_err(store_failed)?;
        rows.iter().map(read_pg_row).collect()
    }

    async fn upsert(&self, row: &Row, is_new: bool) -> Result<(), CredError> {
        let c = &row.credential;
        let m = &row.meta;
        let scopes = serde_json::to_string(&m.scopes).map_err(store_failed)?;
        let mut tx = self.0.begin().await.map_err(store_failed)?;
        let written = if is_new {
            sqlx::query(
                "INSERT INTO identity.credentials (id, kind, account_label, keychain_ref, expires_at, state, created_at, refreshed_at) \
                 VALUES ($1, $2, $3, $4, $5, 'active', $6, $7)",
            )
            .bind(c.id.0)
            .bind(kind_str(c.kind))
            .bind(&c.account_label)
            .bind(&c.keychain_ref)
            .bind(pg_ts(c.expires_at))
            .bind(c.created_at.0)
            .bind(pg_ts(c.refreshed_at))
            .execute(&mut *tx)
            .await
        } else {
            sqlx::query(
                "UPDATE identity.credentials SET kind = $1, account_label = $2, keychain_ref = $3, \
                 expires_at = $4, refreshed_at = $5 WHERE id = $6",
            )
            .bind(kind_str(c.kind))
            .bind(&c.account_label)
            .bind(&c.keychain_ref)
            .bind(pg_ts(c.expires_at))
            .bind(pg_ts(c.refreshed_at))
            .bind(c.id.0)
            .execute(&mut *tx)
            .await
        };
        if let Err(e) = written {
            return Err(unique_or_failed(&e));
        }
        sqlx::query(
            "INSERT INTO identity.credential_meta (credential_id, provider_host, scopes, needs_sign_in, refused_at, last_error_code, display_name) \
             VALUES ($1, $2, $3::jsonb, FALSE, NULL, $4, $5) \
             ON CONFLICT (credential_id) DO UPDATE SET provider_host = excluded.provider_host, scopes = excluded.scopes, \
             needs_sign_in = FALSE, refused_at = NULL, display_name = excluded.display_name",
        )
        .bind(c.id.0)
        .bind(&m.provider_host)
        .bind(scopes)
        .bind(&m.last_error_code)
        .bind(&m.display_name)
        .execute(&mut *tx)
        .await
        .map_err(store_failed)?;
        tx.commit().await.map_err(store_failed)
    }

    async fn mark_needs_sign_in(
        &self,
        id: CredentialId,
        last_error_code: &str,
        refused_at: Option<Timestamp>,
    ) -> Result<(), CredError> {
        sqlx::query(
            "UPDATE identity.credential_meta SET needs_sign_in = TRUE, last_error_code = $1, \
             refused_at = COALESCE($2, refused_at) WHERE credential_id = $3",
        )
        .bind(last_error_code)
        .bind(pg_ts(refused_at))
        .bind(id.0)
        .execute(&self.0)
        .await
        .map_err(store_failed)?;
        Ok(())
    }

    async fn record_refresh(
        &self,
        id: CredentialId,
        expires_at: Option<Timestamp>,
        refreshed_at: Timestamp,
    ) -> Result<(), CredError> {
        sqlx::query(
            "UPDATE identity.credentials SET expires_at = $1, refreshed_at = $2 WHERE id = $3",
        )
        .bind(pg_ts(expires_at))
        .bind(refreshed_at.0)
        .bind(id.0)
        .execute(&self.0)
        .await
        .map_err(store_failed)?;
        Ok(())
    }

    async fn revoke(&self, id: CredentialId) -> Result<(), CredError> {
        sqlx::query("UPDATE identity.credentials SET state = 'revoked' WHERE id = $1")
            .bind(id.0)
            .execute(&self.0)
            .await
            .map_err(store_failed)?;
        Ok(())
    }

    async fn state_of(&self, id: CredentialId) -> Result<Option<String>, CredError> {
        let row = sqlx::query("SELECT state FROM identity.credentials WHERE id = $1")
            .bind(id.0)
            .fetch_optional(&self.0)
            .await
            .map_err(store_failed)?;
        row.map(|r| r.try_get::<String, _>("state").map_err(store_failed))
            .transpose()
    }
}
