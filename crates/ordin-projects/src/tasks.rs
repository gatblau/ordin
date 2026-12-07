//! Coding tasks on a feature branch in the project's own folder (ADR-136; ProjectService.md
//! PRJ-FBR-1 to PRJ-FBR-14). A run starts on `ordin/<task>`, made from the branch the person has
//! checked out; its end commits what changed there; the person then undoes single files, merges the
//! branch into its base or discards it. One run per repository at a time: a second waits.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ordin_types::domain::{
    ChangeEntryState, ChangeSet, ChangeSetEntry, ChangeSetState, CodingTask, CodingTaskState,
    RunOrigin, TestOutcome,
};
use ordin_types::time::Timestamp;
use ordin_types::{ChangeSetEntryId, ChangeSetId, CodingTaskId, ProjectId, RunId};
use serde_json::json;

use crate::error::ProjectError;
use crate::git;
use crate::service::{lock, ProjectService};
use crate::store::{self, TaskRow};
use crate::types::{BranchFile, MergeOutcome, ReviewTask, StartCodingTask, StartedTask};

/// `[a-z0-9-]{1,100}` of `CodingTask.branch`.
const MAX_SLUG_CHARS: usize = 100;
/// The first line of a run's commit message is cut here (PRJ-FBR-4).
const SUBJECT_CHARS: usize = 72;
/// The address of the `Co-authored-by` line (PRJ-FBR-4).
const AGENT_ADDRESS: &str = "ordin-agent@localhost";
/// A waiting task's base commit holds this until it starts (PRJ-FBR-3): 40 zeros, so the
/// column's length rule holds.
const NO_COMMIT_YET: &str = "0000000000000000000000000000000000000000";

/// Lower-case, other characters to `-`, collapsed (Internal Logic 5.1).
pub(crate) fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        let c = c.to_ascii_lowercase();
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.truncate(MAX_SLUG_CHARS);
    out
}

/// `ordin/` + `[a-z0-9-]{1,100}`, a valid git ref (2C).
pub(crate) fn branch_valid(branch: &str) -> bool {
    branch.strip_prefix("ordin/").is_some_and(|slug| {
        (1..=MAX_SLUG_CHARS).contains(&slug.len())
            && slug
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    }) && git::valid_branch_name(branch)
}

/// The run's commit message: the request's first 72 characters, the whole request after a blank
/// line when it is longer or has several lines, then the `Co-authored-by` line (PRJ-FBR-4).
// spec: ordin-desktop/components/ProjectService#PRJ-FBR-4
pub(crate) fn run_message(request: &str, agent: &str) -> String {
    let first = request.lines().next().unwrap_or_default().trim();
    let subject: String = first.chars().take(SUBJECT_CHARS).collect();
    let mut message = subject.clone();
    if subject != request.trim() {
        message.push_str("\n\n");
        message.push_str(request.trim());
    }
    let name: String = agent
        .chars()
        .filter(|c| !matches!(c, '<' | '>' | '\n' | '\r'))
        .collect();
    message.push_str(&format!(
        "\n\nCo-authored-by: {} <{AGENT_ADDRESS}>",
        name.trim()
    ));
    message
}

/// Whether the task holds its repository: no other run may start there, and no other run may be
/// undone, merged or discarded meanwhile (PRJ-FBR-3, PRJ-FBR-12).
fn holds_repository(row: &TaskRow) -> bool {
    matches!(
        row.task.state,
        CodingTaskState::Working | CodingTaskState::Merging
    )
}

impl ProjectService {
    pub(crate) async fn task_row(&self, id: CodingTaskId) -> Result<TaskRow, ProjectError> {
        store::task(&self.pool, id)
            .await?
            .ok_or(ProjectError::TaskNotFound)
    }

    /// The project's own folder, where its runs work (ADR-136).
    pub(crate) async fn task_folder(&self, row: &TaskRow) -> Result<PathBuf, ProjectError> {
        let project = store::project(&self.pool, row.task.project_id)
            .await?
            .ok_or(ProjectError::NotFound)?;
        self.place_folder(project.project.place_id).await
    }

    /// The first free branch name: `ordin/<slug>`, then `-2`, `-3` … (Internal Logic 5.1). A name
    /// another open task of the project already took is not free either.
    async fn free_branch(
        &self,
        folder: &Path,
        project: ProjectId,
        slug: &str,
    ) -> Result<String, ProjectError> {
        let taken: HashSet<String> = store::open_tasks_of_project(&self.pool, project)
            .await?
            .into_iter()
            .map(|row| row.task.branch)
            .collect();
        let mut suffix = 1u32;
        loop {
            let branch = if suffix == 1 {
                format!("ordin/{slug}")
            } else {
                format!("ordin/{slug}-{suffix}")
            };
            if !branch_valid(&branch) {
                return Err(ProjectError::Invalid("CODE_BRANCH_INVALID"));
            }
            let (probe, name) = (folder.to_path_buf(), branch.clone());
            if !taken.contains(&branch)
                && !git::blocking(move || git::branch_exists(&probe, &name)).await?
            {
                return Ok(branch);
            }
            suffix += 1;
        }
    }

    /// PRJ-FBR-2 and PRJ-FBR-3: starts the run on its feature branch, or inserts it `waiting` when
    /// the repository is busy.
    // spec: ordin-desktop/components/ProjectService#PRJ-FBR-2
    // spec: ordin-desktop/components/ProjectService#PRJ-FBR-3
    // spec: ordin-desktop/components/ProjectService#SA-RECON-08
    pub async fn start_coding_task(
        &self,
        req: StartCodingTask,
    ) -> Result<StartedTask, ProjectError> {
        let (row, folder) = self.repository_folder(req.project_id).await?;
        let chars = req.request.chars().count();
        if !(1..=crate::MAX_REQUEST_CHARS).contains(&chars) {
            return Err(ProjectError::Invalid("CODE_REQUEST_INVALID"));
        }
        let _gate = self.task_gate.lock().await;
        if let Some(earlier) = req.based_on {
            return self.continue_task(req, earlier, row.project.place_id).await;
        }
        let branch = self
            .free_branch(&folder, req.project_id, &slug(&req.task_name))
            .await?;
        let open = store::open_tasks_of_project(&self.pool, req.project_id).await?;
        let ahead = open
            .iter()
            .rev()
            .find(|t| t.task.state == CodingTaskState::Waiting || holds_repository(t))
            .map(|t| t.task.id);
        let id = CodingTaskId::new();
        let mut task = CodingTask {
            id,
            origin: req.origin,
            project_id: req.project_id,
            agent_instance_id: req.agent_instance_id,
            request: req.request,
            branch: branch.clone(),
            base_branch: String::new(),
            base_commit: NO_COMMIT_YET.to_owned(),
            queued_behind: ahead,
            interrupted: false,
            test_outcome: None,
            new_problems: 0,
            problems_unchecked: false,
            state: CodingTaskState::Waiting,
        };
        if ahead.is_some() {
            store::insert_task(&self.pool, &task).await?;
            crate::log::coding_task_started(id);
            return Ok(StartedTask {
                task,
                place_id: row.project.place_id,
            });
        }
        let (path, name) = (folder.clone(), branch.clone());
        let (base_branch, base_commit) =
            git::blocking(move || git::start_branch(&path, &name)).await?;
        task.base_branch = base_branch;
        task.base_commit = base_commit;
        task.state = CodingTaskState::Working;
        store::insert_task(&self.pool, &task).await?;
        self.task_began(&task, row.workspace_id).await;
        Ok(StartedTask {
            task,
            place_id: row.project.place_id,
        })
    }

    /// PRJ-FBR-14: a workflow step that builds on an earlier task continues on its branch.
    // spec: ordin-desktop/components/ProjectService#PRJ-FBR-14
    async fn continue_task(
        &self,
        req: StartCodingTask,
        earlier: CodingTaskId,
        place_id: ordin_types::PlaceId,
    ) -> Result<StartedTask, ProjectError> {
        let before = self.task_row(earlier).await?;
        if before.task.project_id != req.project_id {
            return Err(ProjectError::Invalid("CODE_BASE_INVALID"));
        }
        if before.task.state != CodingTaskState::ReadyForReview {
            return Err(ProjectError::TaskStateInvalid);
        }
        let folder = self.task_folder(&before).await?;
        let (path, name) = (folder, before.task.branch.clone());
        git::blocking(move || git::ensure_on(&path, &name)).await?;
        let task = CodingTask {
            id: CodingTaskId::new(),
            origin: req.origin,
            project_id: req.project_id,
            agent_instance_id: req.agent_instance_id,
            request: req.request,
            branch: before.task.branch.clone(),
            base_branch: before.task.base_branch.clone(),
            base_commit: before.task.base_commit.clone(),
            queued_behind: None,
            interrupted: false,
            test_outcome: None,
            new_problems: 0,
            problems_unchecked: false,
            state: CodingTaskState::Working,
        };
        store::insert_task(&self.pool, &task).await?;
        store::set_task_state(&self.pool, earlier, CodingTaskState::Settled).await?;
        let workspace = store::project(&self.pool, req.project_id)
            .await?
            .map(|p| p.workspace_id);
        if let Some(workspace) = workspace {
            self.task_began(&task, workspace).await;
        }
        Ok(StartedTask { task, place_id })
    }

    /// Journals the start and tells the subscribers (PRJ-FBR-2, PRJ-FBR-3).
    async fn task_began(&self, task: &CodingTask, workspace: ordin_types::WorkspaceId) {
        lock(&self.person_edits).remove(&task.project_id);
        crate::log::coding_task_started(task.id);
        self.record(
            "coding_task_started",
            None,
            Some(workspace),
            "A coding run started on its own branch.",
            json!({
                "task_id": task.id.to_string(),
                "project_id": task.project_id.to_string(),
                "branch": task.branch,
                "base_branch": task.base_branch,
            }),
        )
        .await;
        let _ = self.task_starts.send(task.id);
    }

    /// The ids of waiting tasks as they start (PRJ-FBR-3); the Ordin Host then starts their runs.
    // spec: ordin-desktop/components/ProjectService#PRJ-FBR-3
    pub fn subscribe_task_starts(&self) -> tokio::sync::broadcast::Receiver<CodingTaskId> {
        self.task_starts.subscribe()
    }

    /// PRJ-FBR-3 and PRJ-FBR-10: when nothing holds the project's repository, starts its oldest
    /// waiting task from what is checked out. A task whose `queued_behind` was discarded starts
    /// from the base branch the person is on, as any first run does.
    // spec: ordin-desktop/components/ProjectService#PRJ-FBR-10
    pub(crate) async fn start_next(&self, project: ProjectId) -> Result<(), ProjectError> {
        let open = store::open_tasks_of_project(&self.pool, project).await?;
        let Some(next) = open
            .iter()
            .find(|t| t.task.state == CodingTaskState::Waiting)
            .cloned()
        else {
            return Ok(());
        };
        if open.iter().any(holds_repository) {
            return Ok(());
        }
        let folder = self.task_folder(&next).await?;
        // Building on the run ahead: its base branch stays the person's.
        let ahead = match next.task.queued_behind {
            Some(id) => store::task(&self.pool, id).await?,
            None => None,
        };
        let (path, name) = (folder, next.task.branch.clone());
        let (mut base_branch, base_commit) =
            git::blocking(move || git::start_branch(&path, &name)).await?;
        if let Some(ahead) = ahead.filter(|a| a.task.branch == base_branch) {
            base_branch = ahead.task.base_branch;
        }
        store::start_waiting_task(
            &self.pool,
            next.task.id,
            &next.task.branch,
            &base_branch,
            &base_commit,
        )
        .await?;
        let started = self.task_row(next.task.id).await?;
        if let Some(workspace) = store::project(&self.pool, project)
            .await?
            .map(|p| p.workspace_id)
        {
            self.task_began(&started.task, workspace).await;
        }
        Ok(())
    }

    /// PRJ-FBR-4: commits what changed on the feature branch and puts the task in review, or settles
    /// it when nothing changed; then the checks and the new problems.
    // spec: ordin-desktop/components/ProjectService#PRJ-FBR-4
    // spec: ordin-desktop/components/ProjectService#SA-CLOSE-03
    pub async fn end_coding_run(
        &self,
        task: CodingTaskId,
        run_id: RunId,
    ) -> Result<ChangeSet, ProjectError> {
        let row = self.task_row(task).await?;
        if row.task.state != CodingTaskState::Working {
            return Err(ProjectError::TaskStateInvalid);
        }
        let now = Timestamp::now();
        let changes = {
            let _gate = self.task_gate.lock().await;
            self.commit_run_changes(&row).await?
        };
        if changes.is_empty() {
            // PRJ-FBR-4: nothing changed, so the folder goes back to its base and the empty branch
            // is deleted, as Discard does.
            self.drop_empty_branch(&row).await?;
            self.settle(&row, None).await?;
            return Ok(ChangeSet {
                id: ChangeSetId::new(),
                coding_task_id: task,
                run_id,
                project_id: row.task.project_id,
                entries: Vec::new(),
                state: ChangeSetState::Settled,
                created_at: now,
            });
        }
        store::set_task_state(&self.pool, task, CodingTaskState::ReadyForReview).await?;
        self.release_queue(row.task.project_id).await;
        let files: Vec<String> = changes.iter().map(|c| c.path.clone()).collect();
        let new_problems = self.find_new_problems(&row, &files).await;
        let outcome = self.run_task_checks(&row, run_id).await?;
        crate::log::change_set_ready(
            task,
            changes.len(),
            new_problems,
            outcome.map(|outcome| match outcome {
                TestOutcome::Passed => "passed",
                TestOutcome::Failed => "failed",
            }),
        );
        Ok(ChangeSet {
            id: ChangeSetId::new(),
            coding_task_id: task,
            run_id,
            project_id: row.task.project_id,
            entries: changes
                .into_iter()
                .map(|change| ChangeSetEntry {
                    id: ChangeSetEntryId::new(),
                    file: change.path,
                    hunk: change.diff,
                    state: ChangeEntryState::Pending,
                })
                .collect(),
            state: ChangeSetState::InReview,
            created_at: now,
        })
    }

    /// Commits the folder on the run's branch with the run's message, and returns the branch's
    /// files against the base. Empty when nothing changed, in which case nothing is committed.
    async fn commit_run_changes(
        &self,
        row: &TaskRow,
    ) -> Result<Vec<git::BranchChange>, ProjectError> {
        let folder = self.task_folder(row).await?;
        let agent = self.agent_name(row).await;
        let message = run_message(&row.task.request, &agent);
        let (path, branch, base) = (
            folder,
            row.task.branch.clone(),
            row.task.base_commit.clone(),
        );
        git::blocking(move || {
            git::ensure_on(&path, &branch)?;
            git::commit_run(&path, &message)?;
            git::branch_changes(&path, &base, Some(&branch))
        })
        .await
    }

    /// A run that changed nothing: back to the base branch, the run's branch deleted (PRJ-FBR-4).
    async fn drop_empty_branch(&self, row: &TaskRow) -> Result<(), ProjectError> {
        let folder = self.task_folder(row).await?;
        let (base, branch) = (row.task.base_branch.clone(), row.task.branch.clone());
        git::blocking(move || git::discard_branch(&folder, &base, &branch, &[])).await
    }

    /// The agent's display name for the `Co-authored-by` line: the instance's identifier when no
    /// directory names it.
    async fn agent_name(&self, row: &TaskRow) -> String {
        row.task.agent_instance_id.to_string()
    }

    /// Internal Logic 5.7: every check command in the project folder, with origin `Run`.
    async fn run_task_checks(
        &self,
        row: &TaskRow,
        run_id: RunId,
    ) -> Result<Option<TestOutcome>, ProjectError> {
        let project = store::project(&self.pool, row.task.project_id)
            .await?
            .ok_or(ProjectError::NotFound)?;
        let commands = project.project.check_commands;
        if commands.is_empty() {
            return Ok(None);
        }
        let origin = ordin_rules::CommandOrigin::Run {
            run_id,
            agent_instance_id: row.task.agent_instance_id,
        };
        let mut outcome = TestOutcome::Passed;
        for command in commands {
            let passed = match self
                .run_check(
                    row.task.project_id,
                    Some(row.task.id),
                    &command,
                    origin.clone(),
                )
                .await
            {
                Ok(result) => result.exit_code == Some(0),
                Err(ProjectError::DatastoreUnavailable) => {
                    return Err(ProjectError::DatastoreUnavailable)
                }
                Err(error) => {
                    crate::log::background_failed("task_check", error.code());
                    false
                }
            };
            if !passed {
                outcome = TestOutcome::Failed;
            }
        }
        store::set_test_outcome(&self.pool, row.task.id, outcome).await?;
        Ok(Some(outcome))
    }

    /// The task is done with: `settled`, its language-server instances stopped, the next waiting
    /// run started (PRJ-FBR-10). `what` names the journal entry, when there is one.
    async fn settle(
        &self,
        row: &TaskRow,
        what: Option<(&'static str, &str, serde_json::Value)>,
    ) -> Result<(), ProjectError> {
        store::set_task_state(&self.pool, row.task.id, CodingTaskState::Settled).await?;
        self.stop_task_instances(row.task.id).await;
        lock(&self.person_edits).remove(&row.task.project_id);
        if let Some((kind, summary, data)) = what {
            let workspace = store::project(&self.pool, row.task.project_id)
                .await?
                .map(|p| p.workspace_id);
            self.record(kind, None, workspace, summary, data).await;
        }
        crate::log::coding_task_removed(row.task.id);
        self.release_queue(row.task.project_id).await;
        Ok(())
    }

    /// Starts the next waiting run of the project, if any; a failure is logged, not returned.
    async fn release_queue(&self, project: ProjectId) {
        if let Err(error) = self.start_next(project).await {
            crate::log::background_failed("start_next", error.code());
        }
    }

    /// SUP-FBR-1: the Session Supervisor starts a queued run again only when its coding task is
    /// still `working`; the task is then kept from PRJ-FBR-11's ending.
    // spec: ordin-desktop/components/SessionSupervisor#SUP-FBR-1
    pub async fn claim_requeued_run(&self, task: CodingTaskId) -> bool {
        match store::task(&self.pool, task).await {
            Ok(Some(row)) if row.task.state == CodingTaskState::Working => {
                lock(&self.requeued).insert(task);
                true
            }
            _ => false,
        }
    }

    /// PRJ-FBR-11: at start, a task left `working` whose run is not live is ended as an interrupted
    /// run; worktrees an earlier version left are committed on their branches and pruned. A task
    /// whose queued run the Session Supervisor claimed first is left working (SUP-FBR-1).
    // spec: ordin-desktop/components/ProjectService#PRJ-FBR-11
    pub(crate) async fn recover_runs(&self) {
        let rows = match store::tasks_in(&self.pool, CodingTaskState::Working).await {
            Ok(rows) => rows,
            Err(error) => {
                crate::log::background_failed("recover_runs", error.code());
                return;
            }
        };
        let requeued = lock(&self.requeued).clone();
        for row in rows.into_iter().filter(|r| !requeued.contains(&r.task.id)) {
            let outcome = async {
                let changes = self.commit_run_changes(&row).await?;
                store::set_interrupted(&self.pool, row.task.id).await?;
                if changes.is_empty() {
                    self.drop_empty_branch(&row).await?;
                    self.settle(&row, None).await
                } else {
                    store::set_task_state(&self.pool, row.task.id, CodingTaskState::ReadyForReview)
                        .await?;
                    self.release_queue(row.task.project_id).await;
                    Ok(())
                }
            }
            .await;
            if let Err(error) = outcome {
                crate::log::background_failed("recover_runs", error.code());
            }
        }
        self.prune_old_worktrees().await;
    }

    async fn prune_old_worktrees(&self) {
        let root = self.data_root().join("worktrees");
        if !root.exists() {
            return;
        }
        let projects = match store::open_projects(&self.pool).await {
            Ok(rows) => rows,
            Err(error) => {
                crate::log::background_failed("prune_old_worktrees", error.code());
                return;
            }
        };
        for row in projects.into_iter().filter(|r| r.project.is_git_repository) {
            let Ok(folder) = self.place_folder(row.project.place_id).await else {
                continue;
            };
            let under = root.clone();
            if let Err(error) =
                git::blocking(move || git::prune_old_worktrees(&folder, &under)).await
            {
                crate::log::background_failed("prune_old_worktrees", error.code());
            }
        }
    }

    /// PRJ-FBR-5: runs waiting, working or awaiting a decision, each with its branch's files.
    // spec: ordin-desktop/components/ProjectService#PRJ-FBR-5
    // spec: ordin-desktop/components/ProjectService#PRJ-CG-4
    pub async fn review(&self, project_id: ProjectId) -> Result<Vec<ReviewTask>, ProjectError> {
        let row = self.open_row(project_id).await?;
        let folder = self.place_folder(row.project.place_id).await?;
        let tasks = store::open_tasks_of_project(&self.pool, row.project.id).await?;
        // A task committed to a workflow branch is held back until it is brought in.
        let held = store::held_back_tasks(&self.pool, row.project.id).await?;
        let edits = lock(&self.person_edits)
            .get(&row.project.id)
            .cloned()
            .unwrap_or_default();
        let mut out = Vec::with_capacity(tasks.len());
        for task in tasks.into_iter().filter(|t| !held.contains(&t.task.id)) {
            let files = match task.task.state {
                CodingTaskState::Waiting => Vec::new(),
                state => {
                    let (path, base, branch) = (
                        folder.clone(),
                        task.task.base_commit.clone(),
                        (state != CodingTaskState::Working).then(|| task.task.branch.clone()),
                    );
                    git::blocking(move || git::branch_changes(&path, &base, branch.as_deref()))
                        .await?
                }
            };
            let both_changed = files
                .iter()
                .filter(|f| edits.contains(&f.path))
                .map(|f| f.path.clone())
                .collect();
            out.push(ReviewTask {
                task: task.task,
                files: files
                    .into_iter()
                    .map(|c| BranchFile {
                        path: c.path,
                        status: c.status.to_owned(),
                        diff: c.diff,
                    })
                    .collect(),
                new_problems: task.problems,
                both_changed,
            });
        }
        Ok(out)
    }

    /// Notes a file the person saved through Ordin while a run of the project is open, for
    /// `both_changed` (PRJ-FBR-5).
    pub(crate) fn person_saved(&self, project: ProjectId, path: &str) {
        lock(&self.person_edits)
            .entry(project)
            .or_default()
            .insert(path.to_owned());
    }

    /// A task in review whose repository no other run holds (PRJ-FBR-12).
    async fn reviewable(&self, task: CodingTaskId) -> Result<(TaskRow, PathBuf), ProjectError> {
        let row = self.task_row(task).await?;
        if row.task.state != CodingTaskState::ReadyForReview {
            return Err(ProjectError::TaskStateInvalid);
        }
        self.repository_free(&row).await?;
        let folder = self.task_folder(&row).await?;
        Ok((row, folder))
    }

    /// PRJ-FBR-6: puts one file back to the base's version, as a commit on the run's branch.
    // spec: ordin-desktop/components/ProjectService#PRJ-FBR-6
    pub async fn undo_change(
        &self,
        task: CodingTaskId,
        path: &str,
    ) -> Result<CodingTask, ProjectError> {
        let _gate = self.task_gate.lock().await;
        let (row, folder) = self.reviewable(task).await?;
        let (probe, base, branch) = (
            folder.clone(),
            row.task.base_commit.clone(),
            row.task.branch.clone(),
        );
        let files =
            git::blocking(move || git::branch_changes(&probe, &base, Some(&branch))).await?;
        if !files.iter().any(|f| f.path == path) {
            return Err(ProjectError::PathNotChanged);
        }
        let (dir, base, branch, file) = (
            folder,
            row.task.base_commit.clone(),
            row.task.branch.clone(),
            path.to_owned(),
        );
        git::blocking(move || {
            git::ensure_on(&dir, &branch)?;
            git::undo_file(&dir, &base, &file)
        })
        .await?;
        let workspace = store::project(&self.pool, row.task.project_id)
            .await?
            .map(|p| p.workspace_id);
        self.record(
            "coding_change_undone",
            None,
            workspace,
            "The person undid one file of a coding run.",
            json!({ "task_id": task.to_string(), "path": path }),
        )
        .await;
        Ok(row.task)
    }

    /// PRJ-FBR-7 and PRJ-FBR-8: merges the run's branch into its base.
    // spec: ordin-desktop/components/ProjectService#PRJ-FBR-7
    // spec: ordin-desktop/components/ProjectService#PRJ-FBR-8
    pub async fn merge_run(&self, task: CodingTaskId) -> Result<MergeOutcome, ProjectError> {
        let _gate = self.task_gate.lock().await;
        let (row, folder) = self.reviewable(task).await?;
        let (path, base, branch) = (
            folder,
            row.task.base_branch.clone(),
            row.task.branch.clone(),
        );
        let done = git::blocking(move || {
            git::ensure_on(&path, &branch)?;
            git::commit_run(&path, &format!("Your edits during {branch}"))?;
            git::merge_branch(&path, &base, &branch)
        })
        .await?;
        match done {
            git::MergeDone::Merged {
                commit,
                fast_forward,
            } => {
                self.settle(
                    &row,
                    Some((
                        "coding_run_merged",
                        "A coding run was merged into its base branch.",
                        json!({
                            "task_id": task.to_string(),
                            "commit": commit,
                            "fast_forward": fast_forward,
                        }),
                    )),
                )
                .await?;
                Ok(MergeOutcome::Merged {
                    commit,
                    fast_forward,
                })
            }
            git::MergeDone::Conflict { files } => {
                store::set_task_state(&self.pool, task, CodingTaskState::Merging).await?;
                Ok(MergeOutcome::Conflict { files })
            }
        }
    }

    /// PRJ-FBR-7 step 6: the person's commit that resolves a merge in progress completes it. Called
    /// after every commit of the person in the project.
    pub(crate) async fn merge_committed(&self, project: ProjectId) -> Result<(), ProjectError> {
        let _gate = self.task_gate.lock().await;
        let Some(row) = store::tasks_of_project_in(&self.pool, project, CodingTaskState::Merging)
            .await?
            .into_iter()
            .next()
        else {
            return Ok(());
        };
        let folder = self.task_folder(&row).await?;
        let (path, branch) = (folder.clone(), row.task.branch.clone());
        let pending = git::blocking(move || git::merge_in_progress(&path)).await?;
        if pending {
            return Ok(());
        }
        let commit = git::blocking(move || {
            git::delete_branch(&folder, &branch)?;
            git::head_commit(&folder)
        })
        .await?;
        self.settle(
            &row,
            Some((
                "coding_run_merged",
                "A coding run was merged into its base branch.",
                json!({
                    "task_id": row.task.id.to_string(),
                    "commit": commit,
                    "fast_forward": false,
                }),
            )),
        )
        .await
    }

    /// `PROJ_TASK_STATE_INVALID` while another run of the project works or merges (PRJ-FBR-12).
    async fn repository_free(&self, row: &TaskRow) -> Result<(), ProjectError> {
        let open = store::open_tasks_of_project(&self.pool, row.task.project_id).await?;
        if open
            .iter()
            .any(|t| t.task.id != row.task.id && holds_repository(t))
        {
            return Err(ProjectError::TaskStateInvalid);
        }
        Ok(())
    }

    /// PRJ-FBR-9: back to the base branch, the run's branch deleted with everything on it.
    // spec: ordin-desktop/components/ProjectService#PRJ-FBR-9
    pub async fn discard_run(&self, task: CodingTaskId) -> Result<CodingTask, ProjectError> {
        let _gate = self.task_gate.lock().await;
        let row = self.task_row(task).await?;
        if !matches!(
            row.task.state,
            CodingTaskState::ReadyForReview | CodingTaskState::Merging
        ) {
            return Err(ProjectError::TaskStateInvalid);
        }
        self.repository_free(&row).await?;
        let folder = self.task_folder(&row).await?;
        let (path, base_commit, base, branch) = (
            folder,
            row.task.base_commit.clone(),
            row.task.base_branch.clone(),
            row.task.branch.clone(),
        );
        git::blocking(move || {
            let changed: Vec<String> = git::branch_changes(&path, &base_commit, Some(&branch))
                .or_else(|error| match error {
                    ProjectError::RunBranchMissing => Ok(Vec::new()),
                    error => Err(error),
                })?
                .into_iter()
                .map(|c| c.path)
                .collect();
            git::discard_branch(&path, &base, &branch, &changed)
        })
        .await?;
        self.settle(
            &row,
            Some((
                "coding_run_discarded",
                "A coding run was discarded.",
                json!({ "task_id": task.to_string() }),
            )),
        )
        .await?;
        let mut task = row.task;
        task.state = CodingTaskState::Settled;
        Ok(task)
    }

    /// PROJ-ORIG-1: true when a coding task was started for `origin` (the run's origin as
    /// `StartCodingTask` gave it), so a caller can tell a coding task's run from any other.
    // spec: ordin-desktop/components/ProjectService#PROJ-ORIG-1
    pub async fn is_coding_task_origin(&self, origin: RunOrigin) -> Result<bool, ProjectError> {
        store::has_task_with_origin(&self.pool, &origin).await
    }
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn a_short_request_is_the_subject_and_the_agent_is_named() {
        let message = run_message("Add retry to the rates client", "Coder");
        assert_eq!(
            message,
            "Add retry to the rates client\n\nCo-authored-by: Coder <ordin-agent@localhost>"
        );
    }

    #[test]
    fn a_long_request_is_cut_and_kept_whole_below() {
        let request = "a".repeat(100);
        let message = run_message(&request, "Coder <x>");
        let mut lines = message.lines();
        assert_eq!(lines.next().unwrap().chars().count(), 72);
        assert!(message.contains(&request));
        assert!(message.ends_with("Co-authored-by: Coder x <ordin-agent@localhost>"));
    }
}
