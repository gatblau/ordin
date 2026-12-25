//! The Team Server's one error type and the codes it owns (TeamServer.md *Error Table*; prefix `TSRV_`).

use ordin_types::domain::register::TeamRevision;
use ordin_types::{CodedError, TeamItemId};

/// Every code the registry gives this crate.
pub const ALL_CODES: &[&str] = &[
    "TSRV_CHANGE_SET_TOO_LARGE",
    "TSRV_DATABASE_NOT_SET",
    "TSRV_FILE_HASH",
    "TSRV_FILE_MISSING",
    "TSRV_FILE_TOO_LARGE",
    "TSRV_FUNCTION_OFF",
    "TSRV_INVITATION_LAPSED",
    "TSRV_LAST_OWNER",
    "TSRV_NOT_A_MEMBER",
    "TSRV_PULL_TOO_OLD",
    "TSRV_ROLE_REFUSED",
    "TSRV_STORE",
    "TSRV_WORKSPACE_MOVED",
];

/// A refusal: the code and the fields its Error Table row adds to the body.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{code}")]
pub struct TeamServerError {
    pub code: &'static str,
    pub retryable: bool,
    /// `TSRV_PULL_TOO_OLD`: the oldest revision still held.
    pub oldest: Option<TeamRevision>,
    /// `TSRV_WORKSPACE_MOVED`: where the workspace went.
    pub moved_to: Option<String>,
    /// `TSRV_FILE_MISSING`: the file not yet uploaded.
    pub sha256: Option<String>,
    /// A policy refusal's items.
    pub items: Vec<TeamItemId>,
    /// The reason for each refused item, when the policy names one.
    pub reasons: Box<ItemReasons>,
}

/// The reason a policy gives for each item it refused; boxed in the error to keep it small.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ItemReasons(pub Vec<(TeamItemId, &'static str)>);

impl TeamServerError {
    pub(crate) fn of(code: &'static str) -> TeamServerError {
        TeamServerError {
            code,
            retryable: code == "TSRV_STORE",
            oldest: None,
            moved_to: None,
            sha256: None,
            items: Vec::new(),
            reasons: Box::default(),
        }
    }

    pub(crate) fn store() -> TeamServerError {
        TeamServerError::of("TSRV_STORE")
    }
}

impl CodedError for TeamServerError {
    fn code(&self) -> &'static str {
        self.code
    }
    fn retryable(&self) -> bool {
        self.retryable
    }
}

impl From<sqlx::Error> for TeamServerError {
    fn from(error: sqlx::Error) -> Self {
        // Never the statement or its values (Security: content is never logged).
        tracing::warn!(target: "ordin::team_server", kind = %error.as_database_error().map(|e| e.code().unwrap_or_default().into_owned()).unwrap_or_default(), "team.store_failed");
        TeamServerError::store()
    }
}
