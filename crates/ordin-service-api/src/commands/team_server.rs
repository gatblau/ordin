//! The remote team modules `team`, `team_sync`, `team_memory` and `register_shared`, and
//! the team server's own rows of `team_knowledge` (ServiceApi.md
//! SVC-TS-1; TeamServer.md and RegisterRuntime.md *Public Interface*): the inputs and results of their twenty-three rows, restated here
//! with their schemas, since this crate depends on no module crate. The change-set and pull types are
//! the shared ones of `ordin_types::domain::register`. Only a team-profile backend answers them.
//! Compiled only with the `team-workspace` switch, so a build without it has none of these rows.

use ordin_types::domain::register::{TeamChangeSet, TeamFunction, TeamRevision, TeamRole};
use ordin_types::num::Sha256Hex;
use ordin_types::time::Timestamp;
use ordin_types::{
    BackendId, Cursor, DesktopPairingId, KnowledgeSourceId, TeamId, TeamInvitationId, TeamItemId,
    WorkspaceId,
};
use serde::{Deserialize, Serialize};

use super::rules;
use crate::api::{CommandInput, InputRejection};

pub use ordin_types::domain::register::wire::SharedChangeSet;
pub use ordin_types::domain::register::TeamPullPage;
pub use ordin_types::wire::team_knowledge::{KnowledgeSource, SourceSpec, SourceState};

/// The most facts `team_memory.search` returns (TeamServer.md *Public Interface*).
const SEARCH_LIMIT: u32 = 50;
/// The longest search text, that of `register.search`.
const QUERY_MAX_CHARS: usize = 200;
/// The longest `to` of `team_sync.mark_moved`.
const MOVED_TO_MAX_CHARS: usize = 2_048;

// ---- the desktop's own three rows (TeamCarrier.md *Public Interface*) ----

/// How a team workspace travels.
// spec: ordin-desktop/components/TeamCarrier#CarrierRef
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum TeamCarrierRef {
    GitFolder {
        /// The repository's web address.
        repository: String,
        folder: String,
    },
    TeamServer {
        backend: BackendId,
        team_id: TeamId,
        server_name: String,
    },
}

/// `team.carrier`.
// spec: ordin-desktop/components/ServiceApi#SVC-TS-1
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct TeamCarrierInput {
    pub workspace_id: WorkspaceId,
}

impl CommandInput for TeamCarrierInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `team.move`.
// spec: ordin-desktop/components/ServiceApi#SVC-TS-1
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct TeamMoveInput {
    pub workspace_id: WorkspaceId,
    pub to: TeamCarrierRef,
}

impl CommandInput for TeamMoveInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        match &self.to {
            TeamCarrierRef::GitFolder { repository, folder } => {
                super::team_knowledge::check_open_folder(repository, "", folder, "/to")
            }
            // The name is the desktop's own; what the caller sends is not used.
            TeamCarrierRef::TeamServer { server_name, .. } => {
                rules::text(server_name, 0, 200, "/to/server_name")
            }
        }
    }
}

/// The answer of `team.move`.
// spec: ordin-desktop/components/TeamCarrier#MoveOutcome
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct TeamMoved {
    pub copied_items: u32,
    pub new_carrier: TeamCarrierRef,
}

/// `team.open_from_server`.
// spec: ordin-desktop/components/ServiceApi#SVC-TS-1
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct TeamOpenFromServerInput {
    pub backend: BackendId,
    pub team_id: TeamId,
    /// The workspace as the team server lists it.
    pub workspace_id: WorkspaceId,
}

impl CommandInput for TeamOpenFromServerInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

// ---- inputs ----

/// `team.members`, `team_sync.workspaces`.
// spec: ordin-desktop/components/ServiceApi#SVC-TS-1
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct TeamIdInput {
    pub team_id: TeamId,
}

impl CommandInput for TeamIdInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `team.invite`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct TeamInviteInput {
    pub team_id: TeamId,
    pub role: TeamRole,
}

impl CommandInput for TeamInviteInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `team.set_role`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct TeamSetRoleInput {
    pub team_id: TeamId,
    pub desktop_pairing_id: DesktopPairingId,
    pub role: TeamRole,
}

impl CommandInput for TeamSetRoleInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `team.remove`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct TeamRemoveInput {
    pub team_id: TeamId,
    pub desktop_pairing_id: DesktopPairingId,
}

impl CommandInput for TeamRemoveInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `team.activity`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct TeamActivityInput {
    pub team_id: TeamId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<Cursor>,
}

impl CommandInput for TeamActivityInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::cursor(&self.cursor, "/cursor")
    }
}

/// `team_sync.publish`. The size and shape of the change set are the Team Server's own checks
/// (`TSRV_CHANGE_SET_TOO_LARGE`).
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct TeamSyncPublishInput {
    pub team_id: TeamId,
    pub change_set: TeamChangeSet,
}

impl CommandInput for TeamSyncPublishInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::text(&self.change_set.author, 1, 120, "/change_set/author")?;
        rules::opt_text(&self.change_set.agent, 0, 120, "/change_set/agent")
    }
}

/// `team_sync.pull`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct TeamSyncPullInput {
    pub team_id: TeamId,
    pub since: TeamRevision,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function: Option<TeamFunction>,
    /// `TeamPullPage.next` of the page before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

impl CommandInput for TeamSyncPullInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::range(self.since.0, 0, i64::MAX, "/since")?;
        rules::cursor_text(&self.cursor, "/cursor")
    }
}

/// `team_sync.put_file`.
///
/// The bytes travel in base64 inside the one JSON envelope, as `files.download`'s do; a file is at
/// most `MAX_TEAM_FILE_BYTES`.
// spec: ordin-desktop/components/ServiceApi#SVC-WR-1
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct TeamSyncPutFileInput {
    pub team_id: TeamId,
    pub sha256: Sha256Hex,
    pub bytes_b64: String,
}

impl CommandInput for TeamSyncPutFileInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        sha256(&self.sha256)
    }
}

/// `team_sync.get_file`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct TeamSyncGetFileInput {
    pub team_id: TeamId,
    pub sha256: Sha256Hex,
}

impl CommandInput for TeamSyncGetFileInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        sha256(&self.sha256)
    }
}

/// The hash names a file in the team's store, so nothing but 64 lower-case hex digits passes.
fn sha256(value: &Sha256Hex) -> Result<(), InputRejection> {
    match Sha256Hex::parse(&value.0) {
        Ok(_) => Ok(()),
        Err(_) => Err(rules::reject("/sha256")),
    }
}

/// `team_sync.mark_moved`. Without `to`, the workspace is back and takes changes again.
// spec: ordin-desktop/components/TeamServer#TS-WR-6
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct TeamSyncMarkMovedInput {
    pub team_id: TeamId,
    pub workspace_id: WorkspaceId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

impl CommandInput for TeamSyncMarkMovedInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        match &self.to {
            Some(to) => rules::text(to, 1, MOVED_TO_MAX_CHARS, "/to"),
            None => Ok(()),
        }
    }
}

/// `team_memory.search`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct TeamMemorySearchInput {
    pub team_id: TeamId,
    pub workspace_id: WorkspaceId,
    pub query: String,
    pub limit: u32,
}

impl CommandInput for TeamMemorySearchInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::text(&self.query, 1, QUERY_MAX_CHARS, "/query")?;
        rules::range(self.limit, 1, SEARCH_LIMIT, "/limit")
    }
}

/// `register_shared.publish`. The changes stay JSON: one that breaks a rule of the register is refused
/// by the Register Runtime with its item and the rule (`RRT_INVALID`).
// spec: ordin-desktop/components/RegisterRuntime#register_shared.publish
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct RegisterSharedPublishInput {
    pub team_id: TeamId,
    pub change_set: SharedChangeSet,
}

impl CommandInput for RegisterSharedPublishInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::text(&self.change_set.author, 1, 120, "/change_set/author")?;
        rules::opt_text(&self.change_set.agent, 0, 120, "/change_set/agent")?;
        rules::text(&self.change_set.message, 1, 500, "/change_set/message")
    }
}

/// `register_shared.pull`.
// spec: ordin-desktop/components/RegisterRuntime#register_shared.pull
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct RegisterSharedPullInput {
    pub team_id: TeamId,
    pub since: TeamRevision,
    /// `RegisterSharedPage.next` of the page before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

impl CommandInput for RegisterSharedPullInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::range(self.since.0, 0, i64::MAX, "/since")?;
        rules::cursor_text(&self.cursor, "/cursor")
    }
}

/// `register_shared.pull_planning`: the planning records changed after `since` and up to `until`.
// spec: ordin-desktop/components/RegisterRuntime#RRT-TP-4
// spec: ordin-desktop/components/ServiceApi#SVC-RG-4
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct RegisterSharedPullPlanningInput {
    pub team_id: TeamId,
    pub since: TeamRevision,
    pub until: TeamRevision,
    /// `RegisterSharedPage.next` of the page before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

impl CommandInput for RegisterSharedPullPlanningInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::range(self.since.0, 0, i64::MAX, "/since")?;
        rules::range(self.until.0, self.since.0, i64::MAX, "/until")?;
        rules::cursor_text(&self.cursor, "/cursor")
    }
}

/// `register_shared.read`: `request` is one of the register's reads, by its name (`search`, `get`,
/// `neighbours`, `history`, `report`, `list_planning`, `get_planning`), and its limits are the runtime's own checks.
// spec: ordin-desktop/components/RegisterRuntime#register_shared.read
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct RegisterSharedReadInput {
    pub team_id: TeamId,
    pub request: serde_json::Value,
}

impl CommandInput for RegisterSharedReadInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `team_knowledge.add_source`. The address is the Team Knowledge Server's own check
/// (`TKN_SOURCE_INVALID`).
// spec: ordin-desktop/components/TeamKnowledgeServer#team_knowledge.add_source
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct TeamKnowledgeAddSourceInput {
    pub team_id: TeamId,
    pub source: SourceSpec,
    pub readable_by_every_member: bool,
    /// The name of a credential the person who runs the server added there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential: Option<String>,
}

impl CommandInput for TeamKnowledgeAddSourceInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        let (address, place) = match &self.source {
            SourceSpec::Git { url, branch } => (url, branch),
            SourceSpec::Confluence { site, space } => (site, space),
            SourceSpec::SharePoint { site, library } => (site, library),
        };
        rules::text(address, 1, 2_048, "/source")?;
        rules::text(place, 1, 255, "/source")?;
        rules::opt_text(&self.credential, 1, 40, "/credential")
    }
}

/// `team_knowledge.remove_source`.
// spec: ordin-desktop/components/TeamKnowledgeServer#team_knowledge.remove_source
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct TeamKnowledgeRemoveSourceInput {
    pub team_id: TeamId,
    pub source_id: KnowledgeSourceId,
}

impl CommandInput for TeamKnowledgeRemoveSourceInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `team_knowledge.set_nightly_check`.
// spec: ordin-desktop/components/TeamKnowledgeServer#team_knowledge.set_nightly_check
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct TeamKnowledgeNightlyInput {
    pub team_id: TeamId,
    pub on: bool,
}

impl CommandInput for TeamKnowledgeNightlyInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

// ---- results ----

/// The answer of `register_shared.publish`; the register's revision is its team's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct RegisterSharedPublished {
    pub revision: TeamRevision,
}

/// One page of `register_shared.pull` or `register_shared.pull_planning`: each item is a register change with the revision that wrote it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct RegisterSharedPage {
    pub items: Vec<serde_json::Value>,
    pub revision: TeamRevision,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}

/// The answer of `register_shared.read`: always the tier `shared`, at `revision`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct RegisterSharedAnswer {
    pub tier: String,
    pub revision: TeamRevision,
    /// The read's own answer, under its name.
    pub answer: serde_json::Value,
}

/// One team of `team.mine`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct TeamMine {
    pub team_id: TeamId,
    pub name: String,
    pub role: TeamRole,
    pub functions: Vec<TeamFunction>,
    pub revision: TeamRevision,
}

/// One member of `team.members`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct TeamMember {
    pub desktop_pairing_id: DesktopPairingId,
    pub computer_name: String,
    pub display_name: String,
    pub role: TeamRole,
}

/// The invitation `team.invite` made.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct TeamInvited {
    /// Absent while the server has no listening address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pairing_line: Option<String>,
    pub invitation_id: TeamInvitationId,
    pub expires_at: Timestamp,
}

/// One row of `team.activity`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct TeamActivityRow {
    pub revision: TeamRevision,
    pub function: TeamFunction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<WorkspaceId>,
    pub author: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub at: Timestamp,
    pub items: Vec<TeamItemId>,
    pub replaced: Vec<TeamItemId>,
}

/// The answer of `team_sync.publish`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct TeamSyncPublished {
    pub revision: TeamRevision,
    pub replaced: Vec<TeamItemId>,
}

/// The answer of `team_sync.get_file`: the bytes in base64.
// spec: ordin-desktop/components/ServiceApi#SVC-WR-1
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct TeamSyncFile {
    pub bytes_b64: String,
}

/// One workspace of `team_sync.workspaces`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct TeamSyncWorkspace {
    pub workspace_id: WorkspaceId,
    pub name: String,
    pub carrier_state: TeamSyncCarrierState,
    /// Where a moved workspace went, as its owner stated it; absent for an active one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moved_to: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TeamSyncCarrierState {
    Active,
    Moved,
}

/// One fact of `team_memory.search`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct TeamFact {
    pub fact: serde_json::Value,
    pub shared_by: String,
    pub shared_at: Timestamp,
    pub revision: TeamRevision,
}
