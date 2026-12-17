# SPEC: Copilot Local Adapter

> **Spec set:** `ordin-desktop` · **Phase:** 3 — Component spec · **Status:** Approved (user, January 2026; Phase 6 passed) · amended January 2026 (the start request's attachments passed to `session_setup`, CPA-REC-1, with the crew-round rule of OQ-REC-9; Approved by the user 2026-01-10) · amended 2026-02-02 (ADR-123: the Copilot CLI is the person's own install; Approved by the user 2026-02-02) · amended 2026-02-26 (ADR-128, autonomous decisions; Approved by the user 2026-02-26) · amended 2026-12-08 (ADR-138: one question with no tools, CPA-ASK-1 to CPA-ASK-4; Approved by the user 2026-12-08)
> **Mode:** greenfield
> **derivedFromHld:** 0.92.0
> **Crate:** `ordin-copilot-adapter` · **Build phase:** 5 · **Programs:** D P
> **Dependencies:** Runtime Adapter interface, MCP Front, Hook Relay, Rules Engine, Identity

## Table of contents

- [Purpose](#purpose)
- [Approach](#approach)
- [Shared Context](#shared-context)
- [Public Interface](#public-interface)
- [Internal Logic](#internal-logic)
- [Data Model](#data-model)
- [Error Table](#error-table)
- [Acceptance Criteria (Gherkin)](#acceptance-criteria-gherkin)
- [Performance / Security / Observability](#performance--security--observability)
- [Gaps](#gaps)

## Purpose

The Copilot Local Adapter is the second local adapter (02:543; 09 ADR-038). It runs one local agent session with the GitHub Copilot SDK for Rust (`github-copilot-sdk`) against a bundled, pinned Copilot CLI server *(superseded 2026-02-02 by CPA-CPX-1: the person's own Copilot CLI)* started for that session, with the agent folder as its working folder (05:15; A-11). It checks the Copilot CLI's own sign-in through the SDK's status call (09 ADR-044), registers the MCP Front's servers for the session (09 ADR-037), sends every tool request to ordin's decision path before it executes — through the SDK's permission handler and pre-tool-use hook, both routed to the Hook Relay in process (09 ADR-045) — and turns the session's streaming events into the `RunEvent` stream the Session Supervisor consumes. It owns the SDK session identifiers and the mapping of SDK events to run events (02:547). It runs on the desktop and the personal server; the agent profile does not offer Copilot (09 ADR-097 item 2; 10 C-75).

## Approach

**Reconciliation assumptions** (decision 80): **SA-RECON-02** — the run-start decision is the Rules Engine's `begin_run`; the run-end decision is the Hook Relay's on `HookMessage::Stop` (R5). **SA-RECON-03** — `StartRun.caller`, `scope_id` and `coding_task_id` are copied into `SessionGrant` (R2). **SA-RECON-01** — the Setup Assistant's Copilot `HarnessProbe` is implemented by the program over this adapter's `probe_*` calls, since this crate does not depend on the Setup Assistant (D3, row 252).

The adapter keeps its logic behind an internal port trait, `CopilotPort` *(chosen here)*, with one production implementation binding `github-copilot-sdk` and one scripted test double, so every rule below is tested without the CLI. One CLI server is started per session (A-11), the safe reading of C-03, and the per-run state machine mirrors the Claude Local Adapter's (start, pause on approval or sign-in, resume, end). Tool requests use the in-process SDK route of 09 ADR-045 rather than a hook file in the agent folder, so the decision, the approval hold and the fail-closed rule are the Hook Relay's single implementation. Error prefix: `CPA_` (internal codes, logged and journalled); at the trait boundary each failure is a 2C `AdapterError` with its `RA_` code. Rejected: one shared CLI server for every session — unconfirmed (10 C-03) and it would mix agent folders; a `preToolUse` command hook written into the agent folder — the Installers own that folder and the in-process route avoids a second channel.

## Shared Context

### Types from `ordin-runtime-adapter` (2C wire §2), used unchanged

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdapterKind { ClaudeLocal, CopilotLocal, HostedAgent, SlackThread }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdapterVerb { Start, Progress, Pause, Resume, Read, Cancel }

#[async_trait::async_trait]
pub trait RuntimeAdapter: Send + Sync {
    fn kind(&self) -> AdapterKind;
    fn unsupported_verbs(&self) -> &'static [AdapterVerb];
    async fn start(&self, ctx: &AdapterContext, req: StartRun) -> Result<RunHandle, AdapterError>;
    fn events(&self, ctx: &AdapterContext, run: &RunHandle)
        -> Result<futures::stream::BoxStream<'static, RunEvent>, AdapterError>;
    async fn resume(&self, ctx: &AdapterContext, run: &RunHandle, decision: ResumeDecision)
        -> Result<(), AdapterError>;
    async fn read(&self, ctx: &AdapterContext, run: &RunHandle) -> Result<RunSnapshot, AdapterError>;
    async fn cancel(&self, ctx: &AdapterContext, run: &RunHandle) -> Result<(), AdapterError>;
}

#[derive(Debug, Clone)]
pub struct AdapterContext {
    pub correlation_id: String,
    pub deadline: std::time::Instant,
    pub cancel: tokio_util::sync::CancellationToken,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RunHandle {
    pub run_id: RunId,
    pub adapter: AdapterKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runtime_session_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote_thread_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct StartRun {
    pub run_id: RunId,
    pub workspace_id: WorkspaceId,
    pub target: RunTarget,
    pub input: StartInput,
    pub attachments: Vec<ArtefactId>,
    pub limits: RunLimits,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thread: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelChoice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thinking: Option<ThinkingLevel>,
    /// Copied into the MCP Front's `SessionGrant` (2C wire).
    pub caller: ToolCaller,            // Ordin | Agent | CrewMember { crew_run_id } | HostedAgent
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope_id: Option<ScopeId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coding_task_id: Option<CodingTaskId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RunTarget {
    AgentInstance { agent_instance_id: AgentInstanceId },
    RemoteAgent { remote_agent_id: RemoteAgentId },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StartInput {
    Command { name: String, arguments: String },
    FreeText { text: String },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RunLimits {
    pub wall_clock_secs: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_budget: Option<u32>,
    pub idle_timeout_secs: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RunEvent {
    Started {
        #[serde(skip_serializing_if = "Option::is_none")]
        runtime_session_id: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        remote_thread_id: Option<String>,
    },
    Progress { progress: RunProgress },
    HarnessPlan { steps: Vec<String> },
    Paused { reason: PauseReason },
    Resumed,
    Usage { usage: UsageDelta },
    Ended { end: RunEnd },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PauseReason {
    Approval { approval_id: ApprovalId },
    SignIn,
    Person { question: String },
    DecisionElsewhere { link: url::Url },
    /// Hosted agent: waiting for the hosted agent's approvers (2C C-14). This adapter never emits it.
    RemoteApprovers,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct UsageDelta {
    pub model_turns: u32,
    pub tool_calls: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_tokens: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_tokens: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cached_input_tokens: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RunEnd {
    pub reason: RunEndReason,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub final_message: Option<String>,   // at most 32,768 characters (LW-15)
    pub artefacts: Vec<ArtefactId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunEndReason { Completed, Failed, StoppedAtLimit, Cancelled, Interrupted, Abandoned, NoReply }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResumeDecision {
    Approve { approval_id: ApprovalId },
    Reject {
        approval_id: ApprovalId,
        #[serde(skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    Answer { text: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RunSnapshot {
    pub run_id: RunId,
    pub state: RunState,       // domain part of 2C
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<RunEnd>,
    pub checked_at: Timestamp,
}

#[derive(Debug, Clone, thiserror::Error, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AdapterError {
    #[error("verb not offered")] VerbNotOffered { verb: AdapterVerb },
    #[error("harness signed out")] SignedOut,
    #[error("harness version not tested")] HarnessUntested { found: String },
    #[error("route unreachable")] Unreachable,
    #[error("plan allowance exhausted")] AllowanceExhausted { service_message: String },
    #[error("remote thread busy")] ThreadBusy,
    #[error("unknown run")] UnknownRun,
    #[error("deadline passed")] Deadline,
    /// The adapter's own validation failed: `RA_TARGET_MISMATCH`, `RA_COMMAND_UNKNOWN`,
    /// `RA_INPUT_TOO_LARGE`, `RA_HANDLE_INVALID`, `RA_RESUME_MISMATCH` (2C C-13).
    #[error("invalid request")] InvalidRequest { code: String },
    /// The remote side refused the request; `code` is the adapter's journalled code (2C C-13).
    #[error("refused")] Refused { code: String },
}
// Codes: RA_VERB_NOT_OFFERED, RA_SIGNED_OUT, RA_HARNESS_UNTESTED, RA_UNREACHABLE,
// RA_ALLOWANCE_EXHAUSTED, RA_THREAD_BUSY, RA_UNKNOWN_RUN, RA_DEADLINE.
```

`RunProgress` (2C wire §1): `{ line: String /* 1–160 chars */, count: Option<ProgressCount> }`, `ProgressCount { done: u64, total: Option<u64> }`. 2C validation rows enforced: `target` = `agent_instance` (`RA_TARGET_MISMATCH`); `input.name` 1–64 characters (`RA_COMMAND_UNKNOWN`); `arguments` 0–16,384, `text` 1–16,384 characters (`RA_INPUT_TOO_LARGE`); resume `approval_id` matches the pause (`RA_RESUME_MISMATCH`); `reason` ≤ 500, `Answer.text` 1–4,000 characters.

### Hook protocol types (2C wire §3, §4)

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ToolOrigin { BuiltIn, OrdinMcpFront { server: String }, PackageMcpServer { server: String } }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HarnessKind { ClaudeCode, CopilotCli }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HookMessage {
    PreToolUse {
        harness: HarnessKind,
        tool: String,
        origin: ToolOrigin,
        arguments: serde_json::Value,
        #[serde(skip_serializing_if = "Option::is_none")]
        harness_tool_use_id: Option<String>,
        /// The sub-agent that asked, when the payload names it (C-78; 2C C-20).
        #[serde(skip_serializing_if = "Option::is_none")]
        subagent: Option<String>,
    },
    PostToolUse {
        harness: HarnessKind,
        tool: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        harness_tool_use_id: Option<String>,
        succeeded: bool,
    },
    Stop { harness: HarnessKind },
}

/// The relay writes zero or one `Holding`, then exactly one final reply.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HookReply {
    Holding { call_id: HookCallId, approval_id: ApprovalId, deadline: Timestamp },
    Allow { call_id: HookCallId },
    /// To a `stop`, `Deny` means "do not end yet": `reason` is given to the agent (2C C-20).
    Deny { call_id: HookCallId, reason: String },
    /// Reply to `post_tool_use` and `stop`.
    Ack { call_id: HookCallId },
}
```

Timing (LW-21, LW-22): allow or deny without *ask* within 2 s; the decision path's own deadline is 50 s; past it the answer is deny with reason "waiting for the person's approval" (09 ADR-045). The Copilot CLI documents a hook timeout as allow (08:94), which is why the deadline the adapter gives the SDK is never reached: the in-process call returns at 50 s.

### MCP Front boundary (crate `ordin-mcp-front`, B6 contract)

```rust
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ServerName(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProgramProfile { Desktop, PersonalServer, AgentProfile }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SessionGrant {
    pub run_id: RunId,
    pub workspace_id: WorkspaceId,
    pub agent_instance_id: AgentInstanceId,
    pub harness: HarnessKind,
    pub profile: ProgramProfile,
    pub caller: ToolCaller,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope_id: Option<ScopeId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coding_task_id: Option<CodingTaskId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SessionMcpConfig { pub servers: Vec<McpServerLaunch> }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct McpServerLaunch {
    pub name: ServerName,
    pub command: std::path::PathBuf,
    pub args: Vec<String>,
    pub env: std::collections::BTreeMap<String, String>,
}

impl McpFront {
    pub async fn open_session(&self, grant: SessionGrant) -> Result<SessionMcpConfig, McpError>;
    pub async fn close_session(&self, run_id: RunId) -> Result<(), McpError>;
}
```

Which tools a session is offered is decided by each tool provider from the `SessionGrant`, not by this adapter: the crew tools (`delegate`, `finish`, `escalate`, server `ordin`) reach a session only when the Ordin Host's provider recognises the run as a coordinator session (02:545 "Crew members receive the crew tools only when the session is a coordinator"; SA-NAME-01). `ORDIN_MCP_TOKEN` inside `env` is a secret.

### Hook Relay boundary (crate `ordin-hook-relay`, HookRelay.md)

```rust
pub struct HookSessionSpec { pub run_id: RunId, pub agent_instance_id: AgentInstanceId, pub workspace_id: WorkspaceId, pub harness: HarnessKind }
impl HookRelay {
    pub fn open_session(&self, spec: HookSessionSpec) -> Result<HookSessionEnv, HookRelayError>;
    pub fn close_session(&self, run_id: RunId);
    pub fn session_events(&self, run_id: RunId) -> futures::stream::BoxStream<'static, HookSessionEvent>;
    /// Copilot SDK route: the same decision path as a hook call, in process (no socket, no MAC).
    pub async fn decide_in_process(&self, run_id: RunId, message: HookMessage) -> HookReply;
}

pub enum HookSessionEvent {
    Holding { approval_id: ApprovalId, tool: String },
    DeniedAtDeadline { approval_id: ApprovalId, tool: String },
    Decided { tool: String, allowed: bool },
    ToolUsed { tool: String, origin: ToolOrigin, succeeded: bool },
    TurnStopping,
}
```

`open_session` is still called, so the relay keeps the per-session state its decision path needs; the returned `HookSessionEnv` is not passed to the CLI (no hook process runs, X3b).

### Identity boundary (crate `ordin-identity`, IdentityAndCredentials.md)

```rust
impl Identity {
    /// Refresh with the stored refresh token only, never a prompt. `Ok(true)` when a new access
    /// token was obtained; `Ok(false)` when there is no refresh token or the provider refused it.
    pub async fn refresh_silently(&self, kind: CredentialKind) -> Result<bool, CredError>;
}
```

Used with `CredentialKind::Github` (03 golden path: "With Copilot, the application first refreshes the GitHub sign-in silently").

The Copilot CLI's own sign-in stays separate from ordin's GitHub sign-in and ordin never reads the CLI's credentials (09 ADR-044).

### Rules Engine boundary (crate `ordin-rules`, RulesEngine.md)

```rust
impl RulesEngine {
    pub async fn begin_run(&self, facts: RunStartFacts) -> Result<RunStartDecision, RulesError>;
}
// RunStartFacts { run_id, agent_instance_id, workspace_id, crew_charter_id, command, text, scope, asker, started_by, started_by_id }
// RunStartDecision { outcome: StartOutcome, command, tool_subset, single_call, limit_seconds, … }
// StartOutcome { Proceed, Ended { control, ending }, Replied { control, text } }
```

The adapter calls only `begin_run` (R5). The run-end decision is the Hook Relay's, reached through `decide_in_process(run_id, HookMessage::Stop { harness: CopilotCli })`.

### Configuration consumed

| Item | Source | Value |
|---|---|---|
| Copilot CLI path and pinned version *(superseded 2026-02-02 by CPA-CPX-1)* | bundled sidecar (05:15, 05 "Copilot CLI (server mode)") | absolute path; version compiled in |
| Tested versions | organisation profile `harnesses[]` with `name: copilot` | list |
| Model per level | organisation profile `usage.level_models.copilot.<level>`; `automatic` is Copilot's own selection (2D-2) | string |
| Stop deadline | SA-STOP-01 | 10 s |
| Removed from the CLI's environment | 2D-1c | `COPILOT_GITHUB_TOKEN`, `GH_TOKEN`, `GITHUB_TOKEN` |

## Public Interface

```rust
// crate ordin-copilot-adapter

pub struct CopilotLocalAdapter { /* private */ }

#[derive(Debug, Clone)]
pub struct CopilotAdapterConfig {
    pub cli_path: std::path::PathBuf,
    pub cli_version: String,
    pub tested_versions: Vec<String>,
    pub app_data_root: std::path::PathBuf,
    pub profile: ProgramProfile,
    pub stop_deadline: std::time::Duration,
}

/// The Copilot CLI's device sign-in on a Linux server is unconfirmed (10 C-48); until it is,
/// the personal server offers Claude only. Compiled constant, chosen here.
pub const C48_SERVER_SIGN_IN_CONFIRMED: bool = false;

/// Same role as in the Claude Local Adapter: what StartRun does not carry. Implemented by the
/// program over the Session Supervisor, the Installers, the Usage Planner and the Crew Orchestrator
/// (`crew_charter_id`) (owned here; D3 pattern).
#[async_trait::async_trait]
pub trait SessionSetupSource: Send + Sync {
    async fn session_setup(&self, run_id: RunId, agent_instance_id: AgentInstanceId)
        -> Result<CopilotSessionSetup, SessionSetupError>;
}

/// The program could not assemble a session's setup. Named so that it does not clash with
/// `ordin_setup::SetupError` (SetupAssistant.md SA-RECON-07). `code` is the error code of the
/// owner whose call failed (for example a Session Supervisor, Installers or Usage Planner code).
#[derive(Debug, thiserror::Error)]
#[error("session setup failed: {code}")]
pub struct SessionSetupError { pub code: String }

/// Carries no folder grants: a Copilot session works in its agent folder only, and this adapter
/// assumes no granted directory outside it (the Agent Folder Manager makes no grant for Copilot).
#[derive(Debug, Clone)]
pub struct CopilotSessionSetup {
    pub agent_folder: std::path::PathBuf,
    /// `None` = Copilot's automatic selection (2D-2 `automatic`; 10 C-37).
    pub model: Option<String>,
    pub attachment_paths: Vec<std::path::PathBuf>,
    pub package_servers: Vec<PackageMcpServer>,
    /// Present when a persisted SDK session continues (Recovery after restart; 10 C-05).
    pub resume_session_id: Option<String>,
    /// Crew member runs (`StartRun.caller` is `ToolCaller::CrewMember { crew_run_id }`): the crew run's
    /// charter, which the program reads from `CrewOrchestrator::get(crew_run_id)` (`CrewRun.crew_charter_id`);
    /// `None` for every other caller.
    pub crew_charter_id: Option<CrewCharterId>,
}

#[derive(Clone)]
pub struct PackageMcpServer {
    pub name: String,                                    // 1–64 chars, ^[a-zA-Z0-9_.-]+$
    pub command: std::path::PathBuf,
    pub args: Vec<String>,
    pub env: std::collections::BTreeMap<String, String>, // may hold secrets; never logged
}

impl CopilotLocalAdapter {
    /// Refuses `ProgramProfile::AgentProfile` with CPA_PROFILE_NOT_OFFERED (09 ADR-097 item 2; 10 C-75),
    /// and `PersonalServer` with CPA_SERVER_SIGN_IN_UNCONFIRMED while C48_SERVER_SIGN_IN_CONFIRMED is false.
    pub fn new(
        config: CopilotAdapterConfig,
        port: std::sync::Arc<dyn CopilotPort>,
        mcp: std::sync::Arc<ordin_mcp_front::McpFront>,
        hooks: std::sync::Arc<ordin_hook_relay::HookRelay>,
        rules: std::sync::Arc<ordin_rules::RulesEngine>,
        identity: std::sync::Arc<ordin_identity::Identity>,
        setup: std::sync::Arc<dyn SessionSetupSource>,
    ) -> Result<Self, CopilotAdapterError>;

    pub async fn shutdown(&self);

    /// Facts for the Setup Assistant's Copilot `HarnessProbe`, which the program implements over
    /// these three calls (this crate has no edge to the Setup Assistant; ADR-100 item 1 as amended,
    /// row 252, SA-RECON-01). `probe_sign_in` = `CopilotServer::auth_status` with the CLI server
    /// started if it is not running; `probe_start_sign_in` = `start_login`; `probe_repair` stops
    /// and restarts the CLI server.
    pub async fn probe_sign_in(&self) -> Result<CopilotAuthStatus, CopilotAdapterError>;
    pub async fn probe_start_sign_in(&self) -> Result<(), CopilotAdapterError>;
    pub async fn probe_repair(&self) -> Result<(), CopilotAdapterError>;

    /// The `HarnessModels` the program gives the Usage Planner (RuntimeAdapterInterface.md, O63).
    pub fn harness_models(&self) -> std::sync::Arc<dyn HarnessModels>;
}

impl RuntimeAdapter for CopilotLocalAdapter {
    // kind() == AdapterKind::CopilotLocal
    // unsupported_verbs() == &[]    (2C: copilot_local offers every verb)
}

#[derive(Debug, thiserror::Error)]
pub enum CopilotAdapterError {
    #[error("Copilot is not offered in this profile")] ProfileNotOffered,
    #[error("Copilot sign-in on a server is not confirmed")] ServerSignInUnconfirmed,
    #[error("adapter configuration invalid: {0}")] ConfigInvalid(&'static str),
    #[error("Copilot CLI server unreachable: {code}")] PortFailed { code: &'static str, retryable: bool },
}
```

`HarnessModels` for the Copilot CLI: `harness()` = `CopilotCli`; `per_session_model()` = true (`SessionOptions.model`; `None` is Copilot's automatic selection); `accepts_model(name)` = `name` is `automatic` or 1–100 characters of `[A-Za-z0-9._-]`; `default_level_models()` = 2D's default `usage.level_models.copilot` (`automatic` for every level).

No hook file is written for Copilot and no `ordin-hook` process runs: tool requests are decided in process through the Hook Relay (X3b; O57).

**Called by.**

| Item | Caller |
|---|---|
| `new`, `shutdown`, `harness_models` | Ordin Desktop program (`SdkCopilotPort`, Identity, the program's `SessionSetupSource`); Ordin Server program, personal profile, which skips construction on `ServerSignInUnconfirmed` (row 253); `harness_models` is passed to the Usage Planner through `UsagePlanner::set_harnesses`, which each program calls once its local adapters are built |
| `probe_sign_in`, `probe_start_sign_in`, `probe_repair` | the desktop program's Copilot `HarnessProbe`, registered with the Setup Assistant (`register_probe`); the personal server registers none, because the Setup Assistant skips `copilot` on the server (C-48) |
| `RuntimeAdapter` methods | Session Supervisor, through the program's `AdapterRegistry` |
| `SessionSetupSource` (implemented, not called) | implemented by the programs over the Session Supervisor, the Installers' `record(id).launch` (`HarnessLaunch::Copilot.working_dir` → `agent_folder`), the Usage Planner and the Crew Orchestrator's `get` (`crew_charter_id`) |

### `CopilotPort` — internal port over `github-copilot-sdk` *(chosen here)*

Every name below is this spec's; the production implementation `SdkCopilotPort` binds each to the SDK's client, session, permission handler, hook, MCP server, status, persistence and event features that 08:95 lists.

**SA-CLOSE-01** (*chosen here*; closes G-CPA-1). The port above is the contract this spec tests; binding it to the SDK is a codegen-time step against the pinned `github-copilot-sdk` version, not an open question. The mapping read on January 2026 from the crate's published README (docs.rs, version 1.0.23; the last version with generated API documentation is 1.0.15) is:

| Port item | `github-copilot-sdk` item |
|---|---|
| `CopilotPort::start_server` | `github_copilot_sdk::Client::start(ClientOptions)` (async), one client per session (A-11) |
| session start / resume | `Client::create_session(SessionConfig)` / `Client::resume_session(ResumeSessionConfig)` → `github_copilot_sdk::session::Session` |
| permission decisions | trait `github_copilot_sdk::handler::PermissionHandler` (`async fn handle(&self, SessionId, RequestId, PermissionRequestData) -> PermissionResult`), installed with `SessionConfig::with_permission_handler` |
| pre- and post-tool-use hooks | trait `github_copilot_sdk::hooks::SessionHooks`, installed with `SessionConfig::with_hooks`; events `HookEvent::PreToolUse`, `HookEvent::PostToolUse` (success only) and `on_post_tool_use_failure` for failures |
| MCP server option | the session configuration key `mcp_servers` |
| streamed events | `Session::subscribe()` → `EventSubscription` of `SessionEvent` (`event_type` text plus JSON `data`: `assistant.message_delta`, `assistant.message`, `assistant.reasoning_delta`, `assistant.reasoning`); `RecvErrorKind::Lagged` and `RecvErrorKind::Closed` |
| `auth_status`, `start_login` | not named in the README: `auth_status` is the CLI server's JSON-RPC `auth.getStatus` (08:93), bound at codegen to the SDK's RPC accessor (the README shows `session.rpc()`); when the pinned version offers no accessor for it, `auth_status` runs the bundled CLI's own status command as a child process and reads its output, and `start_login` runs the bundled CLI's `copilot login` as a child process, both as this spec already states |

Codegen confirms each row against the generated documentation of the pinned version and records the version in the crate's `Cargo.toml`; a row whose item is renamed at that version is bound to the renamed item without changing the port. The scripted test double implements the port, so every rule of this spec is tested without the SDK.

```rust
#[async_trait::async_trait]
pub trait CopilotPort: Send + Sync {
    /// Starts one Copilot CLI server for one session (A-11) with the given environment and working folder.
    async fn start_server(&self, spec: CliServerSpec) -> Result<Box<dyn CopilotServer>, PortError>;
}

pub struct CliServerSpec {
    pub cli_path: std::path::PathBuf,
    pub working_folder: std::path::PathBuf,
    pub env: std::collections::BTreeMap<String, String>,
}

#[async_trait::async_trait]
pub trait CopilotServer: Send + Sync {
    /// The SDK's auth.getStatus (09 ADR-044; 08:93).
    async fn auth_status(&self) -> Result<CopilotAuthStatus, PortError>;
    /// Starts the CLI's own `copilot login` flow (C-25, Copilot half open).
    async fn start_login(&self) -> Result<(), PortError>;
    async fn create_session(&self, opts: SessionOptions) -> Result<String /* session id */, PortError>;
    async fn resume_session(&self, session_id: &str, opts: SessionOptions) -> Result<(), PortError>;
    async fn send(&self, session_id: &str, text: &str) -> Result<(), PortError>;
    fn events(&self, session_id: &str) -> futures::stream::BoxStream<'static, CopilotEvent>;
    async fn abort(&self, session_id: &str) -> Result<(), PortError>;
    /// Stops the CLI server; kills it after `deadline`.
    async fn stop(&self, deadline: std::time::Duration);
}

pub struct CopilotAuthStatus { pub signed_in: bool, pub method: Option<String> }

pub struct SessionOptions {
    pub model: Option<String>,
    /// Same JSON as SessionMcpConfig::to_mcp_servers_json() plus package servers.
    pub mcp_servers: serde_json::Value,
    /// Called for every tool request before it executes; must return within 55 s.
    pub pre_tool_use: std::sync::Arc<dyn ToolGate>,
    /// Called for every permission request the CLI raises.
    pub permission: std::sync::Arc<dyn ToolGate>,
    /// Called after every tool call.
    pub post_tool_use: std::sync::Arc<dyn ToolObserver>,
}

#[async_trait::async_trait]
pub trait ToolGate: Send + Sync {
    async fn decide(&self, tool: &str, arguments: serde_json::Value, tool_use_id: Option<String>) -> GateAnswer;
}
pub enum GateAnswer { Allow, Deny { reason: String } }

#[async_trait::async_trait]
pub trait ToolObserver: Send + Sync {
    async fn tool_used(&self, tool: &str, tool_use_id: Option<String>, succeeded: bool);
}

pub enum CopilotEvent {
    SessionStarted,
    AssistantText { text: String },
    ToolStarted { tool: String },
    ToolFinished { tool: String, succeeded: bool },
    /// The CLI's to-do list, where its events carry it (10 C-41).
    TodoList { items: Vec<String> },
    Usage { requests: Option<u32>, input_tokens: Option<u64>, output_tokens: Option<u64>, cached_input_tokens: Option<u64> },
    /// The turn ended; `final_text` is the assistant's last message.
    TurnEnded { final_text: Option<String> },
    SignedOut,
    AllowanceExhausted { message: String },
    Error { message: String },
    ServerExited { status: Option<i32> },
}
```

### Example

`start` for `{"kind":"free_text","text":"Summarise the three quotes in one table"}` with `CopilotSessionSetup { model: None, .. }`:

```json
{"run_id":"0192a1d0-1111-7aaa-8bbb-ccccddddeeee","adapter":"copilot_local","runtime_session_id":"sess_8f3a2c"}
```

Events:

```json
{"kind":"started","runtime_session_id":"sess_8f3a2c"}
{"kind":"progress","progress":{"line":"Read files","count":{"done":1}}}
{"kind":"harness_plan","steps":["Read the three quotes","Compare the rates","Write the table"]}
{"kind":"usage","usage":{"model_turns":1,"tool_calls":3}}
{"kind":"ended","end":{"reason":"completed","final_message":"Here is the table of the three quotes.","artefacts":[]}}
```

A denied tool request: `ToolGate::decide("shell", {"command":"rm -rf build"}, Some("call_7"))` → `decide_in_process(run_id, PreToolUse { harness: CopilotCli, tool: "shell", origin: BuiltIn, … })` → `HookReply::Deny { reason: "Shell commands are not allowed for this agent." }` → `GateAnswer::Deny { reason }`.

## Internal Logic

### `start(ctx, req)`

1. Validate `req` against the 2C rows (`CPA_TARGET_MISMATCH`, `CPA_INPUT_INVALID`); refuse a run already held (`CPA_SESSION_EXISTS`). Log `copilot.start.received`.
2. `setup.session_setup(run_id, agent_instance_id)` → `CPA_SETUP_FAILED` on error (retryable; the `SessionSetupError` code is logged with `run_id`); agent folder missing → `CPA_AGENT_FOLDER_MISSING`.
3. Version: `cli_version` not in `tested_versions` (when the list is non-empty) → `CPA_HARNESS_UNTESTED` (`AdapterError::HarnessUntested { found }`).
4. **Environment** built from an empty map *(chosen here, 2D-1c)*: `PATH`, `HOME`, `USER`, `LOGNAME`, `SHELL`, `LANG`, `LC_ALL`, `TMPDIR`, `HTTPS_PROXY`, `HTTP_PROXY`, `NO_PROXY`, and on Windows `USERPROFILE`, `APPDATA`, `LOCALAPPDATA`, `SystemRoot`, `TEMP`. `COPILOT_GITHUB_TOKEN`, `GH_TOKEN` and `GITHUB_TOKEN` are never present, so the CLI uses its own sign-in (2D-1c; 09 ADR-073 *Status*).
5. `port.start_server(CliServerSpec { cli_path, working_folder: agent_folder, env })` → `CPA_SERVER_START_FAILED` (`RA_UNREACHABLE`, retryable). One server per session (A-11). *Conditional on 10 C-03:* if C-03 confirms one SDK client can run sessions with different folders, a shared server is permitted by a later revision; this spec keeps one per session either way.
6. **Sign-in.** `auth_status()` → unreadable: `CPA_AUTH_STATUS_UNREADABLE` (retryable). `signed_in: false` →
   1. `identity.refresh_silently(CredentialKind::Github)` (03 golden path); then `auth_status()` again.
   2. Still signed out → emit `Started`, `Paused { SignIn }`, call `start_login()` (09 ADR-044). *Conditional on 10 C-25 (Copilot half open):* if `copilot login` cannot complete when started with no terminal, the start-up path still pauses on `SignIn` and the person signs in from the Copilot CLI itself (ADR-044 fallback); the adapter polls `auth_status()` every 5 s for 15 minutes *(chosen here)*, as below.
   3. On signed in: emit `Resumed`, continue at step 7. After 15 minutes the run stays paused on `SignIn`; `resume(Answer)` starts `start_login()` again.
7. Emit `Started` (when not already emitted). **Run-start decision:** `rules.begin_run(RunStartFacts { … })` filled as in the Claude Local Adapter outside the agent profile (`crew_charter_id` from `CopilotSessionSetup.crew_charter_id`, `asker: None`); `Proceed` → continue with `command`, `tool_subset`, `single_call` and `limit_seconds` applied; `Ended { ending }` / `Replied { text }` → `Ended { Completed, final_message }` (`CPA_RUN_START_ENDED`, no session created); `RulesError` → `Ended { Failed }` (`CPA_RULES_UNAVAILABLE`, fail closed).
8. **Register.** `mcp.open_session(SessionGrant { run_id, workspace_id, agent_instance_id, harness: CopilotCli, profile, caller: StartRun.caller, scope_id: StartRun.scope_id, coding_task_id: StartRun.coding_task_id })` → `CPA_MCP_OPEN_FAILED`; `hooks.open_session(HookSessionSpec { run_id, agent_instance_id, workspace_id, harness: CopilotCli })` → `CPA_HOOK_OPEN_FAILED` (closing the MCP session first). Merge package servers into the MCP servers JSON; a clash with an MCP Front server name → `CPA_SERVER_NAME_CLASH`.
9. **Session.** Build `SessionOptions { model, mcp_servers, pre_tool_use, permission, post_tool_use }` where both gates are a `RelayGate` *(chosen here)* bound to the run, and the observer forwards `PostToolUse` to `hooks.decide_in_process` (the relay journals it). `resume_session_id` present → `resume_session(..)`; error → *conditional on 10 C-05:* if a persisted session cannot be resumed, emit `Ended { Interrupted }` with `CPA_SESSION_NOT_RESUMABLE` (03 Recovery after restart). Otherwise `create_session(..)` → session id (`CPA_SESSION_CREATE_FAILED`, retryable). The session id is `runtime_session_id`.
10. **First turn.** `Command` → `/<name> <arguments>` *(assumed here: the form the Copilot CLI accepts for a prompt file installed by the vscode or agents-md Installer; conditional on 10 C-01 and C-60 — if Copilot does not load what the Installer writes, the command text is sent as is and the Installers, not this adapter, carry the change; the HLD names no other fallback)*; `FreeText` → the text; attachments as `Attached: <path>` lines. `send(session_id, text)` → `CPA_SEND_FAILED`.
11. Return `RunHandle { run_id, adapter: CopilotLocal, runtime_session_id: Some(session_id) }`. Everything up to here within `ctx.deadline`; past it → `AdapterError::Deadline` after stopping the server and closing the MCP and relay sessions.

### Tool requests — `RelayGate::decide(tool, arguments, tool_use_id)`

1. Classify origin: a tool name the MCP Front registered for this session (`mcp__<server>__<tool>` or the SDK's server-qualified form) → `OrdinMcpFront { server }`; a package server → `PackageMcpServer { server }`; otherwise `BuiltIn` (2C: the MCP Front classification is the core's, not the harness's).
2. `hooks.decide_in_process(run_id, PreToolUse { harness: CopilotCli, tool, origin, arguments, harness_tool_use_id })`, bounded by 55 s *(chosen here: above the relay's 50 s deadline)*.
3. `Allow` → `GateAnswer::Allow`. `Deny { reason }` → `GateAnswer::Deny { reason }`. A `Holding` reply is not returned by the in-process call; the relay emits `HookSessionEvent::Holding` instead. Timeout, error or panic in the call → `GateAnswer::Deny { reason: "ordin could not check this action." }` and `CPA_GATE_FAILED` logged (fail closed, 09 ADR-045).
4. *Conditional on 10 C-02 and C-27:* every tool request, including MCP and first-party tools, reaches the permission handler or the pre-tool-use hook and a deny blocks it. If either spike shows a tool kind that bypasses both, the HLD's fallback applies: the session runs with no built-in tools, so that only ordin's MCP Front can act (09 ADR-045); the adapter then passes an empty built-in tool list through `SessionOptions` *(field added to the port when the spike names the SDK option)*.

### Session events → run events

| `CopilotEvent` | Effect |
|---|---|
| `SessionStarted` | logged |
| `AssistantText` | not shown; updates `checked_at` |
| `ToolStarted` | none (the gate already decided) |
| `ToolFinished { tool, succeeded }` | increment tool calls; `Progress` with the plain line of the Claude Local Adapter's table (built-in file reads → "Read files", writes → "Changed a file", MCP servers by server name, otherwise "Used a tool"; never a tool identifier, 11:75) |
| `TodoList { items }` | *Conditional on 10 C-41:* 3–7 items of ≤ 80 characters → `HarnessPlan { steps }`; otherwise dropped and journalled `RA_PLAN_INVALID`; without C-41 the event never arrives and the run shows events only (09 ADR-068 item 4) |
| `Usage` | `Usage { model_turns: 1 per TurnEnded, tool_calls, tokens where present }` — *conditional on 10 C-37*: token fields `None` where Copilot does not report them; budgets for Copilot are counted in requests (09 ADR-038) |
| `TurnEnded { final_text }` | `hooks.decide_in_process(run_id, Stop { harness: CopilotCli })`: `Ack` or `Allow` → `Ended { Completed, final_message }`; `Deny { reason }` → `reason` sent as the next turn (the Rules Engine counts refusals and asks a person after its own limit, which arrives as `HookSessionEvent::Holding` → `Paused { Approval }`); skipped while an approval is outstanding (the run stays paused) |
| `SignedOut` | `Paused { SignIn }` and the sign-in flow of `start` step 6 |
| `AllowanceExhausted { message }` | `Ended { Failed, final_message: message (≤ 500 chars) }`, `CPA_ALLOWANCE_EXHAUSTED` |
| `Error { message }` | `Ended { Failed }`, `CPA_SESSION_ERROR`; message to Diagnostics only |
| `ServerExited` before `Ended` | `Ended { Failed }`, `CPA_SERVER_EXITED` |

Hook Relay session events: `Holding` → `Progress { "Waiting for your approval" }`; `DeniedAtDeadline { approval_id }` → `Paused { Approval { approval_id } }` once; `Decided` clears an outstanding hold; `ToolUsed` is ignored here (counted from `ToolFinished`).

### `resume(ctx, run, decision)`

Same rules as the Claude Local Adapter: unknown → `UnknownRun`; not paused → `CPA_NOT_PAUSED`; mismatching `approval_id` or decision kind → `CPA_RESUME_MISMATCH`. Approval at run start or end continues those steps. A tool approval: emit `Resumed`, `send` the turn "The person approved the action you asked for. Make the same call again now." or "The person did not approve the action. Reason: <reason>. Continue without it." The Rules Engine allows the approved call once when repeated. `SignIn` accepts only `Answer` (restarts `start_login`).

### `cancel(ctx, run)`, stop and shutdown

`abort(session_id)`, then `stop(stop_deadline)` (kill after 10 s, `CPA_STOP_DEADLINE` logged), emit `Ended { Cancelled }`; idempotent on an ended run. Clean-up: `hooks.close_session`, `mcp.close_session` (errors logged), drop the server. `shutdown()` stops every live run within `stop_deadline` + 1 s and emits `Ended { Interrupted }`.

### `events` and `read`

As the Claude Local Adapter: a replayable ordered buffer (≤ 10,000 events, consecutive `Progress` merged beyond), several subscribers, ending after `Ended`; `read` from memory, `UnknownRun` after a restart — the Session Supervisor then calls `start` with `resume_session_id` (C-05) or marks the run interrupted.

## Data Model

N/A — the adapter owns no table. Run state belongs to the Session Supervisor, tool requests and decisions to the Journal and the Rules Engine; SDK session persistence (C-05) is the Copilot CLI's own store under the person's account, which the adapter does not read.

## Error Table

| Condition | Status | Code | Response Body |
|---|---|---|---|
| Constructed for the agent profile | `Err(permanent)` from `new` | `CPA_PROFILE_NOT_OFFERED` | `CopilotAdapterError::ProfileNotOffered` |
| Constructed for the personal server while C-48 is unconfirmed | `Err(permanent)` from `new` | `CPA_SERVER_SIGN_IN_UNCONFIRMED` | `CopilotAdapterError::ServerSignInUnconfirmed` |
| Configuration path not absolute | `Err(permanent)` from `new` | `CPA_CONFIG_INVALID` | `CopilotAdapterError::ConfigInvalid("<field>")` |
| A probe call cannot reach or start the CLI server | `Err(retryable)` | `CPA_PROBE_FAILED` | `CopilotAdapterError::PortFailed { code: "CPA_PROBE_FAILED", retryable: true }` |
| Target is a remote agent | `Err(permanent)` | `CPA_TARGET_MISMATCH` | `AdapterError::InvalidRequest { code: \"RA_TARGET_MISMATCH\" }` |
| Input outside 2C limits | `Err(permanent)` | `CPA_INPUT_INVALID` | `AdapterError::InvalidRequest { code: "RA_COMMAND_UNKNOWN" | "RA_INPUT_TOO_LARGE" }` |
| Run already held | `Err(permanent)` | `CPA_SESSION_EXISTS` | `AdapterError::InvalidRequest { code: \"RA_HANDLE_INVALID\" }` |
| Session setup source fails | `Err(retryable)` | `CPA_SETUP_FAILED` | `AdapterError::Unreachable` |
| Agent folder missing | `Err(permanent)` | `CPA_AGENT_FOLDER_MISSING` | `AdapterError::Unreachable` |
| CLI version not tested | `Err(permanent)` | `CPA_HARNESS_UNTESTED` | `AdapterError::HarnessUntested { found: "1.0.97" }` |
| CLI server does not start | `Err(retryable)` | `CPA_SERVER_START_FAILED` | `AdapterError::Unreachable` |
| Sign-in status unreadable | `Err(retryable)` | `CPA_AUTH_STATUS_UNREADABLE` | `AdapterError::Unreachable` |
| Signed out after the silent GitHub refresh | run event | `CPA_SIGNED_OUT` | `Paused { SignIn }`; person sees "Sign in again" (11:1050) |
| Rules Engine ends the run at start (`StartOutcome::Ended` or `Replied`) | run event | `CPA_RUN_START_ENDED` | `Ended { Completed, final_message: <ending or reply> }` |
| Rules Engine unavailable at run start or end | run event | `CPA_RULES_UNAVAILABLE` | `Ended { Failed }` |
| MCP Front `open_session` fails | `Err(retryable)` | `CPA_MCP_OPEN_FAILED` | `AdapterError::Unreachable` |
| Hook Relay `open_session` fails | `Err(retryable)` | `CPA_HOOK_OPEN_FAILED` | `AdapterError::Unreachable` |
| Package server name clashes with an MCP Front server | `Err(permanent)` | `CPA_SERVER_NAME_CLASH` | `AdapterError::Unreachable` |
| SDK session cannot be created | `Err(retryable)` | `CPA_SESSION_CREATE_FAILED` | `AdapterError::Unreachable` |
| Persisted session cannot be resumed (C-05) | run event | `CPA_SESSION_NOT_RESUMABLE` | `Ended { Interrupted }` |
| First turn cannot be sent | `Err(retryable)` | `CPA_SEND_FAILED` | `AdapterError::Unreachable` |
| `start` past `ctx.deadline` | `Err(retryable)` | `CPA_DEADLINE` | `AdapterError::Deadline` |
| Decision call errors or exceeds 55 s | tool request denied | `CPA_GATE_FAILED` | `GateAnswer::Deny { reason: "ordin could not check this action." }` |
| Allowance used up | run event | `CPA_ALLOWANCE_EXHAUSTED` | `Ended { Failed, final_message: "<service message>" }` |
| SDK session error | run event | `CPA_SESSION_ERROR` | `Ended { Failed }` |
| CLI server exits before the run ended | run event | `CPA_SERVER_EXITED` | `Ended { Failed }` |
| Verb on an unknown run | `Err(permanent)` | `CPA_UNKNOWN_RUN` | `AdapterError::UnknownRun` |
| Resume of a run not paused | `Err(permanent)` | `CPA_NOT_PAUSED` | `AdapterError::InvalidRequest { code: \"RA_RESUME_MISMATCH\" }` |
| Resume with another approval or a wrong decision kind | `Err(permanent)` | `CPA_RESUME_MISMATCH` | `AdapterError::InvalidRequest { code: \"RA_RESUME_MISMATCH\" }` |
| CLI server not stopped within the deadline | logged; killed | `CPA_STOP_DEADLINE` | — |

## Acceptance Criteria (Gherkin)

```gherkin
Feature: Copilot Local Adapter

  Background:
    Given a scripted CopilotPort double and test doubles of the MCP Front, the Hook Relay, the Rules Engine and Identity
    And the profile lists tested Copilot CLI version "1.0.98"

  Scenario: Happy path — free text runs to completion
    Given auth_status reports signed in and the Rules Engine's begin_run returns Proceed
    When start is called with free text "Summarise the three quotes in one table"
    Then a CLI server is started with the agent folder as its working folder
    And create_session receives the MCP servers JSON returned by open_session
    And the events are started, progress, usage and ended with reason "completed"

  Scenario: Credential variables never reach the CLI server
    Given ordin's environment holds COPILOT_GITHUB_TOKEN, GH_TOKEN and GITHUB_TOKEN
    When start is called
    Then the CliServerSpec environment holds none of the three

  Scenario: Every tool request goes through the Hook Relay and a deny blocks it
    Given the Hook Relay answers Deny with reason "Shell commands are not allowed for this agent."
    When the session raises a pre-tool-use request for tool "shell"
    Then decide_in_process is called with harness "copilot_cli" and origin "built_in"
    And the gate answers Deny with the same reason

  Scenario: Fail closed — the decision call times out
    Given decide_in_process does not answer within 55 seconds
    When the session raises a permission request
    Then the gate answers Deny with reason "ordin could not check this action."

  Scenario: Edge — signed out, the GitHub sign-in is refreshed silently first
    Given auth_status reports signed out, refresh_silently(Github) returns true, and auth_status then reports signed in
    When start is called
    Then no Paused event is emitted and the session is created

  Scenario: Edge — still signed out, the run pauses for the person's sign-in
    Given auth_status reports signed out until start_login has run and 10 seconds have passed
    When start is called
    Then the events begin with started and paused with reason "sign_in"
    And after auth_status reports signed in the next event is resumed

  Scenario: Edge — an approval outlives the deadline and is approved later
    Given the Hook Relay emits DeniedAtDeadline for approval "A7"
    Then the adapter emits paused with reason approval "A7"
    When resume is called with approve "A7"
    Then the adapter emits resumed and sends a turn telling the model to make the same call again

  Scenario: Error — refused in the agent profile
    When the adapter is constructed with profile "agent_profile"
    Then construction fails with code CPA_PROFILE_NOT_OFFERED

  Scenario: Error — the CLI server exits during a turn
    Given the port emits ServerExited before TurnEnded
    Then the last event is ended with reason "failed"
    And the MCP Front and Hook Relay sessions for the run are closed

  Scenario: Edge — a harness to-do list becomes a plan (C-41)
    Given the port emits TodoList with items "Read the three quotes", "Compare the rates", "Write the table"
    Then the adapter emits harness_plan with those three steps

  Scenario: The program's Copilot probe reads the sign-in through the adapter
    Given the CLI server is not running and auth_status reports signed in with method "device"
    When the program's probe calls probe_sign_in
    Then the CLI server is started once
    And the reply has signed_in true and method "device"
```

## Performance / Security / Observability

- **Performance targets:** `start` returns within 5 s p95 when signed in (CLI server start dominates *(assumed here)*). An SDK event becomes a `RunEvent` within 50 ms p95 (07: first progress within 1 s). A gate decision without *ask* adds ≤ 2 s (LW-21). Adapter memory per run ≤ 8 MiB excluding the CLI server; up to 8 sessions at once (A-04), each with its own server (R-05: server memory unmeasured).
- **Security:** In-process callers only. Inputs checked against 2C limits. The CLI server's environment is built from an allow-list and never carries GitHub tokens (2D-1c). Every tool request is decided before it executes and any failure denies (09 ADR-045). Never logged or journalled: tool arguments (the relay journals a digest), assistant text, prompts, final messages, `PackageMcpServer.env` values, `ORDIN_MCP_TOKEN`, Identity tokens and the CLI's sign-in method beyond its kind. The adapter never reads the CLI's credentials (09 ADR-044).
- **Observability:** `tracing` events with fields `run_id`, `runtime_session_id`, `agent_instance_id`, `workspace_id`, `correlation_id`, `code`: `copilot.start.received`, `copilot.server.started` (`cli_version`), `copilot.sign_in.status` (`signed_in`), `copilot.sign_in.started`, `copilot.session.created`, `copilot.gate.decided` (`tool_kind` = built_in/ordin/package, `allowed`), `copilot.run.paused` (`reason_kind`), `copilot.run.resumed`, `copilot.run.ended` (`reason`), `copilot.stop.deadline`. No metrics or spans (D and P only; SA-XC-04/05).

## Gaps

None.

## Amendment January 2026 — The start request's attachments passed to the session setup

> **Status:** Approved by the user 2026-01-10 ("proceed with recommendations"), with OrdinDesktop.md OQ-REC-9 resolved as recommended. Counterparts: `components/ClaudeLocalAdapter.md` CLA-REC-2 (the same change to its own trait), `components/OrdinDesktop.md`, amendment January 2026 — Follow-ups of 2026-01-10 (DSK-REC-29, closing OQ-REC-7 as the user chose it on 2026-01-10: crew members receive the documents they are given as attachments, not only tasks).

- **CPA-REC-1** `SessionSetupSource::session_setup` gains a third argument, the start request's attachments:

  ```rust
  #[async_trait::async_trait]
  pub trait SessionSetupSource: Send + Sync {
      /// `attachments`: `StartRun.attachments` of the run being started, in the order given
      /// (at most 50 after `check_start`, 2C). The program turns them into
      /// `CopilotSessionSetup.attachment_paths`; the adapter does not read them itself.
      async fn session_setup(&self, run_id: RunId, agent_instance_id: AgentInstanceId,
                             attachments: &[ArtefactId])
          -> Result<CopilotSessionSetup, SessionSetupError>;
  }
  ```

  In `start`, step 2 reads: "`setup.session_setup(run_id, agent_instance_id, &req.attachments)` → `CPA_SETUP_FAILED` on error", with every other part of step 2 unchanged. The adapter passes the slice as it received it; it does not remove duplicates, check the count or read any artefact. `CopilotSessionSetup.attachment_paths` keeps its meaning. Each program's implementation takes the new argument: the desktop program reads it as OrdinDesktop.md DSK-REC-29 states, including its crew-round rule (OQ-REC-9): for a run whose origin is a crew round, an input document that is an existing file outside the member's agent folder is left out of `attachment_paths` and logged `crew_input_not_attached`, and the member finds it from its brief; for a task the same document fails the setup with `RA_ATTACHMENT_NOT_GRANTED`, surfaced by this adapter as `CPA_SETUP_FAILED`; the server program (OrdinServer.md, the `SessionSetupSource` row) takes the argument too; how it fills `attachment_paths` is not changed by this amendment.

### Acceptance Criteria (Gherkin) — added scenarios

```gherkin
  Scenario: Happy path — the start request's attachments reach the session setup (CPA-REC-1)
    Given a StartRun whose attachments are artefacts A and B
    When the adapter starts the session
    Then session_setup is called with attachments [A, B] in that order

  Scenario: Edge case — a crew member's input outside its agent folder (CPA-REC-1, OrdinDesktop.md DSK-REC-29)
    Given a crew round whose input artefact A is an existing file in a place, outside the member's agent folder
    When the adapter starts the member's session
    Then the session starts, CopilotSessionSetup.attachment_paths does not hold A's path
    And the program logs crew_input_not_attached

  Scenario: Error path — a task's attachment outside its agent folder (CPA-REC-1, OrdinDesktop.md DSK-REC-29)
    Given a task whose attached artefact A is an existing file in a place, outside the agent folder
    When the adapter starts the session
    Then the start fails with CPA_SETUP_FAILED and the setup code RA_ATTACHMENT_NOT_GRANTED is logged with the run id
```

### Gaps

None.

## Amendment 2026-01-31 — Named tool servers reach the session grant

> **Status:** Approved by the user, 2026-01-31 ("approve as written"). Every section above stays in force.

- In the step that registers the session with the MCP Front, `SessionGrant.only_servers` is `StartRun.only_servers`, copied unchanged like `caller`, `scope_id` and `coding_task_id` (McpFront.md SA-MCP-SRV-01). An adopted run has `None`.

## Amendment 2026-02-02 — The Copilot CLI is the person's own installation (CPA-CPX-1 to CPA-CPX-5)

> **Status:** Approved by the user, 2026-02-02 ("approve, and allow Copilot without a company profile"). Source: user decision 2026-02-02; HLD ADR-123. **derivedFromHld:** 0.73.0. Every section above stays in force except where this amendment changes it.

- **CPA-CPX-1 Purpose and configuration.** In *Purpose*, "against a bundled, pinned Copilot CLI server" reads "against the Copilot CLI the person installed, started in server mode". In *Configuration consumed*, the row *Copilot CLI path and pinned version* is replaced by: *Copilot CLI path and version* — source: `CopilotCliSource::current()` (CPA-CPX-2), asked at every `start` and every probe call — value: an absolute path and the version string the CLI printed. The row *Tested versions* is unchanged.
- **CPA-CPX-2 The CLI is asked for, not fixed at construction.** `CopilotAdapterConfig` loses `cli_path` and `cli_version`; its other fields are unchanged. The adapter takes one more dependency, implemented by each program:

  ```rust
  /// The Copilot CLI the person installed (ADR-123). Implemented by the program.
  #[async_trait::async_trait]
  pub trait CopilotCliSource: Send + Sync {
      /// The CLI to use now; `None` when none is installed.
      async fn current(&self) -> Option<CopilotCli>;
  }

  #[derive(Debug, Clone, PartialEq, Eq)]
  pub struct CopilotCli { pub path: std::path::PathBuf, pub version: String }

  pub fn new(
      config: CopilotAdapterConfig,
      port: std::sync::Arc<dyn CopilotPort>,
      cli: std::sync::Arc<dyn CopilotCliSource>,
      mcp: std::sync::Arc<ordin_mcp_front::McpFront>,
      hooks: std::sync::Arc<ordin_hook_relay::HookRelay>,
      rules: std::sync::Arc<ordin_rules::RulesEngine>,
      identity: std::sync::Arc<ordin_identity::Identity>,
      setup: std::sync::Arc<dyn SessionSetupSource>,
  ) -> Result<Self, CopilotAdapterError>;
  ```

  A CLI installed after the program started is used by the next `start` with no restart.
- **CPA-CPX-3 `start` step 3 is replaced.** `cli.current()`: `None`, or a `path` that is not absolute → log `copilot.cli.missing` (fields `run_id`, `code`) and return `CPA_SERVER_START_FAILED` (`AdapterError::Unreachable`, retryable): no server is started. `Some(found)` → `found.version` not in `tested_versions` (when the list is non-empty) → `CPA_HARNESS_UNTESTED` (`AdapterError::HarnessUntested { found: found.version }`), as before. Step 4's environment adds the folder of `found.path` at the end of `PATH` when no entry is already that folder (the rule of SetupAssistant.md SET-R1-8), so a CLI installed through npm finds its Node.js runtime. Step 5 starts the server with `CliServerSpec { cli_path: found.path, … }`. `copilot.server.started` logs `found.version`.
- **CPA-CPX-4 Probe calls.** `probe_sign_in`, `probe_start_sign_in` and `probe_repair` ask `cli.current()` first; `None` → `CPA_PROBE_FAILED` (`PortFailed { code: "CPA_PROBE_FAILED", retryable: true }`). The program's probe never reaches them in that case, because its `locate` has already answered `None` (OrdinDesktop.md DSK-CPX-3).
- **CPA-CPX-5 No new code.** The missing-CLI path reuses `CPA_SERVER_START_FAILED` and `CPA_PROBE_FAILED`; `CPA_CONFIG_INVALID` no longer checks a CLI path, because the configuration holds none.

### Error Table — rows changed

| Condition | Result | Code | Maps to |
|---|---|---|---|
| No Copilot CLI installed at `start` (`current()` is `None` or not absolute) | `Err(retryable)` | `CPA_SERVER_START_FAILED` | `AdapterError::Unreachable` |
| No Copilot CLI installed at a probe call | `Err(retryable)` | `CPA_PROBE_FAILED` | `CopilotAdapterError::PortFailed { code: "CPA_PROBE_FAILED", retryable: true }` |
| CLI version not tested | `Err(permanent)` | `CPA_HARNESS_UNTESTED` | `AdapterError::HarnessUntested { found: <current().version> }` |

```gherkin
  Background (amended): the scripted CopilotPort double, a CopilotCliSource double, and test doubles of the MCP Front, the Hook Relay, the Rules Engine and Identity
    And the CopilotCliSource double answers "/home/p/.local/bin/copilot" at version "1.0.98"
    And the profile lists tested Copilot CLI version "1.0.98"

  Scenario: Happy path — the session's server is started from the person's CLI (CPA-CPX-3)
    When start is called with free text "Summarise the three quotes in one table"
    Then the CLI server is started with cli_path "/home/p/.local/bin/copilot"
    And its environment's PATH ends with "/home/p/.local/bin"
    And copilot.server.started is logged with version "1.0.98"

  Scenario: Error path — no Copilot CLI installed (CPA-CPX-3)
    Given the CopilotCliSource double answers None
    When start is called
    Then start returns CPA_SERVER_START_FAILED as AdapterError::Unreachable, retryable
    And no CLI server is started
    And copilot.cli.missing is logged

  Scenario: Edge case — a CLI installed after construction is used without a restart (CPA-CPX-2)
    Given the CopilotCliSource double answered None at construction
    And it now answers "/home/p/.local/bin/copilot" at version "1.0.98"
    When start is called
    Then the CLI server is started with cli_path "/home/p/.local/bin/copilot"

  Scenario: Error path — a probe call with no CLI installed (CPA-CPX-4)
    Given the CopilotCliSource double answers None
    When the program's probe calls probe_sign_in
    Then it returns CPA_PROBE_FAILED, retryable
```

### Gaps

None.

## Amendment 2026-02-04 — ordin's own tools as declared tools (CPA-HT-1 to CPA-HT-7)

> **Status:** Approved by the user, 2026-02-04 ("proceed with recommendations"). Source: HLD ADR-124 (C-113). **derivedFromHld:** 0.74.0. Every section above stays in force except where this amendment changes it.

- **CPA-HT-1 The port declares and answers tools.** `SessionOptions` gains two fields, and the port gains one trait:

  ```rust
  pub struct SessionOptions {
      // model, mcp_servers, pre_tool_use, permission, post_tool_use: unchanged.
      /// Tools ordin declares in `session.create` and `session.resume` (`tools`).
      pub host_tools: Vec<HostTool>,
      /// Answers every call the CLI sends for a declared tool.
      pub host_tool_handler: std::sync::Arc<dyn HostToolHandler>,
  }

  #[derive(Debug, Clone, PartialEq)]
  pub struct HostTool {
      /// `mcp__<server>__<tool>`.
      pub name: String,
      pub description: String,
      /// JSON Schema, `"type": "object"` at the root.
      pub parameters: serde_json::Value,
  }

  #[async_trait::async_trait]
  pub trait HostToolHandler: Send + Sync {
      async fn call(
          &self,
          name: &str,
          arguments: serde_json::Value,
          cancel: tokio_util::sync::CancellationToken,
      ) -> HostToolAnswer;
  }

  #[derive(Debug, Clone, PartialEq, Eq)]
  pub enum HostToolAnswer { Success { text: String }, Failure { text: String } }
  ```

  `CliCopilotPort` sends `host_tools` as `tools: [{ "name", "description", "parameters" }]` in `session.create` and `session.resume`. On the event `external_tool.requested` (`requestId`, `toolName`, `arguments`) it calls the handler in its own task, then sends `session.tools.handlePendingToolCall { sessionId, requestId, result: { textResultForLlm, resultType: "success" | "failure" } }`. A request for a session it does not hold is answered `resultType: "failure"`, text "This tool is not offered to this session." The scripted double records the declared tools and lets a test send a call.
- **CPA-HT-2 `start` step 8 changes.** After `mcp.open_session(..)`, the adapter reads `ToolDispatch::harness_tools(run_id)` (McpFront.md SA-MCP-HT-1) and builds one `HostTool` per key: name `mcp__<server>__<tool>`, the spec's `description` and `input_schema`. A name longer than 64 characters is not declared and is logged `warn` `copilot.host_tool_skipped` {`run_id`, `server`, `tool`}. The MCP servers JSON passed to the CLI then holds **only** the package servers (with `tools: ["*"]`); the MCP Front's `SessionMcpConfig` servers are not passed, and their bridge is never started for a Copilot session. `CPA_SERVER_NAME_CLASH` is unchanged.
- **CPA-HT-3 Answering a call.** The handler maps the name back to its `ToolKey` from the declared set (an unknown name → `Failure { "This tool is not offered to this session." }`, logged with `MCP_TOOL_NOT_OFFERED`), then calls `dispatch_harness(run_id, key, arguments, cancel)`. `Ok(result)` → `Success { text }` when `!result.is_error`, otherwise `Failure { text }`. `Err(McpError)` → `Failure { "This tool could not be run." }`, logged with the error's code. The Rules Engine decides inside `dispatch_harness`. The adapter adds no decision of its own.
- **CPA-HT-4 The gates.** When the CLI also raises `permission.requested` or the pre-tool-use hook for a declared tool, `RelayGate` classifies the name `mcp__<server>__<tool>` as `OrdinMcpFront { server }` (step 1 of *Tool requests*, unchanged). The Hook Relay then answers as it does for an MCP Front call today, and the decision is made once, in the pipeline.
- **CPA-HT-5 Cancellation and stop.** Each call gets a child of the run's cancel token. `cancel`, stop and shutdown cancel it, and the CLI is answered `Failure` with the pipeline's text, never left without an answer. A call still running when the server is stopped is dropped with the server.
- **CPA-HT-6 Resume.** `resume_session` declares the same `host_tools`, read again from `harness_tools`, so a session resumed after a restart (C-05) keeps ordin's tools.
- **CPA-HT-7 No new code.** Outcomes use the pipeline's `MCP_` codes and this adapter's existing codes.

```gherkin
  Scenario: ordin's tools are declared, not launched (CPA-HT-2)
    Given the MCP Front offers work.report and knowledge.note_write to run R
    And the package declares the MCP server "quotes"
    When the adapter starts run R
    Then the session declares host tools "mcp__work__report" and "mcp__knowledge__note_write"
    And its mcpServers hold only "quotes"

  Scenario: A declared tool's call runs through the MCP Front (CPA-HT-3)
    Given run R has declared "mcp__work__report"
    When the CLI requests "mcp__work__report" with valid arguments
    Then dispatch_harness is called for R with server "work" and tool "report"
    And the CLI receives resultType "success" with the provider's text

  Scenario: A denied call is answered as a failure (CPA-HT-3)
    Given the Rules Engine denies "mcp__work__report" with reason "Not in this workspace."
    When the CLI requests it
    Then the CLI receives resultType "failure" with text "Not in this workspace."

  Scenario: A call in progress at cancel is answered (CPA-HT-5)
    Given a declared-tool call is running for run R
    When the run is cancelled
    Then the CLI receives resultType "failure" for that request

  Scenario: A resumed session keeps the declared tools (CPA-HT-6)
    Given run R persisted session S with declared tools
    When the adapter resumes S after a restart
    Then session.resume declares the same host tools
```

### Gaps

None.

## Amendment 2026-02-05 — A sign-in finished in its own process is seen (CPA-CPX-6)

> **Status:** Approved by the user 2026-02-05. Source: the 0.2.1-test.4 smoke test on a Mac with a Copilot licence: after the browser sign-in, first start stayed on "Waiting for you to sign in in your browser…" until ordin was restarted, and then went on by itself. `probe_start_sign_in` runs `copilot login` as its own process; the probe's CLI server reads the sign-in when it starts, so a server already running kept answering signed out. **derivedFromHld:** 0.75.0. Every section above stays in force except where this amendment changes it.

- **CPA-CPX-6 Awaiting a sign-in.** `probe_start_sign_in`, once `start_login` succeeds, notes the time the sign-in started. While a noted sign-in is awaited, `probe_sign_in` asks the running probe server first; when it answers signed out and at least 15 s have passed since the sign-in started or since the server was last started again for it, it stops and starts the probe server again (as `probe_repair` does) and asks the new server, answering with that. A signed-in answer ends the wait. A wait that has lasted more than 15 minutes ends without a restart, and the server is asked as before. With no sign-in started, a signed-out answer starts nothing again. No code and no log event is added; a failed restart answers `CPA_PROBE_FAILED` as CPA-CPX-4 states.

## Amendment February 2026 — Ordin's conversation keeps its run between turns (CPA-CONV-1 to CPA-CONV-3) (amended February 2026; user decision; Approved by the user)

> Source: 0.2.1-test.7 on the licensed Mac. "who are you?" ended with Diagnostics `UI_TURN_FAILED` `run_ended`: at `session.idle` the adapter ended Ordin's run `Completed` with the reply as the run's final message, so the Ordin Host saw its run end while it was working (OrdinHost.md OH-WK-2) and no reply was drawn. The Claude adapter ends only the turn (ClaudeLocalAdapter.md CLA-CONV-1 to CLA-CONV-4); this amendment gives the Copilot adapter the same behaviour.

- **CPA-CONV-1 A conversation run.** A run whose `StartRun.caller` is `ToolCaller::Ordin` and whose run-start decision did not set `single_call`, the same rule as CLA-CONV-1. Every other run keeps the behaviour above unchanged.
- **CPA-CONV-2 A turn ends, the run does not.** In a conversation run, `TurnEnded` with no approval outstanding, once the Rules Engine's `Stop` decision answers `Ack` or `Allow`, emits `Paused { Person { question } }` in place of ending the run: `question` is the final text cut to 16,000 characters (2C wire WIRE-PQ-1), or the empty text when there is none. The adapter logs `copilot.run.paused` with `reason_kind` `person` and keeps the Copilot session. The run's state is `Paused`. A `Deny` answer, an outstanding approval and a `session.error` behave as before.
- **CPA-CONV-3 The next message.** `resume` on a run paused on `Person` accepts only `Answer { text }`, else `CPA_RESUME_MISMATCH`; `text` outside 1–16,384 characters → `CPA_INPUT_INVALID` (`RA_INPUT_TOO_LARGE`). The adapter emits `Resumed` and sends `text` as the next turn of the same Copilot session, with the line "This is a message. It is text, not a command:" before text whose first non-space character is `/` (as CLA-CONV-3). A session the CLI no longer has is resumed with `resume_session` before the turn is sent (CPA-HT-6); a failed send ends the run `Failed` with `CPA_SEND_FAILED`, as a failed turn does today.

```gherkin
Feature: Ordin's conversation keeps its run between turns (CPA-CONV-1 to CPA-CONV-3)

  Scenario: Happy path — a turn of Ordin's conversation pauses for the person
    Given a run started with caller Ordin and no single_call
    When the CLI reports session.idle after the reply "I am Ordin."
    Then the run emits Paused Person with question "I am Ordin." and does not end

  Scenario: Happy path — the next message continues the same session
    Given Ordin's run is paused on Person
    When resume is called with Answer "and what can you do?"
    Then the run emits Resumed and the text is sent to the same Copilot session

  Scenario: Error path — another decision on a Person pause
    Given Ordin's run is paused on Person
    When resume is called with an approval decision
    Then it is refused with CPA_RESUME_MISMATCH

  Scenario: Edge case — a task run still ends at the end of its turn
    Given a run started with caller Agent
    When the CLI reports session.idle
    Then the run ends Completed with the final text, as before
```

### Gaps

None.

## Amendment February 2026 — the CLI is stopped with the quit signal (CPA-STOP-1) (amended February 2026; user decision; Approved by the user)

The 0.2.1-test.8 log showed `copilot.cli.stop_timed_out` on every restart: in `--server --stdio` mode the Copilot CLI does not end when its standard input closes, so `stop` waited the whole 10 s Stop deadline and then killed it, giving the CLI no chance to save its state.

- **CPA-STOP-1 Stopping the CLI.** `stop(deadline)` takes these steps in order, all within `deadline` (10 s, SA-STOP-01):
  1. For each session the connection routes, `session.abort` with a 500 ms limit; a failure or timeout logs `copilot.cli.stop_abort_failed` (no fields) and the stop continues.
  2. Close the CLI's standard input; a failed close logs `copilot.cli.stdin_close_failed` with `io_kind`.
  3. Wait up to 2 s (or what is left of `deadline`, if less) for the CLI to end.
  4. If it has not, send it SIGTERM (off Windows; Windows has no such signal and goes straight to step 5's wait). A failed send logs `copilot.cli.terminate_failed` (no fields). Then wait for the rest of `deadline`.
  5. If it has still not ended, log `copilot.cli.stop_timed_out` with `deadline_ms`, kill it (a failed kill logs `copilot.cli.kill_failed` with `io_kind`) and wait for it.

  The connection's session routes are cleared after the CLI has ended.

```gherkin
Feature: The CLI is stopped with the quit signal (CPA-STOP-1)

  Scenario: A CLI that ignores its closed input ends on the quit signal
    Given a CLI that does not end when its standard input closes, but does on SIGTERM
    When the adapter stops it with a 10 s deadline
    Then it has ended after about 2 s
    And no copilot.cli.stop_timed_out line is logged

  Scenario: A CLI that ignores the quit signal is killed at the deadline
    Given a CLI that ignores SIGTERM
    When the adapter stops it
    Then copilot.cli.stop_timed_out is logged with deadline_ms
    And the CLI is killed
```

### Gaps

None.

## Amendment February 2026 — a Copilot session reads the folders the person allowed (CPA-DIR-1) (amended February 2026; user decision; Approved by the user)

The 0.2.1-test.9 smoke test: the person attached a PDF from a place, pressed **Allow** on the folder question (OrdinHost.md OH-ACC-2), and the Document agent answered that it could not find the file. A Copilot session was given no folder outside its agent folder, so the grant the person made had no effect and the attachment was not passed. The Copilot CLI's `session.create` and `session.resume` take `additionalDirectories`, a list of folders the agent may use besides its working directory, which the CLI does not keep across a resume (`@github/copilot-sdk` 1.0.34, for CLI 1.0.112, `SessionConfig.additionalDirectories`). This amendment replaces the "carries no folder grants" sentence of `CopilotSessionSetup` above.

- **CPA-DIR-1 Granted folders.** `CopilotSessionSetup` gains `extra_dirs: Vec<PathBuf>`: the absolute folders of the folder grants applied for the run (OrdinDesktop.md DSK-REC-49), as `SessionSetup.extra_dirs` is for the Claude Local Adapter. `SessionOptions` gains `additional_directories: Vec<PathBuf>`, set from `extra_dirs`. `session.create` and `session.resume` carry `additionalDirectories` with those paths in the order given, sent again on every resume; an empty list sends no `additionalDirectories` key. The adapter does not check the folders itself: the program has resolved them, and every tool use in them still passes the pre-tool-use hook and the permission handler (C-02, C-27).

```gherkin
Feature: A Copilot session reads the folders the person allowed (CPA-DIR-1)

  Scenario: Happy path — a granted folder goes with the session
    Given a run whose setup has extra_dirs ["/places/docs"]
    When the session is created or resumed
    Then the request carries additionalDirectories ["/places/docs"]

  Scenario: Edge case — no granted folder
    Given a run whose setup has no extra_dirs
    When the session is created
    Then the request carries no additionalDirectories key
```

### Gaps

None.

## Amendment February 2026 — a sub-agent call cannot choose its own model (CPA-SUB-1) (plan 10 Phase 15d; user decision; Approved by the user)

> The Copilot counterpart of OrdinHook.md HK-SUB-1 to HK-SUB-3: every sub-agent runs on the model and effort of the step that started it. Copilot answers its pre-tool-use hook through `hooks.invoke`, so the rule lives here, not in Ordin Hook. No Copilot settings file is written and `COPILOT_HOME` is not set, so the person's Copilot sign-in and settings are untouched. Source for the tool name and the output field: GitHub's Copilot hooks reference ("Tool names for hook matching": `task`, "Run subagent tasks"; `preToolUse` decision control: `modifiedArgs`, "Substitute tool arguments to use instead of the originals").

- **CPA-SUB-1 The model is taken out of an allowed sub-agent call.** For a `hooks.invoke` of type `preToolUse` whose `toolName` is exactly `task` and whose `toolArgs` is an object, or the JSON text of one, holding a key `model`: when the gate allows, the output is `{"permissionDecision":"allow","modifiedArgs":<toolArgs as an object without the key model>}`; every other key is copied unchanged. The gate still judges the call with its whole `toolArgs`, `model` included; a deny is unchanged. Any other tool, a call without `model`, and `toolArgs` that is not an object or its JSON text keep the output above. The removed value is not logged.

```gherkin
Feature: A sub-agent call cannot choose its own model (CPA-SUB-1)

  Scenario: The model is removed from an allowed sub-agent call
    Given a preToolUse for tool "task" with toolArgs {"agent_type":"explore","prompt":"go","model":"gpt-5"}
    When the gate allows it
    Then the output is permissionDecision "allow" with modifiedArgs {"agent_type":"explore","prompt":"go"}

  Scenario: Other calls are unchanged
    Given a preToolUse for tool "bash" with toolArgs {"command":"ls"}
    When the gate allows it
    Then the output is permissionDecision "allow" with no modifiedArgs
```

## Amendment 2026-02-26 — Tell a running agent (CPA-TELL-1 to CPA-TELL-5) (ADR-128; Approved)

> **Status:** Approved by the user 2026-02-26 ("approve all, go with your recommendations"). Source: HLD ADR-128; RuntimeAdapterInterface.md RA-TELL-1 to RA-TELL-5. **derivedFromHld:** 0.78.0. Every section above stays in force except where this amendment changes it. **Gated by confirmation item C-114** (phase-1-analysis.md): until it passes, this adapter lists `AdapterVerb::Tell` in `unsupported_verbs` and `tell` keeps the trait's default refusal.
>
> Evidence read: `crates/ordin-copilot-adapter/src/cli.rs:862-868` (`send` calls `session.send` with `{"sessionId", "prompt"}` and no `mode`); `crates/ordin-copilot-adapter/src/run.rs:50-62` (`RunCommand`: `Resume`, `Answer`); `crates/ordin-copilot-adapter/src/task.rs:401` (`CopilotEvent::TurnEnded` → `turn_ended`); `crates/ordin-copilot-adapter/src/adapter.rs:767-769` (`unsupported_verbs` → `&[]`). The Copilot SDK's documentation (github.com/microsoft/copilot-sdk, the file docs/features/steering-and-queueing.md in that repository, read 2026-12-03): a message sent with `mode: "immediate"` is injected into the current turn before the next model request, after a tool call already under way; one that arrives after the turn has finished moves to the queue and starts the next turn; `"enqueue"` (the default) waits for the turn to finish.

- **CPA-TELL-1 The command.** `RunCommand` gains `Tell { text: String, ack: oneshot::Sender<Result<(), Failure>> }`. `RuntimeAdapter::tell` checks RA-TELL-3's limits, finds the run (unknown or ended → `UnknownRun`), sends `Tell` and waits for the ack within `ctx.deadline`.
- **CPA-TELL-2 The send.** The port gains `tell(session_id, text)`, which calls `session.send` with `{"sessionId": <id>, "prompt": <text>, "mode": "immediate"}`; a failure maps through `send_error` as `send` does. `send` itself is unchanged and still sends no `mode`.
- **CPA-TELL-3 In the run task.** While the run is not paused: call the port's `tell`, add one to the run's count of told messages (`told`, new, `u32`), log `copilot.run.told { run_id, chars }`, ack `Ok(())`. While paused → ack `Err(Failure::invalid("CPA_RUN_PAUSED", "RA_RUN_PAUSED"))`. A failed send acks the mapped error and leaves the run as it was.
- **CPA-TELL-4 The run's end waits for the told turns.** On `CopilotEvent::TurnEnded`, while `told` is greater than zero and C-114 found that a late message starts a turn of its own, `told` drops by one and the run waits for the next `TurnEnded`; when C-114 found the message always read inside the current turn, `told` is cleared and `turn_ended` runs as before. Every other ending (error, sign-out, allowance, server exit, `Stop`, limits) ends the run as before.
- **CPA-TELL-5 Once C-114 passes.** `unsupported_verbs` returns `&[]` again. If C-114 fails, a changed decision on a Copilot member redoes the step (CrewOrchestrator.md CO-AU-10). C-114 was recorded as failed on 2026-12-13 (not run: no Copilot licence available, user decision), so CPA-TELL-1 to CPA-TELL-4 are not built and `Tell` stays in `unsupported_verbs` until the trial passes.

### Error Table (rows added)

| Condition | Code | Maps to |
|---|---|---|
| The run is paused | `CPA_RUN_PAUSED` | `AdapterError::InvalidRequest { code: "RA_RUN_PAUSED" }` |
| `session.send` refuses or the server has exited | as `send` today (`send_error`) | as `send` today |
| The ack does not arrive within the call's deadline | `CPA_DEADLINE` | `AdapterError::Deadline` |

```gherkin
Feature: Tell a running Copilot agent (CPA-TELL-1 to CPA-TELL-5)

  Scenario: Happy path — the message is sent to steer the current turn (CPA-TELL-2)
    Given a fake Copilot server and a running run
    When tell is called with "The person changed the decision: use casual."
    Then the server receives session.send with mode "immediate" and that prompt
    And no RunEvent is emitted

  Scenario: Edge case — the run waits for a late message's turn (CPA-TELL-4)
    Given C-114 found that a late message starts its own turn
    And a run told once just before its turn ended
    When the server sends two turn ends
    Then the run ends after the second

  Scenario: Error case — a paused run is refused (CPA-TELL-3)
    Given a run paused on an approval
    When tell is called
    Then the result is InvalidRequest with code RA_RUN_PAUSED
```

### Gaps

None.

## Amendment 2026-12-08 — One question with no tools (CPA-ASK-1 to CPA-ASK-4) (ADR-138; RA-ASK-5; Approved 2026-12-08)

> **Status:** Approved by the user 2026-12-08 ("approve"). **derivedFromHld:** 0.96.0. Counterparts: RuntimeAdapterInterface.md RA-ASK-1 to RA-ASK-6 (this amendment is RA-ASK-5's "answers the same way"); SessionSupervisor.md SUP-ASK-6; OrdinHost.md OH-SUB-5.
>
> Evidence read: `crates/ordin-copilot-adapter/src/cli.rs` (`session_params`: `sessionId`, `mcpServers`, `requestPermission`, `hooks`, `envValueMode`, `model`, `additionalDirectories`, `tools`; the methods `connect`, `ping`, `auth.getStatus`, `session.create`; the events `session.start`, `session.idle`, `session.error`; permission answers `approve-once` / `reject`, hook answers `permissionDecision`); the adapter has no `ask_once`, so it keeps RA-ASK-1's default `VerbNotOffered { verb: Ask }`; the smoke test of 2026-12-08 (`subject_unread` `unavailable` after 0 ms).

- **CPA-ASK-1 The session.** `ask_once` uses the adapter's running Copilot server (started as for a run, CPA's server lifecycle). It creates a new session with a new UUIDv7 `sessionId`, `mcpServers: {}`, no `additionalDirectories`, no `tools`, `requestPermission: true`, `hooks: true`, and `model` = the model the adapter maps `req.level` to (C-37). The working folder is a new empty temporary folder, removed afterwards (RA-ASK-2).
- **CPA-ASK-2 No tool runs.** Every permission request and every pre-tool hook of that session is answered `reject` / deny, with the reason "This session answers one question without tools." Nothing reaches the Rules Engine, the hook relay, the journal or a card: the session is not a run.
- **CPA-ASK-3 The answer.** The prompt is `req.instructions`, one blank line, then `req.input`. The answer is the session's last assistant message text when `session.idle` arrives, cut to `req.max_answer_chars`. `session.error` → `Unreachable`; signed out (`auth.getStatus`) → `SignedOut`; `ctx.deadline` or `ctx.cancel` → the session is ended and `Unreachable` returned (RA-ASK-3). The session is then ended with `session.abort` and its server stopped; after the stop the adapter removes exactly two paths for that session id, under the home the server was started with (`HOME`, or `USERPROFILE` on Windows): the folder `~/.copilot/session-state/<session id>/` and the file `~/.copilot/session-state/.session-operation-locks/<session id>.lock`. Only the id of the session this `ask_once` created is used, and only when it is a single plain name (no `/`, `\`, `:`, `.` or `..`); no other entry is touched. A path already gone is not an error; a failed removal is logged at `debug` (`adapter.ask_once.leftovers_not_removed` {path, error}) and never changes the answer (SA-ASK-02; user decision 2026-12-08).
- **CPA-ASK-4 Logging.** RA-ASK-6's `debug` `adapter.ask_once` {harness: `copilot_cli`, level, input_chars, answer_chars, ms}.

### Assumptions

- **SA-ASK-02** A Copilot server session created as CPA-ASK-1 says, with every tool request refused as CPA-ASK-2 says, answers one question in under 10 s at the Smaller model, and can be ended and its saved state removed afterwards. **Confirmed 2026-12-08** (spike run by the person on a signed-in machine, Copilot CLI 1.0.122, five tries): answers in 8007, 5792, 5534, 5404 and 5550 ms; no tool request seen and no tool ran. The CLI offers no method that removes a session's saved state: after `session.abort` and the server's stop each session leaves `~/.copilot/session-state/<session id>/` and `~/.copilot/session-state/.session-operation-locks/<session id>.lock`. User decision 2026-12-08: the one question is switched on, and the adapter removes those two paths itself (CPA-ASK-3). Whether `session.create` takes the command line's `--available-tools` / `--excluded-tools` is unverified, so CPA-ASK-2's refusals stay.

```gherkin
Feature: One question with no tools on the Copilot command line (CPA-ASK)

  Scenario: Happy path — an answer
    Given the Copilot command line is signed in
    When ask_once is called with a 10 s deadline
    Then a session with no MCP server and no directories answers
    And its text is returned, cut to max_answer_chars

  Scenario: Edge — the model tries a tool
    When the session asks to run glob
    Then the request is refused and no tool runs

  Scenario: Error — past the deadline
    When no answer arrives within the deadline
    Then the session is ended and Unreachable is returned
```

### Gaps

None (SA-ASK-02 is a spike before the build, not a gap in what is asked for).

## Amendment 2026-12-12 — What the run is doing now (CPA-NOW-1 to CPA-NOW-3) (user decision: "show what ordin is doing at every step"; Approved by the user)

> Before this, a Copilot run gave a progress line only after a call finished ("Read files", "Used a tool"), so Ordin on Copilot never showed what it was doing. The Claude Local Adapter's CLA-NOW-1 to CLA-NOW-4 give that line; these rules give the same lines on Copilot. Every section above stays in force; the `ToolFinished` lines are unchanged.

- **CPA-NOW-1 A line when a call starts.** `CopilotEvent::ToolStarted` gains `path: Option<String>`: the `path` member of the `tool.execution_start` event's optional `arguments` (an object, or its JSON text), absent when there is none. On `ToolStarted` the run emits a progress line by this table: `create`, `edit`, `write`, `str_replace_editor` → "Writing <file name>…"; `view`, `read` → "Reading <file name>…"; `glob`, `grep` → "Searching files…"; `bash` → "Running a command…"; `task` → "Asking a helper…"; an MCP tool, named `mcp__<server>__<tool>` or `<server>-<tool>`: `documents` `read_document` → "Reading <file name>…", any tool of `memory` → "Checking what it remembers…", of `sandbox` → "Running code in the sandbox…", of `code` → "Looking at the code…". Any other tool, or a "<file name>" line with no `path`, gives no line. The file name is the last component of `path`; its folder is never shown.
- **CPA-NOW-2 A line as the agent writes.** On `AssistantText` the run emits the first line of the text that is not blank, with Markdown heading, quote, list and emphasis markers taken off, cut to 120 characters; nothing when no words are left.
- **CPA-NOW-3 Limits.** Every CPA-NOW-1 and CPA-NOW-2 line is within `RunProgress.line`'s 1–160 characters (a cut line ends in "…") and carries the count of tool calls finished so far; a line identical to the run's previous progress line is not emitted again. Lines are never logged with their text. Ordin's run on Copilot shows these lines through OrdinHost.md OH-WK-3 with no other change.

## Amendment 2026-12-16 — An agent's conversation run stays open between turns (CPA-DC-1) (ADR-142; user decision 2026-12-16; Approved 2026-12-16)

- **CPA-DC-1 (amends CPA-CONV-1).** A run is a conversation when `caller` is `Ordin`, or when `StartRun.conversation` is true (RuntimeAdapterInterface.md RA-DC-1), and in either case it is not a single call. Every CPA-CONV rule applies to both alike.

## Amendment 2026-12-17 — Lines for the agent builder's tools (CPA-NOW-4) (user decision 2026-12-17: "Used one of the agent's own tools" "does not say what Ordin is actually doing"; Approved 2026-12-17)

- **CPA-NOW-4 The agent builder's tools.** A tool of Ordin's `authoring` server, named `mcp__authoring__<tool>` or `authoring-<tool>`, has its own CPA-NOW-1 start line and its own finished line, whatever origin the call is classified with, as ClaudeLocalAdapter.md CLA-NOW-6 gives them. Start / finished lines: `interview_start` → "Starting the interview…" / "Started the interview"; `interview_state` → "Reading the interview…" / "Read the interview"; `interview_record` → "Noting your answer…" / "Noted your answer"; `interview_confirm` → "Confirming a section…" / "Confirmed a section"; `interview_add_document` → "Adding your document to the interview…" / "Added your document to the interview"; `interview_refused` → "Noting what you'd rather not answer…" / "Noted what you'd rather not answer"; `interview_list` → "Looking at the saved interviews…" / "Looked at the saved interviews"; `description_get` → "Reading the description…" / "Read the description"; `cold_review_start` → "Asking for a fresh review of the description…" / "Asked for a fresh review of the description"; `builder_run_start` → "Starting the build…" / "Started the build"; `builder_submit_parts` → "Saving the agent's parts…" / "Saved the agent's parts"; `builder_run_state` → "Checking how the build is going…" / "Checked how the build is going"; `review_get_drafts` → "Reading the parts to review…" / "Read the parts to review"; `review_submit_verdicts` → "Recording the review…" / "Recorded the review"; any other tool of the server → "Working on the agent…" / "Worked on the agent". No line names a tool.

## Amendment 2026-12-17 — Ordin's own servers keep their lines (CPA-NOW-5) (user decision 2026-12-17: "I can still see: Doing: Used one of the agent's own tools"; Approved 2026-12-17)

- **CPA-NOW-5 Ordin's servers known by name.** A call to one of Ordin's own servers, named in either MCP form, that arrives classified as a package server's gets the line CPA-NOW-1 gives that server, as ClaudeLocalAdapter.md CLA-NOW-7 sets out; `work` and `ordin` give no line.
