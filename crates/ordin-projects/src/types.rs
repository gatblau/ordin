//! The public types of ProjectService.md that are not 2C's. 2C's own types (`Project`, `CodingTask`,
//! `ChangeSet` and their parts) are re-exported from `ordin_types::domain` unchanged.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ordin_types::domain::{CodingTask, PullRequestRef, PullRequestState, RunOrigin};
use ordin_types::time::Timestamp;
use ordin_types::{
    AgentInstanceId, ApprovalId, CodingTaskId, CrewRunId, FileVersionId, PlaceId, ProjectId,
};
use serde::{Deserialize, Serialize};

use crate::error::GithubError;

/// Settings injected by the program (B7 contract D-4).
#[derive(Debug, Clone)]
pub struct ProjectSettings {
    /// Keyed by `go`, `rust` and `typescript`, each with its one server (PRJ-LSF-1, PRJ-LSF-2). Built
    /// by the program: the pin's version is the profile's `language_servers[]` entry's for the
    /// language, else the build table's, else empty, which accepts any readable version.
    pub language_servers: BTreeMap<String, ApprovedServers>,
    /// `engineering.github.always_approved_kinds[]` (2D-2): the ceiling.
    pub always_approved_kinds: Vec<String>,
    /// The company's GitLab host name (ADR-051), from the profile key `gitlab.host` (2D-2, K10);
    /// "gitlab.com" when the key is absent (SA-CLOSE-01). A host name only: no scheme, port or path.
    pub gitlab_host: String,
    pub profile_version: String,
}

#[derive(Debug, Clone)]
pub struct ApprovedServers {
    pub approved: Vec<ServerPin>,
    pub default: String,
}

#[derive(Debug, Clone)]
pub struct ServerPin {
    pub name: String,
    pub version: String,
}

/// Mine (owned here; implemented by the program over `SetupAssistant::ensure_language_server(language,
/// &pin.name, &pin.version, set_path) -> LanguageServerLaunch`, SetupAssistant.md SET-LSF-2): finds the
/// person's own language server and checks its version. Installs nothing. On failure the `String` is
/// the Setup Assistant's error code.
// spec: ordin-desktop/components/ProjectService#PRJ-LSF-3
#[async_trait::async_trait]
pub trait ServerInstaller: Send + Sync {
    async fn ensure(
        &self,
        language: &str,
        server: &ServerPin,
        set_path: Option<&std::path::Path>,
    ) -> Result<ServerLaunch, String>;

    /// Whether `language`'s toolchain (`go`, `rustup`, `npm`) is on this computer (PRJ-LHC-6,
    /// SetupAssistant.md SET-LSI-2). Answers false when not implemented.
    // spec: ordin-desktop/components/ProjectService#PRJ-LHC-6
    async fn toolchain(&self, _language: &str) -> bool {
        false
    }

    /// Runs `language`'s toolchain to install its helper (SetupAssistant.md SET-LSI-3), each output
    /// line passed to `line`. On failure the `String` is the Setup Assistant's error code.
    async fn install(
        &self,
        _language: &str,
        _line: &(dyn Fn(String) + Send + Sync),
    ) -> Result<(), String> {
        Err("SETUP_LANGUAGE_TOOLCHAIN_MISSING".to_owned())
    }
}

pub struct ServerLaunch {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    /// The version the check read (PRJ-LSF-5, SA-LSF-02).
    // spec: ordin-desktop/components/ProjectService#SA-LSF-02
    pub version: String,
    /// `set_path`, `path` or `own_folder` (PRJ-LSF-5).
    pub source: String,
}

/// Mine: an unjournalled stream to the screens for terminal bytes and LSP messages (terminal content
/// is never journalled, ADR-022). Implemented by the desktop program over the Command Bridge's
/// `ScreenStreams::send(stream, StreamKind::Terminal | StreamKind::Lsp, payload)` and `close`.
pub trait StreamSink: Send + Sync {
    fn send(&self, stream: StreamId, payload: StreamPayload);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StreamId(pub uuid::Uuid);

#[derive(Debug, Clone)]
pub enum StreamPayload {
    TerminalBytes(Vec<u8>),
    Lsp(serde_json::Value),
    Closed { reason: String },
}

// ---- originals in repositories (Push Service; ADR-069) ----

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RepositoryOriginChange {
    pub place_id: PlaceId,
    pub path: String,
    pub branch: String,
    pub commit: String,
    pub author: String,
    pub committed_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ProjectFetchOutcome {
    pub place_id: PlaceId,
    pub branch: String,
    pub commit: String,
    pub checked_at: Timestamp,
    pub changes: Vec<RepositoryOriginChange>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RemoteBranchState {
    pub branch: String,
    pub commit: String,
    pub checked_at: Timestamp,
}

/// Result of the engineer's `push`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PushOutcome {
    pub commit: String,
    pub branch: String,
}

// ---- coding tasks ----

pub struct StartCodingTask {
    pub project_id: ProjectId,
    pub origin: RunOrigin,
    pub agent_instance_id: AgentInstanceId,
    pub request: String,
    pub task_name: String,
    /// Build on an earlier task: the new task continues on that task's feature branch, which must be
    /// in review (PRJ-WFC-1 as amended by PRJ-FBR-14).
    // spec: ordin-desktop/components/ProjectService#PRJ-WFC-1
    // spec: ordin-desktop/components/ProjectService#PRJ-FBR-14
    pub based_on: Option<CodingTaskId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
// spec: ordin-desktop/components/ProjectService#PRJ-FBR-1
pub struct StartedTask {
    /// `waiting` when the repository is busy (PRJ-FBR-3); the run starts when
    /// `subscribe_task_starts` sends its id.
    pub task: CodingTask,
    /// The project's own place, granted to the run's session (MCP-FBR-1).
    pub place_id: PlaceId,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EntryDecision {
    Accept,
    Reject,
    KeepYours,
    UseTheAgents,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DecisionOutcome {
    Applied { file_version_id: FileVersionId },
    Dropped,
    Conflict { yours: String, agents: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
// spec: ordin-desktop/components/ProjectService#PRJ-FBR-1
// spec: ordin-desktop/components/ProjectService#PRJ-FBR-5
pub struct ReviewTask {
    pub task: CodingTask,
    /// The run's branch against its base, one entry per file (PRJ-FBR-5).
    pub files: Vec<BranchFile>,
    pub new_problems: Vec<Problem>,
    /// Files the person also wrote during the run (PRJ-FBR-5).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub both_changed: Vec<String>,
}

/// One file a run's branch changed against its base (PRJ-FBR-1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct BranchFile {
    pub path: String,
    /// `modified`, `new`, `deleted` or `renamed`.
    pub status: String,
    /// Unified diff, at most 1 MiB, else "too large to show here".
    pub diff: String,
}

/// What `merge_run` did (PRJ-FBR-7).
// spec: ordin-desktop/components/ProjectService#PRJ-FBR-7
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Problem {
    pub file: String,
    pub line: u32,
    pub severity: String,
    pub code: Option<String>,
    pub message: String,
}

// ---- git views, IDEs, terminal ----

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct StatusEntry {
    pub path: String,
    /// "modified", "new", "deleted", "renamed", "conflicted".
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CommitSummary {
    pub commit: String,
    pub author: String,
    pub at: Timestamp,
    pub subject: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Ide {
    pub id: String,
    pub name: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct EditorSession {
    pub stream: StreamId,
    pub language: Option<String>,
    pub server_line: String,
    /// The screens ask whether language servers may run on this repository (SA-RECON-11).
    pub asks_to_start_servers: bool,
    /// The opened file's `file://` URI inside the project folder (PRJ-ED-1).
    pub document_uri: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ProjectCheckResult {
    pub command: String,
    pub exit_code: Option<i32>,
    pub output: String,
    pub truncated: bool,
    pub elapsed_ms: u64,
}

// ---- repository hosts in process (`GithubAccess`) ----

/// A secret value: `expose()` is the one accessor; `Debug` prints `GitToken(***)`; never logged or
/// stored.
pub struct GitToken(String);

impl GitToken {
    pub(crate) fn new(token: String) -> GitToken {
        GitToken(token)
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for GitToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GitToken(***)")
    }
}

/// GitHub "x-access-token", GitLab "oauth2".
#[derive(Debug)]
pub struct GitCredential {
    pub username: String,
    pub token: GitToken,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepoPermission {
    None,
    Read,
    Triage,
    Write,
    Maintain,
    Admin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewDecision {
    Pending,
    ChangesRequested,
    Approved,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ReviewComment {
    pub reviewer: String,
    pub body: String,
    pub at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PullRequestView {
    pub number: u64,
    pub state: PullRequestState,
    pub review: ReviewDecision,
    pub change_requests: Vec<ReviewComment>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merge_commit: Option<String>,
    pub head: String,
    pub base: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct BranchReviewRules {
    pub review_required: bool,
    pub code_owner_review_required: bool,
    pub required_approvals: u32,
}

/// Whether a branch requires review, in three answers (ADR-110).
// spec: ordin-desktop/components/ProjectService#ADR-110
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BranchReviewStatus {
    Required {
        required_approvals: u32,
        code_owner_review_required: bool,
    },
    NotRequired,
    /// The person's access does not show whether review is required.
    CannotTell,
}

pub struct OpenPullRequest {
    pub host: String,
    pub repository: String,
    pub head: String,
    pub base: String,
    pub title: String,
    pub body: String,
    pub labels: Vec<String>,
    pub reviewers: Vec<String>,
}

pub struct BranchWithFiles {
    pub host: String,
    pub repository: String,
    pub base: String,
    pub branch: String,
    pub message: String,
    /// (repository path, bytes).
    pub files: Vec<(String, Vec<u8>)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ReviewRequest {
    pub host: String,
    pub repository: String,
    pub number: u64,
    pub head: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewVerdict {
    Approve,
    RequestChanges,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct GithubPerson {
    pub login: String,
    pub name: Option<String>,
    pub email: Option<String>,
}

/// A folder of a remote repository; `folder` is relative to the repository root, empty for the root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RepoFolderRef {
    pub host: String,
    pub repository: String,
    pub folder: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RepoFile {
    pub name: String,
    pub last_changed_by: String,
    pub last_changed_at: Timestamp,
    pub commit: String,
}

/// One trait, owned here and implemented by `ProjectService`, for every in-process call to GitHub
/// and GitLab. This service opens no approval and no external action for these calls: the caller
/// that decided the write records it.
#[async_trait::async_trait]
pub trait GithubAccess: Send + Sync {
    // credentials (Catalogue Service, Push Service: git2 fetch and push of their own clones)
    async fn git_credentials(&self, host: &str) -> Result<GitCredential, GithubError>;
    // repository facts (Catalogue Service, Handover Service)
    async fn repository_permission(
        &self,
        host: &str,
        repository: &str,
    ) -> Result<RepoPermission, GithubError>;
    async fn default_branch(&self, host: &str, repository: &str) -> Result<String, GithubError>;
    async fn commit_verified(
        &self,
        host: &str,
        repository: &str,
        sha: &str,
    ) -> Result<bool, GithubError>;
    async fn branch_review_rules(
        &self,
        host: &str,
        repository: &str,
        branch: &str,
    ) -> Result<BranchReviewRules, GithubError>;
    // pull requests (Catalogue Service, Push Service, Handover Service)
    async fn pull_request(
        &self,
        host: &str,
        repository: &str,
        number: u64,
    ) -> Result<PullRequestView, GithubError>;
    /// Returns the 2C `PullRequestRef` with `state = Open`.
    async fn open_pull_request(&self, req: OpenPullRequest) -> Result<PullRequestRef, GithubError>;
    /// The open or most recent pull request whose head is `head`; `None` when there is none (Push
    /// Service recovery).
    async fn pull_request_for_branch(
        &self,
        host: &str,
        repository: &str,
        head: &str,
    ) -> Result<Option<PullRequestRef>, GithubError>;
    /// Returns the commit.
    async fn create_branch_with_files(&self, req: BranchWithFiles) -> Result<String, GithubError>;
    async fn review_requests(&self, label: &str) -> Result<Vec<ReviewRequest>, GithubError>;
    async fn review(
        &self,
        host: &str,
        repository: &str,
        number: u64,
        verdict: ReviewVerdict,
        body: &str,
    ) -> Result<(), GithubError>;
    /// Returns whether it merged.
    async fn merge(&self, host: &str, repository: &str, number: u64) -> Result<bool, GithubError>;
    async fn close(&self, host: &str, repository: &str, number: u64) -> Result<(), GithubError>;
    /// Deletes `branch` on the host; the caller decides which branch may go.
    // spec: ordin-desktop/components/ProjectService#PRJ-DH-10
    async fn delete_branch(
        &self,
        host: &str,
        repository: &str,
        branch: &str,
    ) -> Result<(), GithubError>;
    async fn reviewers(
        &self,
        host: &str,
        repository: &str,
        query: &str,
    ) -> Result<Vec<GithubPerson>, GithubError>;
    // files on a branch without a local clone (Handover Service; Ordin Host X-15, GitHub and GitLab)
    /// Returns the bytes and the blob sha.
    async fn file_at(
        &self,
        host: &str,
        repository: &str,
        git_ref: &str,
        path: &str,
    ) -> Result<(Vec<u8>, String), GithubError>;
    /// Returns the commit.
    #[allow(clippy::too_many_arguments)]
    async fn update_file(
        &self,
        host: &str,
        repository: &str,
        branch: &str,
        path: &str,
        bytes: Vec<u8>,
        expected_sha: &str,
        message: &str,
    ) -> Result<String, GithubError>;
    async fn list_files(
        &self,
        folder: &RepoFolderRef,
        glob: &str,
    ) -> Result<Vec<RepoFile>, GithubError>;
    /// Returns the bytes and the commit.
    async fn read_file(
        &self,
        folder: &RepoFolderRef,
        name: &str,
    ) -> Result<(Vec<u8>, String), GithubError>;
    async fn file_last_commit(
        &self,
        folder: &RepoFolderRef,
        name: &str,
    ) -> Result<String, GithubError>;
    /// Amendment January 2026 (ADR-110). GitHub and the company's GitLab.
    async fn branch_review_status(
        &self,
        host: &str,
        repository: &str,
        branch: &str,
    ) -> Result<BranchReviewStatus, GithubError>;
}

/// What `remote_branches` found on GitHub (phase 2C W-CL-1).
// spec: ordin-desktop/components/ProjectService#PRJ-CL-3
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RemoteBranches {
    /// `owner/name`.
    pub repository: String,
    pub default_branch: String,
    /// The default first, the rest by byte order; at most `CLONE_BRANCHES_MAX`.
    pub branches: Vec<String>,
    pub truncated: bool,
    /// `CLONE_PARENT_DEFAULT`, in plain form.
    pub default_parent: String,
}

/// One clone, while its progress is kept (phase 2C W-CL-2; UUIDv7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CloneId(pub uuid::Uuid);

/// The state of a clone (phase 2C W-CL-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloneState {
    Running,
    Done,
    Failed,
    Cancelled,
}

/// How far a clone has got (phase 2C W-CL-2). `path` is set only with `Done`, `error` only with
/// `Failed`; the Service API turns `error` into its wire error.
#[derive(Debug, Clone)]
pub struct CloneProgress {
    pub state: CloneState,
    pub received_objects: u64,
    pub total_objects: u64,
    pub received_bytes: u64,
    pub path: Option<String>,
    pub existing: bool,
    pub error: Option<crate::ProjectError>,
}

/// What removing the link of a folder would leave behind (phase 2C W-CL-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CloneRemovalFacts {
    pub downloaded_by_ordin: bool,
    pub uncommitted_files: u32,
    pub unpushed_commits: u32,
    pub stashes: u32,
}

/// The request of `commit_workflow_run` (PRJ-CG-8).
// spec: ordin-desktop/components/ProjectService#PRJ-CG-8
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CommitWorkflowRun {
    pub crew_run_id: CrewRunId,
    pub coding_task_id: CodingTaskId,
    /// The workflow's name, for the branch `workflow/<slug>/<YYYY-MM-DD>`; 1–120 characters.
    pub workflow_name: String,
    /// The workflow version's `commit_when_finishes` (OrdinHost.md OH-WFC-1), read by the Crew Orchestrator.
    pub workflow_commit_on: bool,
}

/// A branch a workflow run committed to (PRJ-CG-4; wire W-CG-5).
// spec: ordin-desktop/components/ProjectService#PRJ-CG-4
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    /// The code of the last refused push (`PROJ_PUSH_DENIED` or `PROJ_PUSH_REFUSED`); cleared by the next push.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
    pub created_at: Timestamp,
}

// spec: ordin-desktop/components/ProjectService#PRJ-CG-4
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowBranchState {
    Waiting,
    PushAsked,
    Pushed,
    BroughtIn,
    Removed,
}

impl WorkflowBranchState {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            WorkflowBranchState::Waiting => "waiting",
            WorkflowBranchState::PushAsked => "push_asked",
            WorkflowBranchState::Pushed => "pushed",
            WorkflowBranchState::BroughtIn => "brought_in",
            WorkflowBranchState::Removed => "removed",
        }
    }
    pub(crate) fn parse(raw: &str) -> Option<Self> {
        Some(match raw {
            "waiting" => WorkflowBranchState::Waiting,
            "push_asked" => WorkflowBranchState::PushAsked,
            "pushed" => WorkflowBranchState::Pushed,
            "brought_in" => WorkflowBranchState::BroughtIn,
            "removed" => WorkflowBranchState::Removed,
            _ => return None,
        })
    }
}

/// The workspace's "Workflows may commit to their own branch in [repository]" switch, read at commit
/// time (WorkspaceService.md WS-CC-3; PRJ-CG-8). The program sets it after it builds the Workspace
/// Service, which is built after this service.
#[async_trait::async_trait]
pub trait WorkflowCommitGate: Send + Sync {
    /// `Err` is any failure to read the switch; the caller reports `PROJ_DATASTORE_UNAVAILABLE`.
    async fn workflow_commit_allowed(
        &self,
        workspace_id: ordin_types::WorkspaceId,
        place_id: PlaceId,
    ) -> Result<bool, String>;
}
