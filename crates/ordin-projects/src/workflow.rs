//! A workflow run's branch (ProjectService.md PRJ-WFC-2 to PRJ-WFC-6, PRJ-CG-4 to PRJ-CG-9): a
//! workflow commits its coding task to its own local branch only when both switches are on and the
//! checks pass; the branch is brought in, pushed through the approval card, or removed.

use std::path::{Path, PathBuf};

use ordin_approval::WaitOutcome;
use ordin_types::domain::runs::ApprovalState;
use ordin_types::domain::{CodingTask, CodingTaskState};
use ordin_types::time::Timestamp;
use ordin_types::wire::approval::{AffectedItem, ApprovalAsker, RejectStyle};
use ordin_types::wire::rules::ActionProposal;
use ordin_types::{ApprovalId, CodingTaskId, ProjectId};
use serde_json::json;

use crate::error::ProjectError;
use crate::git;
use crate::service::ProjectService;
use crate::store::{self, WorkflowBranchRow};
use crate::tasks::slug;
use crate::types::{CommitWorkflowRun, ReviewTask, WorkflowBranch, WorkflowBranchState};

/// `workflow_name` is 1–120 characters (PRJ-CG-8).
const MAX_WORKFLOW_NAME_CHARS: usize = 120;

/// `<host>/<owner>/<repository>` of a remote URL, with no scheme, user or `.git`: the card's
/// "where" line and destination (PRJ-CG-6).
fn remote_label(url: &str) -> String {
    let scp = !url.contains("://");
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let rest = rest.rsplit_once('@').map_or(rest, |(_, rest)| rest);
    let rest = if scp {
        rest.replacen(':', "/", 1)
    } else {
        rest.to_owned()
    };
    rest.trim_end_matches('/')
        .trim_end_matches(".git")
        .to_owned()
}

impl ProjectService {
    /// The first free name `workflow/<slug>/<YYYY-MM-DD>`, then `-2`, `-3` … (PRJ-WFC-2).
    async fn free_workflow_branch(
        &self,
        folder: &Path,
        workflow_name: &str,
    ) -> Result<String, ProjectError> {
        let date = Timestamp::now().to_wire();
        let day = date.get(..10).unwrap_or(&date).to_owned();
        let name = slug(workflow_name);
        let name = name.trim_matches('-');
        let name = if name.is_empty() { "workflow" } else { name };
        let mut suffix = 1u32;
        loop {
            let branch = if suffix == 1 {
                format!("workflow/{name}/{day}")
            } else {
                format!("workflow/{name}/{day}-{suffix}")
            };
            if !git::valid_branch_name(&branch) {
                return Err(ProjectError::Invalid("CODE_BRANCH_INVALID"));
            }
            let (probe, candidate) = (folder.to_path_buf(), branch.clone());
            if !git::blocking(move || git::branch_exists(&probe, &candidate)).await? {
                return Ok(branch);
            }
            suffix += 1;
        }
    }

    /// PRJ-CG-8 steps 1 to 5: commits a workflow run's coding task to its own local branch, never
    /// to the engineer's branch or working copy, and returns the branch name.
    // spec: ordin-desktop/components/ProjectService#PRJ-WFC-2
    // spec: ordin-desktop/components/ProjectService#PRJ-WFC-3
    // spec: ordin-desktop/components/ProjectService#PRJ-WFC-4
    // spec: ordin-desktop/components/ProjectService#PRJ-CG-8
    pub async fn commit_workflow_run(
        &self,
        req: CommitWorkflowRun,
    ) -> Result<String, ProjectError> {
        // (1)
        let task = self.task_row(req.coding_task_id).await?;
        // (2)
        if !req.workflow_commit_on {
            return Err(ProjectError::WorkflowCommitOff);
        }
        let (project, folder) = self.repository_folder(task.task.project_id).await?;
        // (3) The workspace's switch, read now, so turning it off refuses every workflow at once.
        let gate = self
            .commit_gate
            .get()
            .ok_or(ProjectError::WorkflowCommitOff)?;
        match gate
            .workflow_commit_allowed(project.workspace_id, project.project.place_id)
            .await
        {
            Ok(true) => {}
            Ok(false) => return Err(ProjectError::WorkflowCommitOff),
            Err(_) => return Err(ProjectError::DatastoreUnavailable),
        }
        let chars = req.workflow_name.chars().count();
        if !(1..=MAX_WORKFLOW_NAME_CHARS).contains(&chars) {
            return Err(ProjectError::Invalid("CODE_REQUEST_INVALID"));
        }
        // (4) PRJ-WFC-4: every check command in the worktree; any failure commits nothing.
        for command in &project.project.check_commands {
            let passed = match self
                .run_check(
                    project.project.id,
                    Some(task.task.id),
                    command,
                    crate::CommandOrigin::Person,
                )
                .await
            {
                Ok(result) => result.exit_code == Some(0),
                Err(ProjectError::DatastoreUnavailable) => {
                    return Err(ProjectError::DatastoreUnavailable)
                }
                Err(error) => {
                    crate::log::background_failed("workflow_check", error.code());
                    false
                }
            };
            if !passed {
                return Err(ProjectError::WorkflowChecksFailed {
                    check: command.clone(),
                });
            }
        }
        // (5) Commit in the task's worktree, then a new branch at that commit.
        let tree = PathBuf::from(&task.task.worktree_path);
        let message = format!("ordin: {}", req.workflow_name);
        let commit = git::blocking(move || {
            match git::commit_all(&tree, &message) {
                Ok(_) | Err(ProjectError::NothingToCommit) => {}
                Err(error) => return Err(error),
            }
            git::head_commit(&tree)
        })
        .await?;
        let branch = self
            .free_workflow_branch(&folder, &req.workflow_name)
            .await?;
        let (probe, name, at) = (folder.clone(), branch.clone(), commit.clone());
        git::blocking(move || git::branch_at(&probe, &name, &at)).await?;
        let row = WorkflowBranch {
            project_id: project.project.id,
            branch: branch.clone(),
            crew_run_id: req.crew_run_id,
            coding_task_id: task.task.id,
            workflow_name: req.workflow_name,
            state: WorkflowBranchState::Waiting,
            approval_id: None,
            last_error: None,
            created_at: Timestamp::now(),
        };
        store::insert_workflow_branch(&self.pool, &row, &commit).await?;
        Ok(branch)
    }

    /// The rows not `removed` and not `brought_in`, newest first (PRJ-CG-4).
    // spec: ordin-desktop/components/ProjectService#PRJ-CG-4
    pub async fn workflow_branches(
        &self,
        project_id: ProjectId,
    ) -> Result<Vec<WorkflowBranch>, ProjectError> {
        let row = self.open_row(project_id).await?;
        store::workflow_branches(&self.pool, row.project.id).await
    }

    async fn branch_row(
        &self,
        project_id: ProjectId,
        branch: &str,
    ) -> Result<WorkflowBranchRow, ProjectError> {
        store::workflow_branch(&self.pool, project_id, branch)
            .await?
            .ok_or(ProjectError::WorkflowBranchNotFound)
    }

    /// Withdraws a pending push card; one already decided or gone is left as it is.
    async fn withdraw_card(&self, approval: Option<ApprovalId>) {
        let (Some(approval), Some(approvals)) = (approval, self.approvals.get()) else {
            return;
        };
        if let Err(error) = approvals.withdraw(approval).await {
            crate::log::background_failed("workflow_card_withdraw", error.code());
        }
    }

    /// PRJ-CG-5: the branch's task is listed by `review` again and decided entry by entry; the
    /// branch itself is left as it is.
    // spec: ordin-desktop/components/ProjectService#PRJ-CG-5
    // spec: ordin-desktop/components/ProjectService#PRJ-WFC-5
    pub async fn bring_in_workflow_branch(
        &self,
        project_id: ProjectId,
        branch: &str,
    ) -> Result<ReviewTask, ProjectError> {
        let project = self.open_row(project_id).await?;
        let row = self.branch_row(project.project.id, branch).await?;
        if matches!(
            row.branch.state,
            WorkflowBranchState::BroughtIn | WorkflowBranchState::Removed
        ) {
            return Err(ProjectError::WorkflowBranchNotFound);
        }
        if row.branch.state == WorkflowBranchState::PushAsked {
            self.withdraw_card(row.branch.approval_id).await;
        }
        store::set_workflow_branch(
            &self.pool,
            project.project.id,
            branch,
            WorkflowBranchState::BroughtIn,
            None,
            None,
        )
        .await?;
        self.record(
            "workflow_branch_brought_in",
            None,
            Some(project.workspace_id),
            "A workflow run's branch was brought in for review.",
            json!({
                "project_id": project.project.id.to_string(),
                "crew_run_id": row.branch.crew_run_id.to_string(),
            }),
        )
        .await;
        let task = self.task_row(row.branch.coding_task_id).await?;
        let change_set = store::change_set_of(&self.pool, task.task.id).await?;
        Ok(ReviewTask {
            task: task.task,
            change_set,
            new_problems: task.problems,
            overlaps: Vec::new(),
        })
    }

    /// PRJ-CG-6: asks with the approval card and returns its id; the push itself waits for the
    /// person's decision. No rule, setting or workflow lets a workflow branch be pushed without it.
    // spec: ordin-desktop/components/ProjectService#PRJ-CG-6
    // spec: ordin-desktop/components/ProjectService#PRJ-WFC-6
    pub async fn push_workflow_branch(
        &self,
        project_id: ProjectId,
        branch: &str,
    ) -> Result<ApprovalId, ProjectError> {
        let (project, folder) = self.repository_folder(project_id).await?;
        let row = self.branch_row(project.project.id, branch).await?;
        match row.branch.state {
            WorkflowBranchState::PushAsked => {
                if let Some(approval) = row.branch.approval_id {
                    return Ok(approval);
                }
            }
            WorkflowBranchState::Waiting => {}
            _ => return Err(ProjectError::WorkflowBranchNotFound),
        }
        let probe = folder.clone();
        let url = git::blocking(move || git::origin_url(&probe))
            .await?
            .ok_or(ProjectError::RemoteUnreachable)?;
        let approvals = self
            .approvals
            .get()
            .ok_or(ProjectError::DatastoreUnavailable)?
            .clone();
        let repository = remote_label(&url);
        let affects = vec![AffectedItem::Record {
            label: branch.to_owned(),
        }];
        let changes = format!(
            "The branch {branch} and its commits are copied to {repository}. Nothing is merged."
        );
        let card = approvals
            .request(ordin_approval::ApprovalRequest {
                workspace_id: project.workspace_id,
                asked_by: ApprovalAsker::Person,
                question: format!("Push the branch {branch} to {repository}?"),
                verb: "Push".to_owned(),
                where_line: repository.clone(),
                affects: affects.clone(),
                changes: changes.clone(),
                content: None,
                reject_style: RejectStyle::Reject,
                show_details: false,
                proposal: ActionProposal {
                    action: "push".to_owned(),
                    destination: repository,
                    affects,
                    consequence: changes,
                },
                asker: None,
                leaves_company: false,
                for_task: false,
            })
            .await
            .map_err(|error| {
                crate::log::background_failed("workflow_push_card", error.code());
                ProjectError::DatastoreUnavailable
            })?;
        let approval = card.approval_id;
        store::set_workflow_branch(
            &self.pool,
            project.project.id,
            branch,
            WorkflowBranchState::PushAsked,
            Some(approval),
            None,
        )
        .await?;
        if let Some(me) = self.me.upgrade() {
            let branch = branch.to_owned();
            let handle = tokio::spawn(async move {
                me.push_when_decided(project.project.id, branch, folder, approval)
                    .await;
            });
            crate::service::lock(&self.background).push(handle);
        }
        Ok(approval)
    }

    /// PRJ-CG-6: waits for the card; `Approved` pushes without force, anything else leaves the
    /// branch waiting with the reason in `last_error`.
    async fn push_when_decided(
        &self,
        project_id: ProjectId,
        branch: String,
        folder: PathBuf,
        approval: ApprovalId,
    ) {
        let Some(approvals) = self.approvals.get().cloned() else {
            return;
        };
        let decided = match approvals.wait(approval, None).await {
            Ok(WaitOutcome::Decided(state)) => state,
            Ok(WaitOutcome::DeadlinePassed) => return,
            Err(error) => {
                crate::log::background_failed("workflow_push_wait", error.code());
                return;
            }
        };
        // A card withdrawn by Bring in or Remove has moved the row on; only `push_asked` with this
        // card is still this push's to settle.
        match store::workflow_branch(&self.pool, project_id, &branch).await {
            Ok(Some(row))
                if row.branch.state == WorkflowBranchState::PushAsked
                    && row.branch.approval_id == Some(approval) => {}
            _ => return,
        }
        let outcome = if decided == ApprovalState::Approved {
            match self.push_named(&folder, &branch).await {
                Ok(()) => Ok(()),
                Err(_) => Err("PROJ_PUSH_REFUSED"),
            }
        } else {
            Err("PROJ_PUSH_DENIED")
        };
        let (state, last_error) = match outcome {
            Ok(()) => (WorkflowBranchState::Pushed, None),
            Err(code) => (WorkflowBranchState::Waiting, Some(code)),
        };
        if let Err(error) = store::set_workflow_branch(
            &self.pool,
            project_id,
            &branch,
            state,
            Some(approval),
            last_error,
        )
        .await
        {
            crate::log::background_failed("workflow_push_state", error.code());
            return;
        }
        if state == WorkflowBranchState::Pushed {
            if let Ok(Some(row)) = store::workflow_branch(&self.pool, project_id, &branch).await {
                self.record(
                    "workflow_branch_pushed",
                    None,
                    Some(row.workspace_id),
                    "A workflow run's branch was pushed after the person approved.",
                    json!({
                        "project_id": project_id.to_string(),
                        "crew_run_id": row.branch.crew_run_id.to_string(),
                    }),
                )
                .await;
            }
        }
    }

    async fn push_named(&self, folder: &Path, branch: &str) -> Result<(), ProjectError> {
        let auth = self.remote_auth(folder).await?;
        let limit = crate::service::lock(&self.tunables).network_timeout;
        let (folder, branch) = (folder.to_path_buf(), branch.to_owned());
        git::network(limit, move |stop| {
            git::push_branch(&folder, &branch, &auth, stop)
        })
        .await
    }

    /// PRJ-CG-7: deletes the local branch only; the task is set aside and cleaned up. Only a branch
    /// recorded in `workflow_branches` can be removed here.
    // spec: ordin-desktop/components/ProjectService#PRJ-CG-7
    pub async fn remove_workflow_branch(
        &self,
        project_id: ProjectId,
        branch: &str,
        confirmed: bool,
    ) -> Result<(), ProjectError> {
        if !confirmed {
            return Err(ProjectError::RemoveNotConfirmed);
        }
        let (project, folder) = self.repository_folder(project_id).await?;
        let row = self.branch_row(project.project.id, branch).await?;
        if row.branch.state == WorkflowBranchState::Removed {
            return Err(ProjectError::WorkflowBranchNotFound);
        }
        let probe = folder.clone();
        let current = git::blocking(move || git::current_branch(&git::open(&probe)?)).await?;
        if current == branch {
            return Err(ProjectError::BranchInUse);
        }
        if row.branch.state == WorkflowBranchState::PushAsked {
            self.withdraw_card(row.branch.approval_id).await;
        }
        let (probe, name) = (folder.clone(), branch.to_owned());
        git::blocking(move || git::delete_branch(&probe, &name)).await?;
        store::set_workflow_branch(
            &self.pool,
            project.project.id,
            branch,
            WorkflowBranchState::Removed,
            row.branch.approval_id,
            row.branch.last_error.as_deref(),
        )
        .await?;
        if let Ok(task) = self.task_row(row.branch.coding_task_id).await {
            if !matches!(
                task.task.state,
                CodingTaskState::Settled | CodingTaskState::SetAside
            ) {
                store::set_task_state(&self.pool, task.task.id, CodingTaskState::SetAside).await?;
            }
            if let Err(error) = self.clean_up(&task).await {
                crate::log::background_failed("workflow_branch_cleanup", error.code());
            }
        }
        self.record(
            "workflow_branch_removed",
            None,
            Some(project.workspace_id),
            "A workflow run's branch was removed from this computer.",
            json!({
                "project_id": project.project.id.to_string(),
                "crew_run_id": row.branch.crew_run_id.to_string(),
            }),
        )
        .await;
        Ok(())
    }

    /// PRJ-CG-9: one coding task, for the program's `JournalReader` (HomeAndSearch.md HS-RUN-2).
    // spec: ordin-desktop/components/ProjectService#PRJ-CG-9
    pub async fn coding_task(&self, task_id: CodingTaskId) -> Result<CodingTask, ProjectError> {
        Ok(self.task_row(task_id).await?.task)
    }
}

#[cfg(test)]
mod tests {
    use super::remote_label;

    #[test]
    fn remote_labels_drop_scheme_user_and_suffix() {
        assert_eq!(
            remote_label("https://github.com/acme/rates.git"),
            "github.com/acme/rates"
        );
        assert_eq!(
            remote_label("git@github.com:acme/rates.git"),
            "github.com/acme/rates"
        );
        assert_eq!(
            remote_label("https://token@gitlab.example/acme/rates"),
            "gitlab.example/acme/rates"
        );
        assert_eq!(remote_label("file:///tmp/bare.git"), "/tmp/bare");
    }
}
