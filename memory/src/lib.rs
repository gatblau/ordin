//! `memory` — the agentic memory library ordin embeds.
//!
//! A library only: it opens no network listener, ships no binary and carries no SurrealDB. The host
//! builds the component stack with [`embedded::build`] over its own storage, providers and caller
//! authenticator.
//!
//! Cargo features: `sql` — the SQLite and PostgreSQL storage (`store::sql`), the only storage;
//! `embedded` — the in-process constructor (`embedded::build`). Both are on by default.

pub mod api;
pub mod auth;
pub mod config;
#[cfg(feature = "embedded")]
pub mod embedded;
pub mod error;
pub mod maintenance;
pub mod obs;
pub mod providers;
pub mod queue;
pub mod retrieval;
pub mod service;
pub mod store;
pub mod text;
pub mod triple;
pub mod types;
pub mod write_pipeline;
