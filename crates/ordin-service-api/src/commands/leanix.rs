//! LeanIX — restated from `LeanixService.md` §8 (SA-RECON-02; ServiceApi.md SVC-LX-1, SVC-LX-2).
//!
//! Every command is `Local`: LeanIX is on the desktop only. No input carries a secret: the LeanIX
//! pass stays in the LeanIX Adapter (SVC-LX-2), so the page address is the only text the person
//! gives.

use ordin_types::prelude::*;
use serde::{Deserialize, Serialize};

use super::rules;
use crate::api::{CommandInput, InputRejection};

/// A LeanIX change's identifier, owned by the LeanIX Service (UUIDv7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(transparent)]
#[schemars(transparent)]
pub struct LeanixChangeId(pub uuid::Uuid);

/// The connected LeanIX workspace: the host and the workspace name of the address (LeanixAdapter.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct LeanixWorkspace {
    pub host: String,
    pub workspace: String,
}

/// `leanix.status`: the connected workspace, and whether LeanIX needs the person to sign in again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct LeanixStatus {
    pub workspace: Option<LeanixWorkspace>,
    pub needs_sign_in: bool,
}

/// One agent's LeanIX permission in a workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LeanixAccess {
    Read,
    ReadAndChange,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct LeanixGrant {
    pub agent_instance_id: AgentInstanceId,
    pub access: LeanixAccess,
    pub granted_at: Timestamp,
}

/// Where a LeanIX change stands (LeanixService.md *Data Model*).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LeanixChangeState {
    WaitingForYou,
    Applying,
    Applied,
    Rejected,
    Expired,
    Refused,
    NotSent,
    UnknownOutcome,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct LeanixChangeOut {
    pub change_id: LeanixChangeId,
    pub kind: String,
    pub target_name: String,
    pub state: LeanixChangeState,
    pub asked_at: Timestamp,
    pub decided_at: Option<Timestamp>,
    pub reason: Option<String>,
}

/// `leanix.connect`: the address of a LeanIX page, copied from the person's browser (SVC-LX-2).
// spec: ordin-desktop/components/ServiceApi#SVC-LX-2
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct LeanixConnectInput {
    /// 1–2,048 characters.
    pub address: String,
}

/// `leanix.set_access`: one agent's permission in one workspace; `null` removes it.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct LeanixSetAccessInput {
    pub workspace_id: WorkspaceId,
    pub agent_instance_id: AgentInstanceId,
    pub access: Option<LeanixAccess>,
}

/// `leanix.access`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct LeanixAccessInput {
    pub workspace_id: WorkspaceId,
}

/// `leanix.changes`: newest first, 100 a page.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct LeanixChangesInput {
    pub workspace_id: WorkspaceId,
    #[serde(default)]
    pub cursor: Option<String>,
}

/// `leanix.try_again`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct LeanixTryAgainInput {
    pub workspace_id: WorkspaceId,
    pub change_id: LeanixChangeId,
}

/// `leanix.try_again`'s result: the new card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct LeanixTryAgainResult {
    pub approval_id: ApprovalId,
}

impl CommandInput for LeanixConnectInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::text(&self.address, 1, 2048, "/address")
    }
}

impl CommandInput for LeanixSetAccessInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

impl CommandInput for LeanixAccessInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

impl CommandInput for LeanixChangesInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::cursor_text(&self.cursor, "/cursor")
    }
}

impl CommandInput for LeanixTryAgainInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connect_takes_one_address_of_1_to_2048_characters() {
        let check = |address: String| LeanixConnectInput { address }.check().err().map(|r| r.at);
        assert_eq!(
            check("https://xx-1.leanix.net/AcmeWs/dashboard".into()),
            None
        );
        assert_eq!(check(String::new()).as_deref(), Some("/input/address"));
        assert_eq!(check("a".repeat(2049)).as_deref(), Some("/input/address"));
        assert_eq!(check("a".repeat(2048)), None);
    }

    // Scenario: Error path — an old token-shaped input is refused (SVC-LX-2)
    // spec: ordin-desktop/components/ServiceApi#SVC-LX-2
    #[test]
    fn an_old_token_shaped_input_is_not_an_input() {
        let old = serde_json::json!({ "region_host": "a", "tenant_host": "b", "token": "c" });
        assert!(serde_json::from_value::<LeanixConnectInput>(old).is_err());
        let with_token = serde_json::json!({ "address": "https://a.leanix.net/W", "token": "c" });
        assert!(serde_json::from_value::<LeanixConnectInput>(with_token).is_err());
    }

    #[test]
    fn set_access_takes_null_to_remove() {
        let input: LeanixSetAccessInput = serde_json::from_value(serde_json::json!({
            "workspace_id": "0190e4b0-0000-7000-8000-000000000001",
            "agent_instance_id": "0190e4b0-0000-7000-8000-000000000002",
            "access": null
        }))
        .unwrap();
        assert_eq!(input.access, None);
        assert_eq!(
            serde_json::to_value(LeanixAccess::ReadAndChange).unwrap(),
            "read_and_change"
        );
    }

    #[test]
    fn a_cursor_over_1024_characters_is_a_bad_cursor() {
        let mut input = LeanixChangesInput {
            workspace_id: serde_json::from_value(serde_json::json!(
                "0190e4b0-0000-7000-8000-000000000001"
            ))
            .unwrap(),
            cursor: Some("c".repeat(1025)),
        };
        assert_eq!(input.check().unwrap_err().code, "SRV_BAD_CURSOR");
        input.cursor = None;
        assert!(input.check().is_ok());
    }
}
