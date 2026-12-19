//! A SQLite storage on a temporary file for the crate's own unit tests, migrated to the current
//! schema. The file and its WAL companions are removed when the returned guard is dropped.

use std::str::FromStr;
use std::time::Duration;

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::AssertSqlSafe;

use super::{SqlDialect, SqlPool, SqlStorage};

/// Removes the SQLite test file and its WAL companions on drop.
pub(crate) struct TempDb(std::path::PathBuf);

impl Drop for TempDb {
    fn drop(&mut self) {
        for suffix in ["", "-wal", "-shm"] {
            let mut p = self.0.clone().into_os_string();
            p.push(suffix);
            let _ = std::fs::remove_file(p);
        }
    }
}

/// A migrated SQLite storage with vectors of `embed_dim`, and the guard that removes its file.
pub(crate) async fn sqlite_storage(embed_dim: u32) -> (SqlStorage, TempDb) {
    let path = std::env::temp_dir().join(format!(
        "memory-unit-{}.db",
        uuid::Uuid::now_v7().simple()
    ));
    let opts = SqliteConnectOptions::from_str(&format!("sqlite://{}", path.display()))
        .expect("sqlite url")
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_secs(10))
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(opts)
        .await
        .expect("open the sqlite file");
    for (step, sql) in SqlStorage::migrations(SqlDialect::Sqlite) {
        sqlx::raw_sql(AssertSqlSafe(*sql))
            .execute(&pool)
            .await
            .unwrap_or_else(|e| panic!("migration step {step}: {e}"));
    }
    (
        SqlStorage::new(SqlPool::Sqlite(pool), embed_dim),
        TempDb(path),
    )
}
