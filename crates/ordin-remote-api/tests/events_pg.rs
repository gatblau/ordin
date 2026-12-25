//! The `events` suite on PostgreSQL (RemoteApi.md RAPI-PG-5): the same test bodies as `tests/events.rs`,
//! with the server's datastore an empty `postgres:18.6` database (`support::engine`).

#[path = "events.rs"]
mod suite;
