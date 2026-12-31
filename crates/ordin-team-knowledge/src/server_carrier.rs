//! The team server carrier (TeamCarrier.md, Internal Logic 4 to 6).
//!
//! A server-carried workspace keeps a local mirror in the place a team folder keeps its clone: a bare
//! repository on this computer only, which the feed writes and nothing pushes. The get and the share
//! of the Team Knowledge Service read a tip and plan a set of changed paths; both work on the mirror
//! as they do on a clone, so there is one sync cycle and one set of rules for both carriers.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::Duration;

use git2::{Oid, Repository, Signature};
use ordin_types::domain::register::{
    TeamChange, TeamChangeSet, TeamFileRef, TeamFunction, TeamPulledItem, TeamRevision, TeamRole,
};
use ordin_types::domain::TeamAccess;
use ordin_types::num::Sha256Hex;
use ordin_types::{ApprovalId, BackendId, TeamChangeSetId, TeamId, WorkspaceId};
use sha2::{Digest, Sha256};

use crate::carrier::{
    CarrierError, CarrierRef, CarrierRevision, CarrierStatus, Received, ShareBatch, TeamCarrier,
    WakeReason,
};
use crate::error::TeamError;
use crate::files;
use crate::git::{self, GitFailure};
use crate::model::TeamWorkspaceOpened;
use crate::ports::{TeamServerCallError, TeamServerHere, TeamServers};
use crate::server_items::{self, Decoded, ServerAddress};
use crate::service::{lock, TeamKnowledgeService};
use crate::store::{self, Binding, ShareScope};
use crate::text;

/// The safety timer beside the feed (Internal Logic 6).
pub(crate) const SAFETY_TIMER: Duration = Duration::from_secs(15 * 60);
/// A change set holds at most this many changes and about this many bytes of content: under the team
/// server's own limits of 2,000 and 8 MiB.
const SET_CHANGES: usize = 1_000;
const SET_BYTES: usize = 6 * 1024 * 1024;
/// The mirror's branch, where a clone keeps its fetched branch.
const MIRROR_REF: &str = "refs/remotes/origin/main";
/// The mirror's own setting: the revision its branch stands at.
const REVISION_KEY: &str = "ordin.revision";
/// A workspace's name, as the Workspace Service limits it, and how many are tried when one is taken.
const NAME_MAX_CHARS: usize = 80;
const NAME_TRIES: usize = 20;
/// The change set's author, as the Team Server limits it.
const AUTHOR_MAX_CHARS: usize = 120;

/// The connector's or the team server's code as the carrier's (Error Table).
pub(crate) fn call_error(e: &TeamServerCallError) -> TeamError {
    match e.code.as_str() {
        "TSRV_WORKSPACE_MOVED" => TeamError::permanent("TCAR_MOVED"),
        "TSRV_ROLE_REFUSED" => TeamError::permanent("TCAR_READ_ONLY"),
        "TSRV_NOT_A_MEMBER" => TeamError::permanent("TEAM_NO_ACCESS"),
        code if code.starts_with("TSRV_") && !e.retryable => {
            TeamError::permanent("TEAM_PUSH_FAILED")
        }
        _ => TeamError::of("TCAR_UNREACHABLE"),
    }
}

fn disk() -> TeamError {
    TeamError::permanent("TEAM_CLONE_FAILED")
}

/// Runs blocking work on the mirror.
async fn blocking<T, F>(work: F) -> Result<T, TeamError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, GitFailure> + Send + 'static,
{
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| disk())?
        .map_err(|_| disk())
}

fn failed(_: git2::Error) -> GitFailure {
    GitFailure::Disk
}

/// The mirror's branch and the revision it stands at; both absent before the first pull.
fn mirror_state(repo: &Repository) -> (Option<Oid>, i64) {
    let tip = repo.refname_to_id(MIRROR_REF).ok();
    let revision = repo
        .config()
        .ok()
        .and_then(|c| c.get_i64(REVISION_KEY).ok())
        .filter(|_| tip.is_some())
        .unwrap_or(0);
    (tip, revision)
}

/// One commit on the mirror's branch: `changes` as `author` made them at `at_ms`.
fn commit_on(
    repo: &Repository,
    parent: Option<Oid>,
    changes: &[git::Change],
    author: &str,
    at_ms: i64,
    message: &str,
) -> Result<Oid, GitFailure> {
    // An author Git would refuse (empty, or only brackets) is written as a neutral name.
    let when = git2::Time::new(at_ms / 1_000, 0);
    let signature = Signature::new(author, "team-knowledge@ordin.invalid", &when)
        .or_else(|_| Signature::new("A colleague", "team-knowledge@ordin.invalid", &when))
        .map_err(failed)?;
    let commit = git::commit(repo, parent, "", changes, &signature, message)?;
    // The second name is the one another local clone fetches (the Catalogue Service's team source).
    for name in [MIRROR_REF, "refs/heads/main"] {
        repo.reference(name, commit, true, "team server")
            .map_err(failed)?;
    }
    Ok(commit)
}

/// What a pull brought, by path, in revision order.
struct PulledPath {
    path: String,
    bytes: Option<PulledBytes>,
    revision: TeamRevision,
    author: String,
    at_ms: i64,
}

enum PulledBytes {
    Here(Vec<u8>),
    /// A downloaded file, removed after it is written to the mirror.
    File(PathBuf),
}

/// Files downloaded or prepared for one call, removed when it ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(dir: &Path) -> Result<Scratch, TeamError> {
        let path = dir.join(format!("files-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&path).map_err(|_| disk())?;
        Ok(Scratch(path))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl TeamKnowledgeService {
    /// The team servers, or the refusal of a build without them (Internal Logic 8).
    pub(crate) fn servers(&self) -> Result<Arc<dyn TeamServers>, TeamError> {
        self.deps
            .servers
            .clone()
            .ok_or_else(|| TeamError::permanent("SVC_NOT_IN_THIS_VERSION"))
    }

    /// The connected server of an address; one that is not connected cannot be reached.
    pub(crate) async fn server_here(&self, a: &ServerAddress) -> Result<TeamServerHere, TeamError> {
        self.servers()?
            .team_servers()
            .await
            .into_iter()
            .find(|s| s.backend == a.backend)
            .ok_or_else(|| TeamError::of("TCAR_UNREACHABLE"))
    }

    /// The local mirror of a server-carried workspace open on this desktop, by its address: where the
    /// Catalogue Service reads the workspace's agents (TW-SY-15).
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-15
    pub async fn mirror_of(&self, host: &str, repository: &str) -> Option<PathBuf> {
        let a = ServerAddress::parse(host, repository)?;
        store::bindings(self.pool().ok()?)
            .await
            .ok()?
            .into_iter()
            .find(|b| b.server().as_ref() == Some(&a))
            .map(|b| self.clone_path(b.workspace_id))
    }

    /// This person's role in the address's team.
    pub(crate) async fn server_role(&self, a: &ServerAddress) -> Result<TeamRole, TeamError> {
        self.server_here(a)
            .await?
            .teams
            .iter()
            .find(|t| t.team_id == a.team)
            .map(|t| t.role)
            .ok_or_else(|| TeamError::permanent("TEAM_NO_ACCESS"))
    }

    /// §B step 3 for a team server: a reader reads, a member and an owner share.
    pub(crate) async fn server_access(&self, a: &ServerAddress) -> Result<TeamAccess, TeamError> {
        Ok(match self.server_role(a).await? {
            TeamRole::Owner | TeamRole::Member => TeamAccess::ReadWrite,
            TeamRole::Reader => TeamAccess::ReadOnly,
        })
    }

    /// Whether the server shares memory; facts stay on this computer while it does not.
    pub(crate) async fn server_shares_memory(&self, a: &ServerAddress) -> Result<bool, TeamError> {
        Ok(self
            .server_here(a)
            .await?
            .functions
            .contains(&TeamFunction::Memory))
    }

    /// SA-TEAM-TW-02 for a team server, which gives a person no login: the GitHub login when the
    /// person has one, else their name with a mark of this desktop's pairing, so two people of one
    /// name are told apart.
    pub(crate) async fn server_login(&self, a: &ServerAddress) -> Result<String, TeamError> {
        if let Ok(person) = self.deps.repos.person().await {
            if let Some(login) = person.github_login.filter(|l| files::login_ok(l)) {
                return Ok(login);
            }
        }
        let here = self.server_here(a).await?;
        let name = self.person_name().await;
        let plain: String = name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let plain = plain
            .split('-')
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join("-");
        let plain: String = plain.chars().take(40).collect();
        let digest = Sha256::digest(here.connection.to_string().as_bytes());
        let mark: String = digest.iter().take(3).map(|b| format!("{b:02x}")).collect();
        let base = if plain.is_empty() { "member" } else { &plain };
        Ok(format!("{base}-{mark}").to_ascii_lowercase())
    }

    // ---- receive (Internal Logic 5) ----

    /// Brings the mirror at `path` up to the team's revision; its tip, `None` while the server holds
    /// nothing of this workspace.
    // spec: ordin-desktop/components/TeamCarrier#receive
    pub(crate) async fn fetch_server(
        &self,
        path: PathBuf,
        a: &ServerAddress,
    ) -> Result<Option<Oid>, TeamError> {
        let servers = self.servers()?;
        let url = a.url();
        let (p, u) = (path.clone(), url.clone());
        let (tip, since) = blocking(move || Ok(mirror_state(&git::open_or_init(&p, &u)?))).await?;
        let (items, revision, whole) = match self.pull_all(&servers, a, TeamRevision(since)).await {
            Ok((items, revision)) => (items, revision, since == 0),
            // `TSRV_PULL_TOO_OLD`: everything again.
            Err(e) if e.code == "TSRV_PULL_TOO_OLD" => {
                let (items, revision) = self
                    .pull_all(&servers, a, TeamRevision(0))
                    .await
                    .map_err(|e| call_error(&e))?;
                (items, revision, true)
            }
            Err(e) => return Err(call_error(&e)),
        };

        // A removal carries no path: it is found among the paths held here.
        let (p, t) = (path.clone(), tip);
        let held = blocking(move || match t {
            Some(t) => git::folder_files(&Repository::open_bare(&p).map_err(failed)?, t, ""),
            None => Ok(BTreeMap::new()),
        })
        .await?;
        let by_id: HashMap<_, _> = held
            .keys()
            .map(|p| (server_items::item_id(a.key, p), p.clone()))
            .collect();
        let scratch = Scratch::new(&self.deps.clones_dir)?;
        let mut pulled = Vec::with_capacity(items.len());
        let mut left_out = 0usize;
        for item in items {
            let (at_ms, revision) = (item.at.unix_millis(), item.revision);
            let (path, bytes) = match &item.content {
                None => match by_id.get(&item.item_id) {
                    // The format file is never taken away: a folder without it has no format.
                    Some(p) if p != files::FORMAT_FILE => (p.clone(), None),
                    _ => continue,
                },
                Some(content) => match server_items::decode(a.key, item.item_id, content) {
                    Some((path, Decoded::Bytes(b))) => (path, Some(PulledBytes::Here(b))),
                    Some((path, Decoded::File { sha256, bytes })) => {
                        let to = scratch.0.join(&sha256.0);
                        servers
                            .download(a.backend, a.team, &sha256, &to)
                            .await
                            .map_err(|e| call_error(&e))?;
                        if !file_is(&to, &sha256, bytes).await {
                            left_out += 1;
                            continue;
                        }
                        (path, Some(PulledBytes::File(to)))
                    }
                    None => {
                        left_out += 1;
                        continue;
                    }
                },
            };
            pulled.push(PulledPath {
                path,
                bytes,
                revision,
                author: item.author,
                at_ms,
            });
        }
        if left_out > 0 {
            tracing::warn!(target: "ordin::team_knowledge", carrier = "team_server", items = left_out, "carrier.items_left_out");
        }
        let count = pulled.len();
        let tip = blocking(move || write_pull(&path, tip, &held, pulled, whole, revision)).await?;
        tracing::info!(target: "ordin::team_knowledge", carrier = "team_server", items = count, revision = revision.0, "carrier.receive");
        Ok(tip)
    }

    /// Every page of a pull, this workspace's items only. The revision is the first page's: what
    /// changes while the pages are read comes again with the next pull.
    async fn pull_all(
        &self,
        servers: &Arc<dyn TeamServers>,
        a: &ServerAddress,
        since: TeamRevision,
    ) -> Result<(Vec<TeamPulledItem>, TeamRevision), TeamServerCallError> {
        let mut items = Vec::new();
        let mut cursor: Option<String> = None;
        let mut revision = None;
        loop {
            let page = servers
                .pull(a.backend, a.team, since, cursor.clone())
                .await?;
            let at = *revision.get_or_insert(page.revision);
            items.extend(
                page.items
                    .into_iter()
                    .filter(|i| i.workspace_id == Some(a.key)),
            );
            match page.next {
                // A server that answers the same place twice would never end.
                Some(next) if Some(&next) != cursor.as_ref() => cursor = Some(next),
                _ => return Ok((items, at)),
            }
        }
    }

    // ---- share (Internal Logic 4) ----

    /// Sends `changes` (a path and its blob in the mirror, `None` to remove) as change sets: files
    /// first, then one publish per function and batch. Nothing is recorded here.
    // spec: ordin-desktop/components/TeamCarrier#share
    pub(crate) async fn publish_paths(
        &self,
        clone: &Path,
        a: &ServerAddress,
        changes: &[git::Change],
        held: &BTreeMap<String, Oid>,
        author: &str,
    ) -> Result<TeamRevision, TeamError> {
        let servers = self.servers()?;
        let base = {
            let p = clone.to_path_buf();
            blocking(move || Ok(mirror_state(&Repository::open_bare(&p).map_err(failed)?).1))
                .await?
        };
        let on_server: HashSet<Oid> = held.values().copied().collect();
        let scratch = Scratch::new(&self.deps.clones_dir)?;
        let mut last = TeamRevision(base);
        for function in [TeamFunction::Workspace, TeamFunction::Memory] {
            // The description first, so the server names the workspace from it.
            let mut paths: Vec<&git::Change> = changes
                .iter()
                .filter(|(p, _)| server_items::kind_of(p).is_some_and(|(_, f)| f == function))
                .collect();
            paths.sort_by_key(|(p, _)| p != files::DESCRIPTION_FILE);
            let mut set: Vec<TeamChange> = Vec::new();
            let mut size = 0usize;
            for (path, blob) in paths {
                let Some((kind, _)) = server_items::kind_of(path) else {
                    continue;
                };
                let mut change = TeamChange {
                    item_id: server_items::item_id(a.key, path),
                    item_kind: server_items::kind_text(kind),
                    content: None,
                    base: held.contains_key(path).then_some(TeamRevision(base)),
                    file: None,
                };
                let mut bytes_here = 256;
                if let Some(blob) = *blob {
                    let p = clone.to_path_buf();
                    let bytes = blocking(move || {
                        let repo = Repository::open_bare(&p).map_err(failed)?;
                        git::read_blob(&repo, blob, files::TEAM_RESULT_MAX_BYTES)?
                            .ok_or(GitFailure::Disk)
                    })
                    .await?;
                    let encoded = server_items::encode(path, &bytes);
                    if let Some((sha256, length)) = encoded.file {
                        if !on_server.contains(&blob) {
                            self.upload(&servers, a, &scratch, &sha256, bytes).await?;
                        }
                        change.file = Some(TeamFileRef {
                            sha256,
                            bytes: length,
                        });
                    }
                    bytes_here += serde_json::to_vec(&encoded.content).map_or(0, |v| v.len());
                    change.content = Some(encoded.content);
                }
                if !set.is_empty() && (set.len() >= SET_CHANGES || size + bytes_here > SET_BYTES) {
                    last = self
                        .publish(&servers, a, function, author, std::mem::take(&mut set))
                        .await?;
                    size = 0;
                }
                size += bytes_here;
                set.push(change);
            }
            if !set.is_empty() {
                last = self.publish(&servers, a, function, author, set).await?;
            }
        }
        tracing::info!(target: "ordin::team_knowledge", carrier = "team_server", items = changes.len(), revision = last.0, "carrier.share");
        Ok(last)
    }

    async fn upload(
        &self,
        servers: &Arc<dyn TeamServers>,
        a: &ServerAddress,
        scratch: &Scratch,
        sha256: &Sha256Hex,
        bytes: Vec<u8>,
    ) -> Result<(), TeamError> {
        let path = scratch.0.join(&sha256.0);
        tokio::fs::write(&path, bytes).await.map_err(|_| disk())?;
        let sent = servers.upload(a.backend, a.team, sha256, &path).await;
        let _ = tokio::fs::remove_file(&path).await;
        sent.map_err(|e| call_error(&e))
    }

    async fn publish(
        &self,
        servers: &Arc<dyn TeamServers>,
        a: &ServerAddress,
        function: TeamFunction,
        author: &str,
        changes: Vec<TeamChange>,
    ) -> Result<TeamRevision, TeamError> {
        servers
            .publish(
                a.backend,
                a.team,
                TeamChangeSet {
                    id: TeamChangeSetId::new(),
                    function,
                    workspace_id: Some(a.key),
                    author: author.to_owned(),
                    agent: None,
                    changes,
                },
            )
            .await
            .map_err(|e| call_error(&e))
    }

    /// `<name> (<login>)`, as a commit's author, within the team server's limit.
    pub(crate) fn server_author(name: &str, login: &str) -> String {
        let room = AUTHOR_MAX_CHARS.saturating_sub(login.chars().count() + 3);
        let short: String = name.chars().take(room).collect();
        text::author_name(&short, Some(login))
    }

    /// §E step 8 for a server-carried workspace. With the standing approval the share is sent at
    /// once; without it the same card is raised, and its approval sends the share.
    pub(crate) async fn propose_server_share(
        &self,
        b: &Binding,
        share: &store::Share,
        card: ordin_push::CardText,
        standing: Option<ApprovalId>,
    ) -> Result<ApprovalId, TeamError> {
        let pool = self.pool()?.clone();
        let ws = b.workspace_id;
        if let Some(standing) = standing {
            if !self.deps.push.standing_approved(standing).await {
                // TW-SY-5 step 5: the approval is gone; nothing is sent until it is given again.
                store::set_share_state(&pool, share.id, "failed", Some("TEAM_PUSH_FAILED")).await?;
                self.set_sync_approval(ws, None).await?;
                self.changed(ws).await;
                return Err(TeamError::permanent("PUSH_APPROVAL_MISSING"));
            }
            store::set_share_approval(&pool, share.id, standing).await?;
            self.send_server_share(b, share).await?;
            return Ok(standing);
        }
        let shown = b.shown_name().to_owned();
        match self
            .deps
            .push
            .propose_team_sync(ordin_push::TeamSyncProposal {
                workspace_id: ws,
                host: shown.clone(),
                repository: shown,
                card,
            })
            .await
        {
            Ok(approval) => {
                store::set_share_approval(&pool, share.id, approval).await?;
                Ok(approval)
            }
            Err(e) => {
                store::set_share_state(&pool, share.id, "failed", Some("TEAM_PUSH_FAILED")).await?;
                Err(TeamError::per_cause("TEAM_PUSH_FAILED", e.retryable))
            }
        }
    }

    /// Sends an approved share and settles it. The caller holds the workspace's lock. A failure
    /// leaves the share failed; what it carried is planned again at the next cycle.
    pub(crate) async fn send_server_share(
        &self,
        b: &Binding,
        share: &store::Share,
    ) -> Result<(), TeamError> {
        let pool = self.pool()?.clone();
        store::set_share_state(&pool, share.id, "sending", None).await?;
        match self.send_planned(b, share).await {
            Ok(()) => self.share_sent(share).await,
            Err(e) => {
                store::set_share_state(&pool, share.id, "failed", Some(e.code)).await?;
                if e.code == "TCAR_READ_ONLY" {
                    store::set_access(&pool, b.workspace_id, TeamAccess::ReadOnly).await?;
                }
                self.set_dirty(b.workspace_id, true);
                Err(e)
            }
        }
    }

    async fn send_planned(&self, b: &Binding, share: &store::Share) -> Result<(), TeamError> {
        let a = b
            .server()
            .ok_or_else(|| TeamError::permanent("TCAR_NOT_TEAM"))?;
        let changes = planned_changes(share)?;
        let clone = self.clone_path(b.workspace_id);
        let p = clone.clone();
        let (tip, held) = blocking(move || {
            let repo = Repository::open_bare(&p).map_err(failed)?;
            let tip = mirror_state(&repo).0;
            let held = match tip {
                Some(t) => git::folder_files(&repo, t, "")?,
                None => BTreeMap::new(),
            };
            Ok((tip, held))
        })
        .await?;
        let login = self.server_login(&a).await?;
        let author = Self::server_author(&self.person_name().await, &login);
        self.publish_paths(&clone, &a, &changes, &held, &author)
            .await?;
        // The mirror takes what was sent. Its revision stays where it was, so the next pull brings
        // what others shared in between, and these items once more, unchanged.
        let at_ms = ordin_types::time::Timestamp::now().unix_millis();
        blocking(move || {
            let repo = Repository::open_bare(&clone).map_err(failed)?;
            commit_on(&repo, tip, &changes, &author, at_ms, "Shared from ordin").map(|_| ())
        })
        .await
    }

    /// The person's answer to a server-carried workspace's card.
    pub(crate) async fn server_share_decided(
        &self,
        ws: WorkspaceId,
        approval: ApprovalId,
        approved: bool,
    ) {
        let guard = self.workspace_lock(ws);
        let _held = guard.lock().await;
        let (Ok(pool), Ok(b)) = (self.pool().cloned(), self.bound(ws).await) else {
            return;
        };
        if b.server().is_none() {
            return;
        }
        let Ok(Some(share)) = store::open_share(&pool, ws).await else {
            return;
        };
        if share.state != "proposed"
            || store::share_approval(&pool, share.id).await != Some(approval.to_string())
        {
            return;
        }
        if approved {
            if let Err(e) = self.send_server_share(&b, &share).await {
                tracing::warn!(target: "ordin::team_knowledge", share_id = share.id.to_string().as_str(), code = e.code, "team.share_failed");
                let _ = store::set_last_error(&pool, ws, Some(e.code)).await;
                self.team_share_failed(&share, e.code).await;
            }
        } else {
            let _ = store::set_share_state(&pool, share.id, "rejected", None).await;
            self.team_share_rejected(&share).await;
        }
        self.changed(ws).await;
    }

    /// §G step 4 for a team server: a share cut off while it was sent either arrived whole, which
    /// the mirror shows, or is planned again.
    pub(crate) async fn settle_server_share(
        &self,
        share: &store::Share,
        arrived: bool,
    ) -> Result<(), TeamError> {
        if !matches!(share.state.as_str(), "approved" | "sending") {
            return Ok(());
        }
        if arrived {
            return self.share_sent(share).await;
        }
        store::set_share_state(self.pool()?, share.id, "failed", Some("TCAR_UNREACHABLE")).await?;
        self.set_dirty(share.workspace_id, true);
        Ok(())
    }

    // ---- open (ServiceApi.md SVC-TS-1) ----

    /// `team.open_from_server`: a workspace the team shares, opened on this desktop under the name
    /// the team gave it.
    // spec: ordin-desktop/components/ServiceApi#SVC-TS-1
    pub async fn open_from_server(
        &self,
        backend: BackendId,
        team: TeamId,
        workspace: WorkspaceId,
    ) -> Result<TeamWorkspaceOpened, TeamError> {
        let a = ServerAddress {
            backend,
            team,
            key: workspace,
        };
        let listed = self
            .servers()?
            .workspaces(backend, team)
            .await
            .map_err(|e| call_error(&e))?
            .into_iter()
            .find(|w| w.workspace_id == workspace)
            .ok_or_else(|| TeamError::permanent("TEAM_WS_NOT_A_TEAM_WORKSPACE"))?;
        if listed.moved {
            return Err(TeamError::permanent("TCAR_MOVED"));
        }
        let wanted: String = match listed.name.trim() {
            "" => "Team workspace".to_owned(),
            name => name.chars().take(NAME_MAX_CHARS - 4).collect(),
        };
        // The command takes no name, so one already used here gets a number.
        // spec: ordin-desktop/components/TeamCarrier#TC-WR-5
        for n in 1..=NAME_TRIES {
            let name = if n == 1 {
                wanted.clone()
            } else {
                format!("{wanted} {n}")
            };
            match self
                .open_workspace(
                    a.url(),
                    server_items::BRANCH.to_owned(),
                    String::new(),
                    name,
                )
                .await
            {
                Err(e) if e.code == "TEAM_WS_NAME_IN_USE" && n < NAME_TRIES => {}
                other => return other,
            }
        }
        Err(TeamError::permanent("TEAM_WS_NAME_IN_USE"))
    }

    // ---- wake (Internal Logic 6) ----

    /// A `team_revision` event: every workspace of that team not paused receives at once.
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-TC-1
    pub(crate) async fn on_team_feed(&self, feed: crate::ports::TeamFeed) {
        for (ws, carrier) in self.carriers.all() {
            if !matches!(&carrier, CarrierRef::TeamServer { backend, team_id, .. }
                if *backend == feed.backend && *team_id == feed.team_id)
                || !matches!(self.synced_team(ws).await, Ok(Some(r)) if !r.paused)
            {
                continue;
            }
            let Some(me) = self.me.upgrade() else {
                return;
            };
            // One waiting receive answers every event that comes while another command runs.
            if !lock(&self.feed_waiting).insert(ws) {
                continue;
            }
            tokio::spawn(async move {
                while me.busy(ws).is_some() {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                lock(&me.feed_waiting).remove(&ws);
                me.background_get(ws, true).await;
            });
        }
    }
}

/// The planned paths of a share with their blobs.
fn planned_changes(share: &store::Share) -> Result<Vec<git::Change>, TeamError> {
    share
        .planned
        .iter()
        .map(|p| match &p.blob {
            Some(b) => Ok((p.path.clone(), Some(Oid::from_str(b).map_err(|_| disk())?))),
            None => Ok((p.path.clone(), None)),
        })
        .collect()
}

/// A downloaded file holds the bytes its item names.
async fn file_is(path: &Path, sha256: &Sha256Hex, bytes: u64) -> bool {
    let (path, sha256) = (path.to_path_buf(), sha256.clone());
    tokio::task::spawn_blocking(move || {
        let read = std::fs::read(path).ok()?;
        let digest: [u8; 32] = Sha256::digest(&read).into();
        Some(read.len() as u64 == bytes && Sha256Hex::from_digest(&digest) == sha256)
    })
    .await
    .ok()
    .flatten()
    .unwrap_or(false)
}

/// Writes a pull to the mirror: one commit per revision, by its author, so who changed what is read
/// from the mirror as it is from a clone. `whole`: the pull holds everything, so a path it does not
/// name is gone.
fn write_pull(
    path: &Path,
    tip: Option<Oid>,
    held: &BTreeMap<String, Oid>,
    pulled: Vec<PulledPath>,
    whole: bool,
    revision: TeamRevision,
) -> Result<Option<Oid>, GitFailure> {
    let repo = Repository::open_bare(path).map_err(failed)?;
    let mut tip = tip;
    let mut now: BTreeMap<String, Oid> = held.clone();
    if whole {
        let named: HashSet<&str> = pulled
            .iter()
            .filter(|p| p.bytes.is_some())
            .map(|p| p.path.as_str())
            .collect();
        let gone: Vec<git::Change> = held
            .keys()
            .filter(|p| !named.contains(p.as_str()) && *p != files::FORMAT_FILE)
            .map(|p| (p.clone(), None))
            .collect();
        if !gone.is_empty() {
            for (p, _) in &gone {
                now.remove(p);
            }
            // A mirror always keeps its format file, so its tree is never empty.
            tip = Some(commit_on(
                &repo,
                tip,
                &with_format(&repo, &now, gone)?,
                "ordin",
                0,
                "Removed",
            )?);
        }
    }
    let mut pulled = pulled.into_iter().peekable();
    while let Some(first) = pulled.next() {
        let (revision, author, at_ms) = (first.revision, first.author.clone(), first.at_ms);
        let mut group = vec![first];
        while let Some(next) = pulled.next_if(|n| n.revision == revision) {
            group.push(next);
        }
        let mut changes: Vec<git::Change> = Vec::new();
        for p in group {
            let blob = match p.bytes {
                None => None,
                Some(PulledBytes::Here(b)) => Some(git::write_blob(&repo, &b)?),
                Some(PulledBytes::File(f)) => {
                    let bytes = std::fs::read(&f).map_err(|_| GitFailure::Disk)?;
                    Some(git::write_blob(&repo, &bytes)?)
                }
            };
            // What the mirror already holds is not a change (this desktop's own share, pulled back).
            if now.get(&p.path).copied() == blob {
                continue;
            }
            match blob {
                Some(b) => {
                    now.insert(p.path.clone(), b);
                }
                None => {
                    now.remove(&p.path);
                }
            }
            changes.push((p.path, blob));
        }
        if !changes.is_empty() {
            let changes = with_format(&repo, &now, changes)?;
            tip = Some(commit_on(
                &repo,
                tip,
                &changes,
                &author,
                at_ms,
                "From the team server",
            )?);
        }
    }
    let mut config = repo
        .config()
        .and_then(|c| c.open_level(git2::ConfigLevel::Local))
        .map_err(failed)?;
    config.set_i64(REVISION_KEY, revision.0).map_err(failed)?;
    Ok(tip)
}

/// `changes` with the format file when the mirror would have none.
fn with_format(
    repo: &Repository,
    now: &BTreeMap<String, Oid>,
    mut changes: Vec<git::Change>,
) -> Result<Vec<git::Change>, GitFailure> {
    if !now.contains_key(files::FORMAT_FILE)
        && !changes.iter().any(|(p, _)| p == files::FORMAT_FILE)
    {
        let blob = git::write_blob(repo, &files::format_file_bytes())?;
        changes.push((files::FORMAT_FILE.to_owned(), Some(blob)));
    }
    Ok(changes)
}

/// The team server carrier.
// spec: ordin-desktop/components/TeamCarrier#TeamCarrier
pub(crate) struct ServerCarrier {
    pub service: Weak<TeamKnowledgeService>,
    pub carrier: CarrierRef,
}

impl ServerCarrier {
    fn service(&self) -> Result<Arc<TeamKnowledgeService>, CarrierError> {
        self.service.upgrade().ok_or_else(TeamError::datastore)
    }
}

/// The Team Knowledge Service's own code as the carrier's.
fn carrier_code(e: TeamError) -> CarrierError {
    match e.code {
        "TEAM_READ_ONLY" => TeamError::permanent("TCAR_READ_ONLY"),
        "TEAM_REMOTE_UNREACHABLE" => TeamError::of("TCAR_UNREACHABLE"),
        _ => e,
    }
}

#[async_trait::async_trait]
impl TeamCarrier for ServerCarrier {
    fn carrier_ref(&self) -> CarrierRef {
        self.carrier.clone()
    }

    /// The items are collected by the share plan (§E), as for the Git carrier.
    async fn share(&self, batch: ShareBatch) -> Result<CarrierRevision, CarrierError> {
        let service = self.service()?;
        service
            .share_now(batch.workspace_id, ShareScope::All)
            .await
            .map_err(carrier_code)?;
        service.mirror_revision(batch.workspace_id).await
    }

    async fn receive(
        &self,
        workspace_id: WorkspaceId,
        _since: Option<CarrierRevision>,
    ) -> Result<Received, CarrierError> {
        let service = self.service()?;
        let b = service.bound(workspace_id).await?;
        if let Some(a) = b.server() {
            let here = service
                .servers()?
                .workspaces(a.backend, a.team)
                .await
                .map_err(|e| call_error(&e))?;
            if let Some(moved) = here.iter().find(|w| w.workspace_id == a.key && w.moved) {
                service
                    .follow_move(&b, moved.moved_to.as_deref().unwrap_or_default())
                    .await?;
                return service
                    .carriers
                    .for_workspace(workspace_id)?
                    .receive(workspace_id, None)
                    .await;
            }
        }
        let (_, tip) = service.get_now(workspace_id).await.map_err(carrier_code)?;
        service.keep_tip(workspace_id, tip);
        let revision = service.mirror_revision(workspace_id).await?;
        service.carriers.received(workspace_id, &revision).await?;
        Ok(Received {
            items: Vec::new(),
            revision,
            replaced: Vec::new(),
        })
    }

    async fn status(&self, workspace_id: WorkspaceId) -> Result<CarrierStatus, CarrierError> {
        let service = self.service()?;
        let b = service.bound(workspace_id).await?;
        let reachable = match b.server() {
            Some(a) => service.server_here(&a).await.is_ok(),
            None => false,
        };
        let revision = service.mirror_revision(workspace_id).await.ok();
        service.carrier_status(&b, revision, reachable).await
    }

    /// `Feed` on a `team_revision` event of the workspace's team, `Timer` every 15 minutes.
    // spec: ordin-desktop/components/TeamCarrier#wake
    async fn wake(&self, _workspace_id: WorkspaceId) -> WakeReason {
        let CarrierRef::TeamServer {
            backend, team_id, ..
        } = &self.carrier
        else {
            return WakeReason::Stopped;
        };
        let Some(mut feed) = self
            .service()
            .and_then(|s| s.servers())
            .ok()
            .map(|s| s.feed())
        else {
            return WakeReason::Stopped;
        };
        let timer = tokio::time::sleep(SAFETY_TIMER);
        tokio::pin!(timer);
        loop {
            tokio::select! {
                () = &mut timer => return WakeReason::Timer,
                got = feed.recv() => match got {
                    Ok(f) if f.backend == *backend && f.team_id == *team_id => {
                        return WakeReason::Feed { revision: f.revision };
                    }
                    Ok(_) => {}
                    // Events were missed: receive now rather than wait for the timer.
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => return WakeReason::Timer,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => return WakeReason::Stopped,
                },
            }
        }
    }
}

impl TeamKnowledgeService {
    /// The revision the workspace's mirror stands at.
    async fn mirror_revision(&self, ws: WorkspaceId) -> Result<CarrierRevision, TeamError> {
        let path = self.clone_path(ws);
        let revision =
            blocking(move || Ok(mirror_state(&Repository::open_bare(&path).map_err(failed)?).1))
                .await?;
        Ok(CarrierRevision::Team(TeamRevision(revision)))
    }
}
