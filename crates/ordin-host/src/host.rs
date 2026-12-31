//! The Ordin Host itself: construction, the per-workspace conversation state machine (section B),
//! the turn queue and the reader of Ordin's run, and the helpers every section shares.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, RwLock, Weak};
use std::time::Duration;

use ordin_runtime_adapter::{PauseReason, ResumeDecision, RunEnd, RunEndReason, RunEvent};
use ordin_service_api::blocks::{Block, MessageBlock};
use ordin_service_api::commands::ordin::{ConversationEnd, MessageAuthor};
use ordin_service_api::{OrdinTurnFailure, OrdinTurnState};
use ordin_session_supervisor::ConversationStart;
use ordin_types::common::{SetBy, Setting};
use ordin_types::domain::{VoiceLength, VoiceRegister, VoiceSettings, VoiceTone};
use ordin_types::time::Timestamp;
use ordin_types::wire::events::EventKind;
use ordin_types::wire::run::{AdapterKind, RunLimits, RunTarget};
use ordin_types::{BlockId, MemoryFactId, MemoryRecallId, RunId, SlackLinkId, WorkspaceId};
use sqlx::SqlitePool;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use crate::error::OhError;
use crate::ids::ConversationId;
use crate::ports::{
    DepError, LocMessage, Ports, RealBlocks, RealCatalogue, RealFiles, RealInspector, RealJournal,
    RealKnowledge, RealLocalisation, RealMemory, RealOrchestrator, RealProjects, RealPush,
    RealSupervisor, RealUsage, RealWorkspaces,
};
use crate::seed;
use crate::store::{self, BlockRow, ConversationRow};
use crate::types::{OrdinHostConfig, OrdinHostDeps, OrdinHostPolicy, TriggerDesk};

/// The whole seed's limit, continued history included: the Supervisor's limit on the start text
/// (ADR-062; 2C `StartInput`; step 3.2).
pub(crate) const SEED_MAX_CHARS: usize = 16_384;
/// Ordin's run outlives single tasks; the 1-hour break rule ends it (step 3.3, assumed there).
const ORDIN_WALL_CLOCK_SECS: u32 = 28_800;
const ORDIN_IDLE_SECS: u32 = 3_600;
/// A message block's text (2C wire §7).
// spec: ordin-desktop/components/OrdinHost#OH-ANS-4
pub(crate) const MESSAGE_MAX_CHARS: usize = 16_384;
/// `waiting_blocks()`: at most 500.
const WAITING_MAX: i64 = 500;
pub(crate) const COMPONENT: &str = "ordin_host";

/// What a turn this crate sent ended with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TurnEnd {
    /// Ordin's text for the turn (possibly empty).
    Text(String),
    /// Ordin's run ended or could not be resumed.
    Lost,
}

pub(crate) struct Turn {
    pub text: String,
    pub waiter: Option<oneshot::Sender<TurnEnd>>,
    /// A Slack turn holds its link until Ordin's next pause (step 46).
    pub slack: Option<(SlackLinkId, String)>,
    /// The turn carries the person's own message (step 52.1): only such a turn may change a setting.
    pub persons: bool,
    /// OH-SUM-1: the reply goes only to the waiter and is never shown (the summary turn of step 32).
    pub quiet: bool,
}

impl Turn {
    /// A turn started by the person's own message (steps 4, 35, 38 and 53.4).
    pub(crate) fn person(text: String) -> Self {
        Turn {
            text,
            waiter: None,
            slack: None,
            persons: true,
            quiet: false,
        }
    }

    pub(crate) fn fixed(text: String) -> Self {
        Turn {
            text,
            waiter: None,
            slack: None,
            persons: false,
            quiet: false,
        }
    }
}

/// A coordinator call waiting for Ordin's crew tool (step 16.4).
#[derive(Debug, Clone)]
pub(crate) enum Expect {
    Round,
    Check,
    Condition {
        paths: Vec<String>,
    },
    Question,
    /// OH-AU-3: one verdict per option and per principle. The spec also names the number of
    /// boundaries here; nothing in the host reads it, since the boundaries a verdict names are the
    /// Crew Orchestrator's check (CO-AU-5).
    // spec: ordin-desktop/components/OrdinHost#OH-AU-3
    Options {
        options: usize,
        principles: usize,
        /// OH-DR-4: one verdict per guideline.
        // spec: ordin-desktop/components/OrdinHost#OH-DR-4
        guidelines: usize,
    },
}

/// OH-AU-8: Ordin's escalation of a member's question, with the choices it offered.
// spec: ordin-desktop/components/OrdinHost#OH-AU-8
#[derive(Debug, Clone)]
pub(crate) struct Escalated {
    pub question: String,
    pub recommendation: Option<String>,
    pub choices: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct PendingCalls {
    pub calls: Vec<ordin_crew_orchestrator::CrewToolCall>,
    pub decision: Option<crate::types::DecideArgs>,
    pub escalated: Option<Escalated>,
}

#[derive(Debug, Clone)]
pub(crate) struct Pending {
    pub expect: Expect,
    pub got: PendingCalls,
}

/// The in-memory state of one workspace's current conversation.
pub(crate) struct Conv {
    pub id: ConversationId,
    pub run_id: RunId,
    pub busy: bool,
    pub queue: VecDeque<Turn>,
    pub in_flight: Option<oneshot::Sender<TurnEnd>>,
    /// OH-LG-1/2: `None` after a restart of the program.
    pub stated_locale: Option<String>,
    pub turns_since_summary: u32,
    /// OH-AM-1: the recall ids of the turn now running.
    pub recalls: Vec<MemoryRecallId>,
    pub slack: Option<(SlackLinkId, String)>,
    /// The latest turn sent to the run carries the person's own message (step 52.1); false while
    /// Ordin works on its seed, before any turn.
    pub persons_turn: bool,
    /// OH-SEED-1: the turn now running is Ordin's work on its seed; its reply is never shown.
    pub seed_turn: bool,
    /// OH-SUM-1: the turn now running is a quiet turn; its reply goes only to its waiter.
    pub quiet_turn: bool,
    /// OH-BRK-1: the summary after a break runs in the background until its message is delivered.
    pub breaking: bool,
    /// OH-TF-5: the person's latest message in this conversation, as they typed it; empty before any.
    pub persons_text: String,
    /// OH-ACC-2: the folders of the files the person's latest message attached, in attachment order.
    pub attached_places: Vec<ordin_types::PlaceId>,
    /// OH-ATT-2: the files the person's latest message attached from linked folders, in order.
    pub attached_files: Vec<(ordin_types::PlaceId, String)>,
    /// OH-MENU-2: a menu **Add to memory** the next task started takes, until the next message.
    pub pending_menu_read: Option<crate::menu::MenuRead>,
    /// OH-AK-1: a menu **Add to knowledge** the next task started takes, until the next message.
    pub pending_knowledge_read: Option<crate::menu::KnowledgeRead>,
    /// OH-ACC-2: the agents and folders already asked about since the person's latest message.
    pub folder_asked:
        std::collections::HashSet<(ordin_types::AgentInstanceId, ordin_types::PlaceId)>,
    pub directory_changed: bool,
    /// OH-WC-1: the changed linked documents the last line named, sorted; empty, none named.
    pub changed_named: Vec<ordin_types::WorkingCopyItemId>,
    /// OH-CODE-2: the linked repositories Ordin was last told about, sorted (first, those its seed
    /// named); `None` only when the seed's list was not kept, and then the first turn just remembers.
    pub repos_named: Option<Vec<String>>,
    /// OH-RC-2: the answers of tasks that completed since the last turn, `(agent name, answer)`, oldest first.
    pub finished_tasks: Vec<(String, String)>,
    /// OH-UR-1 step 3: the undo lines for Ordin's next turn, oldest first.
    pub undone_lines: Vec<String>,
    /// OH-RST-2: the conversation so far, sent with the first turn after a restart.
    pub restart_history: Option<seed::ContinuedHistory>,
    pub voice_changed: bool,
    /// A voice change Ordin made itself in the running turn sends no prefix (step 52.2).
    pub voice_changed_by_ordin: bool,
    pub pending: Option<Pending>,
    /// OH-AM-3.1: facts Ordin kept in this run without `made_from`.
    pub own_facts: Vec<MemoryFactId>,
    /// OH-AM step 3: the thing each quoted fact of a consolidation turn is about, so the summary
    /// Ordin writes back names it (step 15.2).
    pub consolidating: HashMap<MemoryFactId, String>,
    pub last_message_at: Timestamp,
    /// The run was ended by this crate (summary, Clear, continue, removal).
    pub ended_by_us: bool,
    /// OH-WK-1: when the screens were last told Ordin is working; `None` while idle.
    pub working_since: Option<Timestamp>,
}

/// A question block kept with what its answer acts on (steps 8.3, 16.3, 53).
pub(crate) enum Kept {
    Delegation(Box<crate::tools::Delegation>),
    Ask(oneshot::Sender<String>),
    LanguageOffer {
        tag: String,
        name: String,
    },
    /// OH-MENU-3: a menu **Add to memory** on an unchanged document; **Read it again** sends it.
    MenuRepeat {
        text: String,
        attachments: Vec<ordin_types::wire::ContentRef>,
        read: crate::menu::MenuRead,
    },
    /// OH-AK-5: a menu **Add to knowledge** on an unchanged document; **Read it again** sends it.
    KnowledgeRepeat {
        text: String,
        attachments: Vec<ordin_types::wire::ContentRef>,
        read: crate::menu::KnowledgeRead,
    },
    /// OH-PF-1: the failed items of an approved send-back that **Try again** sends again.
    SendBack {
        pending_push_id: ordin_types::PendingPushId,
        items: Vec<ordin_types::WorkingCopyItemId>,
    },
}

#[derive(Default)]
pub(crate) struct State {
    pub convs: HashMap<WorkspaceId, Conv>,
    /// OH-CODE-2: the linked repositories the newest seed of each workspace named, sorted; taken by
    /// the conversation it opens.
    pub seed_repos: HashMap<WorkspaceId, Vec<String>>,
    pub kept: HashMap<BlockId, (WorkspaceId, Kept)>,
    /// OH-AU-5: each choice note still offering **Choose differently**, by decision.
    pub choices: HashMap<ordin_types::DecisionId, BlockId>,
    /// OH-SUB-6: a task filed to `Unsorted/`, asked about once more when it ends.
    pub unsorted: HashMap<RunId, crate::subject::Unsorted>,
    /// OH-SAVE-4, OH-DEST-3: what a run's end puts back, with its workspace and agent.
    pub finish: HashMap<
        RunId,
        (
            WorkspaceId,
            ordin_types::AgentInstanceId,
            crate::subject::Finish,
        ),
    >,
    /// OH-SAVE-7: the `save_in` of a task form Ordin opened, until the person starts it.
    pub form_save_in: HashMap<BlockId, crate::tools::SaveIn>,
    pub draft: Option<crate::language::DraftJob>,
    pub shares: HashMap<String, ordin_types::WorkflowId>,
    pub counts: HashMap<RunId, crate::memory::RunCounts>,
    /// Facts Ordin kept in a run that has ended, until they are counted (OH-AM-3.1).
    pub ended_facts: HashMap<RunId, Vec<MemoryFactId>>,
    /// The mirror of `ordin_blocks.waiting` (`waiting_blocks()`).
    pub waiting: HashMap<BlockId, crate::types::WaitingBlock>,
    /// Workflow-run inputs the person filled in a form, by charter (step 18).
    pub filled: HashMap<ordin_types::CrewCharterId, Vec<crate::types::RunInput>>,
    /// OH-CL-1: by workspace, held from `orchestrator.start` until the charter holds the crew run.
    pub crew_starts: HashMap<WorkspaceId, Arc<tokio::sync::Mutex<()>>>,
    /// OH-CLS-1: the workspaces already told what happened while ordin was closed.
    pub closed_told: std::collections::HashSet<WorkspaceId>,
    /// OH-SIL-5: the delegated runs `follow_task` is following, by workspace, in the order they
    /// started, with their agents.
    pub following: HashMap<WorkspaceId, Vec<(RunId, ordin_types::AgentInstanceId)>>,
    /// OH-DR-6: the choices Ordin made for each followed delegated run; dropped when following
    /// stops.
    // spec: ordin-desktop/components/OrdinHost#OH-DR-6
    pub answers: HashMap<RunId, u8>,
    /// OH-MIN-1: the minutes runs in progress, by run.
    #[cfg(feature = "minutes")]
    pub minutes_runs: HashMap<RunId, crate::minutes::MinutesRun>,
    /// OH-DC-2: the agent holding each workspace's conversation; the mirror of `ordin_held`.
    // spec: ordin-desktop/components/OrdinHost#OH-DC-2
    pub held: HashMap<WorkspaceId, crate::types::HeldConversation>,
    /// OH-DC-6: the held runs whose current turn began with the person's message or block answer.
    // spec: ordin-desktop/components/OrdinHost#OH-DC-6
    pub person_turns: std::collections::HashSet<RunId>,
    /// OH-SA-2: the name each sub-agent instance has in its parent's file, noted when a parent
    /// delegates to it.
    // spec: ordin-desktop/components/OrdinHost#OH-SA-2
    pub sub_agent_names: HashMap<ordin_types::AgentInstanceId, String>,
    /// OH-SA-6: the sub-agent runs each parent run delegated, oldest first.
    // spec: ordin-desktop/components/OrdinHost#OH-SA-6
    pub sub_agent_runs: HashMap<RunId, Vec<RunId>>,
    /// OH-SA-6: each ended sub-agent run's report, until its parent's `wait_for_sub_agents` takes it.
    pub sub_agent_ends: HashMap<RunId, crate::sub_agents::SubAgentEnd>,
}

pub struct OrdinHost {
    pub(crate) me: Weak<OrdinHost>,
    pub(crate) config: OrdinHostConfig,
    pub(crate) policy: RwLock<OrdinHostPolicy>,
    pub(crate) ports: Ports,
    pub(crate) pool: SqlitePool,
    pub(crate) state: Mutex<State>,
    pub(crate) trigger_desk: RwLock<Option<Arc<dyn TriggerDesk>>>,
    /// OH-MIN-5: the Minutes Service, given by the desktop program.
    #[cfg(feature = "minutes")]
    pub(crate) minutes_port: RwLock<Option<Arc<dyn crate::minutes_tools::MinutesPort>>>,
    pub(crate) background: CancellationToken,
    /// OH-CLS-1: when this host was built, before the program's recovery at start.
    pub(crate) started_at: Timestamp,
    /// OH-AU-1: the app's autonomy switch, set by the desktop program at start and after every
    /// change. `true` at construction on the desktop, `false` on a server (OH-DR-1).
    // spec: ordin-desktop/components/OrdinHost#OH-AU-1
    // spec: ordin-desktop/components/OrdinHost#OH-DR-1
    pub(crate) autonomy_enabled: std::sync::atomic::AtomicBool,
}

impl OrdinHost {
    /// OH-AU-1: the app's autonomy switch. The desktop program calls it at start and after every
    /// change of `autonomy.enabled`; the server program never does, so autonomy stays off there.
    // spec: ordin-desktop/components/OrdinHost#OH-AU-1
    pub fn set_autonomy_enabled(&self, on: bool) {
        self.autonomy_enabled
            .store(on, std::sync::atomic::Ordering::SeqCst);
    }

    /// OH-AU-1: whether the app's autonomy switch is on.
    // spec: ordin-desktop/components/OrdinHost#OH-AU-1
    pub fn autonomy_enabled(&self) -> bool {
        self.autonomy_enabled
            .load(std::sync::atomic::Ordering::SeqCst)
    }

    /// OH-DR-3: what Ordin decides from for a workspace. No model call. The app's switch off, or
    /// the workspace's off → `None`; otherwise its principles and boundaries with Ordin's
    /// guidelines, whether or not it has principles. A failure to read them → `Unavailable`.
    // spec: ordin-desktop/components/OrdinHost#OH-DR-3
    pub(crate) async fn decision_sources(
        &self,
        workspace_id: WorkspaceId,
    ) -> Result<
        Option<ordin_crew_orchestrator::DecisionSources>,
        ordin_crew_orchestrator::CoordinatorError,
    > {
        if !self.autonomy_enabled() {
            return Ok(None);
        }
        match self.ports.workspaces.principles(workspace_id).await {
            Ok(p) if p.autonomy_on => Ok(Some(ordin_crew_orchestrator::DecisionSources {
                principles: p.principles,
                boundaries: p.boundaries,
                guidelines: crate::decision_guidelines::guidelines().to_vec(),
            })),
            Ok(_) => Ok(None),
            Err(_) => Err(ordin_crew_orchestrator::CoordinatorError::Unavailable),
        }
    }

    /// OH-CL-1: the lock that orders a crew's start (step 17) before its end (step 16.2).
    // spec: ordin-desktop/components/OrdinHost#OH-CL-1
    pub(crate) fn crew_start_lock(&self, workspace_id: WorkspaceId) -> Arc<tokio::sync::Mutex<()>> {
        lock(&self.state)
            .crew_starts
            .entry(workspace_id)
            .or_default()
            .clone()
    }
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// OH-ANS-1: the longest prefix line of step 51, in characters.
// spec: ordin-desktop/components/OrdinHost#OH-ANS-1
pub(crate) const PREFIX_LINE_MAX_CHARS: usize = 1_000;
/// OH-DIR-1: the longest directory change prefix, in characters, cut at a whole line so no key is cut.
pub(crate) const DIRECTORY_PREFIX_MAX_CHARS: usize = 8_000;
/// OH-RC-2: the longest answer of a finished task in a turn's prefix, in characters, and how many tasks' answers
/// one turn carries (the newest).
// spec: ordin-desktop/components/OrdinHost#OH-RC-2
pub(crate) const FINISHED_TASK_MAX_CHARS: usize = 2_000;
pub(crate) const FINISHED_TASKS_MAX: usize = 2;
/// OH-ANS-2: the longest file name in an "Attached:" line of step 4, in characters.
// spec: ordin-desktop/components/OrdinHost#OH-ANS-2
pub(crate) const ATTACHED_NAME_MAX_CHARS: usize = 255;
/// OH-ATT-1: the longest part of an "Attached:" line after "Attached: ", in characters. Twenty such
/// lines and a 16,384-character message stay within the runtime's 32,768-character turn (OH-ANS-5).
// spec: ordin-desktop/components/OrdinHost#OH-ATT-1
pub(crate) const ATTACHED_LINE_MAX_CHARS: usize = 255;
/// OH-KP-1: the longest path for which an "Attached:" line also gives the file as a page's source, in characters.
pub(crate) const ATTACHED_SOURCE_PATH_MAX_CHARS: usize = 120;
/// OH-WK-1 / SVC-WK-1: `ordin_turn_changed`'s `doing` is 1–80 characters.
pub(crate) const DOING_MAX_CHARS: usize = 80;
/// OH-WK-3 / SVC-WK-3: `ordin_turn_changed`'s `now` is 1–160 characters.
pub(crate) const NOW_MAX_CHARS: usize = 160;

pub(crate) fn cut_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// Cut at a sentence end within `max` characters (step 5), else at `max`.
pub(crate) fn cut_sentence(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let head = cut_chars(text, max);
    match head.rfind(['.', '!', '?']) {
        Some(i) if i > 0 => head[..=i].to_owned(),
        _ => head,
    }
}

impl OrdinHost {
    pub const MODULE: &'static str = "ordin_host";

    /// `ModuleMigrations { module: "ordin_host", sqlite: [(1, "ordin_host_init", …), (2, "ordin_host_continue", …),
    /// (3, "ordin_host_menu_reads", …) (OH-MENU-1, OH-MENU-2), (4, "ordin_host_knowledge_reads", …)
    /// (OH-AK-6), (5, "ordin_host_direct_conversation", …) (OH-DC-2, OH-DC-3)],
    /// postgres: [] }`, registered by the program with the Journal's `MigrationRegistry` (X-14).
    // spec: ordin-desktop/components/OrdinHost#SA-RECON-07
    pub fn migrations() -> ordin_journal::ModuleMigrations {
        ordin_journal::ModuleMigrations {
            module: Self::MODULE,
            sqlite: &[
                (1, "ordin_host_init", include_str!("sql/sqlite_v1.sql")),
                (2, "ordin_host_continue", include_str!("sql/sqlite_v2.sql")),
                (
                    3,
                    "ordin_host_menu_reads",
                    include_str!("sql/sqlite_v3.sql"),
                ),
                (
                    4,
                    "ordin_host_knowledge_reads",
                    include_str!("sql/sqlite_v4.sql"),
                ),
                // spec: ordin-desktop/components/OrdinHost#OH-DC-2
                (
                    5,
                    "ordin_host_direct_conversation",
                    include_str!("sql/sqlite_v5.sql"),
                ),
                // spec: ordin-desktop/components/OrdinHost#OH-ANS-4
                (
                    6,
                    "ordin_host_longer_messages",
                    include_str!("sql/sqlite_v6.sql"),
                ),
            ],
            postgres: &[],
        }
    }

    /// Builds the host; the migrations have already been applied by the program.
    pub fn new(
        config: OrdinHostConfig,
        policy: OrdinHostPolicy,
        deps: OrdinHostDeps,
    ) -> Result<Arc<Self>, OhError> {
        let pool = deps
            .datastore
            .sqlite()
            .cloned()
            .ok_or(OhError::DatastoreUnavailable)?;
        let ports = Ports {
            supervisor: Arc::new(RealSupervisor(deps.supervisor)),
            orchestrator: Arc::new(RealOrchestrator(deps.orchestrator)),
            inspector: Arc::new(RealInspector(deps.inspector)),
            usage: Arc::new(RealUsage(deps.usage)),
            workspaces: Arc::new(RealWorkspaces(deps.workspaces)),
            journal: Arc::new(RealJournal(deps.journal)),
            catalogue: Arc::new(RealCatalogue(deps.catalogue)),
            memory: Arc::new(RealMemory(deps.memory)),
            knowledge: Arc::new(RealKnowledge(deps.knowledge)),
            push: Arc::new(RealPush(deps.push)),
            projects: Arc::new(RealProjects(deps.projects)),
            files: Arc::new(RealFiles(deps.files)),
            localisation: Arc::new(RealLocalisation(deps.localisation)),
            blocks: Arc::new(RealBlocks {
                check: deps.blocks,
                refs: deps.refs,
            }),
        };
        Ok(Self::build(config, policy, ports, pool))
    }

    /// The same host over stand-in ports (this crate's tests and the `testkit` feature).
    #[cfg(any(test, feature = "testkit"))]
    pub fn with_ports(
        config: OrdinHostConfig,
        policy: OrdinHostPolicy,
        ports: Ports,
        pool: SqlitePool,
    ) -> Arc<Self> {
        Self::build(config, policy, ports, pool)
    }

    fn build(
        config: OrdinHostConfig,
        policy: OrdinHostPolicy,
        ports: Ports,
        pool: SqlitePool,
    ) -> Arc<Self> {
        // OH-DR-1: on at construction on the desktop, off on a server.
        let autonomy_on = config.profile == crate::types::ProgramProfile::Desktop;
        Arc::new_cyclic(|me| OrdinHost {
            me: me.clone(),
            config,
            policy: RwLock::new(policy),
            ports,
            pool,
            state: Mutex::new(State::default()),
            trigger_desk: RwLock::new(None),
            #[cfg(feature = "minutes")]
            minutes_port: RwLock::new(None),
            background: CancellationToken::new(),
            started_at: Timestamp::now(),
            autonomy_enabled: std::sync::atomic::AtomicBool::new(autonomy_on),
        })
    }

    pub(crate) fn arc(&self) -> Option<Arc<OrdinHost>> {
        self.me.upgrade()
    }

    pub(crate) fn policy(&self) -> OrdinHostPolicy {
        self.policy
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    /// Replaces the policy; a lowered maximum applies to the next charter, check and import.
    pub fn set_policy(&self, policy: OrdinHostPolicy) {
        *self.policy.write().unwrap_or_else(|p| p.into_inner()) = policy;
        // A profile refresh writes company voice values (step 36).
        if let Some(me) = self.arc() {
            tokio::spawn(async move {
                let _ = me.apply_company_voice().await;
            });
        }
    }

    /// Personal profile only: the Trigger Service's desk. Until it is set, `propose_trigger` is not offered.
    pub fn set_trigger_desk(&self, desk: Arc<dyn TriggerDesk>) {
        *self.trigger_desk.write().unwrap_or_else(|p| p.into_inner()) = Some(desk);
    }

    pub(crate) fn trigger_desk(&self) -> Option<Arc<dyn TriggerDesk>> {
        self.trigger_desk
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    /// The `ToolProvider` the program registers with the MCP Front before `McpFront::start`.
    pub fn tool_provider(self: &Arc<Self>) -> Arc<dyn ordin_mcp_front::ToolProvider> {
        Arc::new(crate::tools::OrdinTools(Arc::downgrade(self)))
    }

    /// The `ShownBlockStore` the program binds with `McpFront::bind_block_store` before
    /// `McpFront::start` (OrdinHost.md amendment 2026-01-24).
    // spec: ordin-desktop/components/OrdinHost#SA-OH-BLOCK-01
    pub fn block_store(self: &Arc<Self>) -> Arc<dyn ordin_mcp_front::ShownBlockStore> {
        Arc::new(crate::conversation::KeptBlocks(Arc::downgrade(self)))
    }

    /// The `Coordinator` passed to the Crew Orchestrator when this crate starts a crew run.
    pub fn coordinator(self: &Arc<Self>) -> Arc<dyn ordin_crew_orchestrator::Coordinator> {
        Arc::new(crate::coordinator::OrdinCoordinator(Arc::downgrade(self)))
    }

    /// The Journal's `PruneParticipant` for this crate's history (X-14).
    pub fn prune_participant(self: &Arc<Self>) -> Arc<dyn ordin_journal::PruneParticipant> {
        Arc::new(Prune)
    }

    /// Starts background tasks (repository re-check, agent-directory change listener, share outcomes).
    pub async fn start(self: &Arc<Self>, shutdown: CancellationToken) -> Result<(), OhError> {
        let mut c = self.pool.acquire().await?;
        // OH-AU-7: no decision survives a restart, so no stored choice note offers a change. No
        // event: no screen is drawing yet.
        // spec: ordin-desktop/components/OrdinHost#OH-AU-7
        store::close_open_choices(&mut c).await?;
        let waiting = store::waiting_blocks(&mut c, None, i64::MAX).await?;
        drop(c);
        for row in &waiting {
            self.mirror_waiting(row);
        }
        self.voice_settings().await?;
        // spec: ordin-desktop/components/OrdinHost#OH-DC-7
        self.restore_held().await?;
        let me = Arc::downgrade(self);
        let stop = shutdown.clone();
        let mut changes = self.ports.inspector.changes();
        tokio::spawn(async move {
            use futures::StreamExt;
            loop {
                tokio::select! {
                    _ = stop.cancelled() => break,
                    next = changes.next() => {
                        let Some(workspace_id) = next else { break };
                        let Some(host) = me.upgrade() else { break };
                        let mut state = lock(&host.state);
                        if let Some(conv) = state.convs.get_mut(&workspace_id) {
                            conv.directory_changed = true;
                        }
                        drop(state);
                    }
                }
            }
        });
        crate::workflows::spawn_recheck(self, shutdown.clone());
        crate::workflows::spawn_share_listener(self, shutdown.clone());
        let background = self.background.clone();
        tokio::spawn(async move {
            shutdown.cancelled().await;
            background.cancel();
        });
        tracing::info!(component = COMPONENT, "ordin_host.started");
        Ok(())
    }

    /// The workspace's current Ordin conversation run; `None` when Ordin has none there.
    pub fn current_run(&self, workspace_id: WorkspaceId) -> Option<RunId> {
        lock(&self.state).convs.get(&workspace_id).map(|c| c.run_id)
    }

    /// Every question, form, crew-plan and offer block still waiting, oldest first, at most 500.
    /// Read from the in-memory mirror of `ordin_blocks.waiting`, loaded by `start`.
    pub fn waiting_blocks(&self) -> Vec<crate::types::WaitingBlock> {
        let state = lock(&self.state);
        let mut all: Vec<crate::types::WaitingBlock> = state.waiting.values().cloned().collect();
        all.sort_by(|a, b| {
            a.since
                .cmp(&b.since)
                .then(a.block_id.to_string().cmp(&b.block_id.to_string()))
        });
        all.truncate(WAITING_MAX as usize);
        all
    }

    pub(crate) fn mirror_waiting(&self, row: &BlockRow) {
        let mut state = lock(&self.state);
        if row.waiting {
            let (kind, title) = block_title(&row.block);
            state.waiting.insert(
                row.block_id,
                crate::types::WaitingBlock {
                    workspace_id: row.workspace_id,
                    block_id: row.block_id,
                    kind: kind.to_owned(),
                    title: cut_chars(&title, 200),
                    since: row.shown_at,
                },
            );
        } else {
            state.waiting.remove(&row.block_id);
        }
    }

    pub(crate) fn unmirror(&self, block_id: BlockId) {
        lock(&self.state).waiting.remove(&block_id);
    }

    // ---------------------------------------------------------------- events and blocks

    pub(crate) async fn emit(&self, kind: EventKind, data: serde_json::Value) {
        if let Err(e) = self.ports.journal.append_event(kind.as_str(), data).await {
            tracing::warn!(
                component = COMPONENT,
                code = e.code.as_str(),
                kind = kind.as_str(),
                "ordin_host.event_failed"
            );
        }
    }

    pub(crate) async fn needs_you_changed(&self, workspace_id: WorkspaceId) {
        self.emit(
            EventKind::NeedsYouChanged,
            serde_json::json!({ "workspace_id": workspace_id }),
        )
        .await;
    }

    pub(crate) async fn workspace_changed(&self, workspace_id: WorkspaceId) {
        self.emit(
            EventKind::WorkspaceChanged,
            serde_json::json!({ "workspace_id": workspace_id }),
        )
        .await;
    }

    /// Step 14: store a block of the workspace's current conversation and its message line, append
    /// `block_shown` (or `block_available` past the event limit) and `needs_you_changed` when waiting.
    pub(crate) async fn show_block(
        &self,
        workspace_id: WorkspaceId,
        author: MessageAuthor,
        block: Block,
        waiting: bool,
    ) -> Result<BlockId, OhError> {
        let conv = self.ensure_conversation(workspace_id).await?;
        self.show_block_in(conv, workspace_id, author, block, waiting)
            .await
    }

    /// [`Self::show_block`] into a conversation already known, so a conversation whose run has ended
    /// is not given a new run to hold the block (OH-SIL-1).
    async fn show_block_in(
        &self,
        conv: ConversationId,
        workspace_id: WorkspaceId,
        author: MessageAuthor,
        block: Block,
        waiting: bool,
    ) -> Result<BlockId, OhError> {
        self.show_block_as(conv, workspace_id, author, None, block, waiting)
            .await
    }

    /// [`Self::show_block_in`] with the agent's display name of a block by `Agent` (OH-DC-3).
    // spec: ordin-desktop/components/OrdinHost#OH-DC-3
    pub(crate) async fn show_block_as(
        &self,
        conv: ConversationId,
        workspace_id: WorkspaceId,
        author: MessageAuthor,
        agent_name: Option<&str>,
        block: Block,
        waiting: bool,
    ) -> Result<BlockId, OhError> {
        let block_id = BlockId::new();
        let now = Timestamp::now();
        let (_, title) = block_title(&block);
        let text = cut_chars(
            if title.is_empty() { "…" } else { &title },
            MESSAGE_MAX_CHARS,
        );
        let row = BlockRow {
            block_id,
            conversation_id: conv,
            workspace_id,
            author,
            block: block.clone(),
            waiting,
            shown_at: now,
        };
        let mut tx = self.pool.begin().await?;
        store::insert_block(&mut tx, &row).await?;
        store::insert_message_by(
            &mut tx,
            conv,
            author,
            agent_name,
            None,
            &text,
            Some(block_id),
            now,
        )
        .await?;
        tx.commit().await?;
        self.mirror_waiting(&row);
        self.emit_block_shown(workspace_id, block_id, block, author)
            .await;
        if waiting {
            self.needs_you_changed(workspace_id).await;
        }
        Ok(block_id)
    }

    /// `block_shown` for a block just stored or rewritten; a block too large for an event is
    /// announced as `block_available` instead.
    pub(crate) async fn emit_block_shown(
        &self,
        workspace_id: WorkspaceId,
        block_id: BlockId,
        block: Block,
        author: MessageAuthor,
    ) {
        let shown = ordin_service_api::ServiceEvent::BlockShown {
            workspace_id,
            block_id,
            block,
            author: Some(author),
        };
        let data = shown.to_journal_data();
        let size = serde_json::to_vec(&data)
            .map(|v| v.len())
            .unwrap_or(usize::MAX);
        if size > ordin_service_api::MAX_EVENT_DATA_BYTES {
            self.emit(
                EventKind::BlockAvailable,
                serde_json::json!({ "workspace_id": workspace_id, "block_id": block_id }),
            )
            .await;
        } else {
            self.emit(EventKind::BlockShown, data).await;
        }
    }

    /// A fixed message block (no model turn).
    pub(crate) async fn show_message(
        &self,
        workspace_id: WorkspaceId,
        text: &str,
    ) -> Result<BlockId, OhError> {
        self.show_block(
            workspace_id,
            MessageAuthor::Ordin,
            Block::Message(MessageBlock {
                text: cut_chars(text, MESSAGE_MAX_CHARS),
                attachments: vec![],
                memory_used: vec![],
            }),
            false,
        )
        .await
    }

    /// A waiting question block, kept with what its answer acts on.
    pub(crate) async fn ask(
        &self,
        workspace_id: WorkspaceId,
        question: &str,
        choices: Vec<String>,
        kept: Option<Kept>,
    ) -> Result<BlockId, OhError> {
        let block = Block::Question(ordin_service_api::blocks::QuestionBlock {
            question: question.to_owned(),
            choices,
            allow_other: false,
            recommended: None,
        });
        let id = self
            .show_block(workspace_id, MessageAuthor::Ordin, block, true)
            .await?;
        if let Some(kept) = kept {
            lock(&self.state).kept.insert(id, (workspace_id, kept));
        }
        Ok(id)
    }

    // ---------------------------------------------------------------- voice (section I)

    pub(crate) async fn voice_settings(&self) -> Result<VoiceSettings, OhError> {
        let mut c = self.pool.acquire().await?;
        if let Some(v) = store::voice(&mut c).await? {
            return Ok(v);
        }
        let policy = self.policy();
        let v = VoiceSettings {
            tone: match policy.voice_defaults.tone {
                Some(t) => Setting {
                    value: t,
                    set_by: SetBy::Company,
                },
                None => Setting {
                    value: VoiceTone::Friendly,
                    set_by: SetBy::Person,
                },
            },
            register: match policy.voice_defaults.register {
                Some(r) => Setting {
                    value: r,
                    set_by: SetBy::Company,
                },
                None => Setting {
                    value: VoiceRegister::Everyday,
                    set_by: SetBy::Person,
                },
            },
            length: Setting {
                value: VoiceLength::Brief,
                set_by: SetBy::Person,
            },
            name_to_use: Setting {
                value: None,
                set_by: SetBy::Person,
            },
            notes: Setting {
                value: None,
                set_by: SetBy::Person,
            },
            updated_at: Timestamp::now(),
        };
        store::put_voice(&mut c, &v).await?;
        Ok(v)
    }

    /// Step 36: a profile that sets `voice.tone` or `voice.register` writes them as the company's; a
    /// value removed from the profile returns to the person keeping the value.
    pub(crate) async fn apply_company_voice(&self) -> Result<(), OhError> {
        let mut v = self.voice_settings().await?;
        let policy = self.policy();
        let before = v.clone();
        match policy.voice_defaults.tone {
            Some(t) => {
                v.tone = Setting {
                    value: t,
                    set_by: SetBy::Company,
                }
            }
            None => v.tone.set_by = SetBy::Person,
        }
        match policy.voice_defaults.register {
            Some(r) => {
                v.register = Setting {
                    value: r,
                    set_by: SetBy::Company,
                }
            }
            None => v.register.set_by = SetBy::Person,
        }
        if v != before {
            v.updated_at = Timestamp::now();
            let mut c = self.pool.acquire().await?;
            store::put_voice(&mut c, &v).await?;
            self.mark_voice_changed(false);
        }
        Ok(())
    }

    pub(crate) fn mark_voice_changed(&self, by_ordin: bool) {
        for conv in lock(&self.state).convs.values_mut() {
            if by_ordin {
                conv.voice_changed_by_ordin = true;
            } else {
                conv.voice_changed = true;
            }
        }
    }

    // ---------------------------------------------------------------- conversations (section B)

    /// The workspace's current conversation, attaching to its run or opening one (step 3).
    pub(crate) async fn ensure_conversation(
        &self,
        workspace_id: WorkspaceId,
    ) -> Result<ConversationId, OhError> {
        if let Some(conv) = lock(&self.state).convs.get(&workspace_id) {
            return Ok(conv.id);
        }
        let row = {
            let mut c = self.pool.acquire().await?;
            store::current_conversation(&mut c, workspace_id).await?
        };
        match row {
            None => {
                let (id, _) = self.open_new(workspace_id, Carry::default()).await?;
                Ok(id)
            }
            Some(row) => {
                // The run of a conversation from before a restart: re-attached when the Supervisor
                // still supervises it, else a new run seeded with the last summary (step 5).
                if let Ok(events) = self.ports.supervisor.subscribe(row.run_id) {
                    self.register(&row, events, false, None);
                    return Ok(row.id);
                }
                self.restart_run(workspace_id, &row).await?;
                Ok(row.id)
            }
        }
    }

    /// A new run for a conversation whose run ended without this crate (step 5).
    pub(crate) async fn restart_run(
        &self,
        workspace_id: WorkspaceId,
        row: &ConversationRow,
    ) -> Result<RunId, OhError> {
        let mut carry = Carry {
            summary: row.seed_summary.clone(),
            ..Carry::default()
        };
        // OH-RST-1: the conversation's own messages since it began, so a request that failed
        // before the restart can be tried again. The summary it began with is kept in the
        // history's opening, and a conversation that continues another quotes that one too.
        // spec: ordin-desktop/components/OrdinHost#OH-RST-1
        // OH-RST-2: the history goes with the run's first turn, not the seed: Ordin's own seed
        // leaves it too little room, and a restart was found to quote no message at all.
        // spec: ordin-desktop/components/OrdinHost#OH-RST-2
        let (history, _) = self.continued_history(row.id).await?;
        let history = history.with_opening(seed::RESTART_OPENING, carry.summary.take().as_deref());
        let (seed, _) = self.build_seed(workspace_id, &carry).await?;
        let run_id = self.start_ordin_run(workspace_id, seed, None).await?;
        let events =
            self.ports
                .supervisor
                .subscribe(run_id)
                .map_err(|e| OhError::SessionStartFailed {
                    cause: e.code.clone(),
                    retryable: e.retryable,
                })?;
        let mut c = self.pool.acquire().await?;
        store::set_conversation_run(&mut c, row.id, run_id).await?;
        let mut updated = row.clone();
        updated.run_id = run_id;
        // A run started after a restart has no stated locale: the next turn names it once.
        self.register(&updated, events, true, None);
        if let Some(conv) = lock(&self.state).convs.get_mut(&workspace_id) {
            conv.restart_history = Some(history);
        }
        Ok(run_id)
    }

    /// Steps 3.1–3.3: the checks, the seed and the run. Nothing is stored.
    pub(crate) async fn start_ordin_run(
        &self,
        workspace_id: WorkspaceId,
        seed: String,
        only_servers: Option<Vec<String>>,
    ) -> Result<RunId, OhError> {
        // OH-FIND-1 (a): Ordin's session reads every folder of the workspace from its start.
        self.ordin_reads_workspace(workspace_id).await;
        // OH-DR-9: Ordin's own level, never lowered; no session starts on another level.
        // spec: ordin-desktop/components/OrdinHost#OH-DR-9
        let model = match self
            .ports
            .usage
            .choose_ordin(adapter_kind(self.config.harness))
        {
            Ok(choice) => Some(choice),
            Err(e) => {
                tracing::warn!(
                    component = COMPONENT,
                    workspace_id = workspace_id.to_string().as_str(),
                    code = e.code.as_str(),
                    "ordin_host.level_unavailable"
                );
                self.show_level_unavailable(workspace_id).await;
                return Err(OhError::SessionStartFailed {
                    cause: e.code,
                    retryable: false,
                });
            }
        };
        self.ports
            .supervisor
            .start_conversation(ConversationStart {
                workspace_id,
                target: RunTarget::AgentInstance {
                    agent_instance_id: self.config.ordin_agent_instance_id,
                },
                seed,
                limits: RunLimits {
                    wall_clock_secs: ORDIN_WALL_CLOCK_SECS,
                    request_budget: None,
                    idle_timeout_secs: ORDIN_IDLE_SECS,
                },
                model_override: model,
                only_servers,
            })
            .await
            .map_err(|e| OhError::SessionStartFailed {
                cause: e.code.clone(),
                retryable: e.retryable,
            })
    }

    /// OH-DR-9: the message saying Ordin can't start, in the workspace's current conversation.
    // With no conversation yet there is nowhere to show it, and only the `OH_SESSION_START_FAILED`
    // refusal reaches the person (OH-DR-14).
    // spec: ordin-desktop/components/OrdinHost#OH-DR-14
    async fn show_level_unavailable(&self, workspace_id: WorkspaceId) {
        let current = lock(&self.state).convs.get(&workspace_id).map(|c| c.id);
        let conv = match current {
            Some(conv) => Some(conv),
            None => match self.pool.acquire().await {
                Ok(mut c) => store::current_conversation(&mut c, workspace_id)
                    .await
                    .ok()
                    .flatten()
                    .map(|row| row.id),
                Err(_) => None,
            },
        };
        let Some(conv) = conv else {
            return;
        };
        let text = self
            .ports
            .localisation
            .message(&LocMessage::LevelUnavailable);
        let block = Block::Message(MessageBlock {
            text: cut_chars(&text, MESSAGE_MAX_CHARS),
            attachments: vec![],
            memory_used: vec![],
        });
        if let Err(e) = self
            .show_block_in(conv, workspace_id, MessageAuthor::Ordin, block, false)
            .await
        {
            tracing::warn!(
                component = COMPONENT,
                workspace_id = workspace_id.to_string().as_str(),
                code = e.code().as_str(),
                "ordin_host.level_unavailable_not_shown"
            );
        }
    }

    /// Step 3.1: the workspace, the plan and Ordin's package.
    pub(crate) async fn may_open(&self, workspace_id: WorkspaceId) -> Result<(), OhError> {
        self.ports
            .workspaces
            .ensure_active(workspace_id)
            .await
            .map_err(|_| OhError::WorkspaceUnknown)?;
        self.ports
            .usage
            .may_start_ordin_work()
            .await
            .map_err(|e| OhError::DependencyFailed {
                dependency: "usage",
                code: e.code,
                retryable: true,
            })?;
        self.ports
            .catalogue
            .ensure_ready(self.config.ordin_agent_instance_id)
            .await
            .map_err(|e| OhError::dependency("catalogue", &e))?;
        Ok(())
    }

    /// Steps 3.1–3.4: opens a new current conversation (the workspace has none current).
    pub(crate) async fn open_new(
        &self,
        workspace_id: WorkspaceId,
        carry: Carry,
    ) -> Result<(ConversationId, RunId), OhError> {
        self.may_open(workspace_id).await?;
        let (seed, locale) = self.build_seed(workspace_id, &carry).await?;
        let run_id = self.start_ordin_run(workspace_id, seed, None).await?;
        let events = match self.ports.supervisor.subscribe(run_id) {
            Ok(events) => events,
            Err(e) => {
                self.cancel_logged(run_id).await;
                return Err(OhError::SessionStartFailed {
                    cause: e.code,
                    retryable: e.retryable,
                });
            }
        };
        let row = ConversationRow {
            id: ConversationId::new(),
            workspace_id,
            run_id,
            current: true,
            started_at: Timestamp::now(),
            ended_at: None,
            ended_by: None,
            seed_summary: carry.summary.clone().map(|s| cut_chars(&s, 16_000)),
            end_summary: None,
            continues_id: carry.continues,
        };
        let inserted = async {
            let mut tx = self.pool.begin().await?;
            store::insert_conversation(&mut tx, &row).await?;
            store::move_waiting(&mut tx, workspace_id, row.id).await?;
            tx.commit().await
        }
        .await;
        if let Err(e) = inserted {
            self.cancel_logged(run_id).await;
            return Err(e.into());
        }
        self.register(&row, events, true, Some(locale));
        self.log_started(&row);
        Ok((row.id, run_id))
    }

    pub(crate) fn log_started(&self, row: &ConversationRow) {
        tracing::info!(
            component = COMPONENT,
            workspace_id = row.workspace_id.to_string().as_str(),
            conversation_id = row.id.to_string().as_str(),
            run_id = row.run_id.to_string().as_str(),
            harness = crate::store::word(&self.config.harness).as_str(),
            level = "talking",
            "ordin_host.conversation_started"
        );
    }

    /// Holds the conversation in memory and starts its reader. `busy`: the seed turn is running.
    pub(crate) fn register(
        &self,
        row: &ConversationRow,
        events: tokio::sync::broadcast::Receiver<RunEvent>,
        busy: bool,
        stated_locale: Option<String>,
    ) {
        let seed_repos = lock(&self.state).seed_repos.remove(&row.workspace_id);
        let conv = Conv {
            id: row.id,
            run_id: row.run_id,
            busy,
            queue: VecDeque::new(),
            in_flight: None,
            stated_locale,
            turns_since_summary: 0,
            recalls: vec![],
            slack: None,
            persons_turn: false,
            seed_turn: busy,
            quiet_turn: false,
            persons_text: String::new(),
            attached_places: Vec::new(),
            attached_files: Vec::new(),
            pending_menu_read: None,
            pending_knowledge_read: None,
            folder_asked: std::collections::HashSet::new(),
            breaking: false,
            directory_changed: false,
            changed_named: vec![],
            repos_named: seed_repos,
            finished_tasks: Vec::new(),
            undone_lines: Vec::new(),
            restart_history: None,
            voice_changed: false,
            voice_changed_by_ordin: false,
            pending: None,
            own_facts: vec![],
            consolidating: HashMap::new(),
            last_message_at: row.started_at,
            ended_by_us: false,
            working_since: None,
        };
        let previous = lock(&self.state).convs.insert(row.workspace_id, conv);
        if let Some(previous) = previous {
            if let Some(w) = previous.in_flight {
                let _ = w.send(TurnEnd::Lost);
            }
            for t in previous.queue {
                if let Some(w) = t.waiter {
                    let _ = w.send(TurnEnd::Lost);
                }
            }
        }
        let me = self.me.clone();
        let workspace_id = row.workspace_id;
        let run_id = row.run_id;
        let stop = self.background.clone();
        tokio::spawn(async move {
            read_run(me, workspace_id, run_id, events, stop).await;
        });
    }

    /// Steps 4 and 51: sends or queues one turn. Returns the position in the queue (0 = sent now).
    pub(crate) async fn send_turn(
        &self,
        workspace_id: WorkspaceId,
        turn: Turn,
    ) -> Result<u8, OhError> {
        // `Err((position, since))`: queued; `since` when the screens are told Ordin is working now.
        let ready: Result<Turn, (u8, Option<Timestamp>)> = {
            let mut state = lock(&self.state);
            let max = self.config.max_waiting_messages;
            let conv = state
                .convs
                .get_mut(&workspace_id)
                .ok_or(OhError::ConversationUnknown)?;
            if conv.busy {
                if conv.queue.len() >= max {
                    return Err(OhError::TooManyWaiting);
                }
                conv.queue.push_back(turn);
                let position = u8::try_from(conv.queue.len()).unwrap_or(u8::MAX);
                // OH-WK-1: a turn queued behind Ordin's seed, which the screens were not told of,
                // is already Ordin's work for the person.
                let since = if conv.working_since.is_none() {
                    let now = Timestamp::now();
                    conv.working_since = Some(now);
                    Some(now)
                } else {
                    None
                };
                Err((position, since))
            } else {
                conv.busy = true;
                Ok(turn)
            }
        };
        match ready {
            Ok(turn) => {
                self.dispatch(workspace_id, turn).await;
                Ok(0)
            }
            Err((position, since)) => {
                if let Some(since) = since {
                    self.turn_changed(workspace_id, OrdinTurnState::Working, None, since, None)
                        .await;
                }
                Ok(position)
            }
        }
    }

    /// OH-WK-1: appends `ordin_turn_changed` for the workspace. Emitting never fails the turn; a failed
    /// emit is logged at `debug`.
    // spec: ordin-desktop/components/OrdinHost#OH-WK-1
    pub(crate) async fn turn_changed(
        &self,
        workspace_id: WorkspaceId,
        state: OrdinTurnState,
        doing: Option<String>,
        since: Timestamp,
        failure: Option<OrdinTurnFailure>,
    ) {
        self.turn_event(workspace_id, state, (doing, None), since, failure, None)
            .await;
    }

    /// [`Self::turn_changed`] with Ordin's run's latest progress line as `now` (OH-WK-3); `lines` is
    /// `(doing, now)`.
    async fn turn_event(
        &self,
        workspace_id: WorkspaceId,
        state: OrdinTurnState,
        lines: (Option<String>, Option<String>),
        since: Timestamp,
        failure: Option<OrdinTurnFailure>,
        waiting: Option<ordin_service_api::OrdinTurnWaiting>,
    ) {
        // spec: ordin-desktop/components/OrdinHost#OH-WK-4
        let harness = (waiting == Some(ordin_service_api::OrdinTurnWaiting::SignIn))
            .then_some(self.config.harness);
        let (doing, now) = lines;
        let event = ordin_service_api::ServiceEvent::OrdinTurnChanged {
            workspace_id,
            state,
            doing: doing
                .map(|d| cut_chars(d.trim(), DOING_MAX_CHARS))
                .filter(|d| !d.is_empty()),
            now: now
                .map(|n| cut_chars(n.trim(), NOW_MAX_CHARS))
                .filter(|n| !n.is_empty()),
            since,
            failure,
            waiting,
            harness,
        };
        if let Err(e) = self
            .ports
            .journal
            .append_event(
                EventKind::OrdinTurnChanged.as_str(),
                event.to_journal_data(),
            )
            .await
        {
            tracing::debug!(
                component = COMPONENT,
                code = e.code.as_str(),
                "ordin_host.turn_event_failed"
            );
        }
    }

    /// OH-WK-1: Ordin called one of its own tools during the turn — `working` again with what it is
    /// doing (none for a tool with no phrase), keeping the turn's first `since`.
    // spec: ordin-desktop/components/OrdinHost#OH-WK-1
    pub(crate) async fn working_on(&self, workspace_id: WorkspaceId, doing: Option<LocMessage>) {
        let since = lock(&self.state)
            .convs
            .get(&workspace_id)
            .and_then(|c| c.working_since);
        let Some(since) = since else { return };
        let doing = doing.map(|m| self.ports.localisation.message(&m));
        self.turn_changed(workspace_id, OrdinTurnState::Working, doing, since, None)
            .await;
    }

    /// OH-WK-3: a progress line of Ordin's run during a turn — `working` again with that line as
    /// `now`, keeping the turn's first `since`. Outside a turn the line is not shown.
    // spec: ordin-desktop/components/OrdinHost#OH-WK-3
    pub(crate) async fn working_now(&self, workspace_id: WorkspaceId, line: String) {
        let since = lock(&self.state)
            .convs
            .get(&workspace_id)
            .and_then(|c| c.working_since);
        let Some(since) = since else { return };
        self.turn_event(
            workspace_id,
            OrdinTurnState::Working,
            (None, Some(line)),
            since,
            None,
            None,
        )
        .await;
    }

    /// OH-WK-4: Ordin's run paused for something other than its answer (`Some`), or went on again
    /// (`None`) — `working` again with what it waits for, keeping the turn's first `since`. Outside a
    /// turn nothing is emitted.
    // spec: ordin-desktop/components/OrdinHost#OH-WK-4
    pub(crate) async fn working_waiting(
        &self,
        workspace_id: WorkspaceId,
        waiting: Option<ordin_service_api::OrdinTurnWaiting>,
    ) {
        let since = lock(&self.state)
            .convs
            .get(&workspace_id)
            .and_then(|c| c.working_since);
        let Some(since) = since else { return };
        self.turn_event(
            workspace_id,
            OrdinTurnState::Working,
            (None, None),
            since,
            None,
            waiting,
        )
        .await;
    }

    /// OH-WK-1: `idle` when the turn the screens were told of has ended. OH-WK-2: `failure` is the
    /// word logged on `ordin_host.turn_ended_without_answer`, or none for a turn that answered.
    // spec: ordin-desktop/components/OrdinHost#OH-WK-2
    async fn turn_idle(
        &self,
        workspace_id: WorkspaceId,
        was_working: bool,
        failure: Option<OrdinTurnFailure>,
    ) {
        let conv = lock(&self.state).convs.get(&workspace_id).map(|c| c.id);
        self.turn_idle_in(workspace_id, conv, was_working, failure)
            .await;
    }

    /// [`Self::turn_idle`] for the conversation `conv`, when known. OH-SIL-1: an `idle` that carries a
    /// failure also leaves one Ordin message in that conversation; `None` shows none.
    // spec: ordin-desktop/components/OrdinHost#OH-SIL-1
    async fn turn_idle_in(
        &self,
        workspace_id: WorkspaceId,
        conv: Option<ConversationId>,
        was_working: bool,
        failure: Option<OrdinTurnFailure>,
    ) {
        if !was_working {
            return;
        }
        self.turn_changed(
            workspace_id,
            OrdinTurnState::Idle,
            None,
            Timestamp::now(),
            failure,
        )
        .await;
        let (Some(_), Some(conv)) = (failure, conv) else {
            return;
        };
        let text = self
            .ports
            .localisation
            .message(&self.no_answer_message(workspace_id).await);
        let block = Block::Message(MessageBlock {
            text: cut_chars(&text, MESSAGE_MAX_CHARS),
            attachments: vec![],
            memory_used: vec![],
        });
        if let Err(e) = self
            .show_block_in(conv, workspace_id, MessageAuthor::Ordin, block, false)
            .await
        {
            tracing::warn!(
                component = COMPONENT,
                workspace_id = workspace_id.to_string().as_str(),
                code = e.code().as_str(),
                "ordin_host.turn_failure_not_shown"
            );
        }
    }

    /// OH-SIL-5: OH-SIL-1's message, or the one naming the delegated work still running in the
    /// workspace — each agent once, in the order its runs started.
    // spec: ordin-desktop/components/OrdinHost#OH-SIL-5
    async fn no_answer_message(&self, workspace_id: WorkspaceId) -> LocMessage {
        let agents: Vec<ordin_types::AgentInstanceId> = {
            let state = lock(&self.state);
            let mut seen = Vec::new();
            for (_, agent) in state.following.get(&workspace_id).into_iter().flatten() {
                if !seen.contains(agent) {
                    seen.push(*agent);
                }
            }
            seen
        };
        if agents.is_empty() {
            return LocMessage::TurnNoAnswer;
        }
        let mut names = Vec::with_capacity(agents.len());
        for agent in agents {
            let name = match self.directory_hit(workspace_id, &agent.to_string()).await {
                Ok(Some(a)) => a.display_name,
                _ => "The agent".to_owned(),
            };
            if !names.contains(&name) {
                names.push(name);
            }
        }
        LocMessage::TurnNoAnswerStillWorking {
            agents: names.join(", "),
        }
    }

    /// OH-SIL-5: the delegated run `run_id` is followed from now on.
    pub(crate) fn start_following(
        &self,
        workspace_id: WorkspaceId,
        run_id: RunId,
        agent: ordin_types::AgentInstanceId,
    ) {
        lock(&self.state)
            .following
            .entry(workspace_id)
            .or_default()
            .push((run_id, agent));
    }

    /// OH-SIL-5: the following of the delegated run `run_id` has ended.
    pub(crate) fn stop_following(&self, workspace_id: WorkspaceId, run_id: RunId) {
        let mut state = lock(&self.state);
        // spec: ordin-desktop/components/OrdinHost#OH-DR-6
        state.answers.remove(&run_id);
        if let Some(runs) = state.following.get_mut(&workspace_id) {
            runs.retain(|(r, _)| *r != run_id);
            if runs.is_empty() {
                state.following.remove(&workspace_id);
            }
        }
    }

    /// The prefix lines of step 4 (agent directory, voice, language), then the text.
    async fn compose(&self, workspace_id: WorkspaceId, text: &str) -> String {
        let (directory, voice, by_ordin, stated) = {
            let state = lock(&self.state);
            match state.convs.get(&workspace_id) {
                Some(c) => (
                    c.directory_changed,
                    c.voice_changed,
                    c.voice_changed_by_ordin,
                    c.stated_locale.clone(),
                ),
                None => (false, false, false, None),
            }
        };
        let mut lines = Vec::new();
        let directory_line = if directory {
            let entries = self.directory_names(workspace_id).await;
            Some(cut_at_line(
                &format!("Agent directory changed:\n{entries}"),
                DIRECTORY_PREFIX_MAX_CHARS,
            ))
        } else {
            None
        };
        let changed_line = self.changed_documents_line(workspace_id).await;
        let repos_line = self.linked_repositories_line(workspace_id).await;
        // OH-FIND-1 (b): a link added during the conversation is read by Ordin too.
        self.ordin_reads_workspace(workspace_id).await;
        // OH-RC-2: what a task that completed since the last turn said, once.
        // spec: ordin-desktop/components/OrdinHost#OH-RC-2
        let finished_line = {
            let mut state = lock(&self.state);
            state
                .convs
                .get_mut(&workspace_id)
                .filter(|c| !c.finished_tasks.is_empty())
                .map(|c| {
                    let tasks = std::mem::take(&mut c.finished_tasks);
                    let entries: Vec<String> = tasks
                        .iter()
                        .map(|(name, answer)| format!("- {name} said:\n{answer}"))
                        .collect();
                    format!(
                        "Tasks finished since your last turn (the person has seen these answers; use them if asked):\n{}",
                        entries.join("\n")
                    )
                })
        };
        // OH-UR-1 step 3: what the person undid, once, after OH-RC-2's lines.
        // spec: ordin-desktop/components/OrdinHost#OH-UR-1
        let undone_lines: Vec<String> = lock(&self.state)
            .convs
            .get_mut(&workspace_id)
            .map(|c| std::mem::take(&mut c.undone_lines))
            .unwrap_or_default();
        if voice && !by_ordin {
            if let Ok(v) = self.voice_settings().await {
                lines.push(format!("Voice changed: {}", seed::voice_words(&v)));
            }
        }
        // OH-LG-2: one line naming the latest tag only.
        let active = self.ports.localisation.active_locale();
        if stated.as_deref() != Some(active.as_str()) {
            lines.push(format!(
                "Language changed: {active}. Write in {active} from now on."
            ));
        }
        {
            let mut state = lock(&self.state);
            if let Some(c) = state.convs.get_mut(&workspace_id) {
                c.directory_changed = false;
                c.voice_changed = false;
                c.voice_changed_by_ordin = false;
                c.stated_locale = Some(active);
            }
        }
        let restart_history = lock(&self.state)
            .convs
            .get_mut(&workspace_id)
            .and_then(|c| c.restart_history.take());
        let lines: Vec<String> = directory_line
            .into_iter()
            .chain(changed_line)
            .chain(repos_line)
            .chain(finished_line)
            .chain(undone_lines)
            .chain(
                lines
                    .iter()
                    .map(|line| cut_chars(line, PREFIX_LINE_MAX_CHARS)),
            )
            .collect();
        let mut composed = with_prefix_lines(&lines, text);
        // OH-RST-2: the history first, in the room the turn leaves, so the person's text is kept.
        // spec: ordin-desktop/components/OrdinHost#OH-RST-2
        if let Some(history) = restart_history {
            let room = ordin_runtime_adapter::MAX_ANSWER_CHARS
                .saturating_sub(composed.chars().count() + 2);
            let block = history.text_within(room);
            if !block.is_empty() {
                composed = format!("{block}\n{composed}");
            }
        }
        // OH-ANS-3: a turn over the answer's bound is cut, never refused; a person's turn fits.
        // spec: ordin-desktop/components/OrdinHost#OH-ANS-3
        cut_chars(&composed, ordin_runtime_adapter::MAX_ANSWER_CHARS)
    }

    /// OH-RC-2: remembers what a completed task said, to go with Ordin's next turn. Only the newest
    /// `FINISHED_TASKS_MAX` answers are kept, each cut to `FINISHED_TASK_MAX_CHARS`.
    // spec: ordin-desktop/components/OrdinHost#OH-RC-2
    ///
    /// OH-RF-3: `files` (the files it wrote, or the sentence saying it wrote none) follows the answer
    /// on its own lines, with its own 2,000 characters.
    // spec: ordin-desktop/components/OrdinHost#OH-RF-3
    pub(crate) fn note_finished_task(
        &self,
        workspace_id: WorkspaceId,
        name: &str,
        answer: &str,
        files: &str,
    ) {
        let mut state = lock(&self.state);
        if let Some(conv) = state.convs.get_mut(&workspace_id) {
            let noted = format!(
                "{}\n{}",
                cut_chars(answer, FINISHED_TASK_MAX_CHARS),
                cut_chars(files, FINISHED_TASK_MAX_CHARS)
            );
            conv.finished_tasks.push((name.to_owned(), noted));
            while conv.finished_tasks.len() > FINISHED_TASKS_MAX {
                conv.finished_tasks.remove(0);
            }
        }
    }

    /// OH-WC-1: "Linked documents changed, not sent back:" with one line per changed working-copy item
    /// (its path, its link and its id, the one `propose_push` takes), when the set differs from the one the
    /// last line named. A failed read names nothing and keeps the last set.
    // spec: ordin-desktop/components/OrdinHost#OH-WC-1
    async fn changed_documents_line(&self, workspace_id: WorkspaceId) -> Option<String> {
        let mut changed = match self.ports.workspaces.changed_documents(workspace_id).await {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!(
                    component = COMPONENT,
                    code = e.code.as_str(),
                    "ordin_host.changed_documents_not_read"
                );
                return None;
            }
        };
        changed.sort_by_key(|d| d.item);
        let ids: Vec<_> = changed.iter().map(|d| d.item).collect();
        {
            let mut state = lock(&self.state);
            let conv = state.convs.get_mut(&workspace_id)?;
            if conv.changed_named == ids {
                return None;
            }
            conv.changed_named = ids;
        }
        if changed.is_empty() {
            return None;
        }
        let entries: Vec<String> = changed
            .iter()
            .map(|d| format!("- {} in {} (item {})", d.path, d.link, d.item))
            .collect();
        Some(cut_at_line(
            &format!(
                "Linked documents changed, not sent back (propose_push takes the item):\n{}",
                entries.join("\n")
            ),
            DIRECTORY_PREFIX_MAX_CHARS,
        ))
    }

    /// OH-FIND-1: Ordin's own session holds read and change on the workspace's own folder and read (and change, for a local folder) on the place of
    /// every active link — set at each session start and before each turn, so a link added during
    /// the conversation is read too. A failure is logged and the session goes on without it.
    // spec: ordin-desktop/components/OrdinHost#OH-FIND-1
    pub(crate) async fn ordin_reads_workspace(&self, workspace_id: WorkspaceId) {
        if let Err(e) = self
            .grant_workspace_read(workspace_id, self.config.ordin_agent_instance_id)
            .await
        {
            tracing::warn!(
                component = COMPONENT,
                workspace_id = workspace_id.to_string().as_str(),
                code = e.code.as_str(),
                "ordin_host.ordin_read_not_granted"
            );
        }
    }

    /// OH-CODE-2: when the linked repositories differ from the set Ordin was last told about, the
    /// line naming them now, with OH-CODE-1's rule when any is linked. The first turn after the seed
    /// only remembers the set, which the seed named.
    // spec: ordin-desktop/components/OrdinHost#OH-CODE-2
    async fn linked_repositories_line(&self, workspace_id: WorkspaceId) -> Option<String> {
        let mut names: Vec<String> = match self
            .ports
            .workspaces
            .linked_repositories(workspace_id)
            .await
        {
            Ok(repos) => repos.into_iter().map(|r| r.repository).collect(),
            Err(e) => {
                tracing::warn!(
                    component = COMPONENT,
                    code = e.code.as_str(),
                    "ordin_host.linked_repositories_not_read"
                );
                return None;
            }
        };
        names.sort();
        {
            let mut state = lock(&self.state);
            let conv = state.convs.get_mut(&workspace_id)?;
            let first = conv.repos_named.is_none();
            if conv.repos_named.as_ref() == Some(&names) {
                return None;
            }
            conv.repos_named = Some(names.clone());
            if first {
                return None;
            }
        }
        if names.is_empty() {
            return Some("Linked repositories changed: none are linked now.".to_owned());
        }
        Some(cut_at_line(
            &format!(
                "Linked repositories changed: {}\n{}",
                names.join(", "),
                seed::CODE_IN_RULE.trim_end()
            ),
            DIRECTORY_PREFIX_MAX_CHARS,
        ))
    }

    /// OH-DIR-1: the directory as the seed lists it — each agent's name, key and description — so Ordin
    /// can give work to an agent added during the conversation. Names alone left it no key for
    /// `delegate` (found on Windows after **Add it**).
    // spec: ordin-desktop/components/OrdinHost#OH-DIR-1
    async fn directory_names(&self, workspace_id: WorkspaceId) -> String {
        match self.ports.inspector.directory(workspace_id).await {
            Ok(agents) => {
                let claude = self.config.harness == ordin_types::domain::HarnessKind::ClaudeCode;
                crate::seed::directory_text(&agents, claude)
                    .trim_end()
                    .to_owned()
            }
            Err(e) => {
                log_directory_not_read(workspace_id, &e.code);
                String::new()
            }
        }
    }

    /// Sends a turn now (the conversation is marked busy by the caller).
    async fn dispatch(&self, workspace_id: WorkspaceId, turn: Turn) {
        let text = self.compose(workspace_id, &turn.text).await;
        let target = {
            let mut state = lock(&self.state);
            match state.convs.get_mut(&workspace_id) {
                Some(conv) => {
                    conv.in_flight = turn.waiter;
                    conv.recalls.clear();
                    conv.slack = turn.slack;
                    conv.persons_turn = turn.persons;
                    conv.seed_turn = false;
                    conv.quiet_turn = turn.quiet;
                    conv.working_since = Some(Timestamp::now());
                    Some((conv.run_id, conv.working_since))
                }
                None => {
                    if let Some(w) = turn.waiter {
                        let _ = w.send(TurnEnd::Lost);
                    }
                    None
                }
            }
        };
        let Some((run_id, since)) = target else {
            return;
        };
        // OH-WK-1: `working` with `since` = now for every turn sent to Ordin's run.
        if let Some(since) = since {
            self.turn_changed(workspace_id, OrdinTurnState::Working, None, since, None)
                .await;
        }
        if let Err(e) = self
            .ports
            .supervisor
            .resume_with_decision(run_id, ResumeDecision::Answer { text })
            .await
        {
            tracing::warn!(
                component = COMPONENT,
                workspace_id = workspace_id.to_string().as_str(),
                run_id = run_id.to_string().as_str(),
                code = e.code.as_str(),
                "ordin_host.turn_failed"
            );
            let was_working = self.turn_lost(workspace_id, run_id, OrdinTurnFailure::NotSent);
            self.turn_idle(workspace_id, was_working, Some(OrdinTurnFailure::NotSent))
                .await;
        }
    }

    /// Sends a fixed turn and waits for Ordin's text.
    pub(crate) async fn run_turn(
        &self,
        workspace_id: WorkspaceId,
        text: String,
    ) -> Result<TurnEnd, OhError> {
        self.run_turn_as(workspace_id, text, false).await
    }

    /// OH-SUM-1: a turn whose reply goes only to the caller and is never shown to the person.
    pub(crate) async fn run_quiet_turn(
        &self,
        workspace_id: WorkspaceId,
        text: String,
    ) -> Result<TurnEnd, OhError> {
        self.run_turn_as(workspace_id, text, true).await
    }

    async fn run_turn_as(
        &self,
        workspace_id: WorkspaceId,
        text: String,
        quiet: bool,
    ) -> Result<TurnEnd, OhError> {
        let (tx, rx) = oneshot::channel();
        self.send_turn(
            workspace_id,
            Turn {
                text,
                waiter: Some(tx),
                slack: None,
                persons: false,
                quiet,
            },
        )
        .await?;
        Ok(rx.await.unwrap_or(TurnEnd::Lost))
    }

    /// A turn's text arrived (step 5).
    async fn turn_ended(&self, workspace_id: WorkspaceId, run_id: RunId, text: String) {
        let taken = {
            let mut state = lock(&self.state);
            match state.convs.get_mut(&workspace_id) {
                Some(conv) if conv.run_id == run_id => {
                    let waiter = conv.in_flight.take();
                    let recalls: Vec<MemoryRecallId> = if text.trim().is_empty() {
                        Vec::new()
                    } else {
                        std::mem::take(&mut conv.recalls)
                    };
                    conv.slack = None;
                    conv.turns_since_summary += 1;
                    let seed = std::mem::replace(&mut conv.seed_turn, false);
                    let quiet = std::mem::replace(&mut conv.quiet_turn, false);
                    let since = conv.working_since;
                    Some((
                        waiter,
                        recalls,
                        conv.turns_since_summary,
                        seed,
                        quiet,
                        since,
                    ))
                }
                _ => None,
            }
        };
        let Some((waiter, recalls, turns, seed, quiet, since)) = taken else {
            return;
        };
        // A turn the person waits on that came back with no text: the screens show no answer.
        let failure =
            (!seed && !quiet && text.trim().is_empty()).then_some(OrdinTurnFailure::EmptyReply);
        if let Some(failure) = failure {
            log_turn_without_answer(workspace_id, run_id, failure.as_str(), since, 0);
        }
        // OH-SEED-1: the reply to the seed is Ordin reading its instructions, not an answer to the person.
        // spec: ordin-desktop/components/OrdinHost#OH-SEED-1
        if seed {
            tracing::debug!(
                component = COMPONENT,
                workspace_id = workspace_id.to_string().as_str(),
                "ordin_host.seed_reply_not_shown"
            );
        }
        // OH-SUM-1: the summary of step 32 is Ordin writing for its next session, not an answer.
        // spec: ordin-desktop/components/OrdinHost#OH-SUM-1
        if quiet {
            tracing::debug!(
                component = COMPONENT,
                workspace_id = workspace_id.to_string().as_str(),
                "ordin_host.quiet_reply_not_shown"
            );
        }
        // OH-DC-2: the turn that handed the conversation over has ended; while an agent holds the
        // conversation, nothing Ordin says is shown in it.
        // spec: ordin-desktop/components/OrdinHost#OH-DC-2
        let held = lock(&self.state).held.contains_key(&workspace_id);
        if held && !text.trim().is_empty() {
            tracing::debug!(
                component = COMPONENT,
                workspace_id = workspace_id.to_string().as_str(),
                "ordin_host.reply_while_held_not_shown"
            );
        }
        if !seed && !quiet && !held && !text.trim().is_empty() {
            let dropped = recalls.len().saturating_sub(20);
            let memory_used: Vec<MemoryRecallId> = recalls.into_iter().take(20).collect();
            if !memory_used.is_empty() {
                tracing::info!(
                    component = COMPONENT,
                    workspace_id = workspace_id.to_string().as_str(),
                    recalls = memory_used.len(),
                    dropped,
                    "ordin_host.memory_used"
                );
            }
            let block = Block::Message(MessageBlock {
                text: cut_sentence(&text, MESSAGE_MAX_CHARS),
                attachments: vec![],
                memory_used,
            });
            if let Err(e) = self
                .show_block(workspace_id, MessageAuthor::Ordin, block, false)
                .await
            {
                tracing::warn!(
                    component = COMPONENT,
                    code = e.code().as_str(),
                    "ordin_host.reply_not_stored"
                );
            }
        }
        // OH-AK-3: a knowledge read no task took is checked when Ordin's turn ends, unless a
        // delegation still waits on the person's answer (it takes the read when it starts).
        if !seed && !quiet {
            let read = {
                let mut state = lock(&self.state);
                let waits = state
                    .kept
                    .values()
                    .any(|(ws, k)| *ws == workspace_id && matches!(k, Kept::Delegation(_)));
                match state.convs.get_mut(&workspace_id) {
                    Some(conv) if conv.run_id == run_id && !waits => {
                        conv.pending_knowledge_read.take()
                    }
                    _ => None,
                }
            };
            if let Some(read) = read {
                self.finish_knowledge_read(workspace_id, run_id, &read, None)
                    .await;
            }
        }
        // The conversation is free only once Ordin's reply is stored, so a reader that waits for
        // the turn's end finds the reply.
        let mut was_working = false;
        if let Some(conv) = lock(&self.state).convs.get_mut(&workspace_id) {
            if conv.run_id == run_id {
                conv.busy = false;
                // OH-WK-1: idle when no turn waits; a waiting turn is sent at once with its own
                // `working`.
                if conv.queue.is_empty() {
                    was_working = conv.working_since.take().is_some();
                }
            }
        }
        self.turn_idle(workspace_id, was_working, failure).await;
        if let Some(w) = waiter {
            let _ = w.send(TurnEnd::Text(text));
        }
        // SA-CLOSE-07: C-29 unconfirmed → the planner decides on the turn count alone.
        let context = self
            .ports
            .supervisor
            .context_used_percent(run_id)
            .map(|p| u32::from(p) * 10);
        let summarise = self.ports.usage.should_summarise(context, turns);
        self.next_turn(workspace_id).await;
        if summarise {
            if let Some(me) = self.arc() {
                tokio::spawn(async move {
                    let _ = me
                        .summarise_as(workspace_id, ConversationEnd::ContextLimit)
                        .await;
                });
            }
        }
    }

    async fn next_turn(&self, workspace_id: WorkspaceId) {
        let next = {
            let mut state = lock(&self.state);
            match state.convs.get_mut(&workspace_id) {
                Some(conv) if !conv.busy => conv.queue.pop_front().inspect(|_| {
                    conv.busy = true;
                }),
                _ => None,
            }
        };
        if let Some(turn) = next {
            Box::pin(self.dispatch(workspace_id, turn)).await;
        }
    }

    /// Ordin's run ended or a turn could not be sent: every waiter learns it. True when the screens
    /// had been told Ordin was working (OH-WK-1).
    fn turn_lost(
        &self,
        workspace_id: WorkspaceId,
        run_id: RunId,
        failure: OrdinTurnFailure,
    ) -> bool {
        let mut state = lock(&self.state);
        if let Some(conv) = state.convs.get_mut(&workspace_id) {
            if conv.run_id == run_id {
                conv.busy = false;
                let waiter = conv.in_flight.take();
                // OH-WK-2: the same word the idle event carries, whether a caller or the person waits.
                // spec: ordin-desktop/components/OrdinHost#OH-WK-2
                if waiter.is_some() || conv.working_since.is_some() {
                    log_turn_without_answer(
                        workspace_id,
                        run_id,
                        failure.as_str(),
                        conv.working_since,
                        0,
                    );
                }
                if let Some(w) = waiter {
                    let _ = w.send(TurnEnd::Lost);
                }
                return conv.working_since.take().is_some();
            }
        }
        false
    }

    /// OH-SIL-3: events of Ordin's run were dropped while a turn was in flight or the working state was
    /// set — the turn ends as `lost`, its message is shown and the next queued turn is sent. The run
    /// is not stopped. With no turn in flight nothing more happens.
    // spec: ordin-desktop/components/OrdinHost#OH-SIL-3
    async fn events_lagged(&self, workspace_id: WorkspaceId, run_id: RunId) {
        let in_turn = lock(&self.state).convs.get(&workspace_id).is_some_and(|c| {
            c.run_id == run_id && (c.in_flight.is_some() || c.working_since.is_some())
        });
        if !in_turn {
            return;
        }
        let was_working = self.turn_lost(workspace_id, run_id, OrdinTurnFailure::Lost);
        self.turn_idle(workspace_id, was_working, Some(OrdinTurnFailure::Lost))
            .await;
        self.next_turn(workspace_id).await;
    }

    /// An `Ended` of Ordin's run not caused by this crate: the conversation stays current and the
    /// next message opens a new run (step 5).
    /// `why` is the end's code: a `RunEndReason` in snake case, `stopped_by_host` or `events_closed`.
    async fn run_ended(&self, workspace_id: WorkspaceId, run_id: RunId, why: &'static str) {
        let removed = {
            let mut state = lock(&self.state);
            let removed = match state.convs.get(&workspace_id) {
                Some(conv) if conv.run_id == run_id => state.convs.remove(&workspace_id),
                _ => None,
            };
            if let Some(conv) = &removed {
                if !conv.own_facts.is_empty() {
                    state.ended_facts.insert(run_id, conv.own_facts.clone());
                }
            }
            removed
        };
        if let Some(conv) = removed {
            // OH-WK-2: the run's own end reason stays in the log line only.
            // OH-SIL-1: the message goes into the conversation the turn was in, which keeps no run now;
            // the seed turn and a quiet turn show none.
            let shown_in = (!conv.seed_turn && !conv.quiet_turn).then_some(conv.id);
            self.turn_idle_in(
                workspace_id,
                shown_in,
                conv.working_since.is_some(),
                Some(OrdinTurnFailure::RunEnded),
            )
            .await;
            if !conv.ended_by_us {
                tracing::warn!(
                    component = COMPONENT,
                    workspace_id = workspace_id.to_string().as_str(),
                    run_id = run_id.to_string().as_str(),
                    reason = why,
                    "ordin_host.session_lost"
                );
            }
            let waiting = conv.queue.iter().filter(|t| t.waiter.is_some()).count();
            if conv.in_flight.is_some() || waiting > 0 {
                log_turn_without_answer(workspace_id, run_id, why, conv.working_since, waiting);
            }
            if let Some(w) = conv.in_flight {
                let _ = w.send(TurnEnd::Lost);
            }
            for t in conv.queue {
                if let Some(w) = t.waiter {
                    let _ = w.send(TurnEnd::Lost);
                }
            }
        }
    }

    /// Stops the current conversation's run as this crate's own act (summary, Clear, continue, removal).
    pub(crate) async fn stop_current_run(&self, workspace_id: WorkspaceId) -> Option<RunId> {
        let run = {
            let mut state = lock(&self.state);
            state.convs.get_mut(&workspace_id).map(|c| {
                c.ended_by_us = true;
                c.run_id
            })
        };
        if let Some(run_id) = run {
            self.cancel_logged(run_id).await;
            self.run_ended(workspace_id, run_id, "stopped_by_host")
                .await;
        }
        run
    }

    /// The conversation of a workspace, as held in memory, for the tools.
    pub(crate) fn conv_run(&self, workspace_id: WorkspaceId) -> Option<(ConversationId, RunId)> {
        lock(&self.state)
            .convs
            .get(&workspace_id)
            .map(|c| (c.id, c.run_id))
    }

    /// Cancels a run of this crate's own; a refused cancel is logged with its code and otherwise
    /// ignored, as before.
    pub(crate) async fn cancel_logged(&self, run_id: RunId) {
        if let Err(e) = self.ports.supervisor.cancel(run_id).await {
            log_cancel_failed(run_id, &e.code);
        }
    }

    pub(crate) fn dep(&self, dependency: &'static str, e: DepError) -> OhError {
        tracing::warn!(
            component = COMPONENT,
            dependency,
            code = e.code.as_str(),
            "ordin_host.dependency_failed"
        );
        OhError::DependencyFailed {
            dependency,
            code: e.code,
            retryable: e.retryable,
        }
    }
}

/// What a new conversation's seed carries beyond the workspace (step 3.2 (5)).
#[derive(Debug, Clone, Default)]
pub(crate) struct Carry {
    pub summary: Option<String>,
    /// The continued history of step 48.5.
    pub continued: Option<seed::ContinuedHistory>,
    pub continues: Option<ConversationId>,
}

pub(crate) fn adapter_kind(harness: ordin_types::domain::HarnessKind) -> AdapterKind {
    match harness {
        ordin_types::domain::HarnessKind::ClaudeCode => AdapterKind::ClaudeLocal,
        ordin_types::domain::HarnessKind::CopilotCli => AdapterKind::CopilotLocal,
    }
}

/// `(kind, title)` of a block: the kind identifier and a line naming it.
pub(crate) fn block_title(block: &Block) -> (&'static str, String) {
    match block {
        Block::Message(m) => ("message", m.text.clone()),
        Block::Question(q) => ("question", q.question.clone()),
        Block::Form(f) => ("form", f.title.clone()),
        Block::CrewPlan(_) => ("crew_plan", "Crew plan".to_owned()),
        Block::AgentProposal(p) => ("agent_proposal", p.agent.clone()),
        Block::Access(a) => ("access", a.text.clone()),
        Block::Result(ordin_service_api::blocks::ResultBlock::Offer { offer, .. }) => (
            "offer",
            match offer {
                ordin_service_api::blocks::ResultOffer::SaveAsWorkflow => {
                    "Save as a workflow".to_owned()
                }
                ordin_service_api::blocks::ResultOffer::UpdateTheWorkflow => {
                    "Update the workflow".to_owned()
                }
            },
        ),
        Block::Result(_) => ("result", "Result".to_owned()),
        Block::SlackList(_) => ("slack_list", "Slack messages".to_owned()),
        Block::Table(t) => ("table", t.title.clone()),
        Block::Chart(c) => ("chart", c.title.clone()),
        Block::Report(r) => ("report", r.title.clone()),
        _ => ("block", "Shown".to_owned()),
    }
}

/// The reader of one Ordin run (step 5).
async fn read_run(
    me: Weak<OrdinHost>,
    workspace_id: WorkspaceId,
    run_id: RunId,
    mut events: tokio::sync::broadcast::Receiver<RunEvent>,
    stop: CancellationToken,
) {
    use tokio::sync::broadcast::error::RecvError;
    loop {
        let event = tokio::select! {
            _ = stop.cancelled() => return,
            e = events.recv() => e,
        };
        let Some(host) = me.upgrade() else { return };
        match event {
            Ok(RunEvent::Paused {
                reason: PauseReason::Person { question },
            }) => host.turn_ended(workspace_id, run_id, question).await,
            // spec: ordin-desktop/components/OrdinHost#OH-WK-4
            Ok(RunEvent::Paused { reason }) => {
                let waiting = match reason {
                    PauseReason::SignIn => Some(ordin_service_api::OrdinTurnWaiting::SignIn),
                    PauseReason::Approval { .. } => {
                        Some(ordin_service_api::OrdinTurnWaiting::Approval)
                    }
                    PauseReason::DecisionElsewhere { .. } => {
                        Some(ordin_service_api::OrdinTurnWaiting::DecisionElsewhere)
                    }
                    PauseReason::Person { .. } | PauseReason::RemoteApprovers => None,
                };
                if waiting.is_some() {
                    host.working_waiting(workspace_id, waiting).await;
                }
            }
            Ok(RunEvent::Resumed) => host.working_waiting(workspace_id, None).await,
            Ok(RunEvent::Ended { end }) => {
                let RunEnd { reason, .. } = end;
                host.run_ended(workspace_id, run_id, end_reason_code(reason))
                    .await;
                return;
            }
            // spec: ordin-desktop/components/OrdinHost#OH-WK-3
            Ok(RunEvent::Progress { progress }) => {
                host.working_now(workspace_id, progress.line).await;
            }
            Ok(_) => {}
            // Events were dropped, possibly the pause carrying Ordin's answer.
            Err(RecvError::Lagged(skipped)) => {
                log_events_lagged(workspace_id, run_id, skipped);
                host.events_lagged(workspace_id, run_id).await;
            }
            Err(RecvError::Closed) => {
                host.run_ended(workspace_id, run_id, "events_closed").await;
                return;
            }
        }
    }
}

/// Why a waited turn gave no text, for the log: `timeout`, `not_sent` (with the error's code
/// logged where it was raised) or `lost`. Empty for a turn that answered.
pub(crate) fn turn_failure<E>(
    ended: &Result<Result<TurnEnd, E>, tokio::time::error::Elapsed>,
) -> &'static str {
    match ended {
        Err(_) => "timeout",
        Ok(Err(_)) => "not_sent",
        Ok(Ok(TurnEnd::Lost)) => "lost",
        Ok(Ok(TurnEnd::Text(_))) => "",
    }
}

/// A run's end reason as its snake-case code, for the log.
fn end_reason_code(reason: RunEndReason) -> &'static str {
    match reason {
        RunEndReason::Completed => "completed",
        RunEndReason::Failed => "failed",
        RunEndReason::StoppedAtLimit => "stopped_at_limit",
        RunEndReason::Cancelled => "cancelled",
        RunEndReason::Interrupted => "interrupted",
        RunEndReason::Abandoned => "abandoned",
        RunEndReason::NoReply => "no_reply",
    }
}

/// Milliseconds since `since`; 0 when the turn had no start recorded.
fn elapsed_ms(since: Option<Timestamp>) -> u64 {
    since.map_or(0, |s| {
        u64::try_from(Timestamp::now().unix_millis() - s.unix_millis()).unwrap_or(0)
    })
}

/// The one line for a turn that ends without an answer: the run, the end's code, how long the turn
/// ran and how many queued turns were lost with it. Never the turn's text.
fn log_turn_without_answer(
    workspace_id: WorkspaceId,
    run_id: RunId,
    reason: &'static str,
    since: Option<Timestamp>,
    waiting: usize,
) {
    tracing::warn!(
        component = COMPONENT,
        workspace_id = workspace_id.to_string().as_str(),
        run_id = run_id.to_string().as_str(),
        reason,
        elapsed_ms = elapsed_ms(since),
        waiting = waiting as u64,
        "ordin_host.turn_ended_without_answer"
    );
}

fn log_directory_not_read(workspace_id: WorkspaceId, code: &str) {
    tracing::warn!(
        component = COMPONENT,
        workspace_id = workspace_id.to_string().as_str(),
        code,
        "ordin_host.directory_not_read"
    );
}

fn log_cancel_failed(run_id: RunId, code: &str) {
    tracing::warn!(
        component = COMPONENT,
        run_id = run_id.to_string().as_str(),
        code,
        "ordin_host.cancel_failed"
    );
}

/// The reader of Ordin's run fell behind and `skipped` events were dropped, possibly the pause
/// that carried Ordin's answer.
fn log_events_lagged(workspace_id: WorkspaceId, run_id: RunId, skipped: u64) {
    tracing::warn!(
        component = COMPONENT,
        workspace_id = workspace_id.to_string().as_str(),
        run_id = run_id.to_string().as_str(),
        skipped,
        "ordin_host.run_events_lagged"
    );
}

/// The conversation summary turn gave no text; `reason` as [`turn_failure`] gives it, or
/// `empty_reply`.
pub(crate) fn log_summary_not_written(workspace_id: WorkspaceId, reason: &'static str) {
    tracing::warn!(
        component = COMPONENT,
        workspace_id = workspace_id.to_string().as_str(),
        reason,
        "ordin_host.summary_not_written"
    );
}

/// The turn that tells Ordin a crew ended gave no text.
pub(crate) fn log_crew_end_turn_unanswered(
    crew_run_id: &str,
    reason: &'static str,
    elapsed_ms: u64,
) {
    tracing::warn!(
        component = COMPONENT,
        crew_run_id,
        reason,
        elapsed_ms,
        "ordin_host.crew_end_turn_unanswered"
    );
}

/// The prune participant (step 1).
struct Prune;

#[async_trait::async_trait]
impl ordin_journal::PruneParticipant for Prune {
    fn module(&self) -> &'static str {
        OrdinHost::MODULE
    }

    // spec: ordin-desktop/components/OrdinHost#SA-RECON-07
    async fn prune(
        &self,
        store: &ordin_journal::Datastore,
        request: &ordin_journal::PruneRequest,
    ) -> Result<u64, ordin_journal::PruneFailure> {
        let failed = ordin_journal::PruneFailure {
            code: "OH_DATASTORE_UNAVAILABLE",
        };
        let pool = store.sqlite().ok_or(failed.clone())?;
        let mut tx = pool.begin().await.map_err(|_| failed.clone())?;
        let n = store::prune(&mut tx, request.cutoff, &request.runs_in_progress)
            .await
            .map_err(|_| failed.clone())?;
        tx.commit().await.map_err(|_| failed)?;
        Ok(n)
    }
}

/// Waits at most `within` for a turn; `None` on timeout.
pub(crate) async fn within<T>(
    within: Duration,
    f: impl std::future::Future<Output = T>,
) -> Option<T> {
    tokio::time::timeout(within, f).await.ok()
}

/// OH-ANS-5: the lines the host adds, then the turn's text. Lines that do not fit beside the text are
/// cut at a whole line; the text, which holds the person's words, is not.
// spec: ordin-desktop/components/OrdinHost#OH-ANS-5
pub(crate) fn with_prefix_lines(lines: &[String], text: &str) -> String {
    let room = ordin_runtime_adapter::MAX_ANSWER_CHARS.saturating_sub(text.chars().count() + 1);
    let prefix = cut_at_line(&lines.join("\n"), room);
    if prefix.is_empty() {
        text.to_owned()
    } else {
        format!("{prefix}\n{text}")
    }
}

/// `text` cut to at most `max` characters at the end of a whole line (OH-DIR-1).
pub(crate) fn cut_at_line(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let cut = cut_chars(text, max);
    match cut.rfind('\n') {
        Some(at) => cut[..at].to_owned(),
        None => cut,
    }
}

#[cfg(test)]
mod failure_log_tests {
    use super::*;

    #[derive(Clone, Default)]
    struct Lines(Arc<Mutex<Vec<u8>>>);
    impl std::io::Write for Lines {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().expect("lines").extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// One failure point: its event, a field it must carry, and the call that logs it.
    type Case<'a> = (&'static str, &'a str, Box<dyn Fn() + 'a>);

    /// The lines `f` writes, in ordin's own log format.
    fn logged(f: impl FnOnce()) -> String {
        let lines = Lines::default();
        let writer = lines.clone();
        let subscriber = ordin_types::log::subscriber(move || writer.clone(), tracing::Level::INFO);
        tracing::subscriber::with_default(subscriber, f);
        let text = String::from_utf8(lines.0.lock().expect("lines").clone()).expect("utf-8");
        text
    }

    fn assert_readable(text: &str, event: &str) {
        assert!(text.contains(&format!(r#""event":"{event}""#)), "{text}");
        assert!(!text.contains("invalid_event_name"), "{text}");
        assert!(!text.contains("<debug>"), "{text}");
    }

    #[test]
    fn a_turn_without_an_answer_logs_its_run_reason_and_elapsed_time() {
        let ws = WorkspaceId::new();
        let run = RunId::new();
        let ten_seconds_ago =
            Timestamp::from_unix_millis(Timestamp::now().unix_millis() - 10_000).expect("time");
        // (reason, since, waiting): every end a turn can meet.
        let cases: [(&'static str, Option<Timestamp>, usize); 5] = [
            ("empty_reply", Some(ten_seconds_ago), 0),
            ("not_sent", Some(ten_seconds_ago), 0),
            ("no_reply", Some(ten_seconds_ago), 2),
            ("events_closed", None, 0),
            ("stopped_by_host", Some(ten_seconds_ago), 1),
        ];
        for (reason, since, waiting) in cases {
            let text = logged(|| log_turn_without_answer(ws, run, reason, since, waiting));
            assert_readable(&text, "ordin_host.turn_ended_without_answer");
            assert!(text.contains(&format!(r#""reason":"{reason}""#)), "{text}");
            assert!(text.contains(&run.to_string()), "{text}");
            assert!(text.contains(&format!(r#""waiting":{waiting}"#)), "{text}");
            let line: serde_json::Value =
                serde_json::from_str(text.lines().next().expect("a line")).expect("json");
            let elapsed = line["elapsed_ms"].as_u64().expect("elapsed_ms is a number");
            match since {
                Some(_) => assert!(elapsed >= 10_000, "{text}"),
                None => assert_eq!(elapsed, 0, "{text}"),
            }
        }
    }

    #[test]
    fn every_end_reason_has_a_readable_code() {
        let cases = [
            (RunEndReason::Completed, "completed"),
            (RunEndReason::Failed, "failed"),
            (RunEndReason::StoppedAtLimit, "stopped_at_limit"),
            (RunEndReason::Cancelled, "cancelled"),
            (RunEndReason::Interrupted, "interrupted"),
            (RunEndReason::Abandoned, "abandoned"),
            (RunEndReason::NoReply, "no_reply"),
        ];
        for (reason, code) in cases {
            assert_eq!(end_reason_code(reason), code);
            // The code is the wire form of the reason.
            assert_eq!(
                serde_json::to_value(reason).expect("json"),
                serde_json::Value::String(code.to_owned())
            );
        }
    }

    #[tokio::test]
    async fn a_waited_turn_names_why_it_gave_no_text() {
        let timed_out = tokio::time::timeout(
            Duration::from_millis(1),
            std::future::pending::<Result<TurnEnd, OhError>>(),
        )
        .await;
        assert_eq!(turn_failure(&timed_out), "timeout");
        let cases: [(Result<TurnEnd, OhError>, &str); 3] = [
            (Err(OhError::ConversationUnknown), "not_sent"),
            (Ok(TurnEnd::Lost), "lost"),
            (Ok(TurnEnd::Text("hello there".into())), ""),
        ];
        for (end, reason) in cases {
            assert_eq!(turn_failure(&Ok(end)), reason);
        }
    }

    #[test]
    fn the_other_failure_points_log_codes_and_counts_only() {
        let ws = WorkspaceId::new();
        let run = RunId::new();
        let cases: [Case<'_>; 5] = [
            (
                "ordin_host.run_events_lagged",
                r#""skipped":7"#,
                Box::new(move || log_events_lagged(ws, run, 7)),
            ),
            (
                "ordin_host.cancel_failed",
                r#""code":"SUP_RUN_NOT_FOUND""#,
                Box::new(move || log_cancel_failed(run, "SUP_RUN_NOT_FOUND")),
            ),
            (
                "ordin_host.directory_not_read",
                r#""code":"AGT_UNAVAILABLE""#,
                Box::new(move || log_directory_not_read(ws, "AGT_UNAVAILABLE")),
            ),
            (
                "ordin_host.summary_not_written",
                r#""reason":"timeout""#,
                Box::new(move || log_summary_not_written(ws, "timeout")),
            ),
            (
                "ordin_host.crew_end_turn_unanswered",
                r#""elapsed_ms":1500"#,
                Box::new(|| log_crew_end_turn_unanswered("crew-1", "lost", 1_500)),
            ),
        ];
        for (event, field, f) in cases {
            let text = logged(f);
            assert_readable(&text, event);
            assert!(text.contains(field), "{event}: {text}");
        }
    }
}
