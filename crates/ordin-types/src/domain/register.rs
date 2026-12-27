//! The architecture register's shared model (SharedTypes.md ST-TS-1; RegisterService.md *Shared Context*).
//!
//! Reached by module path only (`ordin_types::domain::register::…`): names such as `Relation` and `Tier`
//! are too general to glob-export beside the rest of the 2C domain.
//!
//! This part holds the core types and the relation catalogue with its checks. The Register Service and
//! the Register Runtime both validate relations against the same constant, so it lives here. For the
//! same reason the rules both tiers share are its submodules: the field checks (`rules`), the filter
//! fields (`query`), the reports (`reports`), the targets and patterns (`planning`) and the read requests and answers (`wire`).

use serde::{Deserialize, Serialize};

use crate::{RegisterId, WorkspaceId};

pub mod planning;
mod planning_reports;
pub mod query;
mod refusal;
pub mod reports;
pub mod rules;
pub mod wire;

pub use refusal::RegisterRefusal;

/// Which of the person's registers a request is for. No type that crosses to a team server holds one.
// spec: ordin-desktop/components/SharedTypes#ST-RG-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "in", rename_all = "snake_case")]
pub enum RegisterAt {
    /// The workspace's main register.
    Main { workspace_id: WorkspaceId },
    /// One the workspace shows beside it; reads only.
    Shown {
        workspace_id: WorkspaceId,
        register: RegisterId,
    },
    /// From Settings, with no workspace.
    Named { register: RegisterId },
}

/// The twelve core types of a register element.
// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum CoreType {
    Application,
    ItComponent,
    BusinessCapability,
    Process,
    Organisation,
    DataObject,
    Interface,
    Provider,
    TechnicalStack,
    Initiative,
    Objective,
    Platform,
}

impl CoreType {
    /// Every core type, in declaration order.
    pub const ALL: [CoreType; 12] = [
        CoreType::Application,
        CoreType::ItComponent,
        CoreType::BusinessCapability,
        CoreType::Process,
        CoreType::Organisation,
        CoreType::DataObject,
        CoreType::Interface,
        CoreType::Provider,
        CoreType::TechnicalStack,
        CoreType::Initiative,
        CoreType::Objective,
        CoreType::Platform,
    ];

    /// The wire name (`it_component`).
    pub const fn as_str(self) -> &'static str {
        match self {
            CoreType::Application => "application",
            CoreType::ItComponent => "it_component",
            CoreType::BusinessCapability => "business_capability",
            CoreType::Process => "process",
            CoreType::Organisation => "organisation",
            CoreType::DataObject => "data_object",
            CoreType::Interface => "interface",
            CoreType::Provider => "provider",
            CoreType::TechnicalStack => "technical_stack",
            CoreType::Initiative => "initiative",
            CoreType::Objective => "objective",
            CoreType::Platform => "platform",
        }
    }
}

use CoreType::{
    Application as App, BusinessCapability as Cap, DataObject as Data, Initiative as Init,
    Interface as Intf, ItComponent as Comp, Objective as Obj, Organisation as Org,
    Platform as Plat, Process as Proc, Provider as Prov, TechnicalStack as Stack,
};

/// The relation catalogue: `(kind, from, to)`, rows 1 to 31 of RegisterService.md *Shared Context*
/// RGS-TP-1 and RGS-TP-16, in that order. A relation is directed from `from` to `to`.
// spec: ordin-desktop/components/SharedTypes#ST-TS-1
// spec: ordin-desktop/components/SharedTypes#ST-TP-2
// spec: ordin-desktop/components/SharedTypes#ST-TP-4
// spec: ordin-desktop/components/RegisterService#RGS-TP-1
pub const RELATION_CATALOGUE: &[(&str, CoreType, CoreType)] = &[
    ("supports", App, Cap),        // 1
    ("uses", App, Comp),           // 2
    ("provided_by", Intf, App),    // 3
    ("consumed_by", Intf, App),    // 4
    ("owns", Org, App),            // 5
    ("changes", Init, App),        // 6
    ("changes", Init, Comp),       // 7
    ("contributes_to", Init, Obj), // 8
    ("replaces", App, App),        // 9
    ("replaces", Comp, Comp),      // 10
    ("depends_on", App, App),      // 11
    ("depends_on", Comp, Comp),    // 12
    ("owns", Org, Comp),           // 13
    ("owns", Org, Proc),           // 14
    ("owns", Org, Data),           // 15
    ("owns", Org, Init),           // 16
    ("provides", Prov, Comp),      // 17
    ("provides", Prov, App),       // 18
    ("groups", Stack, Comp),       // 19
    ("groups", Plat, App),         // 20
    ("supports", App, Proc),       // 21
    ("accesses", App, Data),       // 22
    ("creates", App, Data),        // 23
    ("carries", Intf, Data),       // 24
    ("changes", Init, Cap),        // 25
    ("changes", Init, Proc),       // 26
    ("improves", Obj, Cap),        // 27
    ("changes", Init, Intf),       // 28
    ("changes", Init, Data),       // 29
    ("changes", Init, Plat),       // 30
    ("waits_for", Init, Init),     // 31
];

/// The dependency kinds, and no others: the dependency map and the `dependency_impact` report follow
/// these only. For `depends_on` and `uses` the `from` end depends on the `to` end; for `consumed_by`
/// the `to` end (the consuming application) depends on the `from` end (the interface).
// spec: ordin-desktop/components/SharedTypes#ST-TS-1
pub const DEPENDENCY_KINDS: &[&str] = &["depends_on", "uses", "consumed_by"];

/// The kind that says one initiative starts after another has ended.
pub const WAITS_FOR: &str = "waits_for";

/// Kinds that may never run from an element to itself (SA-RG-17).
const NEVER_SELF: &[&str] = &["replaces", "depends_on"];
/// Kinds of which a `from` element may hold one live relation only (SA-RG-17: one provider per interface).
const ONE_PER_FROM: &[&str] = &["provided_by"];

/// True when the catalogue holds `(kind, from, to)`.
pub fn relation_allowed(kind: &str, from: CoreType, to: CoreType) -> bool {
    RELATION_CATALOGUE
        .iter()
        .any(|(k, f, t)| *k == kind && *f == from && *t == to)
}

/// True when `kind` is a dependency kind.
pub fn is_dependency_kind(kind: &str) -> bool {
    DEPENDENCY_KINDS.contains(&kind)
}

/// Why a relation is refused. The codes are owned by the Register Service (`RGS_`, EH-RG-1); the
/// Register Runtime reports the same refusal under its own code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelationRefusal {
    /// The kind is not in the catalogue for the pair of core types.
    NotAllowed,
    /// The pair is allowed but a cardinality rule of the catalogue is broken.
    Cardinality,
}

impl RelationRefusal {
    pub const fn code(self) -> &'static str {
        match self {
            RelationRefusal::NotAllowed => "RGS_RELATION_NOT_ALLOWED",
            RelationRefusal::Cardinality => "RGS_RELATION_CARDINALITY",
        }
    }
}

/// One end of a proposed relation: the element's id (any comparable form) and its core type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelationEnd<I> {
    pub id: I,
    pub core_type: CoreType,
}

/// A live relation already in the tier, read by the cardinality check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveRelation<'a, I> {
    pub kind: &'a str,
    pub from: I,
    pub to: I,
}

/// Checks a proposed relation against the catalogue and its cardinality rules (RegisterService.md
/// *Shared Context*, "A relation the catalogue does not allow").
///
/// `live` holds the tier's live relations other than the one being written (an update of an existing
/// relation leaves itself out). The order of checks: pair, then self-reference, then duplicate, then
/// one-per-`from`.
// spec: ordin-desktop/components/SharedTypes#ST-TS-1
pub fn check_relation<'a, I, L>(
    kind: &str,
    from: RelationEnd<I>,
    to: RelationEnd<I>,
    live: L,
) -> Result<(), RelationRefusal>
where
    I: PartialEq + Copy + 'a,
    L: IntoIterator<Item = LiveRelation<'a, I>>,
{
    // spec: ordin-desktop/components/RegisterService#RGS-TP-16
    let waits_for_itself = kind == WAITS_FOR && from.id == to.id;
    if waits_for_itself || !relation_allowed(kind, from.core_type, to.core_type) {
        return Err(RelationRefusal::NotAllowed);
    }
    if NEVER_SELF.contains(&kind) && from.id == to.id {
        return Err(RelationRefusal::Cardinality);
    }
    let one_per_from = ONE_PER_FROM.contains(&kind);
    for existing in live {
        if existing.kind != kind || existing.from != from.id {
            continue;
        }
        if existing.to == to.id || one_per_from {
            return Err(RelationRefusal::Cardinality);
        }
    }
    Ok(())
}

// ---- the element and relation model (ST-TS-1; RegisterService.md *Shared Context*) ----

use std::collections::BTreeMap;

use chrono::NaiveDate;

use crate::id::{RegisterChangeId, RegisterItemId};
use crate::time::Timestamp;

/// A shared register revision: at least 1; 0 is never issued.
// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct SharedRevision(pub i64);

/// A team server revision (TeamServer.md).
// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct TeamRevision(pub i64);

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum TeamRole {
    Owner,
    Member,
    Reader,
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum TeamFunction {
    Workspace,
    Memory,
    Knowledge,
    Register,
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ElementStatus {
    Active,
    Archived,
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum LifecyclePhaseName {
    Plan,
    PhaseIn,
    Active,
    PhaseOut,
    EndOfLife,
}

impl LifecyclePhaseName {
    pub const fn as_str(self) -> &'static str {
        match self {
            LifecyclePhaseName::Plan => "plan",
            LifecyclePhaseName::PhaseIn => "phase_in",
            LifecyclePhaseName::Active => "active",
            LifecyclePhaseName::PhaseOut => "phase_out",
            LifecyclePhaseName::EndOfLife => "end_of_life",
        }
    }
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct LifecyclePhase {
    pub phase: LifecyclePhaseName,
    pub start: NaiveDate,
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Criticality {
    #[default]
    None,
    Low,
    Medium,
    High,
    MissionCritical,
}

impl Criticality {
    pub const fn as_str(self) -> &'static str {
        match self {
            Criticality::None => "none",
            Criticality::Low => "low",
            Criticality::Medium => "medium",
            Criticality::High => "high",
            Criticality::MissionCritical => "mission_critical",
        }
    }
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum RadarRing {
    #[default]
    None,
    Adopt,
    Trial,
    Assess,
    Hold,
}

impl RadarRing {
    pub const fn as_str(self) -> &'static str {
        match self {
            RadarRing::None => "none",
            RadarRing::Adopt => "adopt",
            RadarRing::Trial => "trial",
            RadarRing::Assess => "assess",
            RadarRing::Hold => "hold",
        }
    }
    /// Distance from the centre: adopt 1 (innermost) to hold 4; `None` has no place.
    pub const fn distance(self) -> Option<u8> {
        match self {
            RadarRing::None => None,
            RadarRing::Adopt => Some(1),
            RadarRing::Trial => Some(2),
            RadarRing::Assess => Some(3),
            RadarRing::Hold => Some(4),
        }
    }
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum RadarQuadrant {
    #[default]
    None,
    Techniques,
    Tools,
    Platforms,
    LanguagesAndFrameworks,
}

impl RadarQuadrant {
    pub const fn as_str(self) -> &'static str {
        match self {
            RadarQuadrant::None => "none",
            RadarQuadrant::Techniques => "techniques",
            RadarQuadrant::Tools => "tools",
            RadarQuadrant::Platforms => "platforms",
            RadarQuadrant::LanguagesAndFrameworks => "languages_and_frameworks",
        }
    }
}

/// L0 Absent, L1 Initial, L2 Repeatable, L3 Defined, L4 Managed, L5 Optimising; wire `"L0"`..`"L5"`.
// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum MaturityLevel {
    L0,
    L1,
    L2,
    L3,
    L4,
    L5,
}

impl MaturityLevel {
    pub const fn score(self) -> u8 {
        self as u8
    }
    pub fn from_score(score: i64) -> Option<MaturityLevel> {
        [
            MaturityLevel::L0,
            MaturityLevel::L1,
            MaturityLevel::L2,
            MaturityLevel::L3,
            MaturityLevel::L4,
            MaturityLevel::L5,
        ]
        .get(usize::try_from(score).ok()?)
        .copied()
    }
}

/// How well an application fits, for the business or technically; ordered lowest to highest. There is
/// no default: an absent fit means *not assessed* and is never read as poor.
// spec: ordin-desktop/components/SharedTypes#ST-TS-1
// spec: ordin-desktop/phase-1-analysis#SA-RG-19
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum FitLevel {
    Poor,
    Insufficient,
    Adequate,
    Excellent,
}

impl FitLevel {
    /// Every level, lowest first.
    pub const ALL: [FitLevel; 4] = [
        FitLevel::Poor,
        FitLevel::Insufficient,
        FitLevel::Adequate,
        FitLevel::Excellent,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            FitLevel::Poor => "poor",
            FitLevel::Insufficient => "insufficient",
            FitLevel::Adequate => "adequate",
            FitLevel::Excellent => "excellent",
        }
    }
    /// High is adequate or excellent; low is poor or insufficient.
    pub const fn is_high(self) -> bool {
        matches!(self, FitLevel::Adequate | FitLevel::Excellent)
    }
}

/// Where the application portfolio places an application. Computed from the two fits, never stored.
// spec: ordin-desktop/components/SharedTypes#ST-TS-1
// spec: ordin-desktop/phase-1-analysis#SA-RG-20
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum PortfolioQuadrant {
    Invest,
    Migrate,
    Tolerate,
    Eliminate,
}

impl PortfolioQuadrant {
    /// Every quadrant, in the order the `portfolio` report lists them.
    pub const ALL: [PortfolioQuadrant; 4] = [
        PortfolioQuadrant::Invest,
        PortfolioQuadrant::Migrate,
        PortfolioQuadrant::Tolerate,
        PortfolioQuadrant::Eliminate,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            PortfolioQuadrant::Invest => "invest",
            PortfolioQuadrant::Migrate => "migrate",
            PortfolioQuadrant::Tolerate => "tolerate",
            PortfolioQuadrant::Eliminate => "eliminate",
        }
    }
    pub const fn of(business: FitLevel, technical: FitLevel) -> PortfolioQuadrant {
        match (business.is_high(), technical.is_high()) {
            (true, true) => PortfolioQuadrant::Invest,
            (true, false) => PortfolioQuadrant::Migrate,
            (false, true) => PortfolioQuadrant::Tolerate,
            (false, false) => PortfolioQuadrant::Eliminate,
        }
    }
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ExtraFieldKind {
    String,
    Enum,
    Number,
    Date,
    Boolean,
}

/// `^[a-z][a-z0-9_]{0,39}$`.
// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(try_from = "String", into = "String")]
pub struct FieldKey(pub String);

impl FieldKey {
    pub fn is_valid(raw: &str) -> bool {
        let mut chars = raw.chars();
        matches!(chars.next(), Some('a'..='z'))
            && raw.len() <= 40
            && chars.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_'))
    }
}

impl TryFrom<String> for FieldKey {
    type Error = String;
    fn try_from(raw: String) -> Result<Self, Self::Error> {
        if FieldKey::is_valid(&raw) {
            Ok(FieldKey(raw))
        } else {
            Err(format!("field key {raw:?} is not ^[a-z][a-z0-9_]{{0,39}}$"))
        }
    }
}

impl From<FieldKey> for String {
    fn from(key: FieldKey) -> String {
        key.0
    }
}

/// `^[a-z][a-z0-9-]{0,31}$`.
// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(try_from = "String", into = "String")]
pub struct ConnectorName(pub String);

impl ConnectorName {
    pub fn is_valid(raw: &str) -> bool {
        let mut chars = raw.chars();
        matches!(chars.next(), Some('a'..='z'))
            && raw.len() <= 32
            && chars.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '-'))
    }
}

impl TryFrom<String> for ConnectorName {
    type Error = String;
    fn try_from(raw: String) -> Result<Self, Self::Error> {
        if ConnectorName::is_valid(&raw) {
            Ok(ConnectorName(raw))
        } else {
            Err(format!(
                "connector name {raw:?} is not ^[a-z][a-z0-9-]{{0,31}}$"
            ))
        }
    }
}

impl From<ConnectorName> for String {
    fn from(name: ConnectorName) -> String {
        name.0
    }
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct ExtraFieldDecl {
    pub core_type: CoreType,
    pub key: FieldKey,
    pub kind: ExtraFieldKind,
    /// 1–80 characters.
    pub label: String,
    /// 1–50 entries when `kind` is `enum`, else empty.
    #[serde(default)]
    pub enum_values: Vec<String>,
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ExtraValue {
    /// At most 2,000 characters.
    String(String),
    Enum(String),
    /// Finite.
    Number(f64),
    Date(NaiveDate),
    Boolean(bool),
}

impl ExtraValue {
    pub const fn kind(&self) -> ExtraFieldKind {
        match self {
            ExtraValue::String(_) => ExtraFieldKind::String,
            ExtraValue::Enum(_) => ExtraFieldKind::Enum,
            ExtraValue::Number(_) => ExtraFieldKind::Number,
            ExtraValue::Date(_) => ExtraFieldKind::Date,
            ExtraValue::Boolean(_) => ExtraFieldKind::Boolean,
        }
    }
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum DraftState {
    New,
    Clean,
    Edited,
    Deleted,
    Conflicting,
}

impl DraftState {
    pub const fn as_str(self) -> &'static str {
        match self {
            DraftState::New => "new",
            DraftState::Clean => "clean",
            DraftState::Edited => "edited",
            DraftState::Deleted => "deleted",
            DraftState::Conflicting => "conflicting",
        }
    }
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum Provenance {
    #[default]
    Local,
    Shared,
    Connector {
        name: ConnectorName,
    },
}

impl Provenance {
    /// The stored form: `local`, `shared` or `connector:<name>`.
    pub fn stored(&self) -> String {
        match self {
            Provenance::Local => "local".into(),
            Provenance::Shared => "shared".into(),
            Provenance::Connector { name } => format!("connector:{}", name.0),
        }
    }
    pub fn from_stored(raw: &str) -> Option<Provenance> {
        match raw {
            "local" => Some(Provenance::Local),
            "shared" => Some(Provenance::Shared),
            other => other
                .strip_prefix("connector:")
                .and_then(|name| ConnectorName::try_from(name.to_owned()).ok())
                .map(|name| Provenance::Connector { name }),
        }
    }
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    Local,
    Shared,
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct ExternalLink {
    pub connector: ConnectorName,
    /// 1–200 characters.
    pub scope: String,
    /// 1–200 characters.
    pub external_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_revision: Option<String>,
    pub exchanged_at: Timestamp,
}

/// A register element. The planning-view fields are absent on the types that do not have them.
// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct Element {
    pub id: RegisterItemId,
    pub core_type: CoreType,
    /// 1–200 characters.
    pub name: String,
    /// At most 20,000 characters.
    #[serde(default)]
    pub description: String,
    pub status: ElementStatus,
    #[serde(default)]
    pub lifecycle: Vec<LifecyclePhase>,
    /// At most 30, each 1–40 characters.
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtype: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<RegisterItemId>,
    #[serde(default)]
    pub criticality: Criticality,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radar_ring: Option<RadarRing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radar_quadrant: Option<RadarQuadrant>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radar_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maturity_current: Option<MaturityLevel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maturity_target: Option<MaturityLevel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maturity_assessed_on: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maturity_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub business_fit: Option<FitLevel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub technical_fit: Option<FitLevel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit_assessed_on: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<NaiveDate>,
    #[serde(default)]
    pub extra: BTreeMap<FieldKey, ExtraValue>,
    #[serde(default)]
    pub external_links: Vec<ExternalLink>,
    #[serde(default)]
    pub provenance: Provenance,
}

/// A key of [`RELATION_CATALOGUE`].
// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct RelationKind(pub String);

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct Relation {
    pub id: RegisterItemId,
    pub kind: RelationKind,
    pub from: RegisterItemId,
    pub to: RegisterItemId,
    /// At most 2,000 characters.
    #[serde(default)]
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_from: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_to: Option<NaiveDate>,
    #[serde(default)]
    pub extra: BTreeMap<FieldKey, ExtraValue>,
    #[serde(default)]
    pub provenance: Provenance,
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct ItemMeta {
    pub state: DraftState,
    pub base_revision: Option<SharedRevision>,
    pub version: u32,
}

// ---- the register change set (RegisterRuntime.md; copied in RegisterService.md) ----

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum RegisterChange {
    UpsertElement {
        element: Element,
        base: Option<SharedRevision>,
    },
    UpsertRelation {
        relation: Relation,
        base: Option<SharedRevision>,
    },
    Delete {
        id: RegisterItemId,
        base: SharedRevision,
    },
    DeclareField {
        decl: ExtraFieldDecl,
        base: Option<SharedRevision>,
    },
    // spec: ordin-desktop/components/SharedTypes#ST-TP-1
    UpsertPlanning {
        record: planning::PlanningRecord,
        base: Option<SharedRevision>,
    },
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct RegisterChangeSet {
    pub id: RegisterChangeId,
    /// 1–120 characters.
    pub author: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// 1–500 characters.
    pub message: String,
    /// 1–2,000 changes.
    pub changes: Vec<RegisterChange>,
}

// ---- Team server wire types (TeamServer.md *Shared Context*; ST-TS-1) ----

/// One change set sent to a team server: 1 to 2,000 changes of one function.
// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TeamChangeSet {
    pub id: crate::id::TeamChangeSetId,
    pub function: TeamFunction,
    pub workspace_id: Option<crate::id::WorkspaceId>,
    /// 1 to 120 characters: the person's display name as the desktop states it.
    pub author: String,
    /// At most 120 characters.
    pub agent: Option<String>,
    pub changes: Vec<TeamChange>,
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TeamChange {
    pub item_id: crate::id::TeamItemId,
    /// `^[a-z_]{1,40}$`.
    pub item_kind: String,
    /// `None` is a removal.
    pub content: Option<serde_json::Value>,
    pub base: Option<TeamRevision>,
    pub file: Option<TeamFileRef>,
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TeamFileRef {
    pub sha256: crate::num::Sha256Hex,
    pub bytes: u64,
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TeamPullPage {
    pub items: Vec<TeamPulledItem>,
    pub revision: TeamRevision,
    pub next: Option<String>,
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TeamPulledItem {
    pub item_id: crate::id::TeamItemId,
    pub item_kind: String,
    pub workspace_id: Option<crate::id::WorkspaceId>,
    pub content: Option<serde_json::Value>,
    pub revision: TeamRevision,
    pub author: String,
    pub at: Timestamp,
}
