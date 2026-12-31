//! ordin's typed client for one LeanIX workspace, reached with the pass of the person's own sign-in
//! in the LeanIX sign-in window (LeanixAdapter.md; ADR-148, ADR-149, ADR-150).
//!
//! It checks the page address, opens the sign-in window through [`SignInWindow`], holds the pass and
//! the renewal pass in memory, renews the pass by LeanIX's own renewal request and writes both back
//! into the window's page storage. It reads the data model and Fact Sheets, sends Fact Sheet changes
//! as check-only runs or applies them, and reads and creates bookmarks. It keeps no tables, offers no
//! tools and asks no approval; the LeanIX Service owns those.
#![forbid(unsafe_code)]

mod adapter;
mod address;
mod bulk;
mod error;
mod graphql;
mod http;
mod jwt;
mod rest;
#[cfg(feature = "test-support")]
mod test_support;
mod types;
mod window;

pub use adapter::{LeanixAdapter, LeanixAdapterDeps};
pub use address::{LeanixAddress, LeanixSite};
pub use error::{LeanixError, WriteError, ALL_CODES};
#[cfg(feature = "test-support")]
pub use test_support::FakeSignInWindow;
pub use types::{
    BookmarkId, BookmarkSummary, BookmarkType, BulkEnd, BulkFactSheet, BulkPage, BulkPhase,
    BulkRead, BulkRelation, BulkRelationList, CheckedChange, FactSheet, FactSheetId, FactSheetList,
    FactSheetPage, FactSheetRead, FactSheetRef, GraphqlName, LeanixWorkspace, Lifecycle,
    LifecyclePhase, Patch, PatchOp, PhaseName,
};
pub use window::{CapturedPasses, SignInWindow, WindowError};

/// When a LeanIX pass ends, in seconds since the epoch; `None` when it can't be read.
pub fn pass_ends_at(pass: &str) -> Option<i64> {
    jwt::exp_of(pass)
}

/// Whether `name` has the form of a LeanIX workspace name.
pub fn is_workspace_name(name: &str) -> bool {
    address::workspace_ok(name)
}

use std::time::Duration;

/// `SIGN_IN_TIMEOUT`: how long the person has to sign in in the shown window.
pub const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// `RENEW_TIMEOUT`: the renewal request, `read_stored` and `store_passes` each wait at most this long.
pub const RENEW_TIMEOUT: Duration = Duration::from_secs(30);
/// `RENEW_MARGIN`: a pass whose `exp` is within it is renewed before the call (SA-LX-2).
pub const RENEW_MARGIN_S: i64 = 300;
/// `REQUEST_TIMEOUT` per attempt and the connect timeout.
pub(crate) const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
pub(crate) const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// `MAX_RESPONSE_BYTES`, counted while reading the body.
pub(crate) const MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024;
/// `READ_ATTEMPTS`: the first attempt plus two retries.
pub(crate) const READ_ATTEMPTS: u32 = 3;
/// `RETRY_AFTER_CAP`: a `Retry-After` above it is not waited for.
pub(crate) const RETRY_AFTER_CAP_S: u64 = 30;
/// `PASS_BYTES`, for the pass and for the renewal pass.
pub(crate) const PASS_BYTES: usize = 16 * 1024;
/// `MAX_PATCHES` per write.
pub(crate) const MAX_PATCHES: usize = 50;
/// `MAX_PATCH_VALUE_BYTES` of JSON text per patch.
pub(crate) const MAX_PATCH_VALUE_BYTES: usize = 16 * 1024;
/// `MAX_FIELDS` and the relation limit per Fact Sheet read.
pub(crate) const MAX_FIELDS: usize = 30;
pub(crate) const MAX_RELATIONS: usize = 10;
/// The limits of a read of a whole type (LXA-BR-1, LXA-BR-2).
pub(crate) const MAX_BULK_PAGE: u32 = 500;
pub(crate) const MAX_BULK_IDS: usize = 500;
pub(crate) const MAX_BULK_RELATIONS: usize = 12;
pub(crate) const MAX_BULK_RELATION_FIELDS: usize = 5;
pub(crate) const MAX_BULK_LIST: u32 = 10_000;
/// The largest bookmark body `create_bookmark` sends.
pub(crate) const MAX_BOOKMARK_BYTES: usize = 4 * 1024 * 1024;
/// GraphQL and LeanIX messages are cut to this many characters.
pub(crate) const DETAIL_CHARS: usize = 300;
