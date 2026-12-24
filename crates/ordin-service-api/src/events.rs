//! The event catalogue, its decoding from the Journal's records and its transport form
//! (ServiceApi.md *Event catalogue*; Internal Logic 6–8).

use ordin_types::domain::register::{TeamFunction, TeamRevision};
use ordin_types::domain::{
    ApprovalState, BrandPackSource, CredentialKind, CrewRunState, HarnessKind, RunState, RunStep,
    ServerConnectionState,
};
use ordin_types::id::TeamId;
use ordin_types::prelude::*;
use ordin_types::wire::knowledge_query::UnansweredSource;
use ordin_types::wire::{ApprovalCard, StartUpReportItem, StartUpSubject};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::blocks::Block;
use crate::commands::identity::SignInState;
use crate::commands::localisation::{ActiveLocale, LanguageChangeKind};
use crate::commands::ordin::MessageAuthor;
use crate::commands::setup::SetupProgress;
use crate::commands::MemoryModelsView;
use crate::wire::{EventEnvelope, ServiceApiVersion};

/// The largest serialised event `data` (LW-6).
pub const MAX_EVENT_DATA_BYTES: usize = 256 * 1024;

const EVENT_INVALID: &str = "SVC_EVENT_INVALID";
const EVENT_TOO_LARGE: &str = "SVC_EVENT_TOO_LARGE";

// The variants are the spec's; a block or a card is carried inline, as 2C wire §1 writes them.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ServiceEvent {
    // ---- 2C wire §1, unchanged ----
    /// A `Run`'s state changed (04 — Run lifecycle).
    RunStateChanged {
        run_id: RunId,
        state: RunState,
    },
    /// One observable progress line, or a tool count (ADR-068 "What happened").
    RunProgress {
        run_id: RunId,
        progress: RunProgress,
    },
    /// A stated or changed plan (ADR-068); `steps` are `RunStep`s of the new plan version.
    PlanChanged {
        run_id: RunId,
        plan_version: u32,
        steps: Vec<RunStep>,
    },
    /// One step's mark changed (ADR-068).
    StepMarked {
        run_id: RunId,
        plan_version: u32,
        position: u8,
        mark: StepMark,
    },
    /// The start-up report of a run or crew run is ready (G9, P5).
    StartUpReportReady {
        subject: StartUpSubject,
        items: Vec<StartUpReportItem>,
    },
    ApprovalRequested {
        card: ApprovalCard,
    },
    ApprovalDecided {
        approval_id: ApprovalId,
        state: ApprovalState,
        decided_on: String,
    },
    CrewRoundChanged {
        crew_run_id: CrewRunId,
        round: u32,
        state: CrewRunState,
    },
    /// A block Ordin or an agent showed, after it passed the block check, or the person's own message
    /// (OrdinHost.md OH-MSG-1).
    BlockShown {
        workspace_id: WorkspaceId,
        block_id: BlockId,
        block: Block,
        /// Who the block is from; absent means Ordin (events from an earlier ordin server carry none).
        // spec: ordin-desktop/components/ServiceApi#SVC-R1-9
        #[serde(default, skip_serializing_if = "Option::is_none")]
        author: Option<MessageAuthor>,
    },
    /// Remote API only: `Last-Event-ID` is older than the journal keeps; reload by commands.
    Reset,
    // ---- added in 1.0 by this spec (chosen here) ----
    /// Desktop only, on the desktop's own backend: a paired server's link state changed (02:589).
    /// Emitted by the Server Connector.
    ServerStateChanged {
        server_connection_id: ServerConnectionId,
        state: ServerConnectionState,
        #[serde(skip_serializing_if = "Option::is_none")]
        as_of: Option<Timestamp>,
    },
    /// Something in a workspace's tree changed (a place, an agent, a workflow, a dashboard); the
    /// screens reload it with `workspaces.tree`.
    WorkspaceChanged {
        workspace_id: WorkspaceId,
    },
    /// An item was added to or settled in *Needs you*; reload with `home.needs_you`.
    NeedsYouChanged {
        workspace_id: WorkspaceId,
    },
    /// A shown block whose event would exceed 256 KiB; fetch it with `ordin.block`.
    BlockAvailable {
        workspace_id: WorkspaceId,
        block_id: BlockId,
    },
    /// The active locale changed (the person's choice or a newer profile). Emitted by the program
    /// from Localisation; `ActiveLocale` restated from Localisation.md (SA-RECON-04).
    LocaleChanged {
        active: ActiveLocale,
    },
    /// A language's wording changed (edited, restored, checked, confirmed, imported, removed, or
    /// drafted by Ordin). Emitted by the program from Localisation's `language_changes()`; payload
    /// restated from Localisation.md (SA-RECON-04; amended January 2026, ADR-109).
    LanguageChanged {
        locale: String,
        change: LanguageChangeKind,
    },
    /// Desktop only: the active brand pack changed (Brand.md's payload).
    BrandChanged {
        brand_identifier: String,
        version: String,
        source: BrandPackSource,
    },
    /// Getting ready progressed (Setup Assistant's payload); reload with `setup.status`.
    SetupProgress {
        progress: SetupProgress,
    },
    /// A sign-in's state changed (Identity and Credentials' payload); reload with `identity.list`.
    /// `credential_kind`, not `kind`: `kind` is the event's own tag (SA-CLOSE-02).
    SignInChanged {
        credential_id: CredentialId,
        credential_kind: CredentialKind,
        state: SignInState,
    },
    /// The workspace's front doors changed (added, removed, a company entry applied or withdrawn,
    /// or a front door's `about` read anew). Reload with `knowledge_agents.list`.
    /// Emitted by the Knowledge Query Client (amended January 2026, ADR-113).
    KnowledgeAgentsChanged {
        workspace_id: WorkspaceId,
    },
    /// Desktop only: the state of memory's models changed, or bytes arrived (at most once a second).
    /// Emitted by the desktop program (ServiceApi.md amendment 2026-01-28, SVC-MD-2).
    // spec: ordin-desktop/components/ServiceApi#SVC-MD-2
    MemoryModelsChanged {
        models: MemoryModelsView,
    },
    /// Late results arrived from knowledge agents for one recall, after the first deadline and
    /// before the second. Emitted by the Memory Service (amended January 2026, ADR-113).
    MoreFound {
        workspace_id: WorkspaceId,
        recall_id: MemoryRecallId,
        added: u16,
        unanswered: Vec<UnansweredSource>,
    },
    /// Whether Ordin is working on a turn in a workspace, and what it is doing. Emitted by the Ordin
    /// Host (ServiceApi.md SVC-WK-1, OrdinHost.md OH-WK-1); `doing` 1–80 characters; `now` 1–160
    /// characters, the latest progress line of Ordin's run (SVC-WK-3).
    // spec: ordin-desktop/components/ServiceApi#SVC-WK-1
    OrdinTurnChanged {
        workspace_id: WorkspaceId,
        state: OrdinTurnState,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        doing: Option<String>,
        /// What Ordin's run is doing now, in the words a helper's run shows (SVC-WK-3).
        // spec: ordin-desktop/components/ServiceApi#SVC-WK-3
        #[serde(default, skip_serializing_if = "Option::is_none")]
        now: Option<String>,
        since: Timestamp,
        /// Why the turn ended without an answer; only with `state` `idle` (SVC-WK-2).
        // spec: ordin-desktop/components/ServiceApi#SVC-WK-2
        #[serde(default, skip_serializing_if = "Option::is_none")]
        failure: Option<OrdinTurnFailure>,
        /// What Ordin's run is waiting for; only with `state` `working` (SVC-WK-4).
        // spec: ordin-desktop/components/ServiceApi#SVC-WK-4
        #[serde(default, skip_serializing_if = "Option::is_none")]
        waiting: Option<OrdinTurnWaiting>,
        /// The harness to sign in to; only with `waiting` `sign_in` (SVC-WK-4).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        harness: Option<HarnessKind>,
    },
    /// The pages of a workspace changed: written, edited, removed or restored. Reload with
    /// `knowledge.list`. Emitted by the Knowledge Service (KnowledgeService.md KS-PC-1).
    // spec: ordin-desktop/components/ServiceApi#SVC-PC-1
    KnowledgePagesChanged {
        workspace_id: WorkspaceId,
    },
    /// Folders of a place changed on disk: reread those open folders, or every open folder of the
    /// place when `folders` is `["*"]`. At most once every 500 ms per place; `folders` sorted, at
    /// most 50. Emitted by the program from the File Service's changes (ServiceApi.md SVC-FO-7).
    // spec: ordin-desktop/components/ServiceApi#SVC-FO-7
    PlaceChanged {
        place_id: PlaceId,
        folders: Vec<String>,
    },
    /// Who holds a workspace's conversation: the agent's name (1–120 characters) when Ordin has
    /// handed it to an agent, none when it came back to Ordin. Emitted by the Ordin Host on hand-over
    /// and return (OrdinHost.md OH-DC-2, OH-DC-5); an older client ignores the kind.
    // spec: ordin-desktop/components/ServiceApi#SVC-AB-3
    ConversationHeldChanged {
        workspace_id: WorkspaceId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        agent_name: Option<String>,
    },
    /// Desktop only: Ordin's memory reached the protect level, a session or program was stopped at the
    /// critical level, or memory fell back. Emitted by the program's memory watchdog (ServiceApi.md
    /// SVC-MW-1, OrdinDesktop.md DSK-MW-6, DSK-MW-7); an older client ignores the kind.
    // spec: ordin-desktop/components/ServiceApi#SVC-MW-1
    MemoryAlert {
        level: MemoryAlertLevel,
        total_mb: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<MemoryAlertUnit>,
    },
    /// A team server's team has a newer revision; the modules that share with that team pull it. Sent
    /// by the Remote API of a team-profile server only, never written to a journal: its envelope's
    /// `seq` is the last journal sequence number received, and moves nothing (RemoteApi.md
    /// RAPI-TS-2).
    // spec: ordin-desktop/phase-2c-shared-types-wire#W-TS-2
    // spec: ordin-desktop/components/ServerConnector#SC-TS-3
    TeamRevision {
        team_id: TeamId,
        revision: TeamRevision,
        function: TeamFunction,
    },
}

/// The level `memory_alert` carries (SVC-MW-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MemoryAlertLevel {
    /// The protect level is reached; the banner names the largest unit.
    High,
    /// The critical level was reached and Ordin stopped the unit.
    CriticalStopped,
    /// Memory fell below the protect level; the banner goes.
    Clear,
}

/// What a `memory_alert` unit is (SVC-MW-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MemoryUnitKind {
    /// An agent's session with every process under it.
    AgentSession,
    /// Another program Ordin started, with every process under it.
    Helper,
    /// Ordin's own process.
    Ordin,
}

/// The growing or stopped part of Ordin's memory (SVC-MW-1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct MemoryAlertUnit {
    pub kind: MemoryUnitKind,
    pub mb: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_id: Option<RunId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// The state `ordin_turn_changed` carries (SVC-WK-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OrdinTurnState {
    Working,
    Idle,
}

/// Why a turn ended without an answer, carried by an `idle` `ordin_turn_changed` (SVC-WK-2). A closed
/// set: any other word fails decoding and is refused with `SVC_EVENT_INVALID`.
// spec: ordin-desktop/components/ServiceApi#SVC-WK-2
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OrdinTurnFailure {
    /// No answer within the turn's limit.
    Timeout,
    /// The turn could not be handed to the run.
    NotSent,
    /// The run ended the turn without text.
    Lost,
    /// The run answered with no text.
    EmptyReply,
    /// The run of Ordin ended while it was working.
    RunEnded,
}

/// What Ordin's run is waiting for while its turn is `working` (SVC-WK-4). A closed set: any other
/// word fails decoding and is refused with `SVC_EVENT_INVALID`.
// spec: ordin-desktop/components/ServiceApi#SVC-WK-4
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OrdinTurnWaiting {
    /// The harness is signed out; the person signs in.
    SignIn,
    /// An action waits for the person's approval.
    Approval,
    /// The decision is made elsewhere, in Slack.
    DecisionElsewhere,
}

impl OrdinTurnFailure {
    /// The word as it is logged and sent.
    pub fn as_str(self) -> &'static str {
        match self {
            OrdinTurnFailure::Timeout => "timeout",
            OrdinTurnFailure::NotSent => "not_sent",
            OrdinTurnFailure::Lost => "lost",
            OrdinTurnFailure::EmptyReply => "empty_reply",
            OrdinTurnFailure::RunEnded => "run_ended",
        }
    }
}

/// An event refused before it is sent (`SVC_EVENT_INVALID`, `SVC_EVENT_TOO_LARGE`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{code}")]
pub struct EventError {
    pub code: &'static str,
}

fn invalid() -> EventError {
    EventError {
        code: EVENT_INVALID,
    }
}

/// True for a BCP 47 tag of 2–35 characters (the `locale_changed` and `language_changed` limits).
fn is_locale(tag: &str) -> bool {
    (2..=35).contains(&tag.chars().count())
        && tag.starts_with(|c: char| c.is_ascii_alphabetic())
        && tag
            .split('-')
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric()))
}

impl ServiceEvent {
    pub fn kind(&self) -> EventKind {
        match self {
            ServiceEvent::RunStateChanged { .. } => EventKind::RunStateChanged,
            ServiceEvent::RunProgress { .. } => EventKind::RunProgress,
            ServiceEvent::PlanChanged { .. } => EventKind::PlanChanged,
            ServiceEvent::StepMarked { .. } => EventKind::StepMarked,
            ServiceEvent::StartUpReportReady { .. } => EventKind::StartUpReportReady,
            ServiceEvent::ApprovalRequested { .. } => EventKind::ApprovalRequested,
            ServiceEvent::ApprovalDecided { .. } => EventKind::ApprovalDecided,
            ServiceEvent::CrewRoundChanged { .. } => EventKind::CrewRoundChanged,
            ServiceEvent::BlockShown { .. } => EventKind::BlockShown,
            ServiceEvent::Reset => EventKind::Reset,
            ServiceEvent::ServerStateChanged { .. } => EventKind::ServerStateChanged,
            ServiceEvent::WorkspaceChanged { .. } => EventKind::WorkspaceChanged,
            ServiceEvent::NeedsYouChanged { .. } => EventKind::NeedsYouChanged,
            ServiceEvent::BlockAvailable { .. } => EventKind::BlockAvailable,
            ServiceEvent::LocaleChanged { .. } => EventKind::LocaleChanged,
            ServiceEvent::LanguageChanged { .. } => EventKind::LanguageChanged,
            ServiceEvent::BrandChanged { .. } => EventKind::BrandChanged,
            ServiceEvent::SetupProgress { .. } => EventKind::SetupProgress,
            ServiceEvent::SignInChanged { .. } => EventKind::SignInChanged,
            ServiceEvent::KnowledgeAgentsChanged { .. } => EventKind::KnowledgeAgentsChanged,
            ServiceEvent::MoreFound { .. } => EventKind::MoreFound,
            ServiceEvent::MemoryModelsChanged { .. } => EventKind::MemoryModelsChanged,
            ServiceEvent::OrdinTurnChanged { .. } => EventKind::OrdinTurnChanged,
            ServiceEvent::KnowledgePagesChanged { .. } => EventKind::KnowledgePagesChanged,
            ServiceEvent::PlaceChanged { .. } => EventKind::PlaceChanged,
            ServiceEvent::ConversationHeldChanged { .. } => EventKind::ConversationHeldChanged,
            ServiceEvent::MemoryAlert { .. } => EventKind::MemoryAlert,
            ServiceEvent::TeamRevision { .. } => EventKind::TeamRevision,
        }
    }

    /// Decodes a Journal record's `data` into the variant `kind` names, then runs `check`. An
    /// unknown kind string → `SVC_EVENT_INVALID`.
    pub fn from_journal(kind: &str, data: Value) -> Result<ServiceEvent, EventError> {
        let parsed = EventKind::parse(kind).ok_or_else(invalid)?;
        // Only the Remote API makes `reset` and `team_revision`; a Journal record of either kind is a
        // defect.
        if matches!(parsed, EventKind::Reset | EventKind::TeamRevision) {
            return Err(invalid());
        }
        let Value::Object(mut map) = data else {
            return Err(invalid());
        };
        map.insert("kind".to_owned(), Value::String(kind.to_owned()));
        let event: ServiceEvent =
            serde_json::from_value(Value::Object(map)).map_err(|_| invalid())?;
        event.check()?;
        Ok(event)
    }

    /// The JSON object of the variant without its `kind` key (what an emitter writes as `data`).
    pub fn to_journal_data(&self) -> Value {
        match serde_json::to_value(self) {
            Ok(Value::Object(mut map)) => {
                map.remove("kind");
                Value::Object(map)
            }
            // A `ServiceEvent` always serialises to an object; an empty object stands in otherwise.
            _ => Value::Object(serde_json::Map::new()),
        }
    }

    /// The validation rules for events (*Validation rules* table and the event table's data limits).
    pub fn check(&self) -> Result<(), EventError> {
        let ok = match self {
            ServiceEvent::RunProgress { progress, .. } => {
                (1..=160).contains(&progress.line.chars().count())
                    && progress
                        .count
                        .is_none_or(|c| c.total.is_none_or(|total| c.done <= total))
            }
            ServiceEvent::StepMarked { position, .. } => (1..=7).contains(position),
            ServiceEvent::PlanChanged { steps, .. } => (3..=7).contains(&steps.len()),
            ServiceEvent::ApprovalDecided { decided_on, .. } => {
                (1..=80).contains(&decided_on.chars().count())
            }
            ServiceEvent::StartUpReportReady { items, .. } => items.len() <= 200,
            ServiceEvent::LocaleChanged { active } => is_locale(&active.locale),
            ServiceEvent::LanguageChanged { locale, .. } => is_locale(locale),
            ServiceEvent::BrandChanged { version, .. } => {
                (1..=64).contains(&version.chars().count())
            }
            // spec: ordin-desktop/components/ServiceApi#SVC-MD-2
            ServiceEvent::MemoryModelsChanged { models } => {
                models.received_bytes <= models.size_bytes
            }
            ServiceEvent::MoreFound {
                added, unanswered, ..
            } => {
                (1..=50).contains(added)
                    && unanswered.len() <= 8
                    && unanswered
                        .iter()
                        .all(|u| (1..=200).contains(&u.agent.chars().count()))
            }
            // spec: ordin-desktop/components/ServiceApi#SVC-WK-1
            // spec: ordin-desktop/components/ServiceApi#SVC-WK-2
            // spec: ordin-desktop/components/ServiceApi#SVC-WK-3
            ServiceEvent::OrdinTurnChanged {
                doing,
                now,
                state,
                failure,
                waiting,
                harness,
                ..
            } => {
                doing
                    .as_ref()
                    .is_none_or(|d| (1..=80).contains(&d.chars().count()))
                    && now
                        .as_ref()
                        .is_none_or(|n| (1..=160).contains(&n.chars().count()))
                    && (now.is_none() || *state == OrdinTurnState::Working)
                    && (failure.is_none() || *state == OrdinTurnState::Idle)
                    && (waiting.is_none() || *state == OrdinTurnState::Working)
                    && (harness.is_none() || *waiting == Some(OrdinTurnWaiting::SignIn))
            }
            // SVC-FO-7: at most 50 folders, or `["*"]`.
            ServiceEvent::PlaceChanged { folders, .. } => {
                (1..=50).contains(&folders.len())
                    && (folders.len() == 1 || !folders.iter().any(|f| f == "*"))
            }
            // SVC-AB-3: the agent's name as the Ordin Host stores it, 1–120 characters.
            ServiceEvent::ConversationHeldChanged { agent_name, .. } => agent_name
                .as_ref()
                .is_none_or(|n| (1..=120).contains(&n.chars().count())),
            // spec: ordin-desktop/components/ServiceApi#SVC-MW-1
            ServiceEvent::MemoryAlert { level, unit, .. } => match unit {
                None => *level == MemoryAlertLevel::Clear,
                Some(unit) => {
                    let words = |w: &Option<String>| {
                        w.as_ref()
                            .is_none_or(|w| (1..=120).contains(&w.chars().count()))
                    };
                    *level != MemoryAlertLevel::Clear
                        && words(&unit.agent)
                        && words(&unit.name)
                        && (unit.run_id.is_none() || unit.kind == MemoryUnitKind::AgentSession)
                }
            },
            _ => true,
        };
        if ok {
            Ok(())
        } else {
            Err(invalid())
        }
    }
}

impl EventEnvelope {
    /// Builds the envelope of one Journal record: `api_version` = CURRENT, then `from_journal`.
    pub fn new(
        backend: BackendId,
        seq: u64,
        at: Timestamp,
        kind: &str,
        data: Value,
    ) -> Result<EventEnvelope, EventError> {
        Ok(EventEnvelope {
            api_version: ServiceApiVersion::CURRENT,
            backend,
            seq,
            at,
            event: ServiceEvent::from_journal(kind, data)?,
        })
    }
}

/// The SSE frame or IPC payload of one event, with the 256 KiB rule applied.
#[derive(Debug, Clone)]
pub struct TransportEvent {
    pub seq: u64,
    pub kind: EventKind,
    pub json: String,
}

/// Serialises the envelope; a `block_shown` over 256 KiB becomes `block_available` with the same
/// backend, seq and time; any other kind over 256 KiB → `SVC_EVENT_TOO_LARGE`.
pub fn encode_for_transport(envelope: &EventEnvelope) -> Result<TransportEvent, EventError> {
    let too_large = || EventError {
        code: EVENT_TOO_LARGE,
    };
    let json = serde_json::to_string(envelope).map_err(|_| too_large())?;
    // The data part is the event without the envelope's own four keys (Internal Logic 8).
    let data_len = serde_json::to_vec(&envelope.event)
        .map(|v| v.len())
        .unwrap_or(usize::MAX);
    match &envelope.event {
        // A block's frame is also replaced when the envelope overhead pushes it past the limit.
        ServiceEvent::BlockShown {
            workspace_id,
            block_id,
            ..
        } if data_len > MAX_EVENT_DATA_BYTES || json.len() > MAX_EVENT_DATA_BYTES => {
            let substitute = EventEnvelope {
                api_version: envelope.api_version,
                backend: envelope.backend,
                seq: envelope.seq,
                at: envelope.at,
                event: ServiceEvent::BlockAvailable {
                    workspace_id: *workspace_id,
                    block_id: *block_id,
                },
            };
            let json = serde_json::to_string(&substitute).map_err(|_| too_large())?;
            Ok(TransportEvent {
                seq: envelope.seq,
                kind: EventKind::BlockAvailable,
                json,
            })
        }
        _ if data_len > MAX_EVENT_DATA_BYTES => Err(too_large()),
        event => Ok(TransportEvent {
            seq: envelope.seq,
            kind: event.kind(),
            json,
        }),
    }
}
