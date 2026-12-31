//! The Register Service (RegisterService.md): the person's local architecture registers, kept in the
//! desktop's SQLite datastore and usable with no server (ADR-151 items 1 to 5).
//!
//! One module owns the `register_*` tables and every write to them, so draft-state transitions are
//! checked in one place (`store::transition`). Filters are parsed into typed values before any SQL is
//! built, and every value is bound as a parameter. The crate owns the error prefix `RGS_`.
#![forbid(unsafe_code)]
// The register tool's futures nest deeper than the default 128 levels on Rust 1.98.
#![recursion_limit = "256"]

mod bulk;
mod connector;
mod connector_import;
mod copy;
mod error;
mod file;
mod folder;
mod folder_items;
mod folder_publish;
mod folder_reads;
mod folder_sync;
mod model;
mod parts;
mod planning;
mod provider;
mod query;
mod registers;
mod reports;
mod service;
mod shared;
mod store;
mod tool_text;

use std::sync::Arc;

pub use error::{RegisterError, ALL_CODES};
pub use folder::{
    FolderFile, FolderHolds, FolderLook, FolderTip, FolderVersion, NewCommit, PushAsked,
    SharedFolderError, SharedFolders,
};
pub use model::*;
pub use registers::{FirstRegisterName, Need, Register};
pub use service::{Clock, RegisterService};

impl RegisterService {
    /// Server `register`, tool `register`.
    pub fn tool_provider(&self) -> Arc<dyn ordin_mcp_front::ToolProvider> {
        Arc::new(provider::RegisterTool {
            service: self.clone(),
        })
    }
}
