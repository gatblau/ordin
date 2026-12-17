//! The Authoring Service's agent builder (AuthoringService.md, amendment 2026-12-14, ADR-142):
//! interviews that write role and duty descriptions from the person's answers, the `authoring`
//! tool server that serves them (§H), and the fixed-code part writer (§W).

mod error;
mod interview;
mod profile;
mod render;
mod rules;
mod runs;
mod secrets;
mod tools;
mod types;
mod writer;

#[cfg(test)]
mod tests;

pub use error::{AuthoringError, ALL_CODES};
pub use interview::{
    DescriptionSummary, Interviews, Recorded, ResultsFolders, ITEM_TEXT_MAX, TITLE_MAX,
};
pub use render::render;
pub use rules::{CheckEntry, CriterionEntry, PlannedPart, StoredVerdict};
pub use runs::{
    ingest_check_failures, AddedAgent, BuilderRunSummary, BuilderRunView, BuilderRuns,
    BuilderRunsDeps, CheckFailure, Declined, Element, LocalAgents, PartChecks, ProposalEntry,
    Redraft, Removed, RemovedReason, ReviewPackage, StartingVocabulary, SubmittedPart,
    SubmittedVerdict, AGENT, COLD_REVIEW_ROUNDS, DESCRIPTION, REPORT_FILE,
};
pub use secrets::{remove_secrets, SECRET_REMOVED};
pub use tools::{
    AuthoringToolProvider, INTERVIEW_TOOLS, MAX_ARGUMENT_CHARS, PROVIDER_ID, REVIEWER_TOOLS,
    RUN_TOOLS, SERVER,
};
pub use types::*;
pub use writer::{PartWriter, WrittenParts};

use ordin_journal::ModuleMigrations;

/// The module name of this crate's migrations.
pub const MODULE_NAME: &str = "authoring";

/// `ModuleMigrations { module: "authoring", sqlite: [v1], postgres: [] }`: desktop and personal
/// server only; the program registers it with the Journal.
// spec: ordin-desktop/components/AuthoringService#AB-1
pub fn migrations() -> ModuleMigrations {
    ModuleMigrations {
        module: MODULE_NAME,
        sqlite: &[(1, "agent builder tables", include_str!("sql/sqlite_v1.sql"))],
        postgres: &[],
    }
}
