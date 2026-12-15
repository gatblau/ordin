//! The agent builder's shared types (AuthoringService.md, Shared Context additions, ADR-142).

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use ordin_types::time::Timestamp;

/// A description's identifier (UUIDv7, owned here).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DescriptionId(pub uuid::Uuid);

impl DescriptionId {
    pub fn new() -> Self {
        Self(uuid::Uuid::now_v7())
    }
}

impl Default for DescriptionId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for DescriptionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.hyphenated())
    }
}

/// `"<section-key>.<n>"`, n from 1, stable once issued.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EvidenceRef(pub String);

impl EvidenceRef {
    pub fn new(section: SectionKey, n: u32) -> Self {
        Self(format!("{}.{n}", section.as_str()))
    }
}

impl fmt::Display for EvidenceRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DescriptionKind {
    Role,
    Duty,
}

impl DescriptionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Role => "role",
            Self::Duty => "duty",
        }
    }

    /// The file suffix of AB-12.
    pub fn file_suffix(self) -> &'static str {
        match self {
            Self::Role => "role-description.md",
            Self::Duty => "duty-description.md",
        }
    }

    /// The required sections, in `SectionKey` order.
    // spec: ordin-desktop/components/AuthoringService#AB-1
    pub fn required(self) -> &'static [SectionKey] {
        use SectionKey::*;
        match self {
            Self::Role => &[
                Identity,
                Responsibilities,
                TriggersAndInputs,
                Outputs,
                Decisions,
                ToolsAndSystems,
                HandOffs,
                Rhythm,
                SuccessMeasures,
                CommonFailures,
                Vocabulary,
                Voice,
            ],
            Self::Duty => &[
                Identity,
                Responsibilities,
                TriggersAndInputs,
                Outputs,
                Decisions,
                ToolsAndSystems,
                HandOffs,
                CommonFailures,
                Voice,
            ],
        }
    }
}

impl FromStr for DescriptionKind {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, ()> {
        match s {
            "role" => Ok(Self::Role),
            "duty" => Ok(Self::Duty),
            _ => Err(()),
        }
    }
}

/// The fixed sections, in this order, then the optional ones (AB-R-12, AB-R-16, AB-R-20).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectionKey {
    Identity,
    Responsibilities,
    TriggersAndInputs,
    Outputs,
    Decisions,
    ToolsAndSystems,
    HandOffs,
    Rhythm,
    SuccessMeasures,
    CommonFailures,
    Vocabulary,
    Voice,
    CheckCommands,
    DoneCheck,
    References,
    Templates,
}

impl SectionKey {
    pub const ALL: [SectionKey; 16] = [
        Self::Identity,
        Self::Responsibilities,
        Self::TriggersAndInputs,
        Self::Outputs,
        Self::Decisions,
        Self::ToolsAndSystems,
        Self::HandOffs,
        Self::Rhythm,
        Self::SuccessMeasures,
        Self::CommonFailures,
        Self::Vocabulary,
        Self::Voice,
        Self::CheckCommands,
        Self::DoneCheck,
        Self::References,
        Self::Templates,
    ];

    pub const OPTIONAL: [SectionKey; 4] = [
        Self::CheckCommands,
        Self::DoneCheck,
        Self::References,
        Self::Templates,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Identity => "identity",
            Self::Responsibilities => "responsibilities",
            Self::TriggersAndInputs => "triggers_and_inputs",
            Self::Outputs => "outputs",
            Self::Decisions => "decisions",
            Self::ToolsAndSystems => "tools_and_systems",
            Self::HandOffs => "hand_offs",
            Self::Rhythm => "rhythm",
            Self::SuccessMeasures => "success_measures",
            Self::CommonFailures => "common_failures",
            Self::Vocabulary => "vocabulary",
            Self::Voice => "voice",
            Self::CheckCommands => "check_commands",
            Self::DoneCheck => "done_check",
            Self::References => "references",
            Self::Templates => "templates",
        }
    }

    pub fn is_optional(self) -> bool {
        Self::OPTIONAL.contains(&self)
    }

    /// The `##` heading of the rendered description.
    // The key in words, the first letter in capitals; the same in every interface language.
    // spec: ordin-desktop/components/AuthoringService#AB-12a
    pub fn heading(self) -> String {
        let words = self.as_str().replace('_', " ");
        let mut chars = words.chars();
        match chars.next() {
            Some(first) => first.to_uppercase().chain(chars).collect(),
            None => String::new(),
        }
    }
}

impl FromStr for SectionKey {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, ()> {
        Self::ALL.into_iter().find(|k| k.as_str() == s).ok_or(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectionState {
    Missing,
    Partial,
    Complete,
}

/// Where an item came from (AB-R-6, AB-R-11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemSource {
    Person,
    SharedDocument { name: String },
    ExplicitNone,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DescriptionItem {
    pub evidence: EvidenceRef,
    /// 1–2,000 characters.
    pub text: String,
    pub source: ItemSource,
    pub superseded_by: Option<EvidenceRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Section {
    pub key: SectionKey,
    pub state: SectionState,
    pub items: Vec<DescriptionItem>,
    pub confirmed_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DescriptionStatus {
    Interviewing,
    Complete,
    Stopped,
}

impl DescriptionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Interviewing => "interviewing",
            Self::Complete => "complete",
            Self::Stopped => "stopped",
        }
    }
}

impl FromStr for DescriptionStatus {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, ()> {
        match s {
            "interviewing" => Ok(Self::Interviewing),
            "complete" => Ok(Self::Complete),
            "stopped" => Ok(Self::Stopped),
            _ => Err(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    RoundCap,
    RepeatedFailure,
    MissingFact,
    ReviewerUnavailable,
    PersonRefused,
    IncompleteDescription,
    AuthorityConflict,
}

/// What `interview_state` returns (AB-3, AB-8, AB-9, AB-11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterviewState {
    pub description: DescriptionId,
    pub kind: DescriptionKind,
    pub title: String,
    pub status: DescriptionStatus,
    pub stop_reason: Option<StopReason>,
    pub sections: Vec<Section>,
    pub next: Option<SectionKey>,
    /// Required sections that are not `Complete`.
    pub open_sections: Vec<SectionKey>,
    pub ready_for_cold_review: bool,
    pub instructions_found: bool,
    pub open_findings: Vec<String>,
}

impl InterviewState {
    pub fn section(&self, key: SectionKey) -> Option<&Section> {
        self.sections.iter().find(|s| s.key == key)
    }

    pub fn state_of(&self, key: SectionKey) -> SectionState {
        self.section(key)
            .map(|s| s.state)
            .unwrap_or(SectionState::Missing)
    }
}

/// The turn a call arrives in; `person_turn` is set only by the Ordin Host (OH-DC-6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Turn {
    pub person_turn: bool,
}

/// Service limits from the Settings Store (AB-R-15, AB-R-35).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthoringLimits {
    pub max_lines: u32,
    pub max_references: u32,
    pub round_cap: u8,
}

impl AuthoringLimits {
    /// The reviewer's time to give its verdicts before the run stops (AB-19).
    pub const REVIEWER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(600);

    /// `authoring.builder.round_cap` is an integer from 1 to 5 (AB-R-35).
    // spec: ordin-desktop/components/AuthoringService#AB-17
    pub fn validate(&self) -> Result<(), crate::error::AuthoringError> {
        if (1..=5).contains(&self.round_cap) {
            Ok(())
        } else {
            Err(crate::error::AuthoringError::FieldsInvalid { field: "round_cap" })
        }
    }
}

impl Default for AuthoringLimits {
    fn default() -> Self {
        Self {
            max_lines: 1_000,
            max_references: 20,
            round_cap: 3,
        }
    }
}

/// One excerpt of a shared document, filed under the section the agent builder suggested.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FiledExcerpt {
    pub section: SectionKey,
    pub text: String,
}

/// A builder run's identifier (UUIDv7, owned here).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BuilderRunId(pub uuid::Uuid);

impl BuilderRunId {
    pub fn new() -> Self {
        Self(uuid::Uuid::now_v7())
    }
}

impl Default for BuilderRunId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for BuilderRunId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.hyphenated())
    }
}

/// Generates `as_str` and `FromStr` from the snake_case spellings of a fieldless enum.
macro_rules! spelled {
    ($ty:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        impl $ty {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $text),+ }
            }
        }
        impl FromStr for $ty {
            type Err = ();
            fn from_str(s: &str) -> Result<Self, ()> {
                match s { $($text => Ok(Self::$variant),)+ _ => Err(()) }
            }
        }
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

spelled!(BuilderOperation {
    Build => "build", BuildSkill => "build_skill", Review => "review", Fix => "fix",
    Import => "import", Improve => "improve", AddSkill => "add_skill",
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Drafting,
    Reviewing,
    Passed,
    Stopped,
    Abandoned,
}

spelled!(RunStatus {
    Drafting => "drafting", Reviewing => "reviewing", Passed => "passed",
    Stopped => "stopped", Abandoned => "abandoned",
});

impl RunStatus {
    /// A run that will change no more: waivers and proposal acceptance are allowed (AB-18).
    pub fn settled(self) -> bool {
        matches!(self, Self::Passed | Self::Stopped)
    }
}

spelled!(StopReason {
    RoundCap => "round_cap", RepeatedFailure => "repeated_failure", MissingFact => "missing_fact",
    ReviewerUnavailable => "reviewer_unavailable", PersonRefused => "person_refused",
    IncompleteDescription => "incomplete_description", AuthorityConflict => "authority_conflict",
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Authority {
    RoutesOnly,
    DocumentsOnly,
    ChangesSystems,
}

spelled!(Authority {
    RoutesOnly => "routes_only", DocumentsOnly => "documents_only", ChangesSystems => "changes_systems",
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoopStrategy {
    SinglePass,
    StepUntilDone,
    IterateUntilMet,
    WorkThroughPlan,
}

spelled!(LoopStrategy {
    SinglePass => "single_pass", StepUntilDone => "step_until_done",
    IterateUntilMet => "iterate_until_met", WorkThroughPlan => "work_through_plan",
});

/// The reviewer's judgement of one part (or `"agent"`, or `"description"`) on one criterion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartVerdict {
    pub part: String,
    pub criterion: String,
    pub pass: bool,
    /// 0–1,000 characters.
    pub feedback: String,
}

/// A failing criterion the person accepted (AB-18).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiver {
    pub part: String,
    pub criterion: String,
    pub by_person_at: Timestamp,
}
