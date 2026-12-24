//! The remote team modules `team`, `team_sync` and `team_memory` (ServiceApi.md SVC-TS-1;
//! TeamServer.md *Public Interface*): the inputs and results of their thirteen rows, restated here
//! with their schemas, since this crate depends on no module crate. The change-set and pull types are
//! the shared ones of `ordin_types::domain::register`. Only a team-profile backend answers them.
//! Compiled only with the `team-workspace` switch, so a build without it has none of these rows.

use ordin_types::domain::register::{TeamChangeSet, TeamFunction, TeamRevision, TeamRole};
use ordin_types::num::Sha256Hex;
use ordin_types::time::Timestamp;
use ordin_types::{Cursor, DesktopPairingId, TeamId, TeamInvitationId, TeamItemId, WorkspaceId};
use serde::{Deserialize, Serialize};

use super::rules;
use crate::api::{CommandInput, InputRejection};

pub use ordin_types::domain::register::TeamPullPage;

/// The most facts `team_memory.search` returns (TeamServer.md *Public Interface*).
const SEARCH_LIMIT: u32 = 50;
/// The longest search text, that of `register.search`.
const QUERY_MAX_CHARS: usize = 200;
/// The longest `to` of `team_sync.mark_moved`.
const MOVED_TO_MAX_CHARS: usize = 2_048;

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

/// `team_sync.mark_moved`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct TeamSyncMarkMovedInput {
    pub team_id: TeamId,
    pub workspace_id: WorkspaceId,
    pub to: String,
}

impl CommandInput for TeamSyncMarkMovedInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::text(&self.to, 1, MOVED_TO_MAX_CHARS, "/to")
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

// ---- results ----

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
