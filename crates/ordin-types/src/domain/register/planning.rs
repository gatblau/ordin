//! Planning records: target architectures and reference patterns, kept beside the elements and never
//! counted as elements (SharedTypes.md ST-TP-1; RegisterService.md RGS-TP-2 to RGS-TP-7, RGS-TP-13).
//!
//! A record arrives as JSON so each refusal can name its field. The Register Service and the Register
//! Runtime both check with [`PlanningContext`], so a record one accepts the other accepts too.

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::wire::{ClashedBy, PlanningName};
use super::{CoreType, ElementStatus, MaturityLevel, Provenance, RegisterRefusal};
use crate::time::Timestamp;
use crate::RegisterItemId;

/// The most live targets, and the most live patterns, of one register.
pub const TARGETS_MAX: usize = 200;
pub const PATTERNS_MAX: usize = 200;
/// The most live lines of one target.
pub const LINES_MAX: usize = 1_000;
/// The most live roles of one pattern.
pub const ROLES_MAX: usize = 50;

const NAME_MAX: usize = 200;
const ROLE_NAME_MAX: usize = 120;
const DESCRIPTION_MAX: usize = 20_000;
const NOTE_MAX: usize = 2_000;
const OWNER_NOTE_MAX: usize = 500;
const ITEM_NAME_MAX: usize = 500;
const LINKED_MAX: usize = 20;
const APPROVED_MAX: usize = 50;
/// The most live connections of one pattern.
pub const LINKS_MAX: usize = 200;
const LINK_LABEL_MAX: usize = 80;
/// The most live principles of one register, and the most live assessments and exceptions of one principle.
pub const PRINCIPLES_MAX: usize = 200;
pub const ASSESSMENTS_MAX: usize = 5_000;
pub const EXCEPTIONS_MAX: usize = 500;
const STATEMENT_MAX: usize = 500;
const CODE_MAX: usize = 20;
const RATIONALE_MAX: usize = 5_000;
const LISTED_MAX: usize = 20;
const LISTED_TEXT_MAX: usize = 500;
const TYPES_MAX: usize = 12;
const TAGS_MAX: usize = 30;
const TAG_MAX: usize = 40;
/// The last column, and the last row, of a pattern's picture.
const PLACE_LAST: u8 = 23;

// spec: ordin-desktop/components/SharedTypes#ST-TP-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum PlanningKind {
    Target,
    TargetLine,
    Pattern,
    PatternRole,
    PatternFollowing,
    PatternException,
    // spec: ordin-desktop/components/SharedTypes#ST-TP-3
    PatternLink,
    // spec: ordin-desktop/components/SharedTypes#ST-AP-1
    Principle,
    PrincipleAssessment,
    PrincipleException,
}

impl PlanningKind {
    pub const ALL: [PlanningKind; 10] = [
        PlanningKind::Target,
        PlanningKind::TargetLine,
        PlanningKind::Pattern,
        PlanningKind::PatternRole,
        PlanningKind::PatternFollowing,
        PlanningKind::PatternException,
        PlanningKind::PatternLink,
        PlanningKind::Principle,
        PlanningKind::PrincipleAssessment,
        PlanningKind::PrincipleException,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            PlanningKind::Target => "target",
            PlanningKind::TargetLine => "target_line",
            PlanningKind::Pattern => "pattern",
            PlanningKind::PatternRole => "pattern_role",
            PlanningKind::PatternFollowing => "pattern_following",
            PlanningKind::PatternException => "pattern_exception",
            PlanningKind::PatternLink => "pattern_link",
            PlanningKind::Principle => "principle",
            PlanningKind::PrincipleAssessment => "principle_assessment",
            PlanningKind::PrincipleException => "principle_exception",
        }
    }
    pub fn parse(raw: &str) -> Option<PlanningKind> {
        PlanningKind::ALL.into_iter().find(|k| k.as_str() == raw)
    }
    /// The order records are written in: a record comes after every one it names. A connection names
    /// roles, so it comes after them though both are parts of the pattern. A principle names patterns.
    pub const fn depth(self) -> u8 {
        match self {
            PlanningKind::Target | PlanningKind::Pattern => 0,
            PlanningKind::TargetLine
            | PlanningKind::PatternRole
            | PlanningKind::PatternFollowing
            | PlanningKind::Principle => 1,
            PlanningKind::PatternException
            | PlanningKind::PatternLink
            | PlanningKind::PrincipleAssessment
            | PlanningKind::PrincipleException => 2,
        }
    }
}

// spec: ordin-desktop/components/SharedTypes#ST-TP-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum TargetState {
    #[default]
    Draft,
    Agreed,
    Superseded,
}

// spec: ordin-desktop/components/SharedTypes#ST-TP-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Keep,
    Introduce,
    Change,
    Replace,
    Retire,
}

// spec: ordin-desktop/components/SharedTypes#ST-TP-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum RoleExpects {
    ItComponent,
    Application,
}

impl RoleExpects {
    pub const fn core_type(self) -> CoreType {
        match self {
            RoleExpects::ItComponent => CoreType::ItComponent,
            RoleExpects::Application => CoreType::Application,
        }
    }
    /// The core type whose members count as candidates for the role.
    pub const fn family_type(self) -> CoreType {
        match self {
            RoleExpects::ItComponent => CoreType::TechnicalStack,
            RoleExpects::Application => CoreType::Platform,
        }
    }
    /// The relation from the application that links it to an element of the role.
    pub const fn relation(self) -> &'static str {
        match self {
            RoleExpects::ItComponent => "uses",
            RoleExpects::Application => "depends_on",
        }
    }
}

/// What a role's block stands for, which gives the block its shape in the pattern's picture.
// spec: ordin-desktop/components/SharedTypes#ST-TP-3
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Block {
    #[default]
    Service,
    Screen,
    DataStore,
    Queue,
    Gateway,
    SignIn,
    Outside,
}

/// How one block of a pattern is joined to another.
// spec: ordin-desktop/components/SharedTypes#ST-TP-3
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum LinkKind {
    Calls,
    SendsEvents,
    StoresIn,
    RunsOn,
}

/// A cell of the picture's grid, each number 0 to 23.
// spec: ordin-desktop/components/SharedTypes#ST-TP-3
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct Place {
    pub column: u8,
    pub row: u8,
}

/// An element that is not in the register yet, by type and name.
// spec: ordin-desktop/components/SharedTypes#ST-TP-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct ProposedElement {
    pub core_type: CoreType,
    /// 1–200 characters.
    pub name: String,
}

/// A person's word that a change is done.
// spec: ordin-desktop/components/SharedTypes#ST-TP-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct LineDone {
    pub on: NaiveDate,
    /// 1–2,000 characters.
    pub note: String,
}

/// What a named part of the landscape should look like by a date.
// spec: ordin-desktop/components/SharedTypes#ST-TP-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct Target {
    pub id: RegisterItemId,
    /// 1–200 characters.
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// At most 2,000 characters.
    #[serde(default)]
    pub scope: String,
    pub date: NaiveDate,
    #[serde(default)]
    pub state: TargetState,
    pub status: ElementStatus,
    /// At most 20.
    #[serde(default)]
    pub objectives: Vec<RegisterItemId>,
    /// The later target this one is an intermediate stage of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leads_to: Option<RegisterItemId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_on: Option<NaiveDate>,
    #[serde(default)]
    pub provenance: Provenance,
}

/// One item of a target and what should become of it.
// spec: ordin-desktop/components/SharedTypes#ST-TP-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct TargetLine {
    pub id: RegisterItemId,
    pub target: RegisterItemId,
    pub outcome: Outcome,
    /// An element or a relation; exactly one of `item` and `proposed` is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<RegisterItemId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposed: Option<ProposedElement>,
    /// The item's name when the line was last written, kept for when the item is gone.
    #[serde(default)]
    pub item_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replacement: Option<RegisterItemId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposed_replacement: Option<ProposedElement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wanted_maturity: Option<MaturityLevel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<LineDone>,
    /// At most 20, each confirmed by a person.
    #[serde(default)]
    pub initiatives: Vec<RegisterItemId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default)]
    pub provenance: Provenance,
}

/// A reusable description of how a kind of application is built.
// spec: ordin-desktop/components/SharedTypes#ST-TP-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct Pattern {
    pub id: RegisterItemId,
    /// 1–200 characters.
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub status: ElementStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_on: Option<NaiveDate>,
    /// Where the block of the application itself stands; none = laid out by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application_place: Option<Place>,
    #[serde(default)]
    pub provenance: Provenance,
}

/// One part a pattern asks for.
// spec: ordin-desktop/components/SharedTypes#ST-TP-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct PatternRole {
    pub id: RegisterItemId,
    pub pattern: RegisterItemId,
    /// 1–120 characters.
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub required: bool,
    pub expects: RoleExpects,
    /// At most 50.
    #[serde(default)]
    pub approved: Vec<RegisterItemId>,
    /// The technical stack or platform whose members count as candidates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<RegisterItemId>,
    #[serde(default)]
    pub block: Block,
    /// Where the block stands in the picture; none = laid out by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
    #[serde(default)]
    pub provenance: Provenance,
}

/// A person's statement that an application follows a pattern.
// spec: ordin-desktop/components/SharedTypes#ST-TP-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct PatternFollowing {
    pub id: RegisterItemId,
    pub pattern: RegisterItemId,
    pub application: RegisterItemId,
    #[serde(default)]
    pub provenance: Provenance,
}

/// Why one application does not meet one role, and until when that is accepted.
// spec: ordin-desktop/components/SharedTypes#ST-TP-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct PatternException {
    pub id: RegisterItemId,
    pub following: RegisterItemId,
    pub role: RegisterItemId,
    /// 1–2,000 characters.
    pub reason: String,
    /// The last day the exception applies.
    pub ends_on: NaiveDate,
    #[serde(default)]
    pub provenance: Provenance,
}

/// A connection between two blocks of a pattern. An end that is absent is the application itself.
// spec: ordin-desktop/components/SharedTypes#ST-TP-3
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct PatternLink {
    pub id: RegisterItemId,
    pub pattern: RegisterItemId,
    /// A role of the pattern.
    #[serde(default)]
    pub from: Option<RegisterItemId>,
    /// A role of the pattern.
    #[serde(default)]
    pub to: Option<RegisterItemId>,
    pub link: LinkKind,
    /// 1–80 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub provenance: Provenance,
}

/// The part of the architecture a principle is about.
// spec: ordin-desktop/components/SharedTypes#ST-AP-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum PrincipleArea {
    #[default]
    General,
    Business,
    Product,
    Application,
    Data,
    Technology,
    Security,
    Governance,
}

impl PrincipleArea {
    /// Every area, in the order they are shown.
    pub const ALL: [PrincipleArea; 8] = [
        PrincipleArea::General,
        PrincipleArea::Business,
        PrincipleArea::Product,
        PrincipleArea::Application,
        PrincipleArea::Data,
        PrincipleArea::Technology,
        PrincipleArea::Security,
        PrincipleArea::Governance,
    ];

    /// The core types offered for a new principle of the area; the one place that holds them.
    pub const fn default_types(self) -> &'static [CoreType] {
        match self {
            PrincipleArea::General | PrincipleArea::Product => {
                &[CoreType::Application, CoreType::Platform]
            }
            PrincipleArea::Business => &[CoreType::BusinessCapability, CoreType::Process],
            PrincipleArea::Application => &[CoreType::Application, CoreType::Interface],
            PrincipleArea::Data => &[CoreType::DataObject, CoreType::Interface],
            PrincipleArea::Technology => &[CoreType::ItComponent, CoreType::TechnicalStack],
            PrincipleArea::Security => &[
                CoreType::Application,
                CoreType::Interface,
                CoreType::DataObject,
                CoreType::ItComponent,
            ],
            PrincipleArea::Governance => &[CoreType::Initiative],
        }
    }
}

// spec: ordin-desktop/components/SharedTypes#ST-AP-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Strength {
    #[default]
    Must,
    Should,
}

// spec: ordin-desktop/components/SharedTypes#ST-AP-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum PrincipleState {
    #[default]
    Draft,
    Agreed,
    Retired,
}

/// How one element stands against one principle.
// spec: ordin-desktop/components/SharedTypes#ST-AP-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Assessed {
    Follows,
    Departs,
    NotRelevant,
}

// spec: ordin-desktop/components/SharedTypes#ST-AP-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum MadeBy {
    Person,
    Agent,
}

/// The elements a principle is about: those of its types that carry one of its tags, when it has any.
// spec: ordin-desktop/components/SharedTypes#ST-AP-1
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct AppliesTo {
    /// At most 12, none twice; empty = guidance only.
    #[serde(default)]
    pub types: Vec<CoreType>,
    /// At most 30 of 1–40 characters, none twice; empty unless `types` is set.
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Another principle this one pulls against, and how to choose between them.
// spec: ordin-desktop/components/SharedTypes#ST-AP-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct Clash {
    pub principle: RegisterItemId,
    /// 1–2,000 characters.
    pub note: String,
}

/// A rule for how the architecture is built and changed.
// spec: ordin-desktop/components/SharedTypes#ST-AP-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct Principle {
    pub id: RegisterItemId,
    /// 1–200 characters.
    pub name: String,
    /// 1–500 characters.
    pub statement: String,
    #[serde(default)]
    pub area: PrincipleArea,
    #[serde(default)]
    pub strength: Strength,
    /// 1–20 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// 1–5,000 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rationale: Option<String>,
    /// At most 20 of 1–500 characters.
    #[serde(default)]
    pub implications: Vec<String>,
    /// 1–2,000 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test: Option<String>,
    #[serde(default)]
    pub applies_to: AppliesTo,
    /// At most 20 of 1–500 characters.
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_on: Option<NaiveDate>,
    #[serde(default)]
    pub state: PrincipleState,
    /// Written by the service; set whenever the state is agreed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agreed_at: Option<Timestamp>,
    /// At most 20.
    #[serde(default)]
    pub objectives: Vec<RegisterItemId>,
    /// At most 20.
    #[serde(default)]
    pub patterns: Vec<RegisterItemId>,
    /// At most 20, each confirmed by a person.
    #[serde(default)]
    pub initiatives: Vec<RegisterItemId>,
    /// At most 20, one for each principle.
    #[serde(default)]
    pub clashes: Vec<Clash>,
    #[serde(default)]
    pub provenance: Provenance,
}

/// How one element stands against one principle, and who said so.
// spec: ordin-desktop/components/SharedTypes#ST-AP-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct PrincipleAssessment {
    pub id: RegisterItemId,
    pub principle: RegisterItemId,
    pub element: RegisterItemId,
    /// The element's name when the record was last written, kept for when the element is gone.
    #[serde(default)]
    pub element_name: String,
    pub result: Assessed,
    /// 1–2,000 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Written by the service, as `made_by` is.
    pub made_at: Timestamp,
    pub made_by: MadeBy,
    #[serde(default)]
    pub provenance: Provenance,
}

/// Why one element may depart from one principle, and until when.
// spec: ordin-desktop/components/SharedTypes#ST-AP-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct PrincipleException {
    pub id: RegisterItemId,
    pub principle: RegisterItemId,
    pub element: RegisterItemId,
    /// The element's name when the record was last written, kept for when the element is gone.
    #[serde(default)]
    pub element_name: String,
    /// 1–2,000 characters.
    pub reason: String,
    /// The last day the exception applies.
    pub ends_on: NaiveDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initiative: Option<RegisterItemId>,
    #[serde(default)]
    pub provenance: Provenance,
}

/// A register item that is not an element, a relation or a field declaration.
// spec: ordin-desktop/components/SharedTypes#ST-TP-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlanningRecord {
    Target(Target),
    TargetLine(TargetLine),
    Pattern(Pattern),
    PatternRole(PatternRole),
    PatternFollowing(PatternFollowing),
    PatternException(PatternException),
    PatternLink(PatternLink),
    Principle(Principle),
    PrincipleAssessment(PrincipleAssessment),
    PrincipleException(PrincipleException),
}

impl PlanningRecord {
    pub fn kind(&self) -> PlanningKind {
        match self {
            PlanningRecord::Target(_) => PlanningKind::Target,
            PlanningRecord::TargetLine(_) => PlanningKind::TargetLine,
            PlanningRecord::Pattern(_) => PlanningKind::Pattern,
            PlanningRecord::PatternRole(_) => PlanningKind::PatternRole,
            PlanningRecord::PatternFollowing(_) => PlanningKind::PatternFollowing,
            PlanningRecord::PatternException(_) => PlanningKind::PatternException,
            PlanningRecord::PatternLink(_) => PlanningKind::PatternLink,
            PlanningRecord::Principle(_) => PlanningKind::Principle,
            PlanningRecord::PrincipleAssessment(_) => PlanningKind::PrincipleAssessment,
            PlanningRecord::PrincipleException(_) => PlanningKind::PrincipleException,
        }
    }
    pub fn id(&self) -> RegisterItemId {
        match self {
            PlanningRecord::Target(r) => r.id,
            PlanningRecord::TargetLine(r) => r.id,
            PlanningRecord::Pattern(r) => r.id,
            PlanningRecord::PatternRole(r) => r.id,
            PlanningRecord::PatternFollowing(r) => r.id,
            PlanningRecord::PatternException(r) => r.id,
            PlanningRecord::PatternLink(r) => r.id,
            PlanningRecord::Principle(r) => r.id,
            PlanningRecord::PrincipleAssessment(r) => r.id,
            PlanningRecord::PrincipleException(r) => r.id,
        }
    }
    /// The record this one is a part of.
    pub fn parent(&self) -> Option<RegisterItemId> {
        match self {
            PlanningRecord::Target(_)
            | PlanningRecord::Pattern(_)
            | PlanningRecord::Principle(_) => None,
            PlanningRecord::TargetLine(r) => Some(r.target),
            PlanningRecord::PatternRole(r) => Some(r.pattern),
            PlanningRecord::PatternFollowing(r) => Some(r.pattern),
            PlanningRecord::PatternException(r) => Some(r.following),
            PlanningRecord::PatternLink(r) => Some(r.pattern),
            PlanningRecord::PrincipleAssessment(r) => Some(r.principle),
            PlanningRecord::PrincipleException(r) => Some(r.principle),
        }
    }
    /// The records whose deletion deletes this one too: its parent, the role an exception is for, and
    /// the roles a connection joins.
    // spec: ordin-desktop/components/RegisterService#RGS-TP-8
    // spec: ordin-desktop/components/RegisterService#RGS-TP-15
    pub fn goes_with(&self) -> Vec<RegisterItemId> {
        let mut with: Vec<RegisterItemId> = self.parent().into_iter().collect();
        match self {
            PlanningRecord::PatternException(r) => with.push(r.role),
            PlanningRecord::PatternLink(r) => with.extend(r.from.into_iter().chain(r.to)),
            _ => {}
        }
        with
    }
    /// What the record is about, where one parent may hold only one record for it.
    pub fn subject(&self) -> Option<RegisterItemId> {
        match self {
            PlanningRecord::TargetLine(r) => r.item,
            PlanningRecord::PatternFollowing(r) => Some(r.application),
            PlanningRecord::PatternException(r) => Some(r.role),
            PlanningRecord::PrincipleAssessment(r) => Some(r.element),
            PlanningRecord::PrincipleException(r) => Some(r.element),
            _ => None,
        }
    }
    pub fn status(&self) -> Option<ElementStatus> {
        match self {
            PlanningRecord::Target(r) => Some(r.status),
            PlanningRecord::Pattern(r) => Some(r.status),
            _ => None,
        }
    }
    pub fn provenance(&self) -> &Provenance {
        match self {
            PlanningRecord::Target(r) => &r.provenance,
            PlanningRecord::TargetLine(r) => &r.provenance,
            PlanningRecord::Pattern(r) => &r.provenance,
            PlanningRecord::PatternRole(r) => &r.provenance,
            PlanningRecord::PatternFollowing(r) => &r.provenance,
            PlanningRecord::PatternException(r) => &r.provenance,
            PlanningRecord::PatternLink(r) => &r.provenance,
            PlanningRecord::Principle(r) => &r.provenance,
            PlanningRecord::PrincipleAssessment(r) => &r.provenance,
            PlanningRecord::PrincipleException(r) => &r.provenance,
        }
    }
    pub fn set_provenance(&mut self, provenance: Provenance) {
        match self {
            PlanningRecord::Target(r) => r.provenance = provenance,
            PlanningRecord::TargetLine(r) => r.provenance = provenance,
            PlanningRecord::Pattern(r) => r.provenance = provenance,
            PlanningRecord::PatternRole(r) => r.provenance = provenance,
            PlanningRecord::PatternFollowing(r) => r.provenance = provenance,
            PlanningRecord::PatternException(r) => r.provenance = provenance,
            PlanningRecord::PatternLink(r) => r.provenance = provenance,
            PlanningRecord::Principle(r) => r.provenance = provenance,
            PlanningRecord::PrincipleAssessment(r) => r.provenance = provenance,
            PlanningRecord::PrincipleException(r) => r.provenance = provenance,
        }
    }
    /// The elements and relations the record names, each with its field.
    pub fn items(&self) -> Vec<(&'static str, RegisterItemId)> {
        let list = |field, ids: &[RegisterItemId]| -> Vec<(&'static str, RegisterItemId)> {
            ids.iter().map(|id| (field, *id)).collect()
        };
        match self {
            PlanningRecord::Target(r) => list("objectives", &r.objectives),
            PlanningRecord::TargetLine(r) => {
                let mut named = list("initiatives", &r.initiatives);
                named.extend(r.item.map(|id| ("item", id)));
                named.extend(r.replacement.map(|id| ("replacement", id)));
                named
            }
            PlanningRecord::Pattern(_)
            | PlanningRecord::PatternException(_)
            | PlanningRecord::PatternLink(_) => Vec::new(),
            PlanningRecord::PatternRole(r) => {
                let mut named = list("approved", &r.approved);
                named.extend(r.family.map(|id| ("family", id)));
                named
            }
            PlanningRecord::PatternFollowing(r) => vec![("application", r.application)],
            PlanningRecord::Principle(r) => {
                let mut named = list("objectives", &r.objectives);
                named.extend(list("initiatives", &r.initiatives));
                named
            }
            PlanningRecord::PrincipleAssessment(r) => vec![("element", r.element)],
            PlanningRecord::PrincipleException(r) => {
                let mut named = vec![("element", r.element)];
                named.extend(r.initiative.map(|id| ("initiative", id)));
                named
            }
        }
    }
    /// The other planning records the record names, its parent among them, each with its field.
    pub fn records(&self) -> Vec<(&'static str, RegisterItemId)> {
        match self {
            PlanningRecord::Target(r) => {
                r.leads_to.map(|id| ("leads_to", id)).into_iter().collect()
            }
            PlanningRecord::TargetLine(r) => vec![("target", r.target)],
            PlanningRecord::Pattern(_) => Vec::new(),
            PlanningRecord::PatternRole(r) => vec![("pattern", r.pattern)],
            PlanningRecord::PatternFollowing(r) => vec![("pattern", r.pattern)],
            PlanningRecord::PatternException(r) => {
                vec![("following", r.following), ("role", r.role)]
            }
            PlanningRecord::PatternLink(r) => {
                let mut named = vec![("pattern", r.pattern)];
                named.extend(r.from.map(|id| ("from", id)));
                named.extend(r.to.map(|id| ("to", id)));
                named
            }
            PlanningRecord::Principle(r) => {
                let patterns = r.patterns.iter().map(|id| ("patterns", *id));
                let clashes = r.clashes.iter().map(|c| ("clashes", c.principle));
                patterns.chain(clashes).collect()
            }
            PlanningRecord::PrincipleAssessment(r) => vec![("principle", r.principle)],
            PlanningRecord::PrincipleException(r) => vec![("principle", r.principle)],
        }
    }
}

// ---- reading a record from its fields ----

struct Fields<'a>(&'a Map<String, Value>);

impl Fields<'_> {
    fn take<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, RegisterRefusal> {
        match self.0.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(value) => serde_json::from_value(value.clone())
                .map(Some)
                .map_err(|_| RegisterRefusal::core_value(key)),
        }
    }
    fn need<T: DeserializeOwned>(&self, key: &str) -> Result<T, RegisterRefusal> {
        self.take(key)?
            .ok_or_else(|| RegisterRefusal::core_value(key))
    }
    fn text(&self, key: &str, min: usize, max: usize) -> Result<Option<String>, RegisterRefusal> {
        let value: Option<String> = self.take(key)?;
        match value {
            Some(v) if !(min..=max).contains(&v.chars().count()) => {
                Err(RegisterRefusal::core_value(key))
            }
            other => Ok(other),
        }
    }
    /// A text whose absence has a rule of its own: a blank one counts as missing.
    // spec: ordin-desktop/components/RegisterService#RGS-AP-2
    // spec: ordin-desktop/components/RegisterService#RGS-AP-5
    fn filled(&self, key: &str, max: usize) -> Result<Option<String>, RegisterRefusal> {
        let text = self.text(key, 0, max)?;
        Ok(text.filter(|t| !t.trim().is_empty()))
    }
    fn need_text(&self, key: &str, max: usize) -> Result<String, RegisterRefusal> {
        self.text(key, 1, max)?
            .ok_or_else(|| RegisterRefusal::core_value(key))
    }
    /// A list of ids, each named once.
    fn ids(&self, key: &str, max: usize) -> Result<Vec<RegisterItemId>, RegisterRefusal> {
        let ids: Vec<RegisterItemId> = self.take(key)?.unwrap_or_default();
        let once: HashSet<&RegisterItemId> = ids.iter().collect();
        if ids.len() > max || once.len() != ids.len() {
            return Err(RegisterRefusal::core_value(key));
        }
        Ok(ids)
    }
    /// A list of texts, each with 1 to `each` characters.
    fn texts(&self, key: &str, max: usize, each: usize) -> Result<Vec<String>, RegisterRefusal> {
        let texts: Vec<String> = self.take(key)?.unwrap_or_default();
        let fits = |t: &String| (1..=each).contains(&t.chars().count());
        if texts.len() > max || !texts.iter().all(fits) {
            return Err(RegisterRefusal::core_value(key));
        }
        Ok(texts)
    }
    // spec: ordin-desktop/components/SharedTypes#ST-AP-1
    fn applies_to(&self, key: &str) -> Result<AppliesTo, RegisterRefusal> {
        let to: AppliesTo = self.take(key)?.unwrap_or_default();
        let types: HashSet<&CoreType> = to.types.iter().collect();
        let tags: HashSet<&String> = to.tags.iter().collect();
        let once = types.len() == to.types.len() && tags.len() == to.tags.len();
        let fits = |t: &String| (1..=TAG_MAX).contains(&t.chars().count());
        if !once
            || to.types.len() > TYPES_MAX
            || to.tags.len() > TAGS_MAX
            || !to.tags.iter().all(fits)
            || to.types.is_empty() && !to.tags.is_empty()
        {
            return Err(RegisterRefusal::core_value(key));
        }
        Ok(to)
    }
    // spec: ordin-desktop/components/SharedTypes#ST-AP-1
    fn clashes(&self, key: &str) -> Result<Vec<Clash>, RegisterRefusal> {
        let clashes: Vec<Clash> = self.take(key)?.unwrap_or_default();
        let once: HashSet<RegisterItemId> = clashes.iter().map(|c| c.principle).collect();
        let fits = |c: &Clash| (1..=NOTE_MAX).contains(&c.note.chars().count());
        if clashes.len() > LINKED_MAX || once.len() != clashes.len() || !clashes.iter().all(fits) {
            return Err(RegisterRefusal::core_value(key));
        }
        Ok(clashes)
    }
    // spec: ordin-desktop/components/RegisterService#RGS-TP-15
    fn place(&self, key: &str) -> Result<Option<Place>, RegisterRefusal> {
        let place: Option<Place> = self.take(key)?;
        match place {
            Some(p) if p.column > PLACE_LAST || p.row > PLACE_LAST => {
                Err(RegisterRefusal::core_value(key))
            }
            other => Ok(other),
        }
    }
    fn proposed(&self, key: &str) -> Result<Option<ProposedElement>, RegisterRefusal> {
        let value: Option<ProposedElement> = self.take(key)?;
        match value {
            Some(p) if !(1..=NAME_MAX).contains(&p.name.chars().count()) => {
                Err(RegisterRefusal::core_value(key))
            }
            other => Ok(other),
        }
    }
}

/// The fields a kind of record takes beside `kind`, `id` and `provenance`.
pub const fn fields_of(kind: PlanningKind) -> &'static [&'static str] {
    match kind {
        PlanningKind::Target => &[
            "name",
            "description",
            "scope",
            "date",
            "state",
            "status",
            "objectives",
            "leads_to",
            "owner_note",
            "review_on",
        ],
        PlanningKind::TargetLine => &[
            "target",
            "outcome",
            "item",
            "proposed",
            "item_name",
            "replacement",
            "proposed_replacement",
            "wanted_maturity",
            "done",
            "initiatives",
            "note",
        ],
        PlanningKind::Pattern => &[
            "name",
            "description",
            "status",
            "owner_note",
            "review_on",
            "application_place",
        ],
        PlanningKind::PatternRole => &[
            "pattern",
            "name",
            "description",
            "required",
            "expects",
            "approved",
            "family",
            "block",
            "place",
        ],
        PlanningKind::PatternFollowing => &["pattern", "application"],
        PlanningKind::PatternException => &["following", "role", "reason", "ends_on"],
        PlanningKind::PatternLink => &["pattern", "from", "to", "link", "label"],
        PlanningKind::Principle => &[
            "name",
            "statement",
            "area",
            "strength",
            "code",
            "rationale",
            "implications",
            "test",
            "applies_to",
            "sources",
            "owner_note",
            "review_on",
            "state",
            "agreed_at",
            "objectives",
            "patterns",
            "initiatives",
            "clashes",
        ],
        PlanningKind::PrincipleAssessment => &[
            "principle",
            "element",
            "element_name",
            "result",
            "note",
            "made_at",
            "made_by",
        ],
        PlanningKind::PrincipleException => &[
            "principle",
            "element",
            "element_name",
            "reason",
            "ends_on",
            "initiative",
        ],
    }
}

/// Builds a planning record from its input fields, checking each field's own limits. What it names
/// is checked by [`PlanningContext::check`].
// spec: ordin-desktop/components/RegisterService#RGS-TP-3
pub fn record(
    id: RegisterItemId,
    fields: &Map<String, Value>,
    provenance: Provenance,
) -> Result<PlanningRecord, RegisterRefusal> {
    let f = Fields(fields);
    let kind: PlanningKind = f.need("kind")?;
    let known = fields_of(kind);
    if let Some(key) = fields.keys().find(|k| {
        !matches!(k.as_str(), "kind" | "id" | "provenance") && !known.contains(&k.as_str())
    }) {
        return Err(RegisterRefusal::UnknownField { at: key.clone() });
    }
    let status = |f: &Fields<'_>| -> Result<ElementStatus, RegisterRefusal> {
        Ok(f.take("status")?.unwrap_or(ElementStatus::Active))
    };
    Ok(match kind {
        PlanningKind::Target => PlanningRecord::Target(Target {
            id,
            name: f.need_text("name", NAME_MAX)?,
            description: f
                .text("description", 0, DESCRIPTION_MAX)?
                .unwrap_or_default(),
            scope: f.text("scope", 0, NOTE_MAX)?.unwrap_or_default(),
            date: f.need("date")?,
            state: f.take("state")?.unwrap_or_default(),
            status: status(&f)?,
            objectives: f.ids("objectives", LINKED_MAX)?,
            leads_to: f.take("leads_to")?,
            owner_note: f.text("owner_note", 0, OWNER_NOTE_MAX)?,
            review_on: f.take("review_on")?,
            provenance,
        }),
        PlanningKind::TargetLine => {
            let done: Option<LineDone> = f.take("done")?;
            if done
                .as_ref()
                .is_some_and(|d| !(1..=NOTE_MAX).contains(&d.note.chars().count()))
            {
                return Err(RegisterRefusal::core_value("done"));
            }
            PlanningRecord::TargetLine(TargetLine {
                id,
                target: f.need("target")?,
                outcome: f.need("outcome")?,
                item: f.take("item")?,
                proposed: f.proposed("proposed")?,
                item_name: f.text("item_name", 0, ITEM_NAME_MAX)?.unwrap_or_default(),
                replacement: f.take("replacement")?,
                proposed_replacement: f.proposed("proposed_replacement")?,
                wanted_maturity: f.take("wanted_maturity")?,
                done,
                initiatives: f.ids("initiatives", LINKED_MAX)?,
                note: f.text("note", 0, NOTE_MAX)?,
                provenance,
            })
        }
        PlanningKind::Pattern => PlanningRecord::Pattern(Pattern {
            id,
            name: f.need_text("name", NAME_MAX)?,
            description: f
                .text("description", 0, DESCRIPTION_MAX)?
                .unwrap_or_default(),
            status: status(&f)?,
            owner_note: f.text("owner_note", 0, OWNER_NOTE_MAX)?,
            review_on: f.take("review_on")?,
            application_place: f.place("application_place")?,
            provenance,
        }),
        PlanningKind::PatternRole => PlanningRecord::PatternRole(PatternRole {
            id,
            pattern: f.need("pattern")?,
            name: f.need_text("name", ROLE_NAME_MAX)?,
            description: f.text("description", 0, NOTE_MAX)?.unwrap_or_default(),
            required: f.need("required")?,
            expects: f.need("expects")?,
            approved: f.ids("approved", APPROVED_MAX)?,
            family: f.take("family")?,
            block: f.take("block")?.unwrap_or_default(),
            place: f.place("place")?,
            provenance,
        }),
        PlanningKind::PatternFollowing => PlanningRecord::PatternFollowing(PatternFollowing {
            id,
            pattern: f.need("pattern")?,
            application: f.need("application")?,
            provenance,
        }),
        PlanningKind::PatternException => PlanningRecord::PatternException(PatternException {
            id,
            following: f.need("following")?,
            role: f.need("role")?,
            reason: f.need_text("reason", NOTE_MAX)?,
            ends_on: f.need("ends_on")?,
            provenance,
        }),
        PlanningKind::PatternLink => {
            let link = PatternLink {
                id,
                pattern: f.need("pattern")?,
                from: f.take("from")?,
                to: f.take("to")?,
                link: f.need("link")?,
                label: f.text("label", 1, LINK_LABEL_MAX)?,
                provenance,
            };
            // Covers a link with neither end too: both would be the application.
            if link.from == link.to {
                return Err(RegisterRefusal::core_value("to"));
            }
            PlanningRecord::PatternLink(link)
        }
        // spec: ordin-desktop/components/SharedTypes#ST-AP-1
        PlanningKind::Principle => PlanningRecord::Principle(Principle {
            id,
            name: f.need_text("name", NAME_MAX)?,
            statement: f.need_text("statement", STATEMENT_MAX)?,
            area: f.take("area")?.unwrap_or_default(),
            strength: f.take("strength")?.unwrap_or_default(),
            code: f.text("code", 1, CODE_MAX)?,
            rationale: f.filled("rationale", RATIONALE_MAX)?,
            implications: f.texts("implications", LISTED_MAX, LISTED_TEXT_MAX)?,
            test: f.filled("test", NOTE_MAX)?,
            applies_to: f.applies_to("applies_to")?,
            sources: f.texts("sources", LISTED_MAX, LISTED_TEXT_MAX)?,
            owner_note: f.text("owner_note", 0, OWNER_NOTE_MAX)?,
            review_on: f.take("review_on")?,
            state: f.take("state")?.unwrap_or_default(),
            agreed_at: f.take("agreed_at")?,
            objectives: f.ids("objectives", LINKED_MAX)?,
            patterns: f.ids("patterns", LINKED_MAX)?,
            initiatives: f.ids("initiatives", LINKED_MAX)?,
            clashes: f.clashes("clashes")?,
            provenance,
        }),
        PlanningKind::PrincipleAssessment => {
            PlanningRecord::PrincipleAssessment(PrincipleAssessment {
                id,
                principle: f.need("principle")?,
                element: f.need("element")?,
                element_name: f.text("element_name", 0, NAME_MAX)?.unwrap_or_default(),
                result: f.need("result")?,
                note: f.filled("note", NOTE_MAX)?,
                made_at: f.need("made_at")?,
                made_by: f.need("made_by")?,
                provenance,
            })
        }
        PlanningKind::PrincipleException => {
            PlanningRecord::PrincipleException(PrincipleException {
                id,
                principle: f.need("principle")?,
                element: f.need("element")?,
                element_name: f.text("element_name", 0, NAME_MAX)?.unwrap_or_default(),
                reason: f.need_text("reason", NOTE_MAX)?,
                ends_on: f.need("ends_on")?,
                initiative: f.take("initiative")?,
                provenance,
            })
        }
    })
}

// ---- checking a record against the register ----

/// What an id of the register names: an element by its core type, or a relation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemType {
    Element(CoreType),
    Relation,
}

/// The register a planning record is checked against: the elements and relations it may name, and the
/// live planning records around it, those of the same change set included.
#[derive(Debug, Default)]
pub struct PlanningContext {
    items: HashMap<RegisterItemId, ItemType>,
    records: HashMap<RegisterItemId, PlanningRecord>,
    /// The records of each parent; targets, patterns and principles are under `None`.
    children: HashMap<Option<RegisterItemId>, Vec<RegisterItemId>>,
}

fn refer(at: &str) -> RegisterRefusal {
    RegisterRefusal::PlanningReference { at: at.to_owned() }
}
fn outcome(at: &str) -> RegisterRefusal {
    RegisterRefusal::PlanningOutcome { at: at.to_owned() }
}

impl PlanningContext {
    pub fn new(
        items: HashMap<RegisterItemId, ItemType>,
        records: impl IntoIterator<Item = PlanningRecord>,
    ) -> PlanningContext {
        let mut context = PlanningContext {
            items,
            ..PlanningContext::default()
        };
        for record in records {
            context.put(record);
        }
        context
    }

    /// Adds a record, or takes it in place of the one with its id.
    pub fn put(&mut self, record: PlanningRecord) {
        self.take(record.id());
        self.children
            .entry(record.parent())
            .or_default()
            .push(record.id());
        self.records.insert(record.id(), record);
    }

    /// Takes a record out.
    pub fn take(&mut self, id: RegisterItemId) {
        let Some(record) = self.records.remove(&id) else {
            return;
        };
        if let Some(beside) = self.children.get_mut(&record.parent()) {
            beside.retain(|other| *other != id);
        }
    }

    /// Adds an element or a relation that records may name.
    pub fn put_item(&mut self, id: RegisterItemId, item: ItemType) {
        self.items.insert(id, item);
    }

    /// Takes an element or a relation out.
    pub fn take_item(&mut self, id: RegisterItemId) {
        self.items.remove(&id);
    }

    pub fn get(&self, id: RegisterItemId) -> Option<&PlanningRecord> {
        self.records.get(&id)
    }

    fn target(&self, id: RegisterItemId) -> Option<&Target> {
        match self.records.get(&id) {
            Some(PlanningRecord::Target(t)) => Some(t),
            _ => None,
        }
    }

    /// The other live records of `record`'s kind under the same parent.
    fn beside<'a>(
        &'a self,
        record: &'a PlanningRecord,
    ) -> impl Iterator<Item = &'a PlanningRecord> + 'a {
        self.children
            .get(&record.parent())
            .into_iter()
            .flatten()
            .filter_map(|id| self.records.get(id))
            .filter(|other| other.id() != record.id() && other.kind() == record.kind())
    }

    /// Every rule of a record that both tiers check, in the order of RGS-TP-3. `previous` is the
    /// record as it is stored, with the other side of its conflict when one is being resolved; an item it
    /// already names is accepted when that item is gone.
    // spec: ordin-desktop/components/RegisterService#RGS-TP-3
    pub fn check(
        &self,
        record: &PlanningRecord,
        previous: &[&PlanningRecord],
    ) -> Result<(), RegisterRefusal> {
        fixed_subject(record, previous)?;
        self.check_items(record, previous)?;
        self.check_records(record, previous)?;
        match record {
            PlanningRecord::TargetLine(line) => self.check_line(line)?,
            PlanningRecord::Target(target) => self.check_stages(target)?,
            PlanningRecord::Principle(principle) => check_principle(principle)?,
            // spec: ordin-desktop/components/RegisterService#RGS-AP-5
            PlanningRecord::PrincipleAssessment(a)
                if a.result != Assessed::Follows && a.note.is_none() =>
            {
                return Err(RegisterRefusal::AssessmentNote);
            }
            _ => {}
        }
        if let Some(subject) = record.subject() {
            if self.beside(record).any(|o| o.subject() == Some(subject)) {
                return Err(RegisterRefusal::PlanningDuplicate);
            }
        }
        // spec: ordin-desktop/components/RegisterService#RGS-TP-15
        if let PlanningRecord::PatternLink(link) = record {
            let same = |o: &PlanningRecord| {
                matches!(o, PlanningRecord::PatternLink(o)
                    if (o.from, o.to, o.link) == (link.from, link.to, link.link))
            };
            if self.beside(record).any(same) {
                return Err(RegisterRefusal::PlanningDuplicate);
            }
        }
        if previous.is_empty() {
            self.room(record)?;
        }
        Ok(())
    }

    /// Refuses one record more than its parent, or the register, may hold.
    // spec: ordin-desktop/components/RegisterService#RGS-TP-13
    // spec: ordin-desktop/components/RegisterService#RGS-AP-7
    pub fn room(&self, record: &PlanningRecord) -> Result<(), RegisterRefusal> {
        let most = match record.kind() {
            PlanningKind::Target => TARGETS_MAX,
            PlanningKind::Pattern => PATTERNS_MAX,
            PlanningKind::TargetLine => LINES_MAX,
            PlanningKind::PatternRole => ROLES_MAX,
            PlanningKind::PatternLink => LINKS_MAX,
            PlanningKind::Principle => PRINCIPLES_MAX,
            PlanningKind::PrincipleAssessment => ASSESSMENTS_MAX,
            PlanningKind::PrincipleException => EXCEPTIONS_MAX,
            PlanningKind::PatternFollowing | PlanningKind::PatternException => usize::MAX,
        };
        if self.beside(record).count() >= most {
            return Err(RegisterRefusal::PlanningLimit);
        }
        Ok(())
    }

    fn check_items(
        &self,
        record: &PlanningRecord,
        previous: &[&PlanningRecord],
    ) -> Result<(), RegisterRefusal> {
        let held: HashSet<(&str, RegisterItemId)> =
            previous.iter().flat_map(|p| p.items()).collect();
        for (field, id) in record.items() {
            let Some(found) = self.items.get(&id) else {
                if held.contains(&(field, id)) {
                    continue;
                }
                return Err(refer(field));
            };
            let is = |t: CoreType| *found == ItemType::Element(t);
            let fits = match (field, record) {
                ("objectives", _) => is(CoreType::Objective),
                ("initiatives" | "initiative", _) => is(CoreType::Initiative),
                ("application", _) => is(CoreType::Application),
                ("approved", PlanningRecord::PatternRole(r)) => is(r.expects.core_type()),
                ("family", PlanningRecord::PatternRole(r)) => is(r.expects.family_type()),
                ("replacement" | "element", _) => matches!(found, ItemType::Element(_)),
                _ => true,
            };
            if !fits {
                return Err(refer(field));
            }
        }
        Ok(())
    }

    fn check_records(
        &self,
        record: &PlanningRecord,
        previous: &[&PlanningRecord],
    ) -> Result<(), RegisterRefusal> {
        // A record stays a part of the one it was made for.
        if previous.iter().any(|p| p.parent() != record.parent()) {
            return Err(refer(record.records().first().map_or("id", |(at, _)| at)));
        }
        for (field, id) in record.records() {
            let found = self.records.get(&id);
            let fits = match (field, found) {
                ("leads_to", None) => {
                    // The later target may have been deleted since.
                    previous
                        .iter()
                        .any(|p| matches!(p, PlanningRecord::Target(t) if t.leads_to == Some(id)))
                }
                ("leads_to" | "target", Some(PlanningRecord::Target(_))) => true,
                ("pattern", Some(PlanningRecord::Pattern(p))) => {
                    record.kind() != PlanningKind::PatternFollowing
                        || !previous.is_empty()
                        || p.status == ElementStatus::Active
                }
                ("following", Some(PlanningRecord::PatternFollowing(_))) => true,
                // It may have been deleted since.
                // spec: ordin-desktop/components/RegisterService#RGS-AP-1
                // spec: ordin-desktop/components/RegisterService#RGS-AP-7
                ("patterns" | "clashes", None) => {
                    previous.iter().any(|p| p.records().contains(&(field, id)))
                }
                ("patterns", Some(PlanningRecord::Pattern(_))) => true,
                ("clashes", Some(PlanningRecord::Principle(p))) => p.id != record.id(),
                ("principle", Some(PlanningRecord::Principle(_))) => true,
                ("role", Some(PlanningRecord::PatternRole(role))) => match record {
                    PlanningRecord::PatternException(e) => {
                        matches!(self.records.get(&e.following),
                            Some(PlanningRecord::PatternFollowing(f)) if f.pattern == role.pattern)
                    }
                    _ => false,
                },
                ("from" | "to", Some(PlanningRecord::PatternRole(role))) => {
                    record.parent() == Some(role.pattern)
                }
                _ => false,
            };
            if !fits {
                return Err(refer(field));
            }
        }
        Ok(())
    }

    // spec: ordin-desktop/components/RegisterService#RGS-TP-4
    fn check_line(&self, line: &TargetLine) -> Result<(), RegisterRefusal> {
        use Outcome::{Change, Introduce, Keep, Replace, Retire};
        let item = line.item.and_then(|id| self.items.get(&id).copied());
        match (&line.item, &line.proposed) {
            (Some(_), None) => {}
            (None, Some(_)) if line.outcome == Introduce => {}
            (None, None) => return Err(outcome("item")),
            _ => return Err(outcome("proposed")),
        }
        if item == Some(ItemType::Relation) && !matches!(line.outcome, Keep | Introduce | Retire) {
            return Err(outcome("outcome"));
        }
        match (line.outcome, &line.replacement, &line.proposed_replacement) {
            (Replace, Some(_), None) | (Replace, None, Some(_)) => {
                let new = match (&line.replacement, &line.proposed_replacement) {
                    (Some(id), _) => self.items.get(id).copied(),
                    (None, p) => p.as_ref().map(|p| ItemType::Element(p.core_type)),
                };
                let replaceable = |t: ItemType| {
                    matches!(
                        t,
                        ItemType::Element(CoreType::Application | CoreType::ItComponent)
                    )
                };
                if item.is_some_and(|old| !replaceable(old)) {
                    return Err(outcome("item"));
                }
                let pair =
                    new.is_none_or(replaceable) && (item.is_none() || new.is_none() || item == new);
                if !pair || line.replacement.is_some() && line.replacement == line.item {
                    return Err(outcome("replacement"));
                }
            }
            (Replace, ..) => return Err(outcome("replacement")),
            (_, None, None) => {}
            (_, Some(_), _) => return Err(outcome("replacement")),
            (_, None, Some(_)) => return Err(outcome("proposed_replacement")),
        }
        let capability = ItemType::Element(CoreType::BusinessCapability);
        if line.wanted_maturity.is_some()
            && (line.outcome != Change || item.is_some_and(|t| t != capability))
        {
            return Err(outcome("wanted_maturity"));
        }
        if line.done.is_some() && (line.outcome != Change || line.wanted_maturity.is_some()) {
            return Err(outcome("done"));
        }
        Ok(())
    }

    // spec: ordin-desktop/components/RegisterService#RGS-TP-5
    fn check_stages(&self, target: &Target) -> Result<(), RegisterRefusal> {
        let mut at = target.leads_to;
        let mut seen = HashSet::new();
        while let Some(id) = at {
            if id == target.id || !seen.insert(id) {
                return Err(RegisterRefusal::StageLoop);
            }
            at = self.target(id).and_then(|t| t.leads_to);
        }
        let late = target
            .leads_to
            .and_then(|id| self.target(id))
            .is_some_and(|later| target.date >= later.date);
        let overtaken = self
            .children
            .get(&None)
            .into_iter()
            .flatten()
            .filter_map(|id| self.target(*id))
            .any(|s| s.id != target.id && s.leads_to == Some(target.id) && s.date >= target.date);
        if late || overtaken {
            return Err(RegisterRefusal::StageDate);
        }
        Ok(())
    }

    /// RGS-TP-7 for a line of an agreed target: `next` is the line as it would be, `None` for a
    /// deletion. The caller asks only when the line's target is agreed as it is stored.
    // spec: ordin-desktop/components/RegisterService#RGS-TP-7
    pub fn line_of_agreed(
        &self,
        previous: Option<&TargetLine>,
        next: Option<&TargetLine>,
    ) -> Result<(), RegisterRefusal> {
        let (Some(before), Some(after)) = (previous, next) else {
            return Err(RegisterRefusal::TargetAgreed);
        };
        // A proposed element that has been added to the register takes the place of its proposal.
        let same = |old: (Option<RegisterItemId>, &Option<ProposedElement>),
                    new: (Option<RegisterItemId>, &Option<ProposedElement>)| {
            old == new
                || matches!((old, new), ((None, Some(p)), (Some(id), None))
                    if self.items.get(&id) == Some(&ItemType::Element(p.core_type)))
        };
        let fixed = before.outcome == after.outcome
            && before.wanted_maturity == after.wanted_maturity
            && same(
                (before.item, &before.proposed),
                (after.item, &after.proposed),
            )
            && same(
                (before.replacement, &before.proposed_replacement),
                (after.replacement, &after.proposed_replacement),
            );
        if fixed {
            Ok(())
        } else {
            Err(RegisterRefusal::TargetAgreed)
        }
    }
}

/// RGS-TP-7 for the target itself: what an agreement fixes changes only while the target is a draft
/// or superseded, and never in the write that sets the state.
// spec: ordin-desktop/components/RegisterService#RGS-TP-7
pub fn target_fixed(previous: &Target, next: &Target) -> Result<(), RegisterRefusal> {
    let fixed = previous.date == next.date
        && previous.scope == next.scope
        && previous.leads_to == next.leads_to
        && previous.objectives == next.objectives;
    let agreed = previous.state == TargetState::Agreed || previous.state != next.state;
    if agreed && !fixed {
        return Err(RegisterRefusal::TargetAgreed);
    }
    Ok(())
}

/// An assessment and an exception stay with the principle and the element they were made for.
// spec: ordin-desktop/components/RegisterService#RGS-AP-1
fn fixed_subject(
    record: &PlanningRecord,
    previous: &[&PlanningRecord],
) -> Result<(), RegisterRefusal> {
    if !matches!(
        record.kind(),
        PlanningKind::PrincipleAssessment | PlanningKind::PrincipleException
    ) {
        return Ok(());
    }
    for before in previous {
        if before.parent() != record.parent() {
            return Err(RegisterRefusal::core_value("principle"));
        }
        if before.subject() != record.subject() {
            return Err(RegisterRefusal::core_value("element"));
        }
    }
    Ok(())
}

/// What an agreed principle must hold.
// spec: ordin-desktop/components/RegisterService#RGS-AP-2
// spec: ordin-desktop/components/RegisterService#RGS-AP-3
fn check_principle(principle: &Principle) -> Result<(), RegisterRefusal> {
    if principle.state != PrincipleState::Agreed {
        return Ok(());
    }
    let missing = |at: &str| Err(RegisterRefusal::PrincipleIncomplete { at: at.to_owned() });
    if principle.rationale.is_none() {
        return missing("rationale");
    }
    if principle.test.is_none() && !principle.applies_to.types.is_empty() {
        return missing("test");
    }
    if principle.agreed_at.is_none() {
        return Err(RegisterRefusal::core_value("agreed_at"));
    }
    Ok(())
}

/// The first field of a principle's wording that differs between two versions of it. The order of its
/// types and tags does not count.
// spec: ordin-desktop/components/RegisterService#RGS-AP-3
pub fn wording_changed(a: &Principle, b: &Principle) -> Option<&'static str> {
    let types = |p: &Principle| p.applies_to.types.iter().copied().collect::<HashSet<_>>();
    let tags = |p: &Principle| p.applies_to.tags.iter().cloned().collect::<HashSet<_>>();
    if a.statement != b.statement {
        Some("statement")
    } else if a.test != b.test {
        Some("test")
    } else if a.strength != b.strength {
        Some("strength")
    } else if types(a) != types(b) || tags(a) != tags(b) {
        Some("applies_to")
    } else {
        None
    }
}

/// The wording of a principle changes only while its state stays draft or retired, and never in the write
/// that sets the state.
// spec: ordin-desktop/components/RegisterService#RGS-AP-3
pub fn principle_fixed(previous: &Principle, next: &Principle) -> Result<(), RegisterRefusal> {
    let fixed = previous.state == PrincipleState::Agreed || previous.state != next.state;
    match wording_changed(previous, next).filter(|_| fixed) {
        Some(at) => Err(RegisterRefusal::PrincipleAgreed { at: at.to_owned() }),
        None => Ok(()),
    }
}

/// What a principle, an assessment or an exception is called on a publish card and in the `changes`
/// report; `None` for every other record. `principle` gives a principle's name.
// spec: ordin-desktop/components/RegisterService#RGS-AP-11
pub fn principle_title(
    record: &PlanningRecord,
    principle: impl Fn(RegisterItemId) -> Option<String>,
) -> Option<String> {
    let of = |id| principle(id).unwrap_or_default();
    Some(match record {
        PlanningRecord::Principle(r) => format!("Principle: {}", r.name),
        PlanningRecord::PrincipleAssessment(r) => format!(
            "Principle assessment: {}, {}",
            r.element_name,
            of(r.principle)
        ),
        PlanningRecord::PrincipleException(r) => format!(
            "Principle exception: {}, {}",
            r.element_name,
            of(r.principle)
        ),
        _ => return None,
    })
}

/// What a planning record is called on a publish card and in the `changes` report: its own name, or
/// the name of what it is about.
pub fn own_name(record: &PlanningRecord) -> Option<&str> {
    match record {
        PlanningRecord::Target(r) => Some(&r.name),
        PlanningRecord::TargetLine(r) => Some(&r.item_name),
        PlanningRecord::Pattern(r) => Some(&r.name),
        PlanningRecord::PatternRole(r) => Some(&r.name),
        PlanningRecord::PatternFollowing(_)
        | PlanningRecord::PatternException(_)
        | PlanningRecord::PatternLink(_) => None,
        PlanningRecord::Principle(r) => Some(&r.name),
        PlanningRecord::PrincipleAssessment(r) => Some(&r.element_name),
        PlanningRecord::PrincipleException(r) => Some(&r.element_name),
    }
}

/// What a connection is called: "Connection: Service to Database". `role` gives a role's name.
// spec: ordin-desktop/components/RegisterService#RGS-TP-18
pub fn link_name(link: &PatternLink, role: impl Fn(RegisterItemId) -> Option<String>) -> String {
    let end = |id: Option<RegisterItemId>| match id {
        Some(id) => role(id).unwrap_or_default(),
        None => "the application".to_owned(),
    };
    format!("Connection: {} to {}", end(link.from), end(link.to))
}

/// The elements and relations `records` name, each once, in the order of their ids.
pub fn named_items<'a>(
    records: impl IntoIterator<Item = &'a PlanningRecord>,
) -> Vec<RegisterItemId> {
    let mut ids: Vec<RegisterItemId> = records
        .into_iter()
        .flat_map(PlanningRecord::items)
        .map(|(_, id)| id)
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// What each of `ids` is called, for the answer of a read. `found` gives the name, the type and
/// whether it is live; an item that is gone keeps the name its line was written with.
// spec: ordin-desktop/components/RegisterService#RGS-TP-8
pub fn names<'a>(
    ids: Vec<RegisterItemId>,
    records: impl IntoIterator<Item = &'a PlanningRecord>,
    mut found: HashMap<RegisterItemId, (String, ItemType, bool)>,
) -> Vec<PlanningName> {
    let mut kept: HashMap<RegisterItemId, &str> = HashMap::new();
    for record in records {
        match record {
            PlanningRecord::TargetLine(line) => {
                kept.extend(line.item.map(|item| (item, line.item_name.as_str())));
            }
            // spec: ordin-desktop/components/RegisterService#RGS-AP-7
            PlanningRecord::PrincipleAssessment(a) => {
                kept.insert(a.element, &a.element_name);
            }
            PlanningRecord::PrincipleException(e) => {
                kept.insert(e.element, &e.element_name);
            }
            _ => {}
        }
    }
    ids.into_iter()
        .map(|id| {
            let (name, core_type, live) = match found.remove(&id) {
                Some((name, ItemType::Element(t), live)) => (name, Some(t), live),
                Some((name, ItemType::Relation, live)) => (name, None, live),
                None => (String::new(), None, false),
            };
            PlanningName {
                id,
                name: match kept.get(&id) {
                    Some(kept) if !live => (*kept).to_owned(),
                    _ => name,
                },
                core_type,
                planning_kind: None,
                gone: !live,
            }
        })
        .collect()
}

/// What the other planning records are called that a principle, an assessment or an exception names; empty
/// for every other record. `found` gives a record's name and whether it is live.
// spec: ordin-desktop/components/RegisterService#RGS-AP-7
pub fn record_names(
    record: &PlanningRecord,
    mut found: HashMap<RegisterItemId, (String, bool)>,
) -> Vec<PlanningName> {
    if !matches!(
        record.kind(),
        PlanningKind::Principle
            | PlanningKind::PrincipleAssessment
            | PlanningKind::PrincipleException
    ) {
        return Vec::new();
    }
    let named = record.records().into_iter().map(|(field, id)| {
        let (name, live) = found.remove(&id).unwrap_or_default();
        PlanningName {
            id,
            name,
            core_type: None,
            planning_kind: Some(match field {
                "patterns" => PlanningKind::Pattern,
                _ => PlanningKind::Principle,
            }),
            gone: !live,
        }
    });
    named.collect()
}

/// The principles among `records` that name `id` in their clashes, by name.
// spec: ordin-desktop/components/RegisterService#RGS-AP-1
pub fn clashed_by(
    id: RegisterItemId,
    records: impl IntoIterator<Item = PlanningRecord>,
) -> Vec<ClashedBy> {
    let naming = |record| {
        let PlanningRecord::Principle(p) = record else {
            return None;
        };
        let clash = p.clashes.into_iter().find(|c| c.principle == id)?;
        Some(ClashedBy {
            id: p.id,
            name: p.name,
            note: clash.note,
        })
    };
    let mut clashed: Vec<ClashedBy> = records.into_iter().filter_map(naming).collect();
    clashed.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
    clashed
}
