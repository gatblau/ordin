//! The register's read requests and answers, the same on both tiers (RegisterService.md and
//! RegisterRuntime.md *Public Interface*).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use super::planning::{PlanningKind, PlanningRecord};
use super::{
    ConnectorName, CoreType, DraftState, Element, ElementStatus, ItemMeta, LifecyclePhaseName,
    RegisterChange, Relation, RelationKind, SharedRevision, Tier,
};
use crate::paging::Page;
use crate::time::Timestamp;
use crate::RegisterItemId;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SearchRequest {
    pub tier: Tier,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default)]
    pub types: Vec<CoreType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<ElementStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<LifecyclePhaseName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// At most 10.
    #[serde(default)]
    pub filters: Vec<Filter>,
    #[serde(default)]
    pub states: Vec<DraftState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    /// 1–200; 0 means the default page size (50).
    #[serde(default)]
    pub limit: u32,
}

impl SearchRequest {
    /// A search of `tier` with nothing narrowed; the base of every report's drill-down.
    pub fn all(tier: Tier) -> SearchRequest {
        SearchRequest {
            tier,
            text: None,
            types: Vec::new(),
            status: None,
            phase: None,
            tag: None,
            filters: Vec::new(),
            states: Vec::new(),
            cursor: None,
            limit: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Filter {
    pub field: String,
    pub op: FilterOp,
    pub value: serde_json::Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterOp {
    Equals,
    OneOf,
    Contains,
    Before,
    After,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct NeighboursRequest {
    pub tier: Tier,
    pub id: RegisterItemId,
    #[serde(default)]
    pub kinds: Vec<RelationKind>,
    pub direction: Direction,
    /// 1–3.
    pub depth: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Out,
    In,
    Both,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ElementOut {
    pub element: Element,
    /// None on the shared tier.
    pub meta: Option<ItemMeta>,
    pub tier: Tier,
    pub revision: Option<SharedRevision>,
}

// The relation, its draft meta, the tier and the shared revision.
// spec: ordin-desktop/components/RegisterService#RGS-WR-1
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RelationOut {
    pub relation: Relation,
    pub meta: Option<ItemMeta>,
    pub tier: Tier,
    pub revision: Option<SharedRevision>,
    /// The other side, on a relation in conflict.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict: Option<ConflictOut>,
}

// The other side of a conflict, for the change set review (ScreensModule.md SM-RG-3).
// spec: ordin-desktop/components/RegisterService#RGS-WR-1
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ConflictOut {
    /// The pulled or imported item; null when it was deleted there.
    pub theirs: serde_json::Value,
    pub theirs_revision: Option<SharedRevision>,
    /// The fields that differ; `resolve` needs a choice for each.
    pub fields: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct NeighboursAnswer {
    pub tier: Tier,
    pub revision: Option<SharedRevision>,
    pub relations: Vec<RelationOut>,
    pub elements: Vec<ElementOut>,
    pub truncated: bool,
}

// The element with its meta and every live relation touching it, in both directions.
// spec: ordin-desktop/components/RegisterService#RGS-WR-1
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ElementDetail {
    pub element: ElementOut,
    pub relations: Vec<RelationOut>,
    /// The other side, on an element in conflict.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict: Option<ConflictOut>,
    /// The other tools the element comes from; always empty on the shared tier.
    // spec: ordin-desktop/components/RegisterService#RGS-CI-9
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<SourceOut>,
}

/// Another tool an element was imported from.
// spec: ordin-desktop/components/RegisterService#RGS-CI-9
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SourceOut {
    pub connector: ConnectorName,
    pub scope: String,
    pub read_at: Timestamp,
    /// The fields whose value there, at the last import, is not the value here.
    pub differs: Vec<SourceDifference>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SourceDifference {
    pub field: String,
    /// The other tool's value, `null` when it is empty there; for `parent` the parent's name.
    pub theirs: serde_json::Value,
}

// The versions of one item.
// spec: ordin-desktop/components/RegisterService#RGS-WR-1
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct HistoryAnswer {
    pub tier: Tier,
    pub id: RegisterItemId,
    pub versions: Vec<HistoryVersion>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct HistoryVersion {
    pub version: u32,
    pub body: serde_json::Value,
    pub recorded_at: Timestamp,
    pub recorded_to: Option<Timestamp>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ReportRequest {
    pub tier: Tier,
    pub key: ReportKey,
    #[serde(default)]
    pub params: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportKey {
    Inventory,
    Completeness,
    Landscape,
    Changes,
    LifecycleHorizon,
    Radar,
    Roadmap,
    MaturityGap,
    DependencyImpact,
    Duplication,
    TechnologyOverlap,
    Portfolio,
    Matrix,
    // spec: ordin-desktop/components/SharedTypes#ST-TP-1
    TargetGap,
    PatternCheck,
    // spec: ordin-desktop/components/SharedTypes#ST-TP-3
    TargetView,
    // spec: ordin-desktop/components/SharedTypes#ST-AP-2
    PrincipleCheck,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ReportAnswer {
    pub tier: Tier,
    pub revision: Option<SharedRevision>,
    pub figures: Vec<Figure>,
    /// True when the report stopped at its row limit.
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Figure {
    pub key: String,
    pub label: String,
    pub value: serde_json::Value,
    pub drill_down: SearchRequest,
}

/// A date's end, 23:59:59 UTC, the instant "as of D" reads at (Internal Logic 15).
pub fn end_of(date: NaiveDate) -> chrono::DateTime<chrono::Utc> {
    date.and_hms_opt(23, 59, 59).unwrap_or_default().and_utc()
}

/// One read of the shared tier (`register_shared.read`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegisterRead {
    Search(SearchRequest),
    Get {
        id: RegisterItemId,
    },
    Neighbours(NeighboursRequest),
    History {
        id: RegisterItemId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<NaiveDate>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<NaiveDate>,
    },
    Report(ReportRequest),
    ListPlanning(ListPlanning),
    GetPlanning {
        id: RegisterItemId,
    },
}

// The tier, always shared, the revision, and the answer of the read asked for in the local tier's own shape.
// spec: ordin-desktop/components/RegisterRuntime#RRT-WR-4
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RegisterReadAnswer {
    pub tier: Tier,
    pub revision: SharedRevision,
    pub answer: RegisterReadOf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegisterReadOf {
    Search(Page<ElementOut>),
    Get(Box<ElementDetail>),
    Neighbours(NeighboursAnswer),
    History(HistoryAnswer),
    Report(ReportAnswer),
    ListPlanning(Page<PlanningOut>),
    GetPlanning(Box<PlanningDetail>),
}

// ---- planning records (RegisterService.md RGS-TP-1 to RGS-TP-14) ----

// spec: ordin-desktop/components/RegisterService#RGS-TP-2
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListPlanning {
    pub tier: Tier,
    pub kind: PlanningKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<RegisterItemId>,
    /// Targets and patterns only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<ElementStatus>,
    /// The local states listed, a deletion not yet published among them; empty lists what is live. A
    /// shared record has no local state, so none is listed there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<DraftState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    /// 1–200; 0 = 50.
    #[serde(default)]
    pub limit: u32,
}

impl ListPlanning {
    /// The status filter is for the two kinds that have a status.
    pub fn check(&self) -> Result<(), super::RegisterRefusal> {
        let has_status = matches!(self.kind, PlanningKind::Target | PlanningKind::Pattern);
        if self.status.is_some() && !has_status {
            return Err(super::RegisterRefusal::FilterFieldUnknown {
                at: "status".into(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PlanningOut {
    pub record: PlanningRecord,
    /// Local tier only.
    pub meta: Option<ItemMeta>,
    pub tier: Tier,
    pub revision: Option<SharedRevision>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PlanningDetail {
    pub record: PlanningOut,
    /// A target's lines, or a pattern's roles, connections, followings and their exceptions.
    pub children: Vec<PlanningOut>,
    /// One entry for each element or relation the record and its children name, and for each other
    /// planning record a principle, an assessment or an exception names.
    pub names: Vec<PlanningName>,
    /// The principles that name this one in their clashes, by name; empty for every other record.
    // spec: ordin-desktop/components/RegisterService#RGS-AP-1
    #[serde(default)]
    pub clashed_by: Vec<ClashedBy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict: Option<ConflictOut>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PlanningName {
    pub id: RegisterItemId,
    pub name: String,
    /// None = a relation, or an element that is gone without a trace.
    pub core_type: Option<CoreType>,
    /// Set when the item is a planning record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planning_kind: Option<PlanningKind>,
    pub gone: bool,
}

/// Another principle that clashes with the one that was read, with its note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ClashedBy {
    pub id: RegisterItemId,
    pub name: String,
    pub note: String,
}

/// One pulled item. A deleted item is a `Delete` change at the revision that deleted it.
// There is no `deleted` field: `RegisterChange::Delete` says it.
// spec: ordin-desktop/components/RegisterRuntime#RRT-WR-5
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SharedItem {
    pub change: RegisterChange,
    pub revision: SharedRevision,
}

impl SharedItem {
    pub fn deleted(&self) -> bool {
        matches!(self.change, RegisterChange::Delete { .. })
    }
}

/// One page of `register_shared.pull`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SharedPullPage {
    pub items: Vec<SharedItem>,
    pub revision: SharedRevision,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}

/// A register change set as it arrives: the changes stay JSON, so that one that breaks a rule is
/// answered with its item and the rule (`RRT_INVALID`), not as an unreadable request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct SharedChangeSet {
    pub id: crate::RegisterChangeId,
    /// 1–120 characters.
    pub author: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// 1–500 characters.
    pub message: String,
    /// 1–2,000 changes, each a `RegisterChange`.
    pub changes: Vec<serde_json::Value>,
}
