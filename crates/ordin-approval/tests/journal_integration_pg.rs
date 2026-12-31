//! The `journal_integration` suite on PostgreSQL (ApprovalService.md AS-PG-4): the same test bodies as
//! `tests/journal_integration.rs`, with the store an empty `postgres:18.6` database (`support::engine`).

#[path = "journal_integration.rs"]
mod suite;
