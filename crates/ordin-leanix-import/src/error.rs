//! `LeanixImportError` (LeanixImport.md *Public Interface*, *Error Table*).

use ordin_leanix::LeanixError;
use ordin_register::RegisterError;
use ordin_types::CodedError;

/// The error codes this crate owns: the `LXI_` rows of the Error Table.
// spec: ordin-desktop/cross-cutting/ErrorHandling#EH-CI-1
pub mod code {
    pub const NOTHING_CHOSEN: &str = "LXI_NOTHING_CHOSEN";
    pub const BUSY: &str = "LXI_BUSY";
    pub const TOO_LARGE: &str = "LXI_TOO_LARGE";
    pub const TIMED_OUT: &str = "LXI_TIMED_OUT";
    pub const STOPPED: &str = "LXI_STOPPED";
}

/// Every code this crate owns.
pub const ALL_CODES: &[&str] = &[
    code::NOTHING_CHOSEN,
    code::BUSY,
    code::TOO_LARGE,
    code::TIMED_OUT,
    code::STOPPED,
];

/// A failure. The codes of the LeanIX Adapter and of the Register Service pass through unchanged.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{code}")]
pub struct LeanixImportError {
    pub code: &'static str,
    pub detail: Option<String>,
    pub retryable: bool,
}

impl LeanixImportError {
    pub(crate) fn of(code: &'static str) -> LeanixImportError {
        LeanixImportError {
            code,
            detail: None,
            retryable: matches!(code, code::BUSY | code::TIMED_OUT),
        }
    }
}

impl CodedError for LeanixImportError {
    fn code(&self) -> &'static str {
        self.code
    }
    fn retryable(&self) -> bool {
        self.retryable
    }
}

impl From<LeanixError> for LeanixImportError {
    fn from(e: LeanixError) -> LeanixImportError {
        LeanixImportError {
            code: e.code,
            detail: e.detail,
            retryable: e.retryable,
        }
    }
}

impl From<RegisterError> for LeanixImportError {
    fn from(e: RegisterError) -> LeanixImportError {
        LeanixImportError {
            code: e.code(),
            detail: None,
            retryable: e.retryable(),
        }
    }
}
