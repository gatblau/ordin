//! The team side of the register (RegisterService.md *Internal Logic* 8, 10 and 11): connecting to a
//! team, publishing the local changes, pulling what others published, and the reads of the shared tier.
//! Every call to the team server goes through the Server Connector.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Weak;
use std::time::Duration;

use async_trait::async_trait;
use ordin_approval::ApprovalRequest;
use ordin_journal::{EventSink, JournalEvent, NewJournalEntry};
use ordin_server_connector::{TeamMembershipView, TeamServerView};
use ordin_types::domain::register::planning::{
    link_name, own_name, principle_title, Outcome, PlanningRecord,
};
use ordin_types::domain::register::rules::declaration_id;
use ordin_types::domain::register::{
    CoreType, DraftState, ExtraFieldDecl, FieldKey, Provenance, RegisterChange, RegisterChangeSet,
    SharedRevision, TeamRole, Tier, WAITS_FOR,
};
use ordin_types::id::RegisterChangeId;
use ordin_types::wire::approval::{AffectedItem, ApprovalAsker, ApprovalContent, RejectStyle};
use ordin_types::wire::rules::ActionProposal;
use ordin_types::{ApprovalId, BackendId, RegisterId, RegisterItemId, RunId, TeamId, WorkspaceId};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, SqliteConnection, Transaction};

use crate::connector::Content;
use crate::error::RegisterError;
use crate::folder::label;
use crate::folder_publish::Sending;
use crate::folder_sync::unshare;
use crate::model::{
    PublishAsker, PublishOutcome, PublishRequest, PullOutcome, RegisterRead, RegisterReadAnswer,
    RegisterReadOf, RegisterStatus, ReportKey, SharedItem, SharedPullPage,
};
use crate::parts;
use crate::planning::{self, PlanningRow};
use crate::registers::Register;
use crate::service::{differing_fields, lock, Inner, RegisterService};
use crate::store::{self, Event, ItemRow, Stored};

const READ_WAIT: Duration = Duration::from_secs(10);
const SEND_WAIT: Duration = Duration::from_secs(30);
/// The most changes of one change set.
const CHANGES_MAX: usize = 2_000;
/// `MESSAGE_TEXT_MAX` of the approval card.
const CARD_TEXT_MAX: usize = 100_000;
/// The most affected items a card names one by one.
const CARD_AFFECTS: usize = 50;
/// The field a conflict over a deletion is resolved by.
pub(crate) const DELETED: &str = "deleted";

/// An agent's publish that waits for its card.
// `register_publish_requests` keeps the hash of the change set; the message, the chosen items and the agent's
// name are kept in memory. A request still pending when the program starts again is withdrawn with its card.
// spec: ordin-desktop/components/RegisterService#RGS-WR-8
#[derive(Clone)]
pub(crate) struct Waiting {
    request: PublishRequest,
    agent: String,
    /// The workspace the agent asked from.
    workspace_id: WorkspaceId,
    /// The items on the card.
    items: HashSet<RegisterItemId>,
}

/// The team the register is connected to, and the last revision pulled from it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Connected {
    pub backend: BackendId,
    pub team: TeamId,
    pub pulled: i64,
}

/// Where an agent asks to publish to.
enum Asked {
    Team(Connected, TeamMembershipView),
    /// The label of the place.
    Folder(String),
}

/// The change set of a publish with the rows it was built from.
pub(crate) struct Collected {
    pub rows: Vec<ItemRow>,
    pub planning: Vec<PlanningRow>,
    changes: Vec<RegisterChange>,
}

impl Collected {
    pub(crate) fn hash(&self) -> Result<String, RegisterError> {
        let bytes = serde_json::to_vec(&self.changes)?;
        Ok(Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect())
    }

    fn ids(&self) -> HashSet<RegisterItemId> {
        let records = self.planning.iter().map(|row| row.record.id());
        self.rows.iter().map(|row| row.id).chain(records).collect()
    }

    pub(crate) fn states(&self) -> impl Iterator<Item = Stored> + '_ {
        let rows = self.rows.iter().map(|row| row.state);
        rows.chain(self.planning.iter().map(|row| row.state))
    }

    pub(crate) fn versions(&self) -> impl Iterator<Item = (RegisterItemId, i64)> + '_ {
        let rows = self.rows.iter().map(|row| (row.id, row.version));
        rows.chain(
            self.planning
                .iter()
                .map(|row| (row.record.id(), row.version)),
        )
    }

    pub(crate) fn count(&self) -> usize {
        self.rows.len() + self.planning.len()
    }

    /// The local items behind the ids a refusal names.
    fn local(&self, ids: &[RegisterItemId]) -> Vec<RegisterItemId> {
        ids.iter()
            .map(|id| {
                self.rows
                    .iter()
                    .find(|row| shared_id(row) == Some(*id))
                    .map_or(*id, |row| row.id)
            })
            .collect()
    }
}

/// The id an item has in the shared register: its own, or a declaration's fixed one.
pub(crate) fn shared_id(row: &ItemRow) -> Option<RegisterItemId> {
    if row.item_kind != "field_decl" {
        return Some(row.id);
    }
    let decl: ExtraFieldDecl = serde_json::from_str(&row.body).ok()?;
    Some(declaration_id(decl.core_type.as_str(), &decl.key.0))
}

fn change_of(row: &ItemRow) -> Result<RegisterChange, RegisterError> {
    let base = row.base_revision.map(SharedRevision);
    if row.state == Stored::Draft(DraftState::Deleted) {
        return Ok(RegisterChange::Delete {
            id: shared_id(row).ok_or(RegisterError::Store)?,
            base: base.ok_or(RegisterError::Store)?,
        });
    }
    Ok(match row.item_kind.as_str() {
        "element" => {
            let mut element: ordin_types::domain::register::Element =
                serde_json::from_str(&row.body)?;
            element.provenance = Provenance::Shared;
            RegisterChange::UpsertElement { element, base }
        }
        "relation" => {
            let mut relation: ordin_types::domain::register::Relation =
                serde_json::from_str(&row.body)?;
            relation.provenance = Provenance::Shared;
            RegisterChange::UpsertRelation { relation, base }
        }
        _ => RegisterChange::DeclareField {
            decl: serde_json::from_str(&row.body)?,
            base,
        },
    })
}

fn planning_change(row: &PlanningRow) -> Result<RegisterChange, RegisterError> {
    let base = row.base_revision.map(SharedRevision);
    if row.state == Stored::Draft(DraftState::Deleted) {
        return Ok(RegisterChange::Delete {
            id: row.record.id(),
            base: base.ok_or(RegisterError::Store)?,
        });
    }
    let mut record = row.record.clone();
    record.set_provenance(Provenance::Shared);
    Ok(RegisterChange::UpsertPlanning { record, base })
}

/// The state of an item once a change set that held it is accepted. An item written while the set was
/// on its way keeps its new content as a change on top of that revision.
pub(crate) fn accepted_state(
    sent: (Stored, i64),
    now: (Stored, i64),
) -> Result<Stored, RegisterError> {
    if sent == now {
        return store::transition(Some(now.0), Event::PublishAccepted);
    }
    Ok(match now.0 {
        Stored::Draft(DraftState::New) => Stored::Draft(DraftState::Edited),
        Stored::Removed => Stored::Draft(DraftState::Deleted),
        other => other,
    })
}

/// True for the refusal of a team server that does not know a command.
fn unknown_there(error: &RegisterError) -> bool {
    matches!(error, RegisterError::Server(refused)
        if matches!(refused.code, "SVC_COMMAND_UNKNOWN" | "SVC_NOT_IN_THIS_VERSION"))
}

/// The reads a team server built before planning records does not know.
fn reads_planning(request: &RegisterRead) -> bool {
    match request {
        RegisterRead::ListPlanning(_) | RegisterRead::GetPlanning { .. } => true,
        RegisterRead::Report(report) => match report.key {
            ReportKey::TargetGap | ReportKey::PatternCheck | ReportKey::TargetView => true,
            ReportKey::Roadmap => report.params.contains_key("target"),
            _ => false,
        },
        _ => false,
    }
}

/// What became of one pulled item.
pub(crate) enum Applied {
    Updated,
    Conflict,
    /// The desktop has it already.
    Same,
    /// A relation whose end has not arrived yet.
    EndMissing,
}

// ---- the connected team ----

impl Register {
    pub(crate) async fn connected(&self) -> Result<Connected, RegisterError> {
        let row: Option<(Option<String>, Option<String>, i64)> = sqlx::query_as(
            "SELECT backend_id, team_id, last_pull_revision FROM register_registers WHERE id = ?",
        )
        .bind(self.id.to_string())
        .fetch_optional(&self.inner.pool)
        .await?;
        match row {
            Some((Some(backend), Some(team), pulled)) => Ok(Connected {
                backend: BackendId::parse(&backend).map_err(|_| RegisterError::Store)?,
                team: TeamId::parse(&team).map_err(|_| RegisterError::Store)?,
                pulled,
            }),
            _ => Err(RegisterError::NotConnected),
        }
    }

    /// Connects the register to one team this desktop belongs to.
    // spec: ordin-desktop/components/RegisterService#connect_team
    // spec: ordin-desktop/components/RegisterService#RGS_NOT_CONNECTED
    pub async fn connect_team(
        &self,
        backend: BackendId,
        team_id: TeamId,
    ) -> Result<RegisterStatus, RegisterError> {
        let known = self
            .inner
            .connector
            .team_servers()
            .await?
            .iter()
            .any(|s| s.backend == backend && s.teams.iter().any(|t| t.team_id == team_id));
        if !known {
            return Err(RegisterError::NotConnected);
        }
        let _team = self.inner.team.lock().await;
        let before = match self.connected().await {
            Ok(before) => Some(before),
            Err(RegisterError::NotConnected) => None,
            Err(error) => return Err(error),
        };
        if before.is_some_and(|b| b.backend == backend && b.team == team_id) {
            return self.status().await;
        }
        // One register has one place: a team, or the folder of a repository.
        // spec: ordin-desktop/components/RegisterService#RGS-GS-1
        let foldered = self.folder().await?.is_some();
        if foldered {
            self.settle_to_leave().await?;
        }
        let writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        // spec: ordin-desktop/components/RegisterService#RGS-NR-7
        // spec: ordin-desktop/components/RegisterService#RGS_TEAM_TAKEN
        let taken: Option<i64> = sqlx::query_scalar(
            "SELECT 1 FROM register_registers WHERE backend_id = ? AND team_id = ? AND id != ?",
        )
        .bind(backend.to_string())
        .bind(team_id.to_string())
        .bind(self.id.to_string())
        .fetch_optional(&mut *tx)
        .await?;
        if taken.is_some() {
            return Err(RegisterError::TeamTaken);
        }
        if before.is_some() || foldered {
            // An item with another team's base revision keeps its content and becomes new for the new team; an
            // item deleted for the old team was never in the new one, so it is removed.
            // spec: ordin-desktop/components/RegisterService#RGS-WR-10
            unshare(&mut tx, self.id).await?;
        }
        sqlx::query(
            "UPDATE register_registers SET backend_id = ?, team_id = ?, last_pull_revision = 0, last_pull_at = NULL, \
             last_planning_pull_revision = 0 WHERE id = ?",
        )
        .bind(backend.to_string())
        .bind(team_id.to_string())
        .bind(self.id.to_string())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        drop(writer);
        lock(&self.inner.newest).remove(&self.id);
        if foldered {
            self.after_change().await;
            self.service().tell_places().await;
        }
        self.withdraw_cards().await?;
        tracing::info!(target: "ordin::register", team_id = %team_id, "register.connected");
        self.status().await
    }

    /// One command to the connected server. A refusal keeps the server's code.
    async fn ask<T: serde::de::DeserializeOwned>(
        &self,
        backend: BackendId,
        command: &str,
        input: Value,
        within: Duration,
    ) -> Result<T, RegisterError> {
        let answer = self
            .inner
            .connector
            .send_named(backend, command, input, within)
            .await?
            .map_err(|refused| RegisterError::from_server(*refused))?;
        serde_json::from_value(answer)
            .map_err(|_| ordin_server_connector::ConnectorError::BadAnswer.into())
    }

    // ---- the shared tier's reads ----

    /// Internal Logic 8: a read of the shared tier; the answer names the tier and the revision.
    // spec: ordin-desktop/components/RegisterRuntime#register_shared.read
    pub(crate) async fn read_shared(
        &self,
        request: RegisterRead,
    ) -> Result<RegisterReadAnswer, RegisterError> {
        if let Some(folder) = self.folder().await? {
            return self.read_folder(folder, request).await;
        }
        let connected = self.connected().await?;
        let answer: Result<RegisterReadAnswer, RegisterError> = self
            .ask(
                connected.backend,
                "register_shared.read",
                json!({ "team_id": connected.team, "request": request }),
                READ_WAIT,
            )
            .await;
        // An older server cannot read the request, and says no more than that.
        if matches!(&answer, Err(RegisterError::Server(refused))
            if matches!(refused.code, "SVC_INPUT_INVALID" | "RGS_REPORT_PARAM"))
            && reads_planning(&request)
        {
            self.knows_planning(connected).await?;
        }
        let answer = answer?;
        tracing::info!(
            register.tier = "shared",
            revision = answer.revision.0,
            "register.read"
        );
        Ok(answer)
    }

    /// Asks the connected server for an empty range of planning records: one built before them does not
    /// know the command.
    // spec: ordin-desktop/components/RegisterService#RGS-TP-14
    // spec: ordin-desktop/components/RegisterService#RGS_SERVER_TOO_OLD
    async fn knows_planning(&self, connected: Connected) -> Result<(), RegisterError> {
        let at = connected.pulled;
        self.planning_page(connected, at, at, None)
            .await
            .map(drop)
            .map_err(|error| {
                if unknown_there(&error) {
                    RegisterError::ServerTooOld
                } else {
                    error
                }
            })
    }

    async fn planning_page(
        &self,
        connected: Connected,
        since: i64,
        until: i64,
        cursor: Option<&str>,
    ) -> Result<SharedPullPage, RegisterError> {
        self.ask(
            connected.backend,
            "register_shared.pull_planning",
            json!({ "team_id": connected.team, "since": since, "until": until, "cursor": cursor }),
            SEND_WAIT,
        )
        .await
    }

    // ---- publish ----

    /// Internal Logic 10.
    // spec: ordin-desktop/components/RegisterService#RGS_ROLE_REFUSED
    // spec: ordin-desktop/components/RegisterService#RGS_CONFLICTS_UNRESOLVED
    pub async fn publish(
        &self,
        request: PublishRequest,
        asked_by: PublishAsker,
    ) -> Result<PublishOutcome, RegisterError> {
        if self.folder().await?.is_some() {
            return self.publish_to_folder(request, asked_by).await;
        }
        let connected = self.connected().await?;
        let team = self.membership(connected).await?;
        match asked_by {
            PublishAsker::Person => {
                let _team = self.inner.team.lock().await;
                let collected = self.collect(request.items.as_deref()).await?;
                self.send(connected, collected, &request.message, None)
                    .await
            }
            PublishAsker::Agent {
                run_id,
                agent_name,
                workspace_id,
            } => {
                let collected = self.collect(request.items.as_deref()).await?;
                self.check_server(connected, &collected).await?;
                self.ask_person(
                    &Asked::Team(connected, team),
                    collected,
                    request,
                    run_id,
                    agent_name,
                    workspace_id,
                )
                .await
            }
        }
    }

    /// The publish of a register that is shared through a repository. An agent's gets first, so that a
    /// conflict is met before the person is asked.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-13
    async fn publish_to_folder(
        &self,
        request: PublishRequest,
        asked_by: PublishAsker,
    ) -> Result<PublishOutcome, RegisterError> {
        let _team = self.inner.team.lock().await;
        match asked_by {
            PublishAsker::Person => {
                self.send_to_folder(Sending {
                    chosen: request.items.as_deref(),
                    message: &request.message,
                    agent: None,
                    standing: None,
                })
                .await
            }
            PublishAsker::Agent {
                run_id,
                agent_name,
                workspace_id,
            } => {
                self.settle_pending().await?;
                let folder = self.folder().await?.ok_or(RegisterError::NotConnected)?;
                self.get_shared(&folder).await?;
                let collected = match self.collect(request.items.as_deref()).await {
                    Err(RegisterError::ConflictsUnresolved { conflicts }) => {
                        return Ok(PublishOutcome::Refused {
                            conflicts,
                            problems: Vec::new(),
                        })
                    }
                    collected => collected?,
                };
                let place = label(&folder.place.repository, &folder.place.folder);
                self.ask_person(
                    &Asked::Folder(place),
                    collected,
                    request,
                    run_id,
                    agent_name,
                    workspace_id,
                )
                .await
            }
        }
    }

    /// Refuses a change set the connected server is too old for: one with a planning record, or with a
    /// relation of the pairs that came with them.
    async fn check_server(
        &self,
        connected: Connected,
        collected: &Collected,
    ) -> Result<(), RegisterError> {
        let mut newer = !collected.planning.is_empty();
        for change in &collected.changes {
            let RegisterChange::UpsertRelation { relation, .. } = change else {
                continue;
            };
            newer |= match relation.kind.0.as_str() {
                "improves" | WAITS_FOR => true,
                "changes" => {
                    let to: Option<String> = sqlx::query_scalar(
                        "SELECT core_type FROM register_items WHERE register_id = ? AND id = ?",
                    )
                    .bind(self.id.to_string())
                    .bind(relation.to.to_string())
                    .fetch_optional(&self.inner.pool)
                    .await?;
                    matches!(
                        to.as_deref(),
                        Some("interface" | "data_object" | "platform")
                    )
                }
                _ => false,
            };
        }
        if newer {
            self.knows_planning(connected).await?;
        }
        Ok(())
    }

    /// The person's membership of the connected team, read from the server; a reader is refused.
    async fn membership(&self, connected: Connected) -> Result<TeamMembershipView, RegisterError> {
        let teams: Vec<TeamMembershipView> = self
            .ask(connected.backend, "team.mine", json!({}), READ_WAIT)
            .await?;
        let team = teams
            .into_iter()
            .find(|t| t.team_id == connected.team)
            .ok_or(RegisterError::NotConnected)?;
        if team.role == TeamRole::Reader {
            return Err(RegisterError::RoleRefused);
        }
        Ok(team)
    }

    /// The chosen changed items, or every one, with what they need to be accepted.
    pub(crate) async fn collect(
        &self,
        chosen: Option<&[RegisterItemId]>,
    ) -> Result<Collected, RegisterError> {
        let _writer = self.inner.write.lock().await;
        let all: HashMap<RegisterItemId, ItemRow> = store::load_many(
            &self.inner.pool,
            self.id,
            "state IN ('new','edited','deleted','conflicting')",
            &[],
        )
        .await?
        .into_iter()
        .map(|row| (row.id, row))
        .collect();
        let planned: HashMap<RegisterItemId, PlanningRow> = {
            let mut conn = self.inner.pool.acquire().await?;
            planning::load_many(
                &mut conn,
                self.id,
                "state IN ('new','edited','deleted','conflicting')",
                &[],
            )
            .await?
            .into_iter()
            .map(|row| (row.record.id(), row))
            .collect()
        };
        let mut picked: HashSet<RegisterItemId> = HashSet::new();
        let mut queue: VecDeque<RegisterItemId> = match chosen {
            Some(ids) => {
                for id in ids {
                    if self.live_planning(*id).await?.is_none() {
                        self.live_row(*id).await?;
                    }
                }
                ids.iter().copied().collect()
            }
            None => all.keys().chain(planned.keys()).copied().collect(),
        };
        // The server also refuses an element whose parent or extra field it does not have, and a deleted element
        // takes its relations with it, so those come along too when they are local changes.
        // spec: ordin-desktop/components/RegisterService#RGS-WR-8
        while let Some(id) = queue.pop_front() {
            if let Some(row) = planned.get(&id).filter(|_| picked.insert(id)) {
                // spec: ordin-desktop/components/RegisterService#RGS-TP-14
                let record = &row.record;
                let deleted = |r: &PlanningRow| r.state == Stored::Draft(DraftState::Deleted);
                queue.extend(record.parent());
                if deleted(row) {
                    let below = |r: &PlanningRecord| r.goes_with().contains(&id);
                    let under = planned.values().filter(|r| deleted(r) && below(&r.record));
                    queue.extend(under.map(|r| r.record.id()));
                } else {
                    let named = record.records().into_iter().chain(record.items());
                    queue.extend(named.map(|(_, id)| id));
                }
            }
            let Some(row) = all.get(&id) else { continue };
            if !picked.insert(id) {
                continue;
            }
            let body: Value = serde_json::from_str(&row.body)?;
            let new = |id: &RegisterItemId| {
                all.get(id)
                    .is_some_and(|r| r.state == Stored::Draft(DraftState::New))
            };
            let named = ["from", "to", "parent"]
                .iter()
                .filter_map(|field| RegisterItemId::parse(body.get(*field)?.as_str()?).ok());
            queue.extend(named.filter(new));
            if row.item_kind == "element" {
                let extra = body.get("extra").and_then(Value::as_object);
                for other in all.values() {
                    let decl_used = other.item_kind == "field_decl"
                        && serde_json::from_str::<ExtraFieldDecl>(&other.body).is_ok_and(|d| {
                            Some(d.core_type.as_str()) == row.core_type.as_deref()
                                && extra.is_some_and(|e| e.contains_key(&d.key.0))
                        });
                    let taken_along = row.state == Stored::Draft(DraftState::Deleted)
                        && other.state == Stored::Draft(DraftState::Deleted)
                        && [&other.rel_from, &other.rel_to]
                            .iter()
                            .any(|end| end.as_deref() == Some(&id.to_string()));
                    if decl_used || taken_along {
                        queue.push_back(other.id);
                    }
                }
            }
        }
        let mut rows: Vec<ItemRow> = picked
            .iter()
            .filter_map(|id| all.get(id).cloned())
            .collect();
        rows.sort_by_key(|row| {
            (
                row.item_kind != "field_decl",
                row.item_kind == "relation",
                row.id,
            )
        });
        let mut planning: Vec<PlanningRow> = picked
            .iter()
            .filter_map(|id| planned.get(id).cloned())
            .collect();
        planning.sort_by_key(|row| (row.record.kind().depth(), row.record.id()));
        let conflicts: Vec<RegisterItemId> = rows
            .iter()
            .map(|r| (r.id, r.state))
            .chain(planning.iter().map(|r| (r.record.id(), r.state)))
            .filter(|(_, state)| *state == Stored::Draft(DraftState::Conflicting))
            .map(|(id, _)| id)
            .collect();
        if !conflicts.is_empty() {
            return Err(RegisterError::ConflictsUnresolved { conflicts });
        }
        if rows.is_empty() && planning.is_empty() {
            // Nothing to send: the code of the transition table.
            // spec: ordin-desktop/components/RegisterService#RGS-WR-8
            return Err(RegisterError::StateTransition);
        }
        // spec: ordin-desktop/components/RegisterService#RGS-IO-5
        if chosen.is_none() && rows.len() + planning.len() > CHANGES_MAX {
            let sent = parts::first(&rows, &planning, CHANGES_MAX)?;
            rows.retain(|row| sent.contains(&row.id));
            planning.retain(|row| sent.contains(&row.record.id()));
        }
        let changes = rows
            .iter()
            .map(change_of)
            .chain(planning.iter().map(planning_change))
            .collect::<Result<_, _>>()?;
        Ok(Collected {
            rows,
            planning,
            changes,
        })
    }

    /// Sends the change set and, when it is accepted, moves its items to the new revision.
    // spec: ordin-desktop/components/RegisterRuntime#register_shared.publish
    // spec: ordin-desktop/components/RegisterRuntime#RRT_STALE_BASE
    async fn send(
        &self,
        connected: Connected,
        collected: Collected,
        message: &str,
        agent: Option<String>,
    ) -> Result<PublishOutcome, RegisterError> {
        #[derive(serde::Deserialize)]
        struct Accepted {
            revision: SharedRevision,
        }

        self.check_server(connected, &collected).await?;
        let asker = agent.clone().unwrap_or_else(|| "person".to_owned());
        let change_set = RegisterChangeSet {
            id: RegisterChangeId::new(),
            // No component of the desktop keeps the person's name, so the author is the computer's name.
            // spec: ordin-desktop/components/RegisterService#RGS-WR-8
            author: self.inner.connector.computer_name().to_owned(),
            agent,
            message: message.to_owned(),
            changes: collected.changes.clone(),
        };
        let sent: Result<Accepted, RegisterError> = self
            .ask(
                connected.backend,
                "register_shared.publish",
                json!({ "team_id": connected.team, "change_set": change_set }),
                SEND_WAIT,
            )
            .await;
        match sent {
            Ok(Accepted { revision }) => {
                self.accepted(&collected, revision).await?;
                let items = u32::try_from(collected.count()).unwrap_or(u32::MAX);
                self.record(
                    "register_published",
                    format!("Published {items} changes to the team's register."),
                    json!({ "revision": revision, "items": items, "asker": asker }),
                )
                .await;
                self.event(
                    "register_changed",
                    json!({ "revision": revision, "items": items }),
                )
                .await;
                Ok(PublishOutcome::Published { revision, items })
            }
            Err(RegisterError::Server(refused)) if refused.code == "RRT_STALE_BASE" => {
                let conflicts = collected.local(&refused.conflicts);
                self.record(
                    "register_publish_refused",
                    "The team's register has newer changes, so nothing was published.".to_owned(),
                    json!({ "conflicts": conflicts.iter().take(1_000).collect::<Vec<_>>() }),
                )
                .await;
                Ok(PublishOutcome::Refused {
                    conflicts,
                    problems: Vec::new(),
                })
            }
            Err(error) => Err(error),
        }
    }

    /// The accepted items become clean at `revision`, in one transaction.
    async fn accepted(
        &self,
        sent: &Collected,
        revision: SharedRevision,
    ) -> Result<(), RegisterError> {
        let _writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        for row in &sent.rows {
            let Some(now) = store::load(&mut tx, self.id, row.id).await? else {
                continue;
            };
            let state = accepted_state((row.state, row.version), (now.state, now.version))?;
            store::settle(
                &mut tx,
                self.id,
                row.id,
                state,
                Some(revision.0),
                self.now(),
            )
            .await?;
        }
        for row in &sent.planning {
            let id = row.record.id();
            let Some(now) = planning::load(&mut tx, self.id, id).await? else {
                continue;
            };
            let state = accepted_state((row.state, row.version), (now.state, now.version))?;
            planning::settle(&mut tx, self.id, id, state, Some(revision.0), self.now()).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// An agent's publish: a card that lists every change, and a pending request.
    // Every approval needs a workspace: it is the tool call's.
    // spec: ordin-desktop/components/RegisterService#register_publish_requests
    // spec: ordin-desktop/components/RegisterService#RGS-WR-8
    #[allow(clippy::too_many_arguments)]
    async fn ask_person(
        &self,
        place: &Asked,
        collected: Collected,
        request: PublishRequest,
        run_id: RunId,
        agent: String,
        workspace_id: WorkspaceId,
    ) -> Result<PublishOutcome, RegisterError> {
        let hash = collected.hash()?;
        let (names, text) = self.card_text(place, &collected, &request.message).await?;
        let count = names.len();
        let named = if count > CARD_AFFECTS {
            CARD_AFFECTS - 1
        } else {
            count
        };
        let mut affects: Vec<AffectedItem> = names
            .iter()
            .take(named)
            .map(|name| AffectedItem::Record {
                label: cut(name, 200),
            })
            .collect();
        if count > named {
            affects.push(AffectedItem::Record {
                label: format!("{} more items", count - named),
            });
        }
        let where_line = match place {
            Asked::Team(_, team) => format!("The register of {}", team.team_name),
            Asked::Folder(label) => format!("The register in {label}"),
        };
        let where_line = cut(&where_line, 200);
        // spec: ordin-desktop/components/RegisterService#RGS-NR-6
        let register = self.name(&mut *self.inner.pool.acquire().await?).await?;
        let consequence =
            format!("{count} changes of \"{register}\" become part of the team's register.");
        let card = self
            .inner
            .approvals
            .request(ApprovalRequest {
                workspace_id,
                asked_by: ApprovalAsker::Run { run_id },
                question: format!("Publish the changes of {}?", cut(&agent, 80)),
                verb: "Publish".to_owned(),
                where_line: where_line.clone(),
                affects: affects.clone(),
                changes: cut(
                    &format!("{consequence} Message: {}", request.message),
                    1_000,
                ),
                content: Some(ApprovalContent::Message {
                    label: "See the changes".to_owned(),
                    text,
                    destination_note: None,
                }),
                reject_style: RejectStyle::Reject,
                show_details: true,
                proposal: ActionProposal {
                    action: format!("Publish {count} register changes"),
                    destination: where_line,
                    affects,
                    consequence,
                },
                asker: None,
                leaves_company: false,
                for_task: false,
            })
            .await
            .map_err(|error| RegisterError::passed(error.code(), error.retryable()))?;
        lock(&self.inner.waiting).insert(
            card.approval_id,
            Waiting {
                request,
                agent,
                workspace_id,
                items: collected.ids(),
            },
        );
        sqlx::query(
            "INSERT INTO register_publish_requests (approval_id, register_id, change_set_hash, run_id, state, created_at) VALUES (?,?,?,?,'pending',?)",
        )
        .bind(card.approval_id.to_string())
        .bind(self.id.to_string())
        .bind(hash)
        .bind(run_id.to_string())
        .bind(self.now().to_wire())
        .execute(&self.inner.pool)
        .await?;
        Ok(PublishOutcome::AwaitingApproval {
            approval_id: card.approval_id,
        })
    }

    /// The name of each change, and the text of **See the changes**: new items, changed items with each
    /// field before and after, and deleted items.
    async fn card_text(
        &self,
        place: &Asked,
        collected: &Collected,
        message: &str,
    ) -> Result<(Vec<String>, String), RegisterError> {
        let mut shown = Vec::with_capacity(collected.count());
        for row in &collected.rows {
            let body: Map<String, Value> = serde_json::from_str(&row.body)?;
            let name = self.name_of(row, &body).await?;
            shown.push((name, body, row.state, shared_id(row), row.base_revision));
        }
        for row in &collected.planning {
            let name = self.planning_name(&row.record).await?;
            let body = planning::body(&row.record)?;
            shown.push((
                name,
                body,
                row.state,
                Some(row.record.id()),
                row.base_revision,
            ));
        }
        let mut names = Vec::with_capacity(shown.len());
        let mut entries = Vec::with_capacity(shown.len());
        for (name, body, state, id, base_revision) in shown {
            let mut entry = match state {
                Stored::Draft(DraftState::New) => format!("New: {name}"),
                Stored::Draft(DraftState::Deleted) => format!("Deleted: {name}"),
                _ => format!("Changed: {name}"),
            };
            if let (Stored::Draft(DraftState::Edited), Some(id)) = (state, id) {
                if let Some(before) = self.published_body(place, id, base_revision).await? {
                    for field in differing_fields(&before, &body) {
                        let shown = |from: &Map<String, Value>| match from.get(&field) {
                            None | Some(Value::Null) => "nothing".to_owned(),
                            Some(Value::String(text)) => cut(text, 200),
                            Some(other) => cut(&other.to_string(), 200),
                        };
                        entry.push_str(&format!(
                            "\n  {field}: {} -> {}",
                            shown(&before),
                            shown(&body)
                        ));
                    }
                }
            }
            names.push(name);
            entries.push(entry);
        }
        let mut text = format!("Message: {message}\n");
        let mut left = entries.len();
        for entry in &entries {
            // Room is kept for the line that counts what is not shown.
            if text.chars().count() + entry.chars().count() > CARD_TEXT_MAX - 100 {
                text.push_str(&format!("\n{left} more changes are not shown here."));
                break;
            }
            text.push('\n');
            text.push_str(entry);
            left -= 1;
        }
        Ok((names, text))
    }

    pub(crate) async fn name_of(
        &self,
        row: &ItemRow,
        body: &Map<String, Value>,
    ) -> Result<String, RegisterError> {
        let text = |field: &str| body.get(field).and_then(Value::as_str).unwrap_or_default();
        if row.item_kind == "relation" {
            let mut ends = Vec::with_capacity(2);
            for end in ["from", "to"] {
                let name: Option<String> = sqlx::query_scalar(
                    "SELECT json_extract(body, '$.name') FROM register_items WHERE register_id = ? AND id = ?",
                )
                .bind(self.id.to_string())
                .bind(text(end))
                .fetch_optional(&self.inner.pool)
                .await?;
                ends.push(name.unwrap_or_default());
            }
            return Ok(format!("{} {} {}", ends[0], text("kind"), ends[1]));
        }
        Ok(if row.item_kind == "element" {
            text("name")
        } else {
            text("label")
        }
        .to_owned())
    }

    /// A planning record on the card: its kind and what it is called.
    // spec: ordin-desktop/components/RegisterService#RGS-TP-14
    pub(crate) async fn planning_name(
        &self,
        record: &PlanningRecord,
    ) -> Result<String, RegisterError> {
        let mut conn = self.inner.pool.acquire().await?;
        let app = |id: RegisterItemId| {
            sqlx::query_scalar::<_, Option<String>>(
                "SELECT json_extract(body, '$.name') FROM register_items WHERE register_id = ? AND id = ?",
            )
            .bind(self.id.to_string())
            .bind(id.to_string())
        };
        Ok(match record {
            PlanningRecord::Target(r) => format!("Target: {}", r.name),
            PlanningRecord::TargetLine(r) => {
                let outcome = match r.outcome {
                    Outcome::Keep => "Keep",
                    Outcome::Introduce => "Introduce",
                    Outcome::Change => "Change",
                    Outcome::Replace => "Replace",
                    Outcome::Retire => "Retire",
                };
                format!("Target line: {outcome} {}", r.item_name)
            }
            PlanningRecord::Pattern(r) => format!("Pattern: {}", r.name),
            // spec: ordin-desktop/components/RegisterService#RGS-TP-18
            PlanningRecord::PatternLink(r) => {
                let mut roles = HashMap::new();
                for id in r.from.into_iter().chain(r.to) {
                    let role = planning::load(&mut conn, self.id, id).await?;
                    let name = role.as_ref().and_then(|p| own_name(&p.record));
                    roles.insert(id, name.unwrap_or_default().to_owned());
                }
                link_name(r, |id| roles.get(&id).cloned())
            }
            PlanningRecord::PatternRole(r) => format!("Pattern role: {}", r.name),
            PlanningRecord::PatternFollowing(r) => {
                let name = app(r.application).fetch_optional(&mut *conn).await?;
                let pattern = planning::load(&mut conn, self.id, r.pattern).await?;
                format!(
                    "Pattern following: {} follows {}",
                    name.flatten().unwrap_or_default(),
                    pattern
                        .as_ref()
                        .and_then(|p| own_name(&p.record))
                        .unwrap_or_default()
                )
            }
            PlanningRecord::PatternException(r) => {
                let role = planning::load(&mut conn, self.id, r.role).await?;
                let name = match planning::load(&mut conn, self.id, r.following).await? {
                    Some(PlanningRow {
                        record: PlanningRecord::PatternFollowing(f),
                        ..
                    }) => app(f.application)
                        .fetch_optional(&mut *conn)
                        .await?
                        .flatten(),
                    _ => None,
                };
                format!(
                    "Pattern exception: {} for {}",
                    role.as_ref()
                        .and_then(|p| own_name(&p.record))
                        .unwrap_or_default(),
                    name.unwrap_or_default()
                )
            }
            // spec: ordin-desktop/components/RegisterService#RGS-AP-11
            PlanningRecord::Principle(_)
            | PlanningRecord::PrincipleAssessment(_)
            | PlanningRecord::PrincipleException(_) => {
                let of = match record.parent() {
                    Some(id) => planning::load(&mut conn, self.id, id).await?,
                    None => None,
                };
                let name = of.as_ref().and_then(|p| own_name(&p.record));
                principle_title(record, |_| name.map(str::to_owned)).unwrap_or_default()
            }
        })
    }

    /// The body the shared register had at the item's base revision; `None` when it is not kept there
    /// any more.
    async fn published_body(
        &self,
        place: &Asked,
        id: RegisterItemId,
        base_revision: Option<i64>,
    ) -> Result<Option<Map<String, Value>>, RegisterError> {
        let connected = match place {
            Asked::Team(connected, _) => *connected,
            Asked::Folder(_) => {
                let body: Option<String> = sqlx::query_scalar(
                    "SELECT body FROM register_shared WHERE register_id = ? AND id = ?",
                )
                .bind(self.id.to_string())
                .bind(id.to_string())
                .fetch_optional(&self.inner.pool)
                .await?;
                return Ok(body.map(|body| serde_json::from_str(&body)).transpose()?);
            }
        };
        let request = RegisterRead::History {
            id,
            from: None,
            to: None,
        };
        let answer: RegisterReadAnswer = match self
            .ask(
                connected.backend,
                "register_shared.read",
                json!({ "team_id": connected.team, "request": request }),
                READ_WAIT,
            )
            .await
        {
            Err(RegisterError::Server(refused)) if refused.code == "RRT_NOT_FOUND" => {
                return Ok(None)
            }
            other => other?,
        };
        let RegisterReadOf::History(history) = answer.answer else {
            return Ok(None);
        };
        Ok(history
            .versions
            .into_iter()
            .find(|v| Some(i64::from(v.version)) == base_revision)
            .and_then(|v| v.body.as_object().cloned()))
    }

    // ---- the card's decision ----

    /// Moves a pending request to `state`; false when it is not pending, so a card is used once.
    async fn settle_request(&self, id: ApprovalId, state: &str) -> Result<bool, RegisterError> {
        let done = sqlx::query(
            "UPDATE register_publish_requests SET state = ? WHERE register_id = ? AND approval_id = ? AND state = 'pending'",
        )
        .bind(state)
        .bind(self.id.to_string())
        .bind(id.to_string())
        .execute(&self.inner.pool)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    /// Internal Logic 5 and 10: the register changed under a card, so every pending one is withdrawn.
    pub(crate) async fn withdraw_cards(&self) -> Result<(), RegisterError> {
        for (_, id) in pending_cards(&self.inner)
            .await?
            .into_iter()
            .filter(|(register, _)| *register == self.id)
        {
            self.withdraw_card(id).await?;
        }
        Ok(())
    }

    /// Withdraws the cards that list one of these items.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-10
    pub(crate) async fn withdraw_cards_with(
        &self,
        changed: &HashSet<RegisterItemId>,
    ) -> Result<(), RegisterError> {
        for (register, id) in pending_cards(&self.inner).await? {
            let lists = lock(&self.inner.waiting)
                .get(&id)
                .is_some_and(|waiting| !waiting.items.is_disjoint(changed));
            if register == self.id && lists {
                self.withdraw_card(id).await?;
            }
        }
        Ok(())
    }

    /// Whether the card was still waiting.
    async fn withdraw_card(&self, id: ApprovalId) -> Result<bool, RegisterError> {
        let waited = self.settle_request(id, "withdrawn").await?;
        if waited {
            take_back(&self.inner, id).await;
        }
        Ok(waited)
    }

    /// The person decided on a card of this register, for the change set of `hash`.
    async fn decided(
        &self,
        id: ApprovalId,
        hash: String,
        state: &str,
    ) -> Result<(), RegisterError> {
        let waiting = lock(&self.inner.waiting).remove(&id);
        if state != "approved" {
            let to = if state == "rejected" {
                "rejected"
            } else {
                "expired"
            };
            self.settle_request(id, to).await?;
            return Ok(());
        }
        let _team = self.inner.team.lock().await;
        // Approved while the register is off in its workspace: a card whose withdrawal failed, or one made by
        // a call that was already running.
        // spec: ordin-desktop/components/RegisterService#RGS-SW-6
        let off = |w: &Waiting| !lock(&self.inner.enabled).contains(&w.workspace_id);
        if waiting.as_ref().is_some_and(off) {
            self.settle_request(id, "withdrawn").await?;
            return Ok(());
        }
        let connected = match self.folder().await? {
            Some(_) => None,
            None => Some(self.connected().await?),
        };
        let collected = match &waiting {
            Some(waiting) => match self.collect(waiting.request.items.as_deref()).await {
                Ok(collected) => Some(collected),
                Err(RegisterError::Store) => return Err(RegisterError::Store),
                // An item is gone, in conflict, or not a change any more: not what was approved.
                Err(_) => None,
            },
            None => None,
        };
        let (Some(waiting), Some(collected)) = (waiting, collected) else {
            self.settle_request(id, "withdrawn").await?;
            return Ok(());
        };
        if collected.hash()? != hash {
            self.settle_request(id, "withdrawn").await?;
            return Ok(());
        }
        if !self.settle_request(id, "sent").await? {
            return Ok(());
        }
        let message = &waiting.request.message;
        let outcome = match connected {
            Some(connected) => {
                self.send(connected, collected, message, Some(waiting.agent))
                    .await
            }
            // spec: ordin-desktop/components/RegisterService#RGS-GS-13
            None => {
                self.send_to_folder(Sending {
                    chosen: waiting.request.items.as_deref(),
                    message,
                    agent: Some((&waiting.agent, id, &hash)),
                    standing: None,
                })
                .await
            }
        };
        // A send that failed on the way marks the request refused; the changes stay in the draft for another
        // publish.
        // spec: ordin-desktop/components/RegisterService#RGS-WR-8
        if !matches!(outcome, Ok(PublishOutcome::Published { .. })) {
            sqlx::query(
                "UPDATE register_publish_requests SET state = 'refused' WHERE register_id = ? AND approval_id = ?",
            )
            .bind(self.id.to_string())
            .bind(id.to_string())
            .execute(&self.inner.pool)
            .await?;
        }
        outcome.map(drop)
    }

    // ---- pull ----

    /// Internal Logic 11.
    // spec: ordin-desktop/components/RegisterRuntime#register_shared.pull
    pub async fn pull(&self) -> Result<PullOutcome, RegisterError> {
        let _team = self.inner.team.lock().await;
        if self.folder().await?.is_some() {
            self.settle_pending().await?;
            // The settling may have moved the state.
            let folder = self.folder().await?.ok_or(RegisterError::NotConnected)?;
            return Ok(self.get_shared(&folder).await?.outcome);
        }
        let connected = self.connected().await?;
        let mut since = connected.pulled;
        let mut cursor: Option<String> = None;
        let mut outcome = PullOutcome {
            updated: 0,
            new_conflicts: 0,
            revision: SharedRevision(since),
            left_out: 0,
        };
        let mut waiting: Vec<SharedItem> = Vec::new();
        loop {
            let page: SharedPullPage = self
                .ask(
                    connected.backend,
                    "register_shared.pull",
                    json!({ "team_id": connected.team, "since": since, "cursor": cursor }),
                    SEND_WAIT,
                )
                .await?;
            if page.revision.0 < since {
                // The server went back to an earlier copy of its data (TeamServer.md): start again.
                since = 0;
                cursor = None;
                sqlx::query(
                    "UPDATE register_registers SET last_planning_pull_revision = 0 WHERE id = ?",
                )
                .bind(self.id.to_string())
                .execute(&self.inner.pool)
                .await?;
                continue;
            }
            outcome.revision = page.revision;
            let last = page.items.last().map_or(since, |item| item.revision.0);
            waiting.extend(page.items);
            let more = page.next.is_some();
            let reached = if more { last - 1 } else { page.revision.0 };
            waiting = self
                .apply_page(waiting, reached.max(since), !more, &mut outcome)
                .await?;
            cursor = page.next;
            if !more {
                break;
            }
        }
        self.pull_planning(connected, &mut outcome).await?;
        self.refresh_decls().await?;
        if outcome.updated > 0 || outcome.new_conflicts > 0 {
            self.event(
                "register_changed",
                json!({ "revision": outcome.revision, "items": outcome.updated }),
            )
            .await;
        }
        tracing::info!(
            register.action = "pull",
            updated = outcome.updated,
            conflicts = outcome.new_conflicts,
            revision = outcome.revision.0,
            "register.pulled"
        );
        Ok(outcome)
    }

    /// The planning records up to the revision the elements were pulled to. They are applied together,
    /// because a record may have changed before the one it is under. An older server has none: the pull
    /// still succeeds.
    // spec: ordin-desktop/components/RegisterService#RGS-TP-14
    async fn pull_planning(
        &self,
        connected: Connected,
        outcome: &mut PullOutcome,
    ) -> Result<(), RegisterError> {
        let until = outcome.revision.0;
        let pulled: i64 = sqlx::query_scalar(
            "SELECT last_planning_pull_revision FROM register_registers WHERE id = ?",
        )
        .bind(self.id.to_string())
        .fetch_one(&self.inner.pool)
        .await?;
        let since = if pulled > until { 0 } else { pulled };
        let mut items: Vec<SharedItem> = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let page = self
                .planning_page(connected, since, until, cursor.as_deref())
                .await;
            let page = match page {
                Err(error) if unknown_there(&error) => return Ok(()),
                page => page?,
            };
            items.extend(page.items);
            cursor = page.next;
            if cursor.is_none() {
                break;
            }
        }
        items.sort_by_key(|item| {
            let place = match &item.change {
                RegisterChange::UpsertPlanning { record, .. } => record.kind().depth(),
                _ => u8::MAX,
            };
            (place, item.revision.0)
        });
        let _writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        for item in &items {
            match self.apply_planning(&mut tx, item).await? {
                Applied::Updated => outcome.updated += 1,
                Applied::Conflict => outcome.new_conflicts += 1,
                Applied::Same | Applied::EndMissing => {}
            }
        }
        sqlx::query("UPDATE register_registers SET last_planning_pull_revision = ? WHERE id = ?")
            .bind(until)
            .bind(self.id.to_string())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// One pulled planning record, by the same table as [`Self::apply_shared`].
    pub(crate) async fn apply_planning(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        item: &SharedItem,
    ) -> Result<Applied, RegisterError> {
        let revision = item.revision.0;
        let clean = Stored::Draft(DraftState::Clean);
        let (id, record) = match &item.change {
            RegisterChange::UpsertPlanning { record, .. } => (record.id(), Some(record)),
            RegisterChange::Delete { id, .. } => (*id, None),
            _ => return Ok(Applied::Same),
        };
        let row = planning::load(tx, self.id, id).await?;
        let live = row.as_ref().filter(|r| r.state != Stored::Removed);
        let Some(record) = record else {
            return match live {
                None => Ok(Applied::Same),
                Some(PlanningRow {
                    state: Stored::Draft(DraftState::Clean | DraftState::Deleted),
                    ..
                }) => {
                    planning::settle(tx, self.id, id, Stored::Removed, Some(revision), self.now())
                        .await?;
                    Ok(Applied::Updated)
                }
                Some(row) => {
                    self.planning_conflict(tx, row, &Value::Null, revision)
                        .await
                }
            };
        };
        if let Some(row) = live {
            let (mine, theirs) = (planning::body(&row.record)?, planning::body(record)?);
            if differing_fields(&mine, &theirs).is_empty()
                && row.state != Stored::Draft(DraftState::Deleted)
            {
                // Only what the service wrote may differ: a newer one is taken, and one that is not
                // newer leaves what was written here since.
                // spec: ordin-desktop/components/RegisterService#RGS-AP-11
                let written = |key: &&str| mine.get(*key) != theirs.get(*key);
                let differs = planning::WRITTEN.iter().any(written);
                if row.base_revision == Some(revision) && (row.state == clean || differs) {
                    return Ok(Applied::Same);
                }
                planning::clear_conflict(tx, self.id, id).await?;
                if differs {
                    return self
                        .take_theirs(tx, Some(row), record, clean, revision)
                        .await;
                }
                planning::settle(tx, self.id, id, clean, Some(revision), self.now()).await?;
                return Ok(Applied::Updated);
            }
            if row.state != clean {
                if row.base_revision == Some(revision) {
                    return Ok(Applied::Same);
                }
                let theirs = Value::Object(theirs);
                return self.planning_conflict(tx, row, &theirs, revision).await;
            }
        }
        let state = match live {
            Some(row) => store::transition(Some(row.state), Event::PullNewer)?,
            None => clean,
        };
        self.take_theirs(tx, row.as_ref(), record, state, revision)
            .await
    }

    /// Writes the pulled record in place of the one here.
    async fn take_theirs(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        row: Option<&PlanningRow>,
        record: &PlanningRecord,
        state: Stored,
        revision: i64,
    ) -> Result<Applied, RegisterError> {
        let mut record = record.clone();
        record.set_provenance(Provenance::Shared);
        let (base, now) = (Some(revision), self.now());
        planning::write(tx, self.id, row, &record, state, base, now).await?;
        Ok(Applied::Updated)
    }

    async fn planning_conflict(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        row: &PlanningRow,
        theirs: &Value,
        revision: i64,
    ) -> Result<Applied, RegisterError> {
        let already = row.state == Stored::Draft(DraftState::Conflicting);
        let state = store::transition(Some(row.state), Event::PullNewer)?;
        let id = row.record.id();
        planning::record_conflict(tx, self.id, id, theirs, revision).await?;
        planning::settle(tx, self.id, id, state, row.base_revision, self.now()).await?;
        Ok(if already {
            Applied::Updated
        } else {
            Applied::Conflict
        })
    }

    /// Applies the items in one transaction and moves the last pulled revision to `reached`. Answers the
    /// relations whose ends come later; the pulled revision stays below them, so that a pull that stops
    /// here fetches them again.
    async fn apply_page(
        &self,
        mut items: Vec<SharedItem>,
        reached: i64,
        last: bool,
        outcome: &mut PullOutcome,
    ) -> Result<Vec<SharedItem>, RegisterError> {
        items.sort_by_key(|item| {
            let place = match &item.change {
                RegisterChange::DeclareField { .. } => 0,
                RegisterChange::UpsertElement { .. } => 1,
                RegisterChange::UpsertRelation { .. } => 2,
                // A planning record comes from its own pull.
                RegisterChange::Delete { .. } | RegisterChange::UpsertPlanning { .. } => 3,
            };
            (place, item.revision.0)
        });
        let _writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        let mut later = Vec::new();
        for item in items {
            match self.apply_shared(&mut tx, &item).await? {
                Applied::Updated => outcome.updated += 1,
                Applied::Conflict => outcome.new_conflicts += 1,
                Applied::Same => {}
                Applied::EndMissing if last => {
                    tracing::warn!(target: "ordin::register", revision = item.revision.0, "register.pulled_end_missing");
                }
                Applied::EndMissing => later.push(item),
            }
        }
        let reached = later
            .iter()
            .map(|item| item.revision.0 - 1)
            .fold(reached, i64::min);
        sqlx::query(
            "UPDATE register_registers SET last_pull_revision = ?, last_pull_at = ? WHERE id = ?",
        )
        .bind(reached.max(0))
        .bind(self.now().to_wire())
        .bind(self.id.to_string())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(later)
    }

    /// One pulled item by the table of Internal Logic 4: a local edit or deletion is never overwritten.
    pub(crate) async fn apply_shared(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        item: &SharedItem,
    ) -> Result<Applied, RegisterError> {
        let revision = item.revision.0;
        let content = match &item.change {
            RegisterChange::UpsertElement { element, .. } => {
                Some(Content::Element(element.clone()))
            }
            RegisterChange::UpsertRelation { relation, .. } => {
                Some(Content::Relation(relation.clone()))
            }
            RegisterChange::DeclareField { decl, .. } => Some(Content::Declaration(
                declaration_id(decl.core_type.as_str(), &decl.key.0),
                decl.clone(),
            )),
            RegisterChange::Delete { .. } => None,
            RegisterChange::UpsertPlanning { .. } => return Ok(Applied::Same),
        };
        let row = match &item.change {
            RegisterChange::DeclareField { decl, .. } => self.declaration_row(tx, decl).await?,
            RegisterChange::Delete { id, .. } => match store::load(tx, self.id, *id).await? {
                Some(row) => Some(row),
                None => self.declaration_named(tx, *id).await?,
            },
            _ => match &content {
                Some(content) => store::load(tx, self.id, content.id()).await?,
                None => None,
            },
        };
        // A removed row keeps its number of versions; its content is not a local change.
        let live = row.as_ref().filter(|r| r.state != Stored::Removed);
        let Some(content) = content else {
            let Some(row) = live else {
                return Ok(Applied::Same);
            };
            return match row.state {
                // A deletion that arrives removes a clean item, and one deleted here too; one with local edits
                // becomes conflicting, with the deletion as the other side.
                // spec: ordin-desktop/components/RegisterService#RGS-WR-3
                Stored::Draft(DraftState::Clean | DraftState::Deleted) => {
                    store::settle(
                        tx,
                        self.id,
                        row.id,
                        Stored::Removed,
                        Some(revision),
                        self.now(),
                    )
                    .await?;
                    Ok(Applied::Updated)
                }
                _ => self.conflict(tx, row, "null".to_owned(), revision).await,
            };
        };
        if let Content::Relation(relation) = &content {
            for end in [relation.from, relation.to] {
                if store::load(tx, self.id, end).await?.is_none() {
                    return Ok(Applied::EndMissing);
                }
            }
        }
        if let Some(row) = live {
            let mine: Map<String, Value> = serde_json::from_str(&row.body)?;
            let theirs: Map<String, Value> = serde_json::from_str(&content.body()?)?;
            if differing_fields(&mine, &theirs).is_empty()
                && row.state != Stored::Draft(DraftState::Deleted)
            {
                // A publish whose answer was lost comes back as a pull of the same content: nothing is in
                // conflict, and the item is clean at the shared revision.
                // spec: ordin-desktop/components/RegisterService#RGS-WR-3
                if row.base_revision == Some(revision)
                    && row.state == Stored::Draft(DraftState::Clean)
                {
                    return Ok(Applied::Same);
                }
                store::clear_conflict(tx, self.id, row.id).await?;
                let clean = Stored::Draft(DraftState::Clean);
                store::settle(tx, self.id, row.id, clean, Some(revision), self.now()).await?;
                return Ok(Applied::Updated);
            }
            if row.state != Stored::Draft(DraftState::Clean) {
                if row.base_revision == Some(revision) {
                    // The change was made on top of this very revision.
                    return Ok(Applied::Same);
                }
                return self.conflict(tx, row, content.body()?, revision).await;
            }
        }
        let state = match live {
            Some(row) => store::transition(Some(row.state), Event::PullNewer)?,
            // An item that arrives for the first time is clean.
            // spec: ordin-desktop/components/RegisterService#RGS-WR-3
            None => Stored::Draft(DraftState::Clean),
        };
        content
            .write(
                self,
                tx,
                row.as_ref(),
                state,
                Some(revision),
                &Provenance::Shared,
            )
            .await?;
        Ok(Applied::Updated)
    }

    /// Keeps the local content and records the other side beside it.
    async fn conflict(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        row: &ItemRow,
        theirs: String,
        revision: i64,
    ) -> Result<Applied, RegisterError> {
        let already = row.state == Stored::Draft(DraftState::Conflicting);
        let state = store::transition(Some(row.state), Event::PullNewer)?;
        store::record_conflict(
            tx,
            self.id,
            row.id,
            &theirs,
            Some(revision),
            &Provenance::Shared.stored(),
        )
        .await?;
        store::set_state(tx, self.id, row.id, state, self.now()).await?;
        Ok(if already {
            Applied::Updated
        } else {
            Applied::Conflict
        })
    }

    /// The local row of a declaration, found by its core type and key.
    pub(crate) async fn declaration_row(
        &self,
        conn: &mut SqliteConnection,
        decl: &ExtraFieldDecl,
    ) -> Result<Option<ItemRow>, RegisterError> {
        self.declaration_of(conn, decl.core_type, &decl.key).await
    }

    pub(crate) async fn declaration_of(
        &self,
        conn: &mut SqliteConnection,
        core_type: CoreType,
        key: &FieldKey,
    ) -> Result<Option<ItemRow>, RegisterError> {
        Ok(store::load_many(
            conn,
            self.id,
            "item_kind = 'field_decl' AND json_extract(body, '$.core_type') = ? AND json_extract(body, '$.key') = ? \
             ORDER BY state = 'removed' LIMIT 1",
            &[core_type.as_str().to_owned(), key.0.clone()],
        )
        .await?
        .pop())
    }

    /// The local row of the declaration the shared register calls `id`.
    async fn declaration_named(
        &self,
        conn: &mut SqliteConnection,
        id: RegisterItemId,
    ) -> Result<Option<ItemRow>, RegisterError> {
        Ok(
            store::load_many(conn, self.id, "item_kind = 'field_decl'", &[])
                .await?
                .into_iter()
                .find(|row| shared_id(row) == Some(id)),
        )
    }

    /// The Journal entry of a publish; it names counts and ids, never the items' text.
    pub(crate) async fn record(&self, kind: &str, summary: String, data: Value) {
        let entry = NewJournalEntry {
            kind: kind.to_owned(),
            component: "register".to_owned(),
            run_id: None,
            crew_run_id: None,
            workspace_id: None,
            summary,
            data,
        };
        if let Err(error) = self.inner.journal.append_entry(entry).await {
            tracing::warn!(target: "ordin::register", kind, error = %error, "register.entry_failed");
        }
    }
}

/// Takes a card whose request is settled away from the person.
pub(crate) async fn take_back(inner: &Inner, id: ApprovalId) {
    lock(&inner.waiting).remove(&id);
    if let Err(error) = inner.approvals.withdraw(id).await {
        tracing::warn!(target: "ordin::register", code = error.code(), "register.withdraw_failed");
    }
}

/// Every publish card that waits, with the register it was asked for.
pub(crate) async fn pending_cards(
    inner: &Inner,
) -> Result<Vec<(RegisterId, ApprovalId)>, RegisterError> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT register_id, approval_id FROM register_publish_requests WHERE state = 'pending'",
    )
    .fetch_all(&inner.pool)
    .await?;
    Ok(rows
        .iter()
        .filter_map(|(register, id)| {
            Some((
                RegisterId::parse(register).ok()?,
                ApprovalId::parse(id).ok()?,
            ))
        })
        .collect())
}

// ---- what every register shares ----

impl RegisterService {
    /// The team servers this desktop is paired with, for **Connect to a team…**.
    pub async fn team_servers(&self) -> Result<Vec<TeamServerView>, RegisterError> {
        Ok(self.inner.connector.team_servers().await?)
    }

    /// Another desktop published to `team` (OrdinDesktop.md DSK-RG-1): the status shows it until the
    /// next pull.
    // The program cannot know whether the register view is open, and the Command Bridge keeps this event from
    // the windows (SC-TS-3). The status carries the newer revision; the open view reads the status every few
    // seconds and asks for the pull itself.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-1
    // spec: ordin-desktop/components/RegisterService#RGS-WR-2
    pub async fn team_revision(&self, backend: BackendId, team: TeamId, revision: i64) {
        let found: Result<Option<String>, sqlx::Error> = sqlx::query_scalar(
            "SELECT id FROM register_registers WHERE backend_id = ? AND team_id = ?",
        )
        .bind(backend.to_string())
        .bind(team.to_string())
        .fetch_optional(&self.inner.pool)
        .await;
        let id = found
            .ok()
            .flatten()
            .and_then(|id| RegisterId::parse(&id).ok());
        if let Some(id) = id {
            let mut newest = lock(&self.inner.newest);
            let known = newest.entry(id).or_default();
            *known = (*known).max(revision);
        }
    }

    /// Withdraws the publish cards that wait and were asked for from one workspace. A failure does not keep
    /// the others, and the first is returned.
    // spec: ordin-desktop/components/RegisterService#RGS-OR-2
    // spec: ordin-desktop/components/RegisterService#RGS-SW-6
    pub(crate) async fn withdraw_cards_of(
        &self,
        workspace_id: WorkspaceId,
    ) -> Result<(), RegisterError> {
        let mut outcome = Ok(());
        for (register, id) in pending_cards(&self.inner).await? {
            let from = lock(&self.inner.waiting).get(&id).map(|w| w.workspace_id);
            if from == Some(workspace_id) {
                if let Err(error) = self.one(register).withdraw_card(id).await {
                    outcome = outcome.and(Err(error));
                }
            }
        }
        outcome
    }

    /// The person decided on a card (`approval_decided`): it is carried out on the register it was asked
    /// for.
    async fn decided(&self, id: ApprovalId, state: &str) -> Result<(), RegisterError> {
        let mine: Option<(String, String)> = sqlx::query_as(
            "SELECT register_id, change_set_hash FROM register_publish_requests WHERE approval_id = ? AND state = 'pending'",
        )
        .bind(id.to_string())
        .fetch_optional(&self.inner.pool)
        .await?;
        let Some((register, hash)) = mine else {
            return Ok(());
        };
        let register = RegisterId::parse(&register).map_err(|_| RegisterError::Store)?;
        self.one(register).decided(id, hash, state).await
    }

    /// Internal Logic 1: listens for the decisions. A card left from an earlier run of the program has
    /// no change set behind it any more.
    pub(crate) async fn listen_for_decisions(&self) -> Result<(), RegisterError> {
        for (register, _) in pending_cards(&self.inner).await? {
            self.one(register).withdraw_cards().await?;
        }
        self.inner.journal.subscribe(std::sync::Arc::new(Decisions {
            inner: std::sync::Arc::downgrade(&self.inner),
        }));
        Ok(())
    }

    /// Decisions the Journal could not deliver are read from the Approval Service.
    async fn catch_up(&self) -> Result<(), RegisterError> {
        for (_, id) in pending_cards(&self.inner).await? {
            if let Ok(record) = self.inner.approvals.get(id).await {
                let state = serde_json::to_value(record.state)?;
                match state.as_str() {
                    Some("pending") | None => {}
                    Some(state) => self.decided(id, state).await?,
                }
            }
        }
        Ok(())
    }
}

pub(crate) fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    text.chars().take(max - 1).chain(['…']).collect()
}

/// Forwards `approval_decided` to the service. It holds the service weakly, because the Journal holds
/// the sink and the service holds the Journal, and it never keeps the Journal's delivery waiting.
struct Decisions {
    inner: Weak<Inner>,
}

impl Decisions {
    fn service(&self) -> Option<RegisterService> {
        self.inner.upgrade().map(|inner| RegisterService { inner })
    }
}

fn log_decision(outcome: Result<(), RegisterError>) {
    if let Err(error) = outcome {
        tracing::warn!(target: "ordin::register", code = error.code(), "register.publish_failed");
    }
}

#[async_trait]
impl EventSink for Decisions {
    fn name(&self) -> &'static str {
        "register"
    }

    async fn deliver(&self, event: &JournalEvent) {
        if event.kind != "approval_decided" {
            return;
        }
        let text = |field: &str| event.data.get(field).and_then(Value::as_str);
        let (Some(id), Some(state)) = (
            text("approval_id").and_then(|id| ApprovalId::parse(id).ok()),
            text("state").map(str::to_owned),
        ) else {
            return;
        };
        if let Some(service) = self.service() {
            tokio::spawn(async move { log_decision(service.decided(id, &state).await) });
        }
    }

    async fn lagged(&self, _next_seq: u64) {
        if let Some(service) = self.service() {
            tokio::spawn(async move { log_decision(service.catch_up().await) });
        }
    }
}

/// Only the local tier is read from this computer.
pub(crate) fn is_shared(tier: Tier) -> bool {
    tier == Tier::Shared
}
