//! The service's public types (LeanixService.md *Public Interface*).

use ordin_leanix::LeanixWorkspace;
use ordin_types::time::Timestamp;
use ordin_types::AgentInstanceId;

/// A LeanIX change's identifier (UUIDv7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct LeanixChangeId(pub uuid::Uuid);

impl LeanixChangeId {
    pub fn new() -> Self {
        LeanixChangeId(uuid::Uuid::now_v7())
    }
}

impl Default for LeanixChangeId {
    fn default() -> Self {
        LeanixChangeId::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeState {
    WaitingForYou,
    Applying,
    Applied,
    Rejected,
    Expired,
    Refused,
    NotSent,
    UnknownOutcome,
}

impl ChangeState {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            ChangeState::WaitingForYou => "waiting_for_you",
            ChangeState::Applying => "applying",
            ChangeState::Applied => "applied",
            ChangeState::Rejected => "rejected",
            ChangeState::Expired => "expired",
            ChangeState::Refused => "refused",
            ChangeState::NotSent => "not_sent",
            ChangeState::UnknownOutcome => "unknown_outcome",
        }
    }
    pub(crate) fn from_str(raw: &str) -> Option<Self> {
        Some(match raw {
            "waiting_for_you" => ChangeState::WaitingForYou,
            "applying" => ChangeState::Applying,
            "applied" => ChangeState::Applied,
            "rejected" => ChangeState::Rejected,
            "expired" => ChangeState::Expired,
            "refused" => ChangeState::Refused,
            "not_sent" => ChangeState::NotSent,
            "unknown_outcome" => ChangeState::UnknownOutcome,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeanixAccess {
    Read,
    ReadAndChange,
}

impl LeanixAccess {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            LeanixAccess::Read => "read",
            LeanixAccess::ReadAndChange => "read_and_change",
        }
    }
    pub(crate) fn from_str(raw: &str) -> Option<Self> {
        match raw {
            "read" => Some(LeanixAccess::Read),
            "read_and_change" => Some(LeanixAccess::ReadAndChange),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct LeanixStatus {
    pub workspace: Option<LeanixWorkspace>,
    pub needs_sign_in: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct LeanixGrant {
    pub agent_instance_id: AgentInstanceId,
    pub access: LeanixAccess,
    pub granted_at: Timestamp,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct LeanixChangeOut {
    pub change_id: LeanixChangeId,
    pub kind: String,
    pub target_name: String,
    pub state: ChangeState,
    pub asked_at: Timestamp,
    pub decided_at: Option<Timestamp>,
    pub reason: Option<String>,
}
