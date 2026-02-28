//! A GitHub repository downloaded to this computer (ProjectService.md PRJ-CL-1 to PRJ-CL-9): its
//! branches listed, one branch cloned into a folder with progress and cancel, the clone remembered,
//! and later moved to the operating system's bin. The token is used only inside the credentials
//! callback and never reaches `origin`, a log, an error or the progress.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use git2::{
    build::RepoBuilder, Cred, Direction, ErrorClass, ErrorCode, FetchOptions, RemoteCallbacks,
};
use ordin_types::domain::CredentialKind;

use crate::error::ProjectError;
use crate::service::{lock, ProjectService};
use crate::types::{CloneId, CloneProgress, CloneRemovalFacts, CloneState, RemoteBranches};
use ordin_types::time::Timestamp;
use sqlx::Row;

/// The progress of every clone still kept, by id (PRJ-CL-6).
#[derive(Default)]
pub(crate) struct Clones {
    entries: HashMap<CloneId, Arc<Entry>>,
}

struct Entry {
    target: PathBuf,
    cancel: Arc<AtomicBool>,
    /// Set with `cancel` when nothing arrived for `GIT_NETWORK_TIMEOUT`: a failure, not a stop.
    stalled: AtomicBool,
    progress: Mutex<CloneProgress>,
    ended: Mutex<Option<Instant>>,
}

impl Entry {
    fn running(&self) -> bool {
        lock(&self.ended).is_none()
    }

    fn end(&self, state: CloneState, path: Option<String>, error: Option<ProjectError>) {
        {
            let mut progress = lock(&self.progress);
            progress.state = state;
            progress.path = path;
            progress.error = error;
        }
        *lock(&self.ended) = Some(Instant::now());
    }
}

/// Where the git traffic of one repository goes, and with what.
#[derive(Clone)]
struct Route {
    /// The address libgit2 connects to.
    url: String,
    /// A GitHub SSH key the person chose (PROJ-SSH-1); no token then.
    ssh_key: Option<PathBuf>,
    /// Test only: the stand-in host's token (PROJ-SEAM-2).
    test_token: Option<String>,
    /// Test only: the stand-in host's address, under which the token may go.
    test_address: Option<String>,
}

impl Route {
    /// The token goes only to https on github.com, or under the test host's address.
    fn allows(&self, url: &str) -> bool {
        if let Some(address) = &self.test_address {
            return url.starts_with(address.as_str());
        }
        crate::remote::https_host(url).as_deref() == Some(crate::ssh::GITHUB_HOST)
    }
}

/// Why one attempt stopped.
enum Failure {
    /// GitHub asked for a credential and the attempt had none (PRJ-CL-4 step 2).
    NeedsToken,
    Error(ProjectError),
}

impl From<ProjectError> for Failure {
    fn from(error: ProjectError) -> Self {
        Failure::Error(error)
    }
}

/// The credentials of one attempt: none at first, then the token, offered once.
fn callbacks<'a>(
    route: &'a Route,
    token: Option<&'a str>,
    asked: Arc<AtomicBool>,
) -> RemoteCallbacks<'a> {
    let mut callbacks = RemoteCallbacks::new();
    match &route.ssh_key {
        Some(key) => crate::ssh::add_callbacks(&mut callbacks, key),
        None => {
            let offered = AtomicBool::new(false);
            callbacks.credentials(move |url, _, _| {
                asked.store(true, Ordering::SeqCst);
                match token {
                    Some(token) if route.allows(url) && !offered.swap(true, Ordering::SeqCst) => {
                        Cred::userpass_plaintext("x-access-token", token)
                    }
                    _ => Err(git2::Error::new(
                        ErrorCode::Auth,
                        ErrorClass::Http,
                        "no credential",
                    )),
                }
            });
        }
    }
    callbacks
}

/// A libgit2 failure of a listing or a clone (PRJ-CL-4 step 3, PRJ-CL-5 error mapping). The message
/// is read for the HTTP status and the OS error only; it is never kept.
fn clone_failed(error: &git2::Error, token: bool, asked: bool) -> Failure {
    let text = error.message().to_ascii_lowercase();
    if text.contains("429") || (text.contains("403") && text.contains("rate limit")) {
        return Failure::Error(ProjectError::RateLimited);
    }
    if asked && !token {
        return Failure::NeedsToken;
    }
    if (asked && token) || error.code() == ErrorCode::Auth || text.contains("404") {
        return Failure::Error(ProjectError::CloneNotFound);
    }
    if error.class() == ErrorClass::Reference && error.code() == ErrorCode::NotFound {
        return Failure::Error(ProjectError::CloneBranchGone);
    }
    if [
        "no space left",
        "not enough space",
        "permission denied",
        "access is denied",
        "read-only file system",
    ]
    .iter()
    .any(|said| text.contains(said))
    {
        return Failure::Error(ProjectError::CloneDisk);
    }
    crate::log::git_failed(match error.class() {
        ErrorClass::Net | ErrorClass::Http | ErrorClass::Ssl | ErrorClass::Ssh => "network",
        _ => "other",
    });
    match error.class() {
        ErrorClass::Net | ErrorClass::Http | ErrorClass::Ssl | ErrorClass::Ssh | ErrorClass::Os => {
            Failure::Error(ProjectError::RemoteUnreachable)
        }
        _ => Failure::Error(ProjectError::GitFailed),
    }
}

/// A file-system failure while making the clone's folders.
fn disk_failed(error: &std::io::Error) -> ProjectError {
    use std::io::ErrorKind;
    match error.kind() {
        ErrorKind::StorageFull | ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
            ProjectError::CloneDisk
        }
        _ => ProjectError::GitFailed,
    }
}

/// `refs/heads/*` and the remote `HEAD` target, by connecting for fetch as `git ls-remote` does.
fn list_heads(
    route: &Route,
    token: Option<&str>,
) -> Result<(Vec<String>, Option<String>), Failure> {
    let asked = Arc::new(AtomicBool::new(false));
    let mut remote = git2::Remote::create_detached(route.url.as_str())
        .map_err(|_| Failure::Error(ProjectError::GitFailed))?;
    let connection = remote
        .connect_auth(
            Direction::Fetch,
            Some(callbacks(route, token, asked.clone())),
            None,
        )
        .map_err(|e| clone_failed(&e, token.is_some(), asked.load(Ordering::SeqCst)))?;
    let heads = connection
        .list()
        .map_err(|e| clone_failed(&e, token.is_some(), false))?
        .iter()
        .filter_map(|head| head.name().strip_prefix("refs/heads/").map(str::to_owned))
        .collect();
    let default = connection.default_branch().ok().and_then(|name| {
        name.as_str()
            .ok()
            .and_then(|name| name.strip_prefix("refs/heads/"))
            .map(str::to_owned)
    });
    Ok((heads, default))
}

/// PRJ-CL-4 step 4: the default first, the rest by byte order, at most `CLONE_BRANCHES_MAX`.
fn ordered(
    mut heads: Vec<String>,
    head: Option<String>,
) -> Result<(String, Vec<String>, bool), ProjectError> {
    heads.sort();
    heads.dedup();
    let default = head
        .filter(|name| heads.contains(name))
        .or_else(|| heads.iter().find(|name| *name == "main").cloned())
        .or_else(|| heads.first().cloned())
        .ok_or(ProjectError::CloneEmpty)?;
    heads.retain(|name| *name != default);
    heads.insert(0, default.clone());
    let truncated = heads.len() > crate::CLONE_BRANCHES_MAX;
    heads.truncate(crate::CLONE_BRANCHES_MAX);
    Ok((default, heads, truncated))
}

/// PRJ-CL-5 check 1: 1–255 bytes, no control character, valid as `refs/heads/<branch>`.
fn branch_ok(branch: &str) -> bool {
    (1..=255).contains(&branch.len())
        && !branch.chars().any(char::is_control)
        && git2::Reference::is_valid_name(&format!("refs/heads/{branch}"))
}

/// The partial folder of a clone: `<parent>/.<name>.ordin-partial-<CloneId>`.
fn partial_folder(parent: &Path, name: &str, id: CloneId) -> PathBuf {
    parent.join(format!(".{name}.ordin-partial-{}", id.0))
}

/// Whether a folder name is a partial clone's (PRJ-CL-6).
fn is_partial(name: &str) -> bool {
    name.starts_with('.') && name.contains(".ordin-partial-")
}

/// `gap` ±20 %.
fn jittered(gap: Duration) -> Duration {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or_default();
    let factor = 0.8 + f64::from(nanos % 401) / 1000.0;
    gap.mul_f64(factor)
}

impl ProjectService {
    /// The route of `owner/name`: a test's stand-in, the SSH address with a chosen key, or HTTPS.
    fn clone_route(&self, repository: &str) -> Route {
        #[cfg(any(test, feature = "test-support"))]
        {
            let tunables = lock(&self.tunables);
            // spec: ordin-desktop/components/ProjectService#PROJ-SEAM-3
            if let Some(local) = &tunables.local_remote {
                return Route {
                    url: local.clone(),
                    ssh_key: None,
                    test_token: None,
                    test_address: None,
                };
            }
            // spec: ordin-desktop/components/ProjectService#PROJ-SEAM-2
            if let Some(host) = &tunables.test_host {
                return Route {
                    url: format!("{}{repository}.git", host.address),
                    ssh_key: None,
                    test_token: Some(host.token.clone()),
                    test_address: Some(host.address.clone()),
                };
            }
        }
        // spec: ordin-desktop/components/ProjectService#PROJ-SSH-1
        if let Some(key) = crate::ssh::chosen_key() {
            crate::ssh::refresh_port_if_stale();
            return Route {
                url: crate::ssh::github_ssh_url(repository),
                ssh_key: Some(key),
                test_token: None,
                test_address: None,
            };
        }
        Route {
            url: format!("https://github.com/{repository}.git"),
            ssh_key: None,
            test_token: None,
            test_address: None,
        }
    }

    /// The token for one operation, from Identity, dropped after it (§3 step 2).
    async fn clone_token(&self, route: &Route) -> Result<String, ProjectError> {
        if let Some(token) = &route.test_token {
            return Ok(token.clone());
        }
        let token = self
            .identity
            .access_token(CredentialKind::Github, None)
            .await
            .map_err(crate::remote::cred_failed)?;
        Ok(token.token.expose().to_owned())
    }

    /// `CLONE_PARENT_DEFAULT`, or the test's.
    pub(crate) fn clone_parent(&self) -> Result<PathBuf, ProjectError> {
        lock(&self.tunables)
            .clone_parent
            .clone()
            .ok_or(ProjectError::CloneTargetRefused)
    }

    /// PRJ-CL-4: the branches of a GitHub repository. Nothing is written to disk.
    // spec: ordin-desktop/components/ProjectService#PRJ-CL-4
    pub async fn remote_branches(&self, address: &str) -> Result<RemoteBranches, ProjectError> {
        let repository =
            crate::ssh::github_repository(address).ok_or(ProjectError::CloneAddressInvalid)?;
        let route = Arc::new(self.clone_route(&repository));
        let limit = lock(&self.tunables).network_timeout;
        let anonymous = route.clone();
        let first = crate::git::network(limit, move |_| Ok(list_heads(&anonymous, None))).await?;
        let (heads, head) = match first {
            Ok(found) => found,
            Err(Failure::Error(error)) => return Err(error),
            Err(Failure::NeedsToken) => {
                let token = self.clone_token(&route).await?;
                let signed = route.clone();
                crate::git::network(limit, move |_| Ok(list_heads(&signed, Some(&token))))
                    .await?
                    .map_err(|failure| match failure {
                        Failure::Error(error) => error,
                        Failure::NeedsToken => ProjectError::CloneNotFound,
                    })?
            }
        };
        let (default_branch, branches, truncated) = ordered(heads, head)?;
        let default_parent = self.clone_parent()?.display().to_string();
        Ok(RemoteBranches {
            repository,
            default_branch,
            branches,
            truncated,
            default_parent,
        })
    }

    /// PRJ-CL-5: checks the request, then clones on a blocking thread and returns at once.
    // spec: ordin-desktop/components/ProjectService#PRJ-CL-5
    pub async fn start_clone(
        &self,
        address: &str,
        branch: &str,
        parent: Option<PathBuf>,
    ) -> Result<CloneId, ProjectError> {
        let repository =
            crate::ssh::github_repository(address).ok_or(ProjectError::CloneAddressInvalid)?;
        if !branch_ok(branch) {
            return Err(ProjectError::CloneBranchGone);
        }
        let chosen = parent.is_some();
        let parent = match parent {
            Some(parent) => parent,
            None => self.clone_parent()?,
        };
        if !parent.is_absolute() || self.rules.is_protected_location(&parent) {
            return Err(ProjectError::CloneTargetRefused);
        }
        if chosen {
            if !parent.is_dir() {
                return Err(ProjectError::CloneTargetRefused);
            }
        } else {
            std::fs::create_dir_all(&parent).map_err(|e| disk_failed(&e))?;
        }
        let parent = ordin_types::paths::plain_form(parent);
        let name = repository
            .rsplit('/')
            .next()
            .unwrap_or(&repository)
            .to_owned();
        let target = parent.join(&name);
        let id = CloneId(uuid::Uuid::now_v7());

        let existing = if target.exists() {
            let same = crate::git::origin_url(&target)
                .ok()
                .flatten()
                .and_then(|url| crate::ssh::github_repository(&url))
                .is_some_and(|found| found == repository);
            let empty_folder = target.is_dir()
                && std::fs::read_dir(&target).is_ok_and(|mut entries| entries.next().is_none());
            if !same && !empty_folder {
                return Err(ProjectError::CloneTargetTaken);
            }
            same
        } else {
            false
        };

        let entry = Arc::new(Entry {
            target: target.clone(),
            cancel: Arc::new(AtomicBool::new(false)),
            stalled: AtomicBool::new(false),
            progress: Mutex::new(CloneProgress {
                state: CloneState::Running,
                received_objects: 0,
                total_objects: 0,
                received_bytes: 0,
                path: None,
                existing,
                error: None,
            }),
            ended: Mutex::new(None),
        });
        {
            let mut clones = lock(&self.clones);
            clones.prune();
            if !existing {
                let running: Vec<_> = clones.entries.values().filter(|e| e.running()).collect();
                if running.len() >= crate::CLONES_RUNNING_MAX
                    || running.iter().any(|e| e.target == target)
                {
                    return Err(ProjectError::CloneBusy);
                }
            }
            clones.entries.insert(id, entry.clone());
        }
        if existing {
            entry.end(CloneState::Done, Some(target.display().to_string()), None);
            return Ok(id);
        }
        crate::log::clone_started(id);
        let Some(me) = self.me.upgrade() else {
            entry.end(CloneState::Failed, None, Some(ProjectError::GitFailed));
            return Ok(id);
        };
        let branch = branch.to_owned();
        tokio::spawn(async move {
            me.run_clone(id, entry, repository, branch, parent, name)
                .await;
        });
        Ok(id)
    }

    /// The clone itself: attempts, the rename into place, and the end state.
    async fn run_clone(
        self: Arc<Self>,
        id: CloneId,
        entry: Arc<Entry>,
        repository: String,
        branch: String,
        parent: PathBuf,
        name: String,
    ) {
        let started = Instant::now();
        let partial = partial_folder(&parent, &name, id);
        let outcome = self
            .clone_attempts(&entry, &repository, &branch, &partial)
            .await
            .and_then(|()| {
                if entry.target.exists() {
                    // Only an empty folder was accepted at the check; anything since is taken.
                    let empty = std::fs::read_dir(&entry.target)
                        .is_ok_and(|mut entries| entries.next().is_none());
                    if !empty || std::fs::remove_dir(&entry.target).is_err() {
                        return Err(ProjectError::CloneTargetTaken);
                    }
                }
                std::fs::rename(&partial, &entry.target).map_err(|e| disk_failed(&e))
            });
        let outcome = match outcome {
            Ok(()) => self
                .record_clone(&entry.target, &repository, &branch)
                .await
                .map(|()| entry.target.display().to_string()),
            Err(error) => Err(error),
        };
        let objects = lock(&entry.progress).received_objects;
        let elapsed_ms = started.elapsed().as_millis() as u64;
        match outcome {
            Ok(path) => {
                crate::log::clone_ended(id, "done", None, objects, elapsed_ms);
                entry.end(CloneState::Done, Some(path), None);
            }
            Err(error) => {
                if partial.exists() && std::fs::remove_dir_all(&partial).is_err() {
                    crate::log::clone_cleanup_failed(id);
                }
                if entry.stalled.load(Ordering::SeqCst) {
                    crate::log::clone_ended(
                        id,
                        "failed",
                        Some("PROJ_REMOTE_UNREACHABLE"),
                        objects,
                        elapsed_ms,
                    );
                    entry.end(
                        CloneState::Failed,
                        None,
                        Some(ProjectError::RemoteUnreachable),
                    );
                } else if entry.cancel.load(Ordering::SeqCst) {
                    crate::log::clone_ended(id, "cancelled", None, objects, elapsed_ms);
                    entry.end(CloneState::Cancelled, None, None);
                } else {
                    let code = error.code();
                    crate::log::clone_ended(id, "failed", Some(code), objects, elapsed_ms);
                    entry.end(CloneState::Failed, None, Some(error));
                }
            }
        }
    }

    /// PRJ-CL-5 steps 1 and 2, with `CLONE_NETWORK_ATTEMPTS` while no object has arrived.
    async fn clone_attempts(
        &self,
        entry: &Arc<Entry>,
        repository: &str,
        branch: &str,
        partial: &Path,
    ) -> Result<(), ProjectError> {
        let route = Arc::new(self.clone_route(repository));
        let origin = format!("https://github.com/{repository}.git");
        let (gap, limit) = {
            let tunables = lock(&self.tunables);
            (tunables.clone_retry_gap, tunables.network_timeout)
        };
        let mut token: Option<String> = None;
        let mut attempt = 1;
        loop {
            if partial.exists() {
                std::fs::remove_dir_all(partial).map_err(|e| disk_failed(&e))?;
            }
            let (step_route, entry_for, branch, origin, partial_for, offered) = (
                route.clone(),
                entry.clone(),
                branch.to_owned(),
                origin.clone(),
                partial.to_path_buf(),
                token.clone(),
            );
            // PRJ-CL-5: `GIT_NETWORK_TIMEOUT` with nothing received stops the attempt. libgit2's own read
            // timeout is process-wide and `unsafe`, so the stall is watched from here instead.
            let watchdog = tokio::spawn(watch_stall(entry.clone(), limit));
            let result = crate::git::blocking(move || {
                Ok(clone_once(
                    &step_route,
                    offered.as_deref(),
                    &entry_for,
                    &branch,
                    &origin,
                    &partial_for,
                ))
            })
            .await?;
            watchdog.abort();
            match result {
                Ok(()) => return Ok(()),
                Err(Failure::NeedsToken) if token.is_none() => {
                    token = Some(self.clone_token(&route).await?);
                }
                Err(Failure::NeedsToken) => return Err(ProjectError::CloneNotFound),
                Err(Failure::Error(ProjectError::RemoteUnreachable))
                    if attempt < crate::CLONE_NETWORK_ATTEMPTS
                        && lock(&entry.progress).received_objects == 0
                        && !entry.cancel.load(Ordering::SeqCst) =>
                {
                    tokio::time::sleep(jittered(gap * attempt)).await;
                    attempt += 1;
                }
                Err(Failure::Error(error)) => return Err(error),
            }
        }
    }

    /// PRJ-CL-6: the progress of a clone still kept.
    // spec: ordin-desktop/components/ProjectService#PRJ-CL-6
    pub fn clone_progress(&self, id: CloneId) -> Result<CloneProgress, ProjectError> {
        let mut clones = lock(&self.clones);
        clones.prune();
        let entry = clones.entries.get(&id).ok_or(ProjectError::CloneUnknown)?;
        let progress = lock(&entry.progress).clone();
        Ok(progress)
    }

    /// PRJ-CL-6: asks a running clone to stop; an ended clone is left as it is.
    // spec: ordin-desktop/components/ProjectService#PRJ-CL-6
    pub fn cancel_clone(&self, id: CloneId) -> Result<(), ProjectError> {
        let mut clones = lock(&self.clones);
        clones.prune();
        let entry = clones.entries.get(&id).ok_or(ProjectError::CloneUnknown)?;
        if entry.running() {
            entry.cancel.store(true, Ordering::SeqCst);
        }
        Ok(())
    }

    /// PRJ-CL-6: the partial folders a stopped program left directly inside the default parent.
    // spec: ordin-desktop/components/ProjectService#PRJ-CL-6
    pub(crate) fn remove_partial_clones(&self) {
        let Ok(parent) = self.clone_parent() else {
            return;
        };
        let Ok(entries) = std::fs::read_dir(&parent) else {
            return;
        };
        for entry in entries.flatten() {
            let partial = entry.file_name().to_str().is_some_and(is_partial);
            if partial && entry.path().is_dir() {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }

    /// PRJ-CL-7: remembers a folder Ordin made; a row on the same path is replaced.
    // spec: ordin-desktop/components/ProjectService#PRJ-CL-7
    async fn record_clone(
        &self,
        path: &Path,
        repository: &str,
        branch: &str,
    ) -> Result<(), ProjectError> {
        sqlx::query(
            "INSERT INTO downloaded_repositories (path, repository, branch, cloned_at) \
             VALUES (?1, ?2, ?3, ?4) ON CONFLICT (path) DO UPDATE SET \
             repository = ?2, branch = ?3, cloned_at = ?4",
        )
        .bind(path.display().to_string())
        .bind(repository)
        .bind(branch)
        .bind(Timestamp::now().to_string())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// The recorded `owner/name` of a folder, when it has a row and its `origin` still names it.
    async fn downloaded_repository(&self, path: &Path) -> Result<Option<String>, ProjectError> {
        let path = ordin_types::paths::plain_form(path.to_path_buf());
        let row = sqlx::query("SELECT repository FROM downloaded_repositories WHERE path = ?1")
            .bind(path.display().to_string())
            .fetch_optional(&self.pool)
            .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let recorded: String = row.try_get("repository")?;
        let probe = path.clone();
        let origin =
            crate::git::blocking(move || Ok(crate::git::origin_url(&probe).ok().flatten())).await?;
        let same = origin
            .and_then(|url| crate::ssh::github_repository(&url))
            .is_some_and(|found| found == recorded);
        Ok(same.then_some(recorded))
    }

    /// PRJ-CL-8: what removing the link of a folder would leave behind. Read-only; no network.
    // spec: ordin-desktop/components/ProjectService#PRJ-CL-8
    pub async fn clone_removal_facts(
        &self,
        path: &Path,
    ) -> Result<CloneRemovalFacts, ProjectError> {
        if self.downloaded_repository(path).await?.is_none() {
            return Ok(CloneRemovalFacts {
                downloaded_by_ordin: false,
                uncommitted_files: 0,
                unpushed_commits: 0,
                stashes: 0,
            });
        }
        let folder = path.to_path_buf();
        crate::git::blocking(move || unsaved_work(&folder)).await
    }

    /// PRJ-CL-9: moves a folder Ordin downloaded to the operating system's bin.
    // spec: ordin-desktop/components/ProjectService#PRJ-CL-9
    pub async fn delete_downloaded_copy(&self, path: &Path) -> Result<(), ProjectError> {
        if self.downloaded_repository(path).await?.is_none() {
            return Err(ProjectError::CloneNotDownloaded);
        }
        let path = ordin_types::paths::plain_form(path.to_path_buf());
        for row in crate::store::open_projects(&self.pool).await? {
            let folder = self.place_folder(row.project.place_id).await;
            if folder.is_ok_and(|folder| ordin_types::paths::plain_form(folder) == path) {
                self.close_project(row.project.id).await?;
            }
        }
        let moving = path.clone();
        crate::git::blocking(move || {
            trash::delete(&moving).map_err(|_| ProjectError::CloneBinUnavailable)
        })
        .await?;
        sqlx::query("DELETE FROM downloaded_repositories WHERE path = ?1")
            .bind(path.display().to_string())
            .execute(&self.pool)
            .await?;
        self.record(
            "downloaded_repository_deleted",
            None,
            None,
            "A repository Ordin downloaded was moved to the bin.",
            serde_json::json!({}),
        )
        .await;
        Ok(())
    }
}

/// PRJ-CL-8: changed files (untracked included, ignored not), commits on local branches that no
/// `refs/remotes/origin/*` reaches (each counted once), and stashes.
fn unsaved_work(folder: &Path) -> Result<CloneRemovalFacts, ProjectError> {
    let mut repo = crate::git::open(folder)?;
    let failed = |_| ProjectError::GitFailed;
    let mut options = git2::StatusOptions::new();
    options
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false);
    let uncommitted = repo
        .statuses(Some(&mut options))
        .map_err(failed)?
        .iter()
        .filter(|entry| {
            let status = entry.status();
            !status.is_ignored() && status != git2::Status::CURRENT
        })
        .count();
    let unpushed = {
        let mut walk = repo.revwalk().map_err(failed)?;
        let mut pushed_any = false;
        for branch in repo
            .branches(Some(git2::BranchType::Local))
            .map_err(failed)?
        {
            let (branch, _) = branch.map_err(failed)?;
            if let Some(tip) = branch.get().target() {
                walk.push(tip).map_err(failed)?;
                pushed_any = true;
            }
        }
        if pushed_any {
            for reference in repo
                .references_glob("refs/remotes/origin/*")
                .map_err(failed)?
            {
                let reference = reference.map_err(failed)?;
                if let Some(tip) = reference.target() {
                    walk.hide(tip).map_err(failed)?;
                }
            }
            walk.count()
        } else {
            0
        }
    };
    let mut stashes = 0usize;
    repo.stash_foreach(|_, _, _| {
        stashes += 1;
        true
    })
    .map_err(failed)?;
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    Ok(CloneRemovalFacts {
        downloaded_by_ordin: true,
        uncommitted_files: count(uncommitted),
        unpushed_commits: count(unpushed),
        stashes: count(stashes),
    })
}

/// One clone attempt into the partial folder; `origin` is then the HTTPS address (SA-CL-04).
fn clone_once(
    route: &Route,
    token: Option<&str>,
    entry: &Entry,
    branch: &str,
    origin: &str,
    partial: &Path,
) -> Result<(), Failure> {
    let asked = Arc::new(AtomicBool::new(false));
    let mut remote_callbacks = callbacks(route, token, asked.clone());
    let cancel = entry.cancel.clone();
    remote_callbacks.transfer_progress(move |stats| {
        let mut progress = lock(&entry.progress);
        progress.received_objects = stats.received_objects() as u64;
        progress.total_objects = stats.total_objects() as u64;
        progress.received_bytes = stats.received_bytes() as u64;
        !cancel.load(Ordering::SeqCst)
    });
    let mut options = FetchOptions::new();
    options.remote_callbacks(remote_callbacks);
    let repo = RepoBuilder::new()
        .branch(branch)
        .fetch_options(options)
        .clone(&route.url, partial)
        .map_err(|e| {
            if entry.cancel.load(Ordering::SeqCst) {
                Failure::Error(ProjectError::GitFailed)
            } else {
                clone_failed(&e, token.is_some(), asked.load(Ordering::SeqCst))
            }
        })?;
    repo.remote_set_url("origin", origin)
        .map_err(|_| Failure::Error(ProjectError::GitFailed))?;
    Ok(())
}

/// Stops a clone through its progress callback once nothing has arrived for `limit`.
async fn watch_stall(entry: Arc<Entry>, limit: Duration) {
    let step = (limit / 4).max(Duration::from_millis(10));
    let mut last = (u64::MAX, u64::MAX);
    let mut since = Instant::now();
    loop {
        tokio::time::sleep(step).await;
        let now = {
            let progress = lock(&entry.progress);
            (progress.received_objects, progress.received_bytes)
        };
        if now != last {
            last = now;
            since = Instant::now();
        } else if since.elapsed() >= limit {
            entry.stalled.store(true, Ordering::SeqCst);
            entry.cancel.store(true, Ordering::SeqCst);
            return;
        }
    }
}

impl Clones {
    /// Drops the progress of clones ended more than `CLONE_PROGRESS_KEPT` ago.
    fn prune(&mut self) {
        self.entries.retain(|_, entry| {
            lock(&entry.ended).is_none_or(|ended| ended.elapsed() < crate::CLONE_PROGRESS_KEPT)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_branch_comes_first_and_the_rest_by_byte_order() {
        let heads = vec![
            "zeta".into(),
            "main".into(),
            "Alpha".into(),
            "release".into(),
        ];
        let (default, branches, truncated) =
            ordered(heads.clone(), Some("release".into())).unwrap();
        assert_eq!(default, "release");
        assert_eq!(branches, ["release", "Alpha", "main", "zeta"]);
        assert!(!truncated);
        let (default, _, _) = ordered(heads.clone(), None).unwrap();
        assert_eq!(default, "main");
        let (default, _, _) = ordered(vec!["b".into(), "a".into()], None).unwrap();
        assert_eq!(default, "a");
        assert_eq!(
            ordered(Vec::new(), None).unwrap_err().code(),
            "PROJ_CLONE_EMPTY"
        );
    }

    #[test]
    fn a_branch_list_beyond_the_limit_is_cut() {
        let heads = (0..crate::CLONE_BRANCHES_MAX + 2)
            .map(|n| format!("b{n:05}"))
            .collect();
        let (_, branches, truncated) = ordered(heads, None).unwrap();
        assert_eq!(branches.len(), crate::CLONE_BRANCHES_MAX);
        assert!(truncated);
    }

    #[test]
    fn branch_names_are_checked_as_git_does() {
        for good in ["main", "release/1.0", "feature-x"] {
            assert!(branch_ok(good), "{good}");
        }
        let long = "a".repeat(256);
        for bad in [
            "",
            "a..b",
            "bad name\u{7}",
            "-x/../y",
            long.as_str(),
            "x.lock",
        ] {
            assert!(!branch_ok(bad), "{bad:?}");
        }
    }

    #[test]
    fn only_partial_folders_are_partial() {
        assert!(is_partial(".portal.ordin-partial-0190"));
        assert!(!is_partial("portal"));
        assert!(!is_partial("portal.ordin-partial-0190"));
    }

    #[test]
    fn jitter_stays_within_a_fifth() {
        for _ in 0..50 {
            let gap = jittered(Duration::from_secs(2));
            assert!(gap >= Duration::from_millis(1600) && gap <= Duration::from_millis(2400));
        }
    }
}
