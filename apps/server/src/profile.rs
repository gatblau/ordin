//! The server profile record, module `server` (OrdinServer.md *Shared Context* › *Server profile
//! record* and *Data Model*). `setup profile team` writes the row.

use ordin_journal::{Datastore, ModuleMigrations};
use ordin_types::domain::{ServerProfile, ServerProfileKind, ServerShape};
use ordin_types::id::ServerProfileId;
use ordin_types::time::Timestamp;

use crate::error::ServerError;

/// The module name the migration registry knows this program by (no hyphen is admitted).
pub const MODULE: &str = "server";

/// This program's migrations; registered after the Journal's.
// spec: ordin-desktop/components/OrdinServer#0001_server_profiles
pub fn migrations() -> ModuleMigrations {
    ModuleMigrations {
        module: MODULE,
        sqlite: &[(1, "server profiles", include_str!("sql/sqlite_v1.sql"))],
        postgres: &[(1, "server profiles", include_str!("sql/postgres_v1.sql"))],
    }
}

/// The one `server_profiles` row, if setup has chosen a profile.
pub async fn read(store: &Datastore) -> Result<Option<ServerProfile>, ServerError> {
    let row = match store {
        Datastore::Sqlite(pool) => sqlx::query_as::<_, (String, String, Option<String>, String)>(
            "SELECT id, profile, shape, chosen_at FROM server_profiles",
        )
        .fetch_optional(pool)
        .await
        .map_err(store_failed)?,
        Datastore::Postgres(pool) => sqlx::query_as::<
            _,
            (
                sqlx::types::Uuid,
                String,
                Option<String>,
                chrono::DateTime<chrono::Utc>,
            ),
        >(
            "SELECT id, profile, shape, chosen_at FROM server_profiles"
        )
        .fetch_optional(pool)
        .await
        .map_err(store_failed)?
        .map(|(id, profile, shape, at)| (id.to_string(), profile, shape, Timestamp(at).to_wire())),
    };
    let Some((id, profile, shape, chosen_at)) = row else {
        return Ok(None);
    };
    // The table's checks admit no other value, so an unreadable row is no named error (exit 70).
    let unreadable = || ServerError::unexpected("the server profile record cannot be read");
    let id = ServerProfileId::parse(&id).map_err(|_| unreadable())?;
    let profile: ServerProfileKind =
        serde_json::from_value(serde_json::Value::String(profile)).map_err(|_| unreadable())?;
    let shape: Option<ServerShape> = match shape {
        Some(s) => {
            Some(serde_json::from_value(serde_json::Value::String(s)).map_err(|_| unreadable())?)
        }
        None => None,
    };
    let chosen_at: Timestamp =
        serde_json::from_value(serde_json::Value::String(chosen_at)).map_err(|_| unreadable())?;
    Ok(Some(ServerProfile {
        id,
        profile,
        shape,
        chosen_at,
    }))
}

/// Writes the team profile's row (`setup profile team`); the caller has seen that there is none.
#[cfg(feature = "team-profile")]
pub async fn write_team(store: &Datastore) -> Result<(), ServerError> {
    let pool = store
        .postgres()
        .ok_or_else(ServerError::team_database_not_set)?;
    sqlx::query(
        "INSERT INTO server_profiles (id, profile, shape, chosen_at) VALUES ($1, 'team', NULL, $2)",
    )
    .bind(ServerProfileId::new().0)
    .bind(Timestamp::now().0)
    .execute(pool)
    .await
    .map(|_| ())
    .map_err(store_failed)
}

fn store_failed(_: sqlx::Error) -> ServerError {
    ServerError::start_failed("ordin-journal", "JRNL_DATASTORE_UNAVAILABLE")
}
