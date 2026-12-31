//! Publishing to the folder of a repository (RegisterService.md RGS-GS-11 to RGS-GS-13).
//!
//! Every attempt begins with a get, so an item is only ever sent on top of the newest shared one. One commit
//! holds the whole change, and the branch takes it whole or not at all. What was sent is written down
//! before it is sent, so a push whose outcome is not known is settled later from the branch itself.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use ordin_types::domain::register::{DraftState, PublishProblem, SharedAccess, SharedRevision};
use ordin_types::{ApprovalId, ExternalActionKey, RegisterItemId};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::SqliteConnection;
use tokio::time::Instant;
use uuid::Uuid;

use crate::connector::Content;
use crate::error::RegisterError;
use crate::file::{aside, FileItem, Item};
use crate::folder::{FolderFile, NewCommit, PushAsked, SharedFolderError};
use crate::folder_items::{
    as_shared, bytes_of, path_for, path_of, read_item, text_of, to_check, Head, BYTES_MAX, HEAD,
    TOO_LARGE,
};
use crate::folder_sync::{
    breaches, drop_shared, load_copy, put_shared, put_state, Folder, Got, LeftRow, SharedCopy,
    Taken,
};
use crate::model::PublishOutcome;
use crate::planning;
use crate::registers::Register;
use crate::service::{lock, RegisterService};
use crate::shared::{accepted_state, cut, shared_id, Collected};
use crate::store::{self, Stored};

const LOG: &str = "ordin::register";
/// The wait before each attempt after the first, in milliseconds.
const WAITS: [u64; 4] = [200, 400, 800, 1_600];
/// No attempt begins later than this after the first.
const ATTEMPTS_WITHIN: Duration = Duration::from_secs(180);
/// The most characters of an item's name in a refusal.
const NAME_MAX: usize = 200;
/// So often one run leaves out what was refused and sends the rest.
const IN_STEP_ROUNDS: usize = 20;

/// An item of a send, by its id here and the version that was sent.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct SentItem {
    id: RegisterItemId,
    version: i64,
}

/// A send whose outcome is still to be found out.
struct Pending {
    key: ExternalActionKey,
    commit: String,
    items: Vec<SentItem>,
}

/// Who sends, and what they said.
pub(crate) struct Sending<'a> {
    pub chosen: Option<&'a [RegisterItemId]>,
    pub message: &'a str,
    /// The agent the change was approved for, the card, and the hash of what the card showed.
    pub agent: Option<(&'a str, ApprovalId, &'a str)>,
    /// The approval that keeps the workspace in step, when nobody pressed **Publish**.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-18
    pub standing: Option<ApprovalId>,
}

/// One change of a publish, as the shared register will hold it.
struct Outgoing {
    /// The id here; a declaration has another one there.
    id: RegisterItemId,
    shared: RegisterItemId,
    path: String,
    /// `None`: deleted.
    item: Option<Item>,
    name: String,
}

/// The files of a commit, by path.
type Files = Vec<(String, Option<Vec<u8>>)>;

fn is_deleted(state: Stored) -> bool {
    !state.live()
}

/// `wait` varied by up to half, so two desktops do not keep meeting.
fn varied(wait: u64) -> Duration {
    let half = wait / 2;
    let some = Uuid::new_v4().as_u128() % u128::from(2 * half + 1);
    Duration::from_millis(wait - half + u64::try_from(some).unwrap_or(half))
}

/// "Architecture register: 2 new, 1 changed, 0 deleted".
// spec: ordin-desktop/components/RegisterService#RGS-GS-11
fn message_of(sending: &Sending<'_>, collected: &Collected) -> String {
    let text = sending.message.trim();
    let mut message = if text.is_empty() {
        let states: Vec<Stored> = collected.states().collect();
        let count = |of: DraftState| states.iter().filter(|s| **s == Stored::Draft(of)).count();
        format!(
            "Architecture register: {} new, {} changed, {} deleted",
            count(DraftState::New),
            count(DraftState::Edited),
            count(DraftState::Deleted)
        )
    } else {
        text.to_owned()
    };
    if let Some((agent, ..)) = sending.agent {
        message.push_str(&format!("\n\nPrepared by {agent} and approved"));
    }
    message
}

/// The register as the publish would leave it is checked, and the files are made.
// spec: ordin-desktop/components/RegisterService#RGS-GS-11
fn prepare(
    copy: &SharedCopy,
    outgoing: &[Outgoing],
) -> Result<(Vec<PublishProblem>, Files), RegisterError> {
    let mut problems = Vec::new();
    let mut files: Files = Vec::with_capacity(outgoing.len() + 1);
    let problem = |of: &Outgoing, code: &str| PublishProblem {
        id: of.id,
        name: cut(&of.name, NAME_MAX),
        code: code.to_owned(),
    };
    for of in outgoing {
        let Some(item) = &of.item else {
            files.push((of.path.clone(), None));
            continue;
        };
        let bytes = bytes_of(item)?;
        // Nothing is sent that a colleague's desktop would leave out.
        if bytes.len() as u64 > BYTES_MAX {
            problems.push(problem(of, TOO_LARGE));
        } else if let Err(fault) = read_item(&of.path, &bytes) {
            problems.push(problem(of, fault.code));
        }
        files.push((of.path.clone(), Some(bytes)));
    }

    let chosen: HashMap<RegisterItemId, &Outgoing> =
        outgoing.iter().map(|of| (of.shared, of)).collect();
    let mut before: Vec<FileItem> = Vec::with_capacity(copy.rows.len());
    for row in copy.rows.values() {
        before.push(to_check(row.item()?)?);
    }
    let mut after: Vec<FileItem> = Vec::with_capacity(before.len() + outgoing.len());
    for of in &before {
        if !chosen.contains_key(&of.item.id()) {
            after.push(to_check(of.item.clone())?);
        }
    }
    for item in outgoing.iter().filter_map(|of| of.item.clone()) {
        after.push(to_check(item)?);
    }
    let changed = chosen.keys().copied().collect();
    let mut broken_before: Option<HashSet<RegisterItemId>> = None;
    for breach in breaches(&after, changed) {
        let named = match chosen.get(&breach.id) {
            Some(of) => vec![*of],
            None => {
                let refers = breach.refers.iter().filter_map(|id| chosen.get(id));
                refers.copied().collect()
            }
        };
        if !named.is_empty() {
            problems.extend(named.into_iter().map(|of| problem(of, breach.code)));
            continue;
        }
        // Nothing it names is chosen: either it was so before, or the change as a whole does it.
        let was = broken_before.get_or_insert_with(|| {
            let all = breaches(&before, HashSet::new());
            all.into_iter().map(|breach| breach.id).collect()
        });
        if !was.contains(&breach.id) {
            problems.extend(outgoing.first().map(|of| problem(of, breach.code)));
        }
    }
    let mut seen = HashSet::new();
    problems.retain(|p| seen.insert(p.id));
    Ok((problems, files))
}

impl RegisterService {
    /// The registers the program keeps in step from now on.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-18
    pub fn set_in_step(&self, registers: &HashSet<ordin_types::RegisterId>) {
        let mut in_step = lock(&self.inner.in_step);
        in_step.retain(|id, _| registers.contains(id));
        for id in registers {
            in_step.entry(*id).or_insert(0);
        }
    }

    /// Settles the sends the program was stopped in. It waits for the network, so it runs beside the start.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-12
    pub(crate) async fn settle_sends(&self) {
        let ids: Result<Vec<String>, sqlx::Error> =
            sqlx::query_scalar("SELECT register_id FROM register_sends")
                .fetch_all(&self.inner.pool)
                .await;
        for id in ids.unwrap_or_default() {
            let Ok(id) = ordin_types::RegisterId::parse(&id) else {
                continue;
            };
            let register = self.one(id);
            let _team = self.inner.team.lock().await;
            if let Err(error) = register.settle_pending().await {
                tracing::info!(target: LOG, register_id = %id, code = error.code(), "register.shared_failed");
            }
        }
    }
}

impl Register {
    // ---- settling ----

    async fn pending(&self) -> Result<Option<Pending>, RegisterError> {
        let row: Option<(String, String, String)> = sqlx::query_as(
            "SELECT action_key, commit_id, items FROM register_sends WHERE register_id = ?",
        )
        .bind(self.id.to_string())
        .fetch_optional(&self.inner.pool)
        .await?;
        row.map(|(key, commit, items)| {
            Ok(Pending {
                key: ExternalActionKey::parse(&key).map_err(|_| RegisterError::Store)?,
                commit,
                items: serde_json::from_str(&items)?,
            })
        })
        .transpose()
    }

    async fn forget_send(&self) -> Result<(), RegisterError> {
        sqlx::query("DELETE FROM register_sends WHERE register_id = ?")
            .bind(self.id.to_string())
            .execute(&self.inner.pool)
            .await?;
        Ok(())
    }

    /// Settles the send that is not settled, if there is one. The caller holds the team lock. Answers what
    /// was published when it had arrived.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-12
    // spec: ordin-desktop/components/RegisterService#RGS_SHARED_UNKNOWN
    pub(crate) async fn settle_pending(&self) -> Result<Option<PublishOutcome>, RegisterError> {
        let Some(pending) = self.pending().await? else {
            return Ok(None);
        };
        let folder = self.folder().await?.ok_or(RegisterError::Store)?;
        let folders = self.service().folders()?;
        let Ok(tip) = folders.fetch(&folder.place).await else {
            return Err(RegisterError::SharedUnknown);
        };
        let arrived = match folders.contains(&folder.place, &pending.commit).await {
            Ok(arrived) => arrived,
            Err(_) => return Err(RegisterError::SharedUnknown),
        };
        let outcome = if arrived {
            // Others may have published on top since: their changes are for the next get.
            let last = tip.commit.as_deref() == Some(pending.commit.as_str());
            let tree = tip.tree.as_deref().filter(|_| last);
            let number = self
                .arrived(&folder, &pending.commit, tree, &pending.items)
                .await?;
            Some(self.published(number, pending.items.len(), None).await)
        } else {
            self.forget_send().await?;
            None
        };
        if let Err(error) = folders.settle(pending.key, arrived).await {
            tracing::warn!(target: LOG, register_id = %self.id, ?error, "register.shared_settle_failed");
        }
        Ok(outcome)
    }

    /// As [`Self::settle_pending`], for a register that is to leave its place.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-6
    pub(crate) async fn settle_to_leave(&self) -> Result<(), RegisterError> {
        match self.settle_pending().await {
            Ok(_) => Ok(()),
            Err(RegisterError::SharedUnknown) => Err(RegisterError::SharedUnreachable),
            Err(error) => Err(error),
        }
    }

    /// The kind of an item here, the id it has there, and its state and version.
    async fn sent_row(
        &self,
        conn: &mut SqliteConnection,
        id: RegisterItemId,
    ) -> Result<(String, RegisterItemId, Stored, i64), RegisterError> {
        if let Some(row) = store::load(&mut *conn, self.id, id).await? {
            let shared = shared_id(&row).ok_or(RegisterError::Store)?;
            return Ok((row.item_kind, shared, row.state, row.version));
        }
        let row = planning::load(conn, self.id, id).await?;
        let row = row.ok_or(RegisterError::Store)?;
        let kind = row.record.kind().as_str().to_owned();
        Ok((kind, id, row.state, row.version))
    }

    /// The commit is in the branch: the shared copy takes what it holds of the items sent, and the items
    /// become clean. What was written is read back from the commit, so a stop at any point ends here too.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-12
    async fn arrived(
        &self,
        folder: &Folder,
        commit: &str,
        tree: Option<&str>,
        items: &[SentItem],
    ) -> Result<SharedRevision, RegisterError> {
        let folders = self.service().folders()?;
        let listed = folders.list(&folder.place, commit).await?;
        let files: HashMap<&str, &FolderFile> =
            listed.iter().map(|f| (f.path.as_str(), f)).collect();
        let shared_id = match folder.shared_id {
            Some(id) => id,
            None => {
                let head = files.get(HEAD).ok_or(RegisterError::Store)?;
                let ids = [head.file_id.clone()];
                let read = folders.read(&folder.place, &ids, BYTES_MAX).await?.pop();
                Head::read(&read.ok_or(RegisterError::Store)?)?.shared_id
            }
        };
        let mut there: HashMap<RegisterItemId, Taken> = HashMap::new();
        {
            let mut conn = self.inner.pool.acquire().await?;
            let mut wanted = Vec::new();
            for sent in items {
                let (kind, shared, ..) = self.sent_row(&mut conn, sent.id).await?;
                if let Some(file) = files.get(path_for(&kind, shared).as_str()) {
                    wanted.push((sent.id, *file));
                }
            }
            let ids: Vec<String> = wanted.iter().map(|(_, f)| f.file_id.clone()).collect();
            let read = folders.read(&folder.place, &ids, BYTES_MAX).await?;
            for ((id, file), bytes) in wanted.into_iter().zip(read) {
                let item = read_item(&file.path, &bytes).map_err(|_| RegisterError::Store)?;
                let taken = Taken {
                    text: text_of(&item)?,
                    item,
                    path: file.path.clone(),
                    file_id: file.file_id.clone(),
                };
                there.insert(id, taken);
            }
        }

        let _writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        let copy = load_copy(&mut tx, self.id).await?;
        let mut rows = Vec::with_capacity(items.len());
        for sent in items {
            rows.push((*sent, self.sent_row(&mut tx, sent.id).await?));
        }
        let raised = rows.iter().any(|(sent, (_, shared, ..))| {
            let before = copy.rows.get(shared).map(|row| &row.body);
            before != there.get(&sent.id).map(|taken| &taken.text)
        });
        let number = copy.number + i64::from(raised);
        let id = self.id.to_string();
        for (sent, (kind, shared, state, version)) in rows {
            let gone = match there.get(&sent.id) {
                Some(taken) => {
                    put_shared(&mut tx, self.id, taken, number).await?;
                    false
                }
                None => {
                    drop_shared(&mut tx, self.id, shared).await?;
                    true
                }
            };
            sqlx::query("DELETE FROM register_left_out WHERE register_id = ? AND path = ?")
                .bind(&id)
                .bind(path_for(&kind, shared))
                .execute(&mut *tx)
                .await?;
            let same = version == sent.version && is_deleted(state) == gone;
            let now = (state, version);
            let (state, base) = if gone && !same && !is_deleted(state) {
                // It was brought back here after its deletion was sent.
                (Stored::Draft(DraftState::New), None)
            } else {
                let sent = if same { now } else { (state, version - 1) };
                (accepted_state(sent, now)?, Some(number))
            };
            if planning::load(&mut tx, self.id, sent.id).await?.is_some() {
                planning::settle(&mut tx, self.id, sent.id, state, base, self.now()).await?;
            } else {
                store::settle(&mut tx, self.id, sent.id, state, base, self.now()).await?;
            }
        }
        sqlx::query("UPDATE register_folders SET shared_id = ? WHERE register_id = ?")
            .bind(shared_id.to_string())
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        put_state(
            &mut tx,
            self.id,
            number,
            raised,
            Some(commit),
            tree,
            self.now(),
        )
        .await?;
        if tree.is_none() {
            // The branch went on after this commit.
            sqlx::query("UPDATE register_folders SET newer = 1 WHERE register_id = ?")
                .bind(&id)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query("DELETE FROM register_sends WHERE register_id = ?")
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        self.after_change().await;
        Ok(SharedRevision(number))
    }

    async fn published(
        &self,
        revision: SharedRevision,
        items: usize,
        agent: Option<&str>,
    ) -> PublishOutcome {
        let items = u32::try_from(items).unwrap_or(u32::MAX);
        self.record(
            "register_published",
            format!("Published {items} changes to the shared register."),
            json!({ "revision": revision, "items": items, "asker": agent.unwrap_or("person") }),
        )
        .await;
        let data = json!({ "revision": revision, "items": items });
        self.event("register_changed", data).await;
        PublishOutcome::Published { revision, items }
    }

    // ---- publishing ----

    /// Publishes the changes to the shared folder. The caller holds the team lock.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-11
    // spec: ordin-desktop/components/RegisterService#RGS_SHARED_BUSY
    pub(crate) async fn send_to_folder(
        &self,
        sending: Sending<'_>,
    ) -> Result<PublishOutcome, RegisterError> {
        let started = Instant::now();
        let sent = self.send_attempts(&sending, started).await;
        let elapsed_ms = started.elapsed().as_millis() as u64;
        match &sent {
            Ok((
                PublishOutcome::Refused {
                    conflicts,
                    problems,
                },
                attempts,
            )) => tracing::info!(
                target: LOG,
                register_id = %self.id,
                conflicts = conflicts.len(),
                problems = problems.len(),
                attempts,
                elapsed_ms,
                "register.shared_refused"
            ),
            Ok((PublishOutcome::Published { items, .. }, attempts)) => tracing::info!(
                target: LOG,
                register_id = %self.id,
                items,
                attempts,
                elapsed_ms,
                "register.shared_published"
            ),
            Ok(_) => {}
            Err(error) => {
                tracing::info!(target: LOG, register_id = %self.id, code = error.code(), elapsed_ms, "register.shared_failed");
            }
        }
        sent.map(|(outcome, _)| outcome)
    }

    async fn send_attempts(
        &self,
        sending: &Sending<'_>,
        started: Instant,
    ) -> Result<(PublishOutcome, usize), RegisterError> {
        let settled = self.settle_pending().await?;
        let folder = self.folder().await?.ok_or(RegisterError::NotConnected)?;
        let folders = self.service().folders()?;
        let access = folders.access(&folder.place).await?;
        if access != folder.access {
            self.set_access_of_place(access).await?;
        }
        if access == SharedAccess::ReadOnly {
            return Err(RegisterError::SharedReadOnly);
        }
        let left = load_copy(&mut *self.inner.pool.acquire().await?, self.id)
            .await?
            .left;
        for attempt in 1..=WAITS.len() + 1 {
            if attempt > 1 {
                tokio::time::sleep(varied(WAITS[attempt - 2])).await;
                if started.elapsed() > ATTEMPTS_WITHIN {
                    break;
                }
            }
            match self.send_once(sending, &left).await {
                Ok(Some(outcome)) => return Ok((outcome, attempt)),
                Ok(None) => {}
                // What was to be published had arrived with the send before this one.
                Err(RegisterError::StateTransition) if settled.is_some() => {
                    return Ok((settled.ok_or(RegisterError::Store)?, attempt));
                }
                Err(error) => return Err(error),
            }
        }
        Err(RegisterError::SharedBusy)
    }

    /// One attempt; `None` when the branch moved meanwhile.
    async fn send_once(
        &self,
        sending: &Sending<'_>,
        left_before: &HashMap<String, LeftRow>,
    ) -> Result<Option<PublishOutcome>, RegisterError> {
        let folder = self.folder().await?.ok_or(RegisterError::NotConnected)?;
        let folders = self.service().folders()?;
        let Got { seen, .. } = self.get_shared(&folder).await?;
        // The get may have found the register's id.
        let folder = self.folder().await?.ok_or(RegisterError::NotConnected)?;
        let collected = match self.collect(sending.chosen).await {
            Err(RegisterError::ConflictsUnresolved { conflicts }) => {
                return self.refused(sending, conflicts, Vec::new()).await.map(Some)
            }
            collected => collected?,
        };
        if let Some((_, _, hash)) = sending.agent {
            // Only what the card showed is sent.
            if collected.hash()? != hash {
                return Err(RegisterError::StateTransition);
            }
        }
        let copy = load_copy(&mut *self.inner.pool.acquire().await?, self.id).await?;
        let outgoing = self.outgoing(&collected, &copy).await?;

        // A file that broke while the person was at work is shown to them once before it is replaced.
        // spec: ordin-desktop/components/RegisterService#RGS_SHARED_LEFT_OUT
        let broken = outgoing.iter().filter(|of| {
            copy.left.get(&of.path).is_some_and(|now| {
                let before = left_before.get(&of.path);
                sending.standing.is_some()
                    || before.is_none_or(|before| before.file_id != now.file_id)
            })
        });
        let problems: Vec<PublishProblem> = broken
            .map(|of| PublishProblem {
                id: of.id,
                name: cut(&of.name, NAME_MAX),
                code: "RGS_SHARED_LEFT_OUT".to_owned(),
            })
            .collect();
        if !problems.is_empty() {
            return self.refused(sending, Vec::new(), problems).await.map(Some);
        }

        let (problems, mut files) = aside(move || prepare(&copy, &outgoing)).await??;
        if !problems.is_empty() {
            return self.refused(sending, Vec::new(), problems).await.map(Some);
        }
        if seen.head.is_none() {
            let head = Head {
                shared_id: Uuid::now_v7(),
                name: self.name(&mut *self.inner.pool.acquire().await?).await?,
            };
            files.push((HEAD.to_owned(), Some(head.bytes()?)));
        }
        let message = message_of(sending, &collected);
        let parent = seen.tip.commit.as_deref();
        let made: NewCommit = folders
            .commit(&folder.place, parent, files, &message)
            .await?;
        let items: Vec<SentItem> = collected
            .versions()
            .map(|(id, version)| SentItem { id, version })
            .collect();
        let agent = sending.agent.map(|(agent, ..)| agent);
        let agent = agent.or(sending.standing.map(|_| "in_step"));
        if let (Some(tip), true) = (parent, Some(&made.tree) == seen.tip.tree.as_ref()) {
            // The folder says the same already.
            let tree = Some(made.tree.as_str());
            let number = self.arrived(&folder, tip, tree, &items).await?;
            let outcome = self.published(number, items.len(), agent).await;
            return Ok(Some(outcome));
        }

        let key = ExternalActionKey::new();
        let approval = sending.agent.map(|(_, id, _)| id);
        sqlx::query(
            "INSERT INTO register_sends (register_id, action_key, commit_id, approval_id, items, started_at) VALUES (?,?,?,?,?,?)",
        )
        .bind(self.id.to_string())
        .bind(key.to_string())
        .bind(&made.commit)
        .bind(approval.map(|id| id.to_string()))
        .bind(serde_json::to_string(&items)?)
        .bind(self.now().to_wire())
        .execute(&self.inner.pool)
        .await?;
        let asked = approval.or(sending.standing);
        let asked = asked.map_or(PushAsked::Person, PushAsked::Approval);
        match folders.push(&folder.place, &made.commit, key, asked).await {
            Ok(()) => {
                let tree = Some(made.tree.as_str());
                let number = self.arrived(&folder, &made.commit, tree, &items).await?;
                let outcome = self.published(number, items.len(), agent).await;
                Ok(Some(outcome))
            }
            Err(SharedFolderError::Moved) => {
                self.forget_send().await?;
                Ok(None)
            }
            Err(SharedFolderError::Unknown) => match self.settle_pending().await? {
                Some(outcome) => Ok(Some(outcome)),
                None => Err(RegisterError::SharedUnreachable),
            },
            Err(error) => {
                self.forget_send().await?;
                Err(error.into())
            }
        }
    }

    async fn refused(
        &self,
        sending: &Sending<'_>,
        conflicts: Vec<RegisterItemId>,
        problems: Vec<PublishProblem>,
    ) -> Result<PublishOutcome, RegisterError> {
        if sending.standing.is_some() {
            // What waits is in the status, and is looked at again and again.
            return Ok(PublishOutcome::Refused {
                conflicts,
                problems,
            });
        }
        let ids: Vec<RegisterItemId> = problems.iter().map(|p| p.id).take(1_000).collect();
        self.record(
            "register_publish_refused",
            "The shared register has newer changes that these do not fit, so nothing was published."
                .to_owned(),
            json!({ "conflicts": conflicts.iter().take(1_000).collect::<Vec<_>>(), "problems": ids }),
        )
        .await;
        Ok(PublishOutcome::Refused {
            conflicts,
            problems,
        })
    }

    // ---- in step ----

    /// Gets what others published and, with the standing approval, sends every change that can go. What
    /// cannot is left as it is and counted in the status.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-18
    pub async fn keep_in_step(&self, standing: Option<ApprovalId>) -> Result<(), RegisterError> {
        let _team = self.inner.team.lock().await;
        self.settle_pending().await?;
        let folder = self.folder().await?.ok_or(RegisterError::NotConnected)?;
        self.get_shared(&folder).await?;
        let mut held: HashSet<RegisterItemId> = HashSet::new();
        for _ in 0..IN_STEP_ROUNDS {
            if standing.is_none() {
                break;
            }
            let Some(chosen) = self.sendable(&mut held).await? else {
                break;
            };
            let sent = self.send_to_folder(Sending {
                chosen: chosen.as_deref(),
                message: "",
                agent: None,
                standing,
            });
            match sent.await {
                Ok(PublishOutcome::Refused {
                    conflicts,
                    problems,
                }) => held.extend(conflicts.into_iter().chain(problems.iter().map(|p| p.id))),
                Ok(_) => {}
                Err(RegisterError::StateTransition) => break,
                Err(error) => return Err(error),
            }
        }
        if standing.is_none() {
            return Ok(());
        }
        if let Some(count) = lock(&self.inner.in_step).get_mut(&self.id) {
            *count = u32::try_from(held.len()).unwrap_or(u32::MAX);
        }
        Ok(())
    }

    /// The changes that can go, without those in `held` and those that would take one of them along.
    /// `Some(None)`: all of them. `None`: nothing is left.
    async fn sendable(
        &self,
        held: &mut HashSet<RegisterItemId>,
    ) -> Result<Option<Option<Vec<RegisterItemId>>>, RegisterError> {
        const CHANGED: &str = "SELECT id, state FROM register_items WHERE register_id = ?1 AND state IN ('new','edited','deleted','conflicting') \
             UNION ALL SELECT id, state FROM register_planning WHERE register_id = ?1 AND state IN ('new','edited','deleted','conflicting')";
        let rows: Vec<(String, String)> = sqlx::query_as(CHANGED)
            .bind(self.id.to_string())
            .fetch_all(&self.inner.pool)
            .await?;
        let mut free = Vec::with_capacity(rows.len());
        for (id, state) in rows {
            let id = RegisterItemId::parse(&id).map_err(|_| RegisterError::Store)?;
            if state == "conflicting" {
                held.insert(id);
            }
            if !held.contains(&id) {
                free.push(id);
            }
        }
        if free.is_empty() {
            return Ok(None);
        }
        if held.is_empty() {
            return Ok(Some(None));
        }
        if self.goes_without(&free, held).await? {
            return Ok(Some(Some(free)));
        }
        let mut chosen = Vec::with_capacity(free.len());
        for id in free {
            if self.goes_without(&[id], held).await? {
                chosen.push(id);
            } else {
                held.insert(id);
            }
        }
        Ok((!chosen.is_empty()).then_some(Some(chosen)))
    }

    /// Whether the change set of these items has none of `held` in it.
    async fn goes_without(
        &self,
        ids: &[RegisterItemId],
        held: &HashSet<RegisterItemId>,
    ) -> Result<bool, RegisterError> {
        match self.collect(Some(ids)).await {
            Ok(collected) => Ok(!collected.versions().any(|(id, _)| held.contains(&id))),
            Err(RegisterError::ConflictsUnresolved { .. }) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// The changes as the shared register will hold them, each with its name for a refusal.
    async fn outgoing(
        &self,
        collected: &Collected,
        copy: &SharedCopy,
    ) -> Result<Vec<Outgoing>, RegisterError> {
        let deleted = Stored::Draft(DraftState::Deleted);
        let mut found = Vec::with_capacity(collected.count());
        for row in &collected.rows {
            let shared = shared_id(row).ok_or(RegisterError::Store)?;
            let item = Item::Register(match row.item_kind.as_str() {
                "element" => Content::Element(serde_json::from_str(&row.body)?),
                "relation" => Content::Relation(serde_json::from_str(&row.body)?),
                _ => Content::Declaration(shared, serde_json::from_str(&row.body)?),
            });
            let name = self.name_of(row, &serde_json::from_str(&row.body)?).await?;
            found.push((row.id, shared, row.state, item, name));
        }
        for row in &collected.planning {
            let id = row.record.id();
            let name = self.planning_name(&row.record).await?;
            found.push((id, id, row.state, Item::Planning(row.record.clone()), name));
        }
        Ok(found
            .into_iter()
            .map(|(id, shared, state, item, name)| Outgoing {
                id,
                shared,
                path: match copy.rows.get(&shared) {
                    Some(row) => row.path.clone(),
                    None => path_of(&item),
                },
                item: (state != deleted).then(|| as_shared(item)),
                name,
            })
            .collect())
    }
}

/// Runs the settling of the sends beside the start, until the program stops.
pub(crate) fn settle_beside(service: &RegisterService, stop: tokio_util::sync::CancellationToken) {
    let inner = Arc::downgrade(&service.inner);
    tokio::spawn(async move {
        let Some(inner) = inner.upgrade() else { return };
        let service = RegisterService { inner };
        tokio::select! {
            () = stop.cancelled() => {}
            () = service.settle_sends() => {}
        }
    });
}
