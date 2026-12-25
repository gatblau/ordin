//! The Register Runtime's one error type and the codes it owns (RegisterRuntime.md *Error Table*;
//! prefix `RRT_`).

use ordin_team_server::{PolicyRefusal, TeamServerError};
use ordin_types::domain::register::RegisterRefusal;
use ordin_types::{CodedError, RegisterItemId, TeamItemId};

/// Every code the registry gives this crate.
pub const ALL_CODES: &[&str] = &[
    "RRT_INVALID",
    "RRT_NOT_FOUND",
    "RRT_RELATION_END_MISSING",
    "RRT_STALE_BASE",
];

pub(crate) const INPUT_INVALID: &str = "SVC_INPUT_INVALID";

/// A refusal: the code and the fields its Error Table row adds to the body. The Team Server's codes and
/// the register's own rules (`RGS_REPORT_PARAM`, the filter codes) pass through.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{code}")]
pub struct RegisterRuntimeError {
    pub code: &'static str,
    pub retryable: bool,
    /// `RRT_STALE_BASE`: the items whose base is not the shared one.
    pub conflicts: Vec<RegisterItemId>,
    /// `RRT_INVALID` and `RRT_RELATION_END_MISSING`: each refused item and the rule it breaks.
    pub items: Vec<(RegisterItemId, &'static str)>,
}

impl RegisterRuntimeError {
    pub(crate) fn of(code: &'static str) -> RegisterRuntimeError {
        RegisterRuntimeError {
            code,
            retryable: code == "TSRV_STORE",
            conflicts: Vec::new(),
            items: Vec::new(),
        }
    }
}

impl CodedError for RegisterRuntimeError {
    fn code(&self) -> &'static str {
        self.code
    }
    fn retryable(&self) -> bool {
        self.retryable
    }
}

impl From<TeamServerError> for RegisterRuntimeError {
    fn from(error: TeamServerError) -> Self {
        RegisterRuntimeError {
            code: error.code,
            retryable: error.retryable,
            conflicts: error.items.iter().map(|id| RegisterItemId(id.0)).collect(),
            items: error
                .reasons
                .0
                .iter()
                .map(|(id, reason)| (RegisterItemId(id.0), *reason))
                .collect(),
        }
    }
}

impl From<RegisterRefusal> for RegisterRuntimeError {
    fn from(refusal: RegisterRefusal) -> Self {
        match refusal {
            RegisterRefusal::NotFound => RegisterRuntimeError::of("RRT_NOT_FOUND"),
            other => RegisterRuntimeError::of(other.code()),
        }
    }
}

impl From<sqlx::Error> for RegisterRuntimeError {
    fn from(error: sqlx::Error) -> Self {
        store_failed(&error);
        RegisterRuntimeError::of("TSRV_STORE")
    }
}

impl From<serde_json::Error> for RegisterRuntimeError {
    fn from(_: serde_json::Error) -> Self {
        // A stored body this build cannot read; its text is never logged.
        tracing::warn!(target: "ordin::register_runtime", kind = "body", "register_runtime.store_failed");
        RegisterRuntimeError::of("TSRV_STORE")
    }
}

/// Logs the database's own error class, never the statement or its values.
fn store_failed(error: &sqlx::Error) {
    let kind = error
        .as_database_error()
        .and_then(|e| e.code().map(|c| c.into_owned()))
        .unwrap_or_default();
    tracing::warn!(target: "ordin::register_runtime", kind, "register_runtime.store_failed");
}

/// A database failure inside the apply transaction.
pub(crate) fn store(error: sqlx::Error) -> PolicyRefusal {
    store_failed(&error);
    PolicyRefusal::of("TSRV_STORE", Vec::new())
}

/// A refusal of the whole change set that gives a reason per item.
pub(crate) fn refused(
    code: &'static str,
    reasons: Vec<(RegisterItemId, &'static str)>,
) -> PolicyRefusal {
    PolicyRefusal {
        code,
        items: Vec::new(),
        reasons: reasons
            .into_iter()
            .map(|(id, reason)| (TeamItemId(id.0), reason))
            .collect(),
    }
}
