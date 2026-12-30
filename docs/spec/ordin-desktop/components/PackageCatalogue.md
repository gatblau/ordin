# SPEC: Package Catalogue

> **Spec set:** `ordin-desktop` · **Phase:** 3 — Component spec · **Status:** Approved (user, January 2026; Phase 6 passed) · amended January 2026 (bundled agents, PKG-REC-1 to PKG-REC-4; Approved by the user 2026-01-10) · amended January 2026 (an installed agent's task forms, PKG-TF-1, ADR-119; Approved by the user January 2026) · amended January 2026 (PKG-REC-3 item 4: the bundled catalogue is re-indexed when its contents change; user decision) · amended January 2026 (no sentence sends the person to IT; user decision) · amended January 2026 (§C3: an update candidate is inspected in its bundle folder; user decision)
> **Mode:** greenfield
> **derivedFromHld:** 0.92.0
> **Crate:** `ordin-package-catalogue` · **Build phase:** 7 · **Programs:** D P
> **Dependencies:** Catalogue Service, Resolver and Compiler, Installers, Checker, Organisation Profile, Agent Folder Manager, Package Inspector, Journal

## Table of contents

- [Purpose](#purpose)
- [Approach](#approach)
- [Shared Context](#shared-context)
- [Public Interface](#public-interface)
- [Internal Logic](#internal-logic)
- [Data Model](#data-model)
- [Error Table](#error-table)
- [Acceptance Criteria (Gherkin)](#acceptance-criteria-gherkin)
- [Performance, Security, Observability](#performance-security-observability)
- [Gaps](#gaps)
- [Amendment January 2026 — Bundled agents](#amendment-november-2026--bundled-agents)

## Purpose

The Package Catalogue makes adding an agent one action for the person — **Add it** — and keeps the list of agent instances on this computer with their install records (02:422–432, amended by ADR-082). For each add it asks the Checker whether the agent's parts pass and fall inside the company's trust policy, has the Resolver and Compiler build the bundle with the packs and overlays picked for the workspace (ADR-089, ADR-090 §5), has the Agent Folder Manager create the folder and the session harness's Installer write it, and has the Package Inspector describe what the agent can do. It applies updates between runs when what the agent may do or read is unchanged and asks the person otherwise (A-16), stops agents whose parts are withdrawn or moves them to the named replacement (ADR-090 §6), records the person's answer when an agent asks which pack to use (decision 64), installs the person's own draft as a trial, and removes an agent after the person confirms. It never edits a part's files.

## Approach

An orchestrator over the agent-catalogue modules with one persisted state machine per instance (2C `AgentInstanceStatus`): every step is a call to the module that owns the decision, and this component records the outcome. "Between runs" is read through a trait this component owns, `InstanceActivity`, which the program implements over the Session Supervisor (ADR-100 pattern: the Session Supervisor sits in a lower build phase and cannot be called directly). Whether an update changes what the agent may do or read is decided by comparing the Package Inspector's summaries of the installed and the candidate folder, in fixed code (ADR-085). Error codes take the prefix `PKG_` (*chosen here*); 2C's `AGI_*` codes are used for record validation. Rejected: *version-number rule for updates* — superseded in 0.36.0 (A-16); *a separate instance per workspace for every agent regardless of choices* — rejected in favour of one instance per (agent, workspace), because pack choices are recorded per workspace (decision 64) and change the bundle.

### Reconciliation assumptions

- **SA-RECON-01** (R6): every provider's own names and types win. This component holds the Catalogue Service, Resolver and Compiler, Checker, Installers, Agent Folder Manager and Package Inspector as their concrete types and calls their inherent methods with their error types (`CatalogueError`, `ResolveError`, `CheckError`, `InstallError`, `AfmError`, `InspectError`); the earlier port traits `Resolve`, `InstallChecks`, `Install`, `AgentFolders` and `Inspect` are dropped.
- **SA-RECON-02** (R1): the `agents.*` command table under *Public Interface* is the authoritative list the Service API catalogue merges.
- **SA-RECON-03** (R7): `AgentInstance` (with `stopped_reason`, C-22) and `HarnessKind` (C-1) are copied from the corrected 2C; a withdrawn part or lost trust stops an instance as `refused` with `stopped_reason`.
- **SA-RECON-04** (R3): migrations are exported by `migrations() -> ModuleMigrations`; journal entries are written with `Journal::append_entry(NewJournalEntry)`.
- **SA-RECON-05** (R18): the Resolver and the Checker read the Catalogue Service through their late-bound source; a trial of an own draft passes `catalogue.draft_source(...)` per request as `SourceOverride`.
- **SA-RECON-06** (pass 1b): `agents_in_workspace` is owned here because the Package Catalogue owns which instances serve a workspace (`agent_instance_workspaces`).
- **SA-RECON-07**: bundles live under the Resolver's `bundle_root` and are pruned by plan hash after each install, update and removal (ResolverAndCompiler.md `prune`); the earlier `<data root>/agents-staging` folder is dropped.

### Closing-round assumptions

- **SA-CLOSE-01** (*chosen here*; closes G-PKG-1): an instance's complete executable-part list comes from the Checker's `executable_parts(id)`, which returns the list the Checker derived and stored at the instance's latest `check_for_install` with `agent_instance_id = Some(id)`. **Add it** therefore mints the instance id (UUIDv7) before its install check and passes `Some(id)` (§A4); `preview_add` still passes `None`, so a preview stores nothing.
- **SA-CLOSE-02** (*chosen here*; closes G-PKG-2): 2C gains the transition `refused → ready`, taken in two cases only: (a) an instance stopped because its trust was lost (`stopped_by = trust`) returns to `ready` when the Checker's `reevaluate_trust` lists it in `gained`, because its folder is unchanged and the signed profile now allows every program it starts (§L3); (b) an instance stopped by a withdrawal (`stopped_by = withdrawal`) returns to `ready` when the person accepts a fixed version — a later repository commit whose plan no longer names the withdrawn part (§C5). Every other `refused` instance stays refused until it is removed.
- **SA-CLOSE-03** (*chosen here*): `source_scope(instance)` is the scope the Checker's **Check it** uses for an installed agent: the Catalogue Service's scope of the instance's home repository, or of the bundled catalogue for a bundled agent. A trial of an own draft has no merged repository and returns `PKG_TRIAL_NO_SCOPE`; the draft itself is checked by the Authoring Service.
- **SA-CLOSE-04** (*chosen here*; serves the Ordin Host's pack question, decision 64): an installed instance's open pack questions are read with `pending_choices(instance)`, which returns one `PendingChoice` per `PendingPackChoice` its installed plan left for the agent to ask. `PendingChoice` carries exactly what `record_answer` needs to answer it (`agent_instance_id`, `rule_index`, the candidate pack identifiers) plus the words the question shows (`class_label`, each candidate's name). The installed plan's `selections.pending_choices` are stored on the instance (`agent_instances.pending_choices`, migration 1) whenever `plan_hash` is stored, so the read needs no re-plan.

## Shared Context

### Shared types used (copied from Phase 2C, unchanged)

```rust
pub struct Timestamp(pub chrono::DateTime<chrono::Utc>);
pub struct Sha256Hex(pub String);
// UUIDv7 newtypes: AgentInstanceId, AgentRepositoryId, PartId, WorkspaceId, AgentDraftId, WithdrawnListEntryId

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AgentInstance {
    pub id: AgentInstanceId,
    pub display_name: String,                 // 1–120 (AGI_NAME_INVALID)
    pub package_name: String,                 // [a-z0-9._-]{1,214} (AGI_PACKAGE_NAME_INVALID)
    pub package_version: String,              // 1–64 (AGI_PACKAGE_VERSION_INVALID)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_repository_id: Option<AgentRepositoryId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,               // 40 hex (AGI_COMMIT_INVALID), except for the bundled catalogue (`BUNDLED_REPOSITORY_ID`), whose commit value is `ordin-<version>` (CatalogueService.md); with repository (AGI_REPOSITORY_MISMATCH)
    pub agent_folder_path: String,            // absolute, under the data root, unique (AGI_FOLDER_INVALID)
    pub lock_file_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audit_result: Option<AuditResult>,
    pub authority: Authority,
    pub parsed_declaration_ref: String,
    pub is_trial_of_own_draft: bool,
    pub status: AgentInstanceStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped_reason: Option<String>,       // plain words; with status refused (2C C-22)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_between_runs_at: Option<Timestamp>,
    pub installed_at: Timestamp,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditResult { Passed, Failed }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Authority { DocumentOnly, SystemChanging, RoutingOnly }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentInstanceStatus { Installing, Ready, Refused, Updating, UpdateAwaitingChoice, Removed }

// Part, PartKind, PartStatus, WithdrawnListEntry: as the Catalogue Service spec copies them from 2C.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepairAction { TryAgain, SignInAgain }

// ordin_types::domain::identity (2C, decision 80: C-1)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HarnessKind { ClaudeCode, CopilotCli }

// ordin_types::workflow_file (2C wire)
pub enum AgentRepositoryRef { ProfileKey(String), Address(String) }
```

2C transitions this component enforces: — →`installing` on **Add it**; `installing`→`ready` when install and checks pass; `installing`→`refused` when a check fails (folder removed); `ready`→`updating` (update that changes nothing it may do or read, between runs); `ready`→`update_awaiting_choice` (update that changes what it may do or read); `update_awaiting_choice`→`updating` (accepted) or →`ready` (declined); `updating`→`ready`; `ready`→`refused` when a part it uses is withdrawn or its trust is lost, with `stopped_reason` set (2C C-22); `refused`→`ready` when trust is regained or the person accepts a fixed version (SA-CLOSE-02); `ready`→`removed` (person confirms). `refused` only when `audit_result = failed`, the Checker refused it, or `stopped_reason` is present (`AGI_STATE_INCONSISTENT`). Storage: `agent_instances`, journal database, owned by the Package Catalogue (2C).

### Words this component owns (from 11; rendered by the screens through Fluent, message ids *chosen here*)

| Message id | en-GB text | Source |
|---|---|---|
| `agent-add-unsafe` | This agent could not be added safely | 03 *Add an agent*; 02:425 |
| `agent-add-needs-it` | This agent needs IT approval | 03 *Add an agent*; ADR-013 |
| `agent-updated-between-runs` | Updated between runs today; what it may do hasn't changed, so nothing was asked. | A-16; 02:428 |
| `agent-unavailable-pack-missing` | Not available in this workspace: it needs a [kind of pack] this workspace doesn't settle. | ADR-089 |
| `agent-stopped-withdrawn` | [agent] stopped: [ability] was withdrawn by [repository]. | ADR-082, ADR-090 §6 |
| `agent-stopped-trust-lost` | [agent] stopped: your shared rules no longer allow one of the programs it uses. Your other agents still work. (*amended January 2026 (user decision; Approved by the user January 2026)*: no sentence sends the person to IT) | 04:52 (trust lost) |

### Boundary interfaces this spec uses (owned by other components; copied from their specs)

Every provider is held as its concrete type; the crates export no traits for these calls (Checker, Agent Folder Manager), and a test double is a private port trait in this crate with exactly these signatures.

```rust
// ordin-agent-model — Agent Model (AgentModel.md), imported through the Resolver's re-export
// `ordin_resolver::model` (2B-3 gives this crate no Agent Model edge), as the Release Builder does.
pub struct SourceScope { pub home: RepositoryRef, pub profile: Vec<RepositoryRef>, pub include_bundled: bool }
pub enum RepositoryRef { Repository(AgentRepositoryId), Bundled }
pub struct PartRef { pub kind: PartKind, pub id: String, pub name: String, pub version: String,
                     pub content_hash: String, pub repository: String, pub commit: String, pub loading: Option<LoadingMode> }
pub struct ResolutionPlan { pub plan_hash: String, pub root: PartRef, pub target_harness: String,
    pub overlay_order: Vec<PartRef>, pub practice_packs: Vec<PartRef>, pub resolved: Vec<PartRef>,
    pub selections: Selections, pub warnings: Vec<String>, pub withdrawn_snapshot: String,
    pub tool_policy: Option<ResolvedToolPolicy> }
pub struct Selections { pub practice_packs: Vec<SelectedPart>, pub overlays: Vec<SelectedPart>, pub pending_choices: Vec<PendingPackChoice> }
pub struct SelectedPart { pub id: String, pub chosen_by: ChosenBy }
pub enum ChosenBy { WorkspaceCode, MakerFixed, PersonAnswer, PersonChange, AgentDefault, InterfaceLanguage }
pub struct PendingPackChoice { pub rule_index: u32, pub at_least: u32, pub class: Option<String>, pub choices: Vec<String> }
pub struct LockFile { /* lockfile_schema, plan_hash, target_harness, composition, artefacts, overlays_applied, selections */ }
pub trait PartSource;   // implemented by the Catalogue Service
// Types named below and not copied here (ExecutablePartDecision, ExecutablePartKind, CheckReport, BundleManifest,
// HarnessLaunch, CommandName, PackageModel, MayDoChangeKind, AgentFolderState) are as their owners' specs define them.

// ordin-catalogue — Catalogue Service (CatalogueService.md)
impl CatalogueService {
    pub fn subscribe(&self) -> tokio::sync::broadcast::Receiver<CatalogueNotice>;
    pub async fn part(&self, id: PartId) -> Result<PartView, CatalogueError>;
    pub async fn find_part(&self, repository: AgentRepositoryId, kind: PartKind, identifier: &str, version: Option<&str>) -> Result<PartView, CatalogueError>;
    pub async fn search(&self, query: LibraryQuery) -> Result<Page<LibraryEntry>, CatalogueError>;
    pub async fn list_repositories(&self) -> Result<Vec<RepositorySummary>, CatalogueError>;
    pub async fn source_scope(&self, home: RepositoryRef) -> Result<SourceScope, CatalogueError>;
    pub async fn repository_by_ref(&self, reference: &AgentRepositoryRef) -> Result<Option<AgentRepository>, CatalogueError>;
    pub async fn repository_ref(&self, id: AgentRepositoryId) -> Result<AgentRepositoryRef, CatalogueError>;
    pub async fn draft_source(&self, id: AgentRepositoryId, worktree: std::path::PathBuf) -> Result<std::sync::Arc<dyn PartSource>, CatalogueError>;
}
// `CatalogueService` is also a `PartSource`; this component calls `PartSource::withdrawn(&self, scope: &SourceScope)` to read the
// withdrawn-list entries a `RepositoryUpdated` notice names (§D).
pub enum CatalogueNotice {
    RepositoryUpdated { agent_repository_id: AgentRepositoryId, commit: String, newly_withdrawn: Vec<WithdrawnListEntryId> },
    RepositoryDropped { agent_repository_id: AgentRepositoryId },
}
// PartView, LibraryQuery, LibraryEntry, RepositorySummary, Page<T>, CatalogueError { code, retryable, action, detail }: as CatalogueService.md defines them.

// ordin-resolver — Resolver and Compiler (ResolverAndCompiler.md)
impl ResolverAndCompiler {
    pub async fn resolve(&self, request: &ResolveRequest) -> Result<ResolutionPlan, ResolveError>;
    pub async fn build(&self, request: &ResolveRequest) -> Result<Bundle, ResolveError>;
    pub fn prune(&self, keep: &std::collections::BTreeSet<String>) -> Result<PruneReport, ResolveError>;
    pub fn open_bundle(&self, plan_hash: &str) -> Result<Bundle, ResolveError>;   // the installed or candidate bundle: lock-file parts (§D), "Uses" selections and the candidate's folder (§C)
}
pub struct ResolveRequest {
    pub scope: SourceScope, pub root_id: String, pub root_version: Option<String>,
    pub target_harness: HarnessKind,         // 2C `HarnessKind`; plan and lock carry its snake_case spelling
    pub workspace_languages: Vec<String>, pub interface_language: String,
    pub pack_answers: Vec<PackAnswer>, pub pack_changes: Vec<String>, pub overlay_changes: Vec<String>,
    pub replacements: Vec<Replacement>, pub staged: Vec<StagedPart>, pub allow_draft_root: bool,
    pub source: Option<SourceOverride>,
}
pub struct PackAnswer { pub rule_index: u32, pub pack_ids: Vec<String> }
pub struct Replacement { pub withdrawn_id: String, pub withdrawn_kind: PartKind, pub replacement_id: String, pub replacement_version: Option<String> }
pub struct SourceOverride(pub std::sync::Arc<dyn PartSource>);
pub struct Bundle { pub plan: ResolutionPlan, pub manifest: BundleManifest, pub lock_file: LockFile, pub lock_file_bytes: Vec<u8>, pub dir: std::path::PathBuf }
pub struct PruneReport { pub removed: u32, pub kept: u32, pub bytes_freed: u64 }
pub enum ResolveError { /* RES_* codes, e.g. RequiredPackUnsettled { rule_index, class }, PartWithdrawn { part, replacement }, SourceNotBound */ }
impl ResolveError { pub fn retryable(&self) -> bool; }

// ordin-checker — Checker (Checker.md)
impl Checker {
    pub async fn check_for_install(&self, request: &InstallCheck) -> Result<InstallCheckReport, CheckError>;
    pub async fn executable_parts(&self, instance: AgentInstanceId) -> Result<Vec<ExecutablePart>, CheckError>;
    pub async fn decide_executable_parts(&self, id: AgentInstanceId, parts: &[ExecutablePart]) -> Result<Vec<ExecutablePartDecision>, CheckError>;
    pub async fn forget_instance(&self, id: AgentInstanceId) -> Result<(), CheckError>;
}
pub struct InstallCheck { pub plan: ResolutionPlan, pub scope: SourceScope, pub agent_instance_id: Option<AgentInstanceId>, pub source: Option<SourceOverride> }
pub enum InstallVerdict { Clean, Failed, NeedsItApproval { parts: Vec<ExecutablePart> } }
pub struct InstallCheckReport { pub verdict: InstallVerdict, pub report: CheckReport }
pub struct ExecutablePart { pub part_name: String, pub kind: ExecutablePartKind, pub declared_by: String }
pub struct TrustChanges { pub lost: Vec<AgentInstanceId>, pub gained: Vec<AgentInstanceId> }
pub enum CheckError { /* CHK_* codes */ }
impl CheckError { pub fn retryable(&self) -> bool; }

// ordin-installers — Installers (Installers.md)
impl Installers {
    pub async fn install(&self, request: &InstallRequest) -> Result<InstallOutcome, InstallError>;
    pub async fn update(&self, request: &InstallRequest) -> Result<InstallOutcome, InstallError>;
    pub async fn update_in_session(&self, request: &InstallRequest) -> Result<InstallOutcome, InstallError>;
    pub async fn verify(&self, id: AgentInstanceId) -> Result<VerifyOutcome, InstallError>;
    pub async fn verify_and_repair(&self, id: AgentInstanceId, scope: &SourceScope) -> Result<InstallOutcome, InstallError>;
    pub async fn uninstall(&self, id: AgentInstanceId) -> Result<(), InstallError>;
    pub async fn record(&self, id: AgentInstanceId) -> Result<InstallRecord, InstallError>;
}
pub struct InstallRequest { pub agent_instance_id: AgentInstanceId, pub harness: HarnessKind, pub plan_hash: String }
pub struct InstallOutcome { pub record: InstallRecord, pub restart_required: bool, pub repaired: bool }
pub struct InstallRecord { /* …, harness, plan_hash, lock_file_sha256, tool_policy, launch: HarnessLaunch,
    commands: Vec<CommandName>, needs_person_present: bool, reference_only_parts: Vec<String>, … */ }
pub enum VerifyOutcome { Verified, Mismatch { changed: Vec<String>, missing: Vec<String> } }
pub enum InstallError { /* INST_* codes, e.g. RepairFailed { code } */ }
impl InstallError { pub fn retryable(&self) -> bool; }

// ordin-agent-folders — Agent Folder Manager (AgentFolderManager.md)
impl AgentFolderManager {
    pub async fn create(&self, id: AgentInstanceId) -> Result<AgentFolder, AfmError>;
    pub async fn remove(&self, id: AgentInstanceId) -> Result<(), AfmError>;
}
pub struct AgentFolder { pub agent_instance_id: AgentInstanceId, pub folder_path: std::path::PathBuf, pub meta_path: std::path::PathBuf, pub state: AgentFolderState, pub created_at: Timestamp }
pub enum AfmError { /* AFM_* codes */ }

// ordin-package-inspector — Package Inspector (PackageInspector.md)
impl PackageInspector {
    pub async fn inspect(&self, request: &InspectRequest) -> Result<InspectOutcome, InspectError>;
    pub async fn inspect_candidate(&self, request: &InspectRequest) -> Result<PackageModel, InspectError>;
    pub async fn forget(&self, id: AgentInstanceId) -> Result<(), InspectError>;
    pub async fn set_workspaces(&self, id: AgentInstanceId, workspace_ids: Vec<WorkspaceId>) -> Result<(), InspectError>;
    pub async fn model(&self, id: AgentInstanceId) -> Result<PackageModel, InspectError>;   // the tasks shown on an installed agent
}
pub fn may_do(model: &PackageModel) -> MayDo;
pub fn compare_may_do(installed: &MayDo, candidate: &MayDo) -> Vec<MayDoChange>;
pub struct InspectRequest {
    pub agent_instance_id: AgentInstanceId, pub folder_path: std::path::PathBuf, pub bundle_dir: Option<std::path::PathBuf>,
    pub repository_names: std::collections::BTreeMap<String, String>,
    pub part_states: std::collections::BTreeMap<String, PartState>,
    pub install: Option<InstallFacts>,
}
pub struct InstallFacts { pub plugin_name: Option<String>, pub command_names: std::collections::BTreeMap<String, String>,
                          pub reference_only_parts: Vec<String>, pub needs_person_present: bool }
pub enum PartState { InUse, NotForNewAgents, Withdrawn }
pub struct InspectOutcome { pub model: PackageModel, pub parsed_declaration_ref: String, pub may_do: MayDo }
pub struct MayDo { pub tools: Vec<String>, pub reads: Vec<String>, pub connections: Vec<String>,
                   pub tool_policy_digest: Option<String>, pub declaration_digest: Option<String>, pub authority: Authority }
pub struct MayDoChange { pub kind: MayDoChangeKind, pub name: String, pub message_id: &'static str }
pub enum InspectError { /* PKI_* codes, e.g. DeclarationRefused { code, retryable } */ }
impl InspectError { pub fn retryable(&self) -> bool; }

// ordin-journal — Journal and Artefact Store (JournalAndArtefactStore.md; R3)
pub enum Datastore { Sqlite(sqlx::SqlitePool), Postgres(sqlx::PgPool) }
impl Datastore { pub fn sqlite(&self) -> Option<&sqlx::SqlitePool>; }
pub type MigrationStep = (i64, &'static str, &'static str);
pub struct ModuleMigrations { pub module: &'static str, pub sqlite: &'static [MigrationStep], pub postgres: &'static [MigrationStep] }
impl Journal { pub async fn append_entry(&self, entry: NewJournalEntry) -> Result<JournalEntry, JournalError>; }
pub struct NewJournalEntry { pub kind: String, pub component: String, pub run_id: Option<RunId>, pub crew_run_id: Option<CrewRunId>,
                             pub workspace_id: Option<WorkspaceId>, pub summary: String, pub data: serde_json::Value }
```

## Public Interface

```rust
pub struct PackageCatalogue { /* private */ }

/// Owned here; implemented by the program over the Session Supervisor (ADR-100 pattern).
pub trait InstanceActivity: Send + Sync {
    fn running(&self, id: AgentInstanceId) -> bool;
    fn idle(&self) -> tokio::sync::broadcast::Receiver<AgentInstanceId>;   // fired when an instance's last run ends
}

/// Owned here; implemented by the program over the Organisation Profile: `ProfileSnapshot::default_harness()`
/// mapped `HarnessName::ClaudeCode` → `HarnessKind::ClaudeCode`, `HarnessName::Copilot` → `HarnessKind::CopilotCli`
/// (OrganisationProfile.md, consumer table).
pub trait HarnessSettings: Send + Sync { fn default_harness(&self) -> HarnessKind; }

pub struct PackageCatalogueDeps {
    pub datastore: ordin_journal::Datastore,
    pub journal: std::sync::Arc<ordin_journal::Journal>,
    pub catalogue: std::sync::Arc<ordin_catalogue::CatalogueService>,
    pub resolver: std::sync::Arc<ordin_resolver::ResolverAndCompiler>,
    pub checker: std::sync::Arc<ordin_checker::Checker>,
    pub installers: std::sync::Arc<ordin_installers::Installers>,
    pub folders: std::sync::Arc<ordin_agent_folders::AgentFolderManager>,
    pub inspector: std::sync::Arc<ordin_package_inspector::PackageInspector>,
    pub harness: std::sync::Arc<dyn HarnessSettings>,
    pub activity: std::sync::Arc<dyn InstanceActivity>,
}

/// Module `package_catalogue`; empty `postgres` (not in the agent profile). Registered by the program (R3).
pub fn migrations() -> ordin_journal::ModuleMigrations;   // module "package_catalogue" (ModuleMigrations.module)

impl PackageCatalogue {
    /// Bundles are written by the Resolver and Compiler under its own `bundle_root`; this component keeps no staging folder.
    pub fn new(deps: PackageCatalogueDeps) -> Self;
    pub async fn run(&self, shutdown: tokio_util::sync::CancellationToken) -> Result<(), PackageError>;
    pub fn subscribe(&self) -> tokio::sync::broadcast::Receiver<AgentNotice>;

    pub async fn preview_add(&self, input: AddAgentInput) -> Result<AddPreview, PackageError>;
    pub async fn add(&self, input: AddAgentInput) -> Result<AddOutcome, PackageError>;
    pub async fn list(&self, workspace_id: Option<WorkspaceId>) -> Result<Vec<InstalledAgent>, PackageError>;
    pub async fn change_choice(&self, input: ChangeChoiceInput) -> Result<InstalledAgent, PackageError>;
    pub async fn record_answer(&self, input: ChangeChoiceInput) -> Result<InstalledAgent, PackageError>;
    pub async fn accept_update(&self, id: AgentInstanceId) -> Result<InstalledAgent, PackageError>;
    pub async fn decline_update(&self, id: AgentInstanceId) -> Result<InstalledAgent, PackageError>;
    pub async fn remove(&self, input: RemoveAgentInput) -> Result<(), PackageError>;
    pub async fn ensure_ready(&self, id: AgentInstanceId) -> Result<InstalledAgent, PackageError>;
    pub async fn add_trial(&self, input: TrialInput) -> Result<InstalledAgent, PackageError>;
    /// One instance by id, removed instances included (status `removed`).
    pub async fn get(&self, id: AgentInstanceId) -> Result<InstalledAgent, PackageError>;
    /// Verify every `ready` or `updating` instance's folder against its lock file; with `repair`, rebuild a damaged one (SA-INST-01).
    pub async fn verify_agent_folders(&self, repair: bool) -> Result<AgentFolderReport, PackageError>;

    // Ordin Host (interaction X-9 of OrdinHost.md)
    /// Workflow file format 3: is the agent (repository, identifier, version) in this workspace?
    pub async fn match_workflow_agent(&self, workspace_id: WorkspaceId, repository: &AgentRepositoryRef, id: &str, version: &str) -> Result<AgentMatch, PackageError>;
    /// Workflow file formats 1–2: is an agent of this display name in this workspace?
    pub async fn match_by_name(&self, workspace_id: WorkspaceId, name: &str) -> Result<AgentMatch, PackageError>;
    /// (repository, identifier, version, display name) of an installed instance, for writing a workflow file format 3.
    pub async fn agent_identity(&self, agent_instance_id: AgentInstanceId) -> Result<(AgentRepositoryRef, String, String, String), PackageError>;
    /// Library agents that fit a need in words, at most 10, best first, marked when already in this workspace.
    pub async fn find_agents(&self, workspace_id: WorkspaceId, need: &str) -> Result<Vec<AgentFound>, PackageError>;
    /// Confirms an agent may be proposed: an offered, current WorkspaceProfile of that repository.
    pub async fn check_proposal(&self, agent_repository_id: AgentRepositoryId, agent: &str) -> Result<(), PackageError>;
    /// True when the installed agent may use the Mail Service's tools (`mail` server); false for an unknown instance.
    pub async fn can_send_email(&self, agent_instance_id: AgentInstanceId) -> bool;
    /// The pack questions an installed instance's plan left open, lowest `rule_index` first (§N, SA-CLOSE-04).
    pub async fn pending_choices(&self, instance: AgentInstanceId) -> Result<Vec<PendingChoice>, PackageError>;

    // Knowledge Service (agent knowledge of a workspace's agents)
    /// The non-removed instances serving one workspace, ordered by `display_name` then instance id.
    pub async fn agents_in_workspace(&self, id: WorkspaceId) -> Result<Vec<WorkspaceAgent>, PackageError>;

    // The program, after the Checker's `reevaluate_trust` (Checker.md step 32)
    /// Stops each `ready` instance in `changes.lost` (status `refused`, `stopped_by = trust`, `stopped_reason` set);
    /// returns each instance in `changes.gained` that trust loss had stopped to `ready` (SA-CLOSE-02).
    pub async fn apply_trust_changes(&self, changes: &TrustChanges) -> Result<(), PackageError>;

    // The program, filling `checker.check_installed` (Checker.md, Service API commands)
    /// The source scope an installed instance's parts resolve in (SA-CLOSE-03).
    pub async fn source_scope(&self, instance: AgentInstanceId) -> Result<SourceScope, PackageError>;
}
```

Inputs and results (*chosen here*; Service API inputs carry `deny_unknown_fields`):

```rust
pub struct AddAgentInput {
    pub workspace_id: WorkspaceId,
    pub agent: PartId,                        // a WorkspaceProfile part offered by the Catalogue Service
    /// Filled by the program from the Project Service before the call (languages of the workspace's linked code).
    pub workspace_languages: Vec<String>,
    pub interface_locale: String,             // BCP 47, e.g. "en-GB"
    pub choices: Vec<PackChoice>,             // from **Change**; empty on a first add
}
/// A pack choice for one required pack rule of the agent (ADR-089 *Change*, decision 64).
pub struct PackChoice {
    pub rule_index: u32,                      // 0-based index in the agent's requiredPracticePacks (Resolver `PackAnswer`)
    pub packs: Vec<String>,                   // pack part identifiers
}
/// One pack or overlay a plan picked, for "Uses: …" (derived from `ResolutionPlan.selections`).
pub struct UsesItem {
    pub kind: PartKind,
    pub identifier: String,
    pub label: String,                        // the part's name from the Catalogue Service
    pub chosen_by: ChosenBy,
    pub changeable: bool,                     // false for `MakerFixed`; true otherwise
}
pub struct AddPreview { pub agent_name: String, pub from: String, pub uses: Vec<UsesItem>, pub asks: Vec<PendingPackChoice>, pub available: Availability }
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Availability { Available, PackMissing { pack_class_label: String }, NeedsItApproval { parts: Vec<String> }, Unsafe }
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AddOutcome {
    Ready { agent: InstalledAgent },
    Unsafe,                                   // message agent-add-unsafe, no action
    NeedsItApproval { parts: Vec<String> },   // message agent-add-needs-it, no action
    PackMissing { pack_class_label: String },
}
pub struct InstalledAgent {
    pub instance: AgentInstance,
    pub workspaces: Vec<WorkspaceId>,
    pub tasks: Vec<String>,
    pub uses: Vec<UsesItem>,
    pub update: Option<PendingUpdate>,        // the stopped reason is `instance.stopped_reason`
}
pub struct PendingUpdate { pub to_commit: String, pub may_do_changes: Vec<MayDoChange> }   // the Package Inspector's plain-words differences
pub struct ChangeChoiceInput { pub agent_instance_id: AgentInstanceId, pub choice: PackChoice }
/// One open pack question of an installed instance (decision 64; SA-CLOSE-04). Answered with `record_answer`
/// as `ChangeChoiceInput { agent_instance_id, choice: PackChoice { rule_index, packs } }`, `packs` taken from `choices`.
pub struct PendingChoice {
    pub agent_instance_id: AgentInstanceId,   // → ChangeChoiceInput.agent_instance_id
    pub rule_index: u32,                      // → PackChoice.rule_index
    pub at_least: u32,                        // how many packs PackChoice.packs must hold
    pub class_label: String,                  // the rule's class; "pack" when the rule names none
    pub choices: Vec<PendingChoiceOption>,    // the rule's candidates, sorted by identifier
}
pub struct PendingChoiceOption {
    pub pack: String,                         // pack part identifier → an element of PackChoice.packs
    pub label: String,                        // the pack's name from the Catalogue Service; the identifier when the lookup fails
}
pub struct RemoveAgentInput { pub agent_instance_id: AgentInstanceId, pub workspace_id: Option<WorkspaceId> }
pub enum AgentMatch {
    Present { agent_instance_id: AgentInstanceId, display_name: String },
    OtherVersion { agent_instance_id: AgentInstanceId, display_name: String, installed_version: String },
    Missing,
}
pub struct AgentFound {
    pub agent: PartId,
    pub agent_repository_id: AgentRepositoryId,
    pub identifier: String,
    pub name: String,
    pub summary: String,                      // one sentence, from the Catalogue Service's PartView
    pub from: String,                         // repository display name or "ordin"
    pub in_workspace: Option<AgentInstanceId>,
}
pub struct AgentFolderReport { pub checked: u32, pub repaired: u32, pub failed: Vec<AgentFolderFailure> }
pub struct AgentFolderFailure { pub agent_name: String, pub code: String /* PKG_FOLDER_UNUSABLE or PKG_FOLDER_MISMATCH */ }
/// Knowledge Service's view of one agent of a workspace (KnowledgeService.md).
pub struct WorkspaceAgent { pub agent_instance_id: AgentInstanceId, pub display_name: String }

pub struct TrialInput { pub agent_draft_id: AgentDraftId, pub agent_repository_id: AgentRepositoryId, pub worktree: std::path::PathBuf, pub agent: String /* identifier */, pub workspace_id: WorkspaceId, pub workspace_languages: Vec<String>, pub interface_locale: String }

#[derive(Debug, Clone)]
pub enum AgentNotice {
    Added { agent_instance_id: AgentInstanceId, workspace_id: WorkspaceId },
    UpdatedBetweenRuns { agent_instance_id: AgentInstanceId },
    UpdateNeedsChoice { agent_instance_id: AgentInstanceId },         // an entry in Needs you
    Stopped { agent_instance_id: AgentInstanceId, reason: String },   // withdrawn or trust lost
    /// A refused instance is ready again (trust regained, or a fixed version accepted; SA-CLOSE-02).
    Resumed { agent_instance_id: AgentInstanceId },
    Removed { agent_instance_id: AgentInstanceId },
}

#[derive(Debug, thiserror::Error)]
#[error("{code}")]
pub struct PackageError { pub code: &'static str, pub retryable: bool, pub action: Option<RepairAction>, pub detail: String }
```

Service API commands. Under the reconciliation ruling that each module owns its command names (SA-RECON, R1), this list is authoritative for the Service API catalogue:

| Command | Input | Result | Called by |
|---|---|---|---|
| `agents.preview_add` | `AddAgentInput` | `AddPreview` | Screens (agent library, **Add it**) |
| `agents.add` | `AddAgentInput` | `AddOutcome` | Screens |
| `agents.list` | `{ "workspace_id": Option<WorkspaceId> }` | `Vec<InstalledAgent>` | Screens |
| `agents.get` | `{ "agent_instance_id": AgentInstanceId }` | `InstalledAgent` | Screens (agent page) |
| `agents.change_choice` | `ChangeChoiceInput` | `InstalledAgent` | Screens (**Change**) |
| `agents.accept_update` | `{ "agent_instance_id": AgentInstanceId }` | `InstalledAgent` | Screens (Needs you) |
| `agents.decline_update` | `{ "agent_instance_id": AgentInstanceId }` | `InstalledAgent` | Screens (Needs you) |
| `agents.remove` | `RemoveAgentInput` | `Done` | Screens (after the confirmation) |

The Service API fills `AddAgentInput.workspace_languages` from the Project Service before the call (the screens send the other fields); `agents.add` returns `AddOutcome`, never a bare instance.

In-process methods and their callers:

| Method | Called by |
|---|---|
| `run`, `migrations`, `new` | the program |
| `subscribe` | the program (maps `AgentNotice` to Service API events, below) |
| `record_answer` | Ordin Host (the agent's pack question, decision 64; OrdinHost.md step 8.3 (a0) through step 38, X-9) |
| `pending_choices` | Ordin Host (before a delegated task starts on an instance; OrdinHost.md step 8.3 (a0), X-9) |
| `ensure_ready` | Ordin Host, before a session starts on an instance |
| `add_trial` | Ordin Host (`AuthoringHost::add_trial` for the Authoring Service); it fills `workspace_languages` and `interface_locale` and maps a `PackageError` to `OhError` `OH_DEPENDENCY_FAILED` carrying the `PKG_*` code (OrdinHost.md) |
| `verify_agent_folders` | Setup Assistant (AgentFolders step) |
| `match_workflow_agent`, `match_by_name`, `agent_identity`, `find_agents`, `check_proposal`, `can_send_email` | Ordin Host (X-9) |
| `list` (in-process) | the program's `SearchSource` for Home and Search, which offers installed agents by display name |
| `agents_in_workspace` | Knowledge Service (agent knowledge of a workspace's agents) |
| `apply_trust_changes` | the program, with the `TrustChanges` the Checker's `reevaluate_trust` returns on each new verified profile |
| `source_scope` | the program, filling the `scope` argument of the Checker's `checker.check_installed` command (Checker.md) |

**Events the program raises from `AgentNotice`** (the Package Catalogue owns no Service API event of its own): `Added`, `UpdatedBetweenRuns`, `Stopped`, `Resumed` and `Removed` → `workspace_changed` for each workspace the instance serves; `UpdateNeedsChoice` → `needs_you_changed` (the pending update is an entry in Needs you until accepted or declined); `Removed` → the program also calls the Workspace Service's `revoke_grantee(Grantee::AgentInstance { agent_instance_id })` so the removed instance keeps no folder or email grant.

### Example

`agents.add` input `{"workspace_id":"0192a0f1-1111-7222-8333-444455556666","agent":"0192a2c0-0000-7000-8000-0000000000aa","workspace_languages":["go"],"interface_locale":"en-GB","choices":[]}` → `{"kind":"ready","agent":{"instance":{…"display_name":"Release planner","status":"ready"…},"workspaces":["0192a0f1-…"],"tasks":["Plan the release"],"uses":[{"kind":"PracticePack","label":"Go",…},{"kind":"PracticePack","label":"Test pyramid",…}],"update":null,"stopped_reason":null}}`.

## Internal Logic

**A0. Building the requests (used by every section below).**
1. **Scope:** `catalogue.source_scope(RepositoryRef::Repository(agent_repository_id))` (CatalogueService.md); a bundled agent uses `RepositoryRef::Bundled`.
2. **`ResolveRequest`:** `scope`; `root_id` = the agent part's `identifier`; `root_version` = `Some(part.version)` of the `PartView` read in §A1 (for an update, `None`: the head version); `target_harness` = the instance's `HarnessKind`, passed unchanged (the harness is `harness.default_harness()` at first add and the install record's `harness` afterwards); `workspace_languages` and `interface_language` from the input at first add (stored in the instance's `workspace_languages` and `interface_locale` columns) and from those columns for every later re-plan; `pack_answers` = the stored choices with source `agent_asked` as `PackAnswer { rule_index, pack_ids: packs }`; `pack_changes` = the union of the packs of the stored choices with source `person_change`; `overlay_changes` = empty; `replacements` = empty except in §D; `staged` = empty; `allow_draft_root = false` (true only in §G); `source = None` (the bound catalogue; `Some(SourceOverride(draft source))` only in §G).
3. **`ResolveError` mapping:** `RequiredPackUnsettled { class, .. }` → `PackMissing { pack_class_label: class or "pack" }`; `PartWithdrawn` → `PKG_AGENT_NOT_OFFERED`; any other error with `retryable()` → `PKG_CHECK_UNAVAILABLE`; any other permanent error → outcome `Unsafe` (journal entry `agent_add_refused` with the error code).
4. **Uses and asks:** `uses` = one `UsesItem` per `plan.selections.practice_packs` and `plan.selections.overlays` entry, kind from the matching `PartRef` of `plan.resolved`, `label` = `catalogue.find_part(...)`'s `part.name` (the identifier when the lookup fails), `changeable = chosen_by != MakerFixed`; `asks` = `plan.selections.pending_choices` (decision 64: left for the agent to ask).
5. **`InspectRequest`:** `folder_path` = the agent folder; `bundle_dir = Some(bundle.dir)`; `repository_names` = `"bundled"` → `"ordin"` plus, for every `RepositorySummary` of `catalogue.list_repositories()`, `"<host>/<repository>"` → `display_name`; `part_states` = for each `PartRef` of `plan.resolved`, the `state_label` of its `catalogue.find_part` (`Current`/`NotOffered` → `InUse`, `NotForNewAgents` → `NotForNewAgents`, `Withdrawn` → `Withdrawn`); `install = Some(InstallFacts)` from `installers.record(id)`: `plugin_name` from `HarnessLaunch::ClaudeCode.plugin_name` (None for Copilot), `command_names` from `commands` (`command_id` → `session_name`), `reference_only_parts`, `needs_person_present`.
6. **Journal entries:** `journal.append_entry(NewJournalEntry { kind, component: "package_catalogue", run_id: None, crew_run_id: None, workspace_id, summary, data })`, kinds `agent_added`, `agent_add_refused`, `agent_update_refused`, `agent_repaired`, `agent_stopped`, `agent_resumed`, `agent_removed` (*chosen here*). A journal failure is logged `agent.journal_failed` at `warn` and does not undo the step.

**A. Preview and add.**
1. `catalogue.part(agent)`: `CAT_PART_UNKNOWN` → `PKG_AGENT_UNKNOWN`; not a WorkspaceProfile → `PKG_NOT_AN_AGENT`; `offered = false` or state `Withdrawn` → `PKG_AGENT_NOT_OFFERED`; state `NotForNewAgents` → `PKG_DEPRECATED_AS_AGENT` (2C rule; the code is this component's, EH-D6); another `CatalogueError` → `PKG_LIBRARY_UNAVAILABLE`.
2. An instance of the same agent identifier already in this workspace, not `removed` → `PKG_ALREADY_ADDED`.
3. `resolver.resolve(&request)` (§A0.2), errors per §A0.3.
4. `checker.check_for_install(&InstallCheck { plan, scope, agent_instance_id, source: None })` — `agent_instance_id` is `None` for `preview_add`; for `add` it is `Some(id)` with `id` a UUIDv7 minted here and used for the row inserted in step 6 (SA-CLOSE-01): `Failed` → `Unsafe` (journal `agent_add_refused` with the report's `check_run_id`; nothing created); `NeedsItApproval { parts }` → `NeedsItApproval { parts: part_name of each }` (nothing created); `CheckError` → `PKG_CHECK_UNAVAILABLE` (retryable).
5. `preview_add` stops here and returns `AddPreview` with `uses` and `asks` (§A0.4). `add` continues.
6. Insert `agent_instances` (`installing`, `display_name` from the part's name, `package_name` = the identifier's slug, `package_version` = the part's version, `agent_repository_id`, `commit`, `is_trial_of_own_draft = false`, `authority = document_only` placeholder, `harness` = `harness.default_harness()`) and the choices.
7. `folders.create(id)` → `AgentFolder` (its `folder_path` is `agent_folder_path`); `resolver.build(&request)` → `Bundle`; `installers.install(&InstallRequest { agent_instance_id: id, harness, plan_hash: bundle.plan.plan_hash })` → `InstallOutcome` (its `record` is kept by the Installers and read back through `record(id)`).
8. `inspector.inspect(&InspectRequest)` (§A0.5) → `InspectOutcome`: set `authority` = `model.authority`, `parsed_declaration_ref`, `lock_file_path` = `<folder_path>/ordin.lock`, `may_do` = JSON of `outcome.may_do`, `audit_result = passed`, `plan_hash` = the bundle's; `pending_choices` = JSON of the bundle plan's `selections.pending_choices` (SA-CLOSE-04; every step that repeats §A8, §B and §C included, writes both together); `parts = checker.executable_parts(id)` (the complete list stored by step 4's check, SA-CLOSE-01) then `checker.decide_executable_parts(id, &parts)` — a `CheckError` from either counts as a step-8 failure (§A10); `status = ready`; insert the workspace membership; `inspector.set_workspaces(id, memberships)`; journal `agent_added` with the lock file digest, the check run id and the trust outcome (03 *Add an agent*); `resolver.prune(live plan hashes)` (§A9); notice `Added`.
9. **Prune:** after every install, update and removal, `resolver.prune(keep)` with `keep` = the `plan_hash` of every instance not `removed` plus every pending update's candidate plan hash; a `ResolveError` is logged `agent.prune_failed` at `warn` and never fails the step.
10. A failure in step 7 or 8: `installers.uninstall(id)` when step 7 reached the installer, `folders.remove(id)`, and retry steps 7–8 once (03 error posture); a second failure → `status = refused`, `audit_result = failed`, folder removed, `PKG_INSTALL_FAILED` (retryable by a new **Add it**). `InspectError::DeclarationRefused` counts as such a failure (the Package Inspector holds no instance status; the Package Catalogue sets it).

**B. Change and answer (ADR-089 *Change*, decision 64).** `change_choice` / `record_answer`: `choice.rule_index` must name a required pack rule of the agent and every pack must be one of its candidates → a `ResolveError::PackNotAllowed` from the re-plan maps to `PKG_CHOICE_NOT_ALLOWED`; store the choice (`person_change` for `change_choice`, `agent_asked` for `record_answer`); re-plan (§A0.2), re-check (§A4 with `agent_instance_id = Some(id)`), `resolver.build`; then:
- `record_answer`, and `change_choice` while `activity.running(id)` is true: `installers.update_in_session(&request)` (C-64: the change takes effect at the next turn); `restart_required = true` in the outcome → the instance's notice `UpdatedBetweenRuns` is not sent and the Ordin Host resumes the session (C-64 fallback, owned by the Session Supervisor).
- `change_choice` with no running session: `installers.update(&request)`.
- After either: re-inspect (§A8, without the membership insert), `ready`, prune (§A9).

**C. Updates (A-16).** On `CatalogueNotice::RepositoryUpdated` for a repository with `ready` instances, and once when `run` starts for every repository that holds a `ready` instance (a restart drops an update that was waiting for a run to end, so the start sweep finds it again):
1. For each instance, `resolver.resolve` at the head (§A0.2 with `root_version = None`); if `plan.plan_hash` equals the instance's stored `plan_hash`, nothing to do.
2. `resolver.build(&request)` → candidate `Bundle`; `checker.check_for_install` with `agent_instance_id = Some(id)`: `Failed` → keep the installed version and journal `agent_update_refused`; `NeedsItApproval` → `update_awaiting_choice`; `PendingUpdate` has no field for the parts, so their names are logged `agent.update_needs_it` at `info` with `agent_instance_id` and `parts`, and the person is asked.
3. `inspector.inspect_candidate(&InspectRequest)` with `folder_path = candidate.dir`, `bundle_dir = Some(candidate.dir)` and the installed instance's `install` facts (`installers.record(id)`) → candidate `PackageModel` (*amended January 2026 (user decision; Approved by the user January 2026)*: the candidate is inspected in its own bundle folder, whose `ordin.lock` names its plan, never in the installed folder, whose `ordin.lock` names the installed plan; §C5 inspects its candidate the same way; the install that follows is still into the instance's own folder); `changes = compare_may_do(&installed_may_do, &may_do(&candidate_model))`, where `installed_may_do` is the stored `may_do`. Empty → silent update: wait until `activity.running(id)` is false (subscribe to `activity.idle()`), `status = updating`, `installers.update(&InstallRequest { plan_hash: candidate.plan.plan_hash, .. })`, re-inspect (§A8), `ready`, `updated_between_runs_at = now`, notice `UpdatedBetweenRuns`. Not empty → `update_awaiting_choice`, store `PendingUpdate { to_commit, may_do_changes: changes }` and the candidate plan hash, notice `UpdateNeedsChoice`.
4. `accept_update` (`update_awaiting_choice`, or `refused` with a pending update per step 5; else `PKG_NO_UPDATE`) → between runs as step 3's silent path, then `parts = checker.executable_parts(id)` and `checker.decide_executable_parts(id, &parts)` for the new version; `decline_update` → `ready` (or stays `refused` for step 5's instance), the pending row deleted, prune (§A9).
5. **Fixed version for a withdrawn agent** (SA-CLOSE-02 b). On `RepositoryUpdated` for the repository of a `refused` instance with `stopped_by = withdrawal`: re-plan at the head (§A0.2, `root_version = None`); a `ResolveError` (the part is still withdrawn, or no replacement resolves) → nothing changes. Otherwise build, `check_for_install` with `Some(id)`: `Failed` or `NeedsItApproval` → nothing changes; `Clean` → store `PendingUpdate { to_commit, may_do_changes: compare_may_do(installed, candidate) }` and the candidate plan hash, notice `UpdateNeedsChoice` — the status stays `refused`. `accept_update` then installs the candidate (`installers.update`), re-inspects (§A8 without the membership insert), decides its executable parts, and sets `status = ready`, `stopped_reason = NULL`, `stopped_by = NULL` (2C `refused → ready`), notice `Resumed`, journal `agent_resumed`.

**D. Withdrawal (ADR-082, ADR-090 §6).** For each newly withdrawn entry, the instances whose lock file names the part (and version, when the entry names one):
1. A replacement is named: re-plan with `replacements = [Replacement { withdrawn_id, withdrawn_kind, replacement_id, replacement_version }]`; check; passes → treat as an update (§C3, A-16 rules); fails → step 2.
2. No replacement, or it fails: `status = refused`, `stopped_by = withdrawal`, `stopped_reason` = "[agent] stopped: [ability] was withdrawn by [repository]." (2C C-22); notice `Stopped`; journal `agent_stopped`. The instance's results stay where they are; its folder is kept until the person removes it.
3. `CatalogueNotice::RepositoryDropped`: instances from that repository keep running from their folders (R-72: clones and folders work offline); no update is offered from it again.

**E. Remove.** `remove` with `workspace_id`: drop that membership and `inspector.set_workspaces(id, remaining)`; when no membership remains, or with no `workspace_id`: `installers.uninstall(id)` (restores the folder as before, 02:455), `inspector.forget(id)`, `checker.forget_instance(id)`, `folders.remove(id)`, `status = removed`, prune (§A9), journal `agent_removed`, notice `Removed`. An error from `forget` or `forget_instance` is logged `agent.forget_failed` at `warn` and does not stop the removal. The confirmation is the screen's (11 §Confirmations, **Remove [agent]…**). Not found or already removed → `PKG_INSTANCE_UNKNOWN`.

**F. Before a session (SA-INST-01).** `ensure_ready(id)`: status must be `ready` or `updating` → else `PKG_INSTANCE_NOT_READY`; `installers.verify_and_repair(id, &scope)` — `scope` is §M's `source_scope` for an installed agent; a trial of an own draft has no merged repository, so its scope is `SourceScope { home: RepositoryRef::Bundled, profile: [], include_bundled: true }` and a trial that needs no repair starts a session — `Ok` with `repaired = true` → journal `agent_repaired`; `Err(InstallError::RepairFailed { .. })` or any other permanent `InstallError` → `PKG_FOLDER_UNUSABLE` with no action (the agent is shown as unavailable); a retryable `InstallError` → `PKG_INSTALL_FAILED`.

**G. Trial of the person's own draft (ADR-083 *Trying it*).** `add_trial`: `source = catalogue.draft_source(repository, worktree)`; plan and check as §A3–A4 with `scope = catalogue.source_scope(RepositoryRef::Repository(agent_repository_id))`, `root_id = input.agent`, `root_version = None`, `ResolveRequest.source = Some(SourceOverride(source))`, `allow_draft_root = true` and `InstallCheck.source` the same — the draft's needs must already be inside the trust policy (`NeedsItApproval` → `PKG_TRIAL_NEEDS_TRUST`); build, install into a new folder as §A7–A8; `is_trial_of_own_draft = true`, `agent_repository_id` and `commit` absent (the draft is not merged); membership only in `workspace_id`. A second trial of the same draft replaces the first (§E, then add).

**H. Read one instance (`get`).** Select the `agent_instances` row with its memberships, choices and pending update; unknown → `PKG_INSTANCE_UNKNOWN`. A `removed` instance is returned with its status (the agent page of a removed agent shows it as removed).

**I. Verify every folder (`verify_agent_folders`).**
1. Select instances with status `ready` or `updating`; `checked` = their count.
2. For each, one at a time: `repair = false` → the Installers' `verify(id)` (Installers.md): `Verified` → next; `Mismatch` → a failure with code `PKG_FOLDER_MISMATCH`, folder untouched. `repair = true` → as §F (`ensure_ready`): rebuilt → `repaired += 1`, journal `agent.repaired`; not rebuildable → a failure with code `PKG_FOLDER_UNUSABLE`.
3. An installer error on one instance is that instance's failure; the loop moves to the next instance. The call fails only on a datastore read error → `PKG_STORE_FAILED`.
4. `agent_name` in a failure is the instance's `display_name`.

**J. Ordin Host lookups (X-9).**
1. `match_workflow_agent(workspace_id, repository, id, version)`: `catalogue.repository_by_ref(repository)`; `None` → `Missing`. Select the non-removed instance serving `workspace_id` whose `agent_repository_id` is that repository and whose `agent_identifier` equals `id`; none → `Missing`; its `package_version` equals `version` → `Present`; otherwise `OtherVersion` with the installed version.
2. `match_by_name(workspace_id, name)`: non-removed instances serving `workspace_id` whose `display_name` equals `name` compared case-insensitively after trimming; none → `Missing`; one → `Present`; more than one → `PKG_AGENT_NAME_AMBIGUOUS`.
3. `agent_identity(agent_instance_id)`: unknown or removed → `PKG_INSTANCE_UNKNOWN`; a trial of an own draft (no repository) → `PKG_TRIAL_NOT_NAMEABLE`; else `(catalogue.repository_ref(agent_repository_id), agent_identifier, package_version, display_name)`.
4. `find_agents(workspace_id, need)`: `need` trimmed, 1–500 characters → else `PKG_NEED_INVALID`; `catalogue.search(LibraryQuery { text: Some(need), kinds: [], repositories: [], area: None, audience: None, publisher: None, include_not_for_new: false, cursor: None })`; take the first 10 entries; for each, `in_workspace` = the non-removed instance serving `workspace_id` with that repository and identifier. A `CatalogueError` → `PKG_LIBRARY_UNAVAILABLE` (retryable).
5. `check_proposal(agent_repository_id, agent)`: `catalogue.find_part(agent_repository_id, WorkspaceProfile, agent, None)`; `CAT_PART_UNKNOWN` or `CAT_REPOSITORY_UNKNOWN` → `PKG_AGENT_UNKNOWN`; `offered = false` or state `withdrawn` → `PKG_AGENT_NOT_OFFERED`; state `not_for_new_agents` → `PKG_DEPRECATED_AS_AGENT`; otherwise `Ok(())`.
6. `can_send_email(agent_instance_id)`: read the instance's stored `may_do` (written at §A8 and §C3 from the Package Inspector's summary); true when its `connections` contain `mail` (the Mail Service's server name, MailService.md); unknown instance, removed instance or unreadable value → false, logged `agent.may_do_unreadable` at `warn`.

**M. Source scope of an instance (`source_scope`, SA-CLOSE-03).**
1. Read the `agent_instances` row; unknown or `removed` → `PKG_INSTANCE_UNKNOWN`; `is_trial_of_own_draft = true` → `PKG_TRIAL_NO_SCOPE`.
2. `home` = `RepositoryRef::Repository(agent_repository_id)` when the row has a repository, else `RepositoryRef::Bundled`; return `catalogue.source_scope(home)`. A `CatalogueError` → `PKG_LIBRARY_UNAVAILABLE` with the error's `retryable` flag; a datastore error → `PKG_STORE_FAILED`.

**N. Open pack questions of an instance (`pending_choices`, SA-CLOSE-04).** Called by the Ordin Host before a delegated task starts (OrdinHost.md step 8.3 (a0)).
1. Read the `agent_instances` row; unknown or `removed` → `PKG_INSTANCE_UNKNOWN`; status not `ready` or `updating` → `PKG_INSTANCE_NOT_READY`.
2. Parse `pending_choices` as `Vec<PendingPackChoice>`; a value that does not parse → `PKG_STORE_FAILED` (permanent; logged `agent.pending_choices_unreadable` at `warn`). Drop each entry whose `rule_index` has an `agent_instance_choices` row for this instance (answered or changed since the column was written).
3. For each remaining entry, ordered by `rule_index`: `PendingChoice { agent_instance_id: instance, rule_index, at_least, class_label: class or "pack", choices }`, one `PendingChoiceOption` per identifier of `choices` in its stored (sorted) order, `label` per §A0.4 (`catalogue.find_part(...)`'s `part.name`, the identifier when the lookup fails). None remaining → empty list.
4. A datastore error → `PKG_STORE_FAILED` (retryable).

**K. Agents of a workspace (`agents_in_workspace`).** Called by the Knowledge Service (agent knowledge of the workspace's agents, KnowledgeService.md).
1. Select instances joined with `agent_instance_workspaces` where `workspace_id = id` and `status <> 'removed'`, ordered by `display_name`, then `id`.
2. Return one `WorkspaceAgent { agent_instance_id, display_name }` per row; a workspace with none → empty list (an unknown workspace id is not an error: this component does not own workspaces).
3. A datastore error → `PKG_STORE_FAILED` (retryable).

**L. Trust changes (`apply_trust_changes`).** Called by the program right after `Checker::reevaluate_trust` returns (Checker.md step 32; 04:52).
1. For each id in `changes.lost` whose status is `ready`, `updating` or `update_awaiting_choice`: in one transaction set `status = refused`, `stopped_by = trust`, `stopped_reason` = the en-GB text of `agent-stopped-trust-lost` with the display name, delete any pending update; notice `Stopped { reason }`; journal `agent_stopped`. Instances in another status, or unknown, are skipped and logged `agent.trust_change_skipped`.
2. A running session is not ended here: the program raises `workspace_changed` from `Stopped`, and the next `ensure_ready` fails with `PKG_INSTANCE_NOT_READY`.
3. Each id in `changes.gained` whose status is `refused` with `stopped_by = trust` (SA-CLOSE-02 a): `installers.verify(id)` — `Verified` → in one transaction set `status = ready`, `stopped_reason = NULL`, `stopped_by = NULL` (2C `refused → ready`); notice `Resumed`; journal `agent_resumed`; logged `agent.trust_gained` at `info`. `Mismatch` or an `InstallError` → the instance stays `refused` and is logged `agent.trust_gained_folder_unusable` at `warn` (the person removes and adds it again). An instance in any other status, or stopped by a withdrawal, is logged `agent.trust_gained` and not changed.
4. A datastore error → `PKG_STORE_FAILED` (retryable); instances already updated stay updated.

## Data Model

Module `package_catalogue`, journal database, migrations exported by `migrations()` as `MigrationStep` tuples (R3). Not in the agent profile, so the `postgres` slice is empty.

```sql
-- package_catalogue migration 1
CREATE TABLE agent_instances (
  id TEXT PRIMARY KEY,
  display_name TEXT NOT NULL CHECK (length(display_name) BETWEEN 1 AND 120),
  package_name TEXT NOT NULL, package_version TEXT NOT NULL,
  agent_repository_id TEXT, "commit" TEXT,
  agent_folder_path TEXT NOT NULL UNIQUE,
  lock_file_path TEXT NOT NULL,
  audit_result TEXT CHECK (audit_result IN ('passed','failed')),
  authority TEXT NOT NULL CHECK (authority IN ('document_only','system_changing','routing_only')),
  parsed_declaration_ref TEXT NOT NULL,
  is_trial_of_own_draft INTEGER NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('installing','ready','refused','updating','update_awaiting_choice','removed')),
  updated_between_runs_at TEXT,
  installed_at TEXT NOT NULL,
  agent_identifier TEXT NOT NULL,           -- chosen here: the WorkspaceProfile identifier
  agent_draft_id TEXT,                      -- chosen here: trials only
  stopped_reason TEXT,                      -- chosen here: withdrawal reason in plain words
  stopped_by TEXT CHECK (stopped_by IS NULL OR stopped_by IN ('withdrawal','trust')),   -- SA-CLOSE-02
  may_do TEXT,                              -- reconciliation: JSON of the installed MayDo; read by can_send_email and §C3
  plan_hash TEXT,                           -- reconciliation: sha256:<hex> of the installed bundle (§A9, §C1)
  pending_choices TEXT NOT NULL DEFAULT '[]',   -- SA-CLOSE-04: JSON Vec<PendingPackChoice> of the installed plan
  harness TEXT NOT NULL CHECK (harness IN ('claude_code','copilot_cli')),   -- reconciliation: 2C HarnessKind
  workspace_languages TEXT NOT NULL DEFAULT '[]',   -- JSON Vec<String>: the languages the instance was added with; every re-plan (§B, §C, §D, §F) reads it
  interface_locale TEXT NOT NULL DEFAULT 'en-GB',   -- BCP 47: the locale the instance was added with; every re-plan reads it
  CHECK ((agent_repository_id IS NULL) = ("commit" IS NULL)),
  CHECK (status <> 'refused' OR audit_result = 'failed' OR stopped_reason IS NOT NULL),  -- 2C C-22
  CHECK ((stopped_by IS NULL) = (stopped_reason IS NULL))
);

CREATE TABLE agent_instance_workspaces (    -- chosen here: which workspaces an instance serves
  agent_instance_id TEXT NOT NULL REFERENCES agent_instances(id) ON DELETE CASCADE,
  workspace_id TEXT NOT NULL,
  added_at TEXT NOT NULL,
  PRIMARY KEY (agent_instance_id, workspace_id)
);
CREATE INDEX ix_aiw_workspace ON agent_instance_workspaces(workspace_id);

CREATE TABLE agent_instance_choices (       -- chosen here: pack choices and answers (decision 64)
  agent_instance_id TEXT NOT NULL REFERENCES agent_instances(id) ON DELETE CASCADE,
  rule_index INTEGER NOT NULL CHECK (rule_index >= 0),   -- reconciliation: Resolver PackAnswer.rule_index
  packs TEXT NOT NULL,                      -- JSON Vec<String>
  source TEXT NOT NULL CHECK (source IN ('person_change','agent_asked')),
  chosen_at TEXT NOT NULL,
  PRIMARY KEY (agent_instance_id, rule_index)
);

CREATE TABLE agent_pending_updates (        -- chosen here
  agent_instance_id TEXT PRIMARY KEY REFERENCES agent_instances(id) ON DELETE CASCADE,
  to_commit TEXT NOT NULL, may_do_changes TEXT NOT NULL,   -- JSON Vec<MayDoChange>
  candidate_plan_hash TEXT NOT NULL,        -- reconciliation: the candidate bundle under the Resolver's bundle_root
  found_at TEXT NOT NULL
);
```

Rollback: forward-only; no destructive change. `pending_choices` is part of migration 1 (nothing is installed before the first release, so no later `ALTER` is needed).

## Error Table

| Condition | Status | Code | Response Body |
|---|---|---|---|
| Agent part unknown | `Err(permanent)` | `PKG_AGENT_UNKNOWN` | `{"error":"That agent is no longer in the library.","code":"PKG_AGENT_UNKNOWN","action":null}` |
| Part is not an agent | `Err(permanent)` | `PKG_NOT_AN_AGENT` | in-process / screens defect |
| Agent not offered (failed checks, withdrawn) | `Err(permanent)` | `PKG_AGENT_NOT_OFFERED` | `{"error":"This agent can't be added.","code":"PKG_AGENT_NOT_OFFERED"}` |
| Deprecated part added as an agent | `Err(permanent)` | `PKG_DEPRECATED_AS_AGENT` | `{"error":"This agent is no longer offered for new work.","code":"PKG_DEPRECATED_AS_AGENT","action":null}` |
| Already added to this workspace | `Err(permanent)` | `PKG_ALREADY_ADDED` | `{"error":"This agent is already in this workspace.","code":"PKG_ALREADY_ADDED","action":null}` |
| Checks fail | outcome `Unsafe` | `PKG_UNSAFE` | message `agent-add-unsafe`, no action |
| Outside the trust policy | outcome `NeedsItApproval` | `PKG_NEEDS_IT_APPROVAL` | message `agent-add-needs-it`, no action |
| Workspace cannot settle a required pack | outcome `PackMissing` | `PKG_PACK_MISSING` | message `agent-unavailable-pack-missing` |
| Checker unavailable | `Err(retryable)` | `PKG_CHECK_UNAVAILABLE` | `{"error":"The agent couldn't be checked right now.","code":"PKG_CHECK_UNAVAILABLE","action":"try_again"}` |
| Build, install or inspection failed twice | `Err(retryable)` | `PKG_INSTALL_FAILED` | `{"error":"The agent couldn't be added. Try again.","code":"PKG_INSTALL_FAILED","action":"try_again"}` |
| Choice outside what the agent allows | `Err(permanent)` | `PKG_CHOICE_NOT_ALLOWED` | in-process / screens |
| No update waiting | `Err(permanent)` | `PKG_NO_UPDATE` | `{"error":"There's no update waiting for this agent.","code":"PKG_NO_UPDATE","action":null}` |
| Instance unknown or removed | `Err(permanent)` | `PKG_INSTANCE_UNKNOWN` | `{"error":"That agent is no longer on this computer.","code":"PKG_INSTANCE_UNKNOWN","action":null}` |
| Instance not ready for a session, or `pending_choices` asked for an instance not `ready`/`updating` | `Err(permanent)` | `PKG_INSTANCE_NOT_READY` | in-process |
| Folder cannot be verified or rebuilt | `Err(permanent)` | `PKG_FOLDER_UNUSABLE` | `{"error":"This agent can't be used right now.","code":"PKG_FOLDER_UNUSABLE"}` |
| Trial needs IT approval | `Err(permanent)` | `PKG_TRIAL_NEEDS_TRUST` | in-process (draft screen shows the check) |
| Folder differs from its lock file (`verify_agent_folders` without repair) | failure line in `AgentFolderReport` | `PKG_FOLDER_MISMATCH` | Setup Assistant shows it |
| Two instances in the workspace share the name a format 1–2 workflow cites | `Err(permanent)` | `PKG_AGENT_NAME_AMBIGUOUS` | in-process (Ordin Host reports a workflow check problem) |
| Identity asked for a trial of an own draft | `Err(permanent)` | `PKG_TRIAL_NOT_NAMEABLE` | in-process |
| `source_scope` asked for a trial of an own draft | `Err(permanent)` | `PKG_TRIAL_NO_SCOPE` | `{"error":"Check your draft from the draft page.","code":"PKG_TRIAL_NO_SCOPE","action":null}` |
| Trust regained but the folder no longer matches its lock file | instance stays `refused`, logged `agent.trust_gained_folder_unusable` | — | none |
| `find_agents` need empty or over 500 characters | `Err(permanent)` | `PKG_NEED_INVALID` | in-process |
| Catalogue Service search failed | `Err(retryable)` | `PKG_LIBRARY_UNAVAILABLE` | in-process (Ordin Host answers "That did not work; try again.") |
| `apply_trust_changes` names an instance that is not running or unknown | skipped, logged `agent.trust_change_skipped` | — | none |
| Install record unreadable after install (`installers.record`) | `Err(retryable)` per §A10 | `PKG_INSTALL_FAILED` | as above |
| Stored `pending_choices` value unreadable (§N.2) | `Err(permanent)` | `PKG_STORE_FAILED` | in-process (the Ordin Host reports the code; no task starts) |
| Datastore failure | `Err(retryable)` | `PKG_STORE_FAILED` | `{"error":"Something went wrong saving the agent.","code":"PKG_STORE_FAILED","action":"try_again"}` |

## Acceptance Criteria (Gherkin)

```gherkin
Feature: Package Catalogue

  Scenario: Happy path — add a clean, trusted agent
    Given an offered agent whose parts pass and whose tool bindings are inside the trust policy
    When the person presses Add it in a workspace that links Go code
    Then an instance moves from installing to ready
    And its uses list Go picked from the workspace
    And the journal records the install with its lock file and check results

  Scenario: Agent needs IT approval
    Given an agent whose hook is outside the trust policy
    When the person presses Add it
    Then the outcome is needs_it_approval and no instance or folder is created

  Scenario: Agent fails its checks
    Given an agent with a part that fails the Checker
    When the person presses Add it
    Then the outcome is unsafe and nothing is created

  Scenario: Required pack the workspace cannot settle
    Given an agent whose testing pack rule has no maker's fixed pack and is not left to ask
    And the workspace links no code
    When the person previews adding it
    Then availability is pack_missing naming the kind of pack

  Scenario: Interrupted install retried once
    Given the Installer fails on the first attempt and succeeds on the second
    When the person adds the agent
    Then the first folder is removed and the agent ends ready

  Scenario: Silent update between runs
    Given a ready instance and a new commit whose candidate has the same tools, connections and reads
    And the instance is running a task
    When the repository update arrives
    Then nothing changes until the run ends
    And then the instance is updated and updated_between_runs_at is set

  Scenario: Update that changes what the agent may do
    Given a candidate that adds a connection
    When the repository update arrives
    Then the instance is update_awaiting_choice and UpdateNeedsChoice is sent

  Scenario: Withdrawn part with no replacement
    Given a ready instance whose lock file names a part that is now withdrawn without replacement
    When the withdrawal is read
    Then the instance is refused with a stopped reason and Stopped is sent

  Scenario: The agent asks which pack to use
    Given an instance with a testing-pack rule left for the agent to ask
    When the person answers with "Test pyramid"
    Then the choice is stored with source agent_asked
    And the bundle is rebuilt and the folder updated before the agent goes on

  Scenario: Verify agent folders without repair
    Given two ready instances, one whose folder matches its lock file and one with a changed file
    When verify_agent_folders is called with repair false
    Then checked is 2, repaired is 0 and one failure carries code PKG_FOLDER_MISMATCH
    And no folder is changed

  Scenario: Verify agent folders with repair
    Given a ready instance whose folder has a missing file
    When verify_agent_folders is called with repair true
    Then the folder is rebuilt from the lock file and repaired is 1

  Scenario: Workflow agent at another version
    Given the workspace serves agent "urn:ordin:acme:agents:analyst" version "1.2.0" from the repository with profile key "acme-agents"
    When match_workflow_agent is called with that key, identifier and version "1.3.0"
    Then the result is OtherVersion with installed_version "1.2.0"

  Scenario: Find agents for a need
    Given the library offers an agent "Rate comparison" and the workspace has none
    When find_agents is called with need "compare supplier day rates"
    Then the result lists "Rate comparison" first with in_workspace empty

  Scenario: Proposal of a withdrawn agent
    Given repository R's agent "planner" is withdrawn
    When check_proposal is called for R and "planner"
    Then the call fails with code PKG_AGENT_NOT_OFFERED

  Scenario: Agent that may send email
    Given an installed instance whose stored summary lists the connection "mail"
    When can_send_email is called for it
    Then the answer is true

  Scenario: Remove after confirmation
    Given a ready instance in one workspace
    When the person confirms Remove
    Then the Installers uninstall it, the Package Inspector forgets it, the Checker forgets its decisions, the folder is deleted and the status is removed
    And the Resolver prunes bundles no longer named by any instance

  Scenario: Agents of a workspace for the Knowledge Service
    Given workspace W serves "Release planner" and "Analyst", and a removed instance "Old helper"
    When agents_in_workspace is called for W
    Then the result lists "Analyst" then "Release planner" and not "Old helper"

  Scenario: Trust lost when the company's profile changes
    Given a ready instance whose MCP server is no longer trusted by the new profile
    When apply_trust_changes is called with that instance in lost
    Then the instance is refused with a stopped reason and Stopped is sent
    And the next ensure_ready for it fails with PKG_INSTANCE_NOT_READY

  Scenario: Add stores the complete executable-part decisions
    Given an offered agent whose plan names the MCP servers "files" and "jira-reader", both trusted
    When the person presses Add it
    Then the install check runs with the new instance's id
    And decide_executable_parts receives both servers from checker.executable_parts

  Scenario: Trust regained after IT approves
    Given an instance refused because its MCP server "files" lost trust, whose folder still matches its lock file
    When apply_trust_changes is called with that instance in gained
    Then the instance is ready, its stopped reason is cleared and Resumed is sent

  Scenario: A fixed version brings a withdrawn agent back
    Given an instance refused because a part it used was withdrawn without replacement
    And a new commit of its repository whose agent no longer uses that part and passes its checks
    When the repository update arrives
    Then the instance stays refused with an update waiting and UpdateNeedsChoice is sent
    When the person accepts the update
    Then the instance is ready and Resumed is sent

  Scenario: Source scope of a trial
    Given an instance that is a trial of the person's own draft
    When source_scope is called for it
    Then the call fails with code PKG_TRIAL_NO_SCOPE

  Scenario: A trial starts a session without a source scope
    Given an instance that is a trial of the person's own draft and whose folder matches its lock file
    When ensure_ready is called for it
    Then the folder is verified in the bundled-only scope and the call succeeds

  Scenario: A restart finds an update that was waiting for a run to end
    Given a ready instance whose repository has a newer commit that changes nothing the agent may do or read
    And the application restarted while the agent was running
    When run starts
    Then the candidate update is considered again without a RepositoryUpdated notice

  Scenario: Open pack question of an installed agent
    Given a ready instance whose plan left rule 0 "testing" open with candidates "pytest" and "unittest"
    When pending_choices is called for it
    Then the result is one PendingChoice with rule_index 0, at_least 1, class_label "testing" and both candidates with their names
    When record_answer is called with rule_index 0 and packs ["pytest"]
    Then the choice is stored with source agent_asked
    And pending_choices for it returns an empty list

  Scenario: Pack change while the agent is working
    Given a ready instance with a running session
    When the person changes its testing pack
    Then the bundle is rebuilt and installed with update_in_session
    And the installed instance ends ready with the new choice stored
```

## Performance, Security, Observability

- **Performance targets:** `preview_add` ≤ 1 s p95 for a 200-part closure (*chosen here*; plan and check only); `add` ≤ 10 s p95 excluding first-time network (*chosen here*); `list` ≤ 150 ms p95 (A-03); `ensure_ready` ≤ 500 ms p95 when the folder matches (one digest pass over ≤ 200 parts, SA-INST-01).
- **Security:** an agent is installed only after the Checker's verdict and inside the trust policy; adding a repository never widens what may run (ADR-086); executable parts are never put to the business user (02:426); folders are created by the Agent Folder Manager under the application data root; no part file is executed by this component; trials are limited to needs the trust policy already covers (ADR-083). Service API inputs are typed with unknown fields refused.
- **Observability (D, P; logs only):** `component = "package_catalogue"`; `agent.add` {agent_instance_id, agent_identifier, outcome, duration_ms}; `agent.add_refused` {agent_identifier, verdict}; `agent.update` {agent_instance_id, kind: silent|needs_choice|refused, to_commit}; `agent.stopped` {agent_instance_id, entry_id}; `agent.removed` {agent_instance_id}; `agent.repaired` {agent_instance_id}; `agent.trust_gained` {agent_instance_id, resumed}; `agent.trust_gained_folder_unusable` {agent_instance_id}; `agent.pending_choices_unreadable` {agent_instance_id} (§N.2). Never logged: part text, check finding text beyond codes, folder contents.

## Gaps

None.

## Amendment January 2026 — Bundled agents

> **Status:** Approved by the user 2026-01-10 ("proceed with recommendations"). Ordin's own identifier stays open as OrdinDesktop.md OQ-REC-6. Counterpart: `components/OrdinDesktop.md`, amendment January 2026 — Bundled agents and the inputs of a local session (DSK-REC-23 to DSK-REC-25; OQ-REC-5).

Ordin's own agent and the agent maker are bundled with the application at a pinned version and always present; the person does not install, update or remove them (HLD ADR-027, ADR-083). The Ordin Host needs both instance ids at construction (`OrdinHostConfig.ordin_agent_instance_id`, `agent_maker_instance_id`), before the Catalogue Service has indexed the bundled catalogue. This component therefore owns the two instances at fixed ids and adds each from the bundled catalogue the first time it is asked for it. Every section above stays in force except where this amendment states otherwise.

- **PKG-REC-1 The bundled agents (*chosen here*).**

```rust
/// One of the agents bundled with the application (ADR-027, ADR-083).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BundledAgent { Ordin, AgentMaker }

impl BundledAgent {
    /// The instance id, fixed for every installation, in the shape of `BUNDLED_REPOSITORY_ID`:
    /// Ordin `01900000-0000-7000-8000-000000000101`, agent maker `01900000-0000-7000-8000-000000000102`.
    pub const fn instance_id(self) -> AgentInstanceId;
    /// The WorkspaceProfile identifier in the bundled catalogue (`BUNDLED_REPOSITORY_ID`).
    /// AgentMaker: `Some("urn:ordin:default:workspaces:agent-builder")` (the agent builder, PKG-AB-1). Ordin:
    /// `Some("urn:ordin:default:workspaces:coordinator")` (supplied by the user 2026-01-10, OQ-REC-6).
    pub const fn identifier(self) -> Option<&'static str>;
    /// `ordin` or `agent_maker`, for logs.
    pub const fn log_name(self) -> &'static str;
}
```

  An instance is *bundled* when its id is one of the two `instance_id()` values; no column marks it, so no migration is needed. The agent maker's identifier is read from ADR-083's path `models/@default/workspaces/advisor` under the identifier grammar of AgentModel.md, and matches the glossary example of a WorkspaceProfile; OQ-REC-6 asks the maintainer to confirm it against the bundled catalogue that ships.

- **PKG-REC-2 `bundled_instance`.**

```rust
impl PackageCatalogue {
    /// The installed instance of a bundled agent, added from the bundled catalogue on the first call.
    /// Called by the program at start (OrdinDesktop.md DSK-REC-24).
    pub async fn bundled_instance(&self, agent: BundledAgent, interface_locale: &str) -> Result<InstalledAgent, PackageError>;
}
```

  1. Calls are serialised by one in-process `tokio::sync::Mutex` held for the whole call, so one instance is never installed twice at once.
  2. Read the `agent_instances` row with id `agent.instance_id()`:
     - `ready`, `updating` or `update_awaiting_choice` → return it as `get` (§H) returns it. Nothing is written. This is the path of every start after the first.
     - `refused` with `stopped_by` set (a withdrawal or lost trust) → `PKG_BUNDLED_AGENT_REFUSED` with `detail` = `stopped_reason`. Nothing is written; the instance comes back through SA-CLOSE-02 as any instance does.
     - `refused` with `stopped_by` NULL (an install that failed twice, §A10), `installing` (an install a quit or crash interrupted), or `removed` → `installers.uninstall(id)` and `folders.remove(id)`, each error logged `agent.bundled_cleanup_failed` at `warn` with `agent_instance_id` and `code` and otherwise ignored; delete the row (its choices, memberships and pending update go with it, `ON DELETE CASCADE`); go on to step 3.
     - No row → step 3.
  3. `agent.identifier()` is `None` → `PKG_BUNDLED_AGENT_MISSING`. Otherwise `catalogue.find_part(BUNDLED_REPOSITORY_ID, PartKind::WorkspaceProfile, identifier, None)`: `CAT_PART_UNKNOWN` or `CAT_REPOSITORY_UNKNOWN` → `PKG_BUNDLED_AGENT_MISSING` (logged `agent.bundled_missing` at `error` with `agent` and `identifier`); another `CatalogueError` → `PKG_LIBRARY_UNAVAILABLE` with its `retryable` flag; a view whose `state_label` is not `Current` → `PKG_BUNDLED_AGENT_MISSING`.
  4. Plan, check and install as §A3 to §A10, with: `scope = catalogue.source_scope(RepositoryRef::Bundled)`; `root_id` = the identifier; `root_version = Some(view.part.version)`; `workspace_languages = []`; `interface_language` = the `interface_locale` argument (stored in the row's `interface_locale` column like any instance, so later re-plans read it); no choices; the instance id is `agent.instance_id()` (not a freshly minted UUIDv7), passed as `InstallCheck.agent_instance_id = Some(id)` (SA-CLOSE-01); `agent_repository_id = BUNDLED_REPOSITORY_ID`; `commit` = the commit value of the bundled row, `ordin-<version>` (CatalogueService.md §A step 1); `display_name` = `view.part.name`.
  5. Outcomes of §A3–§A4: `Unsafe`, `NeedsItApproval { parts }` or `PackMissing` → `PKG_BUNDLED_AGENT_REFUSED`, journal `agent_add_refused` as §A4, `detail` naming the outcome (and the parts for `NeedsItApproval`); nothing is created. `PKG_CHECK_UNAVAILABLE` and `PKG_INSTALL_FAILED` stay as §A states (retryable).
  6. §A8 differs only in: no workspace membership row; `inspector.set_workspaces(id, vec![])`; journal `agent_added` with `workspace_id: None`; no `AgentNotice::Added` (it names a workspace). Return the instance as `get` returns it.

- **PKG-REC-3 What changes for a bundled instance elsewhere in this component.**
  1. **Membership.** It serves no workspace. `agents_in_workspace`, `match_by_name`, `match_workflow_agent` and `find_agents.in_workspace` read memberships and so never return it; the Package Inspector's directory for Ordin does not list it.
  2. **`list`** (the `agents.list` command and the in-process call) leaves out both bundled ids, so the agent library and Home and Search never offer it. `get` returns it.
  3. **`remove` and `change_choice`** on a bundled id → `PKG_BUNDLED_AGENT_FIXED` (the person does not remove or change it, ADR-027). `record_answer` is unchanged: the agent may still ask which pack to use.
  4. **Updates (§C).** A new application version, or a build of the same version whose bundled agents differ, re-indexes the bundled catalogue (CatalogueService.md §A step 1 and CAT-BND-1; amended January 2026 (user decision; Approved by the user January 2026)), and §C's start sweep re-plans the bundled instances. A candidate that changes what the agent may do or read takes §C3's silent path (wait until it is not running, update, re-inspect) instead of `update_awaiting_choice`, because the person accepted the new version when they updated the application and is never asked to update a bundled agent. `Failed` or `NeedsItApproval` keep the installed version and journal `agent_update_refused`, as `Failed` does in §C2. The notice `UpdatedBetweenRuns` is sent; it names no workspace, so the program raises no `workspace_changed` for it.
  5. **Source scope (§M step 2).** A row whose `agent_repository_id` is `BUNDLED_REPOSITORY_ID` has `home = RepositoryRef::Bundled`, as §A0.1 already states for a bundled agent.
  6. **Withdrawal (§D), `ensure_ready` (§F), `verify_agent_folders` (§I) and trust changes (§L)** apply unchanged: a bundled agent passes the same checks as any agent and gets no exemption from the company's trust policy.

- **PKG-REC-4 Callers.**

| Method | Called by |
|---|---|
| `bundled_instance` | the desktop program at start (OrdinDesktop.md DSK-REC-24) |
| `BundledAgent::instance_id` | the desktop program, filling `OrdinHostConfig` (OrdinDesktop.md DSK-REC-23); `RefResolver::content` (DSK-REC-25) |

### Error Table (rows added)

| Condition | Status | Code | Response Body |
|---|---|---|---|
| The bundled agent's identifier is not supplied, or the bundled catalogue holds no current, offered WorkspaceProfile with it (PKG-REC-2 step 3) | `Err(permanent)` | `PKG_BUNDLED_AGENT_MISSING` | in-process (the program logs it; Ordin's conversation shows its pause with `OH_DEPENDENCY_FAILED`) |
| The bundled agent fails its checks, needs IT approval, cannot settle a required pack, or was stopped (PKG-REC-2 steps 2 and 5) | `Err(permanent)` | `PKG_BUNDLED_AGENT_REFUSED` | in-process, as above; no action |
| `remove` or `change_choice` names a bundled instance (PKG-REC-3) | `Err(permanent)` | `PKG_BUNDLED_AGENT_FIXED` | `{"error":"This agent comes with ordin and can't be changed or removed.","code":"PKG_BUNDLED_AGENT_FIXED","action":null}` |
| Cleaning a failed or interrupted bundled install fails (PKG-REC-2 step 2) | logged `agent.bundled_cleanup_failed`, the call continues | — | none |

### Acceptance Criteria (Gherkin) — added scenarios

```gherkin
  Scenario: Happy path — the agent maker is added on first use (PKG-REC-2)
    Given no instance with id BundledAgent::AgentMaker.instance_id()
    And the bundled catalogue holds the offered WorkspaceProfile "urn:ordin:default:workspaces:agent-builder"
    When bundled_instance is called for AgentMaker with locale "en-GB"
    Then an instance with that fixed id is ready, from the bundled catalogue, with no workspace
    And the journal records agent_added with no workspace

  Scenario: Edge case — a second call writes nothing (PKG-REC-2)
    Given the agent maker's bundled instance is ready
    When bundled_instance is called for AgentMaker again
    Then the stored instance is returned and no install, check or journal entry is made

  Scenario: Error path — Ordin's identifier is not supplied (PKG-REC-1, PKG-REC-2)
    Given BundledAgent::Ordin.identifier() is None
    When bundled_instance is called for Ordin
    Then the call fails with PKG_BUNDLED_AGENT_MISSING and nothing is created

  Scenario: Edge case — an interrupted install is cleaned and repeated (PKG-REC-2)
    Given the agent maker's row is installing because the application quit during its install
    When bundled_instance is called for AgentMaker
    Then the folder is removed, the row is deleted and the agent is installed again under the same id

  Scenario: Error path — a bundled agent cannot be removed (PKG-REC-3)
    When remove is called for BundledAgent::Ordin.instance_id()
    Then the call fails with PKG_BUNDLED_AGENT_FIXED

  Scenario: Edge case — bundled agents are not in the agent list (PKG-REC-3)
    Given both bundled instances are ready and one agent was added to workspace W
    When list is called with no workspace
    Then only the added agent is returned

  Scenario: Happy path — a new application version updates a bundled agent without asking (PKG-REC-3)
    Given the agent maker's installed version and a new bundled version that adds a connection
    When the start sweep re-plans it and it is not running
    Then it is updated, no update waits for the person and updated_between_runs_at is set
```

### Gaps

None. The one open item, Ordin's identifier, is OrdinDesktop.md OQ-REC-6.

## Amendment 2026-01-31 — Ordin's own agents are never offered

> **Status:** Approved 2026-01-31 (user decision: "proceed with recommendations": hide Ordin from the agent library). Source: the walk through the built program on Windows, where the agent library listed Ordin, the coordinator, as an agent to add. Every section above stays in force.

- **PKG-OWN-1 Ordin's own agents.** A part is one of ordin's own agents when it is in the bundled catalogue (`BUNDLED_REPOSITORY_ID`) and its identifier is `BundledAgent::Ordin.identifier()` or `BundledAgent::AgentMaker.identifier()` (`is_own_agent`). §A1 refuses such a part with `PKG_AGENT_NOT_OFFERED` for `preview_add` and `add`, after the offered check; `find_agents` leaves such entries out before taking its ten. The same identifiers in any other repository are ordinary agents.

```gherkin
  Scenario: Edge case — Ordin is not offered as an agent to add (PKG-OWN-1)
    Given the bundled catalogue holds Ordin and the document agent
    When find_agents is called for "documents"
    Then the document agent is found and Ordin is not
    And preview_add for Ordin's part answers PKG_AGENT_NOT_OFFERED
```

### Gaps

None.

## Amendment January 2026 — The document agent comes installed

> **Status:** Approved by the user, January 2026 ("approve"; decisions of January 2026: "yes, plan both"; the document agent installed for everyone and removable from a workspace, as recommended). Source: the person's own use of the first release — "Tell me more about <PDF>" could not be answered because only Ordin was installed; the document agent, the one agent that reads documents, waited in the library.
>
> Evidence read: §A (`add`, `PKG_ALREADY_ADDED` for a second instance in a workspace), §E (`remove` drops a membership), PKG-REC-1 to PKG-REC-3 (bundled instances serve no workspace, so they cannot be given work; the document agent is therefore an ordinary instance, not a bundled one), PKG-REC-2 step 3 (`catalogue.find_part(BUNDLED_REPOSITORY_ID, PartKind::WorkspaceProfile, identifier, None)` → `PartView { part, state_label, … }`); `crates/ordin-package-catalogue/src/types.rs` (`AddOutcome::{Ready, Unsafe, NeedsItApproval, PackMissing}`); `crates/ordin-types/src/domain/agents.rs` (`Part.id: PartId`).

- **PKG-DOC-1 The starter agents.** A fixed list in this crate, `STARTER_AGENTS: &[&str] = &["urn:ordin:default:workspaces:document-agent"]`, of WorkspaceProfile identifiers in the bundled catalogue. A starter agent is an ordinary instance: listed, given work, updated and removed like any agent the person adds.
- **PKG-DOC-2 `add_starter_agents`.**

```rust
impl PackageCatalogue {
    /// Adds each starter agent to the workspace once. Called by the program at start for every active
    /// workspace, and after a workspace is created (OrdinDesktop.md DSK-DOC-1).
    pub async fn add_starter_agents(&self, workspace_id: WorkspaceId, workspace_languages: Vec<String>, interface_locale: &str) -> Result<Vec<AgentInstanceId>, PackageError>;
}
```

  For each identifier of `STARTER_AGENTS`, in order:
  1. A row in `starter_agent_offers` for (`workspace_id`, identifier) → skip it: the agent was offered once, and a person who removed it keeps it removed.
  2. `catalogue.find_part(BUNDLED_REPOSITORY_ID, PartKind::WorkspaceProfile, identifier, None)`: `CAT_PART_UNKNOWN` or `CAT_REPOSITORY_UNKNOWN`, or a view whose `state_label` is not `Current` → log `agent.starter_missing` at `warn` with `identifier`, write no row, go on. Another `CatalogueError` → return `PKG_LIBRARY_UNAVAILABLE` with its `retryable` flag (nothing written for this or later identifiers).
  3. `add(AddAgentInput { workspace_id, agent: view.part.id, workspace_languages, interface_locale, choices: vec![] })` (§A):
     - `Ok(AddOutcome::Ready { agent })` → push `agent.instance.id`; write the row.
     - `Err` with `PKG_ALREADY_ADDED` → write the row (the person added it first).
     - `Ok(Unsafe | NeedsItApproval | PackMissing)` → log `agent.starter_not_added` at `warn` with `identifier` and the outcome; write the row (the outcome does not change without a new version; the person can still add it from the library).
     - Another `Err` with `retryable = true` → return it (no row: tried again at the next call). With `retryable = false` → log `agent.starter_not_added` at `warn` with the code; write the row.
  4. Return the instances added.

  Table (migration added in this change; additive):

```sql
CREATE TABLE starter_agent_offers (   -- PKG-DOC-2: each starter agent is offered to a workspace once
  workspace_id     TEXT NOT NULL,     -- UUID text, as workspace ids elsewhere in this database
  agent_identifier TEXT NOT NULL,     -- a STARTER_AGENTS identifier
  offered_at       TEXT NOT NULL,     -- RFC 3339 ms UTC
  PRIMARY KEY (workspace_id, agent_identifier)
);
```

  No backfill: a workspace from an earlier version has no row and is offered the agent on the first start of this version, unless it already holds one (`PKG_ALREADY_ADDED`). Rolling back leaves an unused table.

- **PKG-DOC-3 Removal is respected.** §E is unchanged; because the offer row stays, a removed starter agent is not added again to that workspace. A workspace's deletion leaves its rows; they are never read again.

Error table rows added:

| Condition | Result | Code | Shown |
|---|---|---|---|
| A starter agent is not in the bundled catalogue (PKG-DOC-2.2) | skipped, logged `agent.starter_missing` | — | nothing |
| A starter agent's add is refused (PKG-DOC-2.3) | skipped, logged `agent.starter_not_added` | the outcome or code | nothing; the library still offers it |

```gherkin
  Scenario: Happy path — a new workspace gets the document agent (PKG-DOC-2)
    Given the bundled catalogue holds the document agent
    When add_starter_agents runs for a new workspace W
    Then the document agent is installed and serves W
    And a second call for W adds nothing

  Scenario: Edge case — a removed starter agent stays removed (PKG-DOC-3)
    Given the document agent was added to W by add_starter_agents
    When the person removes it from W
    And add_starter_agents runs for W again
    Then W has no document agent

  Scenario: Edge case — the person added it first (PKG-DOC-2)
    Given the person added the document agent to W from the library
    When add_starter_agents runs for W
    Then W keeps one document agent and the offer is recorded

  Scenario: Error path — a starter agent missing from the bundled catalogue (PKG-DOC-2)
    Given the bundled catalogue has no document agent
    When add_starter_agents runs for W
    Then nothing is added, agent.starter_missing is logged and the call returns Ok
```

### Gaps

None.

---

## Amendment January 2026 — An installed agent's task forms (ADR-119)

> **Status:** Approved by the user January 2026. Source: HLD 09 ADR-119 items 2 and 3 (the tree lists each agent's tasks by title; a task without inputs keeps one long-text field labelled from `argument-hint`); HLD 11 §11.1 (a task's name without its leading "/" and turned into words). Counterparts: PackageInspector.md PKI-TF-1 (`TaskEntry.title`, `inputs`, `form_unreadable`), ServiceApi.md SVC-TF-1 (the restated type), ScreensModule.md SM-AT-2 and SM-TF-1. Every section above stays in force.
>
> Evidence read: `InstalledAgent { instance, workspaces, tasks: Vec<String>, uses, update }`; `crates/ordin-package-catalogue/src/views.rs` (`tasks` = each `model.tasks[].name`; an unreadable model is logged `agent.tasks_unreadable` and leaves `tasks` empty); PackageInspector.md `PackageModel.tasks: Vec<TaskEntry>`.

- **PKG-TF-1 `InstalledAgent.task_forms`.** `InstalledAgent` gains `task_forms: Vec<TaskForm>`, one per entry of `PackageModel.tasks`, in the same order, built where `tasks` is built and left empty in the same case. `tasks` is unchanged.

```rust
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct TaskForm {
    /// The Command part's identifier (`TaskEntry.command_id`); names the task to `runs.start_task`.
    pub command_id: String,
    /// `TaskEntry.title`, else `TaskEntry.name` without a leading "/", each "-" and "_" turned into a
    /// space and the first letter capitalised ("/sync-check" → "Sync check"). 1–60 characters, cut on a
    /// character boundary.
    pub title: String,
    /// `TaskEntry.description` (the first sentence of the command's description).
    pub description: String,
    /// `TaskEntry.inputs`. None: the form is one long-text field (ADR-119 item 2).
    pub inputs: Option<Vec<ordin_agent_model::TaskInput>>,
    /// For a task without inputs: `TaskEntry.argument_hint` with "<" and ">" removed and trimmed, when
    /// that leaves 1–60 characters; else None (the screen then uses its own label, SM-TF-3).
    pub argument_label: Option<String>,
    /// False when `TaskEntry.form_unreadable`: the task is listed and its form says it cannot start.
    pub startable: bool,
}
```

### Error Table (rows added)

None: a model that cannot be read leaves `task_forms` empty, as it leaves `tasks` empty today (`agent.tasks_unreadable`).

### Acceptance Criteria (Gherkin) — added scenarios

```gherkin
Feature: Package Catalogue — task forms (ADR-119)

  Scenario: Happy path — titles from the commands
    Given the document agent installed in workspace W from the bundled catalogue
    When agents.list is called for W
    Then its task_forms are titled "Summarise a document", "Compare documents", "Draft a document" and "Rewrite so it reads as a person wrote it", each startable

  Scenario: Edge — a task without title or inputs
    Given an installed agent whose Command "/compare-quotes" has argument-hint "<suppliers and quarter>" and no title or inputs
    When agents.list is called
    Then its task form is titled "Compare quotes" with inputs None and argument_label "suppliers and quarter"

  Scenario: Error — a task whose inputs do not read
    Given an installed agent whose task carries form_unreadable true
    When agents.list is called
    Then that task form is listed with startable false
```

### Gaps

None.


## Amendment 2026-02-05 — Installed agents follow the harness in use (PKG-HAR-1 to PKG-HAR-4)

> **Status:** Approved by the user, 2026-02-05 ("approve as written"). Source: the 0.2.1-test.5 smoke test on a Mac with a Copilot licence: after Copilot was chosen at first start, "who are you?" got no reply; the run failed `CPA_SETUP_FAILED` with `INST_HARNESS_UNSUPPORTED`, because the agent stayed installed for Claude Code. User decision 2026-02-05: "yes, reinstall agents on harness change". **derivedFromHld:** 0.75.0. Every section above stays in force except where this amendment changes it.

- **PKG-HAR-1 `follow_harness`.** `PackageCatalogue::follow_harness(&self) -> HarnessFollowed` reads `harness.default_harness()` once and, for each instance that is not `removed` (`live_instances`, ordered by display name) whose stored `harness` differs from it, installs the instance again for that harness. It returns the counts `{ followed, failed, unchanged }`. It answers no error: each instance's outcome is its own (PKG-HAR-3).
- **PKG-HAR-2 Installing again.** For one instance, under its per-instance lock: only a `ready` instance is installed again; any other status is left as it is and counted `failed`, logged with `code` = `PKG_INSTANCE_NOT_READY`. The Resolver request is §A0.2's with the instance's own languages, locale, stored choices, `agent_identifier` and `package_version`, and `target_harness` = the harness in use; the bundle is built, installed with `InstallRequest { harness: <harness in use> }` through `Installers::update` (no session can run yet, PKG-HAR-4), re-inspected and saved as §B's `reinstall` does, and the row's `harness` becomes the harness in use. The person's choices are kept; nothing is downloaded that the instance's version did not already need; the version does not change. A bundled instance is followed in the same way, from the bundled catalogue's scope.
- **PKG-HAR-3 One failure stops nothing else.** A failure to resolve, build, install or inspect leaves that instance's row, files and `harness` as they were, logs `agent.harness_follow_failed` (fields `agent_instance_id`, `code`; no path, no content) and goes on with the next. A success logs `agent.harness_followed` (`agent_instance_id`, `harness`). An instance left on the other harness still answers its harness's own refusal at session start (`INST_HARNESS_UNSUPPORTED` for Copilot), now drawn by ScreensModule.md SM-RF-1.
- **PKG-HAR-4 When it runs.** Only the program calls it, once per start (OrdinDesktop.md DSK-HAR-1). It takes no `Session` lease and expects no session; an instance whose `activity.running` is true is skipped and counted `failed`, logged with `reason` = `running` and no code.

### Error Table — rows added

| Condition | Outcome | Logged |
|---|---|---|
| Instance not `ready` | left as it is; counted `failed` | `agent.harness_follow_failed`, `code` = `PKG_INSTANCE_NOT_READY` |
| Instance has a running session | left as it is; counted `failed` | `agent.harness_follow_failed`, `reason` = `running`, no code |
| Resolve, build, install or inspect fails | row, files and harness unchanged; counted `failed` | `agent.harness_follow_failed`, `code` = the failing module's code |

```gherkin
Feature: Installed agents follow the harness in use (PKG-HAR-1 to PKG-HAR-4)

  Scenario: Happy path — an agent installed for Claude Code is installed again for Copilot
    Given an instance "Ordin" ready with harness claude_code and a stored choice
    And the harness in use is copilot_cli
    When follow_harness runs
    Then the instance's harness is copilot_cli and its install record is HarnessLaunch::Copilot
    And its stored choice and version are unchanged
    And the answer is followed 1, failed 0, unchanged 0

  Scenario: Edge case — nothing to do when every instance already uses the harness
    Given every instance has harness claude_code and the harness in use is claude_code
    When follow_harness runs
    Then nothing is installed and the answer is followed 0, failed 0, unchanged <n>

  Scenario: Error path — one instance fails and the next is still followed
    Given two instances on claude_code, the first whose build fails
    When follow_harness runs with copilot_cli in use
    Then the first keeps harness claude_code and its files, and agent.harness_follow_failed is logged
    And the second is followed
```

### Gaps

None. `PKG_INSTANCE_NOT_READY` is the existing code (`crates/ordin-package-catalogue/src/error.rs:33`); no code is added.

## Amendment 2026-02-24 — Trying a change on this computer, and going back (PKG-SI-1 to PKG-SI-3) (ADR-127; design approved by the user 2026-02-24)

- **PKG-SI-1 `apply_local_change(agent: AgentId, change: AgentChange) -> Result<(), PackageCatalogueError>`.** Called only by Self Improvement. `AgentChange { file: RelativePath, before_sha256: String, after: String }` (`after` at most 64 KiB). Steps: (1) find the installed instance; none → `PKG_NOT_INSTALLED`; (2) read `file` in the instance's copy and compare its SHA-256 with `before_sha256`; different → `PKG_LOCAL_CHANGE_STALE`; (3) write `after` to a staging copy of the instance and run the Checker's `check_for_install` on it; any finding that blocks an install → `PKG_LOCAL_CHANGE_REFUSED` with the findings, nothing changed; (4) swap the staging copy in, as an install does; (5) mark the instance `changed_here = true` with `changed_at`, and journal `package_changed_here {agent_id, file}`.
- **PKG-SI-2 `reset_to_installed(agent: AgentId) -> Result<(), PackageCatalogueError>`.** Installs the instance's recorded version again from its repository, by the same path as a reinstall (PKG-HAR-2), then sets `changed_here = false` and journals `package_reset {agent_id}`. The repository unreachable → `PKG_REPO_UNREACHABLE`, the instance stays marked and changed. No-op success when `changed_here` is false.
- **PKG-SI-3 Updates replace a change.** When an update is offered for an instance with `changed_here = true`, the update card adds the line "This update replaces the change you are trying on this computer." Accepting the update installs it as usual, sets `changed_here = false` and journals `package_reset {agent_id}`. Nothing is merged.

### Error Table — rows added

| Code | Condition | Result |
|---|---|---|
| `PKG_LOCAL_CHANGE_STALE` | The file changed since the suggestion was drafted | Nothing changed; Self Improvement drafts again |
| `PKG_LOCAL_CHANGE_REFUSED` | The Checker blocks the changed agent | Nothing changed; findings returned |

### Acceptance Criteria (Gherkin) — added scenarios

```gherkin
Scenario: A change the Checker blocks is not applied (PKG-SI-1)
  Given an installed agent and a change that adds a blocked instruction
  When apply_local_change runs
  Then the result is PKG_LOCAL_CHANGE_REFUSED and the agent's files are unchanged

Scenario: Reset puts back the repository's version (PKG-SI-2)
  Given an agent marked changed_here
  When reset_to_installed runs
  Then the agent's files match the recorded version and changed_here is false
```

### Gaps

None.

## Amendment 2026-12-07 — An installed agent names its identifier (PKG-AI-1) (ServiceApi.md SVC-AI-1; ScreensModule.md SM-AL-7; Approved 2026-12-07)

> **Status:** Approved by the user 2026-12-07 ("proceed with recommendations"). Source: user smoke test 2026-12-07: the agent library could not tell which agents were already in the workspace. Evidence read: `crates/ordin-package-catalogue/src/store.rs` (column `agent_instances.agent_identifier`, used by `same_agent_in_workspace` for `PKG_ALREADY_ADDED`).

- **PKG-AI-1** `InstalledAgent` carries `agent_identifier`, read from `agent_instances.agent_identifier`. It is the identifier `agents.add` compares to refuse with `PKG_ALREADY_ADDED`, so the screens can tell the same agent apart without a refused call.

## Amendment 2026-12-15 — Sub-agents come and go with their parent (PKG-SA-1 to PKG-SA-6) (ADR-143; Approved)

> **Status:** Approved by the user 2026-12-15 ("apply recommendations"). **Mode:** greenfield. **derivedFromHld:** 0.99.16. Amends §A1 (`preview_add`, `add`), `remove` (`src/manage.rs`), `accept_update` (`src/update.rs`), `list` and `find_agents` (`src/views.rs`), and PKG-OWN-1. Counterparts: AgentModel.md AM-SA-1, AM-SA-2; CatalogueService.md CAT-SA-1; OrdinHost.md OH-SA-1; OrdinDesktop.md DSK-SA-1.

- **PKG-SA-1 Never offered alone.** `preview_add` and `add` refuse a WorkspaceProfile whose `usage` is `SubAgentOnly` with `PKG_AGENT_NOT_OFFERED` ("This agent comes only with another agent."), after the offered check; `find_agents` leaves it out before taking its ten.
- **PKG-SA-2 Added with the parent, all or nothing.** `add` resolves the parent's `subAgents` recursively in the parent's own agent repository, at the commit it adds the parent from. In one datastore transaction it adds the parent and every sub-agent as instances, each sub-agent row carrying `parent_instance_id` (the instance that named it) and `sub_agent_name` (its `as`). A sub-agent not found, a loop, or a depth over 3 → `PKG_SUB_AGENT_UNAVAILABLE` (permanent, sentence "This agent needs <name>, which its library doesn't have."), and nothing is added. `preview_add` reports the sub-agents it would add as `AddPreview.sub_agents: Vec<{ name, display_name }>`. A sub-agent instance is in the same workspaces as its parent, and follows its parent into or out of a workspace.
- **PKG-SA-3 Removed with the parent.** `remove` of a parent removes its sub-agents, deepest first, in the same transaction. `remove` of a sub-agent alone → `PKG_SUB_AGENT_OWNED` ("This agent comes with <parent>; remove that instead.").
- **PKG-SA-4 Updated with the parent.** `accept_update` of a parent re-resolves its `subAgents` at the new commit, in one transaction: sub-agents still named are updated to that commit, ones no longer named are removed, new ones are added. A failure leaves the parent and every sub-agent as they were, with the PKG-SA-2 code. A sub-agent is never offered an update of its own.
- **PKG-SA-5 Listed under the parent.** `list` returns only instances with no `parent_instance_id`; each `InstalledAgent` gains `sub_agents: Vec<{ name, display_name, agent_instance_id }>` (direct children only).
- **PKG-SA-6 Ordin's own agents (amends PKG-OWN-1).** `BundledAgent::BuilderReviewer` is removed: the builder reviewer is an ordinary part of the bundled catalogue, marked `sub-agent-only`. Ordin and the agent maker stay ordin's own.
- **Data model.** Migration on `agent_instances`: `parent_instance_id TEXT NULL REFERENCES agent_instances(id)`, `sub_agent_name TEXT NULL`; both set or both null; index on `parent_instance_id`. The existing row with id `01900000-0000-7000-8000-000000000103` (the former bundled reviewer), when present, is deleted by the migration together with its workspace links.

| Condition | Code | Retryable |
|---|---|---|
| A sub-agent-only agent added alone | `PKG_AGENT_NOT_OFFERED` | no |
| A sub-agent missing, a loop, or depth > 3 | `PKG_SUB_AGENT_UNAVAILABLE` | no |
| A sub-agent removed on its own | `PKG_SUB_AGENT_OWNED` | no |

```gherkin
Feature: Sub-agents with their parent (PKG-SA-1 to PKG-SA-6)
  Scenario: Happy path — adding the builder adds its reviewer
    When the person adds the agent builder to a workspace
    Then the builder and the builder reviewer are installed, the reviewer with parent the builder and name "reviewer"
    And list shows the builder only, with sub_agents [reviewer]
  Scenario: Error — the reviewer alone
    When the person adds the builder reviewer
    Then add fails with PKG_AGENT_NOT_OFFERED
  Scenario: Error — a missing sub-agent
    Given a parent naming a sub-agent its library lacks
    When the person adds the parent
    Then add fails with PKG_SUB_AGENT_UNAVAILABLE and nothing is installed
  Scenario: Happy path — removing the parent
    When the person removes the agent builder
    Then the builder reviewer is removed too
  Scenario: Error — removing a sub-agent
    When remove is called for the builder reviewer's instance
    Then it fails with PKG_SUB_AGENT_OWNED
```

**Gaps:** None.

## Amendment 2026-12-23 — The agent maker is the agent builder (PKG-AB-1) (Approved 2026-12-23)

> **Status:** Approved by the user 2026-12-23. User decision 2026-12-23: the agent maker is the agent builder. **Mode:** greenfield. Amends `BundledAgent::identifier` (§ above) and the PKG-REC-2 happy-path scenario. Closes the assumption in OrdinDesktop.md OQ-REC-6 that the agent maker's identifier is `urn:ordin:default:workspaces:advisor`. That identifier was taken from ADR-083's path, was never read from the bundled catalogue, and is in no catalogue the release ships.

- **PKG-AB-1 The agent maker's identifier.** `BundledAgent::AgentMaker.identifier()` answers `Some("urn:ordin:default:workspaces:agent-builder")`, the agent builder's WorkspaceProfile in the bundled catalogue. It is the identifier AuthoringService.md AB-19a and ScreensModule.md SM-AG-9 already name. The instance id (`01900000-0000-7000-8000-000000000102`), the log name `agent_maker` and the `authoring` switch that brings it (OrdinDesktop.md DSK-REC-24a) do not change. The builder reviewer still comes only as the agent builder's sub-agent (PKG-SA-6).

```gherkin
Feature: The agent maker is the agent builder (PKG-AB-1)

  Scenario: Happy path — a build with the authoring switch adds the agent builder at first start
    Given the bundled catalogue holds the offered WorkspaceProfile "urn:ordin:default:workspaces:agent-builder"
    When bundled_instance is called for AgentMaker with locale "en-GB"
    Then an instance with id 01900000-0000-7000-8000-000000000102 is ready, from that WorkspaceProfile
    And no agent.bundled_missing line is logged

  Scenario: Error path — the bundled catalogue lacks the agent builder
    Given the bundled catalogue holds no WorkspaceProfile "urn:ordin:default:workspaces:agent-builder"
    When bundled_instance is called for AgentMaker
    Then it fails with PKG_BUNDLED_AGENT_MISSING
    And agent.bundled_missing is logged with identifier "urn:ordin:default:workspaces:agent-builder"
```

**Gaps:** None.

## Amendment 2026-12-28 — Borrowed parts, versions of a run, putting away (PKG-GR-1 to PKG-GR-5) (ADR-153; extends §C)

> **Status:** Drafted 2026-12-28; approved by the user 2026-12-28. **derivedFromHld:** 0.99.42 (ADR-153, decision 150). Counterparts: AuthoringService.md AB-EX-3; OrdinHost.md OH-GR-6.

- **PKG-GR-1 Updates of borrowed parts.** §C also runs for a `ready` instance when a repository updates from which its lock file names a part, not only when its own repository does. §C1's comparison of plan hashes decides whether anything changed.
- **PKG-GR-2 A personal agent is tested first.** For an instance from *My agents*, before the silent update of §C3 and before the card for a choice: `tests.run_for(candidate)` (port, AB-EX-3). Any fixed expectation that passed with the installed version and fails with the candidate → the installed version stays, `agent_update_held { agent_instance_id, part }` is journalled, and the notice `UpdateHeld { part, failed: Vec<String> }` is sent. No tests, or tests that cannot run (`TestsUnavailable`) → the update waits for the person's choice, with "ordin could not test this change". The same candidate plan hash is not tested again.
- **PKG-GR-3 `version_of(id) -> InstalledVersion { package_version, commit: Option<String>, plan_hash }`** (new, read). A running instance is never updated (§C3), so a run ends with the version it started with. A withdrawal still stops it.
- **PKG-GR-4 Put away.** `put_away(id, workspace_id)` and `bring_back(id, workspace_id)` (new). Migration 4 adds two columns to `agent_instance_workspaces`: `put_away_at TEXT NULL` and `now_and_then INTEGER NOT NULL DEFAULT 0 CHECK (now_and_then IN (0,1))`. An instance put away is left out of `agents_in_workspace` for that workspace; its files, choices and updates stay. An instance that is running → `PKG_AGENT_RUNNING`. `set_now_and_then(id, workspace_id, on)`.
- **PKG-GR-5 Listing.** A personal agent is a member only of the workspaces it was added to, as every instance is; no other workspace's list holds it. Removing an agent that a new one replaces uses the existing `remove` with that `workspace_id`.

| Condition | Code | Retryable |
|---|---|---|
| Putting away an agent that is working | `PKG_AGENT_RUNNING` | yes |

```gherkin
Feature: Borrowed parts and putting away (PKG-GR)
  Scenario: Happy path — a bundled skill improves
    Given an agent of My agents that refers to a bundled skill, and tests that pass
    When the bundled skill has a new version
    Then the agent is updated between runs without a question
  Scenario: Error path — the new version fails the agent's tests
    Then the agent keeps the old version and UpdateHeld names the part
  Scenario: Edge case — updated while working
    Given a run of the agent is under way
    Then the run ends with the version it started with
  Scenario: Edge case — put away and brought back
    Then the agent leaves the list of that workspace only, and returns with its choices
```

**Rollback:** the two columns are additive; an earlier version ignores them and lists the agent again. **Gaps:** None.

## Amendment 2026-12-30 — The agent builder is added from the library (PKG-AB-2) (Approved 2026-12-30)

> **Status:** Approved by the user 2026-12-30. Source: user decision 2026-12-30 ("add from the library"), decision 155. **Mode:** greenfield. **derivedFromHld:** 0.99.47. Amends PKG-OWN-1, PKG-SA-6 and PKG-AB-1. Counterparts: ScreensModule.md SM-AL-9; AuthoringService.md AB-19b; OrdinDesktop.md DSK-SA-3.
>
> Evidence read: `crates/ordin-package-catalogue/src/types.rs` (`is_own_agent`), `src/add.rs` (the refusal after the sub-agent check), `src/views.rs` (`find_agents`; `list` leaves out the bundled instances), `crates/ordin-host/src/direct.rs` (`hand_to_agent` takes only an agent installed in the workspace). PKG-AB-1 gave the agent maker the agent builder's identifier, so PKG-OWN-1 began to refuse the agent builder. The bundled instance serves no workspace (PKG-REC-1), so no new workspace could have an agent builder. That contradicts the scenario *adding the builder adds its reviewer* (PKG-SA-2) and OrdinHost.md OH-DC-1.

- **PKG-AB-2 The agent builder is offered like any agent (amends PKG-OWN-1).** In a build with the `authoring` switch, `is_own_agent` is true only for `BundledAgent::Ordin.identifier()` in the bundled catalogue. `preview_add` and `add` accept the bundled agent builder, `find_agents` may return it, and it is added with its reviewer (PKG-SA-2), once per workspace (`PKG_ALREADY_ADDED` for a second). It is listed, updated and removed as an ordinary instance, with an id of its own.
- **Without the switch** nothing changes: the agent builder stays one of ordin's own agents, and `preview_add` and `add` refuse it with `PKG_AGENT_NOT_OFFERED`, because the tools it works with are not in that build. The crate gains a Cargo feature `authoring`, turned on by the program's `authoring` switch (DSK-SA-3).
- **The bundled instance stays.** `BundledAgent::AgentMaker`, its id `01900000-0000-7000-8000-000000000102` and PKG-REC-2 do not change. It serves no workspace and `list` leaves it out, so the person sees only the agent builder they added. No migration.

| Condition | Code | Retryable |
|---|---|---|
| Ordin added to a workspace, any build | `PKG_AGENT_NOT_OFFERED` | no |
| The agent builder added, a build without `authoring` | `PKG_AGENT_NOT_OFFERED` | no |
| The agent builder added a second time to a workspace | `PKG_ALREADY_ADDED` | no |

```gherkin
Feature: The agent builder is added from the library (PKG-AB-2)
  Scenario: Happy path — a build with authoring
    Given the bundled agent maker instance is ready
    When the person adds the bundled agent builder to a workspace
    Then a new agent builder instance serves that workspace, with sub_agents [reviewer]
    And list for that workspace shows one agent builder
  Scenario: Happy path — Ordin finds it
    Given a build with authoring
    When find_agents is called for "make an agent" and the library's search returns the agent builder among its first ten
    Then the agent builder is among the agents found
  Scenario: Edge case — Ordin itself
    When preview_add is called for Ordin's part
    Then it fails with PKG_AGENT_NOT_OFFERED
  Scenario: Error path — a build without authoring
    When preview_add is called for the bundled agent builder
    Then it fails with PKG_AGENT_NOT_OFFERED
  Scenario: Error path — added twice
    Given the workspace has the agent builder
    When the person adds it again
    Then add fails with PKG_ALREADY_ADDED
```

**Gaps:** None.
