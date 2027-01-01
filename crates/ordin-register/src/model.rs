//! The Register Service's request and answer types (RegisterService.md *Public Interface*). Those the
//! shared tier answers too are in `ordin_types::domain::register::wire`.

use ordin_types::domain::register::{
    ConnectorName, CoreType, ExternalLink, PublishProblem, RelationKind, SharedPlace,
    SharedRevision,
};
use ordin_types::time::Timestamp;
use ordin_types::{ApprovalId, BackendId, RegisterId, RegisterItemId, RunId, TeamId, WorkspaceId};
use serde::{Deserialize, Serialize};

pub use ordin_types::domain::register::wire::*;

/// One register in the list of all.
// spec: ordin-desktop/components/RegisterService#RGS-NR-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RegisterSummary {
    pub id: RegisterId,
    pub name: String,
    /// The live ones.
    pub elements: u32,
    pub team: Option<(BackendId, TeamId)>,
    pub main_of: Vec<WorkspaceId>,
    /// The label of the place it is shared through.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-1
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<String>,
}

/// What deleting a register would take, and which workspaces use it.
// spec: ordin-desktop/components/RegisterService#RGS-NR-4
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RegisterContents {
    pub elements: u32,
    pub relations: u32,
    pub planning: u32,
    pub fields: u32,
    /// Changes no team server has, those in conflict included.
    pub unpublished: u32,
    pub main_of: Vec<WorkspaceId>,
}

/// The register of one workspace; `None` until the person has chosen.
// spec: ordin-desktop/components/RegisterService#RGS-OR-2
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct WorkspaceRegisters {
    pub main: Option<RegisterName>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RegisterName {
    pub id: RegisterId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RegisterStatus {
    pub changes: u32,
    pub conflicts: u32,
    pub team: Option<(String, ordin_types::TeamId)>,
    pub shared_revision: Option<SharedRevision>,
    pub last_pull: Option<Timestamp>,
    /// A revision another desktop published after the last pull ("Newer shared revision").
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-1
    // spec: ordin-desktop/components/RegisterService#RGS-WR-2
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub newer_revision: Option<SharedRevision>,
    /// The folder of a repository the register is shared through.
    // spec: ordin-desktop/components/SharedTypes#ST-RG-3
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<SharedPlace>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PublishRequest {
    /// `None` = every changed item.
    pub items: Option<Vec<RegisterItemId>>,
    /// 1–500 characters.
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PublishAsker {
    Person,
    Agent {
        run_id: RunId,
        agent_name: String,
        workspace_id: WorkspaceId,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
        // spec: ordin-desktop/components/RegisterService#RGS-GS-11
        #[serde(default)]
        problems: Vec<PublishProblem>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PullOutcome {
    pub updated: u32,
    pub new_conflicts: u32,
    pub revision: SharedRevision,
    /// The files of the shared folder that are left out.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-10
    #[serde(default)]
    pub left_out: u32,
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

// The inputs of `upsert_element`, `upsert_relation` and `register.upsert_*`: the element or relation with the id
// optional (absent = create) and no provenance, which the service sets.
// spec: ordin-desktop/components/RegisterService#RGS-WR-1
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

/// What another tool holds, read by its connector and not yet compared.
// spec: ordin-desktop/components/RegisterService#RGS-CI-2
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ConnectorBatch {
    pub connector: ConnectorName,
    /// 1–200 characters: the place in the other tool.
    pub scope: String,
    /// At most 100,000.
    pub rows: Vec<ConnectorRow>,
    pub covers: Covers,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ConnectorRow {
    /// 1–200 characters.
    pub external_id: String,
    pub item: ConnectorItem,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectorItem {
    Element {
        core_type: CoreType,
        /// The fields the other tool has; every other field of the item stays as it is.
        supplied: serde_json::Map<String, serde_json::Value>,
        /// The parent's external id.
        parent: Supplied<String>,
    },
    /// `from` and `to` are external ids.
    Relation {
        kind: RelationKind,
        from: String,
        to: String,
        supplied: serde_json::Map<String, serde_json::Value>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Supplied<T> {
    /// The other tool does not say.
    No,
    /// It says there is none.
    Empty,
    Is(T),
}

/// The element types, and the rows of the relation catalogue, that the source was read for in full.
// spec: ordin-desktop/components/RegisterService#RGS-CI-7
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Covers {
    pub elements: Vec<CoreType>,
    pub relations: Vec<(RelationKind, CoreType, CoreType)>,
}

/// What importing a [`ConnectorBatch`] would do. Each list holds the first 500.
// spec: ordin-desktop/components/RegisterService#RGS-CI-2
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ConnectorPreview {
    pub import_id: ImportId,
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
// spec: ordin-desktop/components/RegisterService#RGS-CI-3
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct FieldConflict {
    pub id: RegisterItemId,
    pub name: String,
    pub field: String,
    pub mine: serde_json::Value,
    pub theirs: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LinkedItem {
    pub id: RegisterItemId,
    pub item_kind: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ConnectorRefusal {
    pub external_id: String,
    pub name: String,
    /// An `RGS_` code.
    pub reason: String,
}

/// What the person chose in a preview.
// spec: ordin-desktop/components/RegisterService#RGS-CI-8
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ConnectorPicks {
    /// The conflicts in which the other tool's value is taken: the item and the field.
    pub take_theirs: Pick<(RegisterItemId, String)>,
    pub delete_gone: Pick<RegisterItemId>,
    pub bring_back: Pick<RegisterItemId>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pick<T> {
    #[default]
    None,
    All,
    These(Vec<T>),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ConnectorDone {
    pub added: u32,
    pub changed: u32,
    /// Conflicts in which the value here stayed.
    pub kept: u32,
    pub deleted: u32,
    pub brought_back: u32,
}

// The current body, the links, and the body of the version current at the link's last exchange.
// spec: ordin-desktop/components/RegisterService#RGS-WR-1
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

// ---- planning records (RGS-TP-1 to RGS-TP-14) ----

/// A planning record as it is sent: the fields of a `PlanningRecord` with the id optional (absent =
/// create), and without the provenance and the item's name, which the service writes.
// spec: ordin-desktop/components/RegisterService#RGS-TP-3
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PlanningInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<RegisterItemId>,
    #[serde(flatten)]
    pub fields: serde_json::Map<String, serde_json::Value>,
}

/// Who writes a planning record. The caller's route sets it, never an argument: the Service API is the
/// person, the register tool is an agent, Ordin included.
// spec: ordin-desktop/components/RegisterService#RGS-TP-6
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanningActor {
    Person,
    Agent,
}

// ---- copying ----

/// What is copied from another register. A target cannot be: its lines name items of their own register.
// spec: ordin-desktop/components/RegisterService#RGS-NR-5
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CopyWhat {
    Element(RegisterItemId),
    Pattern(RegisterItemId),
    // spec: ordin-desktop/components/RegisterService#RGS-AP-12
    Principle(RegisterItemId),
}

/// The copies, in the order they were asked for, how many items were written, the extra fields they needed
/// included, and what was left out.
// spec: ordin-desktop/components/RegisterService#RGS-OR-4
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Copied {
    pub ids: Vec<RegisterItemId>,
    pub items: u32,
    pub left_out: Vec<LeftOut>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LeftOut {
    /// The name of the item it was left out of.
    pub on: String,
    pub what: LeftOutWhat,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeftOutWhat {
    Field {
        label: String,
    },
    Approved {
        name: String,
    },
    Family {
        name: String,
    },
    Parent {
        name: String,
    },
    /// What a principle was joined to, by name, and what was recorded under it, by number.
    // spec: ordin-desktop/components/RegisterService#RGS-AP-12
    Objective {
        name: String,
    },
    Pattern {
        name: String,
    },
    Initiative {
        name: String,
    },
    Clash {
        name: String,
    },
    Assessments {
        count: u32,
    },
    Exceptions {
        count: u32,
    },
}

// ---- the register file, deleting many and extra fields ----

/// The register as one file.
// spec: ordin-desktop/components/RegisterService#RGS-IO-1
#[derive(Debug, Clone, PartialEq)]
pub struct RegisterFile {
    pub bytes: Vec<u8>,
    pub items: u32,
}

/// Names one preview of a register file.
// spec: ordin-desktop/components/RegisterService#RGS-IO-2
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ImportId(pub uuid::Uuid);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ImportPreview {
    pub import_id: ImportId,
    /// The name of the register the file was made of; none in a file made before registers had names.
    // spec: ordin-desktop/components/RegisterService#RGS-NR-8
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ImportRowOut {
    pub id: RegisterItemId,
    pub item_kind: String,
    pub name: String,
    pub change: ImportChange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportChange {
    Added,
    Changed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ImportRefusal {
    pub id: RegisterItemId,
    pub name: String,
    /// An `RGS_` code.
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ImportDone {
    pub added: u32,
    pub changed: u32,
}

// spec: ordin-desktop/components/RegisterService#RGS-IO-4
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "scope", rename_all = "snake_case")]
pub enum DeleteWhat {
    /// 1–2,000 ids.
    Items {
        ids: Vec<RegisterItemId>,
    },
    Kinds {
        types: Vec<ordin_types::domain::register::CoreType>,
        targets: bool,
        patterns: bool,
        // spec: ordin-desktop/components/RegisterService#RGS-AP-12
        principles: bool,
    },
    Everything,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct DeleteCount {
    pub elements: u32,
    pub relations: u32,
    pub planning: u32,
    pub fields: u32,
}

/// A declared extra field with the number of live elements that hold a value for it.
// spec: ordin-desktop/components/RegisterService#RGS-IO-6
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct FieldUse {
    pub decl: ordin_types::domain::register::ExtraFieldDecl,
    pub elements: u32,
}
