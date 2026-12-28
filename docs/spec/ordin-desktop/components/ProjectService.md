# SPEC: Project Service

> **Spec set:** `ordin-desktop` · **Phase:** 3 — Component spec · **Status:** Approved (user, January 2026; Phase 6 passed) · amended January 2026 (ADR-103) · amended January 2026 (ADR-110; promoted to Approved by the user January 2026) · amended January 2026 (`FetchOutcome` and `CheckResult` are named `ProjectFetchOutcome` and `ProjectCheckResult`, apart from the Catalogue Service's and the Setup Assistant's types) · amended January 2026 (folder paths in their plain form on Windows; Approved by the user 2026-01-29) · amended 2026-01-29 (the push host a test may override, PROJ-SEAM-1 to PROJ-SEAM-3; Approved by the user 2026-01-29) · amended 2026-02-28 (a GitHub repository downloaded to this computer, PRJ-CL-1 to PRJ-CL-9; Approved) · amended 2026-12-06 (ADR-131: language servers the person installed, PRJ-LSF-1 to PRJ-LSF-6; default check commands, PRJ-CHK-1 to PRJ-CHK-5; Approved by the user 2026-12-06) · amended 2026-12-06 (several coding runs and workflows that change code, PRJ-MR-1 to PRJ-MR-3, PRJ-WFC-1 to PRJ-WFC-6; the commands the coding screens need, PRJ-CG-1 to PRJ-CG-9; Approved by the user 2026-12-06) · amended 2026-12-06 (ADR-134: a language helper's health check and install, PRJ-LHC-1 to PRJ-LHC-8; Approved by the user 2026-12-06) · amended 2026-12-06 (TypeScript for the TypeScript helper, PRJ-LHC-9; approved by the user 2026-12-06 (smoke-test fix)) · amended 2026-12-06 (every linked repository open as a project, PRJ-CG-10 to PRJ-CG-11; Approved by the user 2026-12-06) · amended 2026-12-07 (every language's start failure keeps a message id, PRJ-LSF-11; Approved by the user 2026-12-07)
> **Mode:** greenfield
> **derivedFromHld:** 0.99.8
> **Crate:** `ordin-projects` · **Build phase:** 5 · **Programs:** D P
> **Dependencies:** MCP Front, File Service, Rules Engine, Identity, Journal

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
- [Amendment January 2026 — Team knowledge (ADR-103)](#amendment-january-2026--team-knowledge-adr-103)
- [Amendment January 2026 — Reading other teams' knowledge (ADR-110)](#amendment-january-2026--reading-other-teams-knowledge-adr-110)
- [Amendment January 2026 — Project folders and document addresses on Windows](#amendment-november-2026--project-folders-and-document-addresses-on-windows)
- [Amendment 2026-01-29 — The push host a test may override](#amendment-2026-01-29--the-push-host-a-test-may-override)

Line references: `02:N` is `docs/design/ordin-desktop/02-architecture.md` line N; `03:N`, `05:N`, `07:N`, `08:N`, `10:N`, `11:N` likewise; `09 ADR-0NN` is an ADR in `09-decisions.md`; `2C` is `docs/spec/ordin-desktop/phase-2c-shared-types-*.md`; `B7 contract` is the batch's shared contract sheet whose decisions are restated here.

## Purpose

The Project Service supports software engineering in workspaces that link a code repository (02:760, 09 ADR-019 to ADR-024, ADR-047, ADR-050 to ADR-056). It opens a repository folder as a **project**; runs each **coding task** in its own git worktree on a local branch `ordin/<task>` under the application data root and derives the task's **change set** from that worktree, which the engineer accepts or rejects entry by entry, an accepted entry being applied to the engineer's working copy with a three-way merge (ADR-053); runs **check commands** under the Rules Engine; serves the **code-intelligence** MCP server and the GitHub and GitLab tools to sessions through the MCP Front (ADR-054, ADR-023, ADR-051); starts the **language servers** the organisation approves and relays the Language Server Protocol to the code editor (ADR-055, ADR-056); writes the engineer's saved edits through the File Service; finds installed **IDEs** and opens the chosen one (ADR-052); gives the engineer a **terminal** no agent can reach (ADR-022); shows status, diffs, history and branches and performs the engineer's commit and push; and, for every repository holding a Markdown **original** with published copies, fetches the followed branch at workspace open, at start and every 15 minutes and tells the Push Service which original changed, in which commit and by whom (ADR-069, A-36). It owns project records, change sets, language-server lifecycles and git operations (02:775).

## Approach

Git runs in-process through `git2` 0.21.0 with libgit2 bundled (SA-GIT-01; OQ-67 settled: libgit2 is a named licence exception), with HTTPS credentials supplied by a callback from Identity and Credentials, so no git installation is needed (05:34). Worktrees share the repository's object store; a task's change set is `git diff` of its worktree against its base commit, so the service depends on no harness adapter (2B-2 D5). Language servers are child processes speaking LSP over stdio, framed in this crate (`Content-Length` headers) with `serde_json` messages, so no LSP library is added. The terminal is `portable-pty` 0.9.0 (SA-TERM-01). Rejected: driving an installed `git` binary (business laptops have none, 05:34); deriving change sets from the harness's edit events (would tie the service to each adapter, 2B-2 D5).

## Shared Context

### Identifiers and time (2C part 1 *Conventions*)

```rust
pub struct Timestamp(pub chrono::DateTime<chrono::Utc>);   // RFC 3339, UTC, ms, `Z`
pub struct ProjectId(pub uuid::Uuid);  pub struct PlaceId(pub uuid::Uuid);  pub struct WorkspaceId(pub uuid::Uuid);
pub struct CodingTaskId(pub uuid::Uuid);  pub struct AttemptGroupId(pub uuid::Uuid);
pub struct ChangeSetId(pub uuid::Uuid);  pub struct ChangeSetEntryId(pub uuid::Uuid);
pub struct GithubOperationSettingId(pub uuid::Uuid);  pub struct LanguagePluginId(pub uuid::Uuid);
pub struct RunId(pub uuid::Uuid);  pub struct TaskId(pub uuid::Uuid);  pub struct CrewRunId(pub uuid::Uuid);
pub struct AgentInstanceId(pub uuid::Uuid);  pub struct FileVersionId(pub uuid::Uuid);
pub struct Sha256Hex(pub String);
```

### Domain types owned here (2C part 1, copied unchanged)

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Project {
    pub id: ProjectId,
    pub place_id: PlaceId,
    pub display_name: String,
    pub is_git_repository: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_branch: Option<String>,
    pub language_servers_in_use: Vec<String>,
    pub check_commands: Vec<String>,
    pub state: ProjectState,
    pub opened_at: Timestamp,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectState { Opened, Indexed, Closed }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct GithubOperationSetting {
    pub id: GithubOperationSettingId,
    pub project_id: ProjectId,
    pub operation_kind: String,
    pub is_write: bool,
    pub approval_required: bool,
    pub set_by: GithubSettingSource,
    pub set_at: Timestamp,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GithubSettingSource { OrganisationProfile, Engineer }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LanguagePlugin {
    pub id: LanguagePluginId,
    pub language: String,
    pub approved_servers: Vec<String>,
    pub default_server: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chosen_server: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pinned_version: Option<String>,
    pub source: LanguagePluginSource,
    pub enabled: bool,
    pub server_settings: serde_json::Value,
    pub status: LanguagePluginStatus,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LanguagePluginSource { AgentPackage, OrganisationProfile }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LanguagePluginStatus { Available, Added, Installed, Removed }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CodingTask {
    pub id: CodingTaskId,
    pub origin: RunOrigin,
    pub project_id: ProjectId,
    pub agent_instance_id: AgentInstanceId,
    pub request: String,
    pub worktree_path: String,
    /// `ordin/<task name>`.
    pub branch: String,
    pub base_branch: String,
    pub base_commit: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attempt_group_id: Option<AttemptGroupId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test_outcome: Option<TestOutcome>,
    pub new_problems: u32,
    /// Some changed code had no language server look at it: 0 here is "not checked", never "no new problems".
    pub problems_unchecked: bool,
    pub state: CodingTaskState,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestOutcome { Passed, Failed }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodingTaskState { Working, ReadyForReview, Settled, SetAside }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RunOrigin { Task { task_id: TaskId }, CrewRound { crew_run_id: CrewRunId, round_number: u32 } }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ChangeSet {
    pub id: ChangeSetId,
    pub coding_task_id: CodingTaskId,
    pub run_id: RunId,
    pub project_id: ProjectId,
    pub entries: Vec<ChangeSetEntry>,
    pub state: ChangeSetState,
    pub created_at: Timestamp,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ChangeSetEntry { pub id: ChangeSetEntryId, pub file: String, pub hunk: String, pub state: ChangeEntryState }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeEntryState { Pending, Accepted, Rejected }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeSetState { Open, InReview, Settled }
```

| Entity | Rule | Error code |
|---|---|---|
| Project.place_id | unique among non-closed projects | `PROJ_PLACE_ALREADY_OPEN` |
| Project.current_branch | present iff `is_git_repository` | `PROJ_BRANCH_MISMATCH` |
| Project.check_commands | ≤ 20, each ≤ 1000 chars | `PROJ_CHECKS_INVALID` |
| GithubOperationSetting (project_id, operation_kind) | unique | `GHOP_DUPLICATE` |
| approval_required = false | refused when the profile's ceiling requires approval | `GHOP_ABOVE_CEILING` |
| LanguagePlugin.language | 1–40 chars, unique | `LANG_DUPLICATE` |
| default_server, chosen_server | members of approved_servers | `LANG_SERVER_NOT_APPROVED` |
| server_settings | JSON object ≤ 64 KiB | `LANG_SETTINGS_INVALID` |
| CodingTask.branch | `ordin/` + `[a-z0-9-]{1,100}`, valid git ref | `CODE_BRANCH_INVALID` |
| CodingTask.base_commit | 40 lowercase hex | `CODE_COMMIT_INVALID` |
| CodingTask.worktree_path | under the application data root | `CODE_WORKTREE_OUTSIDE_ROOT` |
| attempt group | ≥ 2 tasks on the same request | `CODE_GROUP_TOO_SMALL` |
| CodingTask.request | 1–4000 chars | `CODE_REQUEST_INVALID` |
| ChangeSet.coding_task_id | unique | `CSET_DUPLICATE` |
| ChangeSetEntry.hunk | ≤ 1 MiB | `CSET_HUNK_TOO_LARGE` |
| ChangeSet settled | no pending entry | `CSET_UNDECIDED_ENTRIES` |

State machines (2C): Project `→ opened → indexed`; `opened, indexed → closed`; `closed → opened`. LanguagePlugin `→ available → added → installed`; `installed → installed` (pin changed, on/off); `added, installed → removed`. CodingTask `→ working → ready_for_review → settled`; `working, ready_for_review → set_aside` (another attempt kept). ChangeSet `→ open → in_review → settled`.

### Operation kinds (SA-GH-01) and settings injected by the program (B7 contract D-4)

Kinds: `read`, `comment`, `open_pull_request`, `update_pull_request`, `request_review`, `push_branch`, `create_branch`, `delete_branch`, `label`, `merge`, `release`, `close`. Reads never need approval; every write kind needs approval by default.

```rust
#[derive(Debug, Clone)]
pub struct ProjectSettings {
    /// Keyed by `go`, `rust`, `java`, `typescript`. Built by the program from the profile's `language_servers[]`
    /// entries `{ language, name, version, platforms }` (2D-2, K12): every entry of a language is approved and the
    /// first in profile order is the default; a language with no profile entry takes the entries of the build's
    /// `language-servers.json` table (same shape, pinned at release) (SA-CLOSE-02).
    pub language_servers: std::collections::BTreeMap<String, ApprovedServers>,
    /// `engineering.github.always_approved_kinds[]` (2D-2): the ceiling.
    pub always_approved_kinds: Vec<String>,
    /// `engineering.coding_tasks.max_attempts` (2D-2; default 3, ≥ 1; ADR-053).
    pub max_attempts: u32,
    /// The company's GitLab host name (ADR-051), from the profile key `gitlab.host` (2D-2, K10);
    /// "gitlab.com" when the key is absent (SA-CLOSE-01). A host name only: no scheme, port or path.
    pub gitlab_host: String,
    pub profile_version: String,
}
#[derive(Debug, Clone)]
pub struct ApprovedServers { pub approved: Vec<ServerPin>, pub default: String }
#[derive(Debug, Clone)]
pub struct ServerPin { pub name: String, pub version: String }
```

The first languages and servers (ADR-024, ADR-056, SA-LSP-01/02): Go `gopls`; Rust `rust-analyzer`; Java `jdtls` (Eclipse JDT LS, with a JDK the profile pins); TypeScript the TypeScript 7 built-in server (`typescript` 7.0.2), with `typescript-language-server` 6.0.2 as an approved alternative.

### Boundary interfaces of other components (each provider's current signature)

```rust
// ordin-journal (concrete `ordin_journal::Journal`, D4): `datastore() -> &Datastore` for this crate's tables;
//   `append_entry(NewJournalEntry { kind, component: "projects", run_id, crew_run_id, workspace_id, summary, data })`
//   for the journal entries named in Internal Logic; `ModuleMigrations { module, sqlite, postgres }` built from
//   `MigrationStep = (i64, &'static str, &'static str)`; errors `JournalError`.

// ordin-mcp-front: this service implements `ToolProvider` (McpFront.md) and the program registers it:
//   fn provider_id() -> "projects"; fn servers() -> Vec<ServerSpec { name: ServerName, tools: Vec<ToolSpec> }>;
//   async fn offer(&self, grant: &SessionGrant) -> Result<Vec<ToolKey>, ToolFailure>;
//   fn check_arguments(&self, key: &ToolKey, arguments: &serde_json::Value) -> Result<(), ArgumentProblem>;
//   async fn call(&self, ctx: ToolCallContext, key: &ToolKey, arguments: serde_json::Value) -> Result<ToolOutput, ToolFailure>;
//   async fn session_closed(&self, run_id: RunId).
//   `SessionGrant` and `ToolCallContext` carry `coding_task_id: Option<CodingTaskId>` (McpFront SA-RECON-01).
//   `ToolRegistry::tools_changed(&ServerName)` after a project opens or closes in a session's workspace.

// ordin-rules (concrete `ordin_rules::RulesEngine`, held as `Arc<ordin_rules::RulesEngine>`):
//   pub async fn decide_command(&self, req: CommandRequest) -> RulesOutcome;      // never fails (K.1)
//   pub async fn wait_for_approval(&self, approval_id: ApprovalId, until: Option<tokio::time::Instant>)
//       -> Result<ApprovalWait, RulesError>;                                      // Approved | Rejected | Expired | Pending
//   pub fn replace_git_host_settings(&self, project_place: PlaceId, settings: Vec<GitHostSetting>);   // K.3
//   pub struct CommandRequest { workspace_id, origin: CommandOrigin, command (1–8,000), working_dir (absolute), declared_check }
//   pub enum CommandOrigin { Person, Run { run_id, agent_instance_id } }          // serde tag "kind"
//   pub struct GitHostSetting { kind: String, approval_required: bool }
//   pub struct RulesOutcome { decision: ToolDecision /* 2C wire */, tool_request_id: ToolRequestId, approval_id: Option<ApprovalId> }

// ordin-identity (concrete `IdentityService`):
//   pub async fn access_token(&self, kind: CredentialKind, account_label: Option<&str>) -> Result<AccessToken, CredError>;
//   pub struct AccessToken { token: SecretString, expires_at: Option<Timestamp>, credential_id: CredentialId }
//   CredentialKind::Github and CredentialKind::Gitlab (2C, D9); `CRED_SIGN_IN_REQUIRED` means no sign-in.

// ordin-files (concrete `FileService`): add_place(AddPlace { path, friendly_name: Option<String>, kind: PlaceKind })
//   -> Place; remove_place(place_id); place(place_id) -> Place; read_file(place_id, path) -> FileBytes;
//   write_version(WriteVersion { place_id, path, bytes, origin: FileVersionOrigin, expected_hash }) -> FileVersion;
//   watch(&[PlaceId]); unwatch(&[PlaceId]); subscribe_changes() -> broadcast::Receiver<PlaceChange> (`by_ordin`);
//   coverage(&[PlaceId]) -> IndexCoverage { indexed, total }; FileError (`FILE_CHANGED_MEANWHILE { current }`).
//   PlaceKind::CodingTaskWorktree (2C, C-9). FileVersionOrigin::{Person, Run { run_id, tool }}.

/// Mine (owned here; implemented by the program over `SetupAssistant::ensure_language_server(language,
/// &pin.name, &pin.version) -> LanguageServerLaunch`, Setup Assistant SA-RECON-05): installs a pinned language
/// server or its toolchain on first use and returns how to start it.
#[async_trait::async_trait]
pub trait ServerInstaller: Send + Sync {
    async fn ensure(&self, language: &str, server: &ServerPin) -> Result<ServerLaunch, String>;
}
pub struct ServerLaunch { pub program: std::path::PathBuf, pub args: Vec<String>, pub env: Vec<(String, String)> }

/// Mine: an unjournalled stream to the screens for terminal bytes and LSP messages (terminal content is never
/// journalled, ADR-022). Implemented by the desktop program over the Command Bridge's
/// `ScreenStreams::send(stream, StreamKind::Terminal | StreamKind::Lsp, payload)` and `close`.
pub trait StreamSink: Send + Sync {
    fn send(&self, stream: StreamId, payload: StreamPayload);
}
pub struct StreamId(pub uuid::Uuid);
pub enum StreamPayload { TerminalBytes(Vec<u8>), Lsp(serde_json::Value), Closed { reason: String } }
```

### Reconciliation assumptions

- **SA-RECON-01** Ruling R3, D4: tables live in the Journal's `Datastore`; migrations are exported as `migrations() -> ModuleMigrations` (module `projects`) and registered by the program.
- **SA-RECON-02** Ruling R2: `ToolProvider` is McpFront's trait; the program registers this provider, so `ProjectDeps` holds the MCP Front only as `ToolRegistry`, for `tools_changed` (reconciliation row 643).
- **SA-RECON-03** Ruling R5: the Rules Engine's names are used (`decide_command`, `wait_for_approval`, `replace_git_host_settings`, `GitHostSetting`); an *ask* outcome is awaited here with `wait_for_approval` (reconciliation rows 206, 207).
- **SA-RECON-04** Ruling R12: this service commits only inside coding-task worktrees and the engineer's own `commit`/`push`; the Push Service commits to Git originals with `GithubAccess::git_credentials`.
- **SA-CLOSE-01** (*chosen here*; closes the GitLab host gap; closing decision K10) The company GitLab is the profile key `gitlab.host` (a host name, default `gitlab.com`); `gitlab.client_id` is Identity's (device sign-in on that host when present, else a pasted personal access token kept as `CredentialKind::Gitlab`). This service reads only the host, through `ProjectSettings.gitlab_host`; `gitlab.com` stays reachable beside a company host, with the same `CredentialKind::Gitlab` sign-in (a token the other host refuses gives `PROJ_REMOTE_UNREACHABLE`).
- **SA-CLOSE-02** (*chosen here*; closing decision K12) Language servers: the profile's `language_servers[]` entries `{ language: go|rust|java|typescript, name, version, platforms: { <platform>: { asset_url, sha256, file_name, binary_path } } }`, or, for a language with no entry, the build's `language-servers.json` table of the same shape. Installation (download, SHA-256 check, unpack into `<data root>/language-servers/<name>/<version>/`) is the Setup Assistant's, reached through `ServerInstaller`; this service chooses only which approved server runs.
- **SA-CLOSE-03** (*chosen here*) A project's check commands have no organisation-profile key. The engineer sets them on the project's settings screen, which sends the Service API command `projects.set_check_commands { project_id, commands: Vec<String> }` (owner this service, scope `Any`; ServiceApi.md SA-CLOSE-07); the command calls `set_check_commands`, which trims the commands, drops empty ones and duplicates, checks the limits (Internal Logic 6) and writes the list as a JSON array to this service's own `projects` table, column `check_commands`. Default when none are set: none — a project starts with an empty list, no check runs for its coding tasks (`test_outcome` stays absent) and the screens show "No checks set". No program calls `set_check_commands`.
- **SA-RECON-05** Ruling R6, D9: tokens come from Identity and Credentials' `access_token(kind, None)` with `CredentialKind::Github` or `CredentialKind::Gitlab`.
- **SA-RECON-06** Ruling R1: the Service API catalogue carries this service's `projects.*` commands with the names, inputs and results below.
- **SA-RECON-07** `ToolCallContext` carries no Rules Engine classification, so the log line `git_host_call` records the exit code only; the Rules Engine's `ToolRequest` holds the kind (reconciliation row 644).
- **SA-RECON-10** (*chosen here*) `github.gh` and `gitlab.glab` take a fixed list of command forms. **Read forms:** `gh pr view|list|status|diff|checks`, `gh issue view|list|status`, `gh repo view`, `gh release view|list`, `gh run view|list`, `glab mr view|list|diff`, `glab issue view|list`, `glab release view|list`. **Write forms:** `gh pr create|edit|comment|review|merge|close`, `gh issue comment|close`, `gh release create`, `gh label create|edit`, `glab mr create|update|note|merge|close`, `glab issue note|close`, `glab release create`, `glab label create`. Each form lists the flags it takes in `crates/ordin-rules/src/host_forms.rs`; any other command or flag is refused by `check_arguments` and again before the program starts. There is no `api`, `alias`, `extension`, `auth` or `config` form, and no form takes `--repo`, `-R`, `--hostname`, `--web`, `--jq`, `--template`, `--editor`, `--body-file`, `--notes-file`, `--admin` or a release asset, because each reaches another repository, another host, a program or a local file, or skips a protection. `--jq` and `-q` are refused because they read the environment: on `gh` 2.102.0 `--jq env.GH_TOKEN` printed the token. `--template` is refused because no form needs a second language over the output; on `gh` 2.102.0 `{{env "NAME"}}` printed nothing, so it is not refused for that reason. A word that is not a flag is a number, branch or tag of the repository in the folder, at most as many as the form takes, with no `:`, `..`, `//` or leading `/` or `-`, so a URL or `owner/repo#1` cannot name another repository. Masking stays an exact-string replacement of the token: with no form that can read the environment, no encoded token can be produced by a call. A write form takes the Rules Engine's `decide_command` on its command, quoted as one word per argument, with origin `Run`: the agent's policy, K.3's kinds and the project's approval settings apply, an ask waits for the person until the call's deadline, a denial is `PROJ_CHECK_DENIED`, and a wait that ends unanswered is `PROJ_CHECK_TIMEOUT`. A read form runs on the MCP Front's decision alone, so a document-only agent can read, and a prohibited verb does not reach it. `github` and `gitlab` are offered only when `RulesEngine::declares_tool` is true for the session's agent, the package having declared `github` or `gitlab` in its MCP servers or bound `gh` or `glab`.
- **SA-RECON-11** (*chosen here*) A language server runs the repository's own build scripts, procedural macros and plug-ins, so none starts on a repository until the person says yes, once per place. `editor_open` of a file with a language on an unanswered repository starts nothing, returns `asks_to_start_servers = true` and the line "highlighted · language server waiting for your answer"; the screens then call `answer_language_servers`. Every start, editor or agent, goes through the same check, and anything but a stored yes is `PROJ_LSP_UNAVAILABLE`, so an agent cannot ask or start one. A no stops the instances running on that repository, its tasks' included. The answer stays until changed; it is read through `language_servers_answer`. A place is keyed by its path, so an answer is bound to what is in the folder: the SHA-256 of the origin address and the root commit reached by first parents from HEAD, hashed because an address can hold a credential. A different repository at the path, or a changed origin, reads as unanswered and is asked again. A repository with no origin or no commit, and a folder that is no repository, has nothing to bind to: its answer is not stored and lasts until ordin next starts, so it is asked again then. A repository whose origin and root commit match the answered one counts as the same, so a later commit or branch of it does not ask again, and neither would a fork that set the same origin and kept the same root. A no takes the same lock as a start, so a server still in `initialize` is stopped too; a task's server whose task row is gone is stopped with them.
- **SA-RECON-12** (*chosen here*) The environment of a check and of a language server is built, never inherited, so neither receives `AWS_*`, `SSH_AUTH_SOCK`, `NPM_TOKEN` or any name off the list: only these names, when set — `PATH`, `HOME`, `USER`, `LOGNAME`, `SHELL`, `TERM`, `LANG`, `LC_ALL`, `LC_CTYPE`, `TZ`, `TMPDIR`, `TMP`, `TEMP`, `XDG_CACHE_HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `CARGO_HOME`, `RUSTUP_HOME`, `GOPATH`, `GOROOT`, `GOCACHE`, `GOMODCACHE`, `JAVA_HOME`, `GRADLE_USER_HOME`, `NVM_DIR`, `VIRTUAL_ENV`, `CONDA_PREFIX`, `SystemRoot`, `SystemDrive`, `windir`, `ComSpec`, `PATHEXT`, `USERPROFILE`, `HOMEDRIVE`, `HOMEPATH`, `APPDATA`, `LOCALAPPDATA`, `ProgramData`, `ProgramFiles`, `ProgramFiles(x86)`, `CommonProgramFiles`, `OS`, `NUMBER_OF_PROCESSORS`, `PROCESSOR_ARCHITECTURE`, `HTTPS_PROXY`, `HTTP_PROXY`, `NO_PROXY`, `https_proxy`, `http_proxy` — plus `NoDefaultCurrentDirectoryInExePath` on Windows for a check, and what the installer's `ServerLaunch.env` sets for a server. A language server needs nothing beyond the list: its toolchains are named there, so no name was added for servers. A proxy value loses any `user:password@`, and a proxy value that is not text is dropped. It holds no credential, because a check or server runs project code an agent may have written. Either can still read what the person's account can read on disk, and a child a check leaves in the background outlives it.
- **SA-RECON-13** (*chosen here*; user decision of January 2026) `gh_program` and `glab_program` default to the bare names `gh` and `glab`, started from the `PATH` of the person's account. The Setup Assistant does not place them under the application data root (ADR-072 as amended).
- **SA-RECON-08** Ruling R6 (row 662), amended January 2026: the Ordin Host starts coding tasks; the session is granted the worktree place through `StartRun.coding_task_id`, which the Session Supervisor copies from the Ordin Host's `submit_task` and the local adapters put in the MCP Front's `SessionGrant`. The Session Supervisor and the Crew Orchestrator do not call this service.

### Constants (*chosen here* unless cited)

| Constant | Value | Source |
|---|---|---|
| `FETCH_INTERVAL` | 15 minutes; doubled up to 2 hours while the host reports a rate limit | A-36, 2D-4 |
| `MAX_FOLLOWED_REPOSITORIES` | 20 per person | A-36 |
| `WORKTREE_ROOT` | `<app data root>/worktrees/<project_id>/<coding_task_id>/` | ADR-053 |
| `BASE_WORKTREE_ROOT` | `<app data root>/worktrees/<project_id>/base-<coding_task_id>/` | SA-LSP-03 |
| `CHECK_TIMEOUT` | 30 minutes per check command | *assumed here* |
| `CHECK_OUTPUT_MAX` | 1 MiB returned; the rest cut with a line saying so | *assumed here* |
| `GIT_NETWORK_TIMEOUT` | 120 s per fetch or push | *chosen here* |
| `LSP_START_TIMEOUT` | 60 s for `initialize` | *chosen here* |
| `LSP_REQUEST_TIMEOUT` | 10 s per code-intelligence request | *chosen here* |
| `DIAGNOSTICS_SETTLE` | 3 s without a new `publishDiagnostics` before diagnostics are read | *chosen here* |
| `MAX_LANGUAGE_INSTANCES` | 12 server processes at once | *chosen here*; R-37 |
| `EDITOR_LSP_METHODS` | client → server: `initialize`-free; `textDocument/didOpen`, `didChange`, `didClose`, `didSave`, `completion`, `completionItem/resolve`, `signatureHelp`, `hover`, `definition`, `semanticTokens/full` | ADR-056 (completion, signature, resolve) |
| `GH_TIMEOUT` | 120 s per `gh` or `glab` call, and per direct host request (PRJ-DH-6) | *chosen here* |

### Confirmation items bound here

- **C-10** — one `gh` sign-in serves `gh` and git. *Reading:* git does not use `gh` at all: `git2` takes the token from Identity, and `gh` is started with `GH_TOKEN` from the same Identity token, so one sign-in serves both whatever C-10 finds.
- **C-30** — `glab` signs in through the browser and its token serves git. Same reading with `GITLAB_TOKEN`, from Identity and Credentials' `CredentialKind::Gitlab` sign-in (D9).
- **C-32** — IDEs are found and started with a folder or file on macOS and Windows. *Until confirmed*, the detection table below is used, and an IDE whose start fails is dropped from the list with a log entry; *Open in [IDE]* is then not shown for it.
- **C-33** — pinned servers work in a worktree. *Until confirmed* for a language, change review shows no "new problems" line for that language and code-intelligence tools for it return `PROJ_LSP_UNAVAILABLE` (ADR-055's behaviour for a server turned off).

## Public Interface

Error prefix: `PROJ_` for this component's codes; 2C's `CODE_`, `CSET_`, `GHOP_`, `LANG_`.

```rust
pub struct ProjectDeps {
    /// Datastore owner (D4): this crate's tables through `journal.datastore()`; journal entries through `append_entry`.
    pub journal: std::sync::Arc<ordin_journal::Journal>,
    /// To call `tools_changed` for `code`, `github`, `gitlab`, `checks` (McpFront `ToolRegistry`).
    pub tool_registry: std::sync::Arc<dyn ToolRegistry>,
    pub files: std::sync::Arc<FileService>,
    pub rules: std::sync::Arc<ordin_rules::RulesEngine>,
    pub identity: std::sync::Arc<IdentityService>,
    pub installer: std::sync::Arc<dyn ServerInstaller>,
    pub streams: std::sync::Arc<dyn StreamSink>,
    pub settings: tokio::sync::watch::Receiver<ProjectSettings>,
    pub data_root: std::path::PathBuf,
}

pub struct ProjectService { /* private */ }

// ---- originals in repositories (Push Service; ADR-069) ----
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RepositoryOriginChange { pub place_id: PlaceId, pub path: String, pub branch: String,
    pub commit: String, pub author: String, pub committed_at: Timestamp }
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ProjectFetchOutcome { pub place_id: PlaceId, pub branch: String, pub commit: String, pub checked_at: Timestamp, pub changes: Vec<RepositoryOriginChange> }
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RemoteBranchState { pub branch: String, pub commit: String, pub checked_at: Timestamp }
/// Result of the engineer's `push`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PushOutcome { pub commit: String, pub branch: String }

// ---- coding tasks ----
pub struct StartCodingTask {
    pub project_id: ProjectId, pub origin: RunOrigin, pub agent_instance_id: AgentInstanceId,
    pub request: String, pub task_name: String, pub attempt_group_id: Option<AttemptGroupId>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct StartedTask { pub task: CodingTask, pub worktree_place_id: PlaceId }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EntryDecision { Accept, Reject, KeepYours, UseTheAgents }
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DecisionOutcome { Applied { file_version_id: FileVersionId }, Dropped, Conflict { yours: String, agents: String } }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ReviewTask { pub task: CodingTask, pub change_set: Option<ChangeSet>, pub new_problems: Vec<Problem> }
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Problem { pub file: String, pub line: u32, pub severity: String, pub code: Option<String>, pub message: String }

// ---- git views, IDEs, terminal ----
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct StatusEntry { pub path: String, pub status: String }        // "modified", "new", "deleted", "renamed", "conflicted"
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CommitSummary { pub commit: String, pub author: String, pub at: Timestamp, pub subject: String }
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Ide { pub id: String, pub name: String, pub enabled: bool }

impl ProjectService {
    pub const MODULE: &'static str = "projects";
    /// Data Model as `MigrationStep` tuples, versions 1 and 2; the program registers it (SA-RECON-01).
    pub fn migrations() -> ordin_journal::ModuleMigrations;
    pub async fn new(deps: ProjectDeps) -> Result<std::sync::Arc<ProjectService>, ProjectError>;
    /// The provider serving `code`, `github`, `gitlab`, `checks`; the program registers it with the MCP Front.
    pub fn tool_provider(self: &std::sync::Arc<Self>) -> std::sync::Arc<dyn ToolProvider>;
    /// Starts the fetch timer; reconciles settings; removes worktrees of tasks already settled or set aside
    /// (crash recovery).
    pub async fn start(self: &std::sync::Arc<Self>) -> Result<(), ProjectError>;
    pub async fn shutdown(&self);

    // projects
    pub async fn open_project(&self, place_id: PlaceId, workspace_id: WorkspaceId) -> Result<Project, ProjectError>;
    pub async fn close_project(&self, project_id: ProjectId) -> Result<Project, ProjectError>;
    pub async fn project(&self, project_id: ProjectId) -> Result<Project, ProjectError>;
    /// The project not `closed` on a place, if any (Internal Logic 2.5).
    pub async fn project_for_place(&self, place_id: PlaceId) -> Result<Option<Project>, ProjectError>;
    pub async fn set_check_commands(&self, project_id: ProjectId, commands: Vec<String>) -> Result<Project, ProjectError>;

    // originals (ADR-069)
    pub async fn follow_original(&self, place_id: PlaceId, path: &str, branch: &str) -> Result<(), ProjectError>;
    pub async fn unfollow_original(&self, place_id: PlaceId, path: &str, branch: &str) -> Result<(), ProjectError>;
    pub async fn fetch_followed(&self, repo_place: PlaceId, branch: &str) -> Result<ProjectFetchOutcome, ProjectError>;
    /// The program calls it when a workspace opens, with that workspace's repository places.
    pub async fn workspace_opened(&self, repo_places: &[PlaceId]);
    pub fn subscribe_original_changes(&self) -> tokio::sync::broadcast::Receiver<RepositoryOriginChange>;
    pub async fn read_at_commit(&self, repo_place: PlaceId, commit: &str, path: &str) -> Result<Vec<u8>, ProjectError>;
    pub async fn remote_state(&self, place_id: PlaceId, branch: &str) -> Result<RemoteBranchState, ProjectError>;
    pub async fn default_branch(&self, place_id: PlaceId) -> Result<String, ProjectError>;
    /// Lower-case names of the languages of the workspace's open projects (Internal Logic 2.4; ADR-024).
    pub async fn workspace_languages(&self, workspace_id: WorkspaceId) -> Result<Vec<String>, ProjectError>;

    // coding tasks and change review (ADR-053, ADR-054)
    pub async fn start_coding_task(&self, req: StartCodingTask) -> Result<StartedTask, ProjectError>;
    pub async fn end_coding_run(&self, task: CodingTaskId, run_id: RunId) -> Result<ChangeSet, ProjectError>;
    pub async fn review(&self, project_id: ProjectId) -> Result<Vec<ReviewTask>, ProjectError>;
    pub async fn decide_entry(&self, entry: ChangeSetEntryId, decision: EntryDecision) -> Result<DecisionOutcome, ProjectError>;
    pub async fn keep_attempt(&self, task: CodingTaskId) -> Result<(), ProjectError>;
    pub async fn run_check(&self, project_id: ProjectId, task: Option<CodingTaskId>, command: &str,
                           origin: CommandOrigin) -> Result<ProjectCheckResult, ProjectError>;

    // engineer's git
    pub async fn status(&self, project_id: ProjectId) -> Result<Vec<StatusEntry>, ProjectError>;
    pub async fn diff(&self, project_id: ProjectId, path: Option<&str>) -> Result<String, ProjectError>;
    pub async fn history(&self, project_id: ProjectId, path: Option<&str>, limit: u32) -> Result<Vec<CommitSummary>, ProjectError>;
    pub async fn branches(&self, project_id: ProjectId) -> Result<Vec<String>, ProjectError>;
    pub async fn create_branch(&self, project_id: ProjectId, name: &str) -> Result<(), ProjectError>;
    pub async fn switch_branch(&self, project_id: ProjectId, name: &str) -> Result<(), ProjectError>;
    pub async fn commit(&self, project_id: ProjectId, message: &str, terminal: Option<StreamId>) -> Result<CommitSummary, ProjectError>;
    pub async fn push(&self, project_id: ProjectId, terminal: Option<StreamId>) -> Result<PushOutcome, ProjectError>;
    pub async fn save_file(&self, project_id: ProjectId, path: &str, text: String, expected_hash: Option<Sha256Hex>) -> Result<FileVersionId, ProjectError>;

    // GitHub / GitLab approval settings (ADR-023)
    pub async fn git_host_settings(&self, project_id: ProjectId) -> Result<Vec<GithubOperationSetting>, ProjectError>;
    pub async fn set_git_host_approval(&self, project_id: ProjectId, kind: &str, approval_required: bool) -> Result<GithubOperationSetting, ProjectError>;

    // language servers (ADR-055, ADR-056)
    pub async fn language_plugins(&self) -> Result<Vec<LanguagePlugin>, ProjectError>;
    pub async fn configure_language(&self, language: &str, chosen_server: Option<String>, enabled: bool,
                                    server_settings: serde_json::Value) -> Result<LanguagePlugin, ProjectError>;
    pub async fn restart_language_server(&self, language: &str) -> Result<(), ProjectError>;
    pub async fn editor_open(&self, project_id: ProjectId, path: &str) -> Result<EditorSession, ProjectError>;
    pub async fn lsp_send(&self, session: StreamId, message: serde_json::Value) -> Result<(), ProjectError>;
    pub async fn editor_close(&self, session: StreamId);

    // IDEs and terminal
    pub async fn ides(&self) -> Result<Vec<Ide>, ProjectError>;
    pub async fn set_ide_enabled(&self, ide_id: &str, enabled: bool) -> Result<(), ProjectError>;
    pub async fn language_servers_answer(&self, project_id: ProjectId) -> Result<Option<bool>, ProjectError>;
    pub async fn answer_language_servers(&self, project_id: ProjectId, allowed: bool) -> Result<(), ProjectError>;
    pub async fn open_in_ide(&self, project_id: ProjectId, ide_id: &str, path: Option<&str>) -> Result<(), ProjectError>;
    pub async fn terminal_open(&self, project_id: ProjectId, cols: u16, rows: u16) -> Result<StreamId, ProjectError>;
    pub async fn terminal_input(&self, terminal: StreamId, bytes: Vec<u8>) -> Result<(), ProjectError>;
    pub async fn terminal_resize(&self, terminal: StreamId, cols: u16, rows: u16) -> Result<(), ProjectError>;
    pub async fn terminal_close(&self, terminal: StreamId);
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct EditorSession { pub stream: StreamId, pub language: Option<String>, pub server_line: String, pub asks_to_start_servers: bool }
```

### Repository hosts in process (`GithubAccess`; reconciliation rows 646–648, 653–654)

One trait, owned here and implemented by `ProjectService`, serves every in-process call to GitHub and GitLab; the Catalogue Service, Push Service, Handover Service and Ordin Host import it instead of restating their own. Every method runs `gh api` (GitHub) or `glab api` (GitLab) with the token from Identity, as Internal Logic 8.3 does for the tools (Internal Logic 14). This service opens no approval and no external action for these calls: the caller that decided the write records it (the Push Service with `PullRequestOpened`, the Handover Service with `HandoverWritten`).

```rust
/// A secret value: `expose()` is the one accessor; `Debug` prints `GitToken(***)`; never logged or stored.
pub struct GitToken(/* private */ String);
impl GitToken { pub fn expose(&self) -> &str; }
pub struct GitCredential { pub username: String, pub token: GitToken }   // GitHub "x-access-token", GitLab "oauth2"

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepoPermission { None, Read, Triage, Write, Maintain, Admin }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PullRequestState { Open, Closed, Merged }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewDecision { Pending, ChangesRequested, Approved }
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ReviewComment { pub reviewer: String, pub body: String, pub at: Timestamp }
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PullRequestView {
    pub number: u64, pub state: PullRequestState, pub review: ReviewDecision,
    pub change_requests: Vec<ReviewComment>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merge_commit: Option<String>,
    pub head: String, pub base: String, pub url: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
/// 2C domain `PullRequestRef { number, url, state }` is used as is (no type of this name is defined here).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct BranchReviewRules { pub review_required: bool, pub code_owner_review_required: bool, pub required_approvals: u32 }
pub struct OpenPullRequest { pub host: String, pub repository: String, pub head: String, pub base: String,
                             pub title: String, pub body: String, pub labels: Vec<String>, pub reviewers: Vec<String> }
pub struct BranchWithFiles { pub host: String, pub repository: String, pub base: String, pub branch: String,
                             pub message: String, pub files: Vec<(String /* repository path */, Vec<u8>)> }
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ReviewRequest { pub host: String, pub repository: String, pub number: u64, pub head: String }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewVerdict { Approve, RequestChanges }
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct GithubPerson { pub login: String, pub name: Option<String>, pub email: Option<String> }
/// A folder of a remote repository; `folder` is relative to the repository root, empty for the root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RepoFolderRef { pub host: String, pub repository: String, pub folder: String }
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RepoFile { pub name: String, pub last_changed_by: String, pub last_changed_at: Timestamp, pub commit: String }

#[derive(Debug, Clone, thiserror::Error)]
pub enum GithubError {
    #[error("GH_SIGN_IN_NEEDED")] SignInNeeded,
    #[error("GH_NOT_FOUND")] NotFound,                       // not found or no access
    #[error("GH_RATE_LIMITED")] RateLimited { retry_after_s: u32 },
    #[error("GH_UNREACHABLE")] Unreachable,
    #[error("GH_CONFLICT")] Conflict { current_sha: String }, // update_file with a stale sha
    #[error("GH_HOST_NOT_SUPPORTED")] HostNotSupported,      // a host that is neither GitHub nor the company's GitLab
    #[error("GH_FAILED")] Other(String),                     // the tool's first error line, no token
}
impl GithubError { pub fn code(&self) -> &'static str; pub fn retryable(&self) -> bool; }

#[async_trait::async_trait]
pub trait GithubAccess: Send + Sync {
    // credentials (Catalogue Service, Push Service: git2 fetch and push of their own clones)
    async fn git_credentials(&self, host: &str) -> Result<GitCredential, GithubError>;
    // repository facts (Catalogue Service, Handover Service)
    async fn repository_permission(&self, host: &str, repository: &str) -> Result<RepoPermission, GithubError>;
    async fn default_branch(&self, host: &str, repository: &str) -> Result<String, GithubError>;
    async fn commit_verified(&self, host: &str, repository: &str, sha: &str) -> Result<bool, GithubError>;
    async fn branch_review_rules(&self, host: &str, repository: &str, branch: &str) -> Result<BranchReviewRules, GithubError>;
    // pull requests (Catalogue Service, Push Service, Handover Service)
    async fn pull_request(&self, host: &str, repository: &str, number: u64) -> Result<PullRequestView, GithubError>;
    /// Returns the 2C `PullRequestRef` with `state = Open`.
    async fn open_pull_request(&self, req: OpenPullRequest) -> Result<PullRequestRef, GithubError>;
    /// The open or most recent pull request whose head is `head`; `None` when there is none (Push Service recovery).
    async fn pull_request_for_branch(&self, host: &str, repository: &str, head: &str) -> Result<Option<PullRequestRef>, GithubError>;
    async fn create_branch_with_files(&self, req: BranchWithFiles) -> Result<String /* commit */, GithubError>;
    async fn review_requests(&self, label: &str) -> Result<Vec<ReviewRequest>, GithubError>;
    async fn review(&self, host: &str, repository: &str, number: u64, verdict: ReviewVerdict, body: &str) -> Result<(), GithubError>;
    async fn merge(&self, host: &str, repository: &str, number: u64) -> Result<bool /* merged */, GithubError>;
    async fn close(&self, host: &str, repository: &str, number: u64) -> Result<(), GithubError>;
    async fn reviewers(&self, host: &str, repository: &str, query: &str) -> Result<Vec<GithubPerson>, GithubError>;
    // files on a branch without a local clone (Handover Service; Ordin Host X-15, GitHub and GitLab)
    async fn file_at(&self, host: &str, repository: &str, git_ref: &str, path: &str) -> Result<(Vec<u8>, String /* blob sha */), GithubError>;
    async fn update_file(&self, host: &str, repository: &str, branch: &str, path: &str, bytes: Vec<u8>,
                         expected_sha: &str, message: &str) -> Result<String /* commit */, GithubError>;
    async fn list_files(&self, folder: &RepoFolderRef, glob: &str) -> Result<Vec<RepoFile>, GithubError>;
    async fn read_file(&self, folder: &RepoFolderRef, name: &str) -> Result<(Vec<u8>, String /* commit */), GithubError>;
    async fn file_last_commit(&self, folder: &RepoFolderRef, name: &str) -> Result<String, GithubError>;
}
impl GithubAccess for ProjectService { /* Internal Logic 14 */ }
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ProjectCheckResult { pub command: String, pub exit_code: Option<i32>, pub output: String, pub truncated: bool, pub elapsed_ms: u64 }

#[derive(Debug, Clone, thiserror::Error)]
pub enum ProjectError {
    #[error("PROJ_NOT_FOUND")] NotFound,
    #[error("PROJ_NOT_A_REPOSITORY")] NotARepository,
    #[error("PROJ_PLACE_ALREADY_OPEN")] PlaceAlreadyOpen,
    #[error("PROJ_SIGN_IN_NEEDED")] SignInNeeded,
    #[error("PROJ_REMOTE_UNREACHABLE")] RemoteUnreachable,
    #[error("PROJ_RATE_LIMITED")] RateLimited,
    #[error("PROJ_ORIGIN_CHANGED")] OriginChanged { remote_commit: String },
    #[error("PROJ_PUSH_REFUSED")] PushRefused,
    #[error("PROJ_NOTHING_TO_COMMIT")] NothingToCommit,
    #[error("PROJ_UNDECIDED_CHANGES")] UndecidedChanges,
    #[error("PROJ_BRANCH_EXISTS")] BranchExists,
    #[error("PROJ_WORKING_COPY_DIRTY")] WorkingCopyDirty,
    #[error("PROJ_TOO_MANY_ATTEMPTS")] TooManyAttempts,
    #[error("PROJ_TASK_NOT_FOUND")] TaskNotFound,
    #[error("PROJ_TASK_STATE_INVALID")] TaskStateInvalid,
    #[error("PROJ_WORKTREE_FAILED")] WorktreeFailed,
    #[error("PROJ_ENTRY_NOT_FOUND")] EntryNotFound,
    #[error("PROJ_DECISION_INVALID")] DecisionInvalid,
    #[error("PROJ_CHECK_DENIED")] CheckDenied { reason: String },
    #[error("PROJ_CHECK_TIMEOUT")] CheckTimeout,
    #[error("PROJ_LSP_UNAVAILABLE")] LspUnavailable,
    #[error("PROJ_LSP_METHOD_NOT_ALLOWED")] LspMethodNotAllowed,
    #[error("PROJ_SERVER_INSTALL_FAILED")] ServerInstallFailed,
    #[error("PROJ_IDE_NOT_FOUND")] IdeNotFound,
    #[error("PROJ_IDE_START_FAILED")] IdeStartFailed,
    #[error("PROJ_TERMINAL_FAILED")] TerminalFailed,
    #[error("PROJ_GIT_FAILED")] GitFailed,
    #[error("PROJ_FILES_FAILED")] FilesFailed,
    #[error("PROJ_TOO_MANY_FOLLOWED")] TooManyFollowed,
    #[error("PROJ_DATASTORE_UNAVAILABLE")] DatastoreUnavailable,
    #[error("{0}")] Invalid(&'static str),   // CODE_*, CSET_*, GHOP_*, LANG_*, PROJ_CHECKS_INVALID, PROJ_BRANCH_MISMATCH
}
impl ProjectError { pub fn code(&self) -> &'static str; pub fn retryable(&self) -> bool; }
```

### Callers of the public interface (reconciliation §3)

| Item | Called by |
|---|---|
| `open_project`, `close_project` | program (on the Workspace Service's journal entry `source_link_added` of kind `git_repository_folder`, and on its removal); Service API `projects.open`, `projects.close` |
| `workspace_opened` | program, when the Workspace Service's `opened()` reports a workspace |
| `set_check_commands` | Service API `projects.set_check_commands`, from the project's settings screen (SA-CLOSE-03) |
| `start_coding_task` | Ordin Host, when it hands a coding task to an agent (`delegate` with `code_in`, ADR-053); the returned task's id reaches the session as `StartRun.coding_task_id`, through which the session is granted the worktree place |
| `project_for_place` | Ordin Host (`delegate` with `code_in`) |
| `end_coding_run` | program, from its `SupervisorHost::run_ended` (SessionSupervisor.md Internal Logic 6) |
| `review` | Service API `projects.review` (failing tests and new problems as a shortfall, ADR-054) |
| `follow_original`, `unfollow_original`, `subscribe_original_changes`, `read_at_commit`, `remote_state`, `default_branch(place)` | Push Service |
| `workspace_languages` | program, filling the Package Catalogue's and the Resolver and Compiler's workspace languages |
| `GithubAccess` (every method) | Catalogue Service, Push Service, Handover Service, Ordin Host (`list_files`, `read_file`, `file_last_commit`), Team Knowledge Service (`git_credentials`, `repository_permission`, `branch_review_rules`, through the program's implementation of its `TeamRepos`; amended January 2026, ADR-103) |
| `tool_provider()` (MCP servers `code`, `github`, `gitlab`, `checks`) | the program registers it on the MCP Front |
| `migrations()` | the program, with the Journal's `MigrationRegistry` |
| Service API commands below | Service API catalogue (screens) |

### MCP servers served (registered with the MCP Front; names *chosen here* except `code`, SA-NAME-04)

| Server | Tool | Arguments (JSON, `deny_unknown_fields`) | Offered to |
|---|---|---|---|
| `code` | `definition`, `references`, `hover` | `{ "path": string (relative to the worktree), "line": u32 (0-based), "character": u32 }` | sessions on a coding task (`coding_task_id` set) |
| `code` | `symbols` | `{ "path": string? }` (absent = the workspace's symbols, `query` empty) | same |
| `code` | `diagnostics` | `{ "path": string? }` | same |
| `github` | `gh` | `{ "args": [string] }` (1–64 items, each ≤ 4,000 chars; one of the fixed forms of SA-RECON-10) | sessions in a workspace linking a GitHub repository, when the package declares it (SA-RECON-10) |
| `gitlab` | `glab` | `{ "args": [string] }` | as `github`, for GitLab |
| `checks` | `run_check` | `{ "command": string (1–1,000) }` | sessions on a coding task |

The MCP Front's Rules Engine decision precedes every call, including the kind classification of `gh`/`glab` arguments (ADR-023) and the check-command policy (ADR-021: commands that commit, push, deploy, publish or change a shared database are refused).

### Service API commands (*chosen here*; screens: Code group, *Changes waiting*, editor, terminal, Settings › Code)

`projects.open`, `projects.close`, `projects.status`, `projects.diff`, `projects.history`, `projects.branches`, `projects.create_branch`, `projects.switch_branch`, `projects.commit`, `projects.push`, `projects.save_file`, `projects.review`, `projects.decide_entry`, `projects.keep_attempt`, `projects.run_check`, `projects.git_host_settings`, `projects.set_git_host_approval`, `projects.language_plugins`, `projects.configure_language`, `projects.restart_language_server`, `projects.editor_open`, `projects.lsp_send`, `projects.editor_close`, `projects.ides`, `projects.set_ide_enabled`, `projects.language_servers_answer`, `projects.answer_language_servers`, `projects.open_in_ide`, `projects.terminal_open`, `projects.terminal_input`, `projects.terminal_resize`, `projects.terminal_close`, `projects.check_now` (`fetch_followed` for one original), `projects.set_check_commands` (`set_check_commands`, the project settings screen; scope `Any`, SA-CLOSE-03). These are the catalogue's names (R1); the engineer's commit is `projects.commit` then `projects.push`, with no approval card. Inputs and results are the method parameters and return types above. `terminal_*` and `lsp_send` are desktop-only (their bytes travel on the `StreamSink`, never as journalled events; *assumed here*: the personal server offers no terminal over the Remote API in the first release).

### Example

```rust
let started = projects.start_coding_task(StartCodingTask {
    project_id, origin: RunOrigin::Task { task_id }, agent_instance_id: coder,
    request: "Add retry to the rates client".into(), task_name: "rates-retry".into(), attempt_group_id: None,
}).await?;
// CodingTask { branch: "ordin/rates-retry", base_branch: "main", base_commit: "a1b2c3…(40 hex)",
//   worktree_path: "/Users/asha/Library/Application Support/ordin/worktrees/0192…/0192…", state: Working, .. }

let cs = projects.end_coding_run(started.task.id, run_id).await?;
// ChangeSet { entries: [ChangeSetEntry { file: "src/rates.rs", hunk: "@@ -40,6 +40,14 @@ …", state: Pending }], state: InReview }

let outcome = projects.decide_entry(cs.entries[0].id, EntryDecision::Accept).await?;
// DecisionOutcome::Applied { file_version_id }  — or Conflict { yours, agents } when the engineer changed the same lines
```

`code.definition` call from a session: `{"path":"src/rates.rs","line":41,"character":12}` → `{"locations":[{"path":"src/http.rs","line":88,"character":4}]}`.

## Internal Logic

### 1. Start

1. The program has registered `tool_provider()` with the MCP Front before `start`; nothing is registered here.
2. Reconcile language plugins and git-host settings with the current `ProjectSettings` (steps 9.1, 8.1) and subscribe to changes.
3. Crash recovery: tasks `settled` or `set_aside` whose worktree folder still exists → remove worktree and branch (step 5.8); tasks `working` whose run ended while ordin was closed stay `working` until the program calls `end_coding_run` from `SupervisorHost::run_ended` (Interaction).
4. Run the start fetch of every followed original (step 4) and start the `FETCH_INTERVAL` timer.

### 2. Projects

1. `open_project(place, workspace)`: `files.place` (kind `persons_folder`); detect git with `git2::Repository::open` (no repository → a project with `is_git_repository = false`, still usable by the editor); a non-closed project on the place → `PROJ_PLACE_ALREADY_OPEN`; `current_branch` from `HEAD` (detached → the short commit id); `check_commands` starts empty (no checks until the engineer sets them, SA-CLOSE-03); insert `opened`; `files.watch([place])`; `tool_registry.tools_changed` for `github` and `gitlab` (the workspace's offer may change); when `files.coverage(&[place])` reports `indexed == total`, set `indexed` (the File Service indexes it, 02:762 "indexes its files for the tree and search"); checked after each `PlaceChange` batch for the place, at most once a minute.
2. Watch the engineer's working copy: subscribe to `PlaceChange` for open projects; a change with `by_ordin = false` to a file with a pending change-set entry marks the entry for conflict checking at decision time (ADR-052).
3. `close_project`: `closed`; stop the project's editor language-server instances; no `files.unwatch` call is made here: this service has no edge that can ask whether a workspace holds the place, a project's place is held by the workspace link that opened it, and the Workspace Service unwatches a place no workspace holds (WorkspaceService.md, link removal, step 3); `tool_registry.tools_changed` for `github` and `gitlab`.
4. `workspace_languages(workspace_id)`: for each project of the workspace not `closed`, test its folder root for marker files: `go.mod` → `go`; `Cargo.toml` → `rust`; `pom.xml`, `build.gradle` or `build.gradle.kts` → `java`; `tsconfig.json` → `typescript` (*chosen here*: the four first languages of ADR-024 and ADR-056). Return the distinct names sorted; no project → empty list.
5. `project_for_place(place_id)`: select the project on `place_id` whose state is not `closed` (at most one, step 1); none → `Ok(None)`. A store error → `PROJ_DATASTORE_UNAVAILABLE`.
6. `set_check_commands(project_id, commands)` (Service API `projects.set_check_commands`, SA-CLOSE-03): project unknown or `closed` → `PROJ_NOT_FOUND`; each command trimmed, empty ones dropped, duplicates removed keeping the first; more than 20, or one over 1000 chars → `PROJ_CHECKS_INVALID` and nothing stored; store the list as a JSON array in `projects.check_commands` (an empty list clears the checks); a store error → `PROJ_DATASTORE_UNAVAILABLE`; journal `check_commands_set {project_id, count}` (the commands themselves are not journalled); return the updated `Project`.

### 3. Credentials and remotes

1. Remote host from `origin`'s configured URL: `github.com` → `CredentialKind::Github`, whether the URL is `https://github.com/…` or one of the two GitHub SSH addresses `git@github.com:<owner>/<name>[.git]` and `ssh://git@github.com/<owner>/<name>[.git]` (SA-CLOSE-01 widened (amended January 2026; user decision; Approved by the user January 2026); no other SSH user, host or port is accepted, and every other SSH address stays `PROJ_REMOTE_UNREACHABLE`); `settings.gitlab_host` or `gitlab.com` → `CredentialKind::Gitlab` (D9; SA-CLOSE-01); other hosts → `PROJ_REMOTE_UNREACHABLE` with log `unsupported_host` (*assumed here*: ADR-051 names GitHub and GitLab only). The host is read from an `https://` URL's authority, which ends at the first `/`, `?` or `#`; more than one `@`, a backslash, a space or control character, a host of anything but letters, digits, `.` and `-`, or a port that is not a number gives no host. The configured URL only chooses the sign-in: before any network operation, both URLs of the opened remote (`Remote::url` and `Remote::pushurl`, which carry `url.*.insteadOf`, `pushInsteadOf` and `remote.origin.pushurl`) must be `https://` on that same host, else `PROJ_REMOTE_UNREACHABLE` with log `unsupported_host` and no connection is made.
2. `git2::RemoteCallbacks::credentials` returns `Cred::userpass_plaintext("x-access-token", token)` for GitHub (`oauth2` user for GitLab), only when the URL the callback is given is `https://` on the host of step 1; any other URL gets an error and no token, which reaches the caller as `PROJ_REMOTE_UNREACHABLE`. The token comes from `identity.access_token(kind, None)` per operation (`token.expose_secret()`) and is dropped after it; `CRED_SIGN_IN_REQUIRED` → `PROJ_SIGN_IN_NEEDED`, any other `CredError` → `PROJ_REMOTE_UNREACHABLE` when retryable, else `PROJ_GIT_FAILED`. HTTPS only; SSH remotes → `PROJ_REMOTE_UNREACHABLE` (*assumed here*: keys are not in ordin's keychain model).
3. Network operations run on a blocking thread with `GIT_NETWORK_TIMEOUT`; an HTTP 403/429 with a rate-limit header → `PROJ_RATE_LIMITED`.

### 4. Originals in repositories (ADR-069, A-36)

1. `follow_original(place, path, branch)`: at most `MAX_FOLLOWED_REPOSITORIES` distinct places (else `PROJ_TOO_MANY_FOLLOWED`); insert `followed_originals`; the first fetch records the current blob id of the path as `last_blob`.
2. Triggers: `workspace_opened(places)`, start, every `FETCH_INTERVAL` (per repository, doubled while rate-limited, reset after a success), `projects.check_now`.
3. `fetch_followed(place, branch)`: fetch only `refs/heads/<branch>:refs/remotes/origin/<branch>` (no checkout, no change to the working copy or `HEAD`); set `last_checked_at` (shown as "Last checked GitHub at 10:15", 11 §5.6) or `last_error`.
4. For each followed path on that branch: blob id at the new remote tip ≠ `last_blob` → find the newest commit between the previous tip and the new tip that touched the path (`git2` revwalk, first-parent) → `RepositoryOriginChange { commit, author (name), committed_at }`; broadcast it; update `last_blob`, `last_commit`. A commit on another branch changes no copy (ADR-069).
5. `read_at_commit`: the blob at `<commit>:<path>` from the object store, never the working copy (02:761 "without changing the person's working copy"). The Push Service calls it to remake copies of a Git original.
6. `remote_state`: fetch as step 3 and return the tip; `default_branch`: the remote `HEAD` symbolic ref after a fetch, else `main`.
7. This service does not commit or push changes to Git originals: the Push Service does that itself after the person's approval (ruling R12, ADR-029), taking its credential from `GithubAccess::git_credentials`. This service commits only inside coding-task worktrees and the engineer's own `commit` and `push` (section 10).

### 5. Coding tasks and worktrees (ADR-053)

1. `start_coding_task`: project must be a git repository; `request` 1–4000 (`CODE_REQUEST_INVALID`); `task_name` slugged to `[a-z0-9-]{1,100}` (lower-case, other characters to `-`, collapsed); branch `ordin/<slug>`; an existing branch of that name → append `-2`, `-3` … (`CODE_BRANCH_INVALID` if still invalid).
2. Attempts: with `attempt_group_id`, the group's tasks counted; ≥ `settings.max_attempts` → `PROJ_TOO_MANY_ATTEMPTS`. A group is valid only with ≥ 2 tasks once the second starts (`CODE_GROUP_TOO_SMALL` checked when `keep_attempt` is called on a one-task group).
3. Base: the engineer's current branch and its `HEAD` commit (`base_branch`, `base_commit`, 40 hex).
4. Create the branch at `base_commit`, then `Repository::worktree(<task id>, WORKTREE_ROOT, opts.reference(branch))`; the path must be under the data root (`CODE_WORKTREE_OUTSIDE_ROOT`). Failure → `PROJ_WORKTREE_FAILED` and the branch is deleted again.
5. `files.add_place(kind = coding_task_worktree, friendly_name = branch)` → `worktree_place_id`; the session whose `StartRun.coding_task_id` is this task is granted this place, read and change, as its only place in the repository (SA-RECON-08). Insert the task `working`; journal `coding_task_started {task_id, project_id, branch}`.
6. `end_coding_run(task, run_id)`: `working` → `ready_for_review` only if the worktree differs from `base_commit` (else the task is `settled` and cleaned up, and `end_coding_run` returns a `ChangeSet` with a new id, no entries and state `settled`; that value is never stored, so no `ChangeSet` row exists for the task). Diff: `git2` diff of `base_commit`'s tree to the worktree's working directory including untracked files, binary files listed as one entry with the hunk `Binary file changed` (cannot be accepted partially); one `ChangeSetEntry` per file per hunk, each hunk text ≤ 1 MiB (`CSET_HUNK_TOO_LARGE` → that file becomes one entry "too large to review here" that can only be accepted or rejected whole). For each binary or too-large entry, `content_hash` records the SHA-256 of the file's bytes, read as step 11.2 reads them; a file that cannot be read so at this moment gets none, and the entry can then only be rejected. Insert the change set `in_review` (`CSET_DUPLICATE` guards one per task). Then step 6.
7. Test outcome: when the project has check commands, run them in the worktree (step 7) with origin `Run`; `test_outcome = Passed` when every exit code is 0, else `Failed`. With none set (SA-CLOSE-03) no check runs and `test_outcome` stays `None` (the screens show "No checks set").
8. Cleanup on `settled` or `set_aside`: `files.remove_place`, prune the worktree (git2 `Worktree::prune` with valid and working-tree flags), delete the local branch, delete the base worktree if any. Journal `coding_task_removed`.

### 6. New problems (ADR-054, SA-LSP-03)

1. For each language with an enabled server among the changed files: start (or reuse) the task's instance on the worktree and a transient instance on a read-only worktree at the merge base (`BASE_WORKTREE_ROOT`, detached `HEAD`); open the changed files in both; wait `DIAGNOSTICS_SETTLE`; collect diagnostics.
2. A task diagnostic is *new* when no base diagnostic has the same file path, code (message when no code) and severity within the same enclosing symbol (from `textDocument/documentSymbol`, innermost range containing the diagnostic's start). Store them; `new_problems` = their count. Stop the base instance and remove the base worktree. `problems_unchecked` is true when a changed file has a language that was not confirmed for worktrees (C-33), or whose server failed or may not run (SA-RECON-11): the screens must then not say there are no new problems.
3. A task with failing tests or new problems is a shortfall shown to the person, never as done (ADR-054): `review` returns both, read through Service API `projects.review` (Interaction).

### 7. Check commands (ADR-021, ADR-053)

1. Every command takes one path: the agent's tool `checks.run_check` (the MCP Front's `decide_tool_call` decides on the tool and does not read the command, so that decision is not this one; origin `Run { run_id, agent_instance_id }` from the call's context), the person, and checks this service runs for a task (step 5.7). A closed project → `PROJ_NOT_FOUND`, for all three. Then `rules.decide_command(CommandRequest { workspace_id, origin, command, working_dir, declared_check })` with `declared_check` true when `command` is in the project's `check_commands`, so the authority (D.5.3), the agent tool policy (D.5.4) and agent policy approval apply to every command an agent runs; `RulesOutcome.decision` deny → `PROJ_CHECK_DENIED { reason }`; ask → `rules.wait_for_approval(approval_id, Some(now + CHECK_TIMEOUT))`: `Approved` runs it, `Rejected` or `Expired` → `PROJ_CHECK_DENIED`, `Pending` (deadline reached) → `PROJ_CHECK_TIMEOUT`.
2. Run in the task's worktree (or the project folder for the person without a task) with the platform shell as an argument list (`/bin/sh -c <command>`; Windows `cmd.exe /d /s /c <command>`), environment built from the list of SA-RECON-12, so cleared of credential variables (`GH_TOKEN`, `GITHUB_TOKEN`, `GITLAB_TOKEN`, `ANTHROPIC_API_KEY` and 2D-1c's list), `CHECK_TIMEOUT` (kill the process tree → `PROJ_CHECK_TIMEOUT`), output captured up to `CHECK_OUTPUT_MAX`.
3. Output goes to the agent or to the conversation (11 §5.11), never to the engineer's terminal (ADR-022). Journal `check_run {project_id, task_id?, exit_code, elapsed_ms}` without the output (07 *Logging*: no tool output in logs; the journal keeps the digest).

### 8. GitHub and GitLab tools and approval settings (ADR-023, ADR-051)

1. Settings rows: on start and on each profile change, ensure one row per (project, kind) for each SA-GH-01 kind: `is_write = kind != "read"`; default `approval_required = is_write`; a kind in `always_approved_kinds` is forced to `approval_required = true, set_by = organisation_profile` (04:139). Push each project's rows to `rules.replace_git_host_settings(project.place_id, rows as GitHostSetting { kind: operation_kind, approval_required })`, also after each engineer's change.
2. `set_git_host_approval(project, kind, false)` for a kind in the ceiling → `GHOP_ABOVE_CEILING`; `read` cannot be set to require approval (*assumed here*; SA-GH-01 "Reads never need approval"): `set_git_host_approval(project, "read", true)` names no error code, changes nothing, journals nothing and returns the existing `read` row. Journal `git_host_approval_set {project_id, kind, approval_required}`.
3. Tool `github.gh` (after the MCP Front's decision): refuse a call off the fixed list and, for a write form, take `decide_command` first (SA-RECON-10); then run `gh` (installed by the Setup Assistant) with the arguments as an argument list in the task worktree or the project folder, `GH_TOKEN` from Identity, `GH_PROMPT_DISABLED=1`, `NO_COLOR=1`, `GH_TIMEOUT`; output (≤ 1 MiB) returned as the tool result. `gitlab.glab` the same with `GITLAB_TOKEN` and `GITLAB_HOST`. Log `git_host_call {server, exit_code}` (no arguments; SA-RECON-07).

### 9. Language plug-ins and the editor (ADR-024, ADR-055, ADR-056)

1. Reconcile `language_plugins` with `settings.language_servers`: new languages `available`; `approved_servers` and `default_server` updated; a `chosen_server` no longer approved is cleared (`LANG_SERVER_NOT_APPROVED` guards writes); languages withdrawn from the profile → `removed`.
2. `configure_language`: `server_settings` must be a JSON object ≤ 64 KiB (`LANG_SETTINGS_INVALID`; "invalid JSON is refused and nothing is saved", ADR-055); `available → added`; running instances of the language get `workspace/didChangeConfiguration` with the settings, or are stopped when `enabled = false` (highlighting stays in the editor). Journal `language_configured {language, enabled}`.
3. Start an instance (first file of the language opened, or a task needing it), only after the person's yes on the repository (SA-RECON-11): `installer.ensure(language, pin)` (first use: `added → installed`; failure → `PROJ_SERVER_INSTALL_FAILED`, the editor shows "highlighted · no language server"); spawn with stdio pipes, cwd the project folder or worktree, cleared credential variables; `initialize` with `rootUri`, `initializationOptions` = settings, within `LSP_START_TIMEOUT`; `initialized`. Instances: one per (project, language) for the editor, one per (coding task, language), the transient base instance; at most `MAX_LANGUAGE_INSTANCES` (the least recently used editor instance is stopped first).
4. Framing: `Content-Length: N\r\n\r\n` + N bytes of UTF-8 JSON, both ways; a malformed frame from a server kills that instance (restart on next use, `language_server_crashed` logged).
5. `editor_open(project, path)`: returns a `StreamId`; the line "Go · gopls · Running" or "highlighted · no language server" (ADR-055). `lsp_send(stream, message)`: only `EDITOR_LSP_METHODS` pass (else `PROJ_LSP_METHOD_NOT_ALLOWED`); document URIs must be inside the project folder, and a message naming a document outside it is refused with `PROJ_LSP_METHOD_NOT_ALLOWED` (the code of the method check, since the Error Table has no code of its own for the document check); ids are remapped per editor session so several editors share one instance. Server responses and `publishDiagnostics`, `semanticTokens` go back through `StreamSink` as `Lsp`. Server-to-client requests other than `workspace/configuration` (answered with the settings) are answered with an empty result.
6. Code-intelligence tools: map `path` (relative, no `..`) to the task worktree's URI, send `textDocument/definition`, `references` (`includeDeclaration: false`), `hover`, `documentSymbol` / `workspace/symbol`, or return the last `publishDiagnostics` for the path; results mapped to worktree-relative paths; locations outside the worktree are dropped. `LSP_REQUEST_TIMEOUT` → tool error `PROJ_LSP_UNAVAILABLE`. Tools only read (ADR-054).
7. `save_file(project, path, text, expected_hash)`: `files.write_version(origin Person)` into the working copy (ADR-056 "through the File Service, as a new version"); `FILE_CHANGED_MEANWHILE` → `PROJ_FILES_FAILED` with the editor keeping the unsaved text. The file then shows in *Changes waiting* as the engineer's own change (status from step 10).

### 10. Engineer's git views, commit and push

1. `status`: git2 status of the working copy (untracked included, ignored excluded). `diff`: unified diff of the working copy against `HEAD`, for one path or all. `history`: revwalk from `HEAD`, path-filtered, ≤ 200. `branches`: local branches except `ordin/*`. `create_branch` (exists → `PROJ_BRANCH_EXISTS`), `switch_branch` (uncommitted changes that the switch would overwrite → `PROJ_WORKING_COPY_DIRTY`).
2. `commit(project, message)`: refused while any change-set entry of the project is `pending` (`PROJ_UNDECIDED_CHANGES`; 11 §5.11 "Commit is available once every change waiting has been decided"); stage every change in the working copy (the accepted entries and the engineer's own edits), commit with the repository's `user.name`/`user.email`; nothing staged → `PROJ_NOTHING_TO_COMMIT`. `push`: push the current branch without force; rejected → `PROJ_PUSH_REFUSED` (the commit stays local, 03:256 error posture).
3. Reading taken on "Commit, Push and Show history run in the engineer's terminal" (11 §5.11) with in-process git (05:34): when `terminal` is given, ordin writes into that terminal's stream the equivalent command line (`git commit -m "…"`, `git push origin main`, `git log -- <file>`) and the outcome lines ordin produced, marked as written by ordin; no shell runs them and the person's shell session is not used (HLD disagreement recorded). These writes are the engineer's own actions, not an agent's, and are not journalled beyond `git_committed` / `git_pushed` with ids.

### 11. Change review decisions (ADR-053, 11 §5.11)

1. `decide_entry(entry, Reject)` → `rejected`; the engineer's working copy is untouched.
2. `Accept` (an entry that deletes a whole file is accepted by the same step and leaves an empty file in the working copy, because the only write here is `files.write_version`, which has no removal): ancestor = the file at `base_commit`; theirs = ancestor with this hunk applied (in-crate unified-hunk application; a hunk that does not apply to the ancestor → `PROJ_DECISION_INVALID`), or for a binary or too-large entry the file's bytes in the worktree, read once through `files.read_file(worktree_place_id, file)` so the read cannot leave the worktree; a symbolic link on the way, a file no longer there, or bytes whose hash is not the entry's `content_hash` → `PROJ_DECISION_INVALID`, so what is applied is what was captured; ours = the engineer's working-copy file. Run `git2::merge_file(ancestor, ours, theirs)`; clean → `files.write_version(WriteVersion { origin: Run { run_id, tool: "change_review.accept" }, expected_hash: ours' hash })` → `Applied`, entry `accepted`; conflict → `Conflict { yours, agents }` with the conflicting regions, entry stays `pending` and the screens offer **Keep yours** and **Use the agent's** (ADR-052: never applied over the engineer's change on its own).
3. `KeepYours` → `rejected`. `UseTheAgents` → write theirs-resolved content (ours with the conflicting regions taken from theirs) → `accepted`.
4. When no entry is `pending`: change set `settled` (`CSET_UNDECIDED_ENTRIES` guards), task `settled`, cleanup (step 5.8).
5. `keep_attempt(task)`: the task's group's other tasks → `set_aside` and cleaned up; the kept task stays in review. Journal `attempt_kept {group, task_id}`.

### 12. IDEs (ADR-052, C-32)

1. Detection at `ides()` (cached 10 minutes): macOS — `/Applications` and `~/Applications` (including `~/Applications/JetBrains Toolbox`) for bundles named `IntelliJ IDEA*.app`, `GoLand*.app`, `RustRover*.app`, `WebStorm*.app`, `PyCharm*.app`, `CLion*.app`, `Rider*.app`, `PhpStorm*.app`, `Visual Studio Code.app`; Windows — `%LOCALAPPDATA%\Programs\Microsoft VS Code\Code.exe`, `%ProgramFiles%\Microsoft VS Code\Code.exe`, `%LOCALAPPDATA%\JetBrains\Toolbox\scripts\*.cmd`, `%ProgramFiles%\JetBrains\*\bin\*64.exe`; Linux — `code` on `PATH` and `~/.local/share/JetBrains/Toolbox/scripts/*`.
2. `open_in_ide`: macOS `open -na <bundle> --args <path>`; Windows and Linux the launcher with the path as its argument; argument lists only. A start failure → `PROJ_IDE_START_FAILED`. ordin writes no IDE setting (ADR-052). `set_ide_enabled` stores the Settings › Code › *Open code in* choice.

### 13. Terminal (ADR-022, SA-TERM-01)

1. `terminal_open(project, cols, rows)`: `portable-pty` native PTY (ConPTY on Windows) with the person's shell (`$SHELL`, else `/bin/zsh` on macOS and `/bin/bash` on Linux; `%ComSpec%` on Windows), cwd the project folder; output bytes go to `StreamSink` only.
2. No MCP tool, agent, journal entry or log line receives terminal input or output (ADR-022); `terminal_input` is accepted only from the Service API (the screens), never from the MCP Front. Closing the tab kills the shell.

### 14. Repository hosts in process (`GithubAccess`)

1. *Amended 2026-12-09 (PRJ-DH-1 to PRJ-DH-9, ADR-139; Approved 2026-12-09): these calls go direct over HTTPS, without `gh` or `glab`.* Host: `github.com` → GitHub (`gh api`, `GH_TOKEN`); `settings.gitlab_host` or `gitlab.com` → GitLab (`glab api`, `GITLAB_TOKEN`, `GITLAB_HOST`); any other host → `GH_HOST_NOT_SUPPORTED`. Every method except `git_credentials`, `list_files`, `read_file` and `file_last_commit` is GitHub-only and returns `GH_HOST_NOT_SUPPORTED` for GitLab. Tokens come from `identity.access_token(kind, None)` per call (step 3.2); `CRED_SIGN_IN_REQUIRED` → `GH_SIGN_IN_NEEDED`. Each call has `GH_TIMEOUT`, `GH_PROMPT_DISABLED=1`, `NO_COLOR=1`, argument lists only; exit status with an HTTP 404 or 403 without a rate-limit header → `GH_NOT_FOUND`; 403 or 429 with a rate-limit header → `GH_RATE_LIMITED { retry_after_s }`; no connection → `GH_UNREACHABLE`; other failures → `GH_FAILED` with the tool's first error line (never the token).
2. `git_credentials(host)`: `GitCredential { username: "x-access-token" (GitHub) or "oauth2" (GitLab), token }`; no call to the host.
3. GitHub REST requests (`gh api <path>` with `--method` and `-f`/`-F` fields): `repository_permission` — `GET repos/{repository}` → highest true flag of `permissions` (`admin`, `maintain`, `push` → `Write`, `triage`, `pull` → `Read`), no `permissions` → `None`; `default_branch` — the same response's `default_branch`; `commit_verified` — `GET repos/{repository}/commits/{sha}` → `commit.verification.verified`; `branch_review_rules` — `GET repos/{repository}/branches/{branch}/protection` → `required_pull_request_reviews` (`required_approving_review_count`, `require_code_owner_reviews`), a 404 → all false and 0; `pull_request` — `GET repos/{repository}/pulls/{number}` (`state`, `merged`, `merge_commit_sha`, `head.ref`, `base.ref`, `html_url`) and `GET repos/{repository}/pulls/{number}/reviews` (latest review per reviewer: any `CHANGES_REQUESTED` → `ChangesRequested`, else any `APPROVED` → `Approved`, else `Pending`; `change_requests` = the `CHANGES_REQUESTED` bodies); `open_pull_request` — `POST repos/{repository}/pulls` (`title`, `head`, `base`, `body`), then `POST repos/{repository}/issues/{number}/labels` when labels are given and `POST repos/{repository}/pulls/{number}/requested_reviewers` when reviewers are given; `create_branch_with_files` (each file's text travels as a `-f` field of one `gh api` argument list, so one file is limited to what one process argument holds, 128 KiB on Linux; the method has no other route for a larger file, and a file that is not UTF-8 text is refused with `GH_FAILED`) — `GET repos/{repository}/git/ref/heads/{base}` for the base commit, `POST repos/{repository}/git/trees` with `base_tree` and one entry per file (`mode` `100644`, `content`), `POST repos/{repository}/git/commits` with that tree and the base commit as parent, `POST repos/{repository}/git/refs` with `refs/heads/{branch}` (an existing branch → `GH_CONFLICT`); `review_requests(label)` — `GET search/issues?q=is:pr is:open review-requested:@me label:"{label}"`; `review` — `POST repos/{repository}/pulls/{number}/reviews` with `event` `APPROVE` or `REQUEST_CHANGES` and `body`; `merge` — `PUT repos/{repository}/pulls/{number}/merge` → `merged`, a 405 → `false`; `pull_request_for_branch` — `GET repos/{repository}/pulls?head={owner}:{head}&state=all&per_page=1&sort=created&direction=desc` → the first item's `number`, `html_url` and state (`merged_at` set → `Merged`), or `None`; `close` — `PATCH repos/{repository}/pulls/{number}` with `state=closed`; `reviewers(query)` — `GET repos/{repository}/collaborators?per_page=100`, logins containing `query` case-insensitively, at most 10, each completed with `GET users/{login}` (`name`, `email`); `file_at` — `GET repos/{repository}/contents/{path}?ref={git_ref}` → decoded `content` and `sha`; `update_file` — `PUT repos/{repository}/contents/{path}` with `message`, base64 `content`, `sha = expected_sha`, `branch`; a 409 or 422 naming the sha → `GH_CONFLICT { current_sha }` read again with `file_at`.
4. Repository folders (GitHub and GitLab): `list_files(folder, glob)` — GitHub `GET repos/{repository}/contents/{folder}`, GitLab `GET projects/{url-encoded repository}/repository/tree?path={folder}`; keep files whose name matches `glob` (`*` and `?` only, *chosen here*); for each, the last commit touching it — GitHub `GET repos/{repository}/commits?path={folder}/{name}&per_page=1`, GitLab `GET projects/{id}/repository/commits?path=…&per_page=1` — gives `last_changed_by` (author name), `last_changed_at`, `commit`; at most 200 files. `read_file` — GitHub `file_at` on the default branch, GitLab `GET projects/{id}/repository/files/{path}/raw?ref={default branch}`, with the commit from `file_last_commit`. Missing → `GH_NOT_FOUND`.
5. Nothing here is journalled beyond the log line `git_host_api {operation, host_kind, status, elapsed_ms}` (no repository names, paths or content).

## Data Model

SQLite (desktop, personal server).

```sql
CREATE TABLE projects (
    id                       TEXT PRIMARY KEY,
    place_id                 TEXT NOT NULL,
    workspace_id             TEXT NOT NULL,
    display_name             TEXT NOT NULL CHECK (length(display_name) BETWEEN 1 AND 120),
    is_git_repository        INTEGER NOT NULL CHECK (is_git_repository IN (0,1)),
    current_branch           TEXT,
    language_servers_in_use  TEXT NOT NULL DEFAULT '[]',
    check_commands           TEXT NOT NULL DEFAULT '[]',
    state                    TEXT NOT NULL CHECK (state IN ('opened','indexed','closed')),
    opened_at                TEXT NOT NULL,
    CHECK ((is_git_repository = 1) = (current_branch IS NOT NULL))
);
CREATE UNIQUE INDEX projects_open_place ON projects (place_id) WHERE state != 'closed';

CREATE TABLE github_operation_settings (
    id                 TEXT PRIMARY KEY,
    project_id         TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    operation_kind     TEXT NOT NULL,
    is_write           INTEGER NOT NULL,
    approval_required  INTEGER NOT NULL,
    set_by             TEXT NOT NULL CHECK (set_by IN ('organisation_profile','engineer')),
    set_at             TEXT NOT NULL,
    UNIQUE (project_id, operation_kind)
);

CREATE TABLE language_plugins (
    id                TEXT PRIMARY KEY,
    language          TEXT NOT NULL UNIQUE CHECK (length(language) BETWEEN 1 AND 40),
    approved_servers  TEXT NOT NULL,
    default_server    TEXT NOT NULL,
    chosen_server     TEXT,
    pinned_version    TEXT,
    source            TEXT NOT NULL CHECK (source IN ('agent_package','organisation_profile')),
    enabled           INTEGER NOT NULL,
    server_settings   TEXT NOT NULL DEFAULT '{}' CHECK (length(server_settings) <= 65536),
    status            TEXT NOT NULL CHECK (status IN ('available','added','installed','removed'))
);

CREATE TABLE coding_tasks (
    id                 TEXT PRIMARY KEY,
    origin             TEXT NOT NULL,                     -- JSON RunOrigin
    project_id         TEXT NOT NULL REFERENCES projects(id),
    agent_instance_id  TEXT NOT NULL,
    request            TEXT NOT NULL CHECK (length(request) BETWEEN 1 AND 4000),
    worktree_path      TEXT NOT NULL,
    worktree_place_id  TEXT NOT NULL,
    branch             TEXT NOT NULL,
    base_branch        TEXT NOT NULL,
    base_commit        TEXT NOT NULL CHECK (length(base_commit) = 40),
    attempt_group_id   TEXT,
    test_outcome       TEXT CHECK (test_outcome IN ('passed','failed')),
    new_problems       INTEGER NOT NULL DEFAULT 0,
    problems_unchecked INTEGER NOT NULL DEFAULT 0,
    new_problem_list   TEXT NOT NULL DEFAULT '[]',        -- JSON Vec<Problem>
    state              TEXT NOT NULL CHECK (state IN ('working','ready_for_review','settled','set_aside'))
);
CREATE INDEX coding_tasks_group ON coding_tasks (attempt_group_id);

CREATE TABLE change_sets (
    id              TEXT PRIMARY KEY,
    coding_task_id  TEXT NOT NULL UNIQUE REFERENCES coding_tasks(id),
    run_id          TEXT NOT NULL,
    project_id      TEXT NOT NULL,
    state           TEXT NOT NULL CHECK (state IN ('open','in_review','settled')),
    created_at      TEXT NOT NULL
);
CREATE TABLE change_set_entries (
    id             TEXT PRIMARY KEY,
    change_set_id  TEXT NOT NULL REFERENCES change_sets(id) ON DELETE CASCADE,
    position       INTEGER NOT NULL,
    file           TEXT NOT NULL,
    hunk           TEXT NOT NULL CHECK (length(hunk) <= 1048576),
    state          TEXT NOT NULL CHECK (state IN ('pending','accepted','rejected')),
    content_hash   TEXT CHECK (length(content_hash) = 64)   -- version 2; step 5.6
);

CREATE TABLE followed_originals (
    place_id     TEXT NOT NULL,
    path         TEXT NOT NULL,
    branch       TEXT NOT NULL,
    last_blob    TEXT,
    last_commit  TEXT,
    PRIMARY KEY (place_id, path, branch)
);
CREATE TABLE repository_fetch_state (
    place_id         TEXT NOT NULL,
    branch           TEXT NOT NULL,
    remote_commit    TEXT,
    last_checked_at  TEXT,
    last_error       TEXT,
    interval_s       INTEGER NOT NULL DEFAULT 900,
    PRIMARY KEY (place_id, branch)
);
CREATE TABLE ide_choices (
    ide_id   TEXT PRIMARY KEY,
    enabled  INTEGER NOT NULL
);
CREATE TABLE language_server_answers (
    place_id     TEXT PRIMARY KEY,
    allowed      INTEGER NOT NULL CHECK (allowed IN (0, 1)),
    repository   TEXT NOT NULL CHECK (length(repository) = 64),
    answered_at  TEXT NOT NULL
);
```

Rollback: SA-XC-07 backup. Worktrees and `ordin/*` branches are created and removed only by this module, under the data root and in the local repository; the engineer's branches, commits and working copy are changed only by the engineer's commit, push, branch actions and accepted entries.

## Error Table

| Condition | Status | Code | Response Body |
|---|---|---|---|
| Project id unknown | `Err(permanent)` | `PROJ_NOT_FOUND` | `{"error":"That project is no longer open.","code":"PROJ_NOT_FOUND","action":null}` |
| Git action on a folder that is not a repository | `Err(permanent)` | `PROJ_NOT_A_REPOSITORY` | `{"error":"This folder isn't a code repository.","code":"PROJ_NOT_A_REPOSITORY","action":null}` |
| Place already open as a project | `Err(permanent)` | `PROJ_PLACE_ALREADY_OPEN` | — (callers reuse the open project) |
| No GitHub or GitLab sign-in | `Err(permanent)` until sign-in | `PROJ_SIGN_IN_NEEDED` | `{"error":"Sign in to GitHub to reach this repository.","code":"PROJ_SIGN_IN_NEEDED","action":"sign_in_again"}` |
| Remote unreachable, unsupported host, SSH remote | `Err(retryable)` | `PROJ_REMOTE_UNREACHABLE` | `{"error":"Can't reach the repository right now.","code":"PROJ_REMOTE_UNREACHABLE","action":"try_again"}` |
| Host rate limit | `Err(retryable)` | `PROJ_RATE_LIMITED` | `{"error":"GitHub asked ordin to check less often. ordin will try again later.","code":"PROJ_RATE_LIMITED","action":null}` |
| Remote moved since the files were read (raised by no step of Internal Logic since ruling R12 moved the commits to Git originals into the Push Service; the variant stays in the enum and the registry) | `Err(permanent)` for this push | `PROJ_ORIGIN_CHANGED` | `{"error":"Someone changed this on GitHub after ordin read it.","code":"PROJ_ORIGIN_CHANGED","action":null}` |
| Push rejected (permission, protected branch, non-fast-forward) | `Err(retryable)` | `PROJ_PUSH_REFUSED` | `{"error":"GitHub refused the push. Your commit is kept on this computer.","code":"PROJ_PUSH_REFUSED","action":"try_again"}` |
| Nothing to commit | `Err(permanent)` | `PROJ_NOTHING_TO_COMMIT` | `{"error":"There's nothing to commit.","code":"PROJ_NOTHING_TO_COMMIT","action":null}` |
| Commit while changes wait for a decision | `Err(permanent)` | `PROJ_UNDECIDED_CHANGES` | `{"error":"Decide every change waiting before you commit.","code":"PROJ_UNDECIDED_CHANGES","action":null}` |
| Branch name taken | `Err(permanent)` | `PROJ_BRANCH_EXISTS` | `{"error":"A branch with that name already exists.","code":"PROJ_BRANCH_EXISTS","action":null}` |
| Switch would overwrite uncommitted changes | `Err(permanent)` | `PROJ_WORKING_COPY_DIRTY` | `{"error":"Commit or discard your changes before switching branch.","code":"PROJ_WORKING_COPY_DIRTY","action":null}` |
| Attempts above the company's cap | `Err(permanent)` | `PROJ_TOO_MANY_ATTEMPTS` | `{"error":"Your company allows at most 3 attempts at one request.","code":"PROJ_TOO_MANY_ATTEMPTS","action":null}` |
| Task id unknown / wrong state for the call | `Err(permanent)` | `PROJ_TASK_NOT_FOUND`, `PROJ_TASK_STATE_INVALID` | — (internal) |
| Worktree or branch could not be created or removed | `Err(retryable)` | `PROJ_WORKTREE_FAILED` | `{"error":"ordin couldn't prepare a copy of the repository for this task.","code":"PROJ_WORKTREE_FAILED","action":"try_again"}` |
| Entry id unknown / hunk no longer applies, or a whole-file entry's bytes are not those captured | `Err(permanent)` | `PROJ_ENTRY_NOT_FOUND`, `PROJ_DECISION_INVALID` | `{"error":"This change can no longer be applied.","code":"PROJ_DECISION_INVALID","action":null}` |
| Check command denied by the rules or the person | `Err(permanent)` | `PROJ_CHECK_DENIED` | `{"error":"This command isn't allowed here.","code":"PROJ_CHECK_DENIED","action":null}` |
| Check command over 30 minutes | `Err(permanent)` | `PROJ_CHECK_TIMEOUT` | `{"error":"The check took too long and was stopped.","code":"PROJ_CHECK_TIMEOUT","action":null}` |
| Language server off, failed, or not confirmed for worktrees (C-33) | `Err(retryable)` | `PROJ_LSP_UNAVAILABLE` | tool result `{"error":"Code intelligence isn't available for this language.","code":"PROJ_LSP_UNAVAILABLE"}` |
| Editor sent an LSP method outside the list, or named a document outside the project folder | `Err(permanent)` | `PROJ_LSP_METHOD_NOT_ALLOWED` | — (internal) |
| Language server could not be installed | `Err(retryable)` | `PROJ_SERVER_INSTALL_FAILED` | `{"error":"ordin couldn't install the language server.","code":"PROJ_SERVER_INSTALL_FAILED"}` |
| IDE not found / failed to start | `Err(permanent)` / `Err(retryable)` | `PROJ_IDE_NOT_FOUND`, `PROJ_IDE_START_FAILED` | `{"error":"ordin couldn't open the IDE.","code":"PROJ_IDE_START_FAILED","action":"try_again"}` |
| Terminal could not start | `Err(retryable)` | `PROJ_TERMINAL_FAILED` | `{"error":"ordin couldn't open a terminal.","code":"PROJ_TERMINAL_FAILED","action":"try_again"}` |
| Other git2 error | `Err(permanent)` | `PROJ_GIT_FAILED` | `{"error":"Something went wrong with the repository.","code":"PROJ_GIT_FAILED"}` |
| File Service write refused | `Err(retryable)` | `PROJ_FILES_FAILED` | `{"error":"ordin couldn't save the file.","code":"PROJ_FILES_FAILED","action":"try_again"}` |
| `GithubAccess`: no sign-in for the host | `Err(permanent)` until sign-in | `GH_SIGN_IN_NEEDED` | `{"error":"Sign in to GitHub to reach this repository.","code":"GH_SIGN_IN_NEEDED","action":"sign_in_again"}` |
| `GithubAccess`: repository, file or pull request not found or not visible | `Err(permanent)` | `GH_NOT_FOUND` | `{"error":"ordin can't find that in the repository, or you can't see it.","code":"GH_NOT_FOUND","action":null}` |
| `GithubAccess`: host rate limit | `Err(retryable)` | `GH_RATE_LIMITED` | `{"error":"GitHub asked ordin to slow down. ordin will try again shortly.","code":"GH_RATE_LIMITED","action":"try_again"}` |
| `GithubAccess`: host unreachable | `Err(retryable)` | `GH_UNREACHABLE` | `{"error":"Can't reach the repository right now.","code":"GH_UNREACHABLE","action":"try_again"}` |
| `GithubAccess`: file changed since its sha was read, or branch exists | `Err(permanent)` for this write | `GH_CONFLICT` | — (internal; the caller re-reads and retries, A-44) |
| `GithubAccess`: host is neither GitHub nor the company's GitLab, or the method is GitHub-only | `Err(permanent)` | `GH_HOST_NOT_SUPPORTED` | `{"error":"ordin works with GitHub and your company's GitLab only.","code":"GH_HOST_NOT_SUPPORTED","action":null}` |
| `GithubAccess`: any other tool failure | `Err(permanent)` | `GH_FAILED` | `{"error":"Something went wrong talking to the repository host.","code":"GH_FAILED"}` |
| More than 20 followed repositories | `Err(permanent)` | `PROJ_TOO_MANY_FOLLOWED` | `{"error":"ordin follows at most 20 repositories for copies.","code":"PROJ_TOO_MANY_FOLLOWED","action":null}` |
| Own tables unreachable | `Err(retryable)` | `PROJ_DATASTORE_UNAVAILABLE` | `{"error":"ordin couldn't reach its own records.","code":"PROJ_DATASTORE_UNAVAILABLE","action":"try_again"}` |
| 2C rule broken | `Err(permanent)` | `CODE_*`, `CSET_*`, `GHOP_*`, `LANG_*`, `PROJ_CHECKS_INVALID`, `PROJ_BRANCH_MISMATCH` | `{"error":"Your company requires approval for this kind of GitHub action.","code":"GHOP_ABOVE_CEILING","action":null}` (one sentence per code) |

## Acceptance Criteria (Gherkin)

```gherkin
Feature: Project Service

  Scenario: The project open on a place is found for a coding task
    Given place "P1" holds an open git project "rates" and place "P2" holds only a closed project
    When project_for_place is called for "P1"
    Then it returns the project "rates"
    And project_for_place for "P2" returns none

  Background:
    Given a local git repository "supplier-portal" on branch main, opened as a project in workspace W

  Scenario: Happy path — the engineer sets the project's check commands (SA-CLOSE-03)
    When projects.set_check_commands is sent with commands ["cargo test", " cargo test ", "cargo clippy"]
    Then the project's check_commands are ["cargo test", "cargo clippy"] in the projects table
    And the journal has check_commands_set with count 2

  Scenario: Error path — too many check commands are refused
    When set_check_commands is called with 21 commands
    Then it fails with PROJ_CHECKS_INVALID and the stored commands are unchanged

  Scenario: Edge case — a project with no check commands runs no checks
    Given the project's check_commands are empty
    When end_coding_run produces a change set
    Then no check command runs and test_outcome is absent

  Scenario: Happy path — a coding task gets its own worktree and branch
    When start_coding_task is called with task name "Rates retry"
    Then branch "ordin/rates-retry" exists at main's HEAD and a worktree under the application data root holds it
    And a coding_task_worktree place is returned and the engineer's working copy is unchanged

  Scenario: Happy path — the change set comes from the worktree diff
    Given the agent changed src/rates.rs in two places in the worktree
    When end_coding_run is called
    Then the change set is in_review with two entries for src/rates.rs and the task is ready_for_review

  Scenario: Happy path — accepting an entry applies it to the engineer's working copy
    Given the engineer has not changed src/rates.rs
    When decide_entry(first entry, accept) is called
    Then src/rates.rs in the working copy holds the hunk, recorded as a new version, and nothing is committed

  Scenario: Error path — the engineer changed the same lines
    Given the engineer edited the same lines of src/rates.rs in the IDE
    When decide_entry(first entry, accept) is called
    Then the outcome is a conflict with both versions and the working copy is unchanged

  Scenario: Edge case — the last decision settles and cleans up
    When the last pending entry is rejected
    Then the change set and task are settled and the worktree and branch "ordin/rates-retry" are removed

  Scenario: Edge case — keeping one attempt sets the others aside
    Given two tasks in one attempt group
    When keep_attempt(first) is called
    Then the second is set_aside and its worktree and branch are removed

  Scenario: Error path — attempts above the cap
    Given max_attempts is 3 and a group already has 3 tasks
    When a fourth task is started in the group
    Then it fails with PROJ_TOO_MANY_ATTEMPTS

  Scenario: Happy path — a merged change to an original is reported
    Given rates.md on main is followed and Sam Lee's merged commit d4e5f6 changed it on GitHub
    When the 15-minute fetch runs
    Then a RepositoryOriginChange for rates.md with commit d4e5f6 and author "Sam Lee" is broadcast
    And the working copy and HEAD are unchanged

  Scenario: Edge case — a change on another branch updates nothing
    Given a commit changing rates.md is pushed to branch "draft"
    When the fetch of main runs
    Then no RepositoryOriginChange is broadcast

  Scenario: Happy path — the workspace's languages come from its projects
    Given workspace W's open project "supplier-portal" has go.mod and tsconfig.json at its root
    When workspace_languages(W) is called
    Then it returns ["go", "typescript"]

  Scenario: Happy path — the Push Service gets a git credential without a host call
    Given Identity holds a GitHub token
    When git_credentials("github.com") is called
    Then the username is "x-access-token" and the token's Debug form is "GitToken(***)"

  Scenario: Happy path — a pull request is opened with labels and reviewers
    When open_pull_request is called for "acme/agents" from "ordin/rates" into "main" with label "handover" and reviewer "samlee"
    Then gh api posts the pull request, then its labels, then its requested reviewers, and the returned number is the host's

  Scenario: Error path — a handover record written over a newer one is refused
    Given handover.yaml on branch "handover/northwind" has sha "b2" and the caller read "b1"
    When update_file is called with expected_sha "b1"
    Then it fails with GH_CONFLICT carrying current_sha "b2"

  Scenario: Happy path — workflow files are listed in a GitLab folder
    Given the company GitLab host is "gitlab.acme.co.uk" and folder "workflows" of "ops/automation" holds two .workflow.yaml files
    When list_files is called with glob "*.workflow.yaml"
    Then two RepoFiles are returned, each with its last commit and author

  Scenario: Error path — a GitHub-only call on GitLab
    When merge is called for host "gitlab.acme.co.uk"
    Then it fails with GH_HOST_NOT_SUPPORTED

  Scenario: Error path — commit with undecided changes
    Given an entry is pending
    When commit is called
    Then it fails with PROJ_UNDECIDED_CHANGES

  Scenario: Error path — switching off approval above the company's ceiling
    Given "merge" is in always_approved_kinds
    When set_git_host_approval(project, "merge", false) is called
    Then it fails with GHOP_ABOVE_CEILING

  Scenario: Happy path — new problems compare with the base branch
    Given the base has one warning in fn fetch and the task adds an error in fn fetch
    When end_coding_run is called
    Then new_problems is 1 and the warning is not counted

  Scenario: Error path — no language server starts before the person's answer
    Given a repository the person has not answered for
    When a file of a language is opened in the editor
    Then no server starts and the session asks the person
    And an agent's code tool on that repository fails with PROJ_LSP_UNAVAILABLE

  Scenario: Error path — an agent's host call off the fixed list is refused
    Given a session offered github.gh
    When the agent calls it with "api /user", "alias set" or "extension install"
    Then the arguments are refused and no program starts

  Scenario: Error path — invalid language server settings are refused
    When configure_language("go", None, true, "[1,2]") is called
    Then it fails with LANG_SETTINGS_INVALID and nothing is saved

  Scenario: Error path — the editor cannot send arbitrary LSP methods
    When lsp_send carries "workspace/executeCommand"
    Then it fails with PROJ_LSP_METHOD_NOT_ALLOWED

  Scenario: Edge case — the terminal never reaches an agent or the journal
    Given a terminal is open and the engineer types "ls"
    Then the output goes only to the terminal stream and no journal entry or log line holds it

  Scenario: A repository on the company GitLab host uses the GitLab sign-in
    Given the profile sets gitlab.host to "gitlab.acme.co.uk"
    And a project's origin is "https://gitlab.acme.co.uk/ops/automation.git"
    When the project fetches
    Then the token comes from Identity with CredentialKind gitlab

  Scenario: Without a profile entry the built-in table approves the language server
    Given the profile has no language_servers entry for go and language-servers.json lists gopls
    When the program builds ProjectSettings
    Then go's approved servers are gopls at the table's version and gopls is the default
```

## Performance / Security / Observability

- **Performance targets.** `status` and `review` ≤ 150 ms p95 for a repository of 50,000 files (A-03); `start_coding_task` ≤ 3 s p95 for that repository (worktree checkout); `end_coding_run` diff ≤ 2 s p95 for 200 changed files excluding check commands and diagnostics; editor completion relay overhead ≤ 20 ms p95 beyond the server; fetch of one followed branch ≤ 10 s p95 on the company network; at most `MAX_LANGUAGE_INSTANCES` server processes (R-37).
- **Security.** Agents edit only their task's worktree; their changes reach the engineer's working copy only by the engineer's decision, and history only by the engineer's commit or an approved GitHub/GitLab operation (ADR-021, ADR-023); `ordin/*` branches stay local; no force push; tokens come from Identity per operation, are passed in a credentials callback or a child's environment, and never logged; child processes get credential variables removed except the one token they need; the terminal is the engineer's alone and unjournalled (ADR-022); check commands and `gh`/`glab` calls are decided by the Rules Engine; the editor's LSP methods are limited to a list; IDE launch uses argument lists, never a shell.
- **Never logged.** Tokens, file content, diffs, hunks, commit messages, check output, terminal bytes, `gh`/`glab` arguments, LSP payloads.
- **Observability (logs only; SA-XC-04/05).** `component = "projects"`: `project_opened {project_id, is_git}`, `coding_task_started|removed {task_id}`, `change_set_ready {task_id, entries, new_problems, test_outcome}`, `entry_decided {entry_id, decision, outcome}`, `check_run {project_id, task_id?, exit_code, elapsed_ms}`, `git_fetch {place_id, branch, result, elapsed_ms}`, `original_changed {place_id, commit}`, `git_pushed {place_id, branch}`, `git_host_call {server, exit_code}`, `language_server_started|crashed|stopped {language, server, instance}`, `ide_opened {ide_id}`.

## Gaps

None.

## Amendment January 2026 — Team knowledge (ADR-103)

> Source: decision 83 (the user's decisions D1–D10 of January 2026); HLD revision 0.51.0, ADR-103. Counterpart: `components/TeamKnowledgeService.md` (§B, §D, §E and its `TeamRepos` trait).

### Purpose (addition)

The Team Knowledge Service is a further caller of `GithubAccess`: it takes HTTPS credentials for its own bare clone of a team's repository, reads the person's permission on that repository and reads whether the linked branch requires review. This service's behaviour does not change.

### Approach (addition)

The Team Knowledge Service keeps its own clone and runs `git2` itself, as the Catalogue Service does; it calls only the three methods below, unchanged, through the program's implementation of its `TeamRepos` trait (D3). Rejected: *a team-folder fetch in this service, as `fetch_followed` does for originals* — this service fetches repository places the person linked as folders, and a team folder is a `GitRemote` link with no place.

### Shared Context (additions)

N/A — `GithubAccess`, `GitCredential`, `RepoPermission`, `BranchReviewRules` and `GithubError` are those above, unchanged.

### Public Interface (additions)

No item is added. The *Called by* row for `GithubAccess` names the Team Knowledge Service for `git_credentials`, `repository_permission` and `branch_review_rules` (the program's `TeamRepos` delegates to them one for one; `TeamRepos::person` delegates to Identity and Credentials, not to this service).

### Internal Logic (changes)

N/A — Internal Logic 14 serves these calls for every caller, GitHub through `gh api` and the company's GitLab through `glab api`.

### Data Model (additive migration)

N/A — no table or column changes.

### Error Table (rows added)

N/A — no new code; the Team Knowledge Service maps `GH_*` to its own `TEAM_*` codes.

### Acceptance Criteria (Gherkin, added)

```gherkin
  Scenario: The Team Knowledge Service reads permission and review rules
    Given the person signed in to GitHub with write access to "acme/supplier-team", whose "main" requires one approving review
    When repository_permission("github.com", "acme/supplier-team") and branch_review_rules("github.com", "acme/supplier-team", "main") are called
    Then they return Write and { review_required: true, code_owner_review_required: false, required_approvals: 1 }
```

### Performance, Security, Observability (additions)

N/A — the calls and their bounds are those of Internal Logic 14; each is logged `git_host_call` as today.

### Gaps

None.

---

## Amendment January 2026 — Reading other teams' knowledge (ADR-110)

> Source: decision 90 (the user's decisions of January 2026); HLD revision 0.59.0, ADR-110 (amends ADR-103: one own folder, any number of read folders; adds Adopt and folders the company names). Counterpart: `components/TeamKnowledgeService.md` (amendment January 2026, §R and §S, and its `TeamRepos` trait).
> Every rule below adds to the sections above, except the two corrections marked **(changed)** in *Internal Logic*.

### Purpose (addition)

`GithubAccess` says whether a branch requires review in three answers — required, not required, or *cannot tell with the person's access* — on GitHub and on the company's GitLab. The Team Knowledge Service needs the third answer for a folder the company names with `review_required: true`, which a person usually reads with read access only, and for the person's own team folder, where the earlier reading took "no protection settings visible" for "no review" (*Internal Logic* 14 step 3, corrected below).

### Approach (addition)

The answer is built from the endpoints a person with read access can call. Evidence (spike of January 2026, official documentation; the items marked *unverified* are confirmation **C-92**):

- **GitHub rulesets.** `GET repos/{repository}/rules/branches/{branch}` returns every active rule that applies to the branch, from repository and organisation rulesets; fine-grained tokens need *Metadata: read*, and "anyone with read access to a repository can view its active rulesets". Rules in rulesets with `evaluate` or `disabled` enforcement are not returned (https://docs.github.com/en/rest/repos/rules#get-rules-for-a-branch; https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets). The `pull_request` rule's `parameters.required_approving_review_count` (0–10) is documented in the ruleset schema; its exact shape on this endpoint is *unverified* (C-92).
- **GitHub classic branch protection.** `GET repos/{repository}/branches/{branch}/protection/required_pull_request_reviews` needs *Administration: read*, which a person with read or write access but no admin role does not hold (https://docs.github.com/en/rest/branches/branch-protection#get-pull-request-review-protection). `GET repos/{repository}/branches/{branch}` needs *Contents: read* and returns `protected` reliably; whether its `protection` object shows the review settings to a non-admin is *unverified* and is not relied on (https://docs.github.com/en/rest/branches/branches#get-a-branch).
- **GitLab protected branches.** `GET projects/{id}/protected_branches/{name}` is readable by Reporter on private projects (Guest on public and internal ones) with a `read_api` token, and returns `push_access_levels` and `merge_access_levels` (access level `0` = no one), but no approval count (https://docs.gitlab.com/api/protected_branches/; https://docs.gitlab.com/security/tokens/access_token_scopes/).
- **GitLab approval rules.** `GET projects/{id}/approval_rules` returns `approvals_required`, `applies_to_all_protected_branches` and `protected_branches[]`; it exists on Premium and Ultimate only, and GitLab Free cannot require approvals at all ("These approvals are optional and don't prevent merging without approval") (https://docs.gitlab.com/api/merge_request_approvals/; https://docs.gitlab.com/user/project/merge_requests/approvals/). Its minimum role is *unverified* (C-92).

"Cannot tell" is never read as "not required". Rejected: *treating a protected branch as review required* — protection without a review rule is common (status checks only), so ordin would accept unreviewed content; *asking the company for a token that can read protection settings* — ordin never asks the company for a token (ADR-103 item 8, decision 83).

### Shared Context (additions)

```rust
// Owned here (GithubAccess family), beside BranchReviewRules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BranchReviewStatus {
    Required { required_approvals: u32, code_owner_review_required: bool },
    NotRequired,
    /// The person's access does not show whether review is required.
    CannotTell,
}
```

### Public Interface (additions)

```rust
#[async_trait::async_trait]
pub trait GithubAccess: Send + Sync {
    // … every method above, unchanged …
    /// Amendment January 2026 (ADR-110). GitHub and the company's GitLab.
    async fn branch_review_status(&self, host: &str, repository: &str, branch: &str) -> Result<BranchReviewStatus, GithubError>;
}
```

*Called by:* the Team Knowledge Service, through the program's implementation of its `TeamRepos` trait (TeamKnowledgeService.md amendment January 2026, *Shared Context*).

### Internal Logic (additions and changes)

**14.6 `branch_review_status(host, repository, branch)`** (*added*). Host resolution, token, timeouts and the rate-limit and network mappings are step 1's. Within this method the HTTP status of each call is read directly, so a 403 or 404 here is an answer, not `GH_NOT_FOUND`:

- **GitHub.**
  1. `GET repos/{repository}/rules/branches/{branch}`: any rule with `type = "pull_request"` and `parameters.required_approving_review_count ≥ 1` → `Required { required_approvals: <the largest such count>, code_owner_review_required: <any such rule's parameters.require_code_owner_review> }`. A 404 (the repository is not visible) → `GH_NOT_FOUND`.
  2. Otherwise `GET repos/{repository}/branches/{branch}`: 404 → `GH_NOT_FOUND`; `protected = false` → `NotRequired`.
  3. Protected: `GET repos/{repository}/branches/{branch}/protection/required_pull_request_reviews` → 200 with `required_approving_review_count ≥ 1` → `Required { required_approvals, code_owner_review_required: require_code_owner_reviews }`; 200 with 0 → `NotRequired`; 403 or 404 → `CannotTell`.
- **GitLab** (`glab api`, `projects/{url-encoded repository}`):
  1. `GET projects/{id}/protected_branches/{url-encoded branch}`: 404 → `NotRequired` (anyone who can write may push to an unprotected branch). A 404 for the project itself (`GET projects/{id}` first, once per call) → `GH_NOT_FOUND`.
  2. Any entry of `push_access_levels` with `access_level > 0`, or a user or group entry → `NotRequired` (changes may reach the branch without a merge request).
  3. Nobody may push: `GET projects/{id}/approval_rules` → 200: a rule with `approvals_required ≥ 1` that covers the branch (`applies_to_all_protected_branches = true`, or `protected_branches[].name` equal to the branch) → `Required { required_approvals: <the largest such value>, code_owner_review_required: <the protected branch's code_owner_approval_required, false when absent> }`; 200 with no such rule → `NotRequired`; 403 or 404 (GitLab Free, or the role cannot read rules) → `CannotTell`.
- Log `git_host_api {operation: "branch_review_status", host_kind, status, elapsed_ms}` as step 5; the answer's kind is logged, never the repository name.

**14.3 `branch_review_rules` (changed).** It is now derived from `branch_review_status`: `Required { n, c }` → `{ review_required: true, code_owner_review_required: c, required_approvals: n }`; `NotRequired` → all false and 0; `CannotTell` → `{ review_required: true, code_owner_review_required: false, required_approvals: 0 }`. This replaces "a 404 → all false and 0": a person with write access but no admin role receives a 404 or 403 from the classic protection endpoint, which was read as "no review", so a share was pushed directly and refused by the host. Every existing caller keeps its signature; for a caller that opens a pull request when `review_required` is true, a request opened on a branch that turns out not to need review is harmless (it can be merged at once).

**14.1 (changed).** `repository_permission`, `branch_review_rules` and `branch_review_status` serve the company's GitLab too, beside `git_credentials`, `list_files`, `read_file` and `file_last_commit`; every other method stays GitHub-only. GitLab `repository_permission`: `GET projects/{id}` → the higher of `permissions.project_access.access_level` and `permissions.group_access.access_level`: 50 → `Admin`, 40 → `Maintain`, 30 → `Write`, 20 → `Read`, 10 or none → `None` (a Guest cannot read a private project's files). This makes the January 2026 amendment's statement that Internal Logic 14 serves these calls "the company's GitLab through `glab api`" true.

### Data Model (additive migration)

N/A — no table or column changes.

### Error Table (rows added)

N/A — no new code. `CannotTell` is an answer, not an error; `GH_NOT_FOUND`, `GH_SIGN_IN_NEEDED`, `GH_RATE_LIMITED`, `GH_UNREACHABLE`, `GH_HOST_NOT_SUPPORTED` and `GH_FAILED` keep their meanings.

### Acceptance Criteria (Gherkin, added)

```gherkin
Feature: Project Service — branch review status

  Scenario: Happy path — a GitHub ruleset requires review, read access only
    Given the person has read access to "acme/standards", whose "main" has an active ruleset with a pull_request rule requiring 2 approving reviews
    When branch_review_status("github.com", "acme/standards", "main") is called
    Then it returns Required with required_approvals 2

  Scenario: Edge — classic protection hidden from the person
    Given "main" of "acme/standards" is protected by classic branch protection and has no ruleset
    And the protection review endpoint answers 404 for the person
    When branch_review_status is called
    Then it returns CannotTell

  Scenario: Edge — an unprotected GitHub branch
    Given "main" of "acme/notes" has no ruleset and protected false
    When branch_review_status is called
    Then it returns NotRequired

  Scenario: Edge — GitLab Free with nobody allowed to push
    Given the company GitLab project "platform/knowledge" whose "main" allows push to no one and whose approval_rules call answers 403
    When branch_review_status is called with the company's GitLab host
    Then it returns CannotTell

  Scenario: Edge — GitLab approval rule covers the branch
    Given the same project on a tier where approval_rules returns a rule applying to all protected branches with approvals_required 1
    When branch_review_status is called
    Then it returns Required with required_approvals 1

  Scenario: Regression fix — write access without admin on GitHub
    Given the person has write access to "acme/supplier-team", whose "main" is protected by classic protection requiring 1 review, which the person cannot read
    When branch_review_rules is called
    Then it returns review_required true

  Scenario: Error — repository not visible
    Given the person cannot see "acme/secret"
    When branch_review_status is called
    Then it fails with GH_NOT_FOUND
```

### Performance, Security, Observability (additions)

- **Performance:** at most three host calls per answer, each bounded by `GH_TIMEOUT`; the Team Knowledge Service calls it at most once an hour per folder (its amendment §S).
- **Security:** read endpoints only; the person's own token; no answer is cached here.
- **Observability:** `git_host_api` lines as step 5, with `operation: "branch_review_status"`.

### Gaps

None. The *unverified* items above are confirmation C-92 (HLD `10-risks.md`); until it is confirmed, every uncertain response is read as `CannotTell`, which is the safe answer.

## Amendment January 2026 — Project folders and document addresses on Windows

*Amended January 2026 (Approved by the user 2026-01-29). On Windows the operating system resolves a folder to the verbatim form `\\?\C:\...`, which the command interpreter refuses (it starts in `C:\Windows` instead) and which no `file:///C:/...` address lies under. The user's decision of 29 January 2026: a resolved folder path keeps its resolved meaning but is kept and handed on in the plain form `C:\...` whenever that form names the same folder.*

- **PROJ-PATH-1** The project folder this service uses — the terminal's starting folder, a language server's working folder and `rootUri`, the folder of a check, a host command or a worktree — is `Place.path` as the File Service returns it, in its plain form on Windows (FileService.md FS-PATH-1). A document address `file:///C:/x/y` names the path `C:/x/y`: the `/` before a drive letter is not part of the path. A document lies inside the project folder when that path, compared by component, starts with the project folder; so an address the editor or a language server writes for a file of the project is never refused with `PROJ_LSP_METHOD_NOT_ALLOWED`.

```gherkin
  Scenario: Happy path — the terminal starts in the project folder on Windows (PROJ-PATH-1)
    Given a project whose folder is C:\Users\me\project
    When a terminal is opened for it
    Then the terminal's starting folder is C:\Users\me\project

  Scenario: Happy path — a document of the project reaches the language server on Windows (PROJ-PATH-1)
    Given a project whose folder is C:\Users\me\project
    When the editor sends a message naming file:///C:/Users/me/project/src/main.rs
    Then the message is passed to the language server
```

---

## Amendment 2026-01-29 — The push host a test may override

> **Status:** Approved by the user 2026-01-29 ("proceed with recommendations"). Source: the user's decision of 29 January 2026 that the end-to-end job drives a real push against a stand-in through a specified test seam, in the style the code already uses for test-only overrides (`allow_local_remote`), with the production hosts and the `https`-only rule kept for every program build. Every section above stays in force; PROJ-SEAM-2 adds a seam that no program build contains. Counterpart: `components/ConfluenceAdapter.md`, amendment 2026-01-29 (CONF-SEAM-1 to CONF-SEAM-3).
>
> Evidence read: Internal Logic 3.1 and 3.2 above (SA-CLOSE-01); `crates/ordin-projects/src/remote.rs` (`https_host`, `remote_kind`, `remote_auth`); `crates/ordin-projects/src/git.rs` (`NetAuth`, `open_origin`, `credential_for`, `push`); `crates/ordin-projects/src/service.rs` (`Tunables::local_remote` and `ProjectService::allow_local_remote`, under `test-support`); `apps/desktop/tests/end_to_end.rs`.

### Internal Logic (additions)

**PROJ-SEAM-1 The push host and its credential in production.** A push, fetch or remote read goes to the host of `origin`'s `https://` URL, which must be `github.com`, `settings.gitlab_host` or `gitlab.com`, with the token Identity holds for that kind (Internal Logic 3.1 and 3.2). In every program build these are the only hosts and the only credential, and Internal Logic 3 applies unchanged.

**PROJ-SEAM-2 A test may name one stand-in host and its token.** `ProjectService::use_test_host(&self, address: &str, token: &str) -> Result<(), ProjectError>` exists only under the crate's `test-support` feature, as `allow_local_remote` does. The address is where the stand-in host is reached for Git and its API alike.

1. The address must be `https://…`, or `http://` on the host `127.0.0.1` or `localhost`, with no query and no fragment; any other address is `PROJ_REMOTE_UNREACHABLE` and nothing changes. It is kept with one trailing `/`, so `http://127.0.0.1:4123/` is not a prefix of `http://127.0.0.1:41234/…`.
2. An `origin` whose configured URL starts with the address is a GitHub remote (Git user name `x-access-token`): its token is `token` and Identity is not asked. Before any connection both effective URLs of the opened remote must start with the address, else `PROJ_REMOTE_UNREACHABLE` with log `unsupported_host`, as in step 3.1; the credentials callback answers only for a URL under the address.
3. An `origin` under no stand-in address follows Internal Logic 3 unchanged.

**PROJ-SEAM-3 No program build contains the seam.** The `test-support` feature is enabled only in `[dev-dependencies]` (the tests of downstream crates and the desktop program's end-to-end job), never by a program's normal dependency edge, so the method and the fields behind it are not compiled into a build that ships, and a remote there is always `https` on GitHub or GitLab with Identity's token.

### Security (addition)

The seam's token goes only to URLs under the stand-in's address, over plain `http` only on loopback. Nothing in a shipped build can add a host or give a token that Identity does not hold.

### Acceptance Criteria (Gherkin, added)

```gherkin
Feature: Project Service — the push host a test may override

  Scenario: Happy path — a push goes to the stand-in host with the test's token (PROJ-SEAM-2)
    Given a project whose origin is "http://127.0.0.1:<port>/acme/portal.git" and nobody signed in to GitHub
    And the push answers PROJ_REMOTE_UNREACHABLE with no connection made
    When a test names "http://127.0.0.1:<port>/" as the stand-in host with the token "seam-token"
    And the engineer pushes
    Then the stand-in's challenge is answered with user "x-access-token" and password "seam-token"

  Scenario: Error path — a stand-in host off loopback over http is refused (PROJ-SEAM-2)
    When a test names "http://git.example/" as the stand-in host
    Then the answer is PROJ_REMOTE_UNREACHABLE and no stand-in host is kept

  Scenario: Edge case — the credentials callback answers only under the address (PROJ-SEAM-2)
    Given the stand-in address "http://127.0.0.1:4123/"
    Then a credential is given for "http://127.0.0.1:4123/remote.git"
    And none for "http://127.0.0.1:41234/remote.git", "https://github.com/acme/portal.git" or "http://127.0.0.1:4123"
```

### Gaps

None.

## Amendment January 2026 — Telling a coding task's run apart

> **Status:** amended January 2026 (user decision: "proceed with recommendations"). Source: Phase 5 of the UI walk on Windows (finding FU-061) — **Try again** on a run that stopped (OrdinHost.md OH-TA-1) must not start a coding task's work again outside its worktree, and neither the run nor its task records that it was a coding task. The `coding_tasks.origin` column already holds the run origin `StartCodingTask` was given. Every section above stays in force.

- **PROJ-ORIG-1 A coding task by its origin.** `ProjectService::is_coding_task_origin(origin: RunOrigin) -> Result<bool, ProjectError>` answers true when a row of `coding_tasks`, in any state, holds `origin` (compared as its stored JSON), and false otherwise. It reads only; a failed read is `PROJ_DATASTORE_UNAVAILABLE` as every read of this service. The Ordin Host asks it with `RunOrigin::Task { task_id }` (OrdinHost.md X-15, as amended by OH-TA-1).

```gherkin
  Scenario: Edge case — a coding task's run is told apart by its origin (PROJ-ORIG-1)
    Given a coding task started for the task T
    Then is_coding_task_origin answers true for the origin of T
    And false for the origin of any other task
```

### Gaps

None.

## Amendment January 2026 — GitHub with an SSH key (PROJ-SSH-1 to PROJ-SSH-5) (amended January 2026; user decision; Approved by the user January 2026)

- **SA-CLOSE-01 widened (amended January 2026; user decision; Approved by the user January 2026).** A GitHub remote may also be written as `git@github.com:<owner>/<name>[.git]` or `ssh://git@github.com/<owner>/<name>[.git]`, the host compared without regard to case and `<owner>` and `<name>` each of letters, digits, `.`, `-` and `_`, not starting with `.` or `-`. Any other SSH address (another user, host or port) and every SSH address for GitLab stay `PROJ_REMOTE_UNREACHABLE`. `remote_host` (`crates/ordin-projects/src/remote.rs`) reads the host of both forms; `https_host` is unchanged.
- **PROJ-SSH-1 The chosen key routes GitHub's git traffic over SSH (amended January 2026; user decision; Approved by the user January 2026).** The desktop program keeps the path of one SSH key the person chose (OrdinDesktop.md DSK-SSH-1) and hands it to `ordin_projects::ssh::set_chosen_key` at start and on each change. While a key is chosen, every git network operation on a GitHub repository goes to `git@github.com:<owner>/<name>.git` with that key, whatever form the remote is written in: the Project Service's fetch, remote default branch and push (`open_origin` opens an anonymous remote at the SSH address; `origin` and `remote.origin.pushurl` must name the same GitHub repository, else `PROJ_REMOTE_UNREACHABLE`), the Catalogue Service's fetch, the Push Service's fetch and push, and the Team Knowledge Service's fetch. No token is read for these operations. A GitHub SSH `origin` with no key chosen gives `PROJ_SIGN_IN_NEEDED`. Calls to the GitHub REST API (pull requests, reviews, permissions, merges) are unchanged and still use the token: SSH carries git's own traffic only.
- **PROJ-SSH-2 Credentials and GitHub's host key (amended January 2026; user decision; Approved by the user January 2026).** The credentials callback answers once, with `Cred::ssh_key("git", <key>.pub if present, <key>, no passphrase)`; a second request fails. The key is passed to libgit2 by path: ordin never opens, reads or logs the private key. The host-key callback accepts only host `github.com` presenting a key whose SHA-256 fingerprint is one GitHub publishes: RSA `uNiVztksCsDhcc0u9e8BujQXVUpKZIDTMczCvj3tD2s`, Ed25519 `+DiY3wvvV6TuJJhbpZisF/zLDA0zPMSvHdkr4UvCOqU`, ECDSA `p2QAMXNIC1TJYWeIOttrVc98/R1BUFWu3/LiyKgUfQM`; any other host key ends the connection. The person's `known_hosts` is not consulted. `git2` is built with its `ssh` feature (the bundled libssh2).
- **PROJ-SSH-3 Listing keys (amended January 2026; user decision; Approved by the user January 2026).** `ssh::list_keys(folder)` lists every `*.pub` file of at most 16 KiB in the folder whose first line starts with `ssh-`, `ecdsa-` or `sk-` and has a body, and whose private file (the same name without `.pub`) exists, sorted by name, as path, name and public line. The private files are only checked to exist.
- **PROJ-SSH-4 Making a key (amended January 2026; user decision; Approved by the user January 2026).** `ssh::create_key(folder, program)` creates the folder with mode 0700 when absent, picks the first free name of `ordin_github_ed25519`, `ordin_github_ed25519_2`, `ordin_github_ed25519_3` and so on, and runs `ssh-keygen -q -t ed25519 -N "" -C ordin -f <path>` with no input or output. No pure-Rust crate in the tree writes the OpenSSH private key format, so the computer's `ssh-keygen` is used. A missing program is `KeygenError::Missing`; a run that fails or leaves no readable public key is `KeygenError::Failed`.
- **PROJ-SSH-5 Checking a key (amended January 2026; user decision; Approved by the user January 2026).** `ssh::check_key(key, limit)` connects to `git@github.com:github/gitignore.git` for fetch with the PROJ-SSH-2 callbacks, as `git ls-remote` would, on its own thread. A connection that lists the remote is `Works`; an authentication failure is `Refused`; any other failure, or no answer within `limit`, is `Unreachable`.

- **PROJ-SSH-6 The check's failure is logged (amended February 2026; user decision; Approved by the user February 2026).** Each failed connection of PROJ-SSH-2 and PROJ-SSH-5 writes one `warn` line, with no key material, path or libgit2 message: a refused host key writes `ssh.host_key_refused` with `github` (whether the host was `github.com`) and `key_type` (the host key type libssh2 reports, or none); a failed connection writes `ssh.check_failed` with libgit2's error `code` and `class`; no answer within `limit` writes `ssh.check_timed_out` with `limit_ms`. The outcome each answers is unchanged.
- **PROJ-SSH-7 GitHub on port 443 when port 22 does not answer (amended February 2026; user decision; Approved by the user February 2026).** Plan 09 Phase 5: on the test Mac the check answered `ssh.check_timed_out` while the same key worked from the terminal, whose `~/.ssh/config` sends `github.com` to `ssh.github.com` port 443; the company network opens a TCP connection to port 22 and then stops SSH on it. Before **Check it works** connects, and before a Git operation over SSH when no probe ran in the last 10 minutes, ordin connects to `github.com:22` and waits up to 3 seconds for the SSH greeting (the first four bytes `SSH-`), sending nothing; a connection that does not open or stays silent counts as not answering, and `ssh.github.com:443` is tried the same way. Port 443 answering and port 22 not → every GitHub SSH address is `ssh://git@ssh.github.com:443/<owner>/<name>.git` and `ssh.port_443_used` is logged once per probe; otherwise the address stays `git@github.com:<owner>/<name>.git`. The host key check of PROJ-SSH-2 accepts the host `ssh.github.com` with the same built-in fingerprints. An origin of the port-443 form reads as GitHub's (SA-CLOSE-01). The person's `~/.ssh/config` is still not read.

```gherkin
Feature: GitHub with an SSH key (PROJ-SSH-1 to PROJ-SSH-5)

  Scenario: A chosen key reaches GitHub over SSH
    Given a project whose origin is https://github.com/acme/portal.git
    And the person chose the SSH key /home/sam/.ssh/id_ed25519
    When the project is pushed
    Then the push goes to git@github.com:acme/portal.git with that key and no token is read

  Scenario: Another SSH host is refused
    Given a project whose origin is git@git.example.org:acme/portal.git
    When the project is pushed
    Then the reply is PROJ_REMOTE_UNREACHABLE

  Scenario: A GitHub SSH origin with no key chosen
    Given a project whose origin is git@github.com:acme/portal.git and no key is chosen
    When the project is pushed
    Then the reply is PROJ_SIGN_IN_NEEDED
```


## Amendment 2026-02-24 — Issues in an agent's repository (PRJ-SI-1) (ADR-127; design approved by the user 2026-02-24)

- **PRJ-SI-1 Three issue methods, GitHub only, with the person's own sign-in,** over the same `gh api` route as the Project Service's other GitHub REST calls. Called only by Self Improvement, and only after the person approved the approval card.
  - `find_issue(repo: GithubRepo, fingerprint: String) -> Result<Option<IssueRef>, ProjectError>`: `GET repos/{owner}/{name}/issues?state=open&per_page=100`, up to 5 pages; returns the first issue whose body contains the line `ordin-fingerprint: <fingerprint>`.
  - `open_issue(repo, title: String /* 1–120 chars */, body: String /* 1–8,000 chars */) -> Result<IssueRef, ProjectError>`: `POST repos/{owner}/{name}/issues`.
  - `comment_issue(repo, number: u64, body: String /* 1–4,000 chars */) -> Result<(), ProjectError>`: `POST repos/{owner}/{name}/issues/{number}/comments`.
  - `IssueRef { number: u64, url: String }`. Timeout 15 s per call; one retry after 2 s on a 5xx; no retry on 4xx.

### Error Table — rows added

| Code | Condition | Result |
|---|---|---|
| `PROJ_SIGN_IN_NEEDED` (existing) | No GitHub sign-in | Nothing sent |
| `PROJ_ISSUES_DISABLED` | GitHub answers 410, or 404 on the issues path of a readable repository | Nothing sent |
| `PROJ_ISSUE_HOST_UNSUPPORTED` | The repository is not on github.com | Nothing sent |

### Gaps

None.

## Amendment 2026-02-28 — Getting a GitHub repository onto this computer (PRJ-CL-1 to PRJ-CL-9) (Approved)

> **Status:** Approved by the user 2026-02-28 ("approve all, go with your recommendations"), with the HLD changes of revision 0.79.0. Source: the user's request of 2026-02-28 (add a code repository to a workspace from its GitHub address, choosing the branch). User decisions 2026-02-28: a downloaded repository goes in `~/ordin/code` by default and the person may choose another folder; when its link is removed the person is offered to keep or delete the copy. **derivedFromHld:** 0.79.0 (ADR-129). Counterparts: ServiceApi.md SVC-CL-1 to SVC-CL-7, ScreensModule.md SM-CL-1 to SM-CL-9, ErrorHandling.md EH-CL-1, phase 2C W-CL-1 to W-CL-3.
>
> Evidence read: this spec's §3 *Credentials and remotes* (HTTPS on the remote's host, token from `identity.access_token(CredentialKind::Github, None)` per operation, `GIT_NETWORK_TIMEOUT`, `PROJ_SIGN_IN_NEEDED`, `PROJ_REMOTE_UNREACHABLE`, `PROJ_RATE_LIMITED`); PROJ-SSH-1 (a chosen SSH key carries every git network operation on a GitHub repository); `crates/ordin-projects/src/ssh.rs:195` `github_repository(url) -> Option<String>` (`owner/name` of the SSH forms and `https://github.com/owner/name[.git]`); `crates/ordin-projects/src/sql/` (`sqlite_v1.sql` to `sqlite_v3.sql`); Data Model (`projects`, `language_server_answers`); SA-RECON-11 (a language server asks once per place); WorkspaceService.md:826 (a `git_repository_folder` link needs `<path>/.git`); `Cargo.toml:171` (`trash = "5.2.9"`, a workspace dependency already used by `ordin-files`).

- **PRJ-CL-1 What is added.** Ordin can make a local copy of a GitHub repository (a *downloaded repository*): it lists the repository's branches, clones one branch into a folder on the person's computer, reports progress, can be cancelled, remembers which folders it made, and can later move such a folder to the operating system's bin. The copy is an ordinary repository: it is then linked to a workspace as a `git_repository_folder` exactly as a folder the person chose (WorkspaceService.md, unchanged), and every later operation (open, tasks, editor, terminal, commit, push, language-server question) is the existing one. Only github.com is served; a GitLab address is refused with `PROJ_CLONE_ADDRESS_INVALID` (*assumed here*, SA-CL-01). Desktop program only: the personal server has no person's computer to clone onto.

- **PRJ-CL-2 Constants** (*chosen here*).

  | Constant | Value | Reason |
  |---|---|---|
  | `CLONE_PARENT_DEFAULT` | `<home>/ordin/code` (`%USERPROFILE%\ordin\code` on Windows), home from `std::env::home_dir()` (no new crate), in `ordin_types::paths::plain_form` | User decision 2026-02-28 |
  | `CLONE_BRANCHES_MAX` | 5 000 | A branch list beyond this is truncated, `truncated = true` |
  | `CLONES_RUNNING_MAX` | 3 | Clones running at once; a fourth → `PROJ_CLONE_BUSY` |
  | `CLONE_PROGRESS_KEPT` | 10 minutes after a clone ends | Then `clone_progress` → `PROJ_CLONE_UNKNOWN` |
  | `CLONE_NETWORK_ATTEMPTS` | 3, 2 s then 4 s apart, ±20 % jitter | A network failure before any object arrived; none after objects arrived |

- **PRJ-CL-3 Public interface** (added to `ProjectService`):

  ```rust
  pub async fn remote_branches(&self, address: &str) -> Result<RemoteBranches, ProjectError>;
  pub async fn start_clone(&self, address: &str, branch: &str, parent: Option<std::path::PathBuf>) -> Result<CloneId, ProjectError>;
  pub fn clone_progress(&self, id: CloneId) -> Result<CloneProgress, ProjectError>;
  pub fn cancel_clone(&self, id: CloneId) -> Result<(), ProjectError>;
  pub async fn clone_removal_facts(&self, path: &std::path::Path) -> Result<CloneRemovalFacts, ProjectError>;
  pub async fn delete_downloaded_copy(&self, path: &std::path::Path) -> Result<(), ProjectError>;
  ```

  The types are phase 2C W-CL-1 to W-CL-3: `RemoteBranches { repository, default_branch, branches, truncated, default_parent }`, `CloneId` (UUIDv7), `CloneProgress { state, received_objects, total_objects, received_bytes, path, existing, error }` with `state` one of `running`, `done`, `failed`, `cancelled`, and `CloneRemovalFacts { downloaded_by_ordin, uncommitted_files, unpushed_commits, stashes }`.

- **PRJ-CL-4 `remote_branches`.** (1) `github_repository(address)` → `owner/name`, else `PROJ_CLONE_ADDRESS_INVALID` with no network call. (2) Open an anonymous remote at `https://github.com/<owner>/<name>.git` (at the SSH address of PROJ-SSH-1/PROJ-SSH-7 when a key is chosen) and connect for fetch, as `git ls-remote` would, on a blocking thread with `GIT_NETWORK_TIMEOUT`. Over HTTPS the first attempt sends no credential (a public repository needs none, SA-CL-02); when GitHub asks for one, the §3 step 2 callback answers once with the token, and `CRED_SIGN_IN_REQUIRED` → `PROJ_SIGN_IN_NEEDED`. (3) An authentication failure with a token, or a 404, → `PROJ_CLONE_NOT_FOUND` (GitHub answers a private repository the person cannot read as not found). (4) `branches` = the names under `refs/heads/`, sorted with the default first and the rest by byte order, at most `CLONE_BRANCHES_MAX`; `default_branch` = the target of the remote `HEAD` symbolic reference, else `main` when listed, else the first name; no branch at all → `PROJ_CLONE_EMPTY`. (5) `default_parent` = `CLONE_PARENT_DEFAULT`. Network failures and rate limits map as §3 step 3. Nothing is written to disk.

- **PRJ-CL-5 `start_clone`.** Checks, in order, before the call returns: (1) the address as PRJ-CL-4 step 1; `branch` 1–255 bytes with no control character and valid as `refs/heads/<branch>` (`git2::Reference::is_valid_name`), else `PROJ_CLONE_BRANCH_GONE`. (2) `parent` = the given path or `CLONE_PARENT_DEFAULT`; it must be absolute, else `PROJ_CLONE_TARGET_REFUSED`; `rules.is_protected_location(parent)` → `PROJ_CLONE_TARGET_REFUSED`; `CLONE_PARENT_DEFAULT` is created with `create_dir_all` when absent, a chosen parent must already exist (`PROJ_CLONE_TARGET_REFUSED`). (3) The target is `<parent>/<name>`. When it exists: a repository whose `origin` URL gives the same `owner/name` through `github_repository` → no clone is made; a clone record (PRJ-CL-7) is **not** written, since Ordin did not make it; the clone id answers `done` at once with `existing = true` and its `path`; its checked-out branch is left as it is (SA-CL-03). Anything else at the target (a file, a folder holding anything, another repository) → `PROJ_CLONE_TARGET_TAKEN`. (4) A target already being cloned by a running clone → `PROJ_CLONE_BUSY`, and `CLONES_RUNNING_MAX` running → `PROJ_CLONE_BUSY`. Then the call returns the `CloneId` and the clone runs on a blocking thread:
  1. Clone into `<parent>/.<name>.ordin-partial-<CloneId>` with `git2::build::RepoBuilder`, `branch(branch)`, the fetch options of PRJ-CL-4 step 2 (credentials as there; SSH under PROJ-SSH-1) and a `transfer_progress` callback that stores `received_objects`, `total_objects`, `received_bytes` and returns `false` once `cancel_clone` was called.
  2. Set `origin`'s URL to `https://github.com/<owner>/<name>.git` (no user, no token; SA-CL-04), whatever address form was typed. A chosen SSH key still carries later operations (PROJ-SSH-1).
  3. Rename the partial folder to the target. The rename is the only step that makes the target appear, so no partial repository is ever at the target; a target that appeared meanwhile → `PROJ_CLONE_TARGET_TAKEN`.
  4. Write the clone record (PRJ-CL-7); `state = done`, `path` = the target in plain form.
  On failure or cancel, the partial folder is removed (`remove_dir_all`, a failure logged `clone.cleanup_failed` with the clone id only) and `state` is `failed` with `error` or `cancelled`. Error mapping: the branch not on the remote → `PROJ_CLONE_BRANCH_GONE`; not found or no access → `PROJ_CLONE_NOT_FOUND`; sign-in → `PROJ_SIGN_IN_NEEDED`; network, after `CLONE_NETWORK_ATTEMPTS` when no object had arrived → `PROJ_REMOTE_UNREACHABLE`; rate limit → `PROJ_RATE_LIMITED`; no space or a write refused (`ENOSPC`, `EACCES`, `EROFS` and their Windows equivalents) → `PROJ_CLONE_DISK`; any other libgit2 error → `PROJ_GIT_FAILED`. No time limit applies to the whole clone; `GIT_NETWORK_TIMEOUT` applies to each network read.

- **PRJ-CL-6 `clone_progress` and `cancel_clone`.** Progress lives in memory only, per `CloneId`, until `CLONE_PROGRESS_KEPT` after the end; an unknown or expired id → `PROJ_CLONE_UNKNOWN`. `cancel_clone` on a running clone sets the cancel flag and returns at once; on an ended clone it does nothing and returns `Ok`. A program that stops during a clone leaves `.<name>.ordin-partial-*` folders: at start, every such folder directly inside `CLONE_PARENT_DEFAULT` is removed (chosen parents are not scanned; SA-CL-05).

- **PRJ-CL-7 The clone record.** Migration step 4, `(4, "downloaded repositories", include_str!("sql/sqlite_v4.sql"))`, appended to this crate's SQLite migrations; steps 1 to 3 are not edited. It only adds a table, so it is not destructive. Rollback: forward-only (SA-XC-07); the SQLite backup taken before migrating restores the earlier version.

  ```sql
  -- spec: ordin-desktop/components/ProjectService#PRJ-CL-7
  CREATE TABLE downloaded_repositories (
      path         TEXT PRIMARY KEY CHECK (length(path) BETWEEN 1 AND 4096),
      repository   TEXT NOT NULL CHECK (length(repository) BETWEEN 3 AND 201),
      branch       TEXT NOT NULL CHECK (length(branch) BETWEEN 1 AND 255),
      cloned_at    TEXT NOT NULL
  );
  ```

  `path` is the target in plain form, `repository` the `owner/name`. A clone onto a path that has a row (the earlier folder was deleted outside Ordin) replaces the row.

- **PRJ-CL-8 `clone_removal_facts`.** `downloaded_by_ordin` is true only when `path` (in plain form) has a `downloaded_repositories` row **and** the folder's `origin` still gives that row's `repository`; otherwise every count is 0 and nothing else is read. When true: `uncommitted_files` = the `git2` status entries that are not ignored and not `CURRENT` (untracked included); `unpushed_commits` = for each local branch, the commits reachable from it and from no `refs/remotes/origin/*` reference, counted once across branches; `stashes` = the stash count. Read-only; no network.

- **PRJ-CL-9 `delete_downloaded_copy`.** Refuses with `PROJ_CLONE_NOT_DOWNLOADED` unless PRJ-CL-8 gives `downloaded_by_ordin = true`. A project open on the place of that folder is closed first (`close_project`, with its language servers and terminals). The folder goes to the operating system's bin with `trash::delete`; a failure (no bin on that volume, or refused) → `PROJ_CLONE_BIN_UNAVAILABLE` and the folder is left untouched. Coding-task worktrees of that project under `WORKTREE_ROOT` are removed as at the project's close. The row is deleted after the move. Journal `downloaded_repository_deleted {}` (no path or name). Whether another workspace still links the folder is the Service API's check (ServiceApi.md SVC-CL-5), since this crate does not read workspaces.

### Assumptions

| ID | Assumption | Rationale | Impact if wrong |
|---|---|---|---|
| SA-CL-01 | github.com only | The request names GitHub; GitLab can follow on the same path | GitLab addresses are refused until added |
| SA-CL-02 | A public repository is listed and cloned with no credential | A person who has not signed in can still add a public repository | One extra round trip for private repositories |
| SA-CL-03 | An existing copy of the same repository is linked as it is, without switching its branch | Switching could disturb the person's own work in that folder | The person switches branch in the git views after adding |
| SA-CL-04 | `origin` is always stored as the HTTPS address | Keeps the token out of `.git/config` and matches §3; a chosen SSH key still applies | None for git; another tool reading `origin` sees HTTPS |
| SA-CL-05 | Leftover partial folders are cleaned only under the default parent | A chosen parent is the person's own folder; Ordin does not scan it | A `.…ordin-partial-…` folder may remain in a chosen parent after a crash |

### Error Table — rows added

| Condition | Status | Code | Response Body |
|---|---|---|---|
| The address is not a GitHub repository address | `Err(permanent)` | `PROJ_CLONE_ADDRESS_INVALID` | `{"error":"That isn't a GitHub repository address. Paste the address from the repository's page on github.com.","code":"PROJ_CLONE_ADDRESS_INVALID","action":null}` |
| Not found, or the person cannot read it | `Err(permanent)` | `PROJ_CLONE_NOT_FOUND` | `{"error":"GitHub can't find that repository, or you don't have access to it.","code":"PROJ_CLONE_NOT_FOUND","action":null}` |
| The repository has no branches | `Err(permanent)` | `PROJ_CLONE_EMPTY` | `{"error":"That repository is empty, so there's nothing to get yet.","code":"PROJ_CLONE_EMPTY","action":null}` |
| The branch is not on GitHub (deleted since listing, or invalid) | `Err(permanent)` | `PROJ_CLONE_BRANCH_GONE` | `{"error":"That branch isn't on GitHub any more. Choose another branch.","code":"PROJ_CLONE_BRANCH_GONE","action":null}` |
| The target holds something else | `Err(permanent)` | `PROJ_CLONE_TARGET_TAKEN` | `{"error":"There's already a folder with that name there. Choose another folder.","code":"PROJ_CLONE_TARGET_TAKEN","action":null}` |
| The parent is protected, relative or missing | `Err(permanent)` | `PROJ_CLONE_TARGET_REFUSED` | `{"error":"Ordin can't put a repository in that folder. Choose another folder.","code":"PROJ_CLONE_TARGET_REFUSED","action":null}` |
| No space, or writing refused | `Err(permanent)` | `PROJ_CLONE_DISK` | `{"error":"There isn't enough space, or Ordin can't write to that folder.","code":"PROJ_CLONE_DISK","action":null}` |
| Three clones running, or this target being cloned | `Err(retryable)` | `PROJ_CLONE_BUSY` | `{"error":"Ordin is already getting this or other repositories. Try again when they finish.","code":"PROJ_CLONE_BUSY","action":null}` |
| Unknown or expired clone id | `Err(permanent)` | `PROJ_CLONE_UNKNOWN` | `{"error":"That download isn't running any more.","code":"PROJ_CLONE_UNKNOWN","action":null}` |
| Deleting a folder Ordin did not download | `Err(permanent)` | `PROJ_CLONE_NOT_DOWNLOADED` | `{"error":"Ordin only deletes copies it downloaded itself.","code":"PROJ_CLONE_NOT_DOWNLOADED","action":null}` |
| The bin cannot take the folder | `Err(permanent)` | `PROJ_CLONE_BIN_UNAVAILABLE` | `{"error":"The folder couldn't be moved to the bin, so it was left where it is.","code":"PROJ_CLONE_BIN_UNAVAILABLE","action":null}` |
| Sign-in needed / network / rate limit | as §3 | `PROJ_SIGN_IN_NEEDED` / `PROJ_REMOTE_UNREACHABLE` / `PROJ_RATE_LIMITED` (existing) | existing bodies |

### Security, performance and observability

- The token is used only inside the §3 credentials callback and never reaches `origin`, a log, an error, `CloneProgress` or the record (SA-CL-04). Logs: `clone.started {clone_id}`, `clone.ended {clone_id, state, code, objects, elapsed_ms}`, `clone.cleanup_failed {clone_id}`; no address, owner, name, branch or path.
- The cloned repository runs no code: libgit2 runs no hooks, and language servers still wait for the person's answer (SA-RECON-11). Checkout writes only below the partial folder; libgit2's path checks refuse `..` and `.git` entries.
- `remote_branches` p95 < 3 s for a repository of 1 000 branches on a 20 ms link. `clone_progress` answers from memory in < 5 ms.

```gherkin
Feature: Getting a GitHub repository onto this computer (PRJ-CL)

  Scenario: Happy path — list branches of a public repository
    Given a wiremock'd GitHub serving acme/portal with branches main, release and HEAD -> main
    When remote_branches("https://github.com/acme/portal") is called while signed out
    Then the result has repository "acme/portal", default_branch "main", branches ["main","release"], truncated false
    And no token was read

  Scenario Outline: Every accepted address form
    When remote_branches("<address>") is called
    Then the repository is "acme/portal"
    Examples:
      | address                               |
      | https://github.com/acme/portal        |
      | https://github.com/acme/portal.git    |
      | git@github.com:acme/portal.git        |

  Scenario: Error — not a GitHub address
    When remote_branches("https://gitlab.com/acme/portal") is called
    Then it fails with PROJ_CLONE_ADDRESS_INVALID and no connection was made

  Scenario: Error — private repository while signed out
    Given acme/secret asks for credentials and no GitHub sign-in exists
    When remote_branches("https://github.com/acme/secret") is called
    Then it fails with PROJ_SIGN_IN_NEEDED

  Scenario: Error — no access
    Given the person is signed in and GitHub answers 404 for acme/secret
    When remote_branches("https://github.com/acme/secret") is called
    Then it fails with PROJ_CLONE_NOT_FOUND

  Scenario: Error — empty repository
    Given acme/blank has no branches
    When remote_branches("https://github.com/acme/blank") is called
    Then it fails with PROJ_CLONE_EMPTY

  Scenario: Happy path — clone a chosen branch into the default folder
    Given ~/ordin/code does not exist
    When start_clone("https://github.com/acme/portal", "release", None) runs to the end
    Then ~/ordin/code/portal exists with branch "release" checked out
    And its origin is "https://github.com/acme/portal.git"
    And downloaded_repositories holds a row for that path
    And no file under it, and no log line, contains the token

  Scenario: Happy path — a chosen folder
    When start_clone("git@github.com:acme/portal.git", "main", Some("/Users/sam/src")) runs to the end
    Then /Users/sam/src/portal exists with branch "main" checked out

  Scenario: Edge — the same repository is already there
    Given /Users/sam/src/portal is a clone of acme/portal on branch "main"
    When start_clone("https://github.com/acme/portal", "release", Some("/Users/sam/src")) is called
    Then clone_progress answers done with existing true and path "/Users/sam/src/portal"
    And the checked-out branch is still "main" and no row is written

  Scenario: Error — the target is taken
    Given /Users/sam/src/portal is a folder holding notes.txt
    When start_clone("https://github.com/acme/portal", "main", Some("/Users/sam/src")) is called
    Then it fails with PROJ_CLONE_TARGET_TAKEN

  Scenario: Error — a protected parent
    When start_clone("https://github.com/acme/portal", "main", Some("/System")) is called
    Then it fails with PROJ_CLONE_TARGET_REFUSED

  Scenario: Error — the branch was deleted after listing
    Given branch "release" is removed from acme/portal after remote_branches
    When start_clone("https://github.com/acme/portal", "release", None) runs
    Then clone_progress answers failed with PROJ_CLONE_BRANCH_GONE
    And neither ~/ordin/code/portal nor any .portal.ordin-partial-* folder exists

  Scenario: Error — the network drops part-way
    Given the connection closes after 40% of the objects
    When the clone runs
    Then clone_progress answers failed with PROJ_REMOTE_UNREACHABLE and no folder is left

  Scenario: Error — the disk is full
    Given writing below ~/ordin/code fails with ENOSPC
    When the clone runs
    Then clone_progress answers failed with PROJ_CLONE_DISK and no folder is left

  Scenario: Error — a fourth clone
    Given three clones are running
    When start_clone is called again
    Then it fails with PROJ_CLONE_BUSY

  Scenario: Cancel
    Given a clone is running
    When cancel_clone is called
    Then clone_progress answers cancelled and no folder is left at the target

  Scenario: Error — unknown clone id
    When clone_progress is called with an id never issued
    Then it fails with PROJ_CLONE_UNKNOWN

  Scenario: Removal facts of a downloaded copy with work in it
    Given ~/ordin/code/portal was downloaded by Ordin, has 2 changed files, 1 commit not on origin and 1 stash
    When clone_removal_facts("~/ordin/code/portal") is called
    Then the facts are downloaded_by_ordin true, uncommitted_files 2, unpushed_commits 1, stashes 1

  Scenario: A folder the person chose is never offered for deletion
    Given /Users/sam/src/portal has no downloaded_repositories row
    When clone_removal_facts is called for it
    Then downloaded_by_ordin is false
    And delete_downloaded_copy for it fails with PROJ_CLONE_NOT_DOWNLOADED

  Scenario: Delete moves the copy to the bin
    Given ~/ordin/code/portal was downloaded by Ordin
    When delete_downloaded_copy is called
    Then the folder is in the operating system's bin and its row is gone

  Scenario: Error — the bin refuses
    Given the bin cannot take ~/ordin/code/portal
    When delete_downloaded_copy is called
    Then it fails with PROJ_CLONE_BIN_UNAVAILABLE and the folder is unchanged
```

### Gaps

None.

## Amendment 2026-12-06 — Language servers the person installed, and a default check command per language (PRJ-LSF-1 to PRJ-LSF-6, PRJ-CHK-1 to PRJ-CHK-5)

> **Status:** Approved by the user 2026-12-06 ("approve, go with your recommendations"). Source: user decision 2026-12-05 ("apply recommendations": Ordin stops downloading language servers and uses the ones the person installs; each language gets a default check command); HLD ADR-131 (amends ADR-055 and ADR-056); 05 — Tech stack, *Language servers* row as amended 2026-12-06. Counterparts: SetupAssistant.md amendment 2026-12-06 (SET-LSF-1 to SET-LSF-9); ServiceApi.md SVC-CG-1 (the catalogue line for `projects.set_language_server_path`, PRJ-LSF-4). Every section above stays in force except where this amendment changes it.
>
> Evidence read: this spec's *Boundary interfaces* (the first languages and servers; `ServerInstaller`, `ServerLaunch`), `LanguagePlugin` and its validation rows, SA-CLOSE-02, SA-CLOSE-03, SA-RECON-11, SA-RECON-12, Internal Logic 1 (`open_project`), 6 (`set_check_commands`) and the language-plug-in steps 1 to 5, the Data Model tables `projects` and `language_plugins`, the Error Table row `PROJ_SERVER_INSTALL_FAILED`.

### Language servers

- **PRJ-LSF-1 The first languages and servers** (replaces the paragraph after `ServerPin`). Go `gopls`; Rust `rust-analyzer`; TypeScript `typescript-language-server`, started with `--stdio`. Each is the person's own install, found on `PATH`, in the folders its installer uses, or at the program file the person sets (PRJ-LSF-4); finding and the version check are the Setup Assistant's (SetupAssistant.md SET-LSF-3 to SET-LSF-6). Java's row is kept in the list of languages (ADR-024) and is not offered: `reconcile` never makes a `java` plug-in `available`, `language_plugins` does not return one, and `configure_language("java", …)` → `PROJ_LANGUAGE_NOT_OFFERED`. The TypeScript 7 built-in server and the `jdtls` pin are withdrawn.
- **PRJ-LSF-2 Which server and which version.** SA-CLOSE-02 becomes: per offered language, `approved_servers` is the one SET-LSF-3 name and `default_server` is that name. `ServerPin.version` is the tested version: the organisation profile's `language_servers[]` entry's `version` for the language when there is one, else the build table's entry's `version` (SetupAssistant.md SET-REC-1) when there is one, else the empty string, which accepts any readable version. The profile's and table's `platforms` data is no longer read.
- **PRJ-LSF-3 `ServerInstaller` finds; it does not install.**

```rust
/// Mine (owned here; implemented by the program over `SetupAssistant::ensure_language_server(language,
/// &pin.name, &pin.version, set_path) -> LanguageServerLaunch`, SetupAssistant.md SET-LSF-2): finds the
/// person's own language server and checks its version. Installs nothing. On failure the `String` is
/// the Setup Assistant's error code.
#[async_trait::async_trait]
pub trait ServerInstaller: Send + Sync {
    async fn ensure(&self, language: &str, server: &ServerPin, set_path: Option<&std::path::Path>)
        -> Result<ServerLaunch, String>;
}
```

  Internal Logic step 3 calls `installer.ensure(language, pin, plugin.server_path)`. The state `installed` of `LanguagePlugin` now means found and checked; the state names do not change. A failure maps by the returned code: `SETUP_LANGUAGE_SERVER_NOT_FOUND` → `PROJ_SERVER_NOT_FOUND`, carrying the Setup Assistant's message id (`setup-language-server-missing-<language>`, with its install command) for the editor and Settings › Code; `SETUP_LANGUAGE_SERVER_PATH_INVALID` → `PROJ_SERVER_PATH_INVALID`; `SETUP_LANGUAGE_SERVER_UNTESTED` and `SETUP_LANGUAGE_SERVER_CHECK_FAILED` → `PROJ_SERVER_CHECK_FAILED`; `SETUP_LANGUAGE_SERVER_NOT_APPROVED` → `PROJ_LANGUAGE_NOT_OFFERED`. In every case the editor's line is "highlighted · no language server" and nothing starts. `PROJ_SERVER_INSTALL_FAILED` is no longer produced.
- **PRJ-LSF-4 The program file the person sets.** `LanguagePlugin` gains `#[serde(skip_serializing_if = "Option::is_none")] pub server_path: Option<String>`, stored in a new nullable column `language_plugins.server_path TEXT CHECK (server_path IS NULL OR length(server_path) <= 4096)` (an additive migration: the next `sqlite_vN.sql` and its PostgreSQL pair, numbered when built). It is set through a new method and Service API command `projects.set_language_server_path { language, path: Option<String> }` (scope `Any`, desktop and server alike), added to this spec's catalogue line:

```rust
/// Sets or clears the program file of a language's server (ADR-131). The file is checked when the
/// server next starts, not here.
pub async fn set_language_server_path(&self, language: &str, path: Option<String>)
    -> Result<LanguagePlugin, ProjectError>;
```

  Language not offered → `PROJ_LANGUAGE_NOT_OFFERED`. `path` trimmed; empty → treated as `None`; not absolute, over 4096 bytes, or containing a NUL → `PROJ_SERVER_PATH_INVALID` and nothing stored. Stored, then every running instance of the language is stopped so its next start uses the new file; journal `language_server_path_set {language, set: bool}` (the path itself is not journalled). A store error → `PROJ_DATASTORE_UNAVAILABLE`.
- **PRJ-LSF-5 What the screens read.** `language_plugins()` returns, per offered language, `server_path` and the last outcome of `ensure` since Ordin started: `server_found: Option<ServerFound>` where `ServerFound { version: String, source: String }` (`source` is `set_path`, `path` or `own_folder`, from the Setup Assistant's log fields of SET-LSF-8, returned with the launch), or `server_missing: Option<String>` holding the message id of PRJ-LSF-3. Both absent until the language's server has been looked for once. *Assumed here, SA-LSF-02:* `LanguageServerLaunch` and `ServerLaunch` gain `version: String` and `source: String` so this outcome needs no second call; SetupAssistant.md SET-LSF-8 fills them.
- **PRJ-LSF-6 Unchanged.** The person's yes once per repository (SA-RECON-11) is still asked before any server starts; the server's environment is still built from SA-RECON-12's list, plus `ServerLaunch.env`.

### Default check commands

- **PRJ-CHK-1 Detected once per project** (amends SA-CLOSE-03's sentence "Default when none are set: none"). When `open_project` opens a project whose `check_commands_defaulted` is `0` — a new project, or one opened before this amendment that the person never set — it looks at the project folder's root only (no sub-folder is read) and writes the list of PRJ-CHK-2 to `check_commands`, then sets `check_commands_defaulted = 1` in the same transaction. A project with `check_commands_defaulted = 1` is never detected again, so a list the person changed or cleared stays as they left it. `set_check_commands` also sets `check_commands_defaulted = 1`. Journal `check_commands_defaulted {project_id, count}` (the commands are not journalled).
- **PRJ-CHK-2 The commands.** Markers are regular files at the root; each found marker adds its commands, in this order:

  | Marker at the root | Commands added |
  |---|---|
  | `go.mod` | `go test ./...` |
  | `Cargo.toml` | `cargo test` |
  | `tsconfig.json` | `npx tsc --noEmit` |
  | `package.json` whose `scripts.test` is a string other than npm's placeholder `echo "Error: no test specified" && exit 1` | `npm test` |

  No marker → the list stays empty, the screens show "No checks set" and no check runs, as before. A `package.json` over 1 MiB, unreadable or not a JSON object adds nothing and is not an error. The result passes Internal Logic 6's trimming and limits by construction (at most 4 commands).
- **PRJ-CHK-3 Editable.** The person changes the list on the project's settings screen through `projects.set_check_commands`, as SA-CLOSE-03 states. A default command runs through the same path as any check (Internal Logic, checks step 1): `declared_check` is true for it, and the Rules Engine decides it.
- **PRJ-CHK-4 Data.** `projects` gains `check_commands_defaulted INTEGER NOT NULL DEFAULT 0 CHECK (check_commands_defaulted IN (0, 1))`, in the same additive migration as PRJ-LSF-4. Internal Logic 1's clause "`check_commands` starts empty" is replaced by PRJ-CHK-1.
- **PRJ-CHK-5 Errors.** Reading a marker fails with an input-output error other than "not found" → that marker adds nothing, the line `projects.check_defaults_unreadable` (`project_id`, `marker`) is logged at `warn`, and the project still opens. Writing the list fails → `PROJ_DATASTORE_UNAVAILABLE` and the project does not open, as any other store failure in `open_project`.

### Error Table (added and changed rows)

| Condition | Status | Code | Response Body |
|---|---|---|---|
| The language's server is not on this computer (SET-LSF-7) | `Err(permanent)` | `PROJ_SERVER_NOT_FOUND` | `{"error":"<the sentence of setup-language-server-missing-<language>, naming its install command>","code":"PROJ_SERVER_NOT_FOUND","action":null}` |
| The set program path is invalid, at `set_language_server_path` or at start | `Err(permanent)` | `PROJ_SERVER_PATH_INVALID` | `{"error":"There's no program at the path you set for this language helper. Choose its file again in Settings › Code.","code":"PROJ_SERVER_PATH_INVALID","action":null}` |
| The server's version could not be read, or is not the tested version | `Err(retryable)` for an unreadable version, `Err(permanent)` for an untested one | `PROJ_SERVER_CHECK_FAILED` | `{"error":"Ordin couldn't check the language server's version.","code":"PROJ_SERVER_CHECK_FAILED","action":"try_again"}` (retryable) / `…,"action":null}` (permanent) |
| A language Ordin does not offer (Java, or any other) | `Err(permanent)` | `PROJ_LANGUAGE_NOT_OFFERED` | — (internal; the screens list offered languages only) |
| A root marker could not be read when the project opened | logged, not returned | — | log `projects.check_defaults_unreadable` |
| `PROJ_SERVER_INSTALL_FAILED` | — | withdrawn (PRJ-LSF-3) | no longer produced |

### Acceptance Criteria (Gherkin) — added scenarios

```gherkin
  Scenario: Happy path — a Go file opens with the person's gopls (PRJ-LSF-1, PRJ-LSF-3)
    Given the person said yes to language servers on the repository
    And the installer finds gopls version "0.20.0" on PATH
    When editor_open is called for "main.go"
    Then the editor line is "Go · gopls · Running"
    And the go plug-in is installed with server_found version "0.20.0" and source "path"

  Scenario: Error path — gopls is missing (PRJ-LSF-3)
    Given the person said yes to language servers on the repository
    And the installer answers SETUP_LANGUAGE_SERVER_NOT_FOUND for "go"
    When editor_open is called for "main.go"
    Then the editor line is "highlighted · no language server"
    And starting fails with PROJ_SERVER_NOT_FOUND carrying message id "setup-language-server-missing-go"
    And language_plugins returns go with server_missing "setup-language-server-missing-go"

  Scenario: Happy path — the person sets the server's program file (PRJ-LSF-4)
    Given a running rust-analyzer instance for project "rates"
    When set_language_server_path("rust", Some("/opt/ra/rust-analyzer")) is called
    Then the rust plug-in's server_path is "/opt/ra/rust-analyzer"
    And the running instance is stopped
    And the next start calls the installer with set_path "/opt/ra/rust-analyzer"
    And the journal has language_server_path_set with set true and no path

  Scenario: Error path — a relative program path is refused (PRJ-LSF-4)
    When set_language_server_path("go", Some("bin/gopls")) is called
    Then it fails with PROJ_SERVER_PATH_INVALID and server_path is unchanged

  Scenario: Error path — Java is not offered (PRJ-LSF-1)
    When language_plugins is called
    Then no plug-in for "java" is returned
    And configure_language("java", None, true, "{}") fails with PROJ_LANGUAGE_NOT_OFFERED

  Scenario: Edge case — a version the company did not test (PRJ-LSF-2, PRJ-LSF-3)
    Given the profile's language_servers entry for "go" names version "0.20.0"
    And the installer answers SETUP_LANGUAGE_SERVER_UNTESTED
    When a Go file's server is started
    Then it fails with PROJ_SERVER_CHECK_FAILED and nothing starts

  Scenario Outline: Happy path — a new project gets its language's check commands (PRJ-CHK-1, PRJ-CHK-2)
    Given a new repository whose root holds <markers>
    When open_project is called on it
    Then the project's check_commands are <commands>
    And check_commands_defaulted is 1

    Examples:
      | markers                                                     | commands                          |
      | go.mod                                                      | ["go test ./..."]                 |
      | Cargo.toml                                                  | ["cargo test"]                    |
      | tsconfig.json and package.json with scripts.test "vitest"   | ["npx tsc --noEmit", "npm test"]  |
      | go.mod and package.json with npm's placeholder test script  | ["go test ./..."]                 |
      | README.md only                                              | []                                |

  Scenario: Edge case — only the root is read (PRJ-CHK-1)
    Given a new repository whose only go.mod is at "services/api/go.mod"
    When open_project is called on it
    Then the project's check_commands are []

  Scenario: Edge case — a list the person cleared is not filled again (PRJ-CHK-1, PRJ-CHK-3)
    Given project "rates" was opened with ["cargo test"] and the person then set its check commands to []
    When "rates" is closed and opened again
    Then its check_commands are []

  Scenario: Edge case — an older project the person never set gets its defaults once (PRJ-CHK-1, PRJ-CHK-4)
    Given project "rates" has check_commands [] and check_commands_defaulted 0, and its root holds Cargo.toml
    When open_project is called on its place
    Then its check_commands are ["cargo test"] and check_commands_defaulted is 1

  Scenario: Error path — an unreadable package.json adds nothing and the project opens (PRJ-CHK-2, PRJ-CHK-5)
    Given a new repository whose root holds go.mod and a package.json that is not JSON
    When open_project is called on it
    Then the project opens with check_commands ["go test ./..."]
```

### Gaps

None. ServiceApi.md's catalogue line for `projects.set_language_server_path` (PRJ-LSF-4): Closed by ServiceApi.md SVC-CG-1.


## Amendment 2026-12-06 — Several coding runs and workflows that change code (PRJ-MR-1 to PRJ-MR-3, PRJ-WFC-1 to PRJ-WFC-6) (UX-A94, UX-A95; Approved)

> **Status:** Approved by the user 2026-12-06 ("approve, go with your recommendations"). Source: HLD revision 0.83.0, UX-A94 (two runs changing one file are shown before either is accepted) and UX-A95 (a workflow's coding steps build on each other; committing to the run's own branch only when the workspace's switch and the workflow's switch are both on, after its checks pass; push, pull request and merge always ask), approved by the user 2026-12-05. **derivedFromHld:** 0.83.0. Amends SA-RECON-08 (the Crew Orchestrator now calls `start_coding_task`, CrewOrchestrator.md CO-CODE-2) and SA-RECON-04 (one more place this service commits: a workflow run's own branch). Every other section above stays in force. Counterparts: CrewOrchestrator.md CO-CODE-1 to CO-CODE-7; SessionSupervisor.md SUP-CODE-1 to SUP-CODE-5.
>
> Evidence read: Purpose (each coding task in its own worktree on `ordin/<task>`; change set accepted entry by entry with a three-way merge, ADR-053); `crates/ordin-projects/src/tasks.rs:86-100` (`start_coding_task(StartCodingTask)`, `free_branch`, `attempt_group_id`); Internal Logic 5, 7 (check commands under the Rules Engine), 10 (engineer's commit and push), 11 (review decisions); SA-RECON-04, SA-RECON-08; Service API commands list (`projects.review`, `projects.decide_entry`, `projects.push`).

- **PRJ-MR-1 Overlap marks.** `projects.review` marks every change-set entry whose path is also in another open change set of the same project (another coding task still `working` or not yet fully decided) with `also_changed_by: Vec<CodingTaskId>`; the screen reads it as "Also changed by [other run]" on both runs' entries.
- **PRJ-MR-2 Accepting one.** When an entry is accepted (`decide_entry`) and the same path is open in another change set, that other entry gains `conflicts_with_accepted: true` and offers **Keep the accepted one** (reject this entry) and **Use this one** (accept this entry over the accepted change, through the same three-way merge, with the person's confirmation). Nothing is applied over an accepted change without that choice.
- **PRJ-MR-3 Branches stay apart.** Each coding task keeps its own branch and worktree as today; nothing here merges two tasks' branches.
- **PRJ-WFC-1 Building on an earlier copy.** `StartCodingTask` gains `based_on: Option<CodingTaskId>` (omitted when absent). `Some(t)`: the new worktree is created from task `t`'s worktree head (its uncommitted changes committed to `t`'s branch first, inside `t`'s worktree, as SA-RECON-04 already allows); `t` of another project → `CODE_BASE_INVALID`; `t` not found → `PROJ_TASK_NOT_FOUND`.
- **PRJ-WFC-2 The workflow's branch.** `commit_workflow_run(CommitWorkflowRun { crew_run_id, coding_task_id, workflow_name, workflow_commit_on }) -> Result<String, ProjectError>` (the request type and its steps: PRJ-CG-8) commits the task's worktree to a new local branch `workflow/<workflow name slug>/<YYYY-MM-DD>` (a free name, as `free_branch` finds one), never to the engineer's branch or working copy, and returns the branch name.
- **PRJ-WFC-3 Guarded by both switches.** It refuses with `PROJ_WORKFLOW_COMMIT_OFF` unless the workspace's "Workflows may commit to their own branch in [repository]" and the workflow's "Commit when it finishes" are both on: the workflow's is passed in `workflow_commit_on` (OrdinHost.md OH-WFC-1), the workspace's is read at commit time from the Workspace Service (WorkspaceService.md WS-CC-3; PRJ-CG-8). Turning the workspace's switch off refuses every workflow at once.
- **PRJ-WFC-4 Only after checks pass.** Before committing it runs the project's check commands in the worktree (step 7); any failure → `PROJ_WORKFLOW_CHECKS_FAILED { check }`, nothing is committed, and the changes stay in *Changes waiting*.
- **PRJ-WFC-5 Bring in, Push, Remove branch** (commands: PRJ-CG-4 to PRJ-CG-7). The branch appears in *Changes waiting* with **Bring in** (its diff against the working copy becomes a change set for review as usual, step 11), **Push…** and **Remove branch…** (a confirmation; deletes the local branch only).
- **PRJ-WFC-6 Push always asks.** Pushing a workflow branch, opening a pull request and merging always go through the approval card (Rules Engine `ask`, step 8); no switch, setting or workflow allows them without it. This differs from the engineer's own `projects.push`, which has no approval card.

### Error Table (rows added)

| Condition | Error | Code |
|---|---|---|
| `based_on` names a task of another project | `ProjectError::Invalid` | `CODE_BASE_INVALID` |
| `based_on` names no task | `ProjectError::TaskNotFound` | `PROJ_TASK_NOT_FOUND` |
| A switch is off at commit time | refused, changes stay waiting | `PROJ_WORKFLOW_COMMIT_OFF` |
| A check fails before the commit | refused, changes stay waiting | `PROJ_WORKFLOW_CHECKS_FAILED` |
| Push of a workflow branch rejected or expired at the approval card | nothing pushed | `PROJ_PUSH_DENIED` |

### Acceptance Criteria (Gherkin, added)

```gherkin
Feature: Several coding runs and workflows that change code

  Scenario: Happy path — two runs change one file (PRJ-MR-1)
    Given coding tasks A and B both change "src/lib.rs"
    When projects.review is called for A
    Then the entry for "src/lib.rs" is also_changed_by B

  Scenario: Edge case — accepting one run's change (PRJ-MR-2)
    Given A's entry for "src/lib.rs" is accepted
    Then B's entry for "src/lib.rs" is conflicts_with_accepted and nothing is applied over it

  Scenario: Happy path — a step builds on the earlier step (PRJ-WFC-1)
    Given coding task T1 has changed "a.rs"
    When start_coding_task is called with based_on T1
    Then the new worktree holds T1's change to "a.rs"

  Scenario: Error case — the workflow's switch is off (PRJ-WFC-3)
    Given the workspace allows workflow commits and the workflow's switch is off
    When commit_workflow_run is called
    Then it fails with PROJ_WORKFLOW_COMMIT_OFF and no branch is created

  Scenario: Error case — checks fail (PRJ-WFC-4)
    Given both switches are on and a check command fails
    When commit_workflow_run is called
    Then it fails with PROJ_WORKFLOW_CHECKS_FAILED and the changes stay in Changes waiting

  Scenario: Security — push always asks (PRJ-WFC-6)
    Given a workflow branch exists and both switches are on
    When Push is chosen
    Then the approval card is shown and nothing is pushed before it is approved
```

### Gaps

- **PRJ-WFC-G1** Closed by PRJ-CG-8's *Codes reconciled* (2026-12-06). `based_on`, `also_changed_by`, `conflicts_with_accepted`, `commit_workflow_run`, `CODE_BASE_INVALID`, `PROJ_WORKFLOW_COMMIT_OFF`, `PROJ_WORKFLOW_CHECKS_FAILED` are new names introduced here. `CODE_TASK_NOT_FOUND` and `PROJ_PUSH_DENIED` were not checked against this file's Error Table and must be reconciled with existing codes before approval.
- **PRJ-WFC-G2** Closed by PRJ-CG-8, WorkspaceService.md WS-CC-1 to WS-CC-6 and OrdinHost.md OH-WFC-1 to OH-WFC-4 (user decision 2026-12-06: the workspace's switch is stored with the workspace's settings, the workflow's in the workflow definition). Where the two switches are stored (the workspace's and the workflow's) is not named by UX-A95; their owner and the Service API commands that set them are not yet specified.

## Amendment 2026-12-06 — Commands the coding screens need: a link's project, overlap marks, a workflow run's branch, a run's request (PRJ-CG-1 to PRJ-CG-9) (UX-A94, UX-A95; Approved)

> **Status:** Approved by the user 2026-12-06 ("approve, go with your recommendations"). Source: plan 29 FU-003 and FU-004; ScreensModule.md gaps G-CG-1, G-CG-4, G-CG-5, G-CG-6 and G-CG-7; this file's amendment 2026-12-06 (PRJ-MR-1 to PRJ-MR-3, PRJ-WFC-1 to PRJ-WFC-6) and its gaps PRJ-WFC-G1 and PRJ-WFC-G2. **derivedFromHld:** 0.83.0. Every section above stays in force except where a bullet below says it amends one. Counterparts: WorkspaceService.md WS-CC-1 to WS-CC-6 (the workspace's switch); OrdinHost.md OH-WFC-1 to OH-WFC-4 (the workflow's switch); CrewOrchestrator.md CO-CODE-5 as amended; HomeAndSearch.md HS-RUN-1 to HS-RUN-4; ServiceApi.md SVC-CG-1 to SVC-CG-4.
>
> Evidence read: Public Interface (`project_for_place(place_id) -> Result<Option<Project>, ProjectError>`, Internal Logic 2.5; `review(project_id) -> Vec<ReviewTask>`; `ReviewTask { task: CodingTask, change_set: Option<ChangeSet>, new_problems: Vec<Problem> }`); the error enum (`PROJ_TASK_NOT_FOUND` `TaskNotFound`, `PROJ_PUSH_REFUSED` `PushRefused`, `PROJ_BRANCH_EXISTS`); the Error Table; Internal Logic 5.8 (cleanup on `settled` or `set_aside`), 10.1 and 10.2 (engineer's `branches`, `push` without force), 11 (review decisions); WorkspaceService.md `SourceLink { place_id: Option<PlaceId>, kind: SourceLinkKind::GitRepositoryFolder, … }`; ApprovalService.md `request(ApprovalRequest) -> ApprovalCard`, `wait(approval_id, deadline) -> WaitOutcome`, `withdraw(approval_id)`, `ApprovalAsker::Person`, `ActionProposal { action, destination, affects, consequence }`, `RejectStyle::Reject`; HandoverService.md Internal Logic 3 (a person's card through `approvals.request`); SessionSupervisor.md `StartRequest.coding_task_id`; 2C `CodingTask { id, request, … }`.

### From a link to its project (closes G-CG-1)

- **PRJ-CG-1 `projects.for_place`.** The existing `project_for_place(place_id)` (Internal Logic 2.5) is reached through a new Service API command `projects.for_place { place_id } -> Option<Project>` (scope `Local`, effect read). The screens read `workspaces.links { workspace_id }`, take the `place_id` of every link of kind `git_repository_folder`, and call `projects.for_place` for each. `None` means the repository is not open as a project; the screens then draw the row's `PROJ_NOT_FOUND` sentence (ScreensModule.md SM-CG-2's error row) and offer no children. A link with no `place_id` is never sent. A store error → `PROJ_DATASTORE_UNAVAILABLE`. No new method: the command calls `project_for_place` unchanged.

### Overlap marks (closes G-CG-4)

- **PRJ-CG-2 The field.** PRJ-MR-1 and PRJ-MR-2 are carried on `ReviewTask`, not on the 2C `ChangeSetEntry`, so the shared type is unchanged:

  ```rust
  pub struct ReviewTask {
      pub task: CodingTask,
      pub change_set: Option<ChangeSet>,
      pub new_problems: Vec<Problem>,
      /// One per entry of `change_set` whose path another open change set of the project also changes.
      #[serde(default, skip_serializing_if = "Vec::is_empty")]
      pub overlaps: Vec<EntryOverlap>,
  }
  #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
  #[serde(rename_all = "snake_case")]
  pub struct EntryOverlap {
      pub entry_id: ChangeSetEntryId,
      /// The other coding tasks whose open change sets change the same path; never this task.
      pub also_changed_by: Vec<CodingTaskId>,
      /// True when an entry of another change set for the same path is `accepted` (PRJ-MR-2).
      pub conflicts_with_accepted: bool,
  }
  ```
- **PRJ-CG-3 How it is worked out.** `review(project_id)` computes `overlaps` in the same read: an *open* change set is one whose task is `working`, or whose change set has at least one `pending` entry. For each `pending` entry of an open change set, `also_changed_by` lists every other task of the same project whose open change set has an entry for the same repository-relative path, in the order the tasks started; `conflicts_with_accepted` is true when an entry for that path in a change set of another task of the project is `accepted` and the change set was produced before this entry was decided. An entry with neither is left out of `overlaps`. Tasks of another project are never compared. Nothing is stored: the marks are recomputed on each read.

### A workflow run's branch (closes G-CG-6; with PRJ-CG-6 closes G-CG-5 and PRJ-WFC-G2)

- **PRJ-CG-4 The record.** `commit_workflow_run` (PRJ-WFC-2) records each branch it makes in a new table, added in the same additive migration as PRJ-LSF-4 (its PostgreSQL pair alike; numbered when built):

  ```sql
  CREATE TABLE workflow_branches (
      project_id      TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
      branch          TEXT NOT NULL CHECK (branch LIKE 'workflow/%' AND length(branch) <= 255),
      crew_run_id     TEXT NOT NULL,
      coding_task_id  TEXT NOT NULL,
      workflow_name   TEXT NOT NULL CHECK (length(workflow_name) BETWEEN 1 AND 120),
      commit_id       TEXT NOT NULL CHECK (length(commit_id) = 40),
      state           TEXT NOT NULL CHECK (state IN ('waiting', 'push_asked', 'pushed', 'brought_in', 'removed')),
      approval_id     TEXT,
      last_error      TEXT,
      created_at      TEXT NOT NULL,
      PRIMARY KEY (project_id, branch)
  );
  ```

  ```rust
  #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
  #[serde(rename_all = "snake_case")]
  pub struct WorkflowBranch {
      pub project_id: ProjectId,
      pub branch: String,
      pub crew_run_id: CrewRunId,
      pub coding_task_id: CodingTaskId,
      pub workflow_name: String,
      pub state: WorkflowBranchState,
      #[serde(skip_serializing_if = "Option::is_none")] pub approval_id: Option<ApprovalId>,
      /// The code of the last refused push (`PROJ_PUSH_DENIED` or `PROJ_PUSH_REFUSED`); cleared by the next push.
      #[serde(skip_serializing_if = "Option::is_none")] pub last_error: Option<String>,
      pub created_at: Timestamp,
  }
  #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
  #[serde(rename_all = "snake_case")]
  pub enum WorkflowBranchState { Waiting, PushAsked, Pushed, BroughtIn, Removed }
  ```

  On a successful `commit_workflow_run` the task's change set is held back: `review` leaves out every task whose id is the `coding_task_id` of a `workflow_branches` row in state `waiting`, `push_asked` or `pushed`, and the worktree is kept (cleanup, step 5.8, runs only on `settled` or `set_aside`). `workflow_branches(project_id) -> Result<Vec<WorkflowBranch>, ProjectError>`, Service API `projects.workflow_branches { project_id }` (scope `Local`, read), lists the rows not `removed` and not `brought_in`, newest first; ScreensModule.md SM-CG-9 draws one line per row.
- **PRJ-CG-5 Bring in.** `bring_in_workflow_branch(project_id, branch) -> Result<ReviewTask, ProjectError>`, Service API `projects.bring_in_branch { project_id, branch }` (scope `Local`, change). Project unknown or `closed` → `PROJ_NOT_FOUND`; no row for the branch, or its state is `brought_in` or `removed` → `PROJ_WORKFLOW_BRANCH_NOT_FOUND`. Otherwise, in one transaction, the row's state becomes `brought_in`, so the task's change set is listed by `review` again and its entries are decided one by one as any coding task's (Internal Logic 11); the branch itself is left as it is. A pending push card (state `push_asked`) is withdrawn first (`approvals.withdraw`). Journal `workflow_branch_brought_in { project_id, crew_run_id }`. Returns the task's `ReviewTask`.
- **PRJ-CG-6 Push through the approval card.** `push_workflow_branch(project_id, branch) -> Result<ApprovalId, ProjectError>`, Service API `projects.push_branch { project_id, branch } -> { approval_id }` (scope `Local`, change). Project unknown → `PROJ_NOT_FOUND`; no row in state `waiting` or `push_asked` → `PROJ_WORKFLOW_BRANCH_NOT_FOUND`; the repository has no remote → `PROJ_REMOTE_UNREACHABLE`. A row already `push_asked` returns its `approval_id` and asks nothing new. Otherwise: `approvals.request(ApprovalRequest { workspace_id: the project's, asked_by: ApprovalAsker::Person, question: "Push the branch <branch> to <repository>?", verb: "Push", where_line: the remote's host and repository, affects: [AffectedItem::Record { label: <branch> }], changes: "The branch <branch> and its commits are copied to <repository>. Nothing is merged.", content: None, reject_style: RejectStyle::Reject, show_details: false, proposal: ActionProposal { action: "push", destination: the remote's host and repository, affects: the same, consequence: the same text as changes }, asker: None, leaves_company: false })`, the same shape as HandoverService.md Internal Logic 3; store `approval_id`, state `push_asked`, clear `last_error`; return the id. A task of this service then waits with `approvals.wait(approval_id, None)` (a person's card never expires on its own, ApprovalService.md Internal Logic 4): `Approved` → push the branch to the project's remote without force, as Internal Logic 10.2 pushes, state `pushed`, journal `workflow_branch_pushed { project_id, crew_run_id }`; a refused push → state `waiting`, `last_error = "PROJ_PUSH_REFUSED"`; `Rejected` or `Expired` → state `waiting`, `last_error = "PROJ_PUSH_DENIED"`, nothing pushed. The screens reload *Changes waiting* on the card's `approval_decided` event. This service gains the port `Arc<ApprovalService>` (ApprovalService.md `request`, `wait`, `withdraw`); the Rules Engine is not asked, so no rule, setting or workflow can let a workflow branch be pushed without the card (PRJ-WFC-6). Opening a pull request and merging are not offered on a workflow branch in this release.
- **PRJ-CG-7 Remove branch.** `remove_workflow_branch(project_id, branch, confirmed: bool) -> Result<(), ProjectError>`, Service API `projects.remove_branch { project_id, branch, confirmed }` (scope `Local`, change). `confirmed = false` → `PROJ_REMOVE_NOT_CONFIRMED` and nothing changes (the screens send `true` only after the confirmation pattern, SM-CG-9). No row, or state `removed` → `PROJ_WORKFLOW_BRANCH_NOT_FOUND`; the engineer's working copy has the branch checked out → `PROJ_BRANCH_IN_USE`. Otherwise: withdraw a pending card, delete the local branch (git2; the remote is not touched), state `removed`, the task `set_aside` and cleaned up (step 5.8). Journal `workflow_branch_removed { project_id, crew_run_id }`. Only a branch recorded in `workflow_branches` can be removed here; the engineer's branches are never removed by this command.
- **PRJ-CG-8 Committing reads both switches** (amends PRJ-WFC-2 and PRJ-WFC-3; closes PRJ-WFC-G2 with WorkspaceService.md WS-CC-1 to WS-CC-6 and OrdinHost.md OH-WFC-1 to OH-WFC-4).

  ```rust
  pub struct CommitWorkflowRun {
      pub crew_run_id: CrewRunId,
      pub coding_task_id: CodingTaskId,
      /// The workflow's name, for the branch `workflow/<slug>/<YYYY-MM-DD>`; 1–120 characters.
      pub workflow_name: String,
      /// The workflow version's `commit_when_finishes` (OrdinHost.md OH-WFC-1), read by the Crew Orchestrator.
      pub workflow_commit_on: bool,
  }
  pub async fn commit_workflow_run(&self, req: CommitWorkflowRun) -> Result<String, ProjectError>;
  ```

  Steps: (1) the task unknown → `PROJ_TASK_NOT_FOUND`; (2) `workflow_commit_on` false → `PROJ_WORKFLOW_COMMIT_OFF`; (3) `workspaces.workflow_commit_allowed(workspace_id, the project's place_id)` (WorkspaceService.md WS-CC-3) false → `PROJ_WORKFLOW_COMMIT_OFF`, and an error from it → `PROJ_DATASTORE_UNAVAILABLE`; (4) the checks of PRJ-WFC-4; (5) commit and record the row of PRJ-CG-4 in state `waiting`. The workspace's switch is read here, at commit time, so turning it off refuses every workflow at once (PRJ-WFC-3).
- **PRJ-CG-9 A run's request** (closes G-CG-7 with HomeAndSearch.md HS-RUN-1). `coding_task(task_id) -> Result<CodingTask, ProjectError>` reads one task; unknown → `PROJ_TASK_NOT_FOUND`. Called by the program's `JournalReader` (HomeAndSearch.md HS-RUN-2) and, from 2026-12-06, by the Service API command `projects.coding_task` (ServiceApi.md SVC-CG-5), which the run screen reads for a coding run's changes (ScreensModule.md SM-CG-7.1; amended 2026-12-06, Approved by the user 2026-12-06).

### Codes reconciled (closes PRJ-WFC-G1)

- PRJ-WFC-1's `CODE_TASK_NOT_FOUND` is replaced by the existing `PROJ_TASK_NOT_FOUND` (`ProjectError::TaskNotFound`); the bullet and its row above are corrected in place.
- `PROJ_PUSH_DENIED` stays a new code: the existing `PROJ_PUSH_REFUSED` is the remote's refusal, kept for that; `PROJ_PUSH_DENIED` is the person's **Reject** on the card.
- `CODE_BASE_INVALID` joins the `CODE_*` group of `ProjectError::Invalid`. `PROJ_WORKFLOW_COMMIT_OFF`, `PROJ_WORKFLOW_CHECKS_FAILED`, `PROJ_PUSH_DENIED`, `PROJ_WORKFLOW_BRANCH_NOT_FOUND`, `PROJ_REMOVE_NOT_CONFIRMED` and `PROJ_BRANCH_IN_USE` are new `ProjectError` variants, all permanent: `WorkflowCommitOff`, `WorkflowChecksFailed { check: String }`, `PushDenied`, `WorkflowBranchNotFound`, `RemoveNotConfirmed`, `BranchInUse`.

### Error Table (rows added)

| Condition | Status | Code | Response Body |
|---|---|---|---|
| `projects.for_place` and the store cannot be read | `Err(retryable)` | `PROJ_DATASTORE_UNAVAILABLE` | `{"error":"ordin couldn't reach its own records.","code":"PROJ_DATASTORE_UNAVAILABLE","action":"try_again"}` |
| Bring in, push or remove names no workflow branch of the project, or one already brought in or removed | `Err(permanent)` | `PROJ_WORKFLOW_BRANCH_NOT_FOUND` | `{"error":"That workflow branch is no longer here.","code":"PROJ_WORKFLOW_BRANCH_NOT_FOUND","action":null}` |
| The person rejected the push card | `Err(permanent)`, recorded as `last_error` | `PROJ_PUSH_DENIED` | `{"error":"You didn't allow the push. The branch is kept on this computer.","code":"PROJ_PUSH_DENIED","action":null}` |
| The remote refused the approved push | `Err(retryable)`, recorded as `last_error` | `PROJ_PUSH_REFUSED` | the existing row's body |
| The repository has no remote | `Err(retryable)` | `PROJ_REMOTE_UNREACHABLE` | the existing row's body |
| Remove sent without confirmation | `Err(permanent)` | `PROJ_REMOVE_NOT_CONFIRMED` | — (internal; the screens confirm first) |
| Remove of the branch the engineer has checked out | `Err(permanent)` | `PROJ_BRANCH_IN_USE` | `{"error":"Switch to another branch before you remove this one.","code":"PROJ_BRANCH_IN_USE","action":null}` |
| A switch is off at commit time | `Err(permanent)` | `PROJ_WORKFLOW_COMMIT_OFF` | — (internal; the Crew Orchestrator's end message says why) |
| `coding_task` names no task | `Err(permanent)` | `PROJ_TASK_NOT_FOUND` | — (internal) |

### Acceptance Criteria (Gherkin, added)

```gherkin
Feature: Commands the coding screens need (PRJ-CG-1 to PRJ-CG-9)

  Scenario: Happy path — a link's project (PRJ-CG-1)
    Given the workspace links the repository folder on place P, open as project "rates"
    When projects.for_place is sent with place_id P
    Then it returns the project "rates"

  Scenario: Edge case — a linked repository not open as a project (PRJ-CG-1)
    Given place Q holds only a closed project
    When projects.for_place is sent with place_id Q
    Then it returns none

  Scenario: Happy path — overlap marks on both tasks (PRJ-CG-2, PRJ-CG-3)
    Given coding tasks A and B of project "rates" both have a pending entry for "src/lib.rs"
    When review is called for "rates"
    Then A's overlaps hold its "src/lib.rs" entry with also_changed_by [B] and conflicts_with_accepted false
    And B's overlaps hold its "src/lib.rs" entry with also_changed_by [A]

  Scenario: Edge case — after one is accepted (PRJ-CG-3)
    Given A's entry for "src/lib.rs" is accepted
    When review is called for "rates"
    Then B's entry for "src/lib.rs" has conflicts_with_accepted true

  Scenario: Edge case — tasks of another project are not compared (PRJ-CG-3)
    Given task C of project "portal" changes "src/lib.rs"
    Then no overlap of "rates" names C

  Scenario: Happy path — bring a workflow branch in (PRJ-CG-5)
    Given workflow_branches holds "workflow/rates/2026-12-06" in state waiting for task T
    When projects.bring_in_branch is sent for it
    Then its state is brought_in and review lists T's change set with its entries pending

  Scenario: Security — pushing a workflow branch always asks (PRJ-CG-6)
    Given the branch "workflow/rates/2026-12-06" is waiting
    When projects.push_branch is sent for it
    Then an approval card asked by the person is requested and its id returned
    And nothing is pushed before the card is approved

  Scenario: Error case — the person rejects the push (PRJ-CG-6)
    Given the push card for "workflow/rates/2026-12-06" is rejected
    Then nothing is pushed, the state is waiting and last_error is PROJ_PUSH_DENIED

  Scenario: Error case — remove without confirmation (PRJ-CG-7)
    When projects.remove_branch is sent with confirmed false
    Then it fails with PROJ_REMOVE_NOT_CONFIRMED and the branch is kept

  Scenario: Happy path — remove a workflow branch (PRJ-CG-7)
    When projects.remove_branch is sent with confirmed true
    Then the local branch is deleted, the remote is untouched and the task is set aside

  Scenario: Error case — the workspace's switch is off at commit time (PRJ-CG-8)
    Given the workflow's commit_when_finishes is true and the workspace's switch for the repository is off
    When commit_workflow_run is called
    Then it fails with PROJ_WORKFLOW_COMMIT_OFF and no branch is created
```

### Gaps

None.


## Amendment 2026-12-06 — The editor session names its document (PRJ-ED-1) (ScreensModule.md SM-ED-1; Approved 2026-12-06)

> **Status:** Approved by the user 2026-12-06. Source: plan 29 Phase 6: the screens send `textDocument/didOpen` and match `publishDiagnostics`, but `EditorSession` carries no address of the file, and the screens hold no project folder, so they cannot write a URI that `lsp_send` accepts.

- **PRJ-ED-1** `EditorSession` gains `pub document_uri: String`: the `file://` URI of the opened file as `uri_of` writes it (PROJ-PATH-1), inside the project folder, so a message naming it passes `lsp_send`'s document check. Wire: `document_uri: string` (phase-2c-shared-types-wire.md, additive). Diagnostics kept for the code-intelligence tools are keyed by one form of the URI (percent-encoding undone and written again, drive letter in lower case), so a server answering `file:///c%3A/x` for `file:///C:/x` is found (plan 29 FU-007; built 2026-12-06 in `crates/ordin-projects/src/lsp.rs` `document_key`).

## Amendment 2026-12-06 — Restart says whether anything restarted (PRJ-LSF-7) (ScreensModule.md SM-LH-5; Approved 2026-12-06)

> **Status:** Approved by the user 2026-12-06. Source: the user's smoke test — **Restart** in Settings › Code said "Restarted the language server for typescript." at once, with no TypeScript file open, so nothing had restarted.

- **PRJ-LSF-7** `restart_language_server(language) -> Result<u32, ProjectError>` answers how many editor instances of `language` were stopped and started again; `0` when no file of the language was open, so no instance ran. A task or base instance it stops is not started again and is not counted (a coding task's next request starts it). The errors are unchanged. `projects.restart_language_server` answers `ProjectsRestartLanguageServerResult { restarted: u32 }` in place of `Done`.

```gherkin
  Scenario: Happy path — a restart with an open file starts its helper again (PRJ-LSF-7)
    Given a Rust file is open in the editor and its helper runs
    When the person restarts the Rust language helper
    Then the editor's helper is a new instance
    And the answer is restarted 1

  Scenario: Edge — a restart with no file of the language open (PRJ-LSF-7)
    Given no TypeScript file is open
    When the person restarts the TypeScript language helper
    Then no instance is started
    And the answer is restarted 0
```

## Amendment 2026-12-06 — A language helper's health check and install (PRJ-LHC-1 to PRJ-LHC-8) (ADR-134; UX-A101; Approved 2026-12-06)

> **Status:** Approved by the user 2026-12-06 ("yes to both, install helpers and update registration"). Source: user smoke test 2026-12-06: Settings › Code did not show whether a helper worked, and **Restart** answered at once when nothing ran. `restart_language_server` is unchanged; Settings › Code no longer offers it (ScreensModule.md SM-LHS-1).

- **PRJ-LHC-1 The health.** `ProjectService::check_language_helper(&self, language: &str) -> Result<LanguageHelperHealth, ProjectError>` (phase-2c-shared-types-domain.md D-LH-1). A language outside PRJ-LSF-1, or with no plug-in row, → `PROJ_LANGUAGE_NOT_OFFERED`. Then, in order:
  1. An install of `language` is running (PRJ-LHC-3) → `state: installing` with its latest lines; nothing is run.
  2. The plug-in is off (`enabled: false`) → `state: off`.
  3. `ServerInstaller::ensure(language, pin, set_path)` (PRJ-LSF-2): `SETUP_LANGUAGE_SERVER_NOT_FOUND` → `state: not_installed` when `ServerInstaller::toolchain(language)` answers true, else `state: cannot_install` with `toolchain_page` (SET-LSI-1); `SETUP_LANGUAGE_SERVER_PATH_INVALID` → `state: not_working, problem: path_invalid`; `SETUP_LANGUAGE_SERVER_CHECK_FAILED` → `not_working, problem: version_unreadable`; `SETUP_LANGUAGE_SERVER_UNTESTED` → `not_working, problem: version_untested`; any other code → `not_working, problem: no_answer`.
  4. Found: the helper starts as PRJ-LSF-2 starts it, under the instance key `Check(language)`, in an empty folder made for the check under the system's temporary folder, with `initialize` sent as for an editor instance and a limit of **20 s** (`LANGUAGE_CHECK_TIMEOUT`). An answer → `state: ready` with `version`, `source` and `answer_ms` (milliseconds from start to the answer). No answer, an error answer, or the helper ending → `not_working, problem: no_answer`. The instance is stopped and the folder removed in every case.
  The outcome is kept as PRJ-LSF-5's (`server_found` on ready; `server_missing` on not installed and can't install), so `language_plugins` follows it.
- **PRJ-LHC-2 No repository, no yes.** The check runs the helper on an empty folder of Ordin's own, never on a repository, so SA-RECON-11's yes is not asked for and not needed.
- **PRJ-LHC-3 Install.** `ProjectService::install_language_helper(&self, language: &str) -> Result<LanguageHelperHealth, ProjectError>`. Not offered → `PROJ_LANGUAGE_NOT_OFFERED`. An install of `language` already running → its `installing` health, nothing new started. `ServerInstaller::toolchain(language)` false → the `cannot_install` health, nothing started. Otherwise the install starts in the background (`ServerInstaller::install`, SetupAssistant.md SET-LSI-3) and the call answers `state: installing` at once. At most one install per language runs; installs of different languages may run together.
- **PRJ-LHC-4 Install progress and end.** While it runs, the Project Service keeps the install's last **20** lines (each at most 300 characters, SET-LSI-4). When it ends, the kept outcome of PRJ-LSF-5 is forgotten so the next check finds the helper again, and the end is kept: `install_failed: true` with the last lines on `SETUP_LANGUAGE_SERVER_INSTALL_FAILED`, or `install_failed: false`. The first `check_language_helper` after the end carries `install_failed` and `install_lines`, then forgets them.
- **PRJ-LHC-5 Journal.** `language_helper_installed` (`language`, `outcome`: `installed` | `failed`), recorded once per install, never the lines.
- **PRJ-LHC-6 The installer port.** `ServerInstaller` gains `async fn toolchain(&self, language: &str) -> bool` (default `false`) and `async fn install(&self, language: &str, line: &(dyn Fn(String) + Send + Sync)) -> Result<(), String>` (default `Err("SETUP_LANGUAGE_TOOLCHAIN_MISSING")`). The program implements both over `ordin_setup::find_language_toolchain` and `SetupAssistant::install_language_server`.
- **PRJ-LHC-7 Codes.** The install's end maps as PRJ-LSF-3 maps the Setup Assistant's codes: `SETUP_LANGUAGE_SERVER_INSTALL_FAILED` → `install_failed: true`; `SETUP_LANGUAGE_TOOLCHAIN_MISSING` → `state: cannot_install`. Neither call returns these as errors: both answer a health.
- **PRJ-LHC-8 Logging.** `projects.language_helper_checked` (`language`, `state`, `problem`, `answer_ms`); never a path. `state` and `problem` are logged as their wire words (`ready`, `no_answer`), never a debug rendering.
- **PRJ-LHC-9 TypeScript for the TypeScript helper** (amended 2026-12-06, approved by the user 2026-12-06 (smoke-test fix)). typescript-language-server refuses `initialize` ("Could not find a valid TypeScript installation") unless TypeScript is in the folder or `tsserver.path` is given. Whenever Ordin starts it (the health check of PRJ-LHC-2, an editor instance, a coding task's instance): the folder's own `node_modules/typescript/lib/tsserver.js`, when it exists, is left to the helper; otherwise the `tsserver.js` npm installed globally beside the found helper — `<prefix>/lib/node_modules/typescript/lib/tsserver.js` for `<prefix>/bin/<helper>` on macOS and Linux, `<folder>/node_modules/typescript/lib/tsserver.js` for `<folder>/<helper>` on Windows — is passed as `initializationOptions.tsserver.path`, merged into the plug-in's own settings (a `tsserver.path` the settings already give is kept). With neither, the health check does not start the helper and answers `not_working` with problem `typescript_missing` (D-LH-1); **Reinstall** runs the full install command, which installs `typescript` too (SET-LSI).

### Error Table (added rows)

| Condition | Status | Code | Response Body |
|---|---|---|---|
| `check_language_helper` or `install_language_helper` for a language outside PRJ-LSF-1, or with no plug-in row | Err(permanent) | `PROJ_LANGUAGE_NOT_OFFERED` | `{"code":…,"action":null}` |

### Acceptance Criteria (Gherkin) — added scenarios

```gherkin
  Scenario: Happy path — a found helper that answers is ready (PRJ-LHC-1)
    Given gopls is found and answers initialize
    When check_language_helper("go") is called
    Then the health's state is "ready" with a version and an answer_ms
    And no check instance is left running

  Scenario: Error path — not installed, with the toolchain (PRJ-LHC-1)
    Given no gopls is found and the go toolchain is found
    When check_language_helper("go") is called
    Then the health's state is "not_installed"

  Scenario: Error path — can't install yet (PRJ-LHC-1)
    Given no typescript-language-server is found and no npm is found
    When check_language_helper("typescript") is called
    Then the health's state is "cannot_install" and its toolchain_page is "node_download"

  Scenario: Error path — found but not answering (PRJ-LHC-1)
    Given gopls is found but never answers initialize
    When check_language_helper("go") is called
    Then within 20 seconds the health's state is "not_working" with problem "no_answer"

  Scenario: Happy path — install, then ready (PRJ-LHC-3, PRJ-LHC-4)
    Given no gopls is found and the go toolchain installs it
    When install_language_helper("go") is called
    Then it answers state "installing" at once
    And a check while it runs answers "installing" with its lines
    And the first check after it ends answers "ready" with install_failed false

  Scenario: Error path — the install fails (PRJ-LHC-4)
    Given the go toolchain exits 1 after printing "network unreachable"
    When install_language_helper("go") is called and it ends
    Then the next check answers install_failed true with "network unreachable" in install_lines
    And the check after that carries no install lines

  Scenario: Edge — one install per language (PRJ-LHC-3)
    Given an install of "go" is running
    When install_language_helper("go") is called again
    Then no second install starts
```

### Gaps

None.


## Amendment 2026-12-06 — Every linked repository is open as a project (PRJ-CG-10 to PRJ-CG-11) (Approved by the user 2026-12-06)

> **Status:** Approved by the user 2026-12-06. Source: the smoke test of 2026-12-06 found repositories linked before the program opened them on linking stayed without a project ("That project wasn't found"); the user approved opening every linked repository at start. Refines *Callers of the public interface*: `open_project`, `close_project` "on the Workspace Service's journal entry `source_link_added` of kind `git_repository_folder`, and on its removal".

- **PRJ-CG-10 At start.** Once the Service API is built, the program, in the background, lists the workspaces not in the bin (`WorkspaceService::list(NotInBin)`), reads each one's `source_links`, and for each `active` link of kind `git_repository_folder` with a place calls `open_project(place, workspace)`. `PROJ_PLACE_ALREADY_OPEN` is success. Any other refusal is logged `repository_project_open_failed { source_link_id, code }` at `warn` and never undoes the link; a workspace whose links cannot be read is logged `linked_repositories_unread` and skipped. The window does not wait for it.
- **PRJ-CG-11 On removal.** `workspaces.remove_link` reads the link first (WorkspaceService.md WS-LINK-1). After a removal of a `git_repository_folder` link, the program closes the project on its place (`project_for_place`, then `close_project`) unless another `active` link of any workspace not in the bin holds the same place. A failure is logged `repository_project_close_failed { source_link_id, code }` at `warn`; the removal stands.

### Error Table (rows added)

| Condition | Status | Code | Response Body |
|---|---|---|---|
| A linked repository cannot be opened at start | logged, not returned | — | log `repository_project_open_failed` |
| The project of a removed repository link cannot be closed | logged, not returned | — | log `repository_project_close_failed` |

```gherkin
Feature: Every linked repository is open as a project (PRJ-CG-10, PRJ-CG-11)

  Scenario: Happy path — a repository linked before is open after a start (PRJ-CG-10)
    Given a workspace with an active git_repository_folder link whose place has no open project
    When the program starts
    Then projects.for_place on that place answers a project

  Scenario: Happy path — removing the only link closes its project (PRJ-CG-11)
    Given a repository linked in one workspace and open as a project
    When the person removes the link
    Then projects.for_place on its place answers none

  Scenario: Edge case — another workspace still links the repository (PRJ-CG-11)
    Given the same repository linked in two workspaces
    When the person removes it from one of them
    Then its project stays open
```

## Amendment 2026-12-06 — A project whose Rust version lacks rust-analyzer is said plainly (PRJ-LSF-10)

> **Status:** Approved by the user 2026-12-06 (smoke-test fix: rust-analyzer started in a repository whose `rust-toolchain.toml` pins a Rust version without the rust-analyzer component exited at once, and the editor said only "no language server"). Every section above stays in force except where this amendment changes it.

- **PRJ-LSF-10 The project's own Rust version.** Before an instance for `rust` starts in a folder, the found program runs once as `<program> --version` in that folder, with the environment of SA-RECON-12 and the launch's `env` (SET-LSF-8), no shell, null stdin and a 10 s limit. When it exits non-zero and its standard error contains `Unknown binary 'rust-analyzer'` (rustup's answer when the folder's toolchain lacks the component), no instance starts: the outcome kept for `rust` is `Missing("setup-language-server-missing-rust-toolchain")` and the call fails with `PROJ_SERVER_NOT_FOUND`, so the editor's server line and Settings › Code show the sentence `error-setup-language-server-missing-rust-toolchain` ("rust-analyzer isn't installed for this project's Rust version. Run `rustup component add rust-analyzer` in the project's folder, then open the file again."). Any other outcome, a timeout included, lets the start go on as before. Other languages are not checked this way.

```gherkin
Feature: A project's pinned Rust version without rust-analyzer (PRJ-LSF-10)
  Scenario: Error path — the folder's toolchain lacks the component
    Given rust-analyzer is the rustup proxy and the folder's rust-toolchain.toml selects a toolchain without it
    When the editor opens a .rs file in that folder
    Then no rust-analyzer instance starts
    And the server line says rust-analyzer isn't installed for this project's Rust version, with the rustup command

  Scenario: Happy path — the folder's toolchain has the component
    Given the folder's toolchain has rust-analyzer
    When the editor opens a .rs file
    Then the instance starts as before
```

## Amendment 2026-12-07 — Every language's start failure keeps a message id (PRJ-LSF-11)

> **Status:** Approved by the user 2026-12-07 ("ensure other analysers fix this too"). Source: ScreensModule.md SM-ED-6, which draws the kept message id from the editor. Every section above stays in force except where this amendment changes it.

| Language | Cause in the project, detectable before the helper starts | Message id kept (`server_missing`) |
|---|---|---|
| `rust` | The folder's pinned toolchain lacks rust-analyzer (PRJ-LSF-10) | `setup-language-server-missing-rust-toolchain` (unchanged) |
| `typescript` | Neither the folder's own `node_modules/typescript/lib/tsserver.js` nor a global TypeScript beside the helper (PRJ-LHC-9 `TsServer::Missing`) | `setup-language-server-typescript-missing` (new) |
| `go` | None detectable today; a failure of gopls after it starts keeps no id | none |

- **PRJ-LSF-11 TypeScript itself missing.** Before an instance for `typescript` starts in a folder, the TypeScript of PRJ-LHC-9 is looked for in that folder and beside the found program. When neither exists, no instance starts: the outcome kept for `typescript` is `Missing("setup-language-server-typescript-missing")` and the call fails with `PROJ_SERVER_NOT_FOUND`, so the editor draws the sentence `error-setup-language-server-typescript-missing` ("The TypeScript language helper is installed, but TypeScript itself isn't, in this project or beside the helper. Run `npm install -g typescript`, or add TypeScript to the project, then open the file again.") with **Check again** (SM-ED-6). Settings › Code's health check is unchanged: it answers `not_working` with problem `typescript_missing` (PRJ-LHC-9).

```gherkin
Feature: A TypeScript project with no TypeScript to use (PRJ-LSF-11)
  Scenario: Error path — TypeScript itself is in neither the project nor beside the helper
    Given typescript-language-server is found and no tsserver.js is in the project or beside it
    When the editor opens a .ts file in that project
    Then no typescript-language-server instance starts
    And projects.language_plugins answers server_missing "setup-language-server-typescript-missing" for typescript
```

## Amendment 2026-12-07 — Commit the chosen files (PRJ-CP-1) (UX-A106; ScreensModule.md SM-CP-5; Approved 2026-12-07)

> **Status:** Approved by the user 2026-12-07 ("approve"). Source: user smoke test 2026-12-07 (plan 32).

- **PRJ-CP-1 `commit` takes the paths to commit.** `commit(project, message, paths: Option<Vec<String>>, terminal)`; the wire's `projects.commit` gains `paths: Option<Vec<String>>` (absent or `null`: every change, as before). With `paths`: each path must be repository-relative and confined (`git::relative_path_ok`), else `PROJ_PATH_NOT_CHANGED`; each must be a path `status` lists, else `PROJ_PATH_NOT_CHANGED`; an empty list → `PROJ_NOTHING_TO_COMMIT`; refused while a change-set entry of one of those paths is `pending` (`PROJ_UNDECIDED_CHANGES`; entries of other paths no longer hold it). Only those paths are staged (a deleted one as a removal, a renamed one as its rename) and committed with the repository's `user.name`/`user.email`; the other changes stay in the working copy as they were, staged or not.

| Condition | Result | Code | Sentence |
|---|---|---|---|
| A chosen path that is not a change of the working copy, or not confined | `Err(permanent)` | `PROJ_PATH_NOT_CHANGED` | "One of the chosen files has no change to commit. Refresh the list and try again." |

```gherkin
  Scenario: Happy path — two of three changed files committed (PRJ-CP-1)
    Given a.rs and c.rs are modified and b.rs is new
    When commit is called with paths ["a.rs", "b.rs"] and message "Fix rates"
    Then the new commit holds a.rs and b.rs
    And status still lists c.rs as modified

  Scenario: Error — a path that has not changed (PRJ-CP-1)
    When commit is called with paths ["README.md"] and README.md is unchanged
    Then it fails with PROJ_PATH_NOT_CHANGED and nothing is committed

  Scenario: Edge — a pending entry on another file does not hold it (PRJ-CP-1)
    Given d.rs has a pending change-set entry
    When commit is called with paths ["a.rs"]
    Then a.rs is committed
```

## Amendment 2026-12-07 — The terminal's shell starts as a login shell with a terminal type (PRJ-TERM-1, PRJ-TERM-2) (ScreensModule.md SM-TFIT-1; Approved 2026-12-07)

> **Status:** Approved by the user 2026-12-07 ("approve"). Source: user smoke test 2026-12-07: in ordin's terminal `echo $TERM` printed an empty line, `[[ -o login ]]` answered not-login, Tab completed no file name, and a long pasted line ran off to the right with neither wrapping nor scrolling. Evidence read: `crates/ordin-projects/src/terminal.rs` (`CommandBuilder::new(shell)`, no `TERM`), `portable-pty` 0.9.0 `src/cmdbuilder.rs` (only its default program runs as a login shell). Amends Internal Logic 13 step 1; every other rule stays in force.

- **PRJ-TERM-1 Terminal type.** On macOS and Linux, `terminal_open` sets `TERM=xterm-256color` and `COLORTERM=truecolor` in the shell's environment, replacing any value the program inherited. On Windows nothing is set (ConPTY).
- **PRJ-TERM-2 Login shell.** On macOS and Linux, when the shell's file name (after the last `/`) is `zsh`, `bash`, `fish`, `sh` or `ksh`, it is started with the single argument `-l`, so it reads the person's login files (`~/.zprofile`, `~/.bash_profile`) as a terminal app's shell does. Any other shell, and every shell on Windows, starts with no argument, as before.

### Acceptance Criteria (Gherkin) — added scenarios

```gherkin
  Scenario: The terminal's shell knows its terminal type and is a login shell (PRJ-TERM-1, PRJ-TERM-2)
    Given the person's shell is /bin/zsh on macOS
    When terminal_open is called
    And the line "echo $TERM; [[ -o login ]] && echo login" is sent
    Then the output holds "xterm-256color" and "login"

  Scenario: Edge — an unknown shell gets no argument (PRJ-TERM-2)
    Given the configured shell is /usr/local/bin/nu
    When terminal_open is called
    Then the shell is started with no argument
```

## Amendment 2026-12-07 — A coding run works on a feature branch in the repository's own folder (PRJ-FBR-1 to PRJ-FBR-14) (ADR-136; plan 34 Phase 1; Approved 2026-12-07)

> **Status:** Approved by the user 2026-12-07 ("proceed"). Source: ADR-136 (approved by the user 2026-12-07, "approve proceed"; OQ-136-1 attempts withdrawn from release 3, OQ-136-2 uncommitted edits carried onto the feature branch). ADR-136 supersedes ADR-053 except its two items on which tasks are coding tasks.
>
> Evidence read: Shared Context (`CodingTask`, `WORKTREE_ROOT`, `BASE_WORKTREE_ROOT`, SA-RECON-04, SA-RECON-08); Public Interface (`StartCodingTask`, `StartedTask`, `ReviewTask`, `start_coding_task`, `end_coding_run`, `review`, `decide_entry`, `keep_attempt`, `start`); Internal Logic 5, 6, 7, 10, 11; Data Model `coding_tasks`; Error Table; Amendment 2026-12-06 (PRJ-MR-1 to PRJ-MR-3, PRJ-WFC-1 to PRJ-WFC-6); `crates/ordin-projects/src/tasks.rs` (`start_coding_task`, `end_coding_run`, `clean_up`, `recover_worktrees`, `review`, `keep_attempt`); `crates/ordin-projects/src/sql/sqlite_v1.sql:47-48`.
>
> **Withdrawn by this amendment** (kept above as history only): the constants `WORKTREE_ROOT` and `BASE_WORKTREE_ROOT`; `StartCodingTask.attempt_group_id`, `StartedTask.worktree_place_id`, `CodingTask.worktree_path`, `CodingTask.attempt_group_id` and `AttemptGroupId`; the settings field `max_attempts`; Internal Logic 5.2, 5.4, 5.5, 5.8, 11.1 to 11.5 for coding tasks; `keep_attempt`; the codes `PROJ_TOO_MANY_ATTEMPTS`, `PROJ_WORKTREE_FAILED`, `CODE_WORKTREE_OUTSIDE_ROOT`, `CODE_GROUP_TOO_SMALL`; the state `set_aside`; the Gherkin scenarios that name a worktree or an attempt; PRJ-MR-1 to PRJ-MR-3 (two runs never change one repository at once, PRJ-FBR-3); SA-RECON-04's "inside coding-task worktrees" (read: "on a coding run's feature branch, PRJ-FBR-6"). Every other section stays in force except where an item below names what it changes. The change-review step 6 (new problems) runs its task instance on the project folder and its base instance is withdrawn: a diagnostic is new when the file's diagnostics at the run's end name it and the run's end commit's parent did not (PRJ-FBR-13).

- **PRJ-FBR-1 Types.** `CodingTask` loses `worktree_path` and `attempt_group_id`; it keeps `branch` (`ordin/<task name>`), `base_branch` and `base_commit`, and gains `queued_behind: Option<CodingTaskId>` (omitted when absent) and `interrupted: bool` (default false). `CodingTaskState` is `Waiting, Working, ReadyForReview, Merging, Settled`. `StartCodingTask` loses `attempt_group_id`. `StartedTask` is `{ task: CodingTask, place_id: PlaceId }`, where `place_id` is the project's own place. `ReviewTask` is `{ task: CodingTask, files: Vec<BranchFile>, new_problems: Vec<Problem>, both_changed: Vec<String> }` with `BranchFile { path: String, status: String /* "modified", "new", "deleted", "renamed" */, diff: String /* unified, ≤ 1 MiB, else "too large to show here" */ }`.
- **PRJ-FBR-2 Start.** `start_coding_task(req)`: the checks of 5.1 and 5.3 hold (repository, request length, slug, free branch name). Then, when no other task of the project is `working` or `merging` and none is `waiting` ahead of it (PRJ-FBR-3): record `base_branch` (the checked-out branch's short name; a detached `HEAD` → `PROJ_DETACHED_HEAD`) and `base_commit` (its `HEAD`); create `ordin/<slug>` at `base_commit` and check it out with git2's safe checkout, so uncommitted edits in the folder stay as they are and come onto the branch, as `git switch -c` does. Failure → `PROJ_BRANCH_SWITCH_FAILED`, the branch is deleted again and the folder is left on the base branch. Insert the task `working`; journal `coding_task_started {task_id, project_id, branch, base_branch}`. No place is added: the session whose `StartRun.coding_task_id` is this task is granted the project's own place, read and change (SA-RECON-08 as amended by McpFront.md MCP-FBR-1).
- **PRJ-FBR-3 One run per repository.** When a task of the same project is `working` or `merging`, or `waiting` ahead of it, the new task is inserted `waiting` with `queued_behind` set to the newest such task, no branch is made, and `start_coding_task` returns it. When the task ahead ends (PRJ-FBR-4), the first `waiting` task of the project, oldest first (lowest `rowid`), starts by PRJ-FBR-2 from what is then checked out: its `base_branch` is the base branch of the task it queued behind, and its `base_commit` is that task's end commit, so it builds on the earlier run's work. `ProjectService::subscribe_task_starts() -> tokio::sync::broadcast::Receiver<CodingTaskId>` sends the task's id at that moment; the Ordin Host then starts its run (OrdinHost.md OH-FBR-2). Tasks of different projects never wait on each other.
- **PRJ-FBR-4 End of the run.** `end_coding_run(task, run_id)`: when the folder differs from `base_commit` (working directory, untracked files included, ignored files excluded), stage every change and commit on the feature branch with the request as the message's first line (cut at 72 characters, the full request below a blank line), author and committer the repository's `user.name`/`user.email`, and a last line `Co-authored-by: <agent instance's identifier> <ordin-agent@localhost>`; the task becomes `ready_for_review`. A folder with no difference → the feature branch is switched off and deleted as PRJ-FBR-9 does, and the task is `settled`. Then the test outcome (5.7, run in the project folder) and new problems (PRJ-FBR-13). `end_coding_run` returns the `ChangeSet` it returned before, built from PRJ-FBR-5's files with one entry per file; it is no longer stored, and `change_sets` rows are written only for tasks that started before this amendment.
- **PRJ-FBR-5 Review.** `review(project_id)` returns, per task in `waiting`, `working`, `ready_for_review` or `merging`, its `ReviewTask`: `files` is the `git2` tree-to-tree diff from `base_commit` to the feature branch's head (for `working`, to the working directory), with renames detected; `both_changed` lists the files among `files` the person saved through Ordin's editor (`save_file`) since the project's latest run started; the list is kept in memory and is empty after a restart.
- **PRJ-FBR-6 Undo this change.** `undo_change(task, path) -> Result<CodingTask, ProjectError>`: the task is `ready_for_review` and its branch is checked out, else `PROJ_TASK_STATE_INVALID`; `path` is in the task's `files`, else `PROJ_PATH_NOT_CHANGED`. The file is put back to `base_commit`'s version (removed when new there) in the folder and committed on the feature branch with the message `Undo change to <path>`, author as PRJ-FBR-4 without the `Co-authored-by` line. Journal `coding_change_undone {task_id, path}`.
- **PRJ-FBR-7 Merge into the base branch.** `merge_run(task) -> Result<MergeOutcome, ProjectError>`, `MergeOutcome = Merged { commit: String, fast_forward: bool } | Conflict { files: Vec<String> }`: the task is `ready_for_review`, else `PROJ_TASK_STATE_INVALID`. (1) Uncommitted edits in the folder are committed on the feature branch first, as PRJ-FBR-4 does with no `Co-authored-by` line and the message `Your edits during <branch>`. (2) The base branch must still exist, else `PROJ_BASE_BRANCH_MISSING`; the feature branch must exist, else `PROJ_RUN_BRANCH_MISSING`. (3) Check out the base branch (safe). (4) When the base branch's head is the merge base: fast-forward it to the feature branch's head → `Merged { fast_forward: true }`. Else merge with a merge commit `Merge <branch> into <base>` (author as PRJ-FBR-4) → `Merged { fast_forward: false }`. (5) Delete the feature branch; task `settled`; journal `coding_run_merged {task_id, commit, fast_forward}`. (6) A conflict leaves the merge in progress in the folder with the conflict markers written and the index marking each conflicted file, as `git merge` does; the task becomes `merging` and the result is `Conflict { files }`. The person resolves the files and commits from the Commit pane; that commit (10.2, which accepts a merge in progress once no file is conflicted) completes it, then step (5) runs. **Discard** on a `merging` task aborts the merge first (`git merge --abort` equivalent: reset the base branch to its head and clean the conflicted files).
- **PRJ-FBR-8 The base moved.** The merge of PRJ-FBR-7 step (4) is the only treatment of a base branch that moved during the run (the person committed on it from elsewhere, or a waiting run merged first): it never rebases.
- **PRJ-FBR-9 Discard.** `discard_run(task) -> Result<CodingTask, ProjectError>`: the task is `ready_for_review` or `merging`, else `PROJ_TASK_STATE_INVALID`. Check out the base branch with a forced checkout of the files the feature branch changed (every other file untouched), delete the feature branch with everything on it, task `settled`, journal `coding_run_discarded {task_id}`. The screens name the person's own edits that go with it (`both_changed`) before asking (ScreensModule.md SM-FBR-4). A base branch that no longer exists → `PROJ_BASE_BRANCH_MISSING` and nothing changes.
- **PRJ-FBR-10 Merging or discarding releases the queue.** After `settled`, the first waiting task of the project starts (PRJ-FBR-3). A waiting task whose `queued_behind` was discarded starts from the base branch instead, with `base_commit` its head.
- **PRJ-FBR-11 Restart.** `start()` replaces the worktree crash recovery: a task left `working` whose run is not live when the program starts is ended as PRJ-FBR-4 does, with `interrupted = true` (the screens say "Interrupted — what it did so far is kept"); a task left `merging` stays `merging`; a `waiting` task stays waiting. Old rows migrated by PRJ-FBR-14 need no recovery. Worktree folders under `<app data root>/worktrees/` left by earlier versions are pruned with `git worktree prune` once and their `ordin/*` branches kept for the person.
- **PRJ-FBR-12 Branches only at the start and at Merge or Discard.** The service switches the folder's branch only in PRJ-FBR-2, PRJ-FBR-7 and PRJ-FBR-9; it never pushes an `ordin/` branch. A person who switches branch during a run or a review is not stopped: the next `merge_run`, `undo_change` or `discard_run` checks out the feature branch first when it is not checked out, as a safe checkout, and refuses with `PROJ_WORKING_COPY_DIRTY` when that would overwrite the person's edits. `undo_change`, `merge_run` and `discard_run` refuse with `PROJ_TASK_STATE_INVALID` while another task of the project is `working` or `merging`, since that run's branch is then the one checked out.
- **PRJ-FBR-13 New problems.** The task's language-server instance is the project's own instance on the project folder. At the run's end each changed file is opened in that instance under its own URI with its text at `base_commit` (a file new on the branch is opened with its text now and has no base reading); after `DIAGNOSTICS_SETTLE` the base diagnostics are read; then each file still present is changed (`didChange`) to its text now, and after `DIAGNOSTICS_SETTLE` the run's diagnostics are read. The comparison of 6.2 is unchanged. C-33 no longer applies to coding runs.
- **PRJ-FBR-14 Workflows.** PRJ-WFC-1's `based_on: Some(t)`: the new task does not start a new branch; it continues on `t`'s feature branch (its `branch`, `base_branch` and `base_commit` are `t`'s), and `t` becomes `settled` when it starts; `t` not `ready_for_review` → `PROJ_TASK_STATE_INVALID`. PRJ-WFC-2's `commit_workflow_run` commits on the feature branch and creates `workflow/<slug>/<YYYY-MM-DD>` at its head (after PRJ-WFC-4's checks); the run stays `ready_for_review`, held back from `review` until brought in (PRJ-CG-4). PRJ-WFC-3 to PRJ-WFC-6 are unchanged.

### Data Model (rows changed) — migration step 7

```sql
-- Rebuilds coding_tasks without worktree_path, worktree_place_id, attempt_group_id.
CREATE TABLE coding_tasks_v7 (
    id                 TEXT PRIMARY KEY,
    origin             TEXT NOT NULL,
    project_id         TEXT NOT NULL REFERENCES projects(id),
    agent_instance_id  TEXT NOT NULL,
    request            TEXT NOT NULL CHECK (length(request) BETWEEN 1 AND 4000),
    branch             TEXT NOT NULL,
    base_branch        TEXT NOT NULL,
    base_commit        TEXT NOT NULL CHECK (length(base_commit) = 40),
    queued_behind      TEXT,
    interrupted        INTEGER NOT NULL DEFAULT 0,
    test_outcome       TEXT CHECK (test_outcome IN ('passed','failed')),
    new_problems       INTEGER NOT NULL DEFAULT 0,
    problems_unchecked INTEGER NOT NULL DEFAULT 0,
    new_problem_list   TEXT NOT NULL DEFAULT '[]',
    state              TEXT NOT NULL CHECK (state IN ('waiting','working','ready_for_review','merging','settled'))
);
```

Copy every row; `set_aside` becomes `settled`; a `working` or `ready_for_review` row becomes `settled` with `interrupted = 1` (its worktree is not merged — its `ordin/` branch stays in the repository for the person, PRJ-FBR-11); rows are copied in `rowid` order, which PRJ-FBR-3's "oldest first" reads. Drop `coding_tasks`, rename `coding_tasks_v7`, drop the index `coding_tasks_group`, create `coding_tasks_project_state ON coding_tasks (project_id, state)`. The module registers no PostgreSQL steps (`crates/ordin-projects/src/service.rs`, `postgres: &[]`), so there is no twin (DatabaseMigrations.md MIG-FBR-1). Rollback: the SA-XC-07 backup taken before migrating.

### Error Table (rows added)

| Condition | Result | Code | Wire |
|---|---|---|---|
| The repository has no branch checked out | `Err(permanent)` | `PROJ_DETACHED_HEAD` | `{"error":"Check out a branch in this repository before an agent works in it.","code":"PROJ_DETACHED_HEAD","action":null}` |
| The feature branch could not be made or checked out | `Err(retryable)` | `PROJ_BRANCH_SWITCH_FAILED` | `{"error":"ordin couldn't start a branch for this run. Your files are unchanged.","code":"PROJ_BRANCH_SWITCH_FAILED","action":"try_again"}` |
| The base branch was deleted or renamed | `Err(permanent)` | `PROJ_BASE_BRANCH_MISSING` | `{"error":"The branch this run started from is gone. Merge it by hand from the terminal.","code":"PROJ_BASE_BRANCH_MISSING","action":null}` |
| The run's branch was deleted or renamed | `Err(permanent)` | `PROJ_RUN_BRANCH_MISSING` | `{"error":"This run's branch is gone, so there is nothing to merge.","code":"PROJ_RUN_BRANCH_MISSING","action":null}` |

A merge conflict is not an error: it is `MergeOutcome::Conflict`.

### Acceptance Criteria (Gherkin) — added scenarios

```gherkin
  Scenario: A run starts on a feature branch in the repository's own folder, with the person's edit (PRJ-FBR-2)
    Given a repository on branch "main" with an uncommitted edit to "notes.md"
    When start_coding_task is called with task_name "rates retry"
    Then the folder has branch "ordin/rates-retry" checked out
    And "notes.md" still holds the person's edit
    And the task records base_branch "main" and base_commit main's HEAD

  Scenario: The run's end leaves one commit on the branch (PRJ-FBR-4)
    Given a working task on "ordin/rates-retry" and the agent changed "src/rates.rs"
    When end_coding_run is called
    Then "ordin/rates-retry" has one commit above base_commit whose message starts with the request
    And its last line names the agent in "Co-authored-by"
    And the task is ready_for_review

  Scenario: A second run in a busy repository waits (PRJ-FBR-3)
    Given a working task T1 in project P
    When start_coding_task is called for project P
    Then the new task is waiting with queued_behind T1 and no branch is made
    When T1's run ends
    Then the waiting task starts on its own branch from T1's end commit

  Scenario: Merge fast-forwards when the base has not moved (PRJ-FBR-7)
    Given a task ready_for_review and main unchanged since the run began
    When merge_run is called
    Then main's head is the feature branch's head, the branch is deleted and the task is settled

  Scenario: Merge makes a merge commit when the base moved (PRJ-FBR-8)
    Given main gained a commit touching another file during the run
    When merge_run is called
    Then main's head is a merge commit with two parents and the task is settled

  Scenario: A conflict stops with both sides (PRJ-FBR-7)
    Given main and the run both changed line 3 of "a.rs"
    When merge_run is called
    Then the result is Conflict with files ["a.rs"] and the task is merging
    And "a.rs" in the folder holds both sides between conflict markers

  Scenario: Undo this change puts one file back (PRJ-FBR-6)
    Given a task ready_for_review that changed "a.rs" and "b.rs"
    When undo_change is called with "a.rs"
    Then review lists only "b.rs" for the task

  Scenario: Discard returns to the base branch (PRJ-FBR-9)
    Given a task ready_for_review on "ordin/x"
    When discard_run is called
    Then the folder is on the base branch, "ordin/x" no longer exists and the task is settled

  Scenario: A run interrupted by a restart is offered for review (PRJ-FBR-11)
    Given a working task whose run was not live when the program started
    When start is called
    Then the task is ready_for_review with interrupted true and its changes committed on its branch
```

### Gaps

None.

## Amendment 2026-12-09 — `gh` and `glab` found outside the short `PATH` (PRJ-GHP-1) (smoke-test fix; Approved by the user 2026-12-09)

- **PRJ-GHP-1 Finding the host tools.** Before starting `gh` or `glab` (Internal Logic 8.3, step 1 of the GitHub and GitLab access), a program given as a bare name is looked up in the process's `PATH` entries, then, on macOS, in `/opt/homebrew/bin` and `/usr/local/bin`, in that order; the first executable file found is started by its full path. A program given with a folder, or found nowhere, is started unchanged, and its failure to start keeps its existing outcome (`GH_FAILED`). A program opened from Finder or the Dock gets only the system's short `PATH`, which leaves the Homebrew folders out. SetupAssistant.md SET-UP-28 counts a tool found in these folders as present.

## Amendment 2026-12-09 — Ordin's own host calls go direct over HTTPS (PRJ-DH-1 to PRJ-DH-9) (ADR-139; RFC 29; Approved by the user 2026-12-09)

> **Status:** Approved by the user 2026-12-09 ("approve"). **derivedFromHld:** 0.97.0 (ADR-139). Source: the smoke test of 2026-12-09 (ADR-139: Ordin opened from Finder could not start `/opt/homebrew/bin/gh`, so opening a team workspace failed). Supersedes, for the `GithubAccess` methods only, the words "`gh api`", "`glab api`", "`GH_PROMPT_DISABLED=1`, `NO_COLOR=1`, argument lists only" and "the tool's first error line" in §14 steps 1 and 3; the `github.gh` and `gitlab.glab` tools agents use (Internal Logic step 8.3) are unchanged and keep PRJ-GHP-1.

- **PRJ-DH-1 No child process.** Every `GithubAccess` method of §14 that calls a host sends its request with the program's shared outbound client (`CoreInputs.http`: connect timeout 10 s, at most 3 redirects and only to `https`, `User-Agent: ordin/<version>`). No `GithubAccess` method starts `gh`, `glab` or any other program. `git_credentials` stays a call-free answer (§14 step 2).
- **PRJ-DH-2 Address.** GitHub: `https://api.github.com/<path>`. GitLab: `https://<settings.gitlab_host>/api/v4/<path>`, with `gitlab.com` when no host is set. `<path>` is the path §14 steps 3 and 4 already name (for example `repos/{repository}`, `projects/{url-encoded repository}/repository/tree`), unchanged.
- **PRJ-DH-3 Headers.** Every request carries `Authorization: Bearer <token>`, where the token comes from `identity.access_token(kind, None)` per call as before (`CRED_SIGN_IN_REQUIRED` → `GH_SIGN_IN_NEEDED`). A GitHub request also carries `Accept: application/vnd.github+json` and `X-GitHub-Api-Version: 2022-11-28`. The token appears in no address, log line or error text.
- **PRJ-DH-4 Fields.** A call's fields are sent as `gh api -f` sent them. For `GET` they become query parameters, percent-encoded, in their order. For `POST`, `PUT` and `PATCH` they become one JSON object body with `Content-Type: application/json`. In it, a key `k` sets the string `k`; a key `k[]` appends the string to the array `k`; a key `k[][f]` sets `f` on the last object of the array `k`, starting a new object when that object already has `f`. Every value is a JSON string. A call with no fields sends no body. This lifts §14 step 3's 128 KiB limit on one file of `create_branch_with_files`; its other rules stand.
- **PRJ-DH-5 Reply.** The reply's status, headers (names lower-cased) and body are read into the same form the tool's `--include` output gave, and everything after that point is unchanged: the rate-limit reading (429, or 403 with `x-ratelimit-remaining: 0`, `ratelimit-remaining: 0` or `retry-after` → `GH_RATE_LIMITED { retry_after_s }`, `retry-after` or 60 s), `failure_of` (403 or 404 → `GH_NOT_FOUND`; other non-2xx → `GH_FAILED` with the body's `message`, else "The host answered <status>."), and each method's reading of a 2xx body.
- **PRJ-DH-6 No reply.** A request that gets no reply within `GH_TIMEOUT` (120 s per request), cannot connect, or cannot resolve the host → `GH_UNREACHABLE` (retryable). A refused redirect, or any other client failure → `GH_FAILED` with the sentence "The request could not be sent." (never the client's own text, which may hold the address).
- **PRJ-DH-7 Log.** Each request logs `git_host_api {operation, host_kind, status, elapsed_ms}` as before, with `status` 0 when there was no reply.
- **PRJ-DH-8 Test seam.** The test build alone may send every host request to a loopback base address in place of `https://api.github.com/` and `https://<gitlab_host>/api/v4/`, as PROJ-SEAM-1 does for the push host. No release build reads it.
- **PRJ-DH-9 Start-up check.** SetupAssistant.md SET-UP-28 is unchanged by this amendment: `gh` and `glab` remain needed for the agents' `github.gh` and `gitlab.glab` tools.

### Error Table (amendment)

No new code. `GH_SIGN_IN_NEEDED`, `GH_NOT_FOUND`, `GH_RATE_LIMITED`, `GH_UNREACHABLE`, `GH_CONFLICT`, `GH_HOST_NOT_SUPPORTED` and `GH_FAILED` keep their rows; `GH_FAILED`'s condition reads "any other host or client failure" in place of "any other tool failure".

### Scenarios

```gherkin
Scenario: PRJ-DH an access check needs no installed tool
  Given gh_program and glab_program name a file that does not exist
  And the GitHub stand-in answers GET /repos/acme/team with permissions.push true
  When repository_permission("github.com", "acme/team") is called
  Then it answers Write
  And the request carried "Authorization: Bearer <token>", "Accept: application/vnd.github+json" and a User-Agent starting "ordin/"

Scenario Outline: PRJ-DH replies map to the same codes
  Given the GitHub stand-in answers GET /repos/acme/x with <status> and <headers>
  When repository_permission("github.com", "acme/x") is called
  Then it fails with <code>
  Examples:
    | status | headers                     | code             |
    | 404    | none                        | GH_NOT_FOUND     |
    | 403    | none                        | GH_NOT_FOUND     |
    | 403    | x-ratelimit-remaining: 0    | GH_RATE_LIMITED  |
    | 429    | retry-after: 30             | GH_RATE_LIMITED  |
    | 500    | body {"message":"boom"}     | GH_FAILED        |

Scenario: PRJ-DH no reply is unreachable
  Given nothing listens at the stand-in's address
  When repository_permission is called
  Then it fails with GH_UNREACHABLE, retryable

Scenario: PRJ-DH nested fields become JSON
  When create_branch_with_files sends two files
  Then the tree request's body is {"base_tree":"<sha>","tree":[{"path":"a","mode":"100644","type":"blob","content":"…"},{"path":"b","mode":"100644","type":"blob","content":"…"}]}

Scenario: PRJ-DH GitLab goes to api/v4
  Given settings.gitlab_host is "git.example"
  When list_files is called for a GitLab repository
  Then the request goes to https://git.example/api/v4/projects/<encoded>/repository/tree with "Authorization: Bearer <token>"
```

### Gaps

None.

## Amendment 2026-12-14 — Deleting a branch Ordin made (PRJ-DH-10) (decision 114, revision 0.99.8; TeamKnowledgeService.md TW-SY-26; Approved)

> **Status:** Approved by the user 2026-12-14 ("I do not want PRs created by ordin, all changes should go into the main branch"). **derivedFromHld:** 0.99.8. Source: decision 114, ADR-141 item 8.

- **PRJ-DH-10 `GithubAccess::delete_branch(host, repository, branch) -> Result<(), GithubError>`.** GitHub only (GitLab → `GH_HOST_NOT_SUPPORTED`). One call `DELETE repos/{repository}/git/refs/heads/{branch}`, operation `delete_branch`, with PRJ-DH-1's token, timeout and error mapping; a reply of 422 (the branch does not exist) → `GH_NOT_FOUND`. The caller decides which branch may be deleted; this method opens no approval (as every `GithubAccess` method).

### Gaps

None.

## Amendment 2026-12-28 — Tickets in an agent repository (PRJ-TK-1 to PRJ-TK-4) (ADR-153; extends PRJ-SI-1)

> **Status:** Drafted 2026-12-28; approved by the user 2026-12-28. **derivedFromHld:** 0.99.42 (ADR-153, decision 150). Counterpart: AuthoringService.md AB-TK-1 to AB-TK-7, which becomes the only caller of PRJ-SI-1's methods in place of Self Improvement. GitHub only, through `gh api`, with PRJ-SI-1's timeouts, retry and error rows.

- **PRJ-TK-1 Methods added.**
  - `find_tickets(repo, fingerprint: String) -> Result<Vec<IssueSummary>, ProjectError>`: as `find_issue`, returning at most 5 open issues, newest first. `IssueSummary { number: u64, url: String, title: String, opened_at: Timestamp, comments: u32 }`. The marker line stays `ordin-fingerprint: <hex>` (*corrects SelfImprovement.md step 12, which wrote `ordin-improvement:`*).
  - `repository_is_public(repo) -> Result<bool, ProjectError>`: `GET repos/{owner}/{name}`, the negation of `private`.
  - `ticket_state(repo, number) -> Result<TicketState, ProjectError>` (PRJ-TK-2).
  - `open_tickets(repo) -> Result<Vec<IssueSummary>, ProjectError>`: open issues whose body holds the marker line, up to 5 pages of 100.
  - `accept_ticket(repo, number)`: `POST repos/{owner}/{name}/labels` with name `ordin-accepted` (an answer that it exists already is success), then `POST …/issues/{number}/labels`.
  - `reopen_ticket(repo, number, body)` and `close_ticket(repo, number)`: `PATCH …/issues/{number}` with `state`, and for reopening one comment of 1–4,000 characters.
- **PRJ-TK-2 `ticket_state`.** Reads the issue, its events (`GET …/issues/{number}/events`, up to 5 pages) and, for an actor, `GET …/collaborators/{login}/permission`. `TicketState { state: Open | Accepted { by: String } | Declined { reason: Option<String> } | Done, checked_at }`, first match:
  1. closed with `state_reason` `not_planned` → `Declined`, `reason` = the last comment of the person who closed it, cut at 500 characters;
  2. closed otherwise → `Done`;
  3. the label `ordin-accepted` is on the issue, and the actor of its latest `labeled` event has permission `write`, `maintain` or `admin` → `Accepted`;
  4. else `Open`. When the permission cannot be read (403 or 404), the state is `Open` and `projects.ticket_acceptance_unverified { repo_host }` is logged at `warn`.
- **PRJ-TK-3 Text of others is data.** Titles, bodies, comments and logins are returned as text to show. No part of them reaches a model through this service.
- **PRJ-TK-4 Limits.** `ticket_state` is asked at most once in 15 minutes for each ticket, and at once when its screen opens or work starts from it. GitHub's rate limit answers with the existing `PROJ_RATE_LIMITED`.

```gherkin
Feature: Tickets (PRJ-TK)
  Scenario: Happy path — accepted by an owner
    Given the label set by a login with permission write
    Then ticket_state is Accepted by that login
  Scenario: Edge case — accepted by someone who may only read
    Given the label set by a login with permission read
    Then ticket_state is Open
  Scenario: Error path — the permission cannot be read
    Given GitHub answers 403 for the permission
    Then ticket_state is Open and the warning is logged
  Scenario: Edge case — declined with a reason
    Given the issue closed as not planned after the comment "covered by the length option"
    Then ticket_state is Declined with that reason
  Scenario: Error path — issues turned off
    Then find_tickets answers PROJ_ISSUES_DISABLED and nothing is sent
```

**Gaps:** None. That a person with write access can read another login's permission, and the exact answers of the label calls, are proven in the first phase (phase-5-playbook.md §7.39 step 1).
