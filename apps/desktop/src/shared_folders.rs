//! The folders registers are shared through: the Register Service's `SharedFolders`, answered by the Team
//! Knowledge Service, which has the copies of the repositories, and the Push Service, which sends
//! (OrdinDesktop.md DSK-RG-15). No rule about the register is here.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use ordin_push::{CommitAsked, CommitPush, PushService};
use ordin_register::{
    FolderFile, FolderTip, FolderVersion, NewCommit, PushAsked, SharedFolderError, SharedFolders,
};
use ordin_team_knowledge::TeamKnowledgeService;
use ordin_types::domain::register::{FolderPlace, SharedAccess};
use ordin_types::ExternalActionKey;

/// What a code of the two services means for a shared register.
// spec: ordin-desktop/components/OrdinDesktop#DSK-RG-15
fn failure(code: &str) -> SharedFolderError {
    match code {
        "TEAM_LINK_NOT_SUITABLE" => SharedFolderError::Address,
        "TEAM_SIGN_IN_NEEDED" | "PUSH_SIGN_IN_NEEDED" => SharedFolderError::SignIn,
        "TEAM_NO_ACCESS" => SharedFolderError::NoAccess,
        "PUSH_FORBIDDEN" => SharedFolderError::ReadOnly,
        "TEAM_REMOTE_UNREACHABLE" | "PUSH_ORIGIN_UNREACHABLE" => SharedFolderError::Unreachable,
        "PUSH_ORIGIN_CHANGED" => SharedFolderError::Moved,
        "PUSH_REVIEW_REQUIRED" => SharedFolderError::Refused,
        "PUSH_OUTCOME_UNKNOWN" => SharedFolderError::Unknown,
        other => {
            tracing::warn!(target: "ordin::register", code = other, "register.shared_folder_failed");
            SharedFolderError::Local
        }
    }
}

pub(crate) struct RepositoryFolders {
    team: Arc<TeamKnowledgeService>,
    push: Arc<PushService>,
    /// The copy each commit was made in, until it is sent.
    made_in: Mutex<HashMap<String, PathBuf>>,
}

impl RepositoryFolders {
    pub(crate) fn new(team: Arc<TeamKnowledgeService>, push: Arc<PushService>) -> Self {
        RepositoryFolders {
            team,
            push,
            made_in: Mutex::default(),
        }
    }

    fn made_in(&self) -> std::sync::MutexGuard<'_, HashMap<String, PathBuf>> {
        self.made_in.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

// spec: ordin-desktop/components/OrdinDesktop#DSK-RG-15
#[async_trait::async_trait]
impl SharedFolders for RepositoryFolders {
    async fn place(&self, address: &str) -> Result<FolderPlace, SharedFolderError> {
        let place = self.team.repo_place(address).await;
        place.map_err(|e| failure(e.code))
    }

    async fn access(&self, place: &FolderPlace) -> Result<SharedAccess, SharedFolderError> {
        let access = self.team.repo_access(place).await;
        access.map_err(|e| failure(e.code))
    }

    async fn fetch(&self, place: &FolderPlace) -> Result<FolderTip, SharedFolderError> {
        let tip = self.team.repo_fetch(place).await;
        let tip = tip.map_err(|e| failure(e.code))?;
        Ok(FolderTip {
            commit: tip.commit,
            tree: tip.tree,
        })
    }

    async fn list(
        &self,
        place: &FolderPlace,
        commit: &str,
    ) -> Result<Vec<FolderFile>, SharedFolderError> {
        let files = self.team.repo_list(place, commit).await;
        let files = files.map_err(|e| failure(e.code))?;
        let file = |f: ordin_team_knowledge::RepoFile| FolderFile {
            path: f.path,
            file_id: f.file_id,
            size: f.size,
            regular: f.regular,
        };
        Ok(files.into_iter().map(file).collect())
    }

    async fn read(
        &self,
        place: &FolderPlace,
        file_ids: &[String],
        max_bytes: u64,
    ) -> Result<Vec<Vec<u8>>, SharedFolderError> {
        let read = self.team.repo_read(place, file_ids, max_bytes).await;
        read.map_err(|e| failure(e.code))
    }

    async fn commit(
        &self,
        place: &FolderPlace,
        parent: Option<&str>,
        changes: Vec<(String, Option<Vec<u8>>)>,
        message: &str,
    ) -> Result<NewCommit, SharedFolderError> {
        let made = self.team.repo_commit(place, parent, changes, message).await;
        let (copy, made) = made.map_err(|e| failure(e.code))?;
        self.made_in().insert(made.commit.clone(), copy);
        Ok(NewCommit {
            commit: made.commit,
            tree: made.tree,
            file_ids: made.file_ids,
        })
    }

    async fn push(
        &self,
        place: &FolderPlace,
        commit: &str,
        key: ExternalActionKey,
        asked: PushAsked,
    ) -> Result<(), SharedFolderError> {
        let copy = self.made_in().remove(commit);
        let push = CommitPush {
            clone_path: copy.ok_or(SharedFolderError::Local)?,
            commit: commit.to_owned(),
            host: place.host.clone(),
            repository: place.repository.clone(),
            branch: place.branch.clone(),
            key,
            asked: match asked {
                PushAsked::Person => CommitAsked::Person,
                PushAsked::Approval(id) => CommitAsked::Approval(id),
            },
        };
        let sent = self.push.push_commit(push).await;
        sent.map_err(|e| failure(e.code))
    }

    async fn settle(&self, key: ExternalActionKey, arrived: bool) -> Result<(), SharedFolderError> {
        let settled = self.push.settle_commit(key, arrived).await;
        settled.map_err(|e| failure(e.code))
    }

    async fn contains(&self, place: &FolderPlace, commit: &str) -> Result<bool, SharedFolderError> {
        let there = self.team.repo_contains(place, commit).await;
        there.map_err(|e| failure(e.code))
    }

    async fn history(
        &self,
        place: &FolderPlace,
        path: &str,
        limit: u32,
    ) -> Result<Vec<FolderVersion>, SharedFolderError> {
        let found = self.team.repo_history(place, path, limit).await;
        let found = found.map_err(|e| failure(e.code))?;
        let version = |v: ordin_team_knowledge::RepoVersion| FolderVersion {
            file_id: v.file_id,
            author: v.author,
            at: v.at,
        };
        Ok(found.into_iter().map(version).collect())
    }

    async fn in_use(&self, places: Vec<FolderPlace>) {
        self.team.repos_in_use(places).await;
    }
}
