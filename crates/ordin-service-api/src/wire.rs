//! The 2C wire §1 types this crate defines, copied verbatim (ServiceApi.md *Shared Context*).

use ordin_types::domain::register::TeamRevision;
use ordin_types::num::Sha256Hex;
use ordin_types::{BackendId, CommandRequestId, RegisterItemId, RepairAction, RunId};
use serde::{Deserialize, Serialize};

use crate::events::ServiceEvent;
use ordin_types::time::Timestamp;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub struct ServiceApiVersion {
    pub major: u16,
    pub minor: u16,
}

impl ServiceApiVersion {
    pub const CURRENT: ServiceApiVersion = ServiceApiVersion { major: 1, minor: 0 };

    /// ADR-096 item 2: a desktop works with a server of the same major version and the same or the
    /// previous minor version.
    pub fn desktop_accepts(desktop: Self, server: Self) -> bool {
        desktop.major == server.major
            && (server.minor == desktop.minor
                || u32::from(server.minor) + 1 == u32::from(desktop.minor))
    }

    /// The *Validation rules* row: `major` 1–999, `minor` 0–999 (`SVC_VERSION_MALFORMED` otherwise).
    pub(crate) fn in_range(&self) -> bool {
        (1..=999).contains(&self.major) && self.minor <= 999
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct CommandEnvelope<I> {
    pub api_version: ServiceApiVersion,
    /// Chosen by the caller; repeated on the reply.
    pub request_id: CommandRequestId,
    /// `<module>.<verb>` in snake_case, for example `approval.decide`.
    pub command: CommandName,
    /// Which backend the command is for.
    pub backend: BackendId,
    pub input: I,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CommandName(String);

impl CommandName {
    /// Wraps a dotted command name; the envelope check applies the name pattern.
    pub fn new(name: impl Into<String>) -> Self {
        CommandName(name.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CommandReply<O> {
    pub request_id: CommandRequestId,
    #[serde(flatten)]
    pub outcome: CommandOutcome<O>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CommandOutcome<O> {
    Ok { result: O },
    Error { error: ServiceError },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ServiceError {
    /// Stable code, never shown to the person (07 — Error handling).
    pub code: String,
    /// One plain-language sentence in the person's locale, built by Localisation.
    pub message: String,
    /// At most one repair action (07 — Error handling).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<RepairAction>,
    /// The Diagnostics line identifier, shown as "Reference r-81" under an error that offers a repair
    /// (11 §6, UX-A70); never a path, token or internal state (2C wire §1, decision 80: C-30).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference: Option<Box<String>>,
    /// The run whose task holds the item the command was refused on; set only with
    /// `FILE_MOVE_IN_USE` (2C wire W-HOLD-1).
    // spec: ordin-desktop/phase-2c-shared-types-wire#W-HOLD-1
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_by_run: Option<Box<RunId>>,
    /// Whether the person may start a team workspace in the folder; set only with
    /// `TEAM_WS_NOT_A_TEAM_WORKSPACE` from `team_knowledge.workspace_open_preview` (2C wire W-ER-1).
    // spec: ordin-desktop/phase-2c-shared-types-wire#W-ER-1
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can_start: Option<bool>,
    // Every rare detail is boxed, so that this error stays small in every `Result` that carries it.
    /// The oldest team revision still held; set only with `TSRV_PULL_TOO_OLD` (2C wire W-TS-1).
    // spec: ordin-desktop/phase-2c-shared-types-wire#W-TS-1
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oldest: Option<Box<TeamRevision>>,
    /// Where the workspace went, as its owner stated it; set only with `TSRV_WORKSPACE_MOVED` (2C
    /// wire W-TS-1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moved_to: Option<Box<String>>,
    /// The file the team's store does not hold; set only with `TSRV_FILE_MISSING` (2C wire W-TS-1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<Box<Sha256Hex>>,
    /// The items someone else changed first; set only with `RRT_STALE_BASE` (RegisterRuntime.md
    /// *Error Table*).
    // spec: ordin-desktop/components/RegisterRuntime#RRT_STALE_BASE
    // spec: ordin-desktop/phase-2c-shared-types-wire#W-TS-4
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflicts: Option<Box<Vec<RegisterItemId>>>,
    /// The refused items with the reason for each; set only with `RRT_INVALID` and
    /// `RRT_RELATION_END_MISSING`.
    // spec: ordin-desktop/components/RegisterRuntime#RRT_INVALID
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<Box<Vec<RefusedItem>>>,
}

/// One refused item of a register change set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct RefusedItem {
    pub id: RegisterItemId,
    /// The `RGS_` code of the rule it breaks.
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct EventEnvelope {
    pub api_version: ServiceApiVersion,
    pub backend: BackendId,
    /// The backend's journal sequence number: strictly increasing per backend, starting at 1, never
    /// reused. On SSE it is also the `id:` line.
    pub seq: u64,
    pub at: Timestamp,
    #[serde(flatten)]
    pub event: ServiceEvent,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_pairs() {
        let v = |major, minor| ServiceApiVersion { major, minor };
        assert!(ServiceApiVersion::desktop_accepts(v(1, 0), v(1, 0)));
        assert!(ServiceApiVersion::desktop_accepts(v(1, 1), v(1, 0)));
        assert!(!ServiceApiVersion::desktop_accepts(v(1, 2), v(1, 0)));
        assert!(!ServiceApiVersion::desktop_accepts(v(1, 0), v(1, 1)));
        assert!(!ServiceApiVersion::desktop_accepts(v(2, 0), v(1, 0)));
        assert!(!ServiceApiVersion::desktop_accepts(v(1, 0), v(1, u16::MAX)));
        assert!(v(1, 0).in_range());
        assert!(!v(0, 0).in_range());
        assert!(!v(1000, 0).in_range());
        assert!(!v(1, 1000).in_range());
        assert_eq!(CommandName::new("a.b").as_str(), "a.b");
    }

    // W-ER-1: `can_start` is sent only when set, and a reply without it reads as `None`.
    // spec: ordin-desktop/phase-2c-shared-types-wire#W-ER-1
    #[test]
    fn can_start_is_sent_only_when_set() {
        let mut error = ServiceError {
            code: "TEAM_WS_NOT_A_TEAM_WORKSPACE".to_owned(),
            message: "m".to_owned(),
            action: None,
            reference: None,
            held_by_run: None,
            can_start: Some(true),
            oldest: None,
            moved_to: None,
            sha256: None,
            conflicts: None,
            items: None,
        };
        assert_eq!(serde_json::to_value(&error).unwrap()["can_start"], true);
        error.can_start = None;
        let json = serde_json::to_value(&error).unwrap();
        assert!(json.get("can_start").is_none());
        let back: ServiceError = serde_json::from_value(json).unwrap();
        assert_eq!(back.can_start, None);
    }

    // W-HOLD-1: the holder is sent only when set, and a reply without it reads as `None`.
    // spec: ordin-desktop/phase-2c-shared-types-wire#W-HOLD-1
    #[test]
    fn held_by_run_is_sent_only_when_set() {
        let run = RunId::new();
        let mut error = ServiceError {
            code: "FILE_MOVE_IN_USE".to_owned(),
            message: "m".to_owned(),
            action: None,
            reference: None,
            held_by_run: Some(Box::new(run)),
            can_start: None,
            oldest: None,
            moved_to: None,
            sha256: None,
            conflicts: None,
            items: None,
        };
        let json = serde_json::to_value(&error).unwrap();
        assert_eq!(json["held_by_run"], serde_json::to_value(run).unwrap());
        error.held_by_run = None;
        assert!(serde_json::to_value(&error)
            .unwrap()
            .get("held_by_run")
            .is_none());
        let read: ServiceError =
            serde_json::from_value(serde_json::json!({"code": "X", "message": "m"})).unwrap();
        assert_eq!(read.held_by_run, None);
    }

    // W-TS-1: a Team Server's refusal details are sent only when set, and read back as sent.
    // spec: ordin-desktop/phase-2c-shared-types-wire#W-TS-1
    #[test]
    fn the_team_servers_details_are_sent_only_when_set() {
        let plain = serde_json::json!({"code": "X", "message": "m"});
        let mut error: ServiceError = serde_json::from_value(plain.clone()).unwrap();
        assert_eq!(serde_json::to_value(&error).unwrap(), plain);
        error.oldest = Some(Box::new(TeamRevision(7)));
        error.moved_to = Some(Box::new("the design repository".to_owned()));
        error.sha256 = Some(Box::new(Sha256Hex("a".repeat(64))));
        let json = serde_json::to_value(&error).unwrap();
        assert_eq!(json["oldest"], 7);
        assert_eq!(json["moved_to"], "the design repository");
        assert_eq!(json["sha256"], "a".repeat(64));
        assert_eq!(serde_json::from_value::<ServiceError>(json).unwrap(), error);
    }
}
