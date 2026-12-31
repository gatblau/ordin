//! The agent builder's rows (ServiceApi.md SVC-AB-1, SVC-AB-2, SVC-AB-4; AuthoringService.md
//! *Public Interface (additions)* of 2026-12-14): the six `authoring.*` rows of descriptions and builder
//! runs, and `ordin.return_to_ordin`. Compiled only with the `authoring` switch, so a build without it
//! has none of these rows and generates none of these types.
//!
//! The views restate the Authoring Service's types (`ordin-authoring`); the program converts one into
//! the other through their serde form, so the field names and the snake_case spellings match it.

use ordin_types::time::Timestamp;
use ordin_types::WorkspaceId;
use serde::{Deserialize, Serialize};

use crate::api::{CommandInput, InputRejection};

/// A description's identifier, owned by the Authoring Service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(transparent)]
#[schemars(transparent)]
pub struct DescriptionId(pub uuid::Uuid);

/// A builder run's identifier, owned by the Authoring Service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(transparent)]
#[schemars(transparent)]
pub struct BuilderRunId(pub uuid::Uuid);

/// `authoring.descriptions` and `authoring.builder_runs`: the workspace whose list is read.
// spec: ordin-desktop/components/ServiceApi#SVC-AB-1
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(transparent)]
#[schemars(transparent)]
pub struct AuthoringWorkspace(pub WorkspaceId);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DescriptionKind {
    Role,
    Duty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DescriptionStatus {
    Interviewing,
    Complete,
    Stopped,
}

/// The state mark of a description's section (ScreensModule.md SM-AB-4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SectionState {
    Missing,
    Partial,
    Complete,
}

/// Why a builder run, or an interview, stopped (AuthoringService.md AB-17).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BuilderStopReason {
    RoundCap,
    RepeatedFailure,
    MissingFact,
    ReviewerUnavailable,
    PersonRefused,
    IncompleteDescription,
    AuthorityConflict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BuilderOperation {
    Build,
    BuildSkill,
    Review,
    Fix,
    Import,
    Improve,
    AddSkill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BuilderRunStatus {
    Drafting,
    Reviewing,
    Passed,
    Stopped,
    Abandoned,
}

/// One row of `authoring.descriptions`.
// spec: ordin-desktop/components/ServiceApi#SVC-AB-4
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct DescriptionSummary {
    pub id: DescriptionId,
    pub kind: DescriptionKind,
    pub title: String,
    pub status: DescriptionStatus,
    pub updated_at: Timestamp,
}

/// One item of a section: its evidence reference (`"<section>.<n>"`) and text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct DescriptionItemView {
    pub evidence: String,
    pub text: String,
    /// The reference of the item that replaced this one; absent while it stands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub superseded_by: Option<String>,
}

/// One section of a description: its key, state and items (SVC-AB-4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct DescriptionSectionView {
    /// The section's snake_case key, for example `voice`.
    pub key: String,
    pub state: SectionState,
    pub items: Vec<DescriptionItemView>,
}

/// `authoring.description`.
// spec: ordin-desktop/components/ServiceApi#SVC-AB-4
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct DescriptionView {
    pub id: DescriptionId,
    pub kind: DescriptionKind,
    pub title: String,
    pub status: DescriptionStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_reason: Option<BuilderStopReason>,
    pub sections: Vec<DescriptionSectionView>,
}

/// One row of `authoring.builder_runs`, newest first.
// spec: ordin-desktop/components/ServiceApi#SVC-AB-4
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct BuilderRunSummary {
    pub id: BuilderRunId,
    /// The description the run builds from; absent for a run with none (SVC-AB-6).
    // spec: ordin-desktop/components/ServiceApi#SVC-AB-6
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<DescriptionId>,
    pub operation: BuilderOperation,
    pub status: BuilderRunStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_reason: Option<BuilderStopReason>,
    pub round: u8,
    pub updated_at: Timestamp,
}

/// The reviewer's judgement of one part (or `agent`, or `description`) on one criterion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct PartVerdict {
    pub part: String,
    pub criterion: String,
    pub pass: bool,
    pub feedback: String,
}

/// A failing criterion the person accepted (AuthoringService.md AB-18).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Waiver {
    pub part: String,
    pub criterion: String,
    pub by_person_at: Timestamp,
}

/// One entry of an improve run's proposal (AuthoringService.md AB-20).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct ProposalEntry {
    pub entry: u16,
    pub feedback: String,
    /// The part the change alters; absent for an entry the builder cannot act on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// Why the builder cannot act on the entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_at: Option<Timestamp>,
}

/// `authoring.builder_run`, `authoring.waive`, `authoring.accept_proposal`: status, stop reason,
/// round, round cap, the latest round's verdicts, the open failures, the waivers, the proposal and
/// the rendered report (SVC-AB-4).
// spec: ordin-desktop/components/ServiceApi#SVC-AB-4
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct BuilderRunView {
    pub id: BuilderRunId,
    pub operation: BuilderOperation,
    pub status: BuilderRunStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_reason: Option<BuilderStopReason>,
    pub round: u8,
    pub round_cap: u8,
    /// The verdicts of the latest round.
    pub verdicts: Vec<PartVerdict>,
    /// The failing verdicts no waiver covers.
    pub open_failures: Vec<PartVerdict>,
    pub waivers: Vec<Waiver>,
    pub proposals: Vec<ProposalEntry>,
    /// The run report, Markdown (AuthoringService.md AB-22).
    pub report: String,
    /// The run's folder, absolute, only while it is on disk (AuthoringService.md AB-13b).
    // spec: ordin-desktop/components/AuthoringService#AB-13b
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
}

/// `authoring.waive`: the person accepts one failing criterion of a settled run (AB-18).
// spec: ordin-desktop/components/ServiceApi#SVC-AB-1
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WaiveInput {
    pub run: BuilderRunId,
    pub part: String,
    pub criterion: String,
}

/// `authoring.accept_proposal`: the entries of an improve run's proposal the person ticked (AB-20).
// spec: ordin-desktop/components/ServiceApi#SVC-AB-1
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct AcceptProposalInput {
    pub run: BuilderRunId,
    pub entries: Vec<u16>,
}

/// `authoring.save_description`: the workspace's interview written as Markdown to a file the
/// person chooses, on this computer only (SVC-AB-7).
// spec: ordin-desktop/components/ServiceApi#SVC-AB-7
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct SaveDescriptionInput {
    pub workspace_id: WorkspaceId,
    pub description_id: DescriptionId,
}

/// `authoring.add_to_my_agents`: a passed build or fix run of the workspace is added to *My agents*
/// and to the workspace (SVC-AB-8; AuthoringService.md AB-MY-1).
// spec: ordin-desktop/components/ServiceApi#SVC-AB-8
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct AddToMyAgentsInput {
    pub workspace_id: WorkspaceId,
    pub run_id: BuilderRunId,
}

/// `authoring.add_to_my_agents`: the agent's part in *My agents*, and its instance in the
/// workspace; `instance` is absent when the person finishes the add on the agent's page (SVC-AB-8).
// spec: ordin-desktop/components/ServiceApi#SVC-AB-8
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct AddedAgent {
    pub agent: ordin_types::PartId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<ordin_types::AgentInstanceId>,
}

/// `authoring.show_run_folder`: the workspace's run's folder, `<results folder>/agent-builder/<run
/// id>`, opened in the system's file manager (SVC-AB-10; AuthoringService.md AB-SF-1).
// spec: ordin-desktop/components/ServiceApi#SVC-AB-10
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct ShowRunFolderInput {
    pub workspace_id: WorkspaceId,
    pub run_id: BuilderRunId,
}

/// `ordin.return_to_ordin`: **Back to Ordin** (SVC-AB-2).
// spec: ordin-desktop/components/ServiceApi#SVC-AB-2
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct OrdinReturnToOrdinInput {
    pub workspace_id: WorkspaceId,
}

/// `ordin.held_conversation`: the workspace whose held conversation is read (SVC-AB-5).
// spec: ordin-desktop/components/ServiceApi#SVC-AB-5
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct OrdinHeldConversationInput {
    pub workspace_id: WorkspaceId,
}

/// `ordin.held_conversation`: the agent holding the conversation, absent when Ordin holds it
/// (SVC-AB-5); the same name `conversation_held_changed` carries.
// spec: ordin-desktop/components/ServiceApi#SVC-AB-5
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct HeldConversationView {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_name: Option<String>,
}

/// Inputs that hold only identifiers; the Authoring Service applies the part, criterion and entry
/// rules with its own codes (`AUTHR_FIELDS_INVALID`, `AUTHR_RUN_NOT_SETTLED`).
macro_rules! no_rules {
    ($($ty:ty),* $(,)?) => {$(
        impl CommandInput for $ty {
            fn check(&mut self) -> Result<(), InputRejection> {
                Ok(())
            }
        }
    )*};
}

no_rules!(
    AuthoringWorkspace,
    DescriptionId,
    BuilderRunId,
    WaiveInput,
    AcceptProposalInput,
    SaveDescriptionInput,
    AddToMyAgentsInput,
    ShowRunFolderInput,
    OrdinReturnToOrdinInput,
    OrdinHeldConversationInput,
);

#[cfg(test)]
mod tests {
    use super::*;

    const RUN: &str = "0193a0f1-1111-7222-8333-444455556666";

    #[test]
    fn the_inputs_refuse_unknown_fields() {
        let ok: WaiveInput = serde_json::from_value(serde_json::json!({
            "run": RUN, "part": "agent", "criterion": "voice"
        }))
        .unwrap();
        assert_eq!(ok.run.0.to_string(), RUN);
        assert!(
            serde_json::from_value::<AcceptProposalInput>(serde_json::json!({
                "run": RUN, "entries": [1], "extra": true
            }))
            .is_err()
        );
    }

    #[test]
    fn a_summary_omits_an_absent_stop_reason() {
        let summary = BuilderRunSummary {
            id: BuilderRunId(uuid::Uuid::parse_str(RUN).unwrap()),
            description: None,
            operation: BuilderOperation::BuildSkill,
            status: BuilderRunStatus::Drafting,
            stop_reason: None,
            round: 1,
            updated_at: Timestamp::now(),
        };
        let value = serde_json::to_value(&summary).unwrap();
        assert_eq!(value["operation"], "build_skill");
        assert!(value.get("stop_reason").is_none());
        assert!(value.get("description").is_none());
    }

    // spec: ordin-desktop/components/ServiceApi#SVC-AB-8
    #[test]
    fn an_add_to_my_agents_input_refuses_unknown_fields() {
        let ok: AddToMyAgentsInput = serde_json::from_value(serde_json::json!({
            "workspace_id": RUN, "run_id": RUN
        }))
        .unwrap();
        assert_eq!(ok.run_id.0.to_string(), RUN);
        assert!(
            serde_json::from_value::<AddToMyAgentsInput>(serde_json::json!({
                "workspace_id": RUN, "run_id": RUN, "folder": "/tmp/x"
            }))
            .is_err()
        );
    }

    // spec: ordin-desktop/components/ServiceApi#SVC-AB-10
    #[test]
    fn a_show_run_folder_input_refuses_unknown_fields() {
        let ok: ShowRunFolderInput = serde_json::from_value(serde_json::json!({
            "workspace_id": RUN, "run_id": RUN
        }))
        .unwrap();
        assert_eq!(ok.run_id.0.to_string(), RUN);
        assert!(
            serde_json::from_value::<ShowRunFolderInput>(serde_json::json!({
                "workspace_id": RUN, "run_id": RUN, "path": "/tmp/x"
            }))
            .is_err()
        );
    }

    #[test]
    fn a_save_description_input_refuses_unknown_fields() {
        let ok: SaveDescriptionInput = serde_json::from_value(serde_json::json!({
            "workspace_id": RUN, "description_id": RUN
        }))
        .unwrap();
        assert_eq!(ok.description_id.0.to_string(), RUN);
        assert!(
            serde_json::from_value::<SaveDescriptionInput>(serde_json::json!({
                "workspace_id": RUN, "description_id": RUN, "path": "/tmp/x.md"
            }))
            .is_err()
        );
    }
}
