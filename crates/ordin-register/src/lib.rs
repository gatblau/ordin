//! The Register Service (RegisterService.md): the person's local architecture register, kept in the
//! desktop's SQLite datastore and usable with no server (ADR-150 items 1 to 5).
//!
//! One module owns the `register_*` tables and every write to them, so draft-state transitions are
//! checked in one place (`store::transition`). Filters are parsed into typed values before any SQL is
//! built, and every value is bound as a parameter. The crate owns the error prefix `RGS_`.
#![forbid(unsafe_code)]

mod connector;
mod error;
mod model;
mod provider;
mod query;
mod reports;
mod service;
mod store;
mod validate;

use std::sync::Arc;

pub use error::{RegisterError, ALL_CODES};
pub use model::*;
pub use service::{Clock, RegisterService};

impl RegisterService {
    /// Server `register`, tool `register`.
    pub fn tool_provider(&self) -> Arc<dyn ordin_mcp_front::ToolProvider> {
        Arc::new(provider::RegisterTool {
            service: self.clone(),
        })
    }
}
