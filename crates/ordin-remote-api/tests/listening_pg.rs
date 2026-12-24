//! The `listening` suite on PostgreSQL (RemoteApi.md RAPI-PG-5): the same test bodies as `tests/listening.rs`,
//! with the server's datastore an empty `postgres:18.6` database (`support::engine`).

#[path = "listening.rs"]
mod suite;
