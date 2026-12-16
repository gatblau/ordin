//! The service's typed errors and their registry codes (ErrorHandling.md EH-AB-1).

use crate::types::{DescriptionId, SectionKey};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum AuthoringError {
    #[error("AUTHR_DESCRIPTION_EXISTS")]
    DescriptionExists { existing: DescriptionId },
    #[error("AUTHR_DESCRIPTION_NOT_FOUND")]
    DescriptionNotFound,
    #[error("AUTHR_NOT_CONFIRMED_BY_PERSON")]
    NotConfirmedByPerson { section: SectionKey },
    #[error("AUTHR_DESCRIPTION_TOO_LARGE")]
    DescriptionTooLarge { limit: u32 },
    #[error("AUTHR_UNKNOWN_CRITERION")]
    UnknownCriterion { criterion: String },
    #[error("AUTHR_RUN_NOT_SETTLED")]
    RunNotSettled { status: String },
    #[error("AUTHR_TOOL_NOT_OFFERED")]
    ToolNotOffered,
    /// A field outside its stated shape (an existing code of this service).
    #[error("AUTHR_FIELDS_INVALID")]
    FieldsInvalid { field: &'static str },
    /// The same code, naming what was refused and why, so the builder can correct it (AB-PF-2).
    // spec: ordin-desktop/components/AuthoringService#AB-PF-2
    #[error("AUTHR_FIELDS_INVALID")]
    FieldsInvalidAt { at: String, reason: String },
    /// The datastore failed (an existing code of this service).
    #[error("AUTHR_STORE_FAILED")]
    StoreFailed,
    /// §W: the target format cannot be written (an existing code of this service).
    #[error("AUTHR_FORMAT_NOT_WRITABLE")]
    FormatNotWritable,
    /// AB-20: a source in no layout the format plug-ins read (an existing code of this service).
    #[error("AUTHR_FORMAT_NOT_RECOGNISED")]
    FormatNotRecognised,
}

impl AuthoringError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::DescriptionExists { .. } => "AUTHR_DESCRIPTION_EXISTS",
            Self::DescriptionNotFound => "AUTHR_DESCRIPTION_NOT_FOUND",
            Self::NotConfirmedByPerson { .. } => "AUTHR_NOT_CONFIRMED_BY_PERSON",
            Self::DescriptionTooLarge { .. } => "AUTHR_DESCRIPTION_TOO_LARGE",
            Self::UnknownCriterion { .. } => "AUTHR_UNKNOWN_CRITERION",
            Self::RunNotSettled { .. } => "AUTHR_RUN_NOT_SETTLED",
            Self::ToolNotOffered => "AUTHR_TOOL_NOT_OFFERED",
            Self::FieldsInvalid { .. } | Self::FieldsInvalidAt { .. } => "AUTHR_FIELDS_INVALID",
            Self::StoreFailed => "AUTHR_STORE_FAILED",
            Self::FormatNotWritable => "AUTHR_FORMAT_NOT_WRITABLE",
            Self::FormatNotRecognised => "AUTHR_FORMAT_NOT_RECOGNISED",
        }
    }

    pub fn retryable(&self) -> bool {
        matches!(self, Self::StoreFailed)
    }
}

impl From<sqlx::Error> for AuthoringError {
    fn from(error: sqlx::Error) -> Self {
        // The statement is logged, never the values bound to it (no answer text is logged).
        tracing::error!(component = "authoring", error = %error, "authoring.store_failed");
        AuthoringError::StoreFailed
    }
}

/// Every code this module returns (ErrorHandling.md *Internal Logic* 11).
pub const ALL_CODES: &[&str] = &[
    "AUTHR_DESCRIPTION_EXISTS",
    "AUTHR_DESCRIPTION_NOT_FOUND",
    "AUTHR_NOT_CONFIRMED_BY_PERSON",
    "AUTHR_DESCRIPTION_TOO_LARGE",
    "AUTHR_UNKNOWN_CRITERION",
    "AUTHR_RUN_NOT_SETTLED",
    "AUTHR_TOOL_NOT_OFFERED",
    "AUTHR_FIELDS_INVALID",
    "AUTHR_STORE_FAILED",
    "AUTHR_FORMAT_NOT_WRITABLE",
    "AUTHR_TOOL_FILE_CONTENT",
    "AUTHR_FORMAT_NOT_RECOGNISED",
];

#[cfg(test)]
mod tests {
    use super::ALL_CODES;

    // spec: ordin-desktop/cross-cutting/ErrorHandling#EH-AB-1
    #[test]
    fn every_code_is_registered_to_this_crate() {
        for code in ALL_CODES {
            let entry = ordin_types::error_registry::lookup(code).expect(code);
            assert_eq!(entry.owner_crate, "ordin-authoring", "{code}");
        }
    }
}
