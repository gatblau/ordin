//! The refusals of the Team Knowledge Server (TeamKnowledgeServer.md *Error Table*; prefix `TKN_`).

use ordin_team_server::TeamServerError;
use ordin_types::CodedError;

/// Every code the registry gives this crate.
pub const ALL_CODES: &[&str] = &[
    "TKN_SOURCES_TOO_MANY",
    "TKN_SOURCE_INVALID",
    "TKN_SOURCE_NEEDS_PER_PERSON",
    "TKN_SOURCE_UNKNOWN",
    "TKN_SOURCE_UNREACHABLE",
];

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum TeamKnowledgeError {
    #[error("{0}")]
    Own(&'static str),
    /// The Team Server's own refusal: membership, role, a function switched off, or the store.
    #[error(transparent)]
    Team(#[from] TeamServerError),
}

impl CodedError for TeamKnowledgeError {
    fn code(&self) -> &'static str {
        match self {
            TeamKnowledgeError::Own(code) => code,
            TeamKnowledgeError::Team(e) => e.code(),
        }
    }
    fn retryable(&self) -> bool {
        match self {
            TeamKnowledgeError::Own(code) => *code == "TKN_SOURCE_UNREACHABLE",
            TeamKnowledgeError::Team(e) => e.retryable(),
        }
    }
}

impl From<sqlx::Error> for TeamKnowledgeError {
    fn from(error: sqlx::Error) -> Self {
        TeamKnowledgeError::Team(error.into())
    }
}

/// Why a source could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Failure {
    /// The source refused the server, or is not there.
    Refused,
    /// It did not answer, or not in a way that can be read.
    Unreachable,
}
