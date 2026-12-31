//! A team's knowledge sources on a team server (TeamKnowledgeServer.md *Public Interface*, TKN-BD-6).

use serde::{Deserialize, Serialize};

use crate::time::Timestamp;
use crate::KnowledgeSourceId;

/// Where a team's knowledge is read from.
// spec: ordin-desktop/components/TeamKnowledgeServer#SourceSpec
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SourceSpec {
    Git { url: String, branch: String },
    Confluence { site: String, space: String },
    SharePoint { site: String, library: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SourceState {
    /// The first read is not finished.
    Reading,
    Ready,
    /// The source refuses the server, or is gone: nothing of it is answered.
    Refused,
    Unreachable,
}

// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-6
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
// The generated TypeScript has a `KnowledgeSource` already: a citation's.
#[cfg_attr(feature = "schema", schemars(rename = "TeamKnowledgeSource"))]
#[serde(rename_all = "snake_case")]
pub struct KnowledgeSource {
    pub id: KnowledgeSourceId,
    pub spec: SourceSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_head: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_read_at: Option<Timestamp>,
    pub readable_by_every_member: bool,
    pub state: SourceState,
    pub documents: u32,
    pub left_out: u32,
    /// The computer name of the owner who stated that every member may read it.
    pub stated_by: String,
    pub stated_at: Timestamp,
    /// The name of the server's credential, never its token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential: Option<String>,
}
