//! X1: one test per row of the Error Table. Each provokes the condition and asserts the code, the
//! retryability and, where the row states one, the repair action. The rows of `GithubAccess` are
//! in `hosts.rs`; `git.rs` holds the unit test of the rate-limit reading.

use std::time::Duration;

use ordin_types::{CodedError, RepairAction, RunId};
use serde_json::json;

use super::support::{change_two_places, fixture, fixture_with, sh, start_request, write, NOBODY};
use crate::error::ProjectError;
use crate::service::lock;
use crate::{ChangeSetEntryId, ChangeSetId, CodingTaskId, CommandOrigin, EntryDecision, ProjectId};

fn assert_row(error: &ProjectError, code: &str, retryable: bool, repair: Option<RepairAction>) {
    assert_eq!(error.code(), code);
    assert_eq!(error.to_string(), code);
    assert_eq!(error.retryable(), retryable, "{code}");
    assert_eq!(CodedError::retryable(error), retryable, "{code}");
    assert_eq!(CodedError::code(error), code);
    assert_eq!(CodedError::repair(error), repair, "{code}");
}

#[tokio::test]
async fn proj_not_found_for_an_unknown_project_id() {
    let f = fixture().await;
    let error = f.service.project(ProjectId::new()).await.unwrap_err();
    assert_row(&error, "PROJ_NOT_FOUND", false, None);
}

#[tokio::test]
async fn proj_not_a_repository_for_a_git_action_on_a_plain_folder() {
    let f = fixture().await;
    let folder = f.dir.0.join("plain");
    std::fs::create_dir_all(&folder).unwrap();
    let place = f.place(&folder).await;
    let project = f.service.open_project(place, f.workspace).await.unwrap();
    let error = f.service.status(project.id).await.unwrap_err();
    assert_row(&error, "PROJ_NOT_A_REPOSITORY", false, None);
}

#[tokio::test]
async fn proj_place_already_open_when_the_place_is_a_project() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let error = f
        .service
        .open_project(project.place_id, f.workspace)
        .await
        .unwrap_err();
    assert_row(&error, "PROJ_PLACE_ALREADY_OPEN", false, None);
}

#[tokio::test]
async fn proj_sign_in_needed_with_no_sign_in() {
    let f = fixture_with(NOBODY).await;
    let (project, folder) = f.project().await;
    let repo = git2::Repository::open(&folder).unwrap();
    repo.remote("origin", "https://github.com/acme/portal.git")
        .unwrap();
    let error = f.service.push(project.id, None).await.unwrap_err();
    assert_row(
        &error,
        "PROJ_SIGN_IN_NEEDED",
        false,
        Some(RepairAction::SignInAgain),
    );
}

#[tokio::test]
async fn proj_remote_unreachable_for_an_unsupported_host_and_an_ssh_remote() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let repo = git2::Repository::open(&folder).unwrap();
    repo.remote("origin", "https://git.example.org/acme/portal.git")
        .unwrap();
    let error = f.service.push(project.id, None).await.unwrap_err();
    assert_row(
        &error,
        "PROJ_REMOTE_UNREACHABLE",
        true,
        Some(RepairAction::TryAgain),
    );
    // A GitHub SSH address is GitHub (SA-CLOSE-01, amended January 2026; user decision; Approved by
    // the user January 2026); with no key chosen it needs a sign-in (PROJ-SSH-1). Any other SSH
    // address is still unreachable.
    repo.remote_set_url("origin", "git@github.com:acme/portal.git")
        .unwrap();
    let error = f.service.push(project.id, None).await.unwrap_err();
    assert_eq!(error.code(), "PROJ_SIGN_IN_NEEDED");
    repo.remote_set_url("origin", "git@git.example.org:acme/portal.git")
        .unwrap();
    let error = f.service.push(project.id, None).await.unwrap_err();
    assert_eq!(error.code(), "PROJ_REMOTE_UNREACHABLE");
    repo.remote_delete("origin").unwrap();
    let error = f.service.push(project.id, None).await.unwrap_err();
    assert_eq!(error.code(), "PROJ_REMOTE_UNREACHABLE");
}

#[test]
fn proj_rate_limited_is_retryable_with_no_action() {
    assert_row(&ProjectError::RateLimited, "PROJ_RATE_LIMITED", true, None);
}

/// No step of Internal Logic raises this code since ruling R12 moved the commits to Git
/// originals into the Push Service; the row is checked on the value.
#[test]
fn proj_origin_changed_is_permanent_for_this_push() {
    let error = ProjectError::OriginChanged {
        remote_commit: "b".repeat(40),
    };
    assert_row(&error, "PROJ_ORIGIN_CHANGED", false, None);
}

#[tokio::test]
async fn proj_nothing_to_commit() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let error = f
        .service
        .commit(project.id, "Nothing", None, None)
        .await
        .unwrap_err();
    assert_row(&error, "PROJ_NOTHING_TO_COMMIT", false, None);
}

#[tokio::test]
async fn proj_branch_exists_when_the_name_is_taken() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let error = f
        .service
        .create_branch(project.id, "main")
        .await
        .unwrap_err();
    assert_row(&error, "PROJ_BRANCH_EXISTS", false, None);
}

#[tokio::test]
async fn proj_working_copy_dirty_when_a_switch_would_overwrite() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    f.service.create_branch(project.id, "other").await.unwrap();
    f.service.switch_branch(project.id, "other").await.unwrap();
    write(&folder, "README.md", "on other\n");
    f.service
        .commit(project.id, "On other", None, None)
        .await
        .unwrap();
    f.service.switch_branch(project.id, "main").await.unwrap();
    write(&folder, "README.md", "uncommitted\n");
    let error = f
        .service
        .switch_branch(project.id, "other")
        .await
        .unwrap_err();
    assert_row(&error, "PROJ_WORKING_COPY_DIRTY", false, None);
    assert_eq!(super::support::read(&folder, "README.md"), "uncommitted\n");
}

#[tokio::test]
async fn proj_task_not_found_and_task_state_invalid() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let error = f
        .service
        .end_coding_run(crate::CodingTaskId::new(), RunId::new())
        .await
        .unwrap_err();
    assert_row(&error, "PROJ_TASK_NOT_FOUND", false, None);
    let started = f.start_task(&project, "once").await;
    change_two_places(&f.worktree(&started.task).await);
    f.service
        .end_coding_run(started.task.id, RunId::new())
        .await
        .unwrap();
    let error = f
        .service
        .end_coding_run(started.task.id, RunId::new())
        .await
        .unwrap_err();
    assert_row(&error, "PROJ_TASK_STATE_INVALID", false, None);
}

#[tokio::test]
async fn proj_check_denied_by_the_rules() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let error = f
        .service
        .run_check(project.id, None, "rm -rf /", CommandOrigin::Person)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PROJ_CHECK_DENIED");
    assert!(!error.retryable());
    assert_eq!(CodedError::repair(&error), None);
}

#[tokio::test]
async fn proj_check_timeout_when_the_check_runs_too_long() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    lock(&f.service.tunables).check_timeout = Duration::from_millis(200);
    f.service
        .set_check_commands(project.id, vec![sh::SLOW.to_owned()])
        .await
        .unwrap();
    let started = std::time::Instant::now();
    let error = f
        .service
        .run_check(project.id, None, sh::SLOW, CommandOrigin::Person)
        .await
        .unwrap_err();
    assert_row(&error, "PROJ_CHECK_TIMEOUT", false, None);
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[tokio::test]
async fn proj_lsp_unavailable_for_a_language_off_failed_or_not_confirmed() {
    let f = fixture().await;
    f.service.reconcile_settings().await.unwrap();
    let (project, folder) = f.project().await;
    let error = f
        .service
        .instance(
            crate::lsp::InstanceKey::Editor(project.id, "java".to_owned()),
            &folder,
            "java",
        )
        .await
        .err()
        .unwrap();
    assert_row(&error, "PROJ_LSP_UNAVAILABLE", true, None);
    f.service
        .configure_language("go", None, false, json!({}))
        .await
        .unwrap();
    let off = f
        .service
        .instance(
            crate::lsp::InstanceKey::Editor(project.id, "go".to_owned()),
            &folder,
            "go",
        )
        .await
        .err()
        .unwrap();
    assert_eq!(off.code(), "PROJ_LSP_UNAVAILABLE");
}

#[tokio::test]
async fn proj_lsp_method_not_allowed_outside_the_list() {
    let f = fixture().await;
    let error = f
        .service
        .lsp_send(
            crate::StreamId(uuid::Uuid::now_v7()),
            json!({"method": "workspace/applyEdit"}),
        )
        .await
        .unwrap_err();
    assert_row(&error, "PROJ_LSP_METHOD_NOT_ALLOWED", false, None);
}

/// PRJ-LSF-3: each Setup Assistant code maps to its row; the editor line says there is no server
/// and nothing starts. `PROJ_SERVER_INSTALL_FAILED` is no longer produced.
// spec: ordin-desktop/components/ProjectService#PRJ-LSF-3
#[tokio::test]
async fn proj_server_rows_follow_the_setup_assistant_s_code() {
    let f = fixture().await;
    f.service.reconcile_settings().await.unwrap();
    let (project, _) = f.project().await;
    let stand_in = f.installer.program.lock().unwrap().clone();
    for (code, expected, retryable, action) in [
        (
            "SETUP_LANGUAGE_SERVER_NOT_FOUND",
            "PROJ_SERVER_NOT_FOUND",
            false,
            None,
        ),
        (
            "SETUP_LANGUAGE_SERVER_PATH_INVALID",
            "PROJ_SERVER_PATH_INVALID",
            false,
            None,
        ),
        (
            "SETUP_LANGUAGE_SERVER_UNTESTED",
            "PROJ_SERVER_CHECK_FAILED",
            false,
            None,
        ),
        (
            "SETUP_LANGUAGE_SERVER_CHECK_FAILED",
            "PROJ_SERVER_CHECK_FAILED",
            true,
            Some(RepairAction::TryAgain),
        ),
        (
            "SETUP_LANGUAGE_SERVER_NOT_APPROVED",
            "PROJ_LANGUAGE_NOT_OFFERED",
            false,
            None,
        ),
    ] {
        *f.installer.program.lock().unwrap() = stand_in.clone();
        f.service.editor_open(project.id, "a.go").await.unwrap();
        *f.installer.program.lock().unwrap() = None;
        *f.installer.refusal.lock().unwrap() = code.to_owned();
        let error = f.service.restart_language_server("go").await.unwrap_err();
        assert_row(&error, expected, retryable, action);
        let session = f.service.editor_open(project.id, "b.go").await.unwrap();
        assert_eq!(
            session.server_line, "highlighted · no language server",
            "{code}"
        );
    }
}

#[tokio::test]
async fn proj_ide_not_found_and_ide_start_failed() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let error = f
        .service
        .open_in_ide(project.id, "no-such-ide", None)
        .await
        .unwrap_err();
    assert_row(&error, "PROJ_IDE_NOT_FOUND", false, None);
    assert_eq!(
        f.service
            .set_ide_enabled("no-such-ide", false)
            .await
            .unwrap_err()
            .code(),
        "PROJ_IDE_NOT_FOUND"
    );
    assert_row(
        &ProjectError::IdeStartFailed,
        "PROJ_IDE_START_FAILED",
        true,
        Some(RepairAction::TryAgain),
    );
}

#[tokio::test]
async fn proj_terminal_failed_when_the_shell_cannot_start() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    lock(&f.service.tunables).shell = Some("/no/such/shell".to_owned());
    let error = f
        .service
        .terminal_open(project.id, 80, 24)
        .await
        .unwrap_err();
    assert_row(
        &error,
        "PROJ_TERMINAL_FAILED",
        true,
        Some(RepairAction::TryAgain),
    );
    let gone = crate::StreamId(uuid::Uuid::now_v7());
    assert_eq!(
        f.service
            .terminal_input(gone, vec![1])
            .await
            .unwrap_err()
            .code(),
        "PROJ_TERMINAL_FAILED"
    );
    assert_eq!(
        f.service
            .terminal_resize(gone, 80, 24)
            .await
            .unwrap_err()
            .code(),
        "PROJ_TERMINAL_FAILED"
    );
}

#[tokio::test]
async fn proj_git_failed_for_any_other_git_error() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let error = f
        .service
        .switch_branch(project.id, "no-such-branch")
        .await
        .unwrap_err();
    assert_row(&error, "PROJ_GIT_FAILED", false, None);
    let read = f
        .service
        .read_at_commit(project.place_id, &"0".repeat(40), "README.md")
        .await
        .unwrap_err();
    assert_eq!(read.code(), "PROJ_GIT_FAILED");
}

#[tokio::test]
async fn proj_files_failed_when_the_file_service_refuses() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let stale = crate::Sha256Hex("0".repeat(64));
    let error = f
        .service
        .save_file(project.id, "README.md", "new\n".to_owned(), Some(stale))
        .await
        .unwrap_err();
    assert_row(
        &error,
        "PROJ_FILES_FAILED",
        true,
        Some(RepairAction::TryAgain),
    );
    assert_eq!(super::support::read(&folder, "README.md"), "hello\n");
}

#[tokio::test]
async fn proj_too_many_followed_above_twenty_repositories() {
    let f = fixture().await;
    for _ in 0..crate::MAX_FOLLOWED_REPOSITORIES {
        f.service
            .follow_original(crate::PlaceId::new(), "rates.md", "main")
            .await
            .unwrap();
    }
    let known = crate::store::followed_branches(&f.service.pool)
        .await
        .unwrap();
    let error = f
        .service
        .follow_original(crate::PlaceId::new(), "rates.md", "main")
        .await
        .unwrap_err();
    assert_row(&error, "PROJ_TOO_MANY_FOLLOWED", false, None);
    // Another path of a repository already followed is no new repository.
    f.service
        .follow_original(known[0].place_id, "other.md", "main")
        .await
        .unwrap();
}

#[tokio::test]
async fn proj_datastore_unavailable_when_the_tables_cannot_be_reached() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    f.service.pool.close().await;
    let error = f.service.project(project.id).await.unwrap_err();
    assert_row(
        &error,
        "PROJ_DATASTORE_UNAVAILABLE",
        true,
        Some(RepairAction::TryAgain),
    );
}

// ---- the 2C rules (one row, a code each)

#[tokio::test]
async fn code_request_invalid_outside_its_length() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let mut request = start_request(&project, "x");
    request.request = String::new();
    let empty = f.service.start_coding_task(request).await.unwrap_err();
    assert_row(&empty, "CODE_REQUEST_INVALID", false, None);
    let mut request = start_request(&project, "x");
    request.request = "x".repeat(4001);
    let long = f.service.start_coding_task(request).await.unwrap_err();
    assert_eq!(long.code(), "CODE_REQUEST_INVALID");
}

#[tokio::test]
async fn code_branch_invalid_when_no_name_can_be_made() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let name = "x".repeat(100);
    f.start_task(&project, &name).await;
    // `-2` takes the slug past 100 characters.
    let error = f
        .service
        .start_coding_task(start_request(&project, &name))
        .await
        .unwrap_err();
    assert_row(&error, "CODE_BRANCH_INVALID", false, None);
    let empty = f
        .service
        .start_coding_task(start_request(&project, ""))
        .await
        .unwrap_err();
    assert_eq!(empty.code(), "CODE_BRANCH_INVALID");
}

#[tokio::test]
async fn code_commit_invalid_when_the_base_is_not_forty_hex() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let started = f.start_task(&project, "good").await;
    let mut task = started.task.clone();
    task.id = crate::CodingTaskId::new();
    task.base_commit = "not-a-commit".to_owned();
    let error = crate::store::insert_task(&f.service.pool, &task)
        .await
        .unwrap_err();
    assert_row(&error, "CODE_COMMIT_INVALID", false, None);
}

#[tokio::test]
async fn ghop_duplicate_for_a_second_row_of_a_kind() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let rows = f.service.git_host_settings(project.id).await.unwrap();
    let mut second = rows[0].clone();
    second.id = ordin_types::GithubOperationSettingId::new();
    let error = crate::store::insert_setting(&f.service.pool, &second)
        .await
        .unwrap_err();
    assert_row(&error, "GHOP_DUPLICATE", false, None);
}

#[tokio::test]
async fn ghop_above_ceiling_for_a_kind_the_company_requires() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let error = f
        .service
        .set_git_host_approval(project.id, "merge", false)
        .await
        .unwrap_err();
    assert_row(&error, "GHOP_ABOVE_CEILING", false, None);
}

#[tokio::test]
async fn lang_duplicate_for_a_second_plug_in_of_a_language() {
    let f = fixture().await;
    f.service.reconcile_settings().await.unwrap();
    let mut second = crate::store::plugin(&f.service.pool, "go")
        .await
        .unwrap()
        .unwrap();
    second.id = ordin_types::LanguagePluginId::new();
    let error = crate::store::insert_plugin(&f.service.pool, &second)
        .await
        .unwrap_err();
    assert_row(&error, "LANG_DUPLICATE", false, None);
}

#[tokio::test]
async fn lang_server_not_approved_for_a_server_off_the_list() {
    let f = fixture().await;
    f.service.reconcile_settings().await.unwrap();
    let error = f
        .service
        .configure_language("go", Some("rogue".to_owned()), true, json!({}))
        .await
        .unwrap_err();
    assert_row(&error, "LANG_SERVER_NOT_APPROVED", false, None);
    let unknown = f
        .service
        .configure_language("cobol", None, true, json!({}))
        .await
        .unwrap_err();
    // A language Ordin does not offer (PRJ-LSF-1).
    assert_eq!(unknown.code(), "PROJ_LANGUAGE_NOT_OFFERED");
}

#[tokio::test]
async fn lang_settings_invalid_over_sixty_four_kib_or_not_an_object() {
    let f = fixture().await;
    f.service.reconcile_settings().await.unwrap();
    let big = json!({"a": "x".repeat(crate::MAX_SERVER_SETTINGS_BYTES)});
    let error = f
        .service
        .configure_language("go", None, true, big)
        .await
        .unwrap_err();
    assert_row(&error, "LANG_SETTINGS_INVALID", false, None);
}

#[tokio::test]
async fn proj_checks_invalid_past_the_limits() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let error = f
        .service
        .set_check_commands(project.id, vec!["x".repeat(1001)])
        .await
        .unwrap_err();
    assert_row(&error, "PROJ_CHECKS_INVALID", false, None);
}

#[tokio::test]
async fn proj_branch_mismatch_when_the_branch_and_the_repository_flag_disagree() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let mut row = crate::store::project(&f.service.pool, project.id)
        .await
        .unwrap()
        .unwrap();
    row.project.id = ProjectId::new();
    row.project.is_git_repository = false;
    let error = crate::store::insert_project(&f.service.pool, &row)
        .await
        .unwrap_err();
    assert_row(&error, "PROJ_BRANCH_MISMATCH", false, None);
    let reopened = crate::store::reopen_project(
        &f.service.pool,
        project.id,
        true,
        None,
        crate::Timestamp::now(),
    )
    .await
    .unwrap_err();
    assert_eq!(reopened.code(), "PROJ_BRANCH_MISMATCH");
}

#[test]
fn every_code_of_the_enum_is_in_all_codes() {
    use ProjectError::*;
    let values = [
        NotFound,
        NotARepository,
        PlaceAlreadyOpen,
        SignInNeeded,
        RemoteUnreachable,
        RateLimited,
        PushRefused,
        NothingToCommit,
        UndecidedChanges,
        BranchExists,
        WorkingCopyDirty,
        TaskNotFound,
        TaskStateInvalid,
        DetachedHead,
        BranchSwitchFailed,
        BaseBranchMissing,
        RunBranchMissing,
        PathNotChanged,
        EntryNotFound,
        DecisionInvalid,
        CheckTimeout,
        LspUnavailable,
        LspMethodNotAllowed,
        ServerInstallFailed,
        ServerNotFound,
        ServerPathInvalid,
        ServerCheckFailed { retryable: true },
        ServerCheckFailed { retryable: false },
        LanguageNotOffered,
        IdeNotFound,
        IdeStartFailed,
        TerminalFailed,
        GitFailed,
        FilesFailed,
        TooManyFollowed,
        DatastoreUnavailable,
    ];
    for value in values {
        assert!(crate::ALL_CODES.contains(&value.code()), "{value}");
    }
}

/// PRJ-CL error rows: code, retryability and no repair action. Each is also provoked in `clone.rs`,
/// except `PROJ_CLONE_DISK`, which needs a full or read-only disk.
// spec: ordin-desktop/components/ProjectService#PRJ-CL-5
#[test]
fn proj_clone_rows_have_their_code_and_retryability() {
    let rows = [
        (
            ProjectError::CloneAddressInvalid,
            "PROJ_CLONE_ADDRESS_INVALID",
            false,
        ),
        (ProjectError::CloneNotFound, "PROJ_CLONE_NOT_FOUND", false),
        (ProjectError::CloneEmpty, "PROJ_CLONE_EMPTY", false),
        (
            ProjectError::CloneBranchGone,
            "PROJ_CLONE_BRANCH_GONE",
            false,
        ),
        (
            ProjectError::CloneTargetTaken,
            "PROJ_CLONE_TARGET_TAKEN",
            false,
        ),
        (
            ProjectError::CloneTargetRefused,
            "PROJ_CLONE_TARGET_REFUSED",
            false,
        ),
        (ProjectError::CloneDisk, "PROJ_CLONE_DISK", false),
        (ProjectError::CloneBusy, "PROJ_CLONE_BUSY", true),
        (ProjectError::CloneUnknown, "PROJ_CLONE_UNKNOWN", false),
        (
            ProjectError::CloneNotDownloaded,
            "PROJ_CLONE_NOT_DOWNLOADED",
            false,
        ),
        (
            ProjectError::CloneBinUnavailable,
            "PROJ_CLONE_BIN_UNAVAILABLE",
            false,
        ),
    ];
    for (error, code, retryable) in rows {
        assert_row(&error, code, retryable, None);
        assert!(crate::ALL_CODES.contains(&code), "{code}");
    }
}

/// A change set an earlier version stored for `task`, its entries pending: new runs store none
/// (ADR-136), so the rows that still guard one are provoked through such data.
pub(super) async fn legacy_change_set(
    f: &super::support::Fixture,
    task: CodingTaskId,
    project: ProjectId,
    entries: &[(&str, &str)],
) -> (ChangeSetId, Vec<ChangeSetEntryId>) {
    let set = ChangeSetId::new();
    sqlx::query(
        "INSERT INTO change_sets (id, coding_task_id, run_id, project_id, state, created_at) \
         VALUES (?1, ?2, ?3, ?4, 'in_review', ?5)",
    )
    .bind(set.to_string())
    .bind(task.to_string())
    .bind(RunId::new().to_string())
    .bind(project.to_string())
    .bind(crate::Timestamp::now().to_string())
    .execute(&f.service.pool)
    .await
    .unwrap();
    let mut ids = Vec::new();
    for (position, (file, hunk)) in entries.iter().enumerate() {
        let id = ChangeSetEntryId::new();
        sqlx::query(
            "INSERT INTO change_set_entries (id, change_set_id, position, file, hunk, state) \
             VALUES (?1, ?2, ?3, ?4, ?5, 'pending')",
        )
        .bind(id.to_string())
        .bind(set.to_string())
        .bind(position as i64)
        .bind(*file)
        .bind(*hunk)
        .execute(&f.service.pool)
        .await
        .unwrap();
        ids.push(id);
    }
    (set, ids)
}

/// A run in review with a change on `src/rates.rs`.
async fn run_in_review(
    f: &super::support::Fixture,
    project: &crate::Project,
) -> crate::StartedTask {
    let started = f.start_task(project, "in-review").await;
    change_two_places(&f.worktree(&started.task).await);
    f.service
        .end_coding_run(started.task.id, RunId::new())
        .await
        .unwrap();
    started
}

#[tokio::test]
async fn proj_undecided_changes_while_a_legacy_entry_waits() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let started = run_in_review(&f, &project).await;
    legacy_change_set(
        &f,
        started.task.id,
        project.id,
        &[("README.md", "@@ -1 +1 @@\n-hello\n+x\n")],
    )
    .await;
    write(&folder, "README.md", "changed\n");
    let error = f
        .service
        .commit(project.id, "No", None, None)
        .await
        .unwrap_err();
    assert_row(&error, "PROJ_UNDECIDED_CHANGES", false, None);
}

#[tokio::test]
async fn proj_entry_not_found_and_decision_invalid() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let error = f
        .service
        .decide_entry(ChangeSetEntryId::new(), EntryDecision::Accept)
        .await
        .unwrap_err();
    assert_row(&error, "PROJ_ENTRY_NOT_FOUND", false, None);

    let started = run_in_review(&f, &project).await;
    let (_, ids) = legacy_change_set(
        &f,
        started.task.id,
        project.id,
        &[
            ("logo.bin", crate::BINARY_HUNK),
            ("a.txt", "@@ -1 +1 @@\n-a\n+b\n"),
        ],
    )
    .await;
    // A whole-file entry's worktree is gone: it can only be rejected.
    let error = f
        .service
        .decide_entry(ids[0], EntryDecision::Accept)
        .await
        .unwrap_err();
    assert_row(&error, "PROJ_DECISION_INVALID", false, None);
    // A decided entry cannot be decided again.
    f.service
        .decide_entry(ids[1], EntryDecision::Reject)
        .await
        .unwrap();
    let again = f
        .service
        .decide_entry(ids[1], EntryDecision::Accept)
        .await
        .unwrap_err();
    assert_eq!(again.code(), "PROJ_DECISION_INVALID");
}

#[tokio::test]
async fn cset_undecided_entries_guards_settling() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let started = run_in_review(&f, &project).await;
    let (set, _) = legacy_change_set(
        &f,
        started.task.id,
        project.id,
        &[("a.txt", "@@ -1 +1 @@\n-a\n+b\n")],
    )
    .await;
    let error = crate::store::settle_change_set(&f.service.pool, set)
        .await
        .unwrap_err();
    assert_row(&error, "CSET_UNDECIDED_ENTRIES", false, None);
}

// spec: ordin-desktop/components/ProjectService#PRJ-FBR-2
#[tokio::test]
async fn proj_detached_head_when_no_branch_is_checked_out() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let repo = git2::Repository::open(&folder).unwrap();
    let head = repo.head().unwrap().target().unwrap();
    repo.set_head_detached(head).unwrap();
    let error = f
        .service
        .start_coding_task(start_request(&project, "detached"))
        .await
        .unwrap_err();
    assert_row(&error, "PROJ_DETACHED_HEAD", false, None);
    assert!(repo
        .find_branch("ordin/detached", git2::BranchType::Local)
        .is_err());
}

#[test]
fn proj_branch_switch_failed_is_retryable_with_try_again() {
    assert_row(
        &ProjectError::BranchSwitchFailed,
        "PROJ_BRANCH_SWITCH_FAILED",
        true,
        Some(RepairAction::TryAgain),
    );
}

// spec: ordin-desktop/components/ProjectService#PRJ-FBR-7
#[tokio::test]
async fn proj_base_branch_missing_when_the_base_was_deleted() {
    let f = fixture().await;
    let (project, folder) = f.project().await;
    let started = run_in_review(&f, &project).await;
    let repo = git2::Repository::open(&folder).unwrap();
    repo.find_branch("main", git2::BranchType::Local)
        .unwrap()
        .delete()
        .unwrap();
    let error = f.service.merge_run(started.task.id).await.unwrap_err();
    assert_row(&error, "PROJ_BASE_BRANCH_MISSING", false, None);
    let error = f.service.discard_run(started.task.id).await.unwrap_err();
    assert_eq!(error.code(), "PROJ_BASE_BRANCH_MISSING");
    assert_eq!(
        f.service.coding_task(started.task.id).await.unwrap().state,
        crate::CodingTaskState::ReadyForReview
    );
}

#[tokio::test]
async fn proj_run_branch_missing_when_the_run_s_branch_was_deleted() {
    let f = fixture().await;
    let (project, _) = f.project().await;
    let started = run_in_review(&f, &project).await;
    f.service.switch_branch(project.id, "main").await.unwrap();
    let folder = f.worktree(&started.task).await;
    let repo = git2::Repository::open(&folder).unwrap();
    repo.find_branch(&started.task.branch, git2::BranchType::Local)
        .unwrap()
        .delete()
        .unwrap();
    let error = f.service.merge_run(started.task.id).await.unwrap_err();
    assert_row(&error, "PROJ_RUN_BRANCH_MISSING", false, None);
}
