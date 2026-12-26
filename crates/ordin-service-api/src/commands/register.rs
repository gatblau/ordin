//! The `register` group (ServiceApi.md SVC-RG-1; RegisterService.md *Public Interface*): the inputs and
//! results of its seventeen rows, restated here with their schemas, since this crate depends on no
//! module crate. The element model is the shared one of `ordin_types::domain::register`. Compiled only
//! with the `register` switch, so a build without it has no `register.*` row (SVC-RG-1).

use ordin_types::domain::register::{
    CoreType, DraftState, Element, ElementStatus, ItemMeta, LifecyclePhaseName, Relation,
    RelationKind, SharedRevision, Tier,
};
use ordin_types::time::Timestamp;
use ordin_types::{
    AgentInstanceId, ApprovalId, BackendId, ProposedDeletionId, RegisterItemId, TeamId, WorkspaceId,
};
use serde::{Deserialize, Serialize};

use super::rules;
use crate::api::{CommandInput, InputRejection};

pub use ordin_types::domain::register::ExtraFieldDecl;

// ---- inputs ----

/// `register.search`.
// spec: ordin-desktop/components/ServiceApi#SVC-RG-1
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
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
    #[serde(default)]
    pub filters: Vec<Filter>,
    #[serde(default)]
    pub states: Vec<DraftState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    #[serde(default)]
    pub limit: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct Filter {
    pub field: String,
    pub op: FilterOp,
    pub value: serde_json::Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FilterOp {
    Equals,
    OneOf,
    Contains,
    Before,
    After,
}

/// Text at most 200 characters, at most 10 filters, `limit` 0 (the default page) to 200.
impl CommandInput for SearchRequest {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::opt_text(&self.text, 0, 200, "/text")?;
        rules::count(&self.filters, 0, 10, "/filters")?;
        rules::range(self.limit, 0, 200, "/limit")?;
        rules::cursor_text(&self.cursor, "/cursor")
    }
}

/// `register.get`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct RegisterItemInput {
    pub tier: Tier,
    pub id: RegisterItemId,
}

impl CommandInput for RegisterItemInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `register.neighbours`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct NeighboursRequest {
    pub tier: Tier,
    pub id: RegisterItemId,
    #[serde(default)]
    pub kinds: Vec<RelationKind>,
    pub direction: Direction,
    pub depth: u8,
}

/// Named `RelationDirection` in the schema: the base types already hold a `Direction` (text direction).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "RelationDirection")]
pub enum Direction {
    Out,
    In,
    Both,
}

impl CommandInput for NeighboursRequest {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::range(self.depth, 1, 3, "/depth")
    }
}

/// `register.history`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct HistoryInput {
    pub tier: Tier,
    pub id: RegisterItemId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<chrono::NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<chrono::NaiveDate>,
}

impl CommandInput for HistoryInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        match (self.from, self.to) {
            (Some(from), Some(to)) if to < from => Err(rules::reject("/to")),
            _ => Ok(()),
        }
    }
}

/// `register.report`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct ReportRequest {
    pub tier: Tier,
    pub key: ReportKey,
    #[serde(default)]
    pub params: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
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
}

impl CommandInput for ReportRequest {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `register.upsert_element`: the element's fields with `id` absent to create (RegisterService.md
/// SPEC-GAP-4 in `crates/ordin-register`).
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct UpsertElementInput {
    pub element: serde_json::Map<String, serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<u32>,
}

impl CommandInput for UpsertElementInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::opt_range(self.base, 1, u32::MAX, "/base")
    }
}

/// `register.upsert_relation`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct UpsertRelationInput {
    pub relation: serde_json::Map<String, serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<u32>,
}

impl CommandInput for UpsertRelationInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::opt_range(self.base, 1, u32::MAX, "/base")
    }
}

/// `register.delete`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct RegisterIdInput {
    pub id: RegisterItemId,
}

impl CommandInput for RegisterIdInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `register.declare_field`: label 1–80 characters; 1–50 values for an enum, none otherwise.
impl CommandInput for ExtraFieldDecl {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::text(&self.label, 1, 80, "/label")?;
        if matches!(
            self.kind,
            ordin_types::domain::register::ExtraFieldKind::Enum
        ) {
            rules::count(&self.enum_values, 1, 50, "/enum_values")
        } else {
            rules::count(&self.enum_values, 0, 0, "/enum_values")
        }
    }
}

/// `register.resolve`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct ResolveInput {
    pub id: RegisterItemId,
    pub choices: Vec<FieldChoice>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct FieldChoice {
    pub field: String,
    pub choice: Choice,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "choice", rename_all = "snake_case")]
pub enum Choice {
    KeepMine,
    TakeTheirs,
    Edit { value: serde_json::Value },
}

impl CommandInput for ResolveInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::count(&self.choices, 1, 200, "/choices")
    }
}

/// `register.connect_team`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct ConnectTeamInput {
    pub backend: BackendId,
    pub team_id: TeamId,
}

impl CommandInput for ConnectTeamInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `register.publish`: `items` absent publishes every local change; message 1–500 characters.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct PublishRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<RegisterItemId>>,
    pub message: String,
}

impl CommandInput for PublishRequest {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::text(&self.message, 1, 500, "/message")
    }
}

/// `register.set_access`: `level` null removes the agent's access.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct SetAccessInput {
    pub workspace_id: WorkspaceId,
    pub agent_instance_id: AgentInstanceId,
    pub level: Option<AccessLevel>,
}

/// `register.access`.
// spec: ordin-desktop/components/ServiceApi#SVC-RG-2
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct AccessInput {
    pub workspace_id: WorkspaceId,
    pub agent_instance_id: AgentInstanceId,
}

impl CommandInput for AccessInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// The answer of `register.access`; `level` null is no access.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct AgentAccess {
    pub level: Option<AccessLevel>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AccessLevel {
    Read,
    ReadAndEdit,
    ReadEditAndAskToPublish,
}

impl CommandInput for SetAccessInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `register.confirm_deletion`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct ConfirmDeletionInput {
    pub id: ProposedDeletionId,
    pub confirm: bool,
}

impl CommandInput for ConfirmDeletionInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

// ---- results ----

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ElementOut {
    pub element: Element,
    pub meta: Option<ItemMeta>,
    pub tier: Tier,
    pub revision: Option<SharedRevision>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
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

/// The other side of an item in conflict, with the fields `register.resolve` needs a choice for.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ConflictOut {
    /// Null when the item was deleted there; the one field is then `deleted`.
    pub theirs: serde_json::Value,
    pub theirs_revision: Option<SharedRevision>,
    pub fields: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ElementPage {
    pub items: Vec<ElementOut>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ElementDetail {
    pub element: ElementOut,
    pub relations: Vec<RelationOut>,
    /// The other side, on an element in conflict.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict: Option<ConflictOut>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct NeighboursAnswer {
    pub tier: Tier,
    pub revision: Option<SharedRevision>,
    pub relations: Vec<RelationOut>,
    pub elements: Vec<ElementOut>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct HistoryAnswer {
    pub tier: Tier,
    pub id: RegisterItemId,
    pub versions: Vec<HistoryVersion>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct HistoryVersion {
    pub version: u32,
    pub body: serde_json::Value,
    pub recorded_at: Timestamp,
    pub recorded_to: Option<Timestamp>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ReportAnswer {
    pub tier: Tier,
    pub revision: Option<SharedRevision>,
    pub figures: Vec<Figure>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct Figure {
    pub key: String,
    pub label: String,
    pub value: serde_json::Value,
    pub drill_down: SearchRequest,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct RegisterStatus {
    pub changes: u32,
    pub conflicts: u32,
    pub team: Option<(String, TeamId)>,
    pub shared_revision: Option<SharedRevision>,
    pub last_pull: Option<Timestamp>,
    /// A revision another desktop published after the last pull.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub newer_revision: Option<SharedRevision>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum PublishOutcome {
    Published {
        revision: SharedRevision,
        items: u32,
    },
    AwaitingApproval {
        approval_id: ApprovalId,
    },
    Refused {
        conflicts: Vec<RegisterItemId>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct PullOutcome {
    pub updated: u32,
    pub new_conflicts: u32,
    pub revision: SharedRevision,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_limits() {
        let mut s: SearchRequest =
            serde_json::from_value(serde_json::json!({"tier": "local"})).unwrap();
        assert!(s.check().is_ok());
        s.limit = 201;
        assert_eq!(s.check().unwrap_err().at, "/input/limit");
        let mut n: NeighboursRequest = serde_json::from_value(serde_json::json!({
            "tier": "local", "id": RegisterItemId::new(), "direction": "out", "depth": 4
        }))
        .unwrap();
        assert_eq!(n.check().unwrap_err().at, "/input/depth");
        let mut p = PublishRequest {
            items: None,
            message: String::new(),
        };
        assert_eq!(p.check().unwrap_err().at, "/input/message");
    }
}
