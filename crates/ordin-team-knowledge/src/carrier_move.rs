//! Moving a team workspace between carriers (TeamCarrier.md, Internal Logic 7): an owner's **Move to
//! team server…** and **Move to repository…**, and the switch every other member's desktop makes when
//! it reads the marker.
//!
//! Nothing on the old carrier is changed or removed but the marker. The new carrier's copy is read
//! back and compared with the old one before the marker is written, so a move that lost something is
//! given up while the old carrier is still in use.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use git2::{Oid, Repository};
use ordin_push::TeamShareProposal;
use ordin_types::domain::register::TeamRole;
use ordin_types::domain::TeamAccess;
use ordin_types::time::Timestamp;
use ordin_types::{ApprovalId, SourceLinkId, TeamShareId, WorkspaceId};
use serde::{Deserialize, Serialize};

use crate::carrier::{CarrierError, CarrierRef, MoveOutcome, TeamRoleOrGitAccess};
use crate::error::TeamError;
use crate::files;
use crate::git::{self, GitFailure};
use crate::model::{TeamBusy, TeamFolderChoice};
use crate::server_items::{self, ServerAddress, MOVED_FILE};
use crate::service::{split_url, TeamKnowledgeService, Tip};
use crate::store::{self, Binding};
use crate::text;

/// `moved.json`: the marker of a moved team folder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct MovedFile {
    format: u8,
    moved_to: CarrierRef,
    moved_at: Timestamp,
}

/// The marker's bytes are read up to this size.
const MOVED_MAX_BYTES: u64 = 8_192;

/// A move waits up to a minute for the workspace's running command.
const BUSY_WAIT: std::time::Duration = std::time::Duration::from_millis(200);
const BUSY_WAITS: u32 = 300;

fn not_owner() -> TeamError {
    TeamError::permanent("TCAR_NOT_OWNER")
}

fn disk() -> TeamError {
    TeamError::permanent("TEAM_CLONE_FAILED")
}

/// A carrier's place, as a binding names it.
struct Destination {
    carrier: CarrierRef,
    host: String,
    repository: String,
    branch: String,
    folder: String,
}

impl Destination {
    fn server(&self) -> Option<ServerAddress> {
        ServerAddress::parse(&self.host, &self.repository)
    }

    /// The same as a binding, for the texts and helpers that read one.
    fn binding(&self, from: &Binding, access: TeamAccess) -> Binding {
        Binding {
            source_link_id: SourceLinkId::new(),
            host: self.host.clone(),
            repository: self.repository.clone(),
            branch: self.branch.clone(),
            folder: self.folder.clone(),
            shown: match &self.carrier {
                CarrierRef::TeamServer { server_name, .. } => Some(server_name.clone()),
                CarrierRef::GitFolder { .. } => None,
            },
            access,
            ..from.clone()
        }
    }
}

/// Copies every blob of `files` from one repository to another; the ids stay the same.
fn copy_blobs(from: &Path, to: &Path, files: &BTreeMap<String, Oid>) -> Result<(), GitFailure> {
    let open = |p: &Path| Repository::open_bare(p).map_err(|_| GitFailure::Disk);
    let (from, to) = (open(from)?, open(to)?);
    for oid in files.values() {
        let blob = from.find_blob(*oid).map_err(|_| GitFailure::Disk)?;
        if git::write_blob(&to, blob.content())? != *oid {
            return Err(GitFailure::Disk);
        }
    }
    Ok(())
}

impl TeamKnowledgeService {
    /// The workspace's carrier, as its details show it (SM-TSV-2).
    // spec: ordin-desktop/components/TeamCarrier#TCAR_NOT_TEAM
    pub async fn carrier(&self, ws: WorkspaceId) -> Result<CarrierRef, CarrierError> {
        if self.team_row(ws).await?.is_none() {
            return Err(TeamError::permanent("TCAR_NOT_TEAM"));
        }
        let b = store::binding(self.pool()?, ws)
            .await?
            .ok_or_else(|| TeamError::permanent("TCAR_NOT_TEAM"))?;
        Ok(carrier_of(&b))
    }

    /// `team.move`: reads the caller's right itself, then moves.
    // spec: ordin-desktop/components/TeamCarrier#move_to
    pub async fn move_workspace(
        &self,
        ws: WorkspaceId,
        to: CarrierRef,
    ) -> Result<MoveOutcome, CarrierError> {
        self.carrier(ws).await?;
        let b = self.bound(ws).await?;
        let right = match &to {
            CarrierRef::TeamServer {
                backend, team_id, ..
            } => {
                let key = self.workspace_key(ws).await?;
                TeamRoleOrGitAccess::TeamRole(
                    self.server_role(&ServerAddress {
                        backend: *backend,
                        team: *team_id,
                        key,
                    })
                    .await?,
                )
            }
            // To a repository: the server's owner moves its workspace; from a repository, the write
            // access to it.
            CarrierRef::GitFolder { .. } => match b.server() {
                Some(a) => TeamRoleOrGitAccess::TeamRole(self.server_role(&a).await?),
                None => TeamRoleOrGitAccess::GitWrite(b.access == TeamAccess::ReadWrite),
            },
        };
        self.carriers.move_to(ws, to, right).await
    }

    async fn workspace_key(&self, ws: WorkspaceId) -> Result<WorkspaceId, TeamError> {
        self.team_row(ws)
            .await?
            .and_then(|r| WorkspaceId::parse(&r.workspace_key).ok())
            .ok_or_else(|| TeamError::permanent("TCAR_NOT_TEAM"))
    }

    /// The place a carrier names, checked for shape only.
    async fn destination(
        &self,
        ws: WorkspaceId,
        to: &CarrierRef,
    ) -> Result<Destination, TeamError> {
        match to {
            CarrierRef::GitFolder { repository, folder } => {
                let unsuitable = || TeamError::permanent("TEAM_LINK_NOT_SUITABLE");
                let (host, name) = split_url(repository).ok_or_else(unsuitable)?;
                let folder = folder.trim_end_matches('/').to_owned();
                if server_items::is_server(&host)
                    || (!folder.is_empty() && !server_items::path_ok(&folder))
                {
                    return Err(unsuitable());
                }
                let branch = self.default_branch_of(&host, &name).await?;
                Ok(Destination {
                    carrier: CarrierRef::GitFolder {
                        repository: format!("https://{host}/{name}.git"),
                        folder: folder.clone(),
                    },
                    host,
                    repository: name,
                    branch,
                    folder,
                })
            }
            CarrierRef::TeamServer {
                backend, team_id, ..
            } => {
                let a = ServerAddress {
                    backend: *backend,
                    team: *team_id,
                    key: self.workspace_key(ws).await?,
                };
                let here = self.server_here(&a).await?;
                Ok(Destination {
                    carrier: CarrierRef::TeamServer {
                        backend: *backend,
                        team_id: *team_id,
                        // The name this desktop knows the server by, never the caller's text.
                        server_name: here.name,
                    },
                    host: a.host(),
                    repository: a.repository(),
                    branch: server_items::BRANCH.to_owned(),
                    folder: String::new(),
                })
            }
        }
    }

    /// Internal Logic 7, as a long command of the workspace, so nothing else shares meanwhile.
    pub(crate) async fn run_move(
        &self,
        ws: WorkspaceId,
        to: CarrierRef,
        by_role: TeamRoleOrGitAccess,
    ) -> Result<MoveOutcome, TeamError> {
        if !matches!(
            by_role,
            TeamRoleOrGitAccess::TeamRole(TeamRole::Owner) | TeamRoleOrGitAccess::GitWrite(true)
        ) {
            return Err(not_owner());
        }
        let guard = self.workspace_lock(ws);
        // A get or a share already running is let finish.
        let mut waited = 0;
        let held = loop {
            let held = guard.lock().await;
            if self.busy(ws).is_none() {
                break held;
            }
            drop(held);
            waited += 1;
            if waited > BUSY_WAITS {
                return Err(TeamError::permanent("TEAM_SHARE_PENDING"));
            }
            tokio::time::sleep(BUSY_WAIT).await;
        };
        self.set_busy(ws, TeamBusy::Syncing);
        self.changed(ws).await;
        let outcome = self.move_locked(ws, &to).await;
        drop(held);
        self.finish_long(ws, outcome.as_ref().map(|_| ()).map_err(Clone::clone))
            .await;
        if outcome.is_ok() {
            // What this desktop has not shared yet goes to the new carrier.
            self.mark_change(ws).await;
        }
        outcome
    }

    async fn move_locked(
        &self,
        ws: WorkspaceId,
        to: &CarrierRef,
    ) -> Result<MoveOutcome, TeamError> {
        let old = self.bound(ws).await?;
        let dest = self.destination(ws, to).await?;
        if old.host.eq_ignore_ascii_case(&dest.host)
            && old.repository.eq_ignore_ascii_case(&dest.repository)
            && old.folder == dest.folder
        {
            return Err(TeamError::permanent("TCAR_SAME_CARRIER"));
        }
        // spec: ordin-desktop/components/TeamCarrier#TC-WR-4
        // SM-TSV-2 offers a move to a team server or, from one, to a repository. A move
        // from one repository to another is offered nowhere and named by no scenario; it is refused.
        if old.server().is_none() && dest.server().is_none() {
            return Err(TeamError::permanent("TEAM_LINK_NOT_SUITABLE"));
        }
        // Both sides: the old carrier takes the marker, the new one the content.
        match old.server() {
            Some(a) if self.server_role(&a).await? != TeamRole::Owner => return Err(not_owner()),
            None if self.access_of(&old.host, &old.repository).await? != TeamAccess::ReadWrite => {
                return Err(not_owner())
            }
            _ => {}
        }
        match dest.server() {
            Some(a) if self.server_role(&a).await? != TeamRole::Owner => return Err(not_owner()),
            None if self.access_of(&dest.host, &dest.repository).await?
                != TeamAccess::ReadWrite =>
            {
                return Err(not_owner())
            }
            _ => {}
        }
        if store::open_share(self.pool()?, ws).await?.is_some() {
            return Err(TeamError::permanent("TEAM_SHARE_PENDING"));
        }
        // (a) Everything current from the old carrier.
        let (_, tip) = self.get_now(ws).await?;
        if tip.files.contains_key(MOVED_FILE) {
            return Err(TeamError::permanent("TCAR_MOVED"));
        }
        // (b) All of it to the new one, in a copy of its own until the switch.
        let new_clone = self
            .deps
            .clones_dir
            .join(format!("move-{}.git", uuid::Uuid::now_v7()));
        let done = self.copy_and_switch(&old, &tip, &dest, &new_clone).await;
        if done.is_err() {
            let _ = std::fs::remove_dir_all(&new_clone);
        }
        let copied_items = done?;
        tracing::info!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), carrier = dest.carrier.label(), items = copied_items, "carrier.move");
        Ok(MoveOutcome {
            copied_items,
            new_carrier: dest.carrier,
        })
    }

    async fn copy_and_switch(
        &self,
        old: &Binding,
        tip: &Tip,
        dest: &Destination,
        new_clone: &Path,
    ) -> Result<u32, TeamError> {
        let ws = old.workspace_id;
        let new = dest.binding(old, TeamAccess::ReadWrite);
        let there = self.place_tip(&new, new_clone).await?;
        self.check_free(ws, new_clone, &there).await?;
        let (from, to, files) = (
            self.clone_path(ws),
            new_clone.to_path_buf(),
            tip.files.clone(),
        );
        tokio::task::spawn_blocking(move || copy_blobs(&from, &to, &files))
            .await
            .map_err(|_| disk())?
            .map_err(|_| disk())?;
        let mut changes: Vec<git::Change> = tip
            .files
            .iter()
            .filter(|(p, o)| there.files.get(*p) != Some(o))
            .map(|(p, o)| (p.clone(), Some(*o)))
            .collect();
        changes.extend(
            there
                .files
                .keys()
                .filter(|p| {
                    !tip.files.contains_key(*p)
                        && (p.as_str() == MOVED_FILE || files::classify(p).is_some())
                })
                .map(|p| (p.clone(), None)),
        );
        let approval = self.consent_for(ws, &new).await?;
        let left = self.bring_back(&new).await?;
        let copied = self
            .send_and_mark(old, tip, dest, &new, new_clone, &there, &changes, approval)
            .await;
        let count = match copied {
            Ok(count) => count,
            Err(e) => {
                self.leave_again(&new, left).await;
                return Err(e);
            }
        };
        // (d)
        self.switch(old, &new, dest, new_clone, Some(approval))
            .await?;
        Ok(count)
    }

    /// A workspace coming back to a team server it left is marked in use there first, because the
    /// server refuses changes to one that moved. The answer is where the server said it had gone.
    // spec: ordin-desktop/components/TeamCarrier#TC-WR-8
    async fn bring_back(&self, new: &Binding) -> Result<Option<String>, TeamError> {
        let Some(a) = new.server() else {
            return Ok(None);
        };
        let failed = |e| crate::server_carrier::call_error(&e);
        let listed = self
            .servers()?
            .workspaces(a.backend, a.team)
            .await
            .map_err(failed)?;
        let Some(left) = listed
            .into_iter()
            .find(|w| w.workspace_id == a.key && w.moved)
        else {
            return Ok(None);
        };
        self.servers()?
            .mark_moved(a.backend, a.team, a.key, None)
            .await
            .map_err(failed)?;
        Ok(Some(left.moved_to.unwrap_or_default()))
    }

    /// The move did not finish: the server says again where the workspace is.
    async fn leave_again(&self, new: &Binding, left: Option<String>) {
        let (Some(a), Some(to), Ok(servers)) = (new.server(), left, self.servers()) else {
            return;
        };
        if let Err(e) = servers.mark_moved(a.backend, a.team, a.key, Some(to)).await {
            tracing::warn!(target: "ordin::team_knowledge", workspace_id = new.workspace_id.to_string().as_str(), code = e.code.as_str(), "carrier.move_mark_not_restored");
        }
    }

    /// Steps (b) and (c): the content to the new carrier, read back, then the marker on the old one.
    #[allow(clippy::too_many_arguments)]
    async fn send_and_mark(
        &self,
        old: &Binding,
        tip: &Tip,
        dest: &Destination,
        new: &Binding,
        new_clone: &Path,
        there: &Tip,
        changes: &[git::Change],
        approval: ApprovalId,
    ) -> Result<u32, TeamError> {
        let sent = if changes.is_empty() {
            None
        } else {
            self.send_to(new, new_clone, there, changes, approval, "Moved here")
                .await?
        };
        // The new carrier's copy is read back, and holds every file of the old one.
        let back = self.place_tip(new, new_clone).await?;
        let shared = |f: &BTreeMap<String, Oid>| -> BTreeMap<String, Oid> {
            f.iter()
                .filter(|(p, _)| files::classify(p).is_some())
                .map(|(p, o)| (p.clone(), *o))
                .collect()
        };
        let wanted = shared(&tip.files);
        if back.files.contains_key(MOVED_FILE) || shared(&back.files) != wanted {
            self.give_up_push(sent).await;
            return Err(TeamError::per_cause("TEAM_PUSH_FAILED", true));
        }
        // (c) The marker, the last step the old carrier takes part in.
        self.mark_moved(old, tip, &dest.carrier).await?;
        Ok(u32::try_from(wanted.len()).unwrap_or(u32::MAX))
    }

    /// A place's files, fetched into `clone`.
    async fn place_tip(&self, b: &Binding, clone: &Path) -> Result<Tip, TeamError> {
        let tip = self
            .fetch(clone.to_path_buf(), &b.host, &b.repository, &b.branch)
            .await?;
        self.tip_files(clone.to_path_buf(), tip, &b.folder).await
    }

    /// The new place holds no other team workspace: none, or this one coming back.
    async fn check_free(&self, ws: WorkspaceId, clone: &Path, t: &Tip) -> Result<(), TeamError> {
        if !t.files.contains_key(files::DESCRIPTION_FILE) {
            return Ok(());
        }
        if self.holds_workspace(ws, clone, t).await? {
            Ok(())
        } else {
            Err(TeamError::permanent("TEAM_WS_FOLDER_TAKEN"))
        }
    }

    /// True when the description at `t` is this workspace's.
    async fn holds_workspace(
        &self,
        ws: WorkspaceId,
        clone: &Path,
        t: &Tip,
    ) -> Result<bool, TeamError> {
        let Some(oid) = t.files.get(files::DESCRIPTION_FILE) else {
            return Ok(false);
        };
        let bytes = self
            .read_one(clone, *oid, files::DESCRIPTION_MAX_BYTES as u64)
            .await?;
        let key = self.workspace_key(ws).await?.to_string();
        Ok(bytes
            .and_then(|b| files::parse_description(&b).ok())
            .is_some_and(|d| d.workspace_key == key))
    }

    async fn read_one(
        &self,
        clone: &Path,
        oid: Oid,
        max: u64,
    ) -> Result<Option<Vec<u8>>, TeamError> {
        let read = self
            .read_blobs(clone.to_path_buf(), vec![("one".to_owned(), oid, max)])
            .await?;
        Ok(read.into_values().next().flatten())
    }

    /// The person pressed **Move**: the consent to keep the workspace in step there (PSH-SY-6).
    async fn consent_for(&self, ws: WorkspaceId, b: &Binding) -> Result<ApprovalId, TeamError> {
        let name = self.active_workspace(ws).await?.name;
        let (host, repository) = match &b.shown {
            Some(s) => (s.clone(), s.clone()),
            None => (b.host.clone(), b.repository.clone()),
        };
        self.deps
            .push
            .record_team_sync_consent(ordin_push::TeamSyncProposal {
                workspace_id: ws,
                host,
                repository,
                card: text::sync_card(&name, b, None),
            })
            .await
            .map_err(|e| TeamError::per_cause("TEAM_PUSH_FAILED", e.retryable))
    }

    /// Sends `changes` over `there` to the place `b` names. For Git, through the Push Service under
    /// `approval`; the caller reads the place again to see that it arrived.
    async fn send_to(
        &self,
        b: &Binding,
        clone: &Path,
        there: &Tip,
        changes: &[git::Change],
        approval: ApprovalId,
        message: &str,
    ) -> Result<Option<TeamShareId>, TeamError> {
        let name = self.person_name().await;
        let login = self.login(&b.host).await?;
        if let Some(a) = b.server() {
            let author = Self::server_author(&name, &login);
            self.publish_paths(clone, &a, changes, &there.files, &author)
                .await?;
            return Ok(None);
        }
        let author = text::author_name(&name, Some(&login));
        let email = match self.deps.repos.person().await {
            Ok(p) => p.email,
            Err(_) => None,
        }
        .unwrap_or_else(|| "team-knowledge@ordin.invalid".to_owned());
        let (path, parent, folder, list, text) = (
            clone.to_path_buf(),
            there.commit,
            b.folder.clone(),
            changes.to_vec(),
            message.to_owned(),
        );
        let commit = tokio::task::spawn_blocking(move || {
            let repo = Repository::open_bare(&path).map_err(|_| GitFailure::Disk)?;
            let by = git2::Signature::now(&author, &email).map_err(|_| GitFailure::Disk)?;
            git::commit(&repo, parent, &folder, &list, &by, &text)
        })
        .await
        .map_err(|_| disk())?
        .map_err(|_| disk())?;
        let workspace = self.active_workspace(b.workspace_id).await?.name;
        let share_id = TeamShareId::new();
        self.deps
            .push
            .propose_team_share(TeamShareProposal {
                share_id,
                workspace_id: b.workspace_id,
                clone_path: clone.to_path_buf(),
                commit: commit.to_string(),
                host: b.host.clone(),
                repository: b.repository.clone(),
                branch: b.branch.clone(),
                review_branch: None,
                title: message.to_owned(),
                body: "Shared from ordin after approval".to_owned(),
                card: text::sync_card(&workspace, b, None),
                standing: Some(approval),
            })
            .await
            .map_err(|e| TeamError::per_cause("TEAM_PUSH_FAILED", e.retryable))?;
        Ok(Some(share_id))
    }

    /// A push the host refused may wait to be tried again; a move given up must not send later.
    async fn give_up_push(&self, sent: Option<TeamShareId>) {
        if let Some(id) = sent {
            let _ = self.deps.push.withdraw_team_share(id).await;
        }
    }

    /// Internal Logic 7 step (c).
    // spec: ordin-desktop/components/TeamCarrier#mark_moved
    async fn mark_moved(&self, old: &Binding, tip: &Tip, to: &CarrierRef) -> Result<(), TeamError> {
        if let Some(a) = old.server() {
            return self
                .servers()?
                .mark_moved(a.backend, a.team, a.key, Some(store::json(to)))
                .await
                .map_err(|e| crate::server_carrier::call_error(&e));
        }
        let clone = self.clone_path(old.workspace_id);
        let bytes = files::render(&MovedFile {
            format: 1,
            moved_to: to.clone(),
            moved_at: Timestamp::now(),
        });
        let path = clone.clone();
        let blob = tokio::task::spawn_blocking(move || {
            let repo = Repository::open_bare(&path).map_err(|_| GitFailure::Disk)?;
            git::write_blob(&repo, &bytes)
        })
        .await
        .map_err(|_| disk())?
        .map_err(|_| disk())?;
        let approval = match self
            .synced_team(old.workspace_id)
            .await?
            .and_then(|r| r.approval)
        {
            Some(a) => a,
            None => self.consent_for(old.workspace_id, old).await?,
        };
        let marker = [(MOVED_FILE.to_owned(), Some(blob))];
        let sent = self
            .send_to(old, &clone, tip, &marker, approval, "This workspace moved")
            .await?;
        let back = self.place_tip(old, &clone).await?;
        if back.files.get(MOVED_FILE) != Some(&blob) {
            self.give_up_push(sent).await;
            return Err(TeamError::per_cause("TEAM_PUSH_FAILED", true));
        }
        Ok(())
    }

    /// Internal Logic 7 step (d). The records of what is in step name blobs, whose ids are the same
    /// on both carriers, so they stay and nothing is taken in twice.
    async fn switch(
        &self,
        old: &Binding,
        new: &Binding,
        dest: &Destination,
        new_clone: &Path,
        approval: Option<ApprovalId>,
    ) -> Result<(), TeamError> {
        let ws = old.workspace_id;
        // A repository is a link of the workspace; a team server is not one.
        let link = if new.server().is_some() {
            SourceLinkId::new()
        } else {
            let choice = TeamFolderChoice::NewFolder {
                url: format!("https://{}/{}", dest.host, dest.repository),
                branch: dest.branch.clone(),
                path: dest.folder.clone(),
            };
            self.resolve_choice(ws, &choice, true)
                .await?
                .0
                .ok_or_else(|| TeamError::permanent("TEAM_LINK_NOT_SUITABLE"))?
        };
        self.remove_agent_source(old).await;
        store::rebind(self.pool()?, ws, new, link).await?;
        self.carriers.set(ws, dest.carrier.clone()).await?;
        self.set_sync_approval(ws, approval).await?;
        let place = self.clone_path(ws);
        let from: PathBuf = new_clone.to_path_buf();
        tokio::task::spawn_blocking(move || {
            // The copy can be made again from the carrier; a failure here only costs a fetch.
            let _ = std::fs::remove_dir_all(&place);
            if std::fs::rename(&from, &place).is_err() {
                let _ = std::fs::remove_dir_all(&from);
            }
        })
        .await
        .map_err(|_| disk())?;
        // The old folder's link would otherwise become a place shared with the team.
        if old.server().is_none() {
            if let Err(e) = self.deps.workspaces.remove_link(old.source_link_id).await {
                tracing::warn!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = ordin_types::CodedError::code(&e), "team.link_not_removed");
            }
        }
        self.add_agent_source(ws).await;
        self.journal(
            "workspace_moved",
            ws,
            "This team workspace is now shared through another place.",
            serde_json::json!({ "workspace_id": ws, "carrier": dest.carrier.label() }),
        )
        .await;
        self.changed(ws).await;
        Ok(())
    }

    /// The marker of a moved team folder, when the tip holds one: the switch, then `true`.
    pub(crate) async fn follow_marker(&self, b: &Binding, tip: &Tip) -> Result<bool, TeamError> {
        let Some(oid) = tip.files.get(MOVED_FILE) else {
            return Ok(false);
        };
        let bytes = self
            .read_one(&self.clone_path(b.workspace_id), *oid, MOVED_MAX_BYTES)
            .await?;
        // A marker that cannot be read is a stray file, not a move.
        let Some(marker) = bytes.and_then(|b| serde_json::from_slice::<MovedFile>(&b).ok()) else {
            return Ok(false);
        };
        // Anyone who may write to the repository can write this file, so it is followed only to a
        // team server, which this person has paired with and is a member of.
        if !matches!(marker.moved_to, CarrierRef::TeamServer { .. }) {
            return Ok(false);
        }
        self.follow(b, &marker.moved_to).await.map(|()| true)
    }

    /// The team server's `moved_to`, as this build writes it: a carrier, or a repository's address.
    pub(crate) async fn follow_move(&self, b: &Binding, to: &str) -> Result<(), TeamError> {
        let carrier = serde_json::from_str::<CarrierRef>(to)
            .ok()
            .or_else(|| {
                split_url(to).map(|_| CarrierRef::GitFolder {
                    repository: to.to_owned(),
                    folder: String::new(),
                })
            })
            .ok_or_else(|| TeamError::permanent("TCAR_MOVED"))?;
        self.follow(b, &carrier).await
    }

    /// The other members' part of Internal Logic 7: the desktop switches to the carrier the marker
    /// names, once it has checked that this same workspace is there. Until the person can reach it,
    /// the answer is `TCAR_MOVED` and the old carrier stays.
    async fn follow(&self, b: &Binding, to: &CarrierRef) -> Result<(), TeamError> {
        let ws = b.workspace_id;
        self.carriers.moved(ws, to).await?;
        let moved = |e: TeamError| {
            if e.retryable && e.code != "TCAR_UNREACHABLE" {
                e
            } else {
                TeamError::permanent("TCAR_MOVED")
            }
        };
        let dest = self.destination(ws, to).await.map_err(moved)?;
        let access = self
            .access_of(&dest.host, &dest.repository)
            .await
            .map_err(moved)?;
        if let Some(open) = store::open_share(self.pool()?, ws).await? {
            if open.state != "proposed" {
                return Err(TeamError::permanent("TEAM_SHARE_PENDING"));
            }
            self.abandon_share(b, &open).await?;
        }
        let new = dest.binding(b, access);
        let clone = self
            .deps
            .clones_dir
            .join(format!("move-{}.git", uuid::Uuid::now_v7()));
        let result = async {
            let there = self.place_tip(&new, &clone).await.map_err(moved)?;
            if there.files.contains_key(MOVED_FILE)
                || !self.holds_workspace(ws, &clone, &there).await?
            {
                return Err(TeamError::permanent("TCAR_MOVED"));
            }
            // The member's own consent to sync this workspace goes with it (Internal Logic 2);
            // where none was given, none is made here.
            let approval = self.synced_team(ws).await?.and_then(|r| r.approval);
            self.switch(b, &new, &dest, &clone, approval).await
        }
        .await;
        if result.is_err() {
            let _ = std::fs::remove_dir_all(&clone);
        }
        result
    }

    /// Withdraws a share still waiting for its answer.
    pub(crate) async fn abandon_share(
        &self,
        b: &Binding,
        share: &store::Share,
    ) -> Result<(), TeamError> {
        if b.server().is_some() {
            let _ = self.deps.push.withdraw_team_sync(b.workspace_id).await;
        } else {
            let _ = self.deps.push.withdraw_team_share(share.id).await;
        }
        store::set_share_state(self.pool()?, share.id, "abandoned", None).await
    }
}

/// The carrier a binding stands for.
pub(crate) fn carrier_of(b: &Binding) -> CarrierRef {
    match b.server() {
        Some(a) => CarrierRef::TeamServer {
            backend: a.backend,
            team_id: a.team,
            server_name: b.shown_name().to_owned(),
        },
        None => CarrierRef::GitFolder {
            repository: format!("https://{}/{}.git", b.host, b.repository),
            folder: b.folder.clone(),
        },
    }
}
