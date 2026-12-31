//! `LeanixError` and `WriteError` (LeanixAdapter.md *Public Interface*, *Error Table*).

use ordin_types::{CodedError, RepairAction};

/// The error codes this crate owns: the rows of the Error Table.
pub mod code {
    pub const NOT_CONNECTED: &str = "LEANIX_NOT_CONNECTED";
    pub const SIGN_IN_NEEDED: &str = "LEANIX_SIGN_IN_NEEDED";
    pub const ADDRESS_INVALID: &str = "LEANIX_ADDRESS_INVALID";
    pub const SIGN_IN_CANCELLED: &str = "LEANIX_SIGN_IN_CANCELLED";
    pub const SIGN_IN_FAILED: &str = "LEANIX_SIGN_IN_FAILED";
    pub const WINDOW_UNAVAILABLE: &str = "LEANIX_WINDOW_UNAVAILABLE";
    pub const ALREADY_CONNECTED: &str = "LEANIX_ALREADY_CONNECTED";
    pub const ACCESS_DENIED: &str = "LEANIX_ACCESS_DENIED";
    pub const NOT_FOUND: &str = "LEANIX_NOT_FOUND";
    pub const THROTTLED: &str = "LEANIX_THROTTLED";
    pub const UNAVAILABLE: &str = "LEANIX_UNAVAILABLE";
    pub const REQUEST_REFUSED: &str = "LEANIX_REQUEST_REFUSED";
    pub const GRAPHQL_ERROR: &str = "LEANIX_GRAPHQL_ERROR";
    pub const TOO_LARGE: &str = "LEANIX_TOO_LARGE";
    pub const RESPONSE_INVALID: &str = "LEANIX_RESPONSE_INVALID";
    pub const ARGUMENT_INVALID: &str = "LEANIX_ARGUMENT_INVALID";
    pub const UNKNOWN_OUTCOME: &str = "LEANIX_UNKNOWN_OUTCOME";
}

/// Every code of the Error Table.
pub const ALL_CODES: &[&str] = &[
    code::NOT_CONNECTED,
    code::SIGN_IN_NEEDED,
    code::ADDRESS_INVALID,
    code::SIGN_IN_CANCELLED,
    code::SIGN_IN_FAILED,
    code::WINDOW_UNAVAILABLE,
    code::ALREADY_CONNECTED,
    code::ACCESS_DENIED,
    code::NOT_FOUND,
    code::THROTTLED,
    code::UNAVAILABLE,
    code::REQUEST_REFUSED,
    code::GRAPHQL_ERROR,
    code::TOO_LARGE,
    code::RESPONSE_INVALID,
    code::ARGUMENT_INVALID,
    code::UNKNOWN_OUTCOME,
];

/// The Error Table's *Retryable* column.
const RETRYABLE: &[&str] = &[code::WINDOW_UNAVAILABLE, code::THROTTLED, code::UNAVAILABLE];

/// A failure. `Display` writes the code only; `detail` holds LeanIX's own message, never a pass.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{code}")]
pub struct LeanixError {
    pub code: &'static str,
    /// LeanIX's own message for LEANIX_GRAPHQL_ERROR and LEANIX_NOT_FOUND from GraphQL, ≤ 300 chars.
    pub detail: Option<String>,
    pub retryable: bool,
}

impl LeanixError {
    pub(crate) fn of(code: &'static str) -> Self {
        LeanixError {
            code,
            detail: None,
            retryable: RETRYABLE.contains(&code),
        }
    }

    pub(crate) fn with_detail(code: &'static str, detail: Option<String>) -> Self {
        LeanixError {
            detail,
            ..LeanixError::of(code)
        }
    }
}

pub(crate) fn fail<T>(code: &'static str) -> Result<T, LeanixError> {
    Err(LeanixError::of(code))
}

impl CodedError for LeanixError {
    fn code(&self) -> &'static str {
        self.code
    }
    fn retryable(&self) -> bool {
        self.retryable
    }
    fn repair(&self) -> Option<RepairAction> {
        if self.code == code::SIGN_IN_NEEDED {
            Some(RepairAction::SignInAgain)
        } else if self.retryable {
            Some(RepairAction::TryAgain)
        } else {
            None
        }
    }
}

/// The outcome of a failed applying write.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WriteError {
    /// LeanIX answered and applied nothing.
    #[error("{0}")]
    Refused(LeanixError),
    /// Nothing left this computer; the person may try again.
    #[error("{0}")]
    NotSent(LeanixError),
    /// The request may have been applied; never resent.
    #[error("LEANIX_UNKNOWN_OUTCOME")]
    UnknownOutcome,
}

impl WriteError {
    /// A failure found before anything was sent: retryable ones may be tried again (`NotSent`),
    /// permanent ones are refusals.
    pub(crate) fn before_sending(e: LeanixError) -> Self {
        if e.retryable {
            WriteError::NotSent(e)
        } else {
            WriteError::Refused(e)
        }
    }
}

impl CodedError for WriteError {
    fn code(&self) -> &'static str {
        match self {
            WriteError::Refused(e) | WriteError::NotSent(e) => e.code,
            WriteError::UnknownOutcome => code::UNKNOWN_OUTCOME,
        }
    }
    fn retryable(&self) -> bool {
        matches!(self, WriteError::NotSent(e) if e.retryable)
    }
}

/// LeanIX's text cut to 300 characters.
pub(crate) fn cut(message: &str) -> String {
    message.chars().take(crate::DETAIL_CHARS).collect()
}
