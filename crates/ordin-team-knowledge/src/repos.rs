//! A folder of a repository for the register (TW-RG-1, TW-RG-2): one bare copy for each repository,
//! read and committed to without a working tree and without moving a branch. The program joins these
//! calls to the Register Service (OrdinDesktop.md DSK-RG-15).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use git2::{ObjectType, Oid, Repository};
use ordin_types::domain::register::{FolderPlace, SharedAccess};
use ordin_types::domain::TeamAccess;
use ordin_types::time::Timestamp;

use crate::error::TeamError;
use crate::git::{self, GitFailure};
use crate::service::{lock, sha256_hex, split_url, TeamKnowledgeService};

/// The folder a register is always kept in (RegisterService.md RGS-GS-4).
const REGISTER_FOLDER: &str = "architecture-register";
/// `repo_history` looks at so many commits at most.
const HISTORY_COMMITS: usize = 10_000;
/// So long a first copy waits for the copy of a team workspace.
const COPY_WAIT: Duration = Duration::from_secs(10);

/// The end of a place's branch, and the tree of its folder there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoTip {
    /// `None` for a repository without a commit.
    pub commit: Option<String>,
    /// `None` when the folder is not there.
    pub tree: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoFile {
    /// Below the place's folder.
    pub path: String,
    pub file_id: String,
    pub size: u64,
    /// False for a link or a submodule, which are not followed.
    pub regular: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoCommit {
    pub commit: String,
    /// The tree of the place's folder.
    pub tree: String,
    /// Path and id of each file written.
    pub file_ids: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoVersion {
    /// `None`: the file was deleted.
    pub file_id: Option<String>,
    pub author: String,
    pub at: Timestamp,
}

fn unsuitable() -> TeamError {
    TeamError::permanent("TEAM_LINK_NOT_SUITABLE")
}

fn copy_failed() -> TeamError {
    TeamError::per_cause("TEAM_CLONE_FAILED", true)
}

/// Host and repository of a repository's own address, over https or SSH. The address of a folder, a branch
/// or a page in it is none.
fn read_address(address: &str) -> Option<(String, String)> {
    let address = address.trim();
    split_url(address.split(['?', '#']).next().unwrap_or(address))
}

/// §J step 1: one name for a repository, whatever case its address was written in.
fn repo_key(place: &FolderPlace) -> String {
    let name = format!("{}/{}", place.host, place.repository).to_lowercase();
    sha256_hex(name.as_bytes())[..16].to_owned()
}

fn branch_ref(place: &FolderPlace) -> String {
    format!("refs/remotes/origin/{}", place.branch)
}

/// A team server is not a repository on a host, and a branch is one that Git can name.
fn check_place(place: &FolderPlace) -> Result<(), TeamError> {
    if crate::server_items::is_server(&place.host)
        || !git2::Reference::is_valid_name(&format!("refs/heads/{}", place.branch))
    {
        return Err(unsuitable());
    }
    Ok(())
}

/// The tree of the place's folder at `commit`.
fn folder_tree(repo: &Repository, commit: Oid, folder: &str) -> Result<Option<Oid>, GitFailure> {
    let root = repo
        .find_commit(commit)
        .and_then(|c| c.tree())
        .map_err(|_| GitFailure::Disk)?;
    let entry = root.get_path(Path::new(folder)).ok();
    Ok(entry
        .filter(|e| e.kind() == Some(ObjectType::Tree))
        .map(|e| e.id()))
}

/// Every entry below `folder` at `commit` that is not a folder.
fn list(repo: &Repository, commit: Oid, folder: &str) -> Result<Vec<RepoFile>, git2::Error> {
    let Ok(Some(tree)) = folder_tree(repo, commit, folder) else {
        // The commit is there and the folder is not: no files.
        return repo.find_commit(commit).map(|_| Vec::new());
    };
    let odb = repo.odb()?;
    let mut out = Vec::new();
    let mut folders = vec![(String::new(), tree)];
    while let Some((below, tree)) = folders.pop() {
        for entry in repo.find_tree(tree)?.iter() {
            let name = String::from_utf8_lossy(entry.name_bytes());
            let path = format!("{below}{name}");
            if entry.kind() == Some(ObjectType::Tree) {
                folders.push((format!("{path}/"), entry.id()));
                continue;
            }
            let blob = entry.kind() == Some(ObjectType::Blob);
            out.push(RepoFile {
                size: if blob {
                    odb.read_header(entry.id())?.0 as u64
                } else {
                    0
                },
                // A name that is not text is no path that anyone could ask for.
                regular: blob && entry.filemode() & 0o170_000 == 0o100_000 && entry.name().is_ok(),
                file_id: entry.id().to_string(),
                path,
            });
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

/// The versions of a file along the first parents from `tip`, newest first.
fn versions(
    repo: &Repository,
    tip: Oid,
    folder: &str,
    path: &str,
    limit: usize,
) -> Result<Vec<RepoVersion>, git2::Error> {
    let mut out = Vec::new();
    let mut next = Some(repo.find_commit(tip)?);
    let mut here = git::blob_at(repo, tip, folder, path);
    for _ in 0..HISTORY_COMMITS {
        let Some(commit) = next.take().filter(|_| out.len() < limit) else {
            break;
        };
        let parent = match commit.parent_count() {
            0 => None,
            _ => Some(commit.parent(0)?),
        };
        let before = parent
            .as_ref()
            .and_then(|p| git::blob_at(repo, p.id(), folder, path));
        if here != before {
            out.push(RepoVersion {
                file_id: here.map(|id| id.to_string()),
                author: String::from_utf8_lossy(commit.author().name_bytes()).into_owned(),
                at: Timestamp::from_unix_millis(commit.time().seconds().saturating_mul(1_000))
                    .map_err(|_| git2::Error::from_str("a commit without a readable time"))?,
            });
        }
        here = before;
        next = parent;
    }
    Ok(out)
}

impl TeamKnowledgeService {
    pub(crate) fn repos_dir(&self) -> PathBuf {
        self.deps.clones_dir.join("repos")
    }

    pub(crate) fn repo_lock(&self, key: &str) -> Arc<tokio::sync::Mutex<()>> {
        lock(&self.repo_locks)
            .entry(key.to_owned())
            .or_default()
            .clone()
    }

    pub(crate) fn repo_path(&self, place: &FolderPlace) -> PathBuf {
        self.repos_dir().join(format!("{}.git", repo_key(place)))
    }

    /// Runs `read` on the copy of the place's repository; what fails in it is `TEAM_CLONE_FAILED`.
    async fn in_copy<T: Send + 'static>(
        &self,
        place: &FolderPlace,
        read: impl FnOnce(&Repository) -> Result<T, TeamError> + Send + 'static,
    ) -> Result<T, TeamError> {
        let path = self.repo_path(place);
        tokio::task::spawn_blocking(move || {
            read(&Repository::open_bare(path).map_err(|_| copy_failed())?)
        })
        .await
        .map_err(|_| copy_failed())?
    }

    // spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-2
    // spec: ordin-desktop/components/RegisterService#RGS-GS-4
    /// The place a repository's address means: always the folder `architecture-register` at its top, on
    /// its default branch.
    pub async fn repo_place(&self, address: &str) -> Result<FolderPlace, TeamError> {
        let (host, repository) = read_address(address).ok_or_else(unsuitable)?;
        if crate::server_items::is_server(&host) {
            return Err(unsuitable());
        }
        let branch = self.default_branch_of(&host, &repository).await?;
        // Read back, so that the limits of each part are those of the type (ST-RG-3).
        let place: FolderPlace = serde_json::from_value(serde_json::json!({
            "host": host,
            "repository": repository,
            "branch": branch,
            "folder": REGISTER_FOLDER,
        }))
        .map_err(|_| unsuitable())?;
        check_place(&place)?;
        Ok(place)
    }

    /// What the person may do in the repository, by the rule of §B step 3.
    pub async fn repo_access(&self, place: &FolderPlace) -> Result<SharedAccess, TeamError> {
        check_place(place)?;
        Ok(
            match self.access_of(&place.host, &place.repository).await? {
                TeamAccess::ReadWrite => SharedAccess::ReadWrite,
                TeamAccess::ReadOnly => SharedAccess::ReadOnly,
            },
        )
    }

    // spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-1
    /// Fetches the place's branch into the one copy of its repository.
    pub async fn repo_fetch(&self, place: &FolderPlace) -> Result<RepoTip, TeamError> {
        check_place(place)?;
        let started = Instant::now();
        let copy_lock = self.repo_lock(&repo_key(place));
        let held = copy_lock.lock().await;
        self.start_from_workspace(place).await;
        let tip = self
            .fetch(
                self.repo_path(place),
                &place.host,
                &place.repository,
                &place.branch,
            )
            .await?;
        drop(held);
        tracing::info!(target: "ordin::team_knowledge", elapsed_ms = started.elapsed().as_millis() as u64, "team.repo_fetched");
        let Some(tip) = tip else {
            return Ok(RepoTip {
                commit: None,
                tree: None,
            });
        };
        let folder = place.folder.clone();
        let tree = self
            .in_copy(place, move |repo| {
                folder_tree(repo, tip, &folder).map_err(|_| copy_failed())
            })
            .await?;
        Ok(RepoTip {
            commit: Some(tip.to_string()),
            tree: tree.map(|t| t.to_string()),
        })
    }

    /// The first copy of a repository that a team workspace is in starts from the workspace's own copy, so
    /// that only what is newer is fetched from the host. What fails here is fetched instead.
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-7
    pub(crate) async fn start_from_workspace(&self, place: &FolderPlace) {
        let to = self.repo_path(place);
        if to.exists() {
            return;
        }
        let Ok(pool) = self.pool() else { return };
        let Ok(bindings) = crate::store::bindings(pool).await else {
            return;
        };
        let own = bindings.into_iter().find(|b| {
            b.host.eq_ignore_ascii_case(&place.host)
                && b.repository.eq_ignore_ascii_case(&place.repository)
                && b.branch == place.branch
                && self.clone_path(b.workspace_id).exists()
        });
        let Some(own) = own else { return };
        // The workspace's copy is not tidied while it is read. A long get holds it: then the host is asked.
        let workspace = self.workspace_lock(own.workspace_id);
        let Ok(_held) = tokio::time::timeout(COPY_WAIT, workspace.lock_owned()).await else {
            return;
        };
        let from = self.clone_path(own.workspace_id);
        let url = self.remote_url(&place.host, &place.repository);
        let branch = place.branch.clone();
        let copied =
            tokio::task::spawn_blocking(move || git::copy_branch(&from, &to, &url, &branch)).await;
        if !matches!(copied, Ok(Ok(()))) {
            tracing::info!(target: "ordin::team_knowledge", "team.repo_not_copied");
        }
    }

    /// The files of the place's folder at `commit`, from the copy.
    pub async fn repo_list(
        &self,
        place: &FolderPlace,
        commit: &str,
    ) -> Result<Vec<RepoFile>, TeamError> {
        let commit = Oid::from_str(commit).map_err(|_| copy_failed())?;
        let folder = place.folder.clone();
        self.in_copy(place, move |repo| {
            list(repo, commit, &folder).map_err(|_| copy_failed())
        })
        .await
    }

    /// The bytes of each file, in the order asked; one above `max_bytes` is `TEAM_FILE_UNREADABLE`.
    pub async fn repo_read(
        &self,
        place: &FolderPlace,
        file_ids: &[String],
        max_bytes: u64,
    ) -> Result<Vec<Vec<u8>>, TeamError> {
        let ids = file_ids
            .iter()
            .map(|id| Oid::from_str(id).map_err(|_| copy_failed()))
            .collect::<Result<Vec<_>, _>>()?;
        self.in_copy(place, move |repo| {
            ids.into_iter()
                .map(|id| {
                    git::read_blob(repo, id, max_bytes)
                        .map_err(|_| copy_failed())?
                        .ok_or_else(|| TeamError::permanent("TEAM_FILE_UNREADABLE"))
                })
                .collect()
        })
        .await
    }

    /// Writes the changes below the place's folder and one commit on `parent`. No branch is moved. The
    /// path in the answer is the copy, for the Push Service.
    pub async fn repo_commit(
        &self,
        place: &FolderPlace,
        parent: Option<&str>,
        changes: Vec<(String, Option<Vec<u8>>)>,
        message: &str,
    ) -> Result<(PathBuf, RepoCommit), TeamError> {
        let parent = parent
            .map(Oid::from_str)
            .transpose()
            .map_err(|_| copy_failed())?;
        let name = self.person_name().await;
        let email = self.deps.repos.person().await.ok().and_then(|p| p.email);
        let (folder, message) = (place.folder.clone(), message.to_owned());
        let copy_lock = self.repo_lock(&repo_key(place));
        let _held = copy_lock.lock().await;
        let commit = self
            .in_copy(place, move |repo| {
                write_commit(repo, parent, &folder, &changes, (&name, email), &message)
                    .map_err(|_| copy_failed())
            })
            .await?;
        Ok((self.repo_path(place), commit))
    }

    /// True when the branch, as last fetched, has `commit`.
    pub async fn repo_contains(
        &self,
        place: &FolderPlace,
        commit: &str,
    ) -> Result<bool, TeamError> {
        let commit = Oid::from_str(commit).map_err(|_| copy_failed())?;
        let branch = branch_ref(place);
        self.in_copy(place, move |repo| {
            Ok(repo
                .refname_to_id(&branch)
                .is_ok_and(|tip| git::contains(repo, tip, commit)))
        })
        .await
    }

    /// The last `limit` versions of a file of the folder, newest first, from the tip last fetched.
    pub async fn repo_history(
        &self,
        place: &FolderPlace,
        path: &str,
        limit: u32,
    ) -> Result<Vec<RepoVersion>, TeamError> {
        let (branch, folder, path) = (branch_ref(place), place.folder.clone(), path.to_owned());
        self.in_copy(place, move |repo| {
            let Ok(tip) = repo.refname_to_id(&branch) else {
                return Ok(Vec::new());
            };
            versions(repo, tip, &folder, &path, limit as usize).map_err(|_| copy_failed())
        })
        .await
    }

    // spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-1
    /// The places that registers use now. A copy that none of them needs is removed.
    pub async fn repos_in_use(&self, places: Vec<FolderPlace>) {
        *lock(&self.repos_used) = places.iter().map(repo_key).collect();
        let Ok(copies) = std::fs::read_dir(self.repos_dir()) else {
            return;
        };
        for path in copies.filter_map(|c| Some(c.ok()?.path())) {
            let Some(key) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let copy_lock = self.repo_lock(key);
            let _held = copy_lock.lock().await;
            // Asked with the lock held: a later call may have named the place meanwhile.
            if !lock(&self.repos_used).contains(key) {
                self.tidying.remove_copy(&path);
            }
        }
    }
}

fn write_commit(
    repo: &Repository,
    parent: Option<Oid>,
    folder: &str,
    changes: &[(String, Option<Vec<u8>>)],
    (name, email): (&str, Option<String>),
    message: &str,
) -> Result<RepoCommit, GitFailure> {
    let author = git2::Signature::now(name, &git::author_email(repo, email))
        .map_err(|_| GitFailure::Disk)?;
    let mut blobs = Vec::with_capacity(changes.len());
    let mut file_ids = Vec::new();
    for (path, bytes) in changes {
        let id = match bytes {
            Some(bytes) => Some(git::write_blob(repo, bytes)?),
            None => None,
        };
        if let Some(id) = id {
            file_ids.push((path.clone(), id.to_string()));
        }
        blobs.push((path.clone(), id));
    }
    // Every part of a path is a name that Git accepts, so none leaves the folder.
    let commit = git::commit(repo, parent, folder, &blobs, &author, message)?;
    let tree = folder_tree(repo, commit, folder)?.ok_or(GitFailure::Disk)?;
    Ok(RepoCommit {
        commit: commit.to_string(),
        tree: tree.to_string(),
        file_ids,
    })
}
