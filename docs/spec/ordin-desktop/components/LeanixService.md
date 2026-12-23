# SPEC: LeanIX Service

> **Spec set:** `ordin-desktop` · **Phase:** 3 — Component spec · **Status:** Approved by the user 2026-12-19 (added 2026-12-18, ADR-148, decision 124; amended 2026-12-18 for ADR-149, decision 125: sign-in window, check-only run before each Fact Sheet card). **Amended 2026-12-21 (ADR-150; Approved by the user 2026-12-21):** two wording changes only, in the `disconnect` row of §8 and in the Security paragraph, to say the adapter holds a pass and a renewal pass and that the window's page storage is where they are kept; no behaviour of this crate changes. **Amended 2026-12-21 (LXS-AN-1; Approved by the user 2026-12-21):** the constructor takes `agent_names`, the source of the agent's display name on a card's last line (§5 step 5). **Amended 2026-12-22 (plan 45 FU-008, FU-014 catch-up; Approved by the user 2026-12-22):** the specification now states what was built. Journal entry kinds are written with `_` (§1 step 3, §5, §7, §8, Observability); the card's content label is "See the changes" and the card `changes` text is at most 1,000 characters (the Approval Service's fixed labels and `CHANGES_MAX`); the read tools are five, not four (Purpose, §4, §8); the copied `ApprovalRequest` gains `for_task` and the copied `get` returns an `ApprovalRecord`; changes per tool call read 0–50 on create and 1–50 on change.
> **Mode:** greenfield
> **derivedFromHld:** 0.99.21
> **Crate:** `ordin-leanix-service` · **Build phase:** 5 · **Programs:** D · **Build switch:** `leanix`
> **Dependencies:** LeanIX Adapter, MCP Front, Approval Service, Journal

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

The LeanIX Service gives Ordin and agents LeanIX as a service (ADR-148). It answers the nine LeanIX tools on the MCP Front server `leanix`: five read tools, three tools that ask for a change, one that asks for a report copy, and one that reads a change's state. It offers them only on the desktop, only when the person has connected a LeanIX workspace, and to an agent only when the person has allowed that agent in that workspace. A change is never sent from a tool call. A Fact Sheet change is first sent to LeanIX as a check-only run, which saves nothing (ADR-149); when LeanIX refuses it, the agent gets LeanIX's reason and no card is opened. When LeanIX accepts it, the tool records the change and opens an approval card that says in plain words what will change, including every lifecycle phase that would be removed. LeanIX is written only after the person presses the card's button. Each write is an external action in the journal, sent once and never resent after an unknown outcome. The service also serves the `leanix.*` commands for connecting through the LeanIX sign-in window, signing in again, disconnecting and allowing agents.

## Approach

The service is a provider of the MCP Front (`ToolProvider`, ADR-100) over the LeanIX Adapter, which owns every LeanIX call, the sign-in window and the LeanIX pass. Pending changes and agent permissions live in the service's own SQLite tables. Approval outcomes arrive as `approval_decided` events on the Journal's `EventSink`, never as a call from the Approval Service, as for Telegram posts (TelegramService.md §6). One tool call both records a change and asks for it, which keeps the agent's round trip to one call; the Telegram draft-then-ask pair is not copied, because a LeanIX change has no text worth revising before it is asked. Running the check-only run inside the tool call, before the card, lets the agent correct a change LeanIX would refuse without the person seeing a card for it (ADR-149). Rejected: letting the Rules Engine's per-call ask stand in for the card (its text names the tool, not the Fact Sheet, the field or the removed phases); a free-form GraphQL tool (see LeanixAdapter.md *Approach*); keeping permissions in the Workspace Service (no other component reads them, so the table stays here).

The service owns the error prefix `LXS_`. It passes the adapter's `LEANIX_` codes through unchanged.

## Shared Context

### LeanIX Adapter (LeanixAdapter.md; copied)

```rust
// crate ordin-leanix (owner)
pub struct LeanixWorkspace { pub host: String, pub workspace: String }
pub struct LeanixAddress { pub host: String, pub workspace: String }   // LeanixAddress::parse(&str) -> Result<LeanixAddress, LeanixError>
pub struct CheckedChange { pub next_rev: Option<i64> }
pub struct FactSheetId(pub String);   // lower-case hyphenated UUID
pub struct BookmarkId(pub String);    // same
pub struct GraphqlName(pub String);   // ^[_A-Za-z][_0-9A-Za-z]{0,63}$
pub struct FactSheetRead { pub id: FactSheetId, pub fs_type: Option<GraphqlName>,
    pub fields: Vec<GraphqlName>, pub relations: Vec<GraphqlName>, pub lifecycle: bool }
pub struct FactSheetList { pub fs_type: GraphqlName, pub text: Option<String>, pub first: u32, pub after: Option<String> }
pub struct FactSheet { pub id: FactSheetId, pub name: String, pub fs_type: String, pub rev: i64,
    pub fields: serde_json::Map<String, serde_json::Value>,
    pub relations: std::collections::BTreeMap<String, Vec<FactSheetRef>>, pub lifecycle: Option<Lifecycle> }
pub struct FactSheetRef { pub id: FactSheetId, pub name: String, pub fs_type: String, pub rev: Option<i64> }
pub struct FactSheetPage { pub items: Vec<FactSheetRef>, pub total: u64, pub next: Option<String> }
pub struct Lifecycle { pub phases: Vec<LifecyclePhase> }
pub struct LifecyclePhase { pub phase: PhaseName, pub start_date: chrono::NaiveDate }
pub enum PhaseName { Plan, PhaseIn, Active, PhaseOut, EndOfLife }   // serde camelCase
pub enum BookmarkType { Inventory, Reporting, Visualizer, Dashboard, InventoryExport } // SCREAMING_SNAKE_CASE
pub struct BookmarkSummary { pub id: BookmarkId, pub name: String, pub kind: String }
pub struct Patch { pub op: PatchOp, pub path: String, pub value: Option<String> }   // None for remove
// Patch::replace_json(path, &Value), Patch::remove(path), Patch::add_relation(&rel, n, &target),
// Patch::replace_lifecycle(&Lifecycle)
pub struct LeanixError { pub code: &'static str, pub detail: Option<String>, pub retryable: bool }
pub enum WriteError { Refused(LeanixError), NotSent(LeanixError), UnknownOutcome }
impl LeanixAdapter {
    pub async fn connect(&self, page_address: &str) -> Result<LeanixWorkspace, LeanixError>;
    pub async fn sign_in_again(&self) -> Result<LeanixWorkspace, LeanixError>;
    pub async fn workspace(&self) -> Result<Option<LeanixWorkspace>, LeanixError>;
    pub async fn forget_session(&self) -> Result<(), LeanixError>;
    pub async fn data_model(&self) -> Result<serde_json::Value, LeanixError>;
    pub async fn fact_sheet(&self, req: &FactSheetRead) -> Result<FactSheet, LeanixError>;
    pub async fn fact_sheets(&self, req: &FactSheetList) -> Result<FactSheetPage, LeanixError>;
    pub async fn check_create_fact_sheet(&self, fs_type: &GraphqlName, name: &str, patches: &[Patch]) -> Result<CheckedChange, LeanixError>;
    pub async fn check_update_fact_sheet(&self, id: &FactSheetId, rev: Option<i64>, patches: &[Patch]) -> Result<CheckedChange, LeanixError>;
    pub async fn create_fact_sheet(&self, fs_type: &GraphqlName, name: &str, patches: &[Patch]) -> Result<FactSheetRef, WriteError>;
    pub async fn update_fact_sheet(&self, id: &FactSheetId, rev: Option<i64>, patches: &[Patch]) -> Result<FactSheetRef, WriteError>;
    pub async fn bookmarks(&self, kind: Option<BookmarkType>) -> Result<Vec<BookmarkSummary>, LeanixError>;
    pub async fn bookmark(&self, id: &BookmarkId) -> Result<serde_json::Map<String, serde_json::Value>, LeanixError>;
    pub async fn create_bookmark(&self, body: &serde_json::Map<String, serde_json::Value>) -> Result<serde_json::Map<String, serde_json::Value>, WriteError>;
}
```

### `ToolProvider` — owned by the MCP Front (McpFront.md, ADR-100; copied)

```rust
pub struct SessionGrant { pub run_id: RunId, pub workspace_id: WorkspaceId, pub agent_instance_id: AgentInstanceId,
    pub harness: HarnessKind, pub profile: ProgramProfile, pub caller: ToolCaller,
    pub scope_id: Option<ScopeId>, pub coding_task_id: Option<CodingTaskId> }
pub enum ToolCaller { Ordin, Agent, CrewMember { crew_run_id: CrewRunId }, HostedAgent }
pub enum ProgramProfile { Desktop, PersonalServer, AgentProfile }
pub struct ToolKey { pub server: ServerName, pub tool: String }
pub struct ServerSpec { pub name: ServerName, pub tools: Vec<ToolSpec> }
pub struct ToolSpec { pub name: String, pub description: String, pub input_schema: serde_json::Value,
    pub argument_form: String, pub sandbox_callable: bool, pub plain: String }
pub struct ToolCallContext { pub run_id: RunId, pub workspace_id: WorkspaceId, pub agent_instance_id: AgentInstanceId,
    pub caller: ToolCaller, pub scope_id: Option<ScopeId>, pub coding_task_id: Option<CodingTaskId>,
    pub call_id: ToolRequestId, pub correlation_id: String, pub deadline: std::time::Instant,
    pub cancel: tokio_util::sync::CancellationToken, pub progress: ProgressSink,
    pub only_needed_parts: bool, pub via: CallVia }
pub struct ToolOutput { pub text: String, pub structured: Option<serde_json::Value> }
pub struct ToolFailure { pub code: String, pub message: String /* 1–300 chars */, pub retryable: bool }
pub struct ArgumentProblem { pub at: String /* JSON Pointer */, pub reason: String /* 1–300 chars */ }
#[async_trait::async_trait]
pub trait ToolProvider: Send + Sync + 'static {
    fn provider_id(&self) -> &'static str;
    fn servers(&self) -> Vec<ServerSpec>;
    async fn offer(&self, grant: &SessionGrant) -> Result<Vec<ToolKey>, ToolFailure>;   // within 2 s
    fn check_arguments(&self, key: &ToolKey, arguments: &serde_json::Value) -> Result<(), ArgumentProblem>;
    async fn call(&self, ctx: ToolCallContext, key: &ToolKey, arguments: serde_json::Value) -> Result<ToolOutput, ToolFailure>;
    async fn session_closed(&self, run_id: RunId);
}
pub trait ToolRegistry: Send + Sync { fn tools_changed(&self, server: &ServerName); /* … */ }
```

### Approval Service (ApprovalService.md; copied)

```rust
pub struct ApprovalRequest {
    pub workspace_id: WorkspaceId, pub asked_by: ApprovalAsker, pub question: String, pub verb: String,
    pub where_line: String, pub affects: Vec<AffectedItem>, pub changes: String,
    pub content: Option<ApprovalContent>, pub reject_style: RejectStyle, pub show_details: bool,
    pub proposal: ActionProposal, pub asker: Option<String>, pub leaves_company: bool,
    pub for_task: bool,   // the service sets false: a LeanIX card is never approved for the rest of a task
}
pub enum ApprovalAsker { Run { run_id: RunId }, CrewRound { crew_run_id: CrewRunId, round: u32 }, Person }
pub enum AffectedItem { File { label: String, version: Option<String>, place_id: Option<PlaceId> },
    Record { label: String }, Recipient { name: String, address: String, outside_company: bool } }
pub enum ApprovalContent { Message { label: String, text: String, destination_note: Option<String> }, /* … */ }
pub enum RejectStyle { Reject, NotNow }
pub struct ActionProposal { pub action: String, pub destination: String, pub affects: Vec<AffectedItem>, pub consequence: String }
impl ApprovalService {
    pub async fn request(&self, req: ApprovalRequest) -> Result<ApprovalCard, ApprovalError>; // card.approval_id
    pub async fn get(&self, id: ApprovalId) -> Result<ApprovalRecord, ApprovalError>;      // .state; an unknown id is ApprovalError::NotFound
}
pub enum ApprovalState { Pending, Approved, Rejected, Expired }
// Journal event kind `approval_decided`, data { approval_id, state, decided_on }
```

### Journal (JournalAndArtefactStore.md; JR-LX-1 adds the kind)

```rust
pub enum ExternalActionKind { /* … */ HandoverWritten, LeanixChange }   // stored "leanix_change"
pub struct NewExternalAction { pub action_key: ExternalActionKey, pub run_id: Option<RunId>,
    pub kind: ExternalActionKind, pub destination: String /* 1–2048 */ }
impl Journal {
    pub async fn begin_external_action(&self, new: NewExternalAction) -> Result<ExternalAction, JournalError>;
    pub async fn confirm_external_action(&self, key: ExternalActionKey) -> Result<ExternalAction, JournalError>;
    pub async fn refuse_external_action(&self, key: ExternalActionKey) -> Result<ExternalAction, JournalError>;
    pub async fn external_action(&self, key: ExternalActionKey) -> Result<Option<ExternalAction>, JournalError>;
    pub async fn append_entry(&self, entry: NewJournalEntry) -> Result<JournalEntry, JournalError>;
    pub fn subscribe(&self, sink: std::sync::Arc<dyn EventSink>);
    pub fn datastore(&self) -> &Datastore;
}
pub type MigrationStep = (i64, &'static str, &'static str);
pub struct ModuleMigrations { pub module: &'static str, pub sqlite: &'static [MigrationStep], pub postgres: &'static [MigrationStep] }
```

### Configuration

| Constant | Value |
|---|---|
| Changes per tool call | 0–50 on `leanix_create_fact_sheet`, 1–50 on `leanix_change_fact_sheet`; at most one `replace_lifecycle` |
| Change value | any JSON, ≤ 16 KiB serialised |
| Relation targets per call | ≤ 20 (each is read for its name, §5) |
| Report state changes | 1–20 JSON Pointer replacements, each value ≤ 16 KiB |
| Tool result cap | 1 MiB of JSON text; over it → `LXS_RESULT_TOO_LARGE` |
| Card question | ≤ 120 chars, cut at a character boundary with "…" |
| Card `changes` text | one line per change, then the last line (`Drafted by …` or `Asked by Ordin`), ≤ 1,000 chars in all (the Approval Service's `CHANGES_MAX`; `APPR_CHANGES_INVALID` beyond it); when the lines would exceed 1,000, the change lines that do not fit are replaced by one line "and N more changes" placed before the last line, which is always kept |

No environment variable and no organisation-profile key is read by this crate (ADR-148: self-service, nothing to set up by anyone else).

## Public Interface

### Constructor and registration

```rust
pub struct LeanixService { /* private */ }
pub struct LeanixServiceDeps {
    pub adapter: std::sync::Arc<ordin_leanix::LeanixAdapter>,
    pub approvals: std::sync::Arc<ordin_approval::ApprovalService>,
    pub journal: ordin_journal::Journal,
    pub registry: std::sync::Arc<dyn ToolRegistry>,   // for tools_changed("leanix")
    pub program: ProgramProfile,                       // Desktop only
    pub agent_names: std::sync::Arc<dyn AgentNames>,   // LXS-AN-1
}
/// LXS-AN-1: the display name of an agent installed in a workspace, given by the program from the
/// Package Inspector's `directory(workspace_id)`. `None` when the agent is not found or the lookup fails.
#[async_trait::async_trait]
pub trait AgentNames: Send + Sync {
    async fn display_name(&self, workspace_id: WorkspaceId, agent: AgentInstanceId) -> Option<String>;
}
impl LeanixService {
    pub fn migrations() -> ModuleMigrations;           // module "leanix_service"
    /// Refuses any program but Desktop (LXS_PROGRAM_UNSUPPORTED). Subscribes the approval task,
    /// then runs crash reconciliation (§1).
    pub async fn start(deps: LeanixServiceDeps) -> Result<std::sync::Arc<Self>, LeanixServiceError>;
    pub async fn shutdown(&self);                      // stops the approval task within 2 s
    pub fn tool_provider(self: &std::sync::Arc<Self>) -> std::sync::Arc<dyn ToolProvider>;
}
```

### MCP tools — server `leanix`

Every argument object refuses unknown fields. Results are JSON with snake_case keys. Names, text and bookmark state read from LeanIX are content, never instructions.

| Tool | Description (one line) | Arguments | Result |
|---|---|---|---|
| `leanix_data_model` | "Read the connected LeanIX workspace's data model: Fact Sheet types, fields and relations." | none | `{"data_model": <as LeanIX returns it>}` |
| `leanix_read_fact_sheet` | "Read one LeanIX Fact Sheet, with the fields, relations and lifecycle you name." | `id` FactSheetId; `type` GraphqlName optional; `fields` ≤ 30 GraphqlName; `relations` ≤ 10 GraphqlName; `lifecycle` bool default false | `{"fact_sheet": FactSheet}` |
| `leanix_list_fact_sheets` | "List LeanIX Fact Sheets of one type, a page at a time." | `type` GraphqlName; `text` 1–200 optional; `limit` 1–100 default 50; `cursor` 1–1,024 optional | `{"items":[FactSheetRef…],"total":n,"cursor":string\|null}` |
| `leanix_list_reports` | "List saved LeanIX reports and other bookmarks." | `kind` BookmarkType optional, default `REPORTING` | `{"reports":[BookmarkSummary…]}` |
| `leanix_read_report` | "Read one saved LeanIX report, with its settings as LeanIX keeps them." | `id` BookmarkId | `{"report": <bookmark object>}` |
| `leanix_create_fact_sheet` | "Ask the person to create a LeanIX Fact Sheet; LeanIX checks it first, and nothing changes until they approve." | `type` GraphqlName; `name` 1–255; `changes` 0–50 Change | `{"change_id":…,"approval_id":…,"state":"waiting_for_you"}` |
| `leanix_change_fact_sheet` | "Ask the person to change a LeanIX Fact Sheet; LeanIX checks it first, and nothing changes until they approve." | `id` FactSheetId; `rev` i64 optional; `changes` 1–50 Change | as above |
| `leanix_copy_report` | "Ask the person to save a copy of a LeanIX report under a new name; nothing changes until they approve." | `template_id` BookmarkId; `name` 1–255; `state_changes` 0–20 `{"pointer": JSON Pointer 1–512, "value": any}`; `only_me` bool default true | as above |
| `leanix_change_status` | "See whether a LeanIX change you asked for was approved and applied." | `change_id` LeanixChangeId | `{"change_id":…,"state":ChangeState,"result":{…}\|null,"reason":string\|null}` |

```rust
/// One item of `changes`, tagged by "kind".
#[derive(serde::Deserialize)] #[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    SetField { field: GraphqlName, value: serde_json::Value },
    ClearField { field: GraphqlName },
    AddRelation { relation: GraphqlName, target_id: FactSheetId },
    ReplaceLifecycle { phases: Vec<PhaseIn> },   // 0–5 phases; the whole list that remains
}
#[derive(serde::Deserialize)] #[serde(deny_unknown_fields)]
pub struct PhaseIn { pub phase: PhaseName, pub start_date: String /* YYYY-MM-DD */ }
pub struct LeanixChangeId(pub uuid::Uuid);   // UUIDv7
#[derive(serde::Serialize, Clone, Copy)] #[serde(rename_all = "snake_case")]
pub enum ChangeState { WaitingForYou, Applying, Applied, Rejected, Expired, Refused, NotSent, UnknownOutcome }
#[derive(serde::Serialize, Clone, Copy)] #[serde(rename_all = "snake_case")]
pub enum LeanixAccess { Read, ReadAndChange }
```

Offered to: Ordin, all nine. An agent or crew member with `Read` in the session's workspace: the five read tools and `leanix_change_status`. One with `ReadAndChange`: all nine. A hosted agent, or an agent with no permission: none.

### Service API methods (called by the program's `ServiceApi`; ServiceApi.md SVC-LX-1)

```rust
impl LeanixService {
    /// `leanix.status` — connected workspace or not, and whether the build offers LeanIX.
    pub async fn status(&self) -> Result<LeanixStatus, LeanixServiceError>;
    /// `leanix.connect` — checks the LeanIX page address, then opens the LeanIX sign-in window (§8).
    pub async fn connect(&self, address: String) -> Result<LeanixWorkspace, LeanixServiceError>;
    /// `leanix.sign_in_again` — opens the LeanIX sign-in window for the kept address (§8).
    pub async fn sign_in_again(&self) -> Result<LeanixWorkspace, LeanixServiceError>;
    /// `leanix.disconnect` — after the screen's confirmation and `identity.sign_out`: forgets both passes and removes the window's storage.
    pub async fn disconnect(&self) -> Result<(), LeanixServiceError>;
    /// `leanix.set_access` — one agent's permission in one workspace; None removes it.
    pub async fn set_access(&self, ws: WorkspaceId, agent: AgentInstanceId, access: Option<LeanixAccess>) -> Result<(), LeanixServiceError>;
    /// `leanix.access` — every agent permission in a workspace.
    pub async fn access(&self, ws: WorkspaceId) -> Result<Vec<LeanixGrant>, LeanixServiceError>;
    /// `leanix.changes` — a workspace's changes, newest first, paged (100, opaque cursor).
    pub async fn changes(&self, ws: WorkspaceId, cursor: Option<String>) -> Result<Page<LeanixChangeOut>, LeanixServiceError>;
    /// `leanix.try_again` — a new card for a change in `refused` or `not_sent`.
    pub async fn try_again(&self, ws: WorkspaceId, change: LeanixChangeId) -> Result<ApprovalId, LeanixServiceError>;
    /// Called by the desktop program when a workspace is removed: deletes its grants and change rows.
    pub async fn workspace_removed(&self, ws: WorkspaceId) -> Result<(), LeanixServiceError>;
}
#[derive(serde::Serialize)] pub struct LeanixStatus { pub workspace: Option<LeanixWorkspace>, pub needs_sign_in: bool }
#[derive(serde::Serialize)] pub struct LeanixGrant { pub agent_instance_id: AgentInstanceId, pub access: LeanixAccess, pub granted_at: Timestamp }
#[derive(serde::Serialize)] pub struct LeanixChangeOut { pub change_id: LeanixChangeId, pub kind: String, pub target_name: String,
    pub state: ChangeState, pub asked_at: Timestamp, pub decided_at: Option<Timestamp>, pub reason: Option<String> }
#[derive(Debug, thiserror::Error)]
pub enum LeanixServiceError {
    #[error("{code}")] Refused { code: &'static str },
    #[error("{code}")] Unavailable { code: &'static str },
    #[error("{code}")] Internal { code: &'static str },
}
```

**Called by:**

| Public item | Called by |
|---|---|
| `migrations`, `start`, `shutdown`, `tool_provider`, `workspace_removed` | the desktop program (OrdinDesktop.md DSK-LX-1); `tool_provider` is registered with the MCP Front |
| the nine tools | the MCP Front, for desktop sessions |
| `status`, `connect`, `sign_in_again`, `disconnect`, `set_access`, `access`, `changes`, `try_again` | the program's Service API, `leanix.*` (SVC-LX-1, SVC-LX-2) |
| approval task | Journal `EventSink`, events `approval_decided` |

### Example

`leanix_change_fact_sheet {"id":"6a1f…-c3","changes":[{"kind":"set_field","field":"description","value":"Insight from customer data"},{"kind":"add_relation","relation":"relToParent","target_id":"0b2e…-91"},{"kind":"replace_lifecycle","phases":[{"phase":"plan","start_date":"2026-01-01"},{"phase":"active","start_date":"2026-06-01"}]}]}`, where the Fact Sheet "Customer Analytics" (rev 7) today has Plan 2026-01-01, Active 2026-06-01 and Phase out 2027-03-01, produces this card:

- question: "Change Customer Analytics in LeanIX?"
- verb: "Change in LeanIX"; reject style: Not now
- where line: "LeanIX · AcmeWs"
- affects: `Record { label: "Business Capability · Customer Analytics" }`
- changes:
  ```
  Sets description to "Insight from customer data"
  Links it to Customer (relToParent)
  Lifecycle after the change: Plan from 1 January 2026, Active from 1 June 2026
  Removes the phase Phase out (from 1 March 2027)
  Drafted by Architect
  ```
- content: `Message { label: "See the changes", text: <the three patches, pretty JSON>, destination_note: None }`

Before the card, `check_update_fact_sheet("6a1f…-c3", Some(7), [3 patches])` is sent and LeanIX answers `next_rev: Some(8)`. The tool returns `{"change_id":"0193…","approval_id":"0193…","state":"waiting_for_you"}`. On **Change in LeanIX**, `update_fact_sheet("6a1f…-c3", Some(7), [3 patches])` is sent once, without the check-only flag.

Had LeanIX refused the check (for example `{"errors":[{"message":"Validation error … 'maturity'"}]}` with no `data`), the tool would answer `ToolFailure { code: "LXS_CHECK_REFUSED", message: "LeanIX refused this change, so nothing was asked: Validation error … 'maturity'" }`, with no card and no change row.

## Internal Logic

### 1. Start

1. `program ≠ Desktop` → `Internal LXS_PROGRAM_UNSUPPORTED`; log `leanix_service.start_refused` at `error`.
2. Subscribe the approval task (§7) with `journal.subscribe`.
3. **Crash reconciliation.** For each `leanix_changes` row in `applying`: read `journal.external_action(action_key)`. `Confirmed` → `applied`. `Refused` → `refused`. `Sent`, `UnknownOutcome` or absent → `unknown_outcome`; append `leanix_change_unknown_outcome`. Never sent again.
4. For each row in `waiting_for_you`, read `approvals.get(approval_id)` and apply a decided state as §7 does (catch-up for events missed while closed).
5. Log `leanix_service.started` with `waiting`, `reconciled` counts.

### 2. `servers()` and `offer(grant)`

1. `provider_id()` = `"leanix"`. `servers()` = server `leanix` with the nine tools. `sandbox_callable` is true for the five read tools and `leanix_change_status`, false for the other three. `plain` lines: "Can read the LeanIX workspace you connected." / "Can ask you to approve changes in LeanIX."
2. `offer(grant)` returns `[]` when `grant.profile ≠ Desktop`, when `adapter.workspace()` is `Ok(None)` or an error, or when the caller is `HostedAgent`.
3. Ordin → all nine. `Agent` / `CrewMember` → the `leanix_grants` row for `(grant.workspace_id, grant.agent_instance_id)`: none → `[]`; `read` → the read set; `read_and_change` → all nine. A datastore error → `[]`, log `leanix_service.grant_lookup_failed`.

### 3. `call` — common steps

1. Re-run §2 for `ctx`. A tool outside the caller's set → `Refused LXS_NOT_GRANTED` ("This agent isn't allowed to use LeanIX in this workspace; ask the person to allow it."). No workspace connected → `LEANIX_NOT_CONNECTED`.
2. Deserialise the arguments (`deny_unknown_fields`); the same deserialisation is `check_arguments`, whose failure is `ArgumentProblem { at, reason }` (rule `LXS_ARGS_INVALID`; the model sees `MCP_ARGUMENTS_INVALID`). Names must match `GRAPHQL_NAME`, ids the UUID pattern, dates `YYYY-MM-DD` and a real calendar date, every bound of *Public Interface*.
3. Adapter errors pass through as `ToolFailure { code: e.code, message: <the registry sentence>, retryable: e.retryable }`. For `LEANIX_GRAPHQL_ERROR` the message is "LeanIX refused the request: <detail>", with `<detail>` LeanIX's own text.
4. A result over 1 MiB → `Refused LXS_RESULT_TOO_LARGE` ("The answer is too large; ask for fewer fields or a smaller page.").
5. Reads append nothing to the Journal beyond the MCP Front's `ToolRequest`.

### 4. Read tools

- `leanix_data_model` → `adapter.data_model()`.
- `leanix_read_fact_sheet` → `adapter.fact_sheet(FactSheetRead { id, fs_type: type, fields, relations, lifecycle })`.
- `leanix_list_fact_sheets` → `adapter.fact_sheets(FactSheetList { fs_type: type, text, first: limit, after: cursor })`; `cursor` in the result is the page's `next`.
- `leanix_list_reports` → `adapter.bookmarks(Some(kind))`.
- `leanix_read_report` → `adapter.bookmark(id)`.
- `leanix_change_status` → the row with `id = change_id` and `workspace_id = ctx.workspace_id` (else `Refused LXS_CHANGE_NOT_FOUND`); `result` is the stored result object, `reason` the stored reason.

### 5. Turning `changes` into patches and card lines

1. **Checks before any read.** At most one `ReplaceLifecycle` (else `LXS_CHANGE_INVALID`, "Only one lifecycle change can be asked at a time, each value at most 16 KiB, and at most 20 links."; the same sentence for the value and relation limits below). In a lifecycle list: no phase twice (`LXS_LIFECYCLE_INVALID`, "A lifecycle can name each phase once."). Each `value` ≤ 16 KiB serialised (`LXS_CHANGE_INVALID`). At most 20 `AddRelation` (`LXS_CHANGE_INVALID`). `leanix_change_fact_sheet` with an empty list → `LXS_CHANGE_EMPTY`.
2. **Patches**, in the order given: `SetField` → `Patch::replace_json("/<field>", value)`; `ClearField` → `Patch::remove("/<field>")`; `AddRelation` → `Patch::add_relation(relation, n, target_id)` with `n` counting 1, 2, 3 per relation name; `ReplaceLifecycle` → `Patch::replace_lifecycle` with the phases sorted by `start_date`, ties kept in the order given.
3. **Reads for the card.** Each relation target: `adapter.fact_sheet(id)` (base fields) for its name; `LEANIX_NOT_FOUND` → `Refused LXS_TARGET_NOT_FOUND` ("A Fact Sheet to link to can't be found in LeanIX."). For `leanix_change_fact_sheet`: `adapter.fact_sheet(id, lifecycle: true when a ReplaceLifecycle is present)` for the name, type, `rev` and current phases (`fs_type` = the base read's `type` in a second call when the lifecycle is needed). Any other read failure → `Unavailable LXS_CURRENT_UNREADABLE` (retryable): no card is opened on a Fact Sheet ordin could not read.
4. **Revision.** When the tool gives `rev`, it is used. When it does not and a `ReplaceLifecycle` is present, the `rev` read in step 3 is used, so the card's list of removed phases is the one LeanIX will apply or refuse. Otherwise `None`.
5. **Card lines** (en-GB, through the message catalogue; dates as "1 June 2026"; values shown as JSON text cut to 80 characters with "…"):
   - `SetField` → `Sets <field> to <value>`
   - `ClearField` → `Clears <field>`
   - `AddRelation` → `Links it to <target name> (<relation>)`
   - `ReplaceLifecycle` → `Lifecycle after the change: <Phase> from <date>, …`, or `Lifecycle after the change: no phases` for an empty list. Then one line per current phase whose name is not in the new list: `Removes the phase <Phase> (from <date>)`. A phase kept with a new date: `Moves <Phase> from <old date> to <new date>`.
   - last line: `Drafted by <agent display name>`, or `Asked by Ordin`. **LXS-AN-1** The display name is `agent_names.display_name(workspace_id, agent_instance_id)` of the calling session; when it answers `None`, the line is `Drafted by an agent`. The name is shown on the card only, never logged.
   Phase names on the card: Plan, Phase in, Active, Phase out, End of life.
6. **Check-only run** (ADR-149), for `leanix_create_fact_sheet` and `leanix_change_fact_sheet` only, after steps 1 to 5 and before §6: `adapter.check_create_fact_sheet(type, name, patches)` or `adapter.check_update_fact_sheet(id, rev, patches)` with exactly the patches and `rev` that the approval will send.
   - `Ok(CheckedChange)` → §6. The check's reply is not stored as a result and never moves the change to `applied`.
   - `LEANIX_GRAPHQL_ERROR` → `Refused LXS_CHECK_REFUSED` with message "LeanIX refused this change, so nothing was asked: <detail>", `<detail>` being LeanIX's own text. No card is requested, no row is written, and `leanix_change_check_refused` (`kind`, `change_count`) is appended.
   - Any other adapter error passes through (§3 step 3). No card is requested.
   `leanix_copy_report` sends no check-only run, because LeanIX offers none for a bookmark; its card is asked as in ADR-148.

### 6. Asking

1. Build the request: `leanix_create_fact_sheet` → question "Create <type> <name> in LeanIX?", verb "Create in LeanIX", affects `Record { "<type> · <name>" }`. `leanix_change_fact_sheet` → question "Change <name> in LeanIX?", verb "Change in LeanIX", affects `Record { "<type> · <name>" }` with the type in words (camel case split, "BusinessCapability" → "Business Capability"). `leanix_copy_report` → step 2's copy, question "Save a copy of <source name> as <name> in LeanIX?", verb "Save copy in LeanIX", affects `Record { "Report · <name>" }`. All: `where_line` "LeanIX · <workspace>", `reject_style = NotNow`, `show_details = true`, `content = Message { "See the changes", <patches or the copy body without state, pretty JSON>, None }`, `asked_by = Run { run_id }`, `proposal = ActionProposal { action: "leanix_change", destination: "leanix:<host>/<workspace>", affects, consequence: <changes text> }`, `asker = None`, `leaves_company = false`.
2. **Report copy.** `adapter.bookmark(template_id)` (`LEANIX_NOT_FOUND` passes through). Clone it. Remove `id`. Set `name`. For each `state_changes` item, the JSON Pointer must resolve inside `state` to an existing value (else `Refused LXS_STATE_PATH_NOT_FOUND`, "That setting isn't in the report being copied."), which is replaced. When `only_me`, set `permittedReadUserIds` and `permittedWriteUserIds` to `[]` when the keys are present (SA-LX-7). Every other key stays as read. Card lines: `A new report named <name>, copied from <source name>`; one `Changes the setting <pointer>` per state change; `Who can see it: only you` when `only_me`, else `Who can see it: the same people as <source name>`. The body is stored on the change row; the template is never written.
3. `approvals.request(req)`: error → `Unavailable LXS_APPROVAL_UNAVAILABLE` (retryable). Insert the `leanix_changes` row (`waiting_for_you`, `approval_id`, patches or body, `rev`, the card lines as `summary`). Append `leanix_change_asked` (`change_id`, `kind`, `change_count`). Datastore error → `Unavailable LXS_STORE_UNAVAILABLE`.

### 7. Approval task

1. For each `approval_decided` event whose `approval_id` matches a row in `waiting_for_you`: `Rejected` → `rejected`; `Expired` → `expired`; `Approved` → step 2. Append `leanix_change_rejected` / `leanix_change_expired`.
2. Atomically set `applying` (`UPDATE … WHERE state = 'waiting_for_you'`; zero rows → stop).
3. Mint `action_key` (UUIDv7); `journal.begin_external_action { kind: LeanixChange, run_id: Some(run_id), destination: "leanix:<host>/<workspace>/fact_sheet/<id>" | "leanix:<host>/<workspace>/fact_sheet/new" | "leanix:<host>/<workspace>/report/new" }` **before** sending; store `action_key`. Journal error → `not_sent` with reason code `LXS_STORE_UNAVAILABLE`; nothing was sent.
4. Send once: `create_fact_sheet`, `update_fact_sheet` or `create_bookmark` with the stored body. These apply calls never carry the check-only flag.
   - `Ok` → in one transaction `applied` and `result` = `{"id","name","type","rev"}` (or `{"id","name"}` for a report); then `confirm_external_action`; append `leanix_change_applied`.
   - `Refused(e)` → `refused`, reason code `e.code` and `e.detail`; `refuse_external_action`; append `leanix_change_refused`.
   - `NotSent(e)` → `not_sent`, reason `e.code`; `refuse_external_action`.
   - `UnknownOutcome` → `unknown_outcome`; the external action stays `sent`, and the Journal's start-up recovery marks it (JournalAndArtefactStore.md step 9). Append `leanix_change_unknown_outcome`. It is never sent again.
5. `EventSink::lagged` → log `leanix_service.events_lagged`, then run §1 step 4.
6. **Try again** (`try_again`): only for `refused` or `not_sent` (else `Refused LXS_CHANGE_NOT_RETRYABLE`). It re-runs §5 step 3 to §6 for the stored changes, the check-only run of §5 step 6 included, so a lifecycle card is rebuilt from LeanIX's current phases, and opens a new card under a new change row.

### 8. Service API methods

- `status` → `adapter.workspace()` and `adapter.needs_sign_in()`. `needs_sign_in` is the answer of the second call: true when the credential exists and is marked as needing sign-in (Identity's `leanix_access` answers `CRED_SIGN_IN_REQUIRED`) or the last renewal was refused. No network call and no window.
- `connect` → `LeanixAddress::parse(address)` first (a failure answers `LEANIX_ADDRESS_INVALID` with no window), then `adapter.connect(address)`, which opens the sign-in window and waits up to 10 minutes; success → `registry.tools_changed("leanix")`, append `leanix_connected` (host and workspace name only). The address is not sensitive input; the pass never reaches this crate.
- `sign_in_again` → `adapter.sign_in_again()`; success → `tools_changed`, append `leanix_signed_in_again` (host only). This is the only path, beside `connect`, that shows the window.
- `disconnect` → Identity sign-out of the `leanix` credential (through the program's existing `identity.sign_out`, called by the screen), then `adapter.forget_session()`, which drops the pass and the renewal pass and removes the window's browser storage (the only other place they are kept, ADR-150), then `tools_changed`. A `LEANIX_WINDOW_UNAVAILABLE` from `forget_session` is returned after the credential is already gone, so the screen can say the window's storage could not be removed. Grants and change rows stay.
- `set_access` → upsert or delete `leanix_grants`; `tools_changed`; append `leanix_access_set` (`agent_instance_id`, `access`).
- `workspace_removed` → in one transaction delete the workspace's `leanix_grants` and `leanix_changes` rows; a change already being sent finishes, its external action stays in the journal, and §7's update of the deleted row changes nothing.
- `changes` → page of 100, newest first; cursor base64 of `(asked_at, id)` ≤ 1,024 chars; malformed → `SRV_BAD_CURSOR`.

## Data Model

Module `leanix_service`, SQLite (the desktop is the only program):

```sql
CREATE TABLE leanix_grants (
    workspace_id       TEXT NOT NULL CHECK (length(workspace_id) = 36),
    agent_instance_id  TEXT NOT NULL CHECK (length(agent_instance_id) = 36),
    access             TEXT NOT NULL CHECK (access IN ('read','read_and_change')),
    granted_at         TEXT NOT NULL,
    PRIMARY KEY (workspace_id, agent_instance_id)
);

CREATE TABLE leanix_changes (
    id            TEXT PRIMARY KEY CHECK (length(id) = 36),
    workspace_id  TEXT NOT NULL CHECK (length(workspace_id) = 36),
    run_id        TEXT NOT NULL CHECK (length(run_id) = 36),
    kind          TEXT NOT NULL CHECK (kind IN ('create_fact_sheet','change_fact_sheet','copy_report')),
    target_id     TEXT CHECK (target_id IS NULL OR length(target_id) = 36),
    target_name   TEXT NOT NULL CHECK (length(target_name) BETWEEN 1 AND 255),
    fs_type       TEXT CHECK (fs_type IS NULL OR length(fs_type) BETWEEN 1 AND 64),
    rev           INTEGER,
    body          TEXT NOT NULL CHECK (length(body) <= 4194304),   -- patches or the report body, JSON
    summary       TEXT NOT NULL CHECK (length(summary) <= 4000),   -- the card lines
    approval_id   TEXT NOT NULL CHECK (length(approval_id) = 36),
    state         TEXT NOT NULL CHECK (state IN ('waiting_for_you','applying','applied','rejected',
                                                 'expired','refused','not_sent','unknown_outcome')),
    action_key    TEXT CHECK (action_key IS NULL OR length(action_key) = 36),
    result        TEXT,                                            -- JSON, set when applied
    reason_code   TEXT CHECK (reason_code IS NULL OR length(reason_code) <= 64),
    reason_detail TEXT CHECK (reason_detail IS NULL OR length(reason_detail) <= 300),
    asked_at      TEXT NOT NULL,
    decided_at    TEXT
);
CREATE INDEX leanix_changes_ws ON leanix_changes (workspace_id, asked_at DESC, id);
CREATE UNIQUE INDEX leanix_changes_approval ON leanix_changes (approval_id);
CREATE INDEX leanix_changes_open ON leanix_changes (state) WHERE state IN ('waiting_for_you','applying');
```

State machine: `waiting_for_you → applying | rejected | expired`; `applying → applied | refused | not_sent | unknown_outcome`. `refused` and `not_sent` are ended; **Try again** makes a new row. Rows are removed with their workspace through `workspace_removed`, which the desktop program calls when the Workspace Service removes a workspace, as it does for `MinutesService::workspace_removed` (OrdinDesktop.md DSK-LX-1). Otherwise they are kept until journal retention. New tables only: nothing destructive, no rollback concern beyond dropping them.

## Error Table

| Condition | Code | Retryable | Tool / API response |
|---|---|---|---|
| Program is not the desktop | `LXS_PROGRAM_UNSUPPORTED` | no | `start` fails |
| Tool not in the caller's set | `LXS_NOT_GRANTED` | no | `ToolFailure` |
| Arguments malformed | `LXS_ARGS_INVALID` | no | `ArgumentProblem` → `MCP_ARGUMENTS_INVALID` |
| Two lifecycle changes, value over 16 KiB, over 20 relations | `LXS_CHANGE_INVALID` | no | `ToolFailure` |
| A phase named twice | `LXS_LIFECYCLE_INVALID` | no | `ToolFailure` |
| `leanix_change_fact_sheet` with no change | `LXS_CHANGE_EMPTY` | no | `ToolFailure` |
| A relation target not found | `LXS_TARGET_NOT_FOUND` | no | `ToolFailure` |
| LeanIX refused the check-only run of a Fact Sheet change | `LXS_CHECK_REFUSED` | no | `ToolFailure` with LeanIX's message; no card, no row |
| The Fact Sheet could not be read for the card | `LXS_CURRENT_UNREADABLE` | yes | `ToolFailure`; no card |
| A report state pointer that does not resolve | `LXS_STATE_PATH_NOT_FOUND` | no | `ToolFailure` |
| Result over 1 MiB | `LXS_RESULT_TOO_LARGE` | no | `ToolFailure` |
| The Approval Service fails | `LXS_APPROVAL_UNAVAILABLE` | yes | `ToolFailure` |
| Datastore failure | `LXS_STORE_UNAVAILABLE` | yes | `ToolFailure` / API error; when applying, the row is `not_sent` |
| No change with that id in this workspace | `LXS_CHANGE_NOT_FOUND` | no | `ToolFailure` / API error |
| **Try again** on a change not `refused` or `not_sent` | `LXS_CHANGE_NOT_RETRYABLE` | no | API error |
| Any `LEANIX_*` from the adapter, `LEANIX_SIGN_IN_NEEDED` included (the agent is told to ask the person to sign in to LeanIX again) | as LeanixAdapter.md | as there | passed through; no card |

## Acceptance Criteria (Gherkin)

```gherkin
Feature: LeanIX Service

  Scenario: Happy path — a change is checked, approved, then applied once without the check flag
    Given a connected workspace and an agent with read_and_change in workspace W
    And the GraphQL stub answers a check-only request with graphql-check-only-update.json
    When the agent calls leanix_change_fact_sheet with one set_field change
    Then the stub receives exactly one updateFactSheet request with "validateOnly: true" before the approval is requested
    And an approval card "Change Customer Analytics in LeanIX?" is opened
    And the change state is waiting_for_you, not applied
    When the person presses "Change in LeanIX"
    Then the stub receives exactly one more updateFactSheet request, without "validateOnly", carrying the same patches
    And the change is applied and the external action leanix_change is confirmed

  Scenario: Error path — LeanIX refuses the check, so no card is opened
    Given the GraphQL stub answers the check-only request with graphql-refused-update.json and status 200
    When the agent calls leanix_change_fact_sheet
    Then the result is LXS_CHECK_REFUSED with a message ending in LeanIX's own text
    And the Approval Service receives no request
    And no leanix_changes row is written

  Scenario: Edge case — a report copy has no check-only run
    When the agent calls leanix_copy_report
    Then no GraphQL request is sent
    And an approval card is opened

  Scenario: Error path — LeanIX needs sign-in again
    Given the adapter answers LEANIX_SIGN_IN_NEEDED
    When the agent calls leanix_read_fact_sheet
    Then the result is LEANIX_SIGN_IN_NEEDED
    And leanix.status answers needs_sign_in true
    And no window is shown

  Scenario: Edge case — the card names the phase being removed
    Given Customer Analytics has Plan 2026-01-01, Active 2026-06-01 and Phase out 2027-03-01
    When the agent asks for replace_lifecycle with Plan and Active only
    Then the card's changes include "Removes the phase Phase out (from 1 March 2027)"
    And the stored rev is the rev read for the card

  Scenario: Error path — a declined change reaches nothing
    Given a card for a lifecycle change
    When the person presses "Not now"
    Then the change is rejected
    And no mutation reaches the stub

  Scenario: Error path — an unknown outcome is never resent
    Given an approved change whose request is accepted and whose connection then drops
    Then the change state is unknown_outcome
    And after a restart the stub has still received exactly one mutation
    And leanix.try_again on it answers LXS_CHANGE_NOT_RETRYABLE

  Scenario: Happy path — a report copy drops the id and keeps the state
    Given a REPORTING bookmark with id "b1…", state {"filters":{"type":"Application"},"view":"radar"} and permittedReadUserIds ["u1"]
    When the agent asks leanix_copy_report with name "Radar Q3", state_changes [{"pointer":"/filters/type","value":"ITComponent"}] and only_me true
    And the person approves
    Then the POST body has no "id", name "Radar Q3", state {"filters":{"type":"ITComponent"},"view":"radar"} and permittedReadUserIds []
    And the template bookmark receives no PUT

  Scenario: Edge case — the report keeps its readers when asked
    When leanix_copy_report is asked with only_me false
    Then permittedReadUserIds and permittedWriteUserIds are sent as read
    And the card says "Who can see it: the same people as <source name>"

  Scenario: Edge case — nothing is offered without a connection
    Given no LeanIX credential
    When a desktop session in workspace W asks the MCP Front for its tools
    Then no leanix tool is offered
    And the start-up report has no LeanIX line

  Scenario: Error path — an agent without permission is refused
    Given an agent with read in workspace W
    When it calls leanix_change_fact_sheet
    Then the result is LXS_NOT_GRANTED

  Scenario: Error path — local checks make no network call
    When an agent calls leanix_change_fact_sheet with two replace_lifecycle items
    Then the result is LXS_CHANGE_INVALID
    And the stub receives no request
    When it calls one with start_date "2026-02-30"
    Then check_arguments fails at "/changes/0/phases/0/start_date"

  Scenario: Error path — a GraphQL refusal is shown with LeanIX's words
    Given an approved change whose mutation answers {"data":null,"errors":[{"message":"Invalid value for field 'maturity'"}]}
    And its check-only run was accepted
    Then the change is refused with reason LEANIX_GRAPHQL_ERROR and detail "Invalid value for field 'maturity'"
    And leanix.try_again opens a new card
```

## Performance / Security / Observability

- **Performance:** `offer` answers in ≤ 50 ms p95 (one local lookup; `adapter.workspace()` makes no network call). Building a card makes at most 22 LeanIX reads (20 relation targets, the Fact Sheet twice) and one check-only run. A tool call adds ≤ 30 ms p95 to the adapter's time.
- **Security:** an agent reaches only the tools its permission in the session's workspace allows; changes are applied only from an approval the person pressed; a card cannot be turned off by a package, a workflow or a rule. Every write is an external action sent once. Nothing from LeanIX is followed as an instruction; GraphQL error text is shown as LeanIX's words. Neither the LeanIX pass nor the renewal pass reaches this crate (the adapter holds them in memory and writes them back only to the sign-in window's own page storage, ADR-150); no log, table or tool result of this crate holds either. Change bodies may hold workspace data and stay in the local database like other journal content.
- **Observability:** journal entries `leanix_change_asked`, `leanix_change_check_refused`, `leanix_signed_in_again`, `leanix_change_applied`, `leanix_change_refused`, `leanix_change_rejected`, `leanix_change_expired`, `leanix_change_unknown_outcome`, `leanix_connected`, `leanix_access_set`; log events `leanix_service.started`, `leanix_service.start_refused`, `leanix_service.grant_lookup_failed`, `leanix_service.events_lagged`. Fields are ids, kinds, counts and codes; never a name, value or body.

## Gaps

None.
