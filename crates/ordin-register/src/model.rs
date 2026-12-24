//! The Register Service's request and answer types (RegisterService.md *Public Interface*).

use chrono::NaiveDate;
use ordin_types::domain::register::{
    CoreType, DraftState, Element, ElementStatus, ExternalLink, ItemMeta, LifecyclePhaseName,
    Relation, RelationKind, SharedRevision, Tier,
};
use ordin_types::time::Timestamp;
use ordin_types::RegisterItemId;
use serde::{Deserialize, Serialize};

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

// SPEC-GAP-1: RegisterService.md and ServiceApi.md SVC-RG-1 name `RelationOut` without its fields.
// It is built here as `ElementOut` is: the relation, its draft meta, the tier and the shared revision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RelationOut {
    pub relation: Relation,
    pub meta: Option<ItemMeta>,
    pub tier: Tier,
    pub revision: Option<SharedRevision>,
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

// SPEC-GAP-2: `ElementDetail` (the answer of `get` and `register.get`) has no fields in the spec. It is
// built here as the element with its meta and every live relation touching it, in both directions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ElementDetail {
    pub element: ElementOut,
    pub relations: Vec<RelationOut>,
}

// SPEC-GAP-3: `HistoryAnswer` has no fields in the spec; Internal Logic 9 gives its rows' content
// (version, body, `recorded_at`, `recorded_to`). It is built from those.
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RegisterStatus {
    pub changes: u32,
    pub conflicts: u32,
    pub team: Option<(String, ordin_types::TeamId)>,
    pub shared_revision: Option<SharedRevision>,
    pub last_pull: Option<Timestamp>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct FieldChoice {
    pub field: String,
    pub choice: Choice,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "choice", rename_all = "snake_case")]
pub enum Choice {
    KeepMine,
    TakeTheirs,
    Edit { value: serde_json::Value },
}

// SPEC-GAP-4: `ElementInput` and `RelationInput` (the inputs of `upsert_element`, `upsert_relation` and
// `register.upsert_*`) have no fields in the spec. They are the element and relation with the id
// optional (absent = create) and no provenance, which the service sets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ElementInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<RegisterItemId>,
    #[serde(flatten)]
    pub fields: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RelationInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<RegisterItemId>,
    #[serde(flatten)]
    pub fields: serde_json::Map<String, serde_json::Value>,
}

// SPEC-GAP-5: `ImportBatch` has no fields in the spec; Internal Logic 13 reads rows that are elements
// or relations, each matched by `(connector, scope, external_id)`. A row is that link with a JSON
// body, read as an element or a relation by `item`. A relation row names its ends by their links.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ImportBatch {
    pub rows: Vec<ImportRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ImportRow {
    pub scope: String,
    pub external_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_revision: Option<String>,
    pub item: ImportItem,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "item", rename_all = "snake_case")]
pub enum ImportItem {
    /// The element's fields; `core_type` is read as text so an unknown type can be rejected.
    Element {
        fields: serde_json::Map<String, serde_json::Value>,
    },
    /// A relation between two linked elements of the same connector and scope.
    Relation {
        kind: String,
        from_external_id: String,
        to_external_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ImportManifest {
    pub created: u32,
    pub updated: u32,
    pub conflicts: Vec<RegisterItemId>,
    pub rejected: Vec<RejectedRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RejectedRow {
    pub index: u32,
    /// `RGS_UNKNOWN_TYPE`, `RGS_UNKNOWN_FIELD` or `RGS_RELATION_NOT_ALLOWED`.
    pub reason: String,
}

// SPEC-GAP-6: `ExportItem` has no fields in the spec; Internal Logic 14 says export returns the chosen
// local items "with their links and the values last exchanged". It is the current body, the links,
// and the body of the version current at the link's last exchange.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ExportItem {
    pub id: RegisterItemId,
    pub body: serde_json::Value,
    pub links: Vec<ExternalLink>,
    pub last_exchanged: Option<serde_json::Value>,
}

/// An agent's permission on the register, per `(workspace_id, agent_instance_id)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegisterAccess {
    None,
    Read,
    ReadAndEdit,
    ReadEditAndAskToPublish,
}

impl RegisterAccess {
    pub(crate) fn stored(self) -> Option<&'static str> {
        match self {
            RegisterAccess::None => None,
            RegisterAccess::Read => Some("read"),
            RegisterAccess::ReadAndEdit => Some("read_and_edit"),
            RegisterAccess::ReadEditAndAskToPublish => Some("read_edit_and_ask_to_publish"),
        }
    }
    pub(crate) fn from_stored(raw: &str) -> RegisterAccess {
        match raw {
            "read" => RegisterAccess::Read,
            "read_and_edit" => RegisterAccess::ReadAndEdit,
            "read_edit_and_ask_to_publish" => RegisterAccess::ReadEditAndAskToPublish,
            _ => RegisterAccess::None,
        }
    }
}

/// A date's end, 23:59:59 UTC, the instant "as of D" reads at (Internal Logic 15).
pub(crate) fn end_of(date: NaiveDate) -> chrono::DateTime<chrono::Utc> {
    date.and_hms_opt(23, 59, 59).unwrap_or_default().and_utc()
}
