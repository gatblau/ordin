//! The `error_table` suite on PostgreSQL (ApprovalService.md AS-PG-4): the same test bodies as
//! `tests/error_table.rs`, with the store an empty `postgres:18.6` database (`support::engine`).

#[path = "error_table.rs"]
mod suite;
