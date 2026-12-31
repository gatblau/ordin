//! The public value types and the two traits of the Crew Orchestrator (CrewOrchestrator.md
//! *Public Interface*): [`Coordinator`], which the Ordin Host implements, and [`CrewHost`], which
//! the programs implement.

use std::sync::Arc;

use ordin_rules::CardWording;
use ordin_runtime_adapter::AdapterKind;
use ordin_types::common::{AgentRef, InputUsed};
use ordin_types::domain::runs::WorkflowStep;
use ordin_types::domain::runs::{CrewCharter, CrewMember, CrewRunState, RunState};
use ordin_types::wire::startup::StartUpReportItem;
use ordin_types::{
    AgentInstanceId, ArtefactId, CodingTaskId, CrewRunId, DecisionId, PlaceId, ProjectId,
    RemoteAgentId, RunId, TriggerId, WorkflowId, WorkspaceId,
};
use serde::{Deserialize, Serialize};

/// One coordinator turn's worth of what Ordin sees (ADR-062: summaries and references, never the
/// conversation).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CrewView {
    pub crew_run_id: CrewRunId,
    pub workspace_id: WorkspaceId,
    pub purpose: String,
    pub members: Vec<CrewMember>,
    pub round: u32,
    pub rounds_left: u32,
    pub seconds_left: u32,
    /// None when the charter sets no request budget.
    pub requests_left: Option<u32>,
    pub inputs: Vec<CrewInput>,
    /// The latest result of each member, newest first; at most one per member.
    pub latest_results: Vec<StepOutcome>,
    /// Saved-steps mode: the outline position reached; None in coordinated mode.
    pub position: Option<String>,
    /// Cancelled when the crew is killed or ends; a coordinator method waiting on the person or on a
    /// turn returns `CoordinatorError::StoppedByPerson` once it is cancelled.
    #[serde(skip)]
    pub cancel: tokio_util::sync::CancellationToken,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct StepOutcome {
    pub member: AgentRef,
    /// "3", "2.1", "3a" in saved-steps mode; "round 4" in coordinated mode.
    pub label: String,
    pub run_id: RunId,
    pub state: RunState,
    /// The member's short summary (ADR-062: a short summary and references, not its transcript).
    pub summary: Option<String>,
    pub artefacts: Vec<ArtefactId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CoordinatorTurn {
    pub calls: Vec<CrewToolCall>,
    pub turns: u32,
}

/// The crew tools of SA-NAME-01 that reach the orchestrator; their MCP arguments are checked by the
/// Ordin Host's provider before they arrive here.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "tool", rename_all = "snake_case")]
pub enum CrewToolCall {
    Delegate {
        member: AgentRef,
        /// The brief, 1–8,000 characters, with a line quoting the person's words (CO-DR-7; the
        /// Ordin Host's provider checks it, OrdinHost.md OH-DR-8).
        // spec: ordin-desktop/components/CrewOrchestrator#CO-DR-7
        brief: String,
        /// Members whose latest results this step uses: each is a hand-off from that member.
        uses_results_of: Vec<AgentRef>,
        /// Inputs by label.
        uses_inputs: Vec<String>,
    },
    Finish {
        summary: String,
    },
    /// `recommendation`: Ordin's suggested answer, shown on the person's question card (ADR-027).
    Escalate {
        question: String,
        recommendation: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "verdict", rename_all = "snake_case")]
pub enum CheckVerdict {
    CarryOn { turns: u32 },
    Shortfall { reason: String, turns: u32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PathDecision {
    pub path: String,
    pub reason: String,
    pub turns: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MemberAnswer {
    pub text: String,
    pub answered_by: AnsweredBy,
    pub turns: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnsweredBy {
    Ordin,
    Person,
}

/// What Ordin decides from: the workspace's principles and boundaries, in the person's order
/// (WorkspaceService.md WS-PR-1), and Ordin's decision guidelines (OrdinHost.md OH-DR-2). Replaces
/// CO-AU's `Principles`.
// spec: ordin-desktop/components/CrewOrchestrator#CO-DR-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct DecisionSources {
    /// 0–20, the person's order.
    pub principles: Vec<String>,
    /// 0–20.
    pub boundaries: Vec<String>,
    /// 1–30, Ordin's decision guidelines in list order.
    pub guidelines: Vec<Guideline>,
}

/// One of Ordin's decision guidelines (OrdinHost.md OH-DR-2).
// spec: ordin-desktop/components/CrewOrchestrator#CO-DR-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Guideline {
    /// "ODG-01".
    pub id: String,
    /// 1–300 characters.
    pub text: String,
}

/// One option a member gave for its question (CO-AU-3).
// spec: ordin-desktop/components/CrewOrchestrator#CO-AU-3
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MemberOption {
    /// 1–80 characters.
    pub label: String,
    /// The member's own recommendation.
    pub recommended: bool,
    /// 1–500 characters.
    pub justification: String,
}

/// Ordin's reading of the options against the principles and boundaries (CO-AU-5). Positions are
/// 1-based, matching the order given to Ordin.
// spec: ordin-desktop/components/CrewOrchestrator#CO-AU-5
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct OptionsJudgement {
    /// One per option, in order.
    pub options: Vec<OptionVerdict>,
    /// One per principle, in order.
    pub principles: Vec<PrincipleVerdict>,
    /// One per guideline, in order (CO-DR-2).
    // spec: ordin-desktop/components/CrewOrchestrator#CO-DR-2
    pub guidelines: Vec<GuidelineVerdict>,
    /// The choice changes the result in a way the person would notice (CO-DR-2).
    pub matters: bool,
    pub turns: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct OptionVerdict {
    pub option: u8,
    pub breaks_boundary: Option<u8>,
    /// Deletes, overwrites or sends something that cannot be taken back (CO-DR-2).
    // spec: ordin-desktop/components/CrewOrchestrator#CO-DR-2
    pub destructive: bool,
    /// Does more than, or other than, what the person asked for (CO-DR-2).
    pub widens_scope: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PrincipleVerdict {
    pub principle: u8,
    pub favours: Favours,
    /// 1–300 characters.
    pub reason: String,
}

/// Which option a guideline favours (CO-DR-2).
// spec: ordin-desktop/components/CrewOrchestrator#CO-DR-2
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct GuidelineVerdict {
    pub guideline: u8,
    pub favours: Favours,
    /// 1–300 characters.
    pub reason: String,
}

/// The basis of a choice Ordin made (CO-DR-4).
// spec: ordin-desktop/components/CrewOrchestrator#CO-DR-4
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DecisionBasis {
    Principle { position: u8, text: String },
    Guideline { id: String, text: String },
    OnlyWithinBoundaries,
    AgentRecommendation,
}

/// The outcome of the fixed rules (CO-DR-6).
// spec: ordin-desktop/components/CrewOrchestrator#CO-DR-6
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleOutcome {
    Choose {
        /// 1-based position of the chosen option.
        option: u8,
        basis: DecisionBasis,
        reason: String,
    },
    Ask(AskedPersonReason),
}

/// Which option a principle favours. Tagged `kind`; `Option`'s position sits beside the tag as
/// `option`, since an internally tagged enum cannot hold a bare number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "option", rename_all = "snake_case")]
pub enum Favours {
    Option(u8),
    Tie,
    NotRelevant,
}

/// Why a question went to the person while autonomy was on (CO-AU-6).
// spec: ordin-desktop/components/CrewOrchestrator#CO-AU-6
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AskedPersonReason {
    TooFewOptions,
    NoOptionWithinBoundaries,
    Tie,
    PrinciplesConflict,
    JudgementUnusable,
    // spec: ordin-desktop/components/CrewOrchestrator#CO-DR-3
    GuidelinesConflict,
    Destructive,
    ScopeChange,
    NotCoveredAndMatters,
    // spec: ordin-desktop/components/CrewOrchestrator#CO-DR-5
    AnswerLimit,
}

/// What the conversation shows for a choice Ordin made (OrdinHost.md OH-AU-5).
// spec: ordin-desktop/components/CrewOrchestrator#CO-AU-7
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ChoiceNote {
    pub decision_id: DecisionId,
    pub member: AgentRef,
    pub question: String,
    pub options: Vec<MemberOption>,
    /// 1-based position of the chosen option.
    pub chosen: u8,
    /// 1-based position of the deciding principle, when one decided.
    pub deciding_principle: Option<u8>,
    /// What decided the choice (CO-DR-4).
    // spec: ordin-desktop/components/CrewOrchestrator#CO-DR-4
    pub basis: DecisionBasis,
    pub reason: String,
}

/// The person's different choice (CO-AU-9).
// spec: ordin-desktop/components/CrewOrchestrator#CO-AU-9
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChangedChoice {
    Option {
        option: u8,
    },
    /// 1–500 characters.
    Other {
        text: String,
    },
}

/// How a changed choice reached the member (CO-AU-9, CO-AU-10).
// spec: ordin-desktop/components/CrewOrchestrator#CO-AU-10
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChangeDelivery {
    Told,
    StepRedone,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PersonQuestion {
    pub kind: PersonQuestionKind,
    pub words: String,
    pub choices: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PersonQuestionKind {
    AskMe,
    RepeatUntil,
    RepeatAtMaximum,
    StepFailedTwice,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TakeOverReason {
    StepFailedTwice {
        position: String,
    },
    CheckFoundShortfall {
        position: String,
        reason: String,
    },
    AgentMissing {
        member: AgentRef,
    },
    AgentChanged {
        member: AgentRef,
    },
    InputMissing {
        label: String,
    },
    /// Ordin asked for the take-over and the orchestrator accepted it (`request_take_over`).
    OrdinAsked {
        position: String,
        reason: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CrewOutcome {
    pub state: CrewRunState,
    pub end_reason: Option<String>,
    pub results: Vec<StepOutcome>,
    /// Positions Ordin changed after taking over (journalled as changed by Ordin).
    pub changed_by_ordin: Vec<String>,
    /// Set when the crew ended `escalated` by Ordin's `escalate` call.
    pub recommendation: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum CoordinatorError {
    #[error("Ordin's session is not available")]
    Unavailable,
    #[error("Ordin's answer could not be used: {0}")]
    Unusable(String),
    #[error("the person stopped the crew")]
    StoppedByPerson,
}

/// One crew run's coordinator: Ordin, in its own harness session, which the Ordin Host owns.
/// Every method is one call the orchestrator makes to Ordin; each that needs a model costs one
/// Ordin turn, reported back in `turns` so the crew's request budget counts it.
// spec: ordin-desktop/components/CrewOrchestrator#SA-RECON-04
#[async_trait::async_trait]
pub trait Coordinator: Send + Sync + 'static {
    /// Coordinated mode: one coordinator turn. The orchestrator gives the purpose, the crew's state and
    /// the members' latest results; Ordin answers with the crew-tool calls it made in that turn
    /// (`delegate`, `finish`, `escalate`; SA-NAME-01). An empty list is treated as `escalate`.
    async fn round(&self, view: &CrewView) -> Result<CoordinatorTurn, CoordinatorError>;

    /// "Ordin checks the result" mark (ADR-064): compare one step's result with the purpose.
    async fn check_result(
        &self,
        view: &CrewView,
        step: &StepOutcome,
    ) -> Result<CheckVerdict, CoordinatorError>;

    /// A condition written in words (ADR-065): choose one path and say why.
    async fn decide_condition(
        &self,
        view: &CrewView,
        words: &str,
        paths: &[String],
    ) -> Result<PathDecision, CoordinatorError>;

    /// A member asked a question (section 5.16): Ordin answers from the request, the workspace and
    /// memory, or puts it to the person and returns the person's answer. May take as long as the
    /// person takes.
    async fn answer_member(
        &self,
        view: &CrewView,
        member: &AgentRef,
        question: &str,
    ) -> Result<MemberAnswer, CoordinatorError>;

    /// An "Ask me" block, a person-decided Repeat until, an `ask_me` *if it fails*, or a Repeat until at
    /// its maximum: Ordin shows a question with these choices in the conversation (a `question` block,
    /// 2C section 7) and returns the choice the person pressed, read by the application, never by a model.
    async fn ask_person(
        &self,
        view: &CrewView,
        question: PersonQuestion,
    ) -> Result<String, CoordinatorError>;

    /// The saved steps do not fit (ADR-064): Ordin takes over from `from_position` and coordinates
    /// round by round from now on. Positions are text ("2.1", "3a"). Only the orchestrator decides
    /// a take-over (R10); when Ordin wants one, it asks through `CrewOrchestrator::request_take_over`.
    async fn take_over(
        &self,
        view: &CrewView,
        from_position: String,
        why: TakeOverReason,
    ) -> Result<(), CoordinatorError>;

    /// The crew ended: Ordin compares the result with the request and reports (one Ordin turn,
    /// ADR-036), and, after a take-over, offers to update the workflow.
    async fn crew_ended(
        &self,
        view: &CrewView,
        outcome: &CrewOutcome,
    ) -> Result<(), CoordinatorError>;

    /// What Ordin decides from when answering for the person is on: the app's switch on and the
    /// workspace's switch on. `Some` even with no principles, since the guidelines are never
    /// empty; `None` means off. No model call.
    // spec: ordin-desktop/components/CrewOrchestrator#CO-DR-1
    async fn decision_sources(
        &self,
        view: &CrewView,
    ) -> Result<Option<DecisionSources>, CoordinatorError>;

    /// One Ordin turn: judge each option against the boundaries, each principle and each guideline
    /// (CO-AU-5, CO-DR-2).
    // spec: ordin-desktop/components/CrewOrchestrator#CO-DR-2
    async fn judge_options(
        &self,
        view: &CrewView,
        member: &AgentRef,
        question: &str,
        options: &[MemberOption],
        sources: &DecisionSources,
    ) -> Result<OptionsJudgement, CoordinatorError>;

    /// Put the question to the person with the options as choices (CO-AU-6). Returns the person's
    /// answer.
    // spec: ordin-desktop/components/CrewOrchestrator#CO-AU-6
    async fn ask_with_options(
        &self,
        view: &CrewView,
        member: &AgentRef,
        question: &str,
        options: &[MemberOption],
        why: AskedPersonReason,
    ) -> Result<MemberAnswer, CoordinatorError>;

    /// Show the choice Ordin made (CO-AU-7); `close_choice` withdraws **Choose differently**
    /// (CO-AU-11).
    // spec: ordin-desktop/components/CrewOrchestrator#CO-AU-7
    async fn show_choice(&self, view: &CrewView, note: &ChoiceNote)
        -> Result<(), CoordinatorError>;
    // spec: ordin-desktop/components/CrewOrchestrator#CO-AU-11
    async fn close_choice(&self, view: &CrewView, decision_id: DecisionId);
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgentAvailability {
    Present { version: String },
    Missing,
}

/// What the program supplies: facts and words the orchestrator cannot produce itself.
// Implemented by: the desktop and personal-server programs, over the Package Catalogue
// (`agent_status`), the Ordin Host (`saved_agent_versions`, `workflow_steps`), the File Service
// (`document_changed`), Localisation (`word_step_approval`), the Rules Engine and the MCP Front
// (`startup_items`), and the remote-agent list (`remote_route`).
#[async_trait::async_trait]
pub trait CrewHost: Send + Sync + 'static {
    /// Package Catalogue / Catalogue Service: is the agent in this workspace, and at which version.
    async fn agent_status(&self, workspace_id: WorkspaceId, member: &AgentRef)
        -> AgentAvailability;
    /// The version each agent of the workflow was saved with (Ordin Host's workflow version).
    async fn saved_agent_versions(
        &self,
        workflow_id: WorkflowId,
        version: u32,
    ) -> Vec<(AgentRef, String)>;
    /// Ordin Host: the steps of another workflow of the workspace, for a "Run another workflow" block.
    async fn workflow_steps(
        &self,
        workspace_id: WorkspaceId,
        workflow_id: WorkflowId,
    ) -> Option<Vec<WorkflowStep>>;
    /// File Service: whether an input document changed since the workflow's last run (application condition).
    async fn document_changed(&self, workspace_id: WorkspaceId, input: &CrewInput) -> bool;
    /// Localisation: the words of an "Ask me first" card and of an approval point.
    fn word_step_approval(
        &self,
        view: &CrewView,
        step_label: &str,
        member: &AgentRef,
        line: &str,
    ) -> CardWording;
    /// Rules Engine lines, adapter verbs and tools for every member, worded (the crew's start-up report).
    async fn startup_items(&self, charter: &CrewCharter) -> Vec<StartUpReportItem>;
    /// Remote agents' route, for the supervisor's start request.
    fn remote_route(&self, remote_agent_id: RemoteAgentId) -> Option<AdapterKind>;
    /// CO-CODE-1 (Workspace Service and Project Service): the git project open for `place_id` when
    /// it is a repository linked to the workspace; `None` otherwise. A program without coding
    /// answers `None`, so every coding step is refused.
    // spec: ordin-desktop/components/CrewOrchestrator#CO-CODE-1
    async fn coding_project(
        &self,
        _workspace_id: WorkspaceId,
        _place_id: PlaceId,
    ) -> Option<ProjectId> {
        None
    }
    /// CO-CODE-2: Project Service `start_coding_task`; `Err` carries the `ProjectError`'s code.
    // spec: ordin-desktop/components/CrewOrchestrator#CO-CODE-2
    async fn start_coding_task(&self, _start: CodingStepStart) -> Result<CodingTaskId, String> {
        Err("CHRT_CODE_STEP_INVALID".to_owned())
    }
    /// OH-WFC-4: the workflow version's "Commit when it finishes" (Ordin Host's workflow version).
    // spec: ordin-desktop/components/OrdinHost#OH-WFC-4
    async fn commit_when_finishes(&self, _workflow_id: WorkflowId, _version: u32) -> bool {
        false
    }
    /// CO-CODE-5: Project Service `commit_workflow_run` with `workflow_commit_on: true`; `Err`
    /// carries the `ProjectError`'s code.
    // spec: ordin-desktop/components/CrewOrchestrator#CO-CODE-5
    async fn commit_workflow_run(
        &self,
        _crew_run_id: CrewRunId,
        _coding_task_id: CodingTaskId,
        _workflow_name: &str,
    ) -> Result<(), String> {
        Err("PROJ_WORKFLOW_COMMIT_OFF".to_owned())
    }
}

/// CO-CODE-2: what the orchestrator gives the Project Service's `start_coding_task` for a coding
/// step (`origin` is the crew round).
// spec: ordin-desktop/components/CrewOrchestrator#CO-CODE-2
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodingStepStart {
    pub project_id: ProjectId,
    pub crew_run_id: CrewRunId,
    pub round_number: u32,
    pub agent_instance_id: AgentInstanceId,
    pub request: String,
    pub task_name: String,
    pub based_on: Option<CodingTaskId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CrewInput {
    pub label: String,
    pub value: CrewInputValue,
    pub used: Vec<InputUsed>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CrewInputValue {
    Text { text: String },
    Documents { artefacts: Vec<ArtefactId> },
    List { items: Vec<String> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrewMode {
    Coordinated,
    SavedSteps,
}

pub struct CrewStart {
    pub charter: CrewCharter,
    pub inputs: Vec<CrewInput>,
    pub coordinator: Arc<dyn Coordinator>,
    /// The person pressed Start (UX-A35). False is accepted only with `trigger_id` (R11, ADR-074:
    /// the trigger was approved when it was set up).
    pub started_by_person: bool,
    /// The trigger whose event started this workflow run (Trigger Service through the Ordin Host's
    /// `workflows.run` immediate start); None for every other start.
    pub trigger_id: Option<TriggerId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PlanCheck {
    pub fits: bool,
    pub problems: Vec<PlanProblem>,
    pub lowered: Vec<LimitLowered>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlanProblem {
    AgentMissing {
        member: AgentRef,
    },
    AgentChanged {
        member: AgentRef,
        saved: String,
        present: String,
    },
    InputMissing {
        label: String,
    },
    TooManyMembers {
        count: u32,
    },
    StepsInvalid {
        code: String,
        position: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LimitLowered {
    pub limit: String,
    pub asked: u32,
    pub maximum: u32,
}
