//! The `commands` suite on PostgreSQL (RemoteApi.md RAPI-PG-5): the same test bodies as `tests/commands.rs`,
//! with the server's datastore an empty `postgres:18.6` database (`support::engine`).

// spec: ordin-desktop/components/RemoteApi#RAPI-PG-5
#[path = "commands.rs"]
mod suite;
