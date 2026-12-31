//! A commit sent directly for the register (PSH-RG-1): one attempt, never forced, with no row of this
//! service. The caller holds the key of the external action and settles what is not known.

use std::time::Instant;

use ordin_journal::NewExternalAction;
use ordin_projects::GithubError;
use ordin_types::domain::runs::{ApprovalState, ExternalActionKind, ExternalActionState};
use ordin_types::{CodedError, ExternalActionKey};

use crate::error::PushError;
use crate::gitops::{self, Creds, GitFailure};
use crate::model::{CommitAsked, CommitPush};
use crate::pulls::{is_commit_id, valid_ref};
use crate::service::PushService;

impl PushService {
    /// Sends `p.commit` to its branch, or makes the branch.
    // spec: ordin-desktop/components/PushService#PSH-RG-1
    pub async fn push_commit(&self, p: CommitPush) -> Result<(), PushError> {
        self.check_commit(&p).await?;
        if let CommitAsked::Approval(id) = p.asked {
            let approved = self.deps.approvals.get(id).await;
            if !approved.is_ok_and(|card| card.state == ApprovalState::Approved) {
                return Err(PushError::new("PUSH_APPROVAL_MISSING", "no approved card"));
            }
        }
        self.deps
            .journal
            .begin_external_action(NewExternalAction {
                action_key: p.key,
                run_id: None,
                kind: ExternalActionKind::OriginPush,
                destination: format!("{}/{}#{}", p.host, p.repository, p.branch),
            })
            .await
            .map_err(|e| match e.code() {
                // The key was used before, and what became of that push is the caller's to find out.
                "EXT_KEY_DUPLICATE" => PushError::new("PUSH_OUTCOME_UNKNOWN", e.code()),
                code => PushError::store(e.retryable(), code),
            })?;
        let started = Instant::now();
        let sent = self.send_commit(&p).await;
        let (step, settled) = match &sent {
            Ok(()) => (
                "sent",
                self.deps.journal.confirm_external_action(p.key).await.err(),
            ),
            Err("PUSH_OUTCOME_UNKNOWN") => ("unknown", None),
            Err(code) => (
                if *code == "PUSH_ORIGIN_CHANGED" {
                    "moved"
                } else {
                    "refused"
                },
                self.deps.journal.refuse_external_action(p.key).await.err(),
            ),
        };
        if let Some(error) = settled {
            tracing::warn!(
                component = "push",
                code = error.code(),
                "push.confirm_failed"
            );
        }
        tracing::info!(
            component = "push",
            step,
            elapsed_ms = started.elapsed().as_millis() as u64,
            "push.commit"
        );
        sent.map_err(|code| PushError::new(code, step))
    }

    /// Step 1: the texts, and the commit in the copy.
    async fn check_commit(&self, p: &CommitPush) -> Result<(), PushError> {
        let fits = |text: &str| (1..=255).contains(&text.len());
        if !fits(&p.host)
            || !fits(&p.repository)
            || !valid_ref(&p.branch)
            || !is_commit_id(&p.commit)
        {
            return Err(PushError::new("PUSH_REQUEST_INVALID", "commit push"));
        }
        let (clone, commit) = (p.clone_path.clone(), p.commit.clone());
        let there = tokio::task::spawn_blocking(move || gitops::has_commit(&clone, &commit)).await;
        if there.unwrap_or(false) {
            Ok(())
        } else {
            Err(PushError::new(
                "PUSH_TEAM_COMMIT_MISSING",
                "commit not in the clone",
            ))
        }
    }

    /// Steps 3 and 4: the push itself, and the code of what came of it.
    async fn send_commit(&self, p: &CommitPush) -> Result<(), &'static str> {
        let credential = match self.deps.github.git_credentials(&p.host).await {
            Ok(c) => Creds {
                username: c.username.clone(),
                token: c.token.expose().to_owned(),
            },
            Err(GithubError::Unreachable | GithubError::RateLimited { .. }) => {
                return Err("PUSH_ORIGIN_UNREACHABLE")
            }
            Err(_) => return Err("PUSH_SIGN_IN_NEEDED"),
        };
        let clone = p.clone_path.clone();
        let refspec = format!("{}:refs/heads/{}", p.commit, p.branch);
        let pushed = tokio::time::timeout(
            gitops::GIT_TIMEOUT,
            tokio::task::spawn_blocking(move || {
                let repo = git2::Repository::open_bare(&clone)
                    .map_err(|e| GitFailure::Other(e.message().to_owned()))?;
                gitops::push_refspec(&repo, "origin", &refspec, Some(&credential))
            }),
        )
        .await;
        match pushed {
            Ok(Ok(Ok(()))) => Ok(()),
            // Whatever the host's words (PSH-SY-7).
            Ok(Ok(Err(GitFailure::Other(_)))) => Err("PUSH_REVIEW_REQUIRED"),
            Ok(Ok(Err(failure))) => Err(failure.code()),
            // The task ended without an answer, or the time ran out: it may have arrived.
            Ok(Err(_)) | Err(_) => Err("PUSH_OUTCOME_UNKNOWN"),
        }
    }

    /// Ends the action of a push whose outcome was not known, once the caller has found it out.
    // spec: ordin-desktop/components/PushService#PSH-RG-1
    pub async fn settle_commit(
        &self,
        key: ExternalActionKey,
        arrived: bool,
    ) -> Result<(), PushError> {
        let journal = &self.deps.journal;
        let settled = if !arrived {
            journal.refuse_external_action(key).await
        } else {
            // After a restart the Journal has marked it as unknown, and another call confirms it.
            match journal.external_action(key).await {
                Ok(Some(a)) if a.state == ExternalActionState::UnknownOutcome => {
                    journal.mark_external_action_arrived(key).await
                }
                Ok(_) => journal.confirm_external_action(key).await,
                Err(e) => Err(e),
            }
        };
        settled
            .map(|_| ())
            .map_err(|e| PushError::store(e.retryable(), e.code()))
    }
}
