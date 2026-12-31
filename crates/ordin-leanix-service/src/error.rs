//! `LeanixServiceError` and the tool texts (LeanixService.md *Error Table*).

use ordin_leanix::LeanixError;
use ordin_mcp_front::ToolFailure;
use ordin_types::CodedError;

pub mod code {
    pub const PROGRAM_UNSUPPORTED: &str = "LXS_PROGRAM_UNSUPPORTED";
    pub const NOT_GRANTED: &str = "LXS_NOT_GRANTED";
    pub const ARGS_INVALID: &str = "LXS_ARGS_INVALID";
    pub const CHANGE_INVALID: &str = "LXS_CHANGE_INVALID";
    pub const LIFECYCLE_INVALID: &str = "LXS_LIFECYCLE_INVALID";
    pub const CHANGE_EMPTY: &str = "LXS_CHANGE_EMPTY";
    pub const TARGET_NOT_FOUND: &str = "LXS_TARGET_NOT_FOUND";
    pub const CHECK_REFUSED: &str = "LXS_CHECK_REFUSED";
    pub const CURRENT_UNREADABLE: &str = "LXS_CURRENT_UNREADABLE";
    pub const STATE_PATH_NOT_FOUND: &str = "LXS_STATE_PATH_NOT_FOUND";
    pub const RESULT_TOO_LARGE: &str = "LXS_RESULT_TOO_LARGE";
    pub const APPROVAL_UNAVAILABLE: &str = "LXS_APPROVAL_UNAVAILABLE";
    pub const STORE_UNAVAILABLE: &str = "LXS_STORE_UNAVAILABLE";
    pub const CHANGE_NOT_FOUND: &str = "LXS_CHANGE_NOT_FOUND";
    pub const CHANGE_NOT_RETRYABLE: &str = "LXS_CHANGE_NOT_RETRYABLE";
}

/// Every code this crate owns.
pub const ALL_CODES: &[&str] = &[
    code::PROGRAM_UNSUPPORTED,
    code::NOT_GRANTED,
    code::ARGS_INVALID,
    code::CHANGE_INVALID,
    code::LIFECYCLE_INVALID,
    code::CHANGE_EMPTY,
    code::TARGET_NOT_FOUND,
    code::CHECK_REFUSED,
    code::CURRENT_UNREADABLE,
    code::STATE_PATH_NOT_FOUND,
    code::RESULT_TOO_LARGE,
    code::APPROVAL_UNAVAILABLE,
    code::STORE_UNAVAILABLE,
    code::CHANGE_NOT_FOUND,
    code::CHANGE_NOT_RETRYABLE,
];

/// A failure of a Service API method. `Display` writes the code only.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LeanixServiceError {
    #[error("{code}")]
    Refused { code: &'static str },
    #[error("{code}")]
    Unavailable { code: &'static str },
    #[error("{code}")]
    Internal { code: &'static str },
}

impl LeanixServiceError {
    pub(crate) fn refused(code: &'static str) -> Self {
        LeanixServiceError::Refused { code }
    }
    /// An adapter error passed through unchanged (`LEANIX_*`).
    pub(crate) fn from_adapter(e: &LeanixError) -> Self {
        if e.retryable {
            LeanixServiceError::Unavailable { code: e.code }
        } else {
            LeanixServiceError::Refused { code: e.code }
        }
    }
}

impl CodedError for LeanixServiceError {
    fn code(&self) -> &'static str {
        match self {
            LeanixServiceError::Refused { code }
            | LeanixServiceError::Unavailable { code }
            | LeanixServiceError::Internal { code } => code,
        }
    }
    fn retryable(&self) -> bool {
        matches!(self, LeanixServiceError::Unavailable { .. })
    }
}

/// The en-GB tool text of a code. The localised catalogue sentences arrive with EH-LX-1 (plan
/// Phase 5); these are the texts the Error Table and §3 give the model.
pub(crate) fn sentence(code: &str) -> &'static str {
    match code {
        code::NOT_GRANTED => "This agent isn't allowed to use LeanIX in this workspace; ask the person to allow it.",
        code::CHANGE_INVALID => "Only one lifecycle change can be asked at a time, each value at most 16 KiB, and at most 20 links.",
        code::LIFECYCLE_INVALID => "A lifecycle can name each phase once.",
        code::CHANGE_EMPTY => "Name at least one change.",
        code::TARGET_NOT_FOUND => "A Fact Sheet to link to can't be found in LeanIX.",
        code::CURRENT_UNREADABLE => "The Fact Sheet couldn't be read from LeanIX, so nothing was asked; try again.",
        code::STATE_PATH_NOT_FOUND => "That setting isn't in the report being copied.",
        code::RESULT_TOO_LARGE => "The answer is too large; ask for fewer fields or a smaller page.",
        code::APPROVAL_UNAVAILABLE => "The approval card couldn't be opened; try again.",
        code::STORE_UNAVAILABLE => "Ordin couldn't keep the change; try again.",
        code::CHANGE_NOT_FOUND => "There is no LeanIX change with that id in this workspace.",
        code::CHANGE_NOT_RETRYABLE => "Only a refused change or one that wasn't sent can be tried again.",
        "LEANIX_NOT_CONNECTED" => "No LeanIX workspace is connected; ask the person to connect one in Settings › LeanIX.",
        "LEANIX_SIGN_IN_NEEDED" => "LeanIX needs the person to sign in again; ask them to press Sign in again in Settings › LeanIX.",
        "LEANIX_ACCESS_DENIED" => "LeanIX doesn't let this account do that.",
        "LEANIX_NOT_FOUND" => "LeanIX has nothing with that id.",
        "LEANIX_THROTTLED" => "LeanIX is busy; try again in a minute.",
        "LEANIX_UNAVAILABLE" => "LeanIX can't be reached right now; try again.",
        "LEANIX_TOO_LARGE" => "LeanIX's answer is too large; ask for less.",
        "LEANIX_RESPONSE_INVALID" => "LeanIX gave an answer Ordin couldn't read.",
        "LEANIX_ARGUMENT_INVALID" => "LeanIX can't take that request as given; check the names, ids and values.",
        "LEANIX_REQUEST_REFUSED" => "LeanIX refused the request.",
        _ => "LeanIX couldn't do that.",
    }
}

pub(crate) fn failure(code: &'static str, retryable: bool) -> ToolFailure {
    ToolFailure {
        code: code.to_owned(),
        message: sentence(code).to_owned(),
        retryable,
    }
}

pub(crate) fn refused(code: &'static str) -> ToolFailure {
    failure(code, false)
}

/// §3 step 3: an adapter error as the tool's failure; LeanIX's own text for a GraphQL refusal.
pub(crate) fn adapter_failure(e: &LeanixError) -> ToolFailure {
    let message = match (&e.detail, e.code) {
        (Some(detail), "LEANIX_GRAPHQL_ERROR") => format!("LeanIX refused the request: {detail}"),
        _ => sentence(e.code).to_owned(),
    };
    ToolFailure {
        code: e.code.to_owned(),
        message: cut_chars(&message, 300),
        retryable: e.retryable,
    }
}

pub(crate) fn service_failure(e: &LeanixServiceError) -> ToolFailure {
    failure(e.code(), e.retryable())
}

pub(crate) fn cut_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(max - 1).collect();
    out.push('…');
    out
}
