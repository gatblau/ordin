//! Every read and write of `desktop_pairings`, `desktop_pairing_codes`, `desktop_pairing_attempts` and
//! `remote_api_listening`, behind one store interface with a SQLite and a PostgreSQL implementation
//! (RemoteApi.md RAPI-PG-1). The SQLite statements are the personal server's, unchanged; the
//! PostgreSQL ones work on the schema `remote_api` (RAPI-PG-3). Every query is fixed SQL with bound
//! parameters.

use std::sync::Arc;

use ordin_journal::Datastore;
use ordin_types::domain::server::PairingState;
use ordin_types::time::Timestamp;
use ordin_types::DesktopPairingId;
use sqlx::{PgPool, SqlitePool};

use crate::error::RemoteApiError;
use crate::PairingSummary;

/// PostgreSQL step 1 (RAPI-PG-3).
pub(crate) const POSTGRES_V1: &str = include_str!("sql/postgres_v1.sql");

/// The stored listening row, as the columns hold it.
pub(crate) struct ListeningColumns {
    pub(crate) address: String,
    pub(crate) port: i64,
    pub(crate) certificate_chain_pem: String,
    pub(crate) fingerprint: String,
    /// `None` when the stored time does not parse (SQLite text).
    pub(crate) changed_at: Option<Timestamp>,
}

/// One paired row for the key cache: id, computer name and key hash.
pub(crate) struct PairedKey {
    pub(crate) id: DesktopPairingId,
    pub(crate) computer_name: String,
    pub(crate) hash: String,
}

/// What a `POST /v1/pairing` attempt did inside its one transaction (Internal Logic 5.3–5.5).
pub(crate) enum PairStep {
    /// Pairing is stopped: 5 wrong codes in the window and the stop recorded.
    Stopped,
    /// No pending pairing holds the code; the attempt was recorded (and the stop, at the fifth).
    WrongCode,
    /// The code's pairing had expired; it is now `ended`.
    Expired,
    /// `max_paired_desktops` pairings are already paired.
    TooMany,
    /// The pairing is now `paired` with the key's hash, and its code row is gone.
    Paired(DesktopPairingId),
}

/// The inputs of one pairing attempt.
pub(crate) struct PairAttempt<'a> {
    pub(crate) now: Timestamp,
    pub(crate) window_start: Timestamp,
    pub(crate) code_hash: &'a str,
    pub(crate) attempts_to_stop: i64,
    pub(crate) max_paired: u32,
    pub(crate) key_hash: &'a str,
    pub(crate) computer_name: &'a str,
}

// spec: ordin-desktop/components/RemoteApi#RAPI-PG-1
#[async_trait::async_trait]
pub(crate) trait RemoteApiStore: Send + Sync {
    /// Internal Logic 6: clears the wrong-code attempts, writes the pending row and its code hash.
    async fn start_pairing(
        &self,
        id: DesktopPairingId,
        no_key_hash: &str,
        expires: Timestamp,
        code_hash: &str,
    ) -> Result<(), RemoteApiError>;
    /// Every pairing, oldest first.
    async fn list_pairings(&self) -> Result<Vec<PairingSummary>, RemoteApiError>;
    /// Internal Logic 7.1: `pending` or `paired` becomes `ended`; the number of rows changed.
    async fn end(&self, id: DesktopPairingId) -> Result<u64, RemoteApiError>;
    /// Internal Logic 5.3–5.5 in one transaction that no other attempt interleaves with.
    async fn pair(&self, attempt: PairAttempt<'_>) -> Result<PairStep, RemoteApiError>;
    /// Internal Logic 3.1: the `paired` rows.
    async fn paired_keys(&self) -> Result<Vec<PairedKey>, RemoteApiError>;
    async fn listening(&self) -> Result<Option<ListeningColumns>, RemoteApiError>;
    async fn put_listening(
        &self,
        address: &str,
        port: u16,
        certificate_chain_pem: &str,
        fingerprint: &str,
        changed_at: Timestamp,
    ) -> Result<(), RemoteApiError>;
    async fn delete_listening(&self) -> Result<(), RemoteApiError>;
    /// Internal Logic 9.7.
    async fn set_last_connected(
        &self,
        id: DesktopPairingId,
        at: Timestamp,
    ) -> Result<(), RemoteApiError>;
    /// Internal Logic 9.7.
    async fn set_last_sequence_sent(
        &self,
        id: DesktopPairingId,
        seq: i64,
    ) -> Result<(), RemoteApiError>;
}

/// The store of the engine behind the Journal's datastore (RAPI-PG-1).
pub(crate) fn open(datastore: &Datastore) -> Arc<dyn RemoteApiStore> {
    match datastore {
        Datastore::Sqlite(pool) => Arc::new(SqliteRemoteApiStore(pool.clone())),
        Datastore::Postgres(pool) => Arc::new(PostgresRemoteApiStore(pool.clone())),
    }
}

/// The personal server's store: the tables in the Journal's SQLite file.
pub(crate) struct SqliteRemoteApiStore(SqlitePool);

/// The team server's store: the tables in the schema `remote_api` of its PostgreSQL database.
pub(crate) struct PostgresRemoteApiStore(PgPool);

fn parse_state(text: &str) -> PairingState {
    match text {
        "pending" => PairingState::Pending,
        "paired" => PairingState::Paired,
        _ => PairingState::Ended,
    }
}

fn parse_time(text: Option<String>) -> Option<Timestamp> {
    text.and_then(|t| ordin_types::time::parse_rfc3339_ms_utc(&t).ok())
        .map(Timestamp)
}

/// `id, computer_name, state, paired_at, last_connected_at` of one SQLite `desktop_pairings` row.
type SqlitePairingRow = (String, String, String, Option<String>, Option<String>);

#[async_trait::async_trait]
impl RemoteApiStore for SqliteRemoteApiStore {
    async fn start_pairing(
        &self,
        id: DesktopPairingId,
        no_key_hash: &str,
        expires: Timestamp,
        code_hash: &str,
    ) -> Result<(), RemoteApiError> {
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        // A new start by the setup command lifts a stop (ADR-096 item 5).
        sqlx::query("DELETE FROM desktop_pairing_attempts")
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO desktop_pairings (id, computer_name, desktop_key_hash, code_expires_at, last_sequence_sent, state) \
             VALUES (?1, 'pending', ?2, ?3, 0, 'pending')",
        )
        .bind(id.to_string())
        .bind(no_key_hash)
        .bind(expires.to_wire())
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO desktop_pairing_codes (desktop_pairing_id, code_hash) VALUES (?1, ?2)",
        )
        .bind(id.to_string())
        .bind(code_hash)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn list_pairings(&self) -> Result<Vec<PairingSummary>, RemoteApiError> {
        let rows: Vec<SqlitePairingRow> = sqlx::query_as(
            "SELECT id, computer_name, state, paired_at, last_connected_at FROM desktop_pairings ORDER BY rowid",
        )
        .fetch_all(&self.0)
        .await?;
        Ok(rows
            .into_iter()
            .filter_map(|(id, computer_name, state, paired_at, last_connected_at)| {
                Some(PairingSummary {
                    desktop_pairing_id: id.parse().ok()?,
                    computer_name,
                    state: parse_state(&state),
                    paired_at: parse_time(paired_at),
                    last_connected_at: parse_time(last_connected_at),
                })
            })
            .collect())
    }

    async fn end(&self, id: DesktopPairingId) -> Result<u64, RemoteApiError> {
        Ok(sqlx::query(
            "UPDATE desktop_pairings SET state = 'ended' WHERE id = ?1 AND state IN ('pending', 'paired')",
        )
        .bind(id.to_string())
        .execute(&self.0)
        .await?
        .rows_affected())
    }

    async fn pair(&self, a: PairAttempt<'_>) -> Result<PairStep, RemoteApiError> {
        let window_start = a.window_start.to_wire();
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let (failures, stopped): (i64, i64) = sqlx::query_as(
            "SELECT count(*), coalesce(max(stopped), 0) FROM desktop_pairing_attempts WHERE at >= ?1",
        )
        .bind(&window_start)
        .fetch_one(&mut *tx)
        .await?;
        if failures >= a.attempts_to_stop && stopped == 1 {
            return Ok(PairStep::Stopped);
        }
        let found: Option<(String, String)> = sqlx::query_as(
            "SELECT p.id, p.code_expires_at FROM desktop_pairing_codes c \
             JOIN desktop_pairings p ON p.id = c.desktop_pairing_id \
             WHERE c.code_hash = ?1 AND p.state = 'pending'",
        )
        .bind(a.code_hash)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((id, expires_at)) = found else {
            sqlx::query("INSERT INTO desktop_pairing_attempts (at, stopped) VALUES (?1, 0)")
                .bind(a.now.to_wire())
                .execute(&mut *tx)
                .await?;
            if failures + 1 >= a.attempts_to_stop {
                // spec: ordin-desktop/components/RemoteApi#DESK_PAIRING_STOPPED
                sqlx::query("UPDATE desktop_pairing_attempts SET stopped = 1 WHERE at >= ?1")
                    .bind(&window_start)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query("UPDATE desktop_pairings SET state = 'ended' WHERE state = 'pending'")
                    .execute(&mut *tx)
                    .await?;
            }
            tx.commit().await?;
            return Ok(PairStep::WrongCode);
        };
        if expires_at < a.now.to_wire() {
            // spec: ordin-desktop/components/RemoteApi#DESK_CODE_EXPIRED
            sqlx::query("UPDATE desktop_pairings SET state = 'ended' WHERE id = ?1")
                .bind(&id)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            return Ok(PairStep::Expired);
        }
        let (paired,): (i64,) =
            sqlx::query_as("SELECT count(*) FROM desktop_pairings WHERE state = 'paired'")
                .fetch_one(&mut *tx)
                .await?;
        if paired >= i64::from(a.max_paired) {
            // spec: ordin-desktop/components/RemoteApi#DESK_TOO_MANY
            return Ok(PairStep::TooMany);
        }
        // spec: ordin-desktop/components/RemoteApi#DESK_KEY_STORED
        sqlx::query(
            "UPDATE desktop_pairings SET state = 'paired', desktop_key_hash = ?2, computer_name = ?3, paired_at = ?4 WHERE id = ?1",
        )
        .bind(&id)
        .bind(a.key_hash)
        .bind(a.computer_name)
        .bind(a.now.to_wire())
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM desktop_pairing_codes WHERE desktop_pairing_id = ?1")
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        let id: DesktopPairingId = id.parse().map_err(|_| RemoteApiError::Datastore)?;
        Ok(PairStep::Paired(id))
    }

    async fn paired_keys(&self) -> Result<Vec<PairedKey>, RemoteApiError> {
        let rows: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT id, computer_name, desktop_key_hash FROM desktop_pairings WHERE state = 'paired'",
        )
        .fetch_all(&self.0)
        .await?;
        Ok(rows
            .into_iter()
            .filter_map(|(id, computer_name, hash)| {
                Some(PairedKey {
                    id: id.parse().ok()?,
                    computer_name,
                    hash,
                })
            })
            .collect())
    }

    async fn listening(&self) -> Result<Option<ListeningColumns>, RemoteApiError> {
        let row: Option<(String, i64, String, String, String)> = sqlx::query_as(
            "SELECT address, port, certificate_chain_pem, fingerprint, changed_at FROM remote_api_listening WHERE singleton = 1",
        )
        .fetch_optional(&self.0)
        .await?;
        Ok(row.map(
            |(address, port, certificate_chain_pem, fingerprint, changed_at)| ListeningColumns {
                address,
                port,
                certificate_chain_pem,
                fingerprint,
                changed_at: parse_time(Some(changed_at)),
            },
        ))
    }

    async fn put_listening(
        &self,
        address: &str,
        port: u16,
        certificate_chain_pem: &str,
        fingerprint: &str,
        changed_at: Timestamp,
    ) -> Result<(), RemoteApiError> {
        sqlx::query(
            "INSERT INTO remote_api_listening (singleton, address, port, certificate_chain_pem, fingerprint, changed_at) \
             VALUES (1, ?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT (singleton) DO UPDATE SET address = ?1, port = ?2, certificate_chain_pem = ?3, fingerprint = ?4, changed_at = ?5",
        )
        .bind(address)
        .bind(i64::from(port))
        .bind(certificate_chain_pem)
        .bind(fingerprint)
        .bind(changed_at.to_wire())
        .execute(&self.0)
        .await?;
        Ok(())
    }

    async fn delete_listening(&self) -> Result<(), RemoteApiError> {
        sqlx::query("DELETE FROM remote_api_listening")
            .execute(&self.0)
            .await?;
        Ok(())
    }

    async fn set_last_connected(
        &self,
        id: DesktopPairingId,
        at: Timestamp,
    ) -> Result<(), RemoteApiError> {
        sqlx::query("UPDATE desktop_pairings SET last_connected_at = ?1 WHERE id = ?2")
            .bind(at.to_wire())
            .bind(id.to_string())
            .execute(&self.0)
            .await?;
        Ok(())
    }

    async fn set_last_sequence_sent(
        &self,
        id: DesktopPairingId,
        seq: i64,
    ) -> Result<(), RemoteApiError> {
        sqlx::query("UPDATE desktop_pairings SET last_sequence_sent = ?1 WHERE id = ?2")
            .bind(seq)
            .bind(id.to_string())
            .execute(&self.0)
            .await?;
        Ok(())
    }
}

type PgTime = chrono::DateTime<chrono::Utc>;

/// Serialises pairing attempts and starts against each other, as SQLite's `BEGIN IMMEDIATE` does: the
/// lock conflicts with itself and with every row change, and is released at commit or rollback.
const PG_SERIALISE: &str =
    "LOCK TABLE remote_api.desktop_pairings, remote_api.desktop_pairing_codes, \
     remote_api.desktop_pairing_attempts IN SHARE ROW EXCLUSIVE MODE";

// spec: ordin-desktop/components/RemoteApi#RAPI-PG-1
#[async_trait::async_trait]
impl RemoteApiStore for PostgresRemoteApiStore {
    async fn start_pairing(
        &self,
        id: DesktopPairingId,
        no_key_hash: &str,
        expires: Timestamp,
        code_hash: &str,
    ) -> Result<(), RemoteApiError> {
        let mut tx = self.0.begin().await?;
        sqlx::query(PG_SERIALISE).execute(&mut *tx).await?;
        // A new start by the setup command lifts a stop (ADR-096 item 5).
        sqlx::query("DELETE FROM remote_api.desktop_pairing_attempts")
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO remote_api.desktop_pairings (id, computer_name, desktop_key_hash, \
             code_expires_at, last_sequence_sent, state) VALUES ($1, 'pending', $2, $3, 0, 'pending')",
        )
        .bind(id.0)
        .bind(no_key_hash)
        .bind(expires.0)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO remote_api.desktop_pairing_codes (desktop_pairing_id, code_hash) VALUES ($1, $2)",
        )
        .bind(id.0)
        .bind(code_hash)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn list_pairings(&self) -> Result<Vec<PairingSummary>, RemoteApiError> {
        // Ids are UUIDv7, so their order is the order the pairings were started in.
        let rows: Vec<(uuid::Uuid, String, String, Option<PgTime>, Option<PgTime>)> =
            sqlx::query_as(
                "SELECT id, computer_name, state, paired_at, last_connected_at \
                 FROM remote_api.desktop_pairings ORDER BY id",
            )
            .fetch_all(&self.0)
            .await?;
        Ok(rows
            .into_iter()
            .map(
                |(id, computer_name, state, paired_at, last_connected_at)| PairingSummary {
                    desktop_pairing_id: DesktopPairingId(id),
                    computer_name,
                    state: parse_state(&state),
                    paired_at: paired_at.map(Timestamp),
                    last_connected_at: last_connected_at.map(Timestamp),
                },
            )
            .collect())
    }

    async fn end(&self, id: DesktopPairingId) -> Result<u64, RemoteApiError> {
        Ok(sqlx::query(
            "UPDATE remote_api.desktop_pairings SET state = 'ended' \
             WHERE id = $1 AND state IN ('pending', 'paired')",
        )
        .bind(id.0)
        .execute(&self.0)
        .await?
        .rows_affected())
    }

    async fn pair(&self, a: PairAttempt<'_>) -> Result<PairStep, RemoteApiError> {
        let mut tx = self.0.begin().await?;
        sqlx::query(PG_SERIALISE).execute(&mut *tx).await?;
        let (failures, stopped): (i64, bool) = sqlx::query_as(
            "SELECT count(*), coalesce(bool_or(stopped), FALSE) \
             FROM remote_api.desktop_pairing_attempts WHERE at >= $1",
        )
        .bind(a.window_start.0)
        .fetch_one(&mut *tx)
        .await?;
        if failures >= a.attempts_to_stop && stopped {
            return Ok(PairStep::Stopped);
        }
        let found: Option<(uuid::Uuid, PgTime)> = sqlx::query_as(
            "SELECT p.id, p.code_expires_at FROM remote_api.desktop_pairing_codes c \
             JOIN remote_api.desktop_pairings p ON p.id = c.desktop_pairing_id \
             WHERE c.code_hash = $1 AND p.state = 'pending'",
        )
        .bind(a.code_hash)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((id, expires_at)) = found else {
            sqlx::query(
                "INSERT INTO remote_api.desktop_pairing_attempts (at, stopped) VALUES ($1, FALSE)",
            )
            .bind(a.now.0)
            .execute(&mut *tx)
            .await?;
            if failures + 1 >= a.attempts_to_stop {
                // spec: ordin-desktop/components/RemoteApi#DESK_PAIRING_STOPPED
                sqlx::query(
                    "UPDATE remote_api.desktop_pairing_attempts SET stopped = TRUE WHERE at >= $1",
                )
                .bind(a.window_start.0)
                .execute(&mut *tx)
                .await?;
                sqlx::query(
                    "UPDATE remote_api.desktop_pairings SET state = 'ended' WHERE state = 'pending'",
                )
                .execute(&mut *tx)
                .await?;
            }
            tx.commit().await?;
            return Ok(PairStep::WrongCode);
        };
        if expires_at < a.now.0 {
            // spec: ordin-desktop/components/RemoteApi#DESK_CODE_EXPIRED
            sqlx::query("UPDATE remote_api.desktop_pairings SET state = 'ended' WHERE id = $1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            return Ok(PairStep::Expired);
        }
        let (paired,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM remote_api.desktop_pairings WHERE state = 'paired'",
        )
        .fetch_one(&mut *tx)
        .await?;
        if paired >= i64::from(a.max_paired) {
            // spec: ordin-desktop/components/RemoteApi#DESK_TOO_MANY
            return Ok(PairStep::TooMany);
        }
        // spec: ordin-desktop/components/RemoteApi#DESK_KEY_STORED
        sqlx::query(
            "UPDATE remote_api.desktop_pairings SET state = 'paired', desktop_key_hash = $2, \
             computer_name = $3, paired_at = $4 WHERE id = $1",
        )
        .bind(id)
        .bind(a.key_hash)
        .bind(a.computer_name)
        .bind(a.now.0)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM remote_api.desktop_pairing_codes WHERE desktop_pairing_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(PairStep::Paired(DesktopPairingId(id)))
    }

    async fn paired_keys(&self) -> Result<Vec<PairedKey>, RemoteApiError> {
        let rows: Vec<(uuid::Uuid, String, String)> = sqlx::query_as(
            "SELECT id, computer_name, desktop_key_hash FROM remote_api.desktop_pairings \
             WHERE state = 'paired'",
        )
        .fetch_all(&self.0)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, computer_name, hash)| PairedKey {
                id: DesktopPairingId(id),
                computer_name,
                hash,
            })
            .collect())
    }

    async fn listening(&self) -> Result<Option<ListeningColumns>, RemoteApiError> {
        let row: Option<(String, i32, String, String, PgTime)> = sqlx::query_as(
            "SELECT address, port, certificate_chain_pem, fingerprint, changed_at \
             FROM remote_api.remote_api_listening WHERE singleton = 1",
        )
        .fetch_optional(&self.0)
        .await?;
        Ok(row.map(
            |(address, port, certificate_chain_pem, fingerprint, changed_at)| ListeningColumns {
                address,
                port: i64::from(port),
                certificate_chain_pem,
                fingerprint,
                changed_at: Some(Timestamp(changed_at)),
            },
        ))
    }

    async fn put_listening(
        &self,
        address: &str,
        port: u16,
        certificate_chain_pem: &str,
        fingerprint: &str,
        changed_at: Timestamp,
    ) -> Result<(), RemoteApiError> {
        sqlx::query(
            "INSERT INTO remote_api.remote_api_listening (singleton, address, port, \
             certificate_chain_pem, fingerprint, changed_at) VALUES (1, $1, $2, $3, $4, $5) \
             ON CONFLICT (singleton) DO UPDATE SET address = $1, port = $2, \
             certificate_chain_pem = $3, fingerprint = $4, changed_at = $5",
        )
        .bind(address)
        .bind(i32::from(port))
        .bind(certificate_chain_pem)
        .bind(fingerprint)
        .bind(changed_at.0)
        .execute(&self.0)
        .await?;
        Ok(())
    }

    async fn delete_listening(&self) -> Result<(), RemoteApiError> {
        sqlx::query("DELETE FROM remote_api.remote_api_listening")
            .execute(&self.0)
            .await?;
        Ok(())
    }

    async fn set_last_connected(
        &self,
        id: DesktopPairingId,
        at: Timestamp,
    ) -> Result<(), RemoteApiError> {
        sqlx::query("UPDATE remote_api.desktop_pairings SET last_connected_at = $1 WHERE id = $2")
            .bind(at.0)
            .bind(id.0)
            .execute(&self.0)
            .await?;
        Ok(())
    }

    async fn set_last_sequence_sent(
        &self,
        id: DesktopPairingId,
        seq: i64,
    ) -> Result<(), RemoteApiError> {
        sqlx::query("UPDATE remote_api.desktop_pairings SET last_sequence_sent = $1 WHERE id = $2")
            .bind(seq)
            .bind(id.0)
            .execute(&self.0)
            .await?;
        Ok(())
    }
}

/// History pruning on SQLite (SA-RECON-05): ended pairings and old wrong-code attempts.
pub(crate) async fn prune_sqlite(pool: &SqlitePool, cutoff: Timestamp) -> Result<u64, sqlx::Error> {
    let cutoff = cutoff.to_wire();
    let mut tx = pool.begin().await?;
    let pairings = sqlx::query(
        "DELETE FROM desktop_pairings WHERE state = 'ended' \
         AND coalesce(last_connected_at, paired_at, code_expires_at) < ?1",
    )
    .bind(&cutoff)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let attempts = sqlx::query("DELETE FROM desktop_pairing_attempts WHERE at < ?1")
        .bind(&cutoff)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    tx.commit().await?;
    Ok(pairings + attempts)
}

/// History pruning on PostgreSQL. A pairing a team membership still refers to (TeamServer.md
/// TS-PG-1, `ON DELETE RESTRICT`) fails the whole transaction, which keeps every row.
pub(crate) async fn prune_postgres(pool: &PgPool, cutoff: Timestamp) -> Result<u64, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let pairings = sqlx::query(
        "DELETE FROM remote_api.desktop_pairings WHERE state = 'ended' \
         AND coalesce(last_connected_at, paired_at, code_expires_at) < $1",
    )
    .bind(cutoff.0)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let attempts = sqlx::query("DELETE FROM remote_api.desktop_pairing_attempts WHERE at < $1")
        .bind(cutoff.0)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    tx.commit().await?;
    Ok(pairings + attempts)
}

/// RAPI-PG-4: inside the caller's transaction, `ended` and the pending code gone; commits nothing.
// spec: ordin-desktop/components/RemoteApi#RAPI-PG-4
#[cfg(feature = "team-profile")]
pub(crate) async fn end_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: DesktopPairingId,
) -> Result<(), RemoteApiError> {
    let state: Option<(String,)> =
        sqlx::query_as("SELECT state FROM remote_api.desktop_pairings WHERE id = $1 FOR UPDATE")
            .bind(id.0)
            .fetch_optional(&mut **tx)
            .await?;
    match state {
        None => return Err(RemoteApiError::UnknownPairing),
        // Already ended: left as it is.
        Some((state,)) if state == "ended" => return Ok(()),
        Some(_) => {}
    }
    sqlx::query("UPDATE remote_api.desktop_pairings SET state = 'ended' WHERE id = $1")
        .bind(id.0)
        .execute(&mut **tx)
        .await?;
    sqlx::query("DELETE FROM remote_api.desktop_pairing_codes WHERE desktop_pairing_id = $1")
        .bind(id.0)
        .execute(&mut **tx)
        .await?;
    Ok(())
}
