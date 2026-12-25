//! The `logging` suite on PostgreSQL (ApprovalService.md AS-PG-4): the same test bodies as
//! `tests/logging.rs`, with the store an empty `postgres:18.6` database (`support::engine`).

#[path = "logging.rs"]
mod suite;
