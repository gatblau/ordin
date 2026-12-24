//! The `pairing` suite on PostgreSQL (RemoteApi.md RAPI-PG-5): the same test bodies as `tests/pairing.rs`,
//! with the server's datastore an empty `postgres:18.6` database (`support::engine`).

#[path = "pairing.rs"]
mod suite;
