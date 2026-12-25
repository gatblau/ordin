//! Code (engineering mode) — restated from `ProjectService.md` (SA-RECON-02); the run-check origin from
//! `RulesEngine.md`.
//!
//! The inputs are the method parameters of the Project Service and the results its return types
//! (ProjectService.md *Service API commands*). `Project`, `CodingTask`, `ChangeSet`,
//! `GithubOperationSetting` and `LanguagePlugin` are 2C types and are imported.

use serde::{Deserialize, Serialize};

use super::rules;
use crate::api::{CommandInput, InputRejection};

pub use ordin_types::domain::{
    ChangeSet, CodingTask, GithubOperationSetting, LanguageHelperHealth, LanguagePlugin, Project,
};
pub use ordin_types::num::Sha256Hex;
pub use ordin_types::time::Timestamp;
pub use ordin_types::{
    AgentInstanceId, ApprovalId, ChangeSetEntryId, CodingTaskId, CrewRunId, FileVersionId, PlaceId,
    ProjectId, RunId, SourceLinkId, WorkspaceId,
};

/// An unjournalled stream to the screens (terminal bytes, language-server messages).
// SPEC-GAP-26: the owner types this as `StreamId(pub uuid::Uuid)`; `uuid` is not a dependency of this crate,
// so the id is carried as its 36-character lowercase hyphenated text (any UUID version), checked on read.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, schemars::JsonSchema)]
#[serde(transparent)]
pub struct StreamId(pub String);

impl<'de> Deserialize<'de> for StreamId {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(d)?;
        if is_uuid_text(&raw) {
            Ok(StreamId(raw))
        } else {
            Err(serde::de::Error::custom("not a lowercase hyphenated UUID"))
        }
    }
}

/// True for a 36-character lowercase hyphenated UUID of any version.
fn is_uuid_text(raw: &str) -> bool {
    raw.len() == 36
        && raw.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_digit() || (b'a'..=b'f').contains(&b),
        })
}

// ---- results ----

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct StatusEntry {
    pub path: String,
    /// "modified", "new", "deleted", "renamed", "conflicted".
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct CommitSummary {
    pub commit: String,
    pub author: String,
    pub at: Timestamp,
    pub subject: String,
}

/// Result of the engineer's `push`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct PushOutcome {
    pub commit: String,
    pub branch: String,
}

/// A coding run in *Changes waiting* (ProjectService.md PRJ-FBR-1, PRJ-FBR-5).
// spec: ordin-desktop/components/ServiceApi#SVC-FBR-3
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ReviewTask {
    pub task: CodingTask,
    /// The run's branch against its base, one entry per file.
    pub files: Vec<BranchFile>,
    pub new_problems: Vec<Problem>,
    /// Files the person also wrote during the run.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub both_changed: Vec<String>,
}

/// One file a run's branch changed against its base (ProjectService.md PRJ-FBR-1).
// spec: ordin-desktop/components/ServiceApi#SVC-FBR-3
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct BranchFile {
    pub path: String,
    /// `modified`, `new`, `deleted` or `renamed`.
    pub status: String,
    /// Unified diff, at most 1 MiB, else "too large to show here".
    pub diff: String,
}

/// What `projects.merge_run` did (ProjectService.md PRJ-FBR-7).
// spec: ordin-desktop/components/ServiceApi#SVC-FBR-3
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MergeOutcome {
    Merged {
        commit: String,
        fast_forward: bool,
    },
    /// The merge stopped on these files; the person resolves them and commits.
    Conflict {
        files: Vec<String>,
    },
}

/// A branch a workflow run committed to (ProjectService.md PRJ-CG-4).
// spec: ordin-desktop/phase-2c-shared-types-wire#W-CG-5
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct WorkflowBranch {
    pub project_id: ProjectId,
    pub branch: String,
    pub crew_run_id: CrewRunId,
    pub coding_task_id: CodingTaskId,
    pub workflow_name: String,
    pub state: WorkflowBranchState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approval_id: Option<ApprovalId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
    pub created_at: Timestamp,
}

// spec: ordin-desktop/phase-2c-shared-types-wire#W-CG-5
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowBranchState {
    Waiting,
    PushAsked,
    Pushed,
    BroughtIn,
    Removed,
}

/// `projects.push_branch`'s answer (W-CG-8).
// spec: ordin-desktop/phase-2c-shared-types-wire#W-CG-8
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ProjectsPushBranchResult {
    pub approval_id: ApprovalId,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct Problem {
    pub file: String,
    pub line: u32,
    pub severity: String,
    pub code: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum EntryDecision {
    Accept,
    Reject,
    KeepYours,
    UseTheAgents,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DecisionOutcome {
    Applied { file_version_id: FileVersionId },
    Dropped,
    Conflict { yours: String, agents: String },
}

/// Who asked for a command (Rules Engine's `CommandOrigin`, restated from `RulesEngine.md`).
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum CommandOrigin {
    Person,
    Run {
        run_id: RunId,
        agent_instance_id: AgentInstanceId,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ProjectCheckResult {
    pub command: String,
    pub exit_code: Option<i32>,
    pub output: String,
    pub truncated: bool,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct EditorSession {
    pub stream: StreamId,
    pub language: Option<String>,
    pub server_line: String,
    pub asks_to_start_servers: bool,
    /// The opened file's `file://` URI inside the project folder (PRJ-ED-1).
    pub document_uri: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct Ide {
    pub id: String,
    pub name: String,
    pub enabled: bool,
}

/// One followed original's change in a repository (ADR-069).
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct RepositoryOriginChange {
    pub place_id: PlaceId,
    pub path: String,
    pub branch: String,
    pub commit: String,
    pub author: String,
    pub committed_at: Timestamp,
}

/// The Project Service's `fetch_followed` result (`projects.check_now`).
// Named apart from the Catalogue Service's `FetchOutcome` (ProjectService.md, amended January 2026).
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ProjectFetchOutcome {
    pub place_id: PlaceId,
    pub branch: String,
    pub commit: String,
    pub checked_at: Timestamp,
    pub changes: Vec<RepositoryOriginChange>,
}

// ---- a GitHub repository downloaded to this computer (phase 2C W-CL-1 to W-CL-3) ----

/// What `projects.remote_branches` found on GitHub (W-CL-1).
// spec: ordin-desktop/components/ServiceApi#SVC-CL-7
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct RemoteBranches {
    /// `owner/name`.
    pub repository: String,
    pub default_branch: String,
    /// The default first, the rest by byte order; at most 5 000.
    pub branches: Vec<String>,
    pub truncated: bool,
    pub default_parent: String,
}

/// One clone (W-CL-2): the owner's UUIDv7, carried as its text as `StreamId` is (SPEC-GAP-26).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, schemars::JsonSchema)]
#[serde(transparent)]
pub struct CloneId(pub String);

impl<'de> Deserialize<'de> for CloneId {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(d)?;
        if is_uuid_text(&raw) {
            Ok(CloneId(raw))
        } else {
            Err(serde::de::Error::custom("not a lowercase hyphenated UUID"))
        }
    }
}

/// The state of a clone (W-CL-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CloneState {
    Running,
    Done,
    Failed,
    Cancelled,
}

/// How far a clone has got (W-CL-2): `path` only with `done`, `error` only with `failed`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct CloneProgress {
    pub state: CloneState,
    pub received_objects: u64,
    pub total_objects: u64,
    pub received_bytes: u64,
    pub path: Option<String>,
    pub existing: bool,
    pub error: Option<crate::ServiceError>,
}

/// The answer of `projects.restart_language_server`: how many open editors' language helpers were
/// started again; 0 when no file of the language was open (ProjectService.md PRJ-LSF-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ProjectsRestartLanguageServerResult {
    pub restarted: u32,
}

/// The answer of `projects.start_clone` (W-CL-2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ProjectsStartCloneResult {
    pub clone_id: CloneId,
}

/// What removing a link would leave behind (W-CL-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct CloneRemovalFacts {
    pub downloaded_by_ordin: bool,
    pub uncommitted_files: u32,
    pub unpushed_commits: u32,
    pub stashes: u32,
}

// ---- inputs (mechanical names, SA-RECON-02) ----

/// Declares one input struct with `deny_unknown_fields`.
macro_rules! input {
    ($(#[$doc:meta])* $name:ident { $($(#[$fdoc:meta])* $field:ident : $ty:ty),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
        #[serde(rename_all = "snake_case", deny_unknown_fields)]
        pub struct $name { $($(#[$fdoc])* pub $field: $ty),* }
    };
}

input!(
    /// `projects.open` (`open_project`).
    ProjectsOpenInput {
        place_id: PlaceId,
        workspace_id: WorkspaceId
    }
);
input!(
    /// `projects.get` (SVC-SCR-4): `project(project_id)`.
    ProjectsGetInput {
        project_id: ProjectId
    }
);
// spec: ordin-desktop/components/ServiceApi#SVC-CG-1
input!(
    /// `projects.for_place` (ProjectService.md PRJ-CG-1): `project_for_place(place_id)`, `None` when the
    /// place is not open as a project.
    ProjectsForPlaceInput { place_id: PlaceId }
);
// spec: ordin-desktop/components/ServiceApi#SVC-CG-1
// spec: ordin-desktop/phase-2c-shared-types-wire#W-CG-8
input!(
    /// `projects.workflow_branches` (PRJ-CG-4): the rows not removed and not brought in, newest first.
    ProjectsWorkflowBranchesInput {
        project_id: ProjectId
    }
);
// spec: ordin-desktop/components/ServiceApi#SVC-CG-5
input!(
    /// `projects.coding_task` (ProjectService.md PRJ-CG-9): one coding task, for the run screen's
    /// changes (ScreensModule.md SM-CG-7.1).
    ProjectsCodingTaskInput {
        task_id: CodingTaskId
    }
);
input!(
    /// `projects.bring_in_branch` (PRJ-CG-5); person only (SVC-CG-4).
    ProjectsBringInBranchInput {
        project_id: ProjectId,
        branch: String
    }
);
input!(
    /// `projects.push_branch` (PRJ-CG-6), always through the approval card; person only (SVC-CG-4).
    ProjectsPushBranchInput {
        project_id: ProjectId,
        branch: String
    }
);
input!(
    /// `projects.remove_branch` (PRJ-CG-7); person only (SVC-CG-4).
    ProjectsRemoveBranchInput {
        project_id: ProjectId,
        branch: String,
        confirmed: bool
    }
);
input!(
    /// `projects.close` (`close_project`).
    ProjectsCloseInput {
        project_id: ProjectId
    }
);
input!(
    /// `projects.status`.
    ProjectsStatusInput {
        project_id: ProjectId
    }
);
input!(/// `projects.diff`.
    ProjectsDiffInput { project_id: ProjectId, path: Option<String> });
input!(/// `projects.history`.
    ProjectsHistoryInput { project_id: ProjectId, path: Option<String>, limit: u32 });
input!(
    /// `projects.branches`.
    ProjectsBranchesInput {
        project_id: ProjectId
    }
);
input!(
    /// `projects.create_branch`.
    ProjectsCreateBranchInput {
        project_id: ProjectId,
        name: String
    }
);
input!(
    /// `projects.switch_branch`.
    ProjectsSwitchBranchInput {
        project_id: ProjectId,
        name: String
    }
);
// spec: ordin-desktop/components/ProjectService#PRJ-CP-1
input!(/// `projects.commit`.
ProjectsCommitInput {
    project_id: ProjectId,
    message: String,
    /// ProjectService.md PRJ-CP-1: the paths to commit; absent or `null` commits every change.
    #[serde(default)]
    paths: Option<Vec<String>>,
    terminal: Option<StreamId>,
});
input!(/// `projects.push`.
    ProjectsPushInput { project_id: ProjectId, terminal: Option<StreamId> });
input!(/// `projects.save_file` (9 MiB body).
ProjectsSaveFileInput {
    project_id: ProjectId,
    path: String,
    text: String,
    expected_hash: Option<Sha256Hex>,
});
input!(
    /// `projects.review`.
    ProjectsReviewInput {
        project_id: ProjectId
    }
);
input!(
    /// `projects.decide_entry`.
    ProjectsDecideEntryInput {
        entry: ChangeSetEntryId,
        decision: EntryDecision
    }
);
input!(
    /// `projects.undo_change` (SVC-FBR-1).
    ProjectsUndoChangeInput {
        task: CodingTaskId,
        path: String
    }
);
input!(
    /// `projects.merge_run` (SVC-FBR-1).
    ProjectsMergeRunInput { task: CodingTaskId }
);
input!(
    /// `projects.discard_run` (SVC-FBR-1).
    ProjectsDiscardRunInput { task: CodingTaskId }
);
input!(/// `projects.run_check`.
ProjectsRunCheckInput {
    project_id: ProjectId,
    task: Option<CodingTaskId>,
    command: String,
    origin: CommandOrigin,
});
input!(
    /// `projects.git_host_settings`.
    ProjectsGitHostSettingsInput {
        project_id: ProjectId
    }
);
input!(
    /// `projects.set_git_host_approval`.
    ProjectsSetGitHostApprovalInput {
        project_id: ProjectId,
        kind: String,
        approval_required: bool
    }
);
input!(
    /// `projects.language_plugins`.
    ProjectsLanguagePluginsInput {}
);
input!(/// `projects.configure_language`.
ProjectsConfigureLanguageInput {
    language: String,
    chosen_server: Option<String>,
    enabled: bool,
    server_settings: serde_json::Value,
});
input!(
    /// `projects.restart_language_server`.
    ProjectsRestartLanguageServerInput { language: String }
);
// spec: ordin-desktop/components/ServiceApi#SVC-CG-1
input!(/// `projects.set_language_server_path` (ProjectService.md PRJ-LSF-4): `path` absent or `null` clears it.
    ProjectsSetLanguageServerPathInput { language: String, path: Option<String> });
// spec: ordin-desktop/components/ServiceApi#SVC-LH-1
input!(
    /// `projects.check_language_helper` (ProjectService.md PRJ-LHC-1).
    ProjectsCheckLanguageHelperInput { language: String }
);
input!(
    /// `projects.install_language_helper` (ProjectService.md PRJ-LHC-3): person-only.
    ProjectsInstallLanguageHelperInput { language: String }
);
input!(
    /// `projects.language_servers_answer`.
    ProjectsLanguageServersAnswerInput {
        project_id: ProjectId
    }
);
input!(
    /// `projects.answer_language_servers`.
    ProjectsAnswerLanguageServersInput {
        project_id: ProjectId,
        allowed: bool
    }
);
input!(
    /// `projects.editor_open`.
    ProjectsEditorOpenInput {
        project_id: ProjectId,
        path: String
    }
);
input!(
    /// `projects.lsp_send`.
    ProjectsLspSendInput {
        session: StreamId,
        message: serde_json::Value
    }
);
input!(
    /// `projects.editor_close`.
    ProjectsEditorCloseInput { session: StreamId }
);
input!(
    /// `projects.ides`.
    ProjectsIdesInput {}
);
input!(
    /// `projects.set_ide_enabled`.
    ProjectsSetIdeEnabledInput {
        ide_id: String,
        enabled: bool
    }
);
input!(/// `projects.open_in_ide`.
    ProjectsOpenInIdeInput { project_id: ProjectId, ide_id: String, path: Option<String> });
input!(
    /// `projects.terminal_open`.
    ProjectsTerminalOpenInput {
        project_id: ProjectId,
        cols: u16,
        rows: u16
    }
);
input!(/// `projects.terminal_input`.
    // SPEC-GAP-24: the ServiceApi.md row writes `bytes` untyped (which reads as `String`), while the
    // owner's `terminal_input(terminal, bytes: Vec<u8>)` takes bytes; the owner's type is restated, so
    // `bytes` is a JSON array of numbers and terminal control bytes are not refused as text.
    ProjectsTerminalInputInput { terminal: StreamId, bytes: Vec<u8> });
input!(
    /// `projects.terminal_resize`.
    ProjectsTerminalResizeInput {
        terminal: StreamId,
        cols: u16,
        rows: u16
    }
);
input!(
    /// `projects.terminal_close`.
    ProjectsTerminalCloseInput { terminal: StreamId }
);
input!(
    /// `projects.check_now` (`fetch_followed` for one original).
    ProjectsCheckNowInput {
        repo_place: PlaceId,
        branch: String
    }
);
input!(/// `projects.set_check_commands` (SA-CLOSE-03 of the owner; ServiceApi.md SA-CLOSE-07).
    ProjectsSetCheckCommandsInput { project_id: ProjectId, commands: Vec<String> });
// spec: ordin-desktop/components/ServiceApi#SVC-CL-2
input!(
    /// `projects.remote_branches` (SVC-CL-1 of the clone amendment).
    ProjectsRemoteBranchesInput { address: String }
);
input!(/// `projects.start_clone`: `parent` absent or `null` is the default folder (SVC-CL-2).
    ProjectsStartCloneInput { address: String, branch: String, parent: Option<String> });
input!(
    /// `projects.clone_progress` (SVC-CL-3).
    ProjectsCloneProgressInput { clone_id: CloneId }
);
input!(
    /// `projects.cancel_clone` (SVC-CL-3).
    ProjectsCancelCloneInput { clone_id: CloneId }
);
input!(
    /// `projects.clone_removal_facts` (SVC-CL-4).
    ProjectsCloneRemovalFactsInput {
        source_link_id: SourceLinkId
    }
);
input!(
    /// `projects.delete_downloaded_copy` (SVC-CL-5).
    ProjectsDeleteDownloadedCopyInput { path: String }
);

// ---- checks ----

/// The SA-GH-01 operation kinds.
const OPERATION_KINDS: &[&str] = &[
    "read",
    "comment",
    "open_pull_request",
    "update_pull_request",
    "request_review",
    "push_branch",
    "create_branch",
    "delete_branch",
    "label",
    "merge",
    "release",
    "close",
];
/// `Project.check_commands`: at most 20, each at most 1,000 characters.
const MAX_CHECK_COMMANDS: usize = 20;
const MAX_CHECK_COMMAND_CHARS: usize = 1000;
/// `LanguagePlugin.server_settings`: a JSON object of at most 64 KiB.
const MAX_SERVER_SETTINGS_BYTES: usize = 64 * 1024;

impl CommandInput for ProjectsSetCheckCommandsInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        // The owner trims, drops empty commands and duplicates, then applies the limits (Internal Logic 6);
        // the same reading is applied here so a list the owner would accept is never refused. A refusal carries
        // the owner's code, so the person sees "At most 20 checks…" and not the general sentence (plan 04
        // FU-004).
        let owner = |r: InputRejection| InputRejection {
            code: "PROJ_CHECKS_INVALID",
            at: r.at,
        };
        let mut kept: Vec<&str> = Vec::new();
        for (i, command) in self.commands.iter().enumerate() {
            let trimmed = command.trim();
            rules::text(
                trimmed,
                0,
                MAX_CHECK_COMMAND_CHARS,
                &format!("/commands/{i}"),
            )
            .map_err(owner)?;
            if !trimmed.is_empty() && !kept.contains(&trimmed) {
                kept.push(trimmed);
            }
        }
        rules::count(&kept, 0, MAX_CHECK_COMMANDS, "/commands").map_err(owner)
    }
}

impl CommandInput for ProjectsRunCheckInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        // The Rules Engine's `CommandRequest.command`: 1–8,000 characters.
        rules::text(&self.command, 1, 8000, "/command")
    }
}

impl CommandInput for ProjectsSetGitHostApprovalInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        if !OPERATION_KINDS.contains(&self.kind.as_str()) {
            return Err(rules::reject("/kind"));
        }
        Ok(())
    }
}

impl CommandInput for ProjectsConfigureLanguageInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::text(&self.language, 1, 40, "/language")?;
        let size = serde_json::to_vec(&self.server_settings)
            .map(|v| v.len())
            .unwrap_or(usize::MAX);
        if !self.server_settings.is_object() || size > MAX_SERVER_SETTINGS_BYTES {
            return Err(rules::reject("/server_settings"));
        }
        Ok(())
    }
}

impl CommandInput for ProjectsRestartLanguageServerInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::text(&self.language, 1, 40, "/language")
    }
}

/// The owner refuses a path that is not absolute, over 4,096 bytes or holds a NUL as
/// `PROJ_SERVER_PATH_INVALID` (PRJ-LSF-4); only the shape is checked here, so a path the owner would
/// trim and accept is never refused.
// spec: ordin-desktop/components/ServiceApi#SVC-CG-1
impl CommandInput for ProjectsSetLanguageServerPathInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::text(&self.language, 1, 40, "/language")
    }
}

// spec: ordin-desktop/components/ServiceApi#SVC-LH-1
impl CommandInput for ProjectsCheckLanguageHelperInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::text(&self.language, 1, 40, "/language")
    }
}

impl CommandInput for ProjectsInstallLanguageHelperInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::text(&self.language, 1, 40, "/language")
    }
}

// spec: ordin-desktop/components/ServiceApi#SVC-CL-2
impl CommandInput for ProjectsRemoteBranchesInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::text(&self.address, 1, 2048, "/address")
    }
}

impl CommandInput for ProjectsStartCloneInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        // The branch and the folder are the owner's to judge, so a refusal carries its code.
        rules::text(&self.address, 1, 2048, "/address")?;
        rules::text(&self.branch, 0, 1024, "/branch")?;
        if let Some(parent) = &self.parent {
            rules::text(parent, 0, 4096, "/parent")?;
        }
        Ok(())
    }
}

impl CommandInput for ProjectsDeleteDownloadedCopyInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::text(&self.path, 1, 4096, "/path")
    }
}

/// Inputs with no stateless rule beyond their shape.
macro_rules! no_rules {
    ($($ty:ty),* $(,)?) => {$(
        impl CommandInput for $ty {
            fn check(&mut self) -> Result<(), InputRejection> {
                Ok(())
            }
        }
    )*};
}

no_rules!(
    ProjectsOpenInput,
    ProjectsGetInput,
    ProjectsForPlaceInput,
    ProjectsWorkflowBranchesInput,
    ProjectsCodingTaskInput,
    ProjectsBringInBranchInput,
    ProjectsPushBranchInput,
    ProjectsRemoveBranchInput,
    ProjectsCloseInput,
    ProjectsStatusInput,
    ProjectsDiffInput,
    ProjectsHistoryInput,
    ProjectsBranchesInput,
    ProjectsCreateBranchInput,
    ProjectsSwitchBranchInput,
    ProjectsCommitInput,
    ProjectsPushInput,
    ProjectsSaveFileInput,
    ProjectsReviewInput,
    ProjectsDecideEntryInput,
    ProjectsUndoChangeInput,
    ProjectsMergeRunInput,
    ProjectsDiscardRunInput,
    ProjectsGitHostSettingsInput,
    ProjectsLanguagePluginsInput,
    ProjectsEditorOpenInput,
    ProjectsLspSendInput,
    ProjectsEditorCloseInput,
    ProjectsIdesInput,
    ProjectsSetIdeEnabledInput,
    ProjectsLanguageServersAnswerInput,
    ProjectsAnswerLanguageServersInput,
    ProjectsOpenInIdeInput,
    ProjectsTerminalOpenInput,
    ProjectsTerminalInputInput,
    ProjectsTerminalResizeInput,
    ProjectsTerminalCloseInput,
    ProjectsCheckNowInput,
    ProjectsCloneProgressInput,
    ProjectsCancelCloneInput,
    ProjectsCloneRemovalFactsInput,
);

#[cfg(test)]
mod tests {
    use super::*;

    fn at(r: Result<(), InputRejection>) -> String {
        let e = r.unwrap_err();
        assert_eq!(e.code, "SVC_INPUT_INVALID");
        e.at
    }

    #[test]
    fn check_commands() {
        let input = |commands: Vec<String>| ProjectsSetCheckCommandsInput {
            project_id: ProjectId::new(),
            commands,
        };
        assert!(
            input(vec!["cargo test".into(), " cargo test ".into(), "".into()])
                .check()
                .is_ok()
        );
        // 25 entries, but only 20 distinct non-empty ones after trimming.
        let mut many: Vec<String> = (0..20).map(|i| format!("check {i}")).collect();
        many.extend((0..5).map(|_| "check 0 ".to_owned()));
        assert!(input(many).check().is_ok());
        // Refused under the Project Service's own code (plan 04 FU-004).
        let owner = |r: Result<(), InputRejection>| {
            let e = r.unwrap_err();
            (e.code, e.at)
        };
        let too_many: Vec<String> = (0..21).map(|i| format!("check {i}")).collect();
        assert_eq!(
            owner(input(too_many).check()),
            ("PROJ_CHECKS_INVALID", "/input/commands".to_owned())
        );
        assert_eq!(
            owner(input(vec!["ok".into(), "x".repeat(1001)]).check()),
            ("PROJ_CHECKS_INVALID", "/input/commands/1".to_owned())
        );
    }

    #[test]
    fn other_rules() {
        let mut run = ProjectsRunCheckInput {
            project_id: ProjectId::new(),
            task: None,
            command: String::new(),
            origin: CommandOrigin::Person,
        };
        assert_eq!(at(run.check()), "/input/command");
        run.command = "cargo test".into();
        assert!(run.check().is_ok());

        let mut approval = ProjectsSetGitHostApprovalInput {
            project_id: ProjectId::new(),
            kind: "merge".into(),
            approval_required: true,
        };
        assert!(approval.check().is_ok());
        approval.kind = "force_push".into();
        assert_eq!(at(approval.check()), "/input/kind");

        let mut language = ProjectsConfigureLanguageInput {
            language: "rust".into(),
            chosen_server: None,
            enabled: true,
            server_settings: serde_json::json!({}),
        };
        assert!(language.check().is_ok());
        language.server_settings = serde_json::json!([1]);
        assert_eq!(at(language.check()), "/input/server_settings");
        language.server_settings = serde_json::json!({"x": "y".repeat(70_000)});
        assert_eq!(at(language.check()), "/input/server_settings");
        language.language = String::new();
        assert_eq!(at(language.check()), "/input/language");

        let mut restart = ProjectsRestartLanguageServerInput {
            language: "x".repeat(41),
        };
        assert_eq!(at(restart.check()), "/input/language");
        restart.language = "go".into();
        assert!(restart.check().is_ok());

        let mut server_path = ProjectsSetLanguageServerPathInput {
            language: "go".into(),
            path: Some("/opt/tools/gopls".into()),
        };
        assert!(server_path.check().is_ok());
        server_path.path = None;
        assert!(server_path.check().is_ok());
        server_path.language = String::new();
        assert_eq!(at(server_path.check()), "/input/language");
        assert!(ProjectsIdesInput {}.check().is_ok());
    }

    #[test]
    fn shapes() {
        assert_eq!(
            serde_json::to_value(EntryDecision::KeepYours).unwrap(),
            serde_json::json!({"kind": "keep_yours"})
        );
        assert_eq!(
            serde_json::to_value(DecisionOutcome::Dropped).unwrap(),
            serde_json::json!({"kind": "dropped"})
        );
        let origin: CommandOrigin =
            serde_json::from_value(serde_json::json!({"kind": "person"})).unwrap();
        assert!(matches!(origin, CommandOrigin::Person));
        let input: ProjectsTerminalInputInput = serde_json::from_value(serde_json::json!({
            "terminal": "00000000-0000-0000-0000-000000000000", "bytes": [3, 27, 91]
        }))
        .unwrap();
        assert_eq!(input.bytes, vec![3, 27, 91]);
        assert!(serde_json::from_value::<StreamId>(serde_json::json!("x")).is_err());
        assert!(serde_json::from_value::<ProjectsIdesInput>(serde_json::json!({"x": 1})).is_err());
    }
}
