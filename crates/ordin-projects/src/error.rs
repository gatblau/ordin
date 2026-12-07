//! The component's two error types and the codes it owns (ProjectService.md *Error Table*;
//! ErrorHandling.md *Internal Logic* 11).

use ordin_types::{CodedError, RepairAction};

/// Every code the registry gives this crate (its `PROJ_`, `GH_`, `CODE_`, `CSET_`, `GHOP_` and
/// `LANG_` rows), sorted.
pub const ALL_CODES: &[&str] = &[
    "CODE_BASE_INVALID",
    "CODE_BRANCH_INVALID",
    "CODE_COMMIT_INVALID",
    "CODE_REQUEST_INVALID",
    "CSET_DUPLICATE",
    "CSET_HUNK_TOO_LARGE",
    "CSET_UNDECIDED_ENTRIES",
    "GHOP_ABOVE_CEILING",
    "GHOP_DUPLICATE",
    "GH_CONFLICT",
    "GH_FAILED",
    "GH_HOST_NOT_SUPPORTED",
    "GH_NOT_FOUND",
    "GH_RATE_LIMITED",
    "GH_SIGN_IN_NEEDED",
    "GH_UNREACHABLE",
    "LANG_DUPLICATE",
    "LANG_SERVER_NOT_APPROVED",
    "LANG_SETTINGS_INVALID",
    "PROJ_BASE_BRANCH_MISSING",
    "PROJ_BRANCH_EXISTS",
    "PROJ_BRANCH_IN_USE",
    "PROJ_BRANCH_MISMATCH",
    "PROJ_BRANCH_SWITCH_FAILED",
    "PROJ_CHECKS_INVALID",
    "PROJ_CHECK_DENIED",
    "PROJ_CHECK_TIMEOUT",
    "PROJ_CLONE_ADDRESS_INVALID",
    "PROJ_CLONE_BIN_UNAVAILABLE",
    "PROJ_CLONE_BRANCH_GONE",
    "PROJ_CLONE_BUSY",
    "PROJ_CLONE_DISK",
    "PROJ_CLONE_EMPTY",
    "PROJ_CLONE_NOT_DOWNLOADED",
    "PROJ_CLONE_NOT_FOUND",
    "PROJ_CLONE_TARGET_REFUSED",
    "PROJ_CLONE_TARGET_TAKEN",
    "PROJ_CLONE_UNKNOWN",
    "PROJ_DATASTORE_UNAVAILABLE",
    "PROJ_DECISION_INVALID",
    "PROJ_DETACHED_HEAD",
    "PROJ_ENTRY_NOT_FOUND",
    "PROJ_FILES_FAILED",
    "PROJ_GIT_FAILED",
    "PROJ_IDE_NOT_FOUND",
    "PROJ_IDE_START_FAILED",
    "PROJ_LANGUAGE_NOT_OFFERED",
    "PROJ_LSP_METHOD_NOT_ALLOWED",
    "PROJ_LSP_UNAVAILABLE",
    "PROJ_NOTHING_TO_COMMIT",
    "PROJ_NOT_A_REPOSITORY",
    "PROJ_NOT_FOUND",
    "PROJ_ORIGIN_CHANGED",
    "PROJ_PATH_NOT_CHANGED",
    "PROJ_PLACE_ALREADY_OPEN",
    "PROJ_PUSH_DENIED",
    "PROJ_PUSH_REFUSED",
    "PROJ_RATE_LIMITED",
    "PROJ_REMOTE_UNREACHABLE",
    "PROJ_REMOVE_NOT_CONFIRMED",
    "PROJ_RUN_BRANCH_MISSING",
    "PROJ_SERVER_CHECK_FAILED",
    "PROJ_SERVER_INSTALL_FAILED",
    "PROJ_SERVER_NOT_FOUND",
    "PROJ_SERVER_PATH_INVALID",
    "PROJ_SIGN_IN_NEEDED",
    "PROJ_TASK_NOT_FOUND",
    "PROJ_TASK_STATE_INVALID",
    "PROJ_TERMINAL_FAILED",
    "PROJ_TOO_MANY_FOLLOWED",
    "PROJ_UNDECIDED_CHANGES",
    "PROJ_WORKFLOW_BRANCH_NOT_FOUND",
    "PROJ_WORKFLOW_CHECKS_FAILED",
    "PROJ_WORKFLOW_COMMIT_OFF",
    "PROJ_WORKING_COPY_DIRTY",
];

/// Every failure of the Project Service. `Display` is the code alone, except `Invalid`, whose text
/// is its code: no error carries a path, a token or file content.
#[derive(Debug, Clone, thiserror::Error)]
pub enum ProjectError {
    #[error("PROJ_NOT_FOUND")]
    NotFound,
    #[error("PROJ_NOT_A_REPOSITORY")]
    NotARepository,
    #[error("PROJ_PLACE_ALREADY_OPEN")]
    PlaceAlreadyOpen,
    #[error("PROJ_SIGN_IN_NEEDED")]
    SignInNeeded,
    #[error("PROJ_REMOTE_UNREACHABLE")]
    RemoteUnreachable,
    #[error("PROJ_RATE_LIMITED")]
    RateLimited,
    #[error("PROJ_ORIGIN_CHANGED")]
    OriginChanged { remote_commit: String },
    #[error("PROJ_PUSH_REFUSED")]
    PushRefused,
    #[error("PROJ_NOTHING_TO_COMMIT")]
    NothingToCommit,
    #[error("PROJ_UNDECIDED_CHANGES")]
    UndecidedChanges,
    /// A chosen path that is not a change of the working copy, or not confined.
    // spec: ordin-desktop/components/ProjectService#PRJ-CP-1
    #[error("PROJ_PATH_NOT_CHANGED")]
    PathNotChanged,
    #[error("PROJ_BRANCH_EXISTS")]
    BranchExists,
    #[error("PROJ_WORKING_COPY_DIRTY")]
    WorkingCopyDirty,
    #[error("PROJ_TASK_NOT_FOUND")]
    TaskNotFound,
    #[error("PROJ_TASK_STATE_INVALID")]
    TaskStateInvalid,
    /// The repository has no branch checked out (PRJ-FBR-2).
    // spec: ordin-desktop/components/ProjectService#PRJ-FBR-2
    #[error("PROJ_DETACHED_HEAD")]
    DetachedHead,
    /// The feature branch could not be made or checked out; the folder is unchanged (PRJ-FBR-2).
    #[error("PROJ_BRANCH_SWITCH_FAILED")]
    BranchSwitchFailed,
    /// The branch a run started from is gone (PRJ-FBR-7, PRJ-FBR-9).
    // spec: ordin-desktop/components/ProjectService#PRJ-FBR-7
    #[error("PROJ_BASE_BRANCH_MISSING")]
    BaseBranchMissing,
    /// The run's own branch is gone (PRJ-FBR-7).
    #[error("PROJ_RUN_BRANCH_MISSING")]
    RunBranchMissing,
    #[error("PROJ_ENTRY_NOT_FOUND")]
    EntryNotFound,
    #[error("PROJ_DECISION_INVALID")]
    DecisionInvalid,
    #[error("PROJ_CHECK_DENIED")]
    CheckDenied { reason: String },
    #[error("PROJ_CHECK_TIMEOUT")]
    CheckTimeout,
    #[error("PROJ_LSP_UNAVAILABLE")]
    LspUnavailable,
    #[error("PROJ_LSP_METHOD_NOT_ALLOWED")]
    LspMethodNotAllowed,
    #[error("PROJ_SERVER_INSTALL_FAILED")]
    ServerInstallFailed,
    // spec: ordin-desktop/components/ProjectService#PRJ-LSF-3
    #[error("PROJ_SERVER_NOT_FOUND")]
    ServerNotFound,
    #[error("PROJ_SERVER_PATH_INVALID")]
    ServerPathInvalid,
    /// Retryable for an unreadable version, permanent for an untested one (PRJ-LSF-3).
    #[error("PROJ_SERVER_CHECK_FAILED")]
    ServerCheckFailed { retryable: bool },
    // spec: ordin-desktop/components/ProjectService#PRJ-LSF-1
    #[error("PROJ_LANGUAGE_NOT_OFFERED")]
    LanguageNotOffered,
    #[error("PROJ_IDE_NOT_FOUND")]
    IdeNotFound,
    #[error("PROJ_IDE_START_FAILED")]
    IdeStartFailed,
    #[error("PROJ_TERMINAL_FAILED")]
    TerminalFailed,
    #[error("PROJ_GIT_FAILED")]
    GitFailed,
    #[error("PROJ_FILES_FAILED")]
    FilesFailed,
    #[error("PROJ_TOO_MANY_FOLLOWED")]
    TooManyFollowed,
    #[error("PROJ_DATASTORE_UNAVAILABLE")]
    DatastoreUnavailable,
    // spec: ordin-desktop/components/ProjectService#PRJ-CL-4
    // spec: ordin-desktop/components/ProjectService#PRJ-CL-5
    // spec: ordin-desktop/components/ProjectService#PRJ-CL-6
    // spec: ordin-desktop/components/ProjectService#PRJ-CL-9
    #[error("PROJ_CLONE_ADDRESS_INVALID")]
    CloneAddressInvalid,
    #[error("PROJ_CLONE_NOT_FOUND")]
    CloneNotFound,
    #[error("PROJ_CLONE_EMPTY")]
    CloneEmpty,
    #[error("PROJ_CLONE_BRANCH_GONE")]
    CloneBranchGone,
    #[error("PROJ_CLONE_TARGET_TAKEN")]
    CloneTargetTaken,
    #[error("PROJ_CLONE_TARGET_REFUSED")]
    CloneTargetRefused,
    #[error("PROJ_CLONE_DISK")]
    CloneDisk,
    #[error("PROJ_CLONE_BUSY")]
    CloneBusy,
    #[error("PROJ_CLONE_UNKNOWN")]
    CloneUnknown,
    #[error("PROJ_CLONE_NOT_DOWNLOADED")]
    CloneNotDownloaded,
    #[error("PROJ_CLONE_BIN_UNAVAILABLE")]
    CloneBinUnavailable,
    /// PRJ-WFC-3, PRJ-CG-8: the workflow's or the workspace's switch is off.
    #[error("PROJ_WORKFLOW_COMMIT_OFF")]
    WorkflowCommitOff,
    /// PRJ-WFC-4: a check command failed before a workflow commit.
    #[error("PROJ_WORKFLOW_CHECKS_FAILED")]
    WorkflowChecksFailed { check: String },
    /// PRJ-CG-6: the person rejected the push card.
    #[error("PROJ_PUSH_DENIED")]
    PushDenied,
    /// PRJ-CG-5 to PRJ-CG-7: no such workflow branch, or it was brought in or removed.
    #[error("PROJ_WORKFLOW_BRANCH_NOT_FOUND")]
    WorkflowBranchNotFound,
    /// PRJ-CG-7: remove sent without confirmation.
    #[error("PROJ_REMOVE_NOT_CONFIRMED")]
    RemoveNotConfirmed,
    /// PRJ-CG-7: the engineer's working copy has the branch checked out.
    #[error("PROJ_BRANCH_IN_USE")]
    BranchInUse,
    /// `CODE_*`, `CSET_*`, `GHOP_*`, `LANG_*`, `PROJ_CHECKS_INVALID`, `PROJ_BRANCH_MISMATCH`.
    #[error("{0}")]
    Invalid(&'static str),
}

impl ProjectError {
    /// The registry code.
    pub fn code(&self) -> &'static str {
        match self {
            ProjectError::NotFound => "PROJ_NOT_FOUND",
            ProjectError::NotARepository => "PROJ_NOT_A_REPOSITORY",
            ProjectError::PlaceAlreadyOpen => "PROJ_PLACE_ALREADY_OPEN",
            ProjectError::SignInNeeded => "PROJ_SIGN_IN_NEEDED",
            ProjectError::RemoteUnreachable => "PROJ_REMOTE_UNREACHABLE",
            ProjectError::RateLimited => "PROJ_RATE_LIMITED",
            ProjectError::OriginChanged { .. } => "PROJ_ORIGIN_CHANGED",
            ProjectError::PushRefused => "PROJ_PUSH_REFUSED",
            ProjectError::NothingToCommit => "PROJ_NOTHING_TO_COMMIT",
            ProjectError::UndecidedChanges => "PROJ_UNDECIDED_CHANGES",
            ProjectError::PathNotChanged => "PROJ_PATH_NOT_CHANGED",
            ProjectError::BranchExists => "PROJ_BRANCH_EXISTS",
            ProjectError::WorkingCopyDirty => "PROJ_WORKING_COPY_DIRTY",
            ProjectError::TaskNotFound => "PROJ_TASK_NOT_FOUND",
            ProjectError::TaskStateInvalid => "PROJ_TASK_STATE_INVALID",
            ProjectError::DetachedHead => "PROJ_DETACHED_HEAD",
            ProjectError::BranchSwitchFailed => "PROJ_BRANCH_SWITCH_FAILED",
            ProjectError::BaseBranchMissing => "PROJ_BASE_BRANCH_MISSING",
            ProjectError::RunBranchMissing => "PROJ_RUN_BRANCH_MISSING",
            ProjectError::EntryNotFound => "PROJ_ENTRY_NOT_FOUND",
            ProjectError::DecisionInvalid => "PROJ_DECISION_INVALID",
            ProjectError::CheckDenied { .. } => "PROJ_CHECK_DENIED",
            ProjectError::CheckTimeout => "PROJ_CHECK_TIMEOUT",
            ProjectError::LspUnavailable => "PROJ_LSP_UNAVAILABLE",
            ProjectError::LspMethodNotAllowed => "PROJ_LSP_METHOD_NOT_ALLOWED",
            ProjectError::ServerInstallFailed => "PROJ_SERVER_INSTALL_FAILED",
            ProjectError::ServerNotFound => "PROJ_SERVER_NOT_FOUND",
            ProjectError::ServerPathInvalid => "PROJ_SERVER_PATH_INVALID",
            ProjectError::ServerCheckFailed { .. } => "PROJ_SERVER_CHECK_FAILED",
            ProjectError::LanguageNotOffered => "PROJ_LANGUAGE_NOT_OFFERED",
            ProjectError::IdeNotFound => "PROJ_IDE_NOT_FOUND",
            ProjectError::IdeStartFailed => "PROJ_IDE_START_FAILED",
            ProjectError::TerminalFailed => "PROJ_TERMINAL_FAILED",
            ProjectError::GitFailed => "PROJ_GIT_FAILED",
            ProjectError::FilesFailed => "PROJ_FILES_FAILED",
            ProjectError::TooManyFollowed => "PROJ_TOO_MANY_FOLLOWED",
            ProjectError::DatastoreUnavailable => "PROJ_DATASTORE_UNAVAILABLE",
            ProjectError::CloneAddressInvalid => "PROJ_CLONE_ADDRESS_INVALID",
            ProjectError::CloneNotFound => "PROJ_CLONE_NOT_FOUND",
            ProjectError::CloneEmpty => "PROJ_CLONE_EMPTY",
            ProjectError::CloneBranchGone => "PROJ_CLONE_BRANCH_GONE",
            ProjectError::CloneTargetTaken => "PROJ_CLONE_TARGET_TAKEN",
            ProjectError::CloneTargetRefused => "PROJ_CLONE_TARGET_REFUSED",
            ProjectError::CloneDisk => "PROJ_CLONE_DISK",
            ProjectError::CloneBusy => "PROJ_CLONE_BUSY",
            ProjectError::CloneUnknown => "PROJ_CLONE_UNKNOWN",
            ProjectError::CloneNotDownloaded => "PROJ_CLONE_NOT_DOWNLOADED",
            ProjectError::CloneBinUnavailable => "PROJ_CLONE_BIN_UNAVAILABLE",
            ProjectError::WorkflowCommitOff => "PROJ_WORKFLOW_COMMIT_OFF",
            ProjectError::WorkflowChecksFailed { .. } => "PROJ_WORKFLOW_CHECKS_FAILED",
            ProjectError::PushDenied => "PROJ_PUSH_DENIED",
            ProjectError::WorkflowBranchNotFound => "PROJ_WORKFLOW_BRANCH_NOT_FOUND",
            ProjectError::RemoveNotConfirmed => "PROJ_REMOVE_NOT_CONFIRMED",
            ProjectError::BranchInUse => "PROJ_BRANCH_IN_USE",
            ProjectError::Invalid(code) => code,
        }
    }

    /// The Error Table's status column: true for `Err(retryable)`.
    pub fn retryable(&self) -> bool {
        matches!(
            self,
            ProjectError::RemoteUnreachable
                | ProjectError::RateLimited
                | ProjectError::PushRefused
                | ProjectError::BranchSwitchFailed
                | ProjectError::LspUnavailable
                | ProjectError::ServerInstallFailed
                | ProjectError::IdeStartFailed
                | ProjectError::TerminalFailed
                | ProjectError::FilesFailed
                | ProjectError::DatastoreUnavailable
                | ProjectError::CloneBusy
                | ProjectError::ServerCheckFailed { retryable: true }
        )
    }
}

impl CodedError for ProjectError {
    fn code(&self) -> &'static str {
        ProjectError::code(self)
    }

    fn retryable(&self) -> bool {
        ProjectError::retryable(self)
    }

    /// The `action` column of the Error Table.
    fn repair(&self) -> Option<RepairAction> {
        match self {
            ProjectError::SignInNeeded => Some(RepairAction::SignInAgain),
            ProjectError::RemoteUnreachable
            | ProjectError::PushRefused
            | ProjectError::BranchSwitchFailed
            | ProjectError::IdeStartFailed
            | ProjectError::TerminalFailed
            | ProjectError::FilesFailed
            | ProjectError::DatastoreUnavailable
            | ProjectError::ServerCheckFailed { retryable: true } => Some(RepairAction::TryAgain),
            ProjectError::ServerInstallFailed | ProjectError::GitFailed => None,
            _ => None,
        }
    }
}

/// Any statement failure on this module's tables is `PROJ_DATASTORE_UNAVAILABLE`.
impl From<sqlx::Error> for ProjectError {
    fn from(error: sqlx::Error) -> Self {
        let class = match &error {
            sqlx::Error::Database(_) => "database",
            sqlx::Error::PoolClosed | sqlx::Error::PoolTimedOut => "pool",
            sqlx::Error::Io(_) => "io",
            _ => "other",
        };
        tracing::warn!(
            component = crate::log::COMPONENT,
            error_class = class,
            "datastore_failed"
        );
        ProjectError::DatastoreUnavailable
    }
}

/// The failures of [`crate::GithubAccess`].
#[derive(Debug, Clone, thiserror::Error)]
pub enum GithubError {
    #[error("GH_SIGN_IN_NEEDED")]
    SignInNeeded,
    /// Not found or no access.
    #[error("GH_NOT_FOUND")]
    NotFound,
    #[error("GH_RATE_LIMITED")]
    RateLimited { retry_after_s: u32 },
    #[error("GH_UNREACHABLE")]
    Unreachable,
    /// `update_file` with a stale sha, or a branch that already exists.
    #[error("GH_CONFLICT")]
    Conflict { current_sha: String },
    /// A host that is neither GitHub nor the company's GitLab.
    #[error("GH_HOST_NOT_SUPPORTED")]
    HostNotSupported,
    /// The tool's first error line, no token.
    #[error("GH_FAILED")]
    Other(String),
}

impl GithubError {
    /// The registry code.
    pub fn code(&self) -> &'static str {
        match self {
            GithubError::SignInNeeded => "GH_SIGN_IN_NEEDED",
            GithubError::NotFound => "GH_NOT_FOUND",
            GithubError::RateLimited { .. } => "GH_RATE_LIMITED",
            GithubError::Unreachable => "GH_UNREACHABLE",
            GithubError::Conflict { .. } => "GH_CONFLICT",
            GithubError::HostNotSupported => "GH_HOST_NOT_SUPPORTED",
            GithubError::Other(_) => "GH_FAILED",
        }
    }

    /// The Error Table's status column: true for `Err(retryable)`.
    pub fn retryable(&self) -> bool {
        matches!(
            self,
            GithubError::RateLimited { .. } | GithubError::Unreachable
        )
    }
}

impl CodedError for GithubError {
    fn code(&self) -> &'static str {
        GithubError::code(self)
    }

    fn retryable(&self) -> bool {
        GithubError::retryable(self)
    }

    /// The `action` column of the Error Table.
    fn repair(&self) -> Option<RepairAction> {
        match self {
            GithubError::SignInNeeded => Some(RepairAction::SignInAgain),
            GithubError::RateLimited { .. } | GithubError::Unreachable => {
                Some(RepairAction::TryAgain)
            }
            GithubError::Other(_) => None,
            GithubError::NotFound
            | GithubError::Conflict { .. }
            | GithubError::HostNotSupported => None,
        }
    }
}

/// A file-service failure is `PROJ_FILES_FAILED`; the file code goes to the log only.
pub(crate) fn file_failed(error: ordin_files::FileError) -> ProjectError {
    tracing::warn!(
        component = crate::log::COMPONENT,
        code = error.code(),
        "files_failed"
    );
    ProjectError::FilesFailed
}
