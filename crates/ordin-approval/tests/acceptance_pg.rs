//! The `acceptance` suite on PostgreSQL (ApprovalService.md AS-PG-4): the same test bodies as
//! `tests/acceptance.rs`, with the store an empty `postgres:18.6` database (`support::engine`).

// spec: ordin-desktop/components/ApprovalService#AS-PG-4
#[path = "acceptance.rs"]
mod suite;
