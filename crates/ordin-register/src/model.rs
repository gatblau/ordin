//! The Register Service's request and answer types (RegisterService.md *Public Interface*). Those the
//! shared tier answers too are in `ordin_types::domain::register::wire`.

use ordin_types::domain::register::{ExternalLink, SharedRevision};
use ordin_types::time::Timestamp;
use ordin_types::{ApprovalId, RegisterItemId, RunId, WorkspaceId};
use serde::{Deserialize, Serialize};

pub use ordin_types::domain::register::wire::*;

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
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PullOutcome {
    pub updated: u32,
    pub new_conflicts: u32,
    pub revision: SharedRevision,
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

// Rows matched by `(connector, scope, external_id)`: that link with a JSON body, read as an element or a
// relation by `item`. A relation row names its ends by their links.
// spec: ordin-desktop/components/RegisterService#RGS-WR-1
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
