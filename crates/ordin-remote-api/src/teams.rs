//! The team profile's members (RemoteApi.md RAPI-TS-1 to RAPI-TS-4): the `paired` notice the Team
//! Server subscribes to, `publish_team_event` sending `team_revision` to the streams of a team's
//! members only, resume per team from a `<team_id>:<revision>` `Last-Event-ID`, and the membership
//! cache read again with the key cache every 2 s, so a removed member's team events stop within 2 s.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock, RwLock, Weak};

use ordin_types::domain::register::{TeamFunction, TeamRevision};
use ordin_types::time::Timestamp;
use ordin_types::{DesktopPairingId, TeamId};

use crate::error::RemoteApiError;
use crate::events::Frame;
use crate::{Inner, RemoteApi};

/// `max_paired_desktops` on a team-profile server (RAPI-TS-4); a personal server keeps 10.
// spec: ordin-desktop/components/RemoteApi#RAPI-TS-4
pub const TEAM_MAX_PAIRED_DESKTOPS: u32 = 200;

/// Team catch-up reads this many revisions per call at most.
const CATCH_UP_LIMIT: u32 = 1_000;

/// What the Remote API asks of the Team Server.
///
/// Registered with `RemoteApi::set_team_directory`; the Team Server implements it.
// spec: ordin-desktop/components/RemoteApi#RAPI-WR-1
#[async_trait::async_trait]
pub trait TeamDirectory: Send + Sync {
    /// The `paired(desktop_pairing_id, pairing_id)` notice (RAPI-TS-1). In this build the pending
    /// pairing an invitation names becomes the paired row, so both ids are the same.
    async fn paired(
        &self,
        desktop_pairing_id: DesktopPairingId,
        pairing_id: DesktopPairingId,
        computer_name: &str,
    );
    /// Every membership: (pairing, team).
    async fn memberships(&self) -> Result<Vec<(DesktopPairingId, TeamId)>, RemoteApiError>;
    /// The team's revisions after `after`, oldest first, at most `limit`.
    async fn revisions_since(
        &self,
        team: TeamId,
        after: TeamRevision,
        limit: u32,
    ) -> Result<Vec<(TeamRevision, TeamFunction)>, RemoteApiError>;
}

/// The answer to a question as it is found: each event's name and its JSON. The stream ends with the
/// sender.
pub type KnowledgeEvents = tokio::sync::mpsc::Receiver<(&'static str, String)>;

/// Registered with `RemoteApi::set_team_knowledge`; the program puts the Team Knowledge Server behind
/// it. The membership and the function's switch are its own checks. The error is a registered code.
// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-7
#[async_trait::async_trait]
pub trait TeamKnowledge: Send + Sync {
    async fn query(
        &self,
        team: TeamId,
        origin: &ordin_service_api::CallOrigin,
        request: ordin_types::wire::knowledge_query::KnowledgeQueryRequest,
    ) -> Result<KnowledgeEvents, &'static str>;
}

/// The directory and the membership cache.
#[derive(Default)]
pub(crate) struct Teams {
    directory: OnceLock<Weak<dyn TeamDirectory>>,
    knowledge: OnceLock<Arc<dyn TeamKnowledge>>,
    members: RwLock<HashMap<DesktopPairingId, HashSet<TeamId>>>,
    /// When this server's data was last restored from a backup.
    restored_at: OnceLock<Timestamp>,
}

impl Teams {
    pub(crate) fn knowledge(&self) -> Option<Arc<dyn TeamKnowledge>> {
        self.knowledge.get().cloned()
    }

    fn directory(&self) -> Option<Arc<dyn TeamDirectory>> {
        self.directory.get().and_then(Weak::upgrade)
    }

    fn is_member(&self, pairing: &DesktopPairingId, team: &TeamId) -> bool {
        self.members
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(pairing)
            .is_some_and(|teams| teams.contains(team))
    }
}

const fn function_str(f: TeamFunction) -> &'static str {
    match f {
        TeamFunction::Workspace => "workspace",
        TeamFunction::Memory => "memory",
        TeamFunction::Knowledge => "knowledge",
        TeamFunction::Register => "register",
    }
}

/// The `team_revision` frame, `id:` = `<team_id>:<revision>` (RAPI-TS-2).
// spec: ordin-desktop/components/RemoteApi#RAPI-TS-2
fn team_frame(team: TeamId, revision: TeamRevision, function: TeamFunction) -> Frame {
    let json = serde_json::json!({
        "team_id": team.to_string(),
        "revision": revision.0,
        "function": function_str(function),
    })
    .to_string();
    Frame::team(team, revision.0, json)
}

/// A `Last-Event-ID` of the form `<team_id>:<revision>`, revision ≥ 0.
pub(crate) fn team_point(header: &str) -> Option<(TeamId, i64)> {
    let (team, revision) = header.trim().split_once(':')?;
    let team = TeamId(uuid::Uuid::parse_str(team).ok()?);
    let revision = revision.parse::<i64>().ok().filter(|r| *r >= 0)?;
    Some((team, revision))
}

impl RemoteApi {
    /// Registers the Team Server (RAPI-TS-1). Only the first call counts; the Remote API holds it
    /// weakly, so the Team Server owning the Remote API makes no cycle.
    pub fn set_team_directory(&self, directory: Weak<dyn TeamDirectory>) {
        let _ = self.inner.teams.directory.set(directory);
    }

    /// Registers what answers `POST /v1/knowledge/query`; until then the route answers `SRV_NO_ROUTE`.
    /// Only the first call counts. The value must not own the Remote API.
    pub fn set_team_knowledge(&self, knowledge: Arc<dyn TeamKnowledge>) {
        let _ = self.inner.teams.knowledge.set(knowledge);
    }

    /// The data was restored from a backup at `at`: each desktop's first stream since then begins with
    /// `reset`, whatever its `Last-Event-ID`, because the journal has gone back and counts again over
    /// sequences the desktop has already seen (TeamServer.md Internal Logic 12). Only the first call
    /// counts.
    // spec: ordin-desktop/components/RemoteApi#RAPI-WR-7
    pub fn restored_at(&self, at: Timestamp) {
        let _ = self.inner.teams.restored_at.set(at);
    }

    /// Sends `team_revision` to every open stream whose pairing is a member of `team_id` (RAPI-TS-2,
    /// RAPI-TS-3).
    // spec: ordin-desktop/components/RemoteApi#RAPI-TS-3
    pub fn publish_team_event(
        &self,
        team_id: TeamId,
        revision: TeamRevision,
        function: TeamFunction,
    ) {
        let inner = &self.inner;
        let frame = team_frame(team_id, revision, function);
        inner
            .streams
            .push_where(&frame, |pairing| inner.teams.is_member(pairing, &team_id));
        tracing::info!(target: "ordin::remote_api", team_id = %team_id, revision = revision.0, function = function_str(function), "rapi.team_event");
    }
}

impl Inner {
    /// Reads the memberships again; on failure the previous cache stays.
    pub(crate) async fn reload_teams(&self) {
        let Some(directory) = self.teams.directory() else {
            return;
        };
        match directory.memberships().await {
            Ok(rows) => {
                let mut members: HashMap<DesktopPairingId, HashSet<TeamId>> = HashMap::new();
                for (pairing, team) in rows {
                    members.entry(pairing).or_default().insert(team);
                }
                *self
                    .teams
                    .members
                    .write()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = members;
            }
            Err(error) => {
                tracing::warn!(target: "ordin::remote_api", code = ordin_types::CodedError::code(&error), "rapi.teams_reload_failed");
            }
        }
    }

    /// The pairing has not connected since the restore. Asked before `last_connected_at` is set; when
    /// it cannot be read, a `reset` is the safe answer.
    pub(crate) async fn first_since_restore(&self, id: DesktopPairingId) -> bool {
        let Some(restored) = self.teams.restored_at.get() else {
            return false;
        };
        match self.store.list_pairings().await {
            Ok(rows) => rows
                .iter()
                .find(|row| row.desktop_pairing_id == id)
                .and_then(|row| row.last_connected_at)
                .is_none_or(|last| last < *restored),
            Err(_) => true,
        }
    }

    /// Raises the `paired` notice for a completed pairing (RAPI-TS-1).
    // spec: ordin-desktop/components/RemoteApi#RAPI-TS-1
    pub(crate) async fn notify_paired(&self, id: DesktopPairingId, computer_name: &str) {
        if let Some(directory) = self.teams.directory() {
            directory.paired(id, id, computer_name).await;
        }
    }

    /// The frames of `team` after `after`, when `pairing` is a member (RAPI-TS-2 resume per team).
    pub(crate) async fn team_catch_up(
        &self,
        pairing: DesktopPairingId,
        team: TeamId,
        after: i64,
    ) -> Vec<Frame> {
        if !self.teams.is_member(&pairing, &team) {
            return Vec::new();
        }
        let Some(directory) = self.teams.directory() else {
            return Vec::new();
        };
        match directory
            .revisions_since(team, TeamRevision(after), CATCH_UP_LIMIT)
            .await
        {
            Ok(rows) => rows
                .into_iter()
                .map(|(revision, function)| team_frame(team, revision, function))
                .collect(),
            Err(error) => {
                tracing::warn!(target: "ordin::remote_api", desktop_pairing_id = %pairing, team_id = %team, code = ordin_types::CodedError::code(&error), "rapi.stream");
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_team_point_is_a_team_id_and_a_revision() {
        let team = TeamId::new();
        assert_eq!(team_point(&format!("{team}:3")), Some((team, 3)));
        for bad in ["T1:3", "3", &format!("{team}:-1"), &format!("{team}:x"), ""] {
            assert_eq!(team_point(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_team_frame_carries_the_team_revision_id() {
        let team = TeamId::new();
        let frame = team_frame(team, TeamRevision(5), TeamFunction::Workspace);
        assert_eq!(frame.id(), format!("{team}:5"));
        let data: serde_json::Value = serde_json::from_str(frame.json()).unwrap();
        assert_eq!(data["revision"], 5);
        assert_eq!(data["function"], "workspace");
        assert_eq!(data["team_id"], team.to_string());
    }
}
