//! The `register` group (ServiceApi.md SVC-RG-1; RegisterService.md *Public Interface*): the inputs and
//! results of its forty-nine rows, restated here with their schemas, since this crate depends on no
//! module crate. The element model is the shared one of `ordin_types::domain::register`. Compiled only
//! with the `register` switch, so a build without it has no `register.*` row (SVC-RG-1).

use ordin_types::domain::register::planning::{PlanningKind, PlanningRecord};
use ordin_types::domain::register::{
    ConnectorName, CoreType, DraftState, Element, ElementStatus, FieldKey, FolderPlace, ItemMeta,
    LifecyclePhaseName, PublishProblem, RegisterAt, Relation, RelationKind, SharedAccess,
    SharedPlace, SharedRevision, Tier,
};
use ordin_types::time::Timestamp;
use ordin_types::{
    AgentInstanceId, ApprovalId, BackendId, ProposedDeletionId, RegisterId, RegisterItemId, TeamId,
    WorkspaceId,
};
use serde::{Deserialize, Serialize};

use super::rules;
use crate::api::{CommandInput, InputRejection};

pub use ordin_types::domain::register::{ExtraFieldDecl, LeftOutItem};

// ---- inputs ----

/// `register.status`, `declarations`, `pull`, `read_import`, `leanix_choices`, `field_use`, `stop_sharing`, `check_shared`
/// and `left_out`: which register, and no more.
// spec: ordin-desktop/components/ServiceApi#SVC-RG-7
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct RegisterAtInput {
    pub at: RegisterAt,
}

impl CommandInput for RegisterAtInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `register.search`.
// spec: ordin-desktop/components/ServiceApi#SVC-RG-1
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct SearchInput {
    pub at: RegisterAt,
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

/// The search behind a figure of a report; the screen adds the register it was read from.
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
impl CommandInput for SearchInput {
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
    pub at: RegisterAt,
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
    pub at: RegisterAt,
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
    pub at: RegisterAt,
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
    pub at: RegisterAt,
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
    TargetGap,
    PatternCheck,
    TargetView,
    // spec: ordin-desktop/components/ServiceApi#SVC-RG-9
    PrincipleCheck,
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
    pub at: RegisterAt,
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
    pub at: RegisterAt,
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
    pub at: RegisterAt,
    pub id: RegisterItemId,
}

impl CommandInput for RegisterIdInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `register.declare_field`: label 1–80 characters; 1–50 values for an enum, none otherwise.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct DeclareFieldInput {
    pub at: RegisterAt,
    pub field: ExtraFieldDecl,
}

impl CommandInput for DeclareFieldInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        let field = &self.field;
        rules::text(&field.label, 1, 80, "/field/label")?;
        let values = match field.kind {
            ordin_types::domain::register::ExtraFieldKind::Enum => (1, 50),
            _ => (0, 0),
        };
        rules::count(&field.enum_values, values.0, values.1, "/field/enum_values")
    }
}

/// `register.resolve`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct ResolveInput {
    pub at: RegisterAt,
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

// ---- planning records (SVC-RG-3) ----

/// `register.list_planning`: `limit` 0 (the default page) to 200.
// spec: ordin-desktop/components/ServiceApi#SVC-RG-3
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct ListPlanningInput {
    pub at: RegisterAt,
    pub tier: Tier,
    pub kind: PlanningKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<RegisterItemId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<ElementStatus>,
    /// The local states listed, a deletion not yet published among them; absent lists what is live.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<DraftState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    #[serde(default)]
    pub limit: u32,
}

impl CommandInput for ListPlanningInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::count(&self.states, 0, 5, "/states")?;
        rules::range(self.limit, 0, 200, "/limit")?;
        rules::cursor_text(&self.cursor, "/cursor")
    }
}

/// `register.upsert_planning`: the record's fields with its `kind`, `id` absent to create. There is no
/// field for who asks: the person does.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct UpsertPlanningInput {
    pub at: RegisterAt,
    pub record: serde_json::Map<String, serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<u32>,
}

impl CommandInput for UpsertPlanningInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::opt_range(self.base, 1, u32::MAX, "/base")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct PlanningOut {
    pub record: PlanningRecord,
    pub meta: Option<ItemMeta>,
    pub tier: Tier,
    pub revision: Option<SharedRevision>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct PlanningPage {
    pub items: Vec<PlanningOut>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct PlanningDetail {
    pub record: PlanningOut,
    /// A target's lines, a pattern's roles, followings and their exceptions, or a principle's exceptions.
    pub children: Vec<PlanningOut>,
    pub names: Vec<PlanningName>,
    /// The principles that name this one in their clashes, by name; empty for every other record.
    // spec: ordin-desktop/components/ServiceApi#SVC-RG-9
    pub clashed_by: Vec<ClashedBy>,
    /// The other side, on a record in conflict.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict: Option<ConflictOut>,
}

/// Another principle that clashes with the one that was read, with its note.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ClashedBy {
    pub id: RegisterItemId,
    pub name: String,
    pub note: String,
}

/// What an item that a planning record names is called.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct PlanningName {
    pub id: RegisterItemId,
    pub name: String,
    /// Null for a relation and for a planning record.
    pub core_type: Option<CoreType>,
    /// Set when the item is a planning record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planning_kind: Option<PlanningKind>,
    /// True when the item is deleted.
    pub gone: bool,
}

/// `register.connect_team`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct ConnectTeamInput {
    pub at: RegisterAt,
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
    pub at: RegisterAt,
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
    pub at: RegisterAt,
    pub id: ProposedDeletionId,
    pub confirm: bool,
}

impl CommandInput for ConfirmDeletionInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

// ---- named registers (SVC-RG-8) ----

/// `register.create`: the name's rules are the service's (`RGS_CORE_FIELD_VALUE`).
// spec: ordin-desktop/components/ServiceApi#SVC-RG-8
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct RegisterCreateInput {
    pub name: String,
    /// The workspace whose main register it becomes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_of: Option<WorkspaceId>,
}

impl CommandInput for RegisterCreateInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `register.rename`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct RegisterRenameInput {
    pub register: RegisterId,
    pub name: String,
}

impl CommandInput for RegisterRenameInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `register.contents`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct RegisterContentsInput {
    pub register: RegisterId,
}

impl CommandInput for RegisterContentsInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `register.delete_register`: `expect` is what the person was shown.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct DeleteRegisterInput {
    pub register: RegisterId,
    pub expect: RegisterContents,
}

impl CommandInput for DeleteRegisterInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `register.workspace`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspaceRegistersInput {
    pub workspace_id: WorkspaceId,
}

impl CommandInput for WorkspaceRegistersInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `register.set_workspace`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct SetWorkspaceRegistersInput {
    pub workspace_id: WorkspaceId,
    pub main: RegisterId,
}

impl CommandInput for SetWorkspaceRegistersInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `register.copy`: from any other register into the workspace's own.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct CopyInput {
    pub workspace_id: WorkspaceId,
    pub from: RegisterId,
    /// 1–100 items.
    pub what: Vec<CopyWhat>,
}

impl CommandInput for CopyInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CopyWhat {
    Element(RegisterItemId),
    Pattern(RegisterItemId),
    // spec: ordin-desktop/components/ServiceApi#SVC-RG-9
    Principle(RegisterItemId),
}

/// One of the person's registers.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct RegisterSummary {
    pub id: RegisterId,
    pub name: String,
    pub elements: u32,
    pub team: Option<(BackendId, TeamId)>,
    /// Where it is shared, as "acme/architecture › architecture-register".
    // spec: ordin-desktop/components/ServiceApi#SVC-RG-13
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<String>,
    pub main_of: Vec<WorkspaceId>,
}

/// What deleting a register would delete, and who uses it.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct RegisterContents {
    pub elements: u32,
    pub relations: u32,
    pub planning: u32,
    pub fields: u32,
    pub unpublished: u32,
    pub main_of: Vec<WorkspaceId>,
}

/// The register a workspace uses; `main` null is a workspace that has not chosen.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct WorkspaceRegisters {
    pub main: Option<RegisterName>,
}

/// A register's id and name.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct RegisterName {
    pub id: RegisterId,
    pub name: String,
}

/// The copies in the order asked for, the number of items written, and what was left out.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct Copied {
    pub ids: Vec<RegisterItemId>,
    pub items: u32,
    pub left_out: Vec<LeftOut>,
}

/// Something that belongs to the other register.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct LeftOut {
    /// The name of the item it was left out of.
    pub on: String,
    pub what: LeftOutWhat,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LeftOutWhat {
    Field { label: String },
    Approved { name: String },
    Family { name: String },
    Parent { name: String },
    Objective { name: String },
    Pattern { name: String },
    Initiative { name: String },
    Clash { name: String },
    Assessments { count: u32 },
    Exceptions { count: u32 },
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
    /// The other tools the element comes from; always empty on the shared tier.
    // spec: ordin-desktop/components/ServiceApi#SVC-CI-1
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<SourceOut>,
}

/// Another tool an element was imported from.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct SourceOut {
    pub connector: ConnectorName,
    pub scope: String,
    pub read_at: Timestamp,
    /// The fields whose value there, at the last import, is not the value here.
    pub differs: Vec<SourceDifference>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct SourceDifference {
    pub field: String,
    /// The other tool's value, null when it is empty there; for `parent` the parent's name.
    pub theirs: serde_json::Value,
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
    /// The folder of a repository it is shared through.
    // spec: ordin-desktop/components/ServiceApi#SVC-RG-13
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<SharedPlace>,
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
        /// The chosen items that break a rule against the newest shared register.
        // spec: ordin-desktop/components/ServiceApi#SVC-RG-13
        #[serde(default)]
        problems: Vec<PublishProblem>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct PullOutcome {
    pub updated: u32,
    pub new_conflicts: u32,
    pub revision: SharedRevision,
    /// Items of the shared register that could not be taken.
    // spec: ordin-desktop/components/ServiceApi#SVC-RG-13
    #[serde(default)]
    pub left_out: u32,
}

// ---- a register shared through a repository ----

/// 1–2,048 bytes with no control character.
fn address(raw: &str) -> Result<(), InputRejection> {
    if (1..=2_048).contains(&raw.len()) && !raw.chars().any(char::is_control) {
        Ok(())
    } else {
        Err(rules::reject("/address"))
    }
}

/// `register.look_at_folder`.
// spec: ordin-desktop/components/ServiceApi#SVC-RG-13
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct LookAtFolderInput {
    /// The address of a repository.
    pub address: String,
}

impl CommandInput for LookAtFolderInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        address(&self.address)
    }
}

/// `register.connect_folder`.
// spec: ordin-desktop/components/ServiceApi#SVC-RG-13
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct ConnectFolderInput {
    pub at: RegisterAt,
    pub address: String,
    /// The team workspaces that name the register, so that a colleague is offered it; 0–50.
    pub offer_in: Vec<WorkspaceId>,
}

impl CommandInput for ConnectFolderInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        address(&self.address)?;
        if self.offer_in.len() > 50 {
            return Err(rules::reject("/offer_in"));
        }
        Ok(())
    }
}

/// `register.open_shared`.
// spec: ordin-desktop/components/ServiceApi#SVC-RG-13
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct OpenSharedInput {
    pub workspace_id: WorkspaceId,
    pub address: String,
}

impl CommandInput for OpenSharedInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        address(&self.address)
    }
}

/// What is at an address, before anything is connected.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct FolderLook {
    pub place: FolderPlace,
    /// "acme/architecture › architecture-register".
    pub label: String,
    pub access: SharedAccess,
    /// The register that is there; null when the folder holds none.
    pub holds: Option<FolderHolds>,
    /// The register of this computer that has the place.
    pub used_by: Option<RegisterSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct FolderHolds {
    pub shared_id: uuid::Uuid,
    pub name: String,
    pub items: u32,
}

/// `team_knowledge.accept_register` and `team_knowledge.decline_register`.
// spec: ordin-desktop/components/ServiceApi#SVC-RG-13
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct TeamRegisterInput {
    pub ws: WorkspaceId,
}

impl CommandInput for TeamRegisterInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

// ---- the register file, deleting many, extra fields and the PDF ----

/// `register.export`: `file_name` as in `files.save_export`, without its ending.
// spec: ordin-desktop/components/ServiceApi#SVC-RG-5
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct RegisterExportInput {
    pub at: RegisterAt,
    pub file_name: String,
}

impl CommandInput for RegisterExportInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::file_name(&self.file_name, "/file_name")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct RegisterExported {
    pub saved_path: String,
    pub items: u32,
}

/// What importing a register file would do.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ImportPreview {
    pub import_id: uuid::Uuid,
    /// The register the file was made of; none in a file made before registers had names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub register_name: Option<String>,
    pub made_at: Timestamp,
    pub added: u32,
    pub changed: u32,
    pub same: u32,
    /// The first 500 added or changed, by kind then name.
    pub rows: Vec<ImportRowOut>,
    /// The first 500.
    pub refused: Vec<ImportRefusal>,
    pub refused_total: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ImportRowOut {
    pub id: RegisterItemId,
    pub item_kind: String,
    pub name: String,
    pub change: ImportChange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ImportChange {
    Added,
    Changed,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ImportRefusal {
    pub id: RegisterItemId,
    pub name: String,
    /// An `RGS_` code.
    pub reason: String,
}

/// `register.apply_import`; without `update`, only what is not here is imported.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct ApplyImportInput {
    pub at: RegisterAt,
    pub import_id: uuid::Uuid,
    pub update: bool,
}

impl CommandInput for ApplyImportInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ImportDone {
    pub added: u32,
    pub changed: u32,
}

// ---- the import from LeanIX (LeanixImport.md, RegisterService.md RGS-CI-2) ----

/// The items in one list of picks.
const PICKS_MAX: usize = 500;
/// The types one read brings in.
const LEANIX_TYPES_MAX: usize = 12;

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct LeanixChoices {
    /// The LeanIX workspace's name; null when LeanIX is not connected.
    pub workspace: Option<String>,
    pub needs_sign_in: bool,
    pub types: Vec<TypeChoice>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct TypeChoice {
    pub core_type: CoreType,
    pub chosen: bool,
}

/// `register.leanix_read`.
// spec: ordin-desktop/components/ServiceApi#SVC-CI-1
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct LeanixReadInput {
    pub at: RegisterAt,
    /// At most 12.
    pub types: Vec<CoreType>,
}

impl CommandInput for LeanixReadInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::count(&self.types, 0, LEANIX_TYPES_MAX, "/types")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct LeanixProgress {
    pub core_type: CoreType,
    pub read: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct LeanixPreview {
    pub preview: ConnectorPreview,
    /// At most 100.
    pub not_brought: Vec<NotBrought>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct NotBrought {
    pub why: NotBroughtWhy,
    /// A type, a relation or a field as LeanIX names it.
    pub name: String,
    /// 0 means that it was not counted.
    pub count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotBroughtWhy {
    TypeNotInLeanix,
    TypeHasNoPlace,
    RelationHasNoPlace,
    ParentHasNoPlace,
    OtherEndNotHere,
    ValueUnknown,
    Shortened,
}

/// What importing from another tool would do. Each list holds the first 500.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ConnectorPreview {
    pub import_id: uuid::Uuid,
    pub connector: ConnectorName,
    pub scope: String,
    pub read_at: Timestamp,
    pub added: u32,
    pub changed: u32,
    pub same: u32,
    /// Added or changed, by kind then name.
    pub rows: Vec<ImportRowOut>,
    pub conflicts: Vec<FieldConflict>,
    pub conflicts_total: u32,
    /// Elements first.
    pub gone: Vec<LinkedItem>,
    pub gone_elements: u32,
    pub gone_relations: u32,
    /// The relations that go with the gone elements and are not in `gone`.
    pub gone_with: u32,
    pub deleted_here: Vec<LinkedItem>,
    pub deleted_here_total: u32,
    pub refused: Vec<ConnectorRefusal>,
    pub refused_total: u32,
    /// Added elements with the type and name of an element that is here already.
    pub same_name: u32,
}

/// A field that was changed here and in the other tool. The values of `parent` are the parents' names.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct FieldConflict {
    pub id: RegisterItemId,
    pub name: String,
    pub field: String,
    pub mine: serde_json::Value,
    pub theirs: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct LinkedItem {
    pub id: RegisterItemId,
    pub item_kind: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ConnectorRefusal {
    pub external_id: String,
    pub name: String,
    /// An `RGS_` code.
    pub reason: String,
}

/// `register.leanix_apply`.
// spec: ordin-desktop/components/ServiceApi#SVC-CI-1
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct LeanixApplyInput {
    pub at: RegisterAt,
    pub import_id: uuid::Uuid,
    pub picks: ConnectorPicks,
}

impl CommandInput for LeanixApplyInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        if let PickedFields::These(these) = &self.picks.take_theirs {
            rules::count(these, 1, PICKS_MAX, "/picks/take_theirs/these")?;
        }
        if let PickedItems::These(these) = &self.picks.delete_gone {
            rules::count(these, 1, PICKS_MAX, "/picks/delete_gone/these")?;
        }
        if let PickedItems::These(these) = &self.picks.bring_back {
            rules::count(these, 1, PICKS_MAX, "/picks/bring_back/these")?;
        }
        Ok(())
    }
}

/// What the person chose in a preview.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct ConnectorPicks {
    /// The conflicts in which the other tool's value is taken.
    pub take_theirs: PickedFields,
    pub delete_gone: PickedItems,
    pub bring_back: PickedItems,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PickedItems {
    None,
    All,
    /// 1–500.
    These(Vec<RegisterItemId>),
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PickedFields {
    None,
    All,
    /// 1–500: the item and the field.
    These(Vec<(RegisterItemId, String)>),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ConnectorDone {
    pub added: u32,
    pub changed: u32,
    /// Conflicts in which the value here stayed.
    pub kept: u32,
    pub deleted: u32,
    pub brought_back: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "scope", rename_all = "snake_case")]
pub enum DeleteWhat {
    /// 1–2,000 ids.
    Items {
        ids: Vec<RegisterItemId>,
    },
    Kinds {
        types: Vec<CoreType>,
        targets: bool,
        patterns: bool,
        // spec: ordin-desktop/components/ServiceApi#SVC-RG-9
        principles: bool,
    },
    Everything,
}

impl DeleteWhat {
    fn limits(&self) -> Result<(), InputRejection> {
        match self {
            DeleteWhat::Items { ids } => rules::count(ids, 1, 2_000, "/what/ids"),
            DeleteWhat::Kinds { .. } | DeleteWhat::Everything => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct DeleteCount {
    pub elements: u32,
    pub relations: u32,
    pub planning: u32,
    pub fields: u32,
}

/// `register.count_deletion`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct CountDeletionInput {
    pub at: RegisterAt,
    pub what: DeleteWhat,
}

impl CommandInput for CountDeletionInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        self.what.limits()
    }
}

/// `register.delete_many`: `expect` is what the person was shown.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct DeleteManyInput {
    pub at: RegisterAt,
    pub what: DeleteWhat,
    pub expect: DeleteCount,
}

impl CommandInput for DeleteManyInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        self.what.limits()
    }
}

/// A declared extra field with the number of elements that hold a value for it.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct FieldUse {
    pub decl: ExtraFieldDecl,
    pub elements: u32,
}

/// `register.remove_field`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct RemoveFieldInput {
    pub at: RegisterAt,
    pub core_type: CoreType,
    pub key: FieldKey,
}

impl CommandInput for RemoveFieldInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `register.save_pdf`: the document as the screen draws it, in the person's language.
// spec: ordin-desktop/components/ServiceApi#SVC-RG-6
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct SavePdfInput {
    pub at: RegisterAt,
    pub file_name: String,
    pub document: RegisterDocument,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct RegisterDocument {
    pub title: String,
    pub as_of: String,
    pub sections: Vec<DocSection>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct DocSection {
    pub heading: String,
    pub parts: Vec<DocPart>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "part", rename_all = "snake_case")]
pub enum DocPart {
    Text {
        text: String,
    },
    Table {
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Drawing {
        width: f32,
        height: f32,
        shapes: Vec<DocShape>,
        /// The drawing in words.
        says: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum DocShape {
    Box {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        form: BoxForm,
        tone: Tone,
        dashed: bool,
        lines: Vec<String>,
    },
    Line {
        points: Vec<(f32, f32)>,
        style: LineStyle,
        arrow: bool,
        tone: Tone,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
    },
    Words {
        x: f32,
        y: f32,
        size: f32,
        bold: bool,
        text: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BoxForm {
    Square,
    Rounded,
    Drum,
    Pipe,
    Hexagon,
    Shield,
    Cloud,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Plain,
    Main,
    Good,
    Waiting,
    Danger,
    Quiet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LineStyle {
    Solid,
    Dashed,
    Dotted,
    Double,
}

/// The largest width or height of a drawing.
const DRAWING_MAX: f32 = 20_000.0;

impl CommandInput for SavePdfInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::file_name(&self.file_name, "/file_name")?;
        let document = &self.document;
        rules::text(&document.title, 1, 200, "/document/title")?;
        rules::text(&document.as_of, 0, 200, "/document/as_of")?;
        rules::count(&document.sections, 1, 500, "/document/sections")?;
        for (n, section) in document.sections.iter().enumerate() {
            let at = format!("/document/sections/{n}");
            rules::text(&section.heading, 1, 200, &format!("{at}/heading"))?;
            rules::count(&section.parts, 1, 20, &format!("{at}/parts"))?;
            for (n, part) in section.parts.iter().enumerate() {
                part.limits(&format!("{at}/parts/{n}"))?;
            }
        }
        Ok(())
    }
}

/// `text` of at most `max` characters; line breaks and tabs are allowed.
fn long_text(text: &str, min: usize, max: usize, at: &str) -> Result<(), InputRejection> {
    if (min..=max).contains(&text.chars().count()) {
        Ok(())
    } else {
        Err(rules::reject(at))
    }
}

impl DocPart {
    fn limits(&self, at: &str) -> Result<(), InputRejection> {
        match self {
            DocPart::Text { text } => long_text(text, 1, 20_000, &format!("{at}/text")),
            DocPart::Table { columns, rows } => {
                rules::count(columns, 1, 12, &format!("{at}/columns"))?;
                rules::count(rows, 0, 5_000, &format!("{at}/rows"))?;
                let fits = |cells: &[String]| cells.iter().all(|c| c.chars().count() <= 500);
                if !fits(columns) {
                    return Err(rules::reject(&format!("{at}/columns")));
                }
                match rows
                    .iter()
                    .position(|row| row.len() != columns.len() || !fits(row))
                {
                    Some(n) => Err(rules::reject(&format!("{at}/rows/{n}"))),
                    None => Ok(()),
                }
            }
            DocPart::Drawing {
                width,
                height,
                shapes,
                says,
            } => {
                for (side, name) in [(width, "width"), (height, "height")] {
                    rules::range(*side, 1.0, DRAWING_MAX, &format!("{at}/{name}"))?;
                }
                rules::count(shapes, 1, 5_000, &format!("{at}/shapes"))?;
                long_text(says, 1, 2_000, &format!("{at}/says"))?;
                match shapes.iter().position(|s| !s.fits(*width, *height)) {
                    Some(n) => Err(rules::reject(&format!("{at}/shapes/{n}"))),
                    None => Ok(()),
                }
            }
        }
    }
}

impl DocShape {
    /// Whether the shape keeps to its limits and lies within a drawing of `width` by `height`.
    fn fits(&self, width: f32, height: f32) -> bool {
        let inside = |x: f32, y: f32| (0.0..=width).contains(&x) && (0.0..=height).contains(&y);
        let short = |text: &str, max: usize| text.chars().count() <= max;
        match self {
            DocShape::Box {
                x,
                y,
                width: w,
                height: h,
                lines,
                ..
            } => {
                *w >= 0.0
                    && *h >= 0.0
                    && inside(*x, *y)
                    && inside(x + w, y + h)
                    && lines.len() <= 4
                    && lines.iter().all(|line| short(line, 200))
            }
            DocShape::Line { points, label, .. } => {
                (2..=20).contains(&points.len())
                    && points.iter().all(|(x, y)| inside(*x, *y))
                    && label.as_deref().is_none_or(|l| short(l, 80))
            }
            DocShape::Words {
                x, y, size, text, ..
            } => {
                inside(*x, *y)
                    && (6.0..=24.0).contains(size)
                    && !text.is_empty()
                    && short(text, 200)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at_main() -> RegisterAt {
        RegisterAt::Main {
            workspace_id: WorkspaceId::new(),
        }
    }

    // Scenario: Error path — no register is named
    // spec: ordin-desktop/components/ServiceApi#SVC-RG-7
    #[test]
    fn a_command_names_its_register() {
        use serde_json::json;
        let read = |input: serde_json::Value| serde_json::from_value::<RegisterAtInput>(input);
        assert!(read(json!({ "at": at_main() })).is_ok());
        assert!(read(json!({})).is_err());
        assert!(read(json!({ "at": { "in": "everywhere" } })).is_err());
        let field = json!({ "core_type": "application", "key": "k", "label": "", "kind": "string", "enum_values": [] });
        let mut declared: DeclareFieldInput =
            serde_json::from_value(json!({ "at": at_main(), "field": field })).unwrap();
        assert_eq!(declared.check().unwrap_err().at, "/input/field/label");
    }

    // Scenario: Error path — a document outside its limits
    // spec: ordin-desktop/components/ServiceApi#SVC-RG-6
    #[test]
    fn document_limits() {
        use serde_json::{json, Value};
        let refused = |part: Value| {
            let input = json!({ "at": at_main(), "file_name": "Register", "document": { "title": "T", "as_of": "",
                "sections": [{ "heading": "H", "parts": [part] }] } });
            let mut input: SavePdfInput = serde_json::from_value(input).unwrap();
            input.check().err().map(|e| e.at)
        };
        let drawing = |shape: Value| json!({ "part": "drawing", "width": 100.0, "height": 50.0, "shapes": [shape], "says": "s" });
        let square = |x: f32, lines: usize| {
            drawing(
                json!({ "shape": "box", "x": x, "y": 0.0, "width": 40.0, "height": 50.0, "form": "drum",
                "tone": "main", "dashed": false, "lines": vec!["l"; lines] }),
            )
        };
        let line = |points: Value| {
            drawing(
                json!({ "shape": "line", "points": points, "style": "double", "arrow": true, "tone": "plain" }),
            )
        };
        let words = |size: f32| {
            drawing(
                json!({ "shape": "words", "x": 0.0, "y": 9.0, "size": size, "bold": true, "text": "w" }),
            )
        };
        let table = |row: Value| json!({ "part": "table", "columns": ["a", "b", "c", "d"], "rows": [["1", "2", "3", "4"], row] });
        for fine in [
            json!({ "part": "text", "text": "One\nTwo" }),
            table(json!(["1", "", "3", "4"])),
            square(60.0, 4),
            line(json!([[0.0, 0.0], [100.0, 50.0]])),
            words(6.0),
        ] {
            assert_eq!(refused(fine.clone()), None, "{fine}");
        }
        let at = |end: &str| Some(format!("/input/document/sections/0/parts/0{end}"));
        for (part, end) in [
            (json!({ "part": "text", "text": "" }), "/text"),
            (table(json!(["1", "2", "3"])), "/rows/1"),
            (table(json!(["1", "2", "3", "x".repeat(501)])), "/rows/1"),
            (
                json!({ "part": "table", "columns": vec!["c"; 13], "rows": [] }),
                "/columns",
            ),
            (square(61.0, 1), "/shapes/0"),
            (square(0.0, 5), "/shapes/0"),
            (line(json!([[0.0, 0.0]])), "/shapes/0"),
            (line(json!([[0.0, -1.0], [1.0, 1.0]])), "/shapes/0"),
            (line(json!([[0.0, 0.0], [1e39, 1.0]])), "/shapes/0"),
            (words(5.0), "/shapes/0"),
            (
                json!({ "part": "drawing", "width": 20_001.0, "height": 1.0, "shapes": [], "says": "s" }),
                "/width",
            ),
            (
                json!({ "part": "drawing", "width": 1.0, "height": 1.0, "shapes": [], "says": "s" }),
                "/shapes",
            ),
        ] {
            assert_eq!(refused(part.clone()), at(end), "{part}");
        }
        let mut many = CountDeletionInput {
            at: at_main(),
            what: DeleteWhat::Items { ids: Vec::new() },
        };
        assert_eq!(many.check().unwrap_err().at, "/input/what/ids");
    }

    #[test]
    fn search_limits() {
        let mut s: SearchInput =
            serde_json::from_value(serde_json::json!({"at": at_main(), "tier": "local"})).unwrap();
        assert!(s.check().is_ok());
        s.limit = 201;
        assert_eq!(s.check().unwrap_err().at, "/input/limit");
        let mut n: NeighboursRequest = serde_json::from_value(serde_json::json!({
            "at": at_main(), "tier": "local", "id": RegisterItemId::new(), "direction": "out", "depth": 4
        }))
        .unwrap();
        assert_eq!(n.check().unwrap_err().at, "/input/depth");
        let mut p = PublishRequest {
            at: at_main(),
            items: None,
            message: String::new(),
        };
        assert_eq!(p.check().unwrap_err().at, "/input/message");
    }

    // spec: ordin-desktop/components/ServiceApi#SVC-RG-3
    #[test]
    fn planning_limits() {
        let mut list: ListPlanningInput = serde_json::from_value(
            serde_json::json!({"at": at_main(), "tier": "local", "kind": "target"}),
        )
        .unwrap();
        assert!(list.check().is_ok());
        list.limit = 201;
        assert_eq!(list.check().unwrap_err().at, "/input/limit");
        let actor =
            serde_json::json!({"at": at_main(), "record": {"kind": "target"}, "by": "person"});
        assert!(serde_json::from_value::<UpsertPlanningInput>(actor).is_err());
        let choice = FieldChoice {
            field: "name".into(),
            choice: Choice::KeepMine,
        };
        let mut resolve = ResolveInput {
            at: at_main(),
            id: RegisterItemId::new(),
            choices: vec![choice; 201],
        };
        assert_eq!(resolve.check().unwrap_err().at, "/input/choices");
    }
}
