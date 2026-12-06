//! Undoing an agent's changes in a plain folder (FileService.md Amendment 2026-02-20, FS-UR-1 to
//! FS-UR-7): the record of what each run changed and what was there before, the copy kept before a
//! path tool's edit, the before-run baseline of the granted places, and the list and undo of a run.
//!
//! Nothing here writes into the person's folder except `undo_run`, which writes back only bytes
//! the version store already holds for that place and path, and moves to the bin only files the
//! run created. Logs and the journal carry ids and counts, never a path or content.

use std::collections::{HashSet, VecDeque};
use std::path::Path;
use std::sync::atomic::Ordering;

use ordin_types::domain::places::{FileVersion, FileVersionOrigin, PlaceKind};
use ordin_types::num::Sha256Hex;
use ordin_types::time::Timestamp;
use ordin_types::{FileVersionId, PlaceId, RunId};
use serde::{Deserialize, Serialize};
use sqlx::{Row, Sqlite, Transaction};

use crate::attribution::Claim;
use crate::error::FileError;
use crate::log;
use crate::paths;
use crate::service::{lock, FileService, PlaceRow};
use crate::types::WriteVersion;
use crate::versions::blocking;
use crate::{BASELINE_MAX_FILE_BYTES, MAX_FOLDER_DEPTH, RUN_CHANGES_MAX};

/// The most `run_changes` answers (FS-UR-5).
const RUN_CHANGES_LIMIT_MAX: u32 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunChangeKind {
    Changed,
    Created,
    Deleted,
}

/// One file a run changed, as its net effect from before the run to the run's last change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RunChange {
    pub place_id: PlaceId,
    pub path: String,
    pub kind: RunChangeKind,
    /// The version holding the file's content before the run; `None` for `Created`, and for a file
    /// Ordin did not keep before the run (`not_undoable` is then `FILE_NOT_KEPT_BEFORE_RUN`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before_version_id: Option<FileVersionId>,
    /// `None` when `undo_run` would act on it; else the code saying why it would not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_undoable: Option<String>,
    /// True once `undo_run` has put it back.
    pub undone: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RunChanges {
    /// At most `limit`, ordered by place id, then path.
    pub changes: Vec<RunChange>,
    /// Every change of the run, `changes` included.
    pub total: u32,
    /// True when the run reached `RUN_CHANGES_MAX`: some changes were not recorded and `undo_run` refuses.
    pub too_many: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SkippedChange {
    pub place_id: PlaceId,
    pub path: String,
    pub code: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RunUndone {
    /// Changed files written back to their content before the run.
    pub restored: u32,
    /// Files the run created, moved to the system bin.
    pub binned: u32,
    /// Files the run deleted, written back.
    pub brought_back: u32,
    /// Changes left as they are, each with its code (FS-UR-6).
    pub skipped: Vec<SkippedChange>,
}

const CHANGED_SINCE_RUN: &str = "FILE_CHANGED_SINCE_RUN";
const NOT_KEPT_BEFORE_RUN: &str = "FILE_NOT_KEPT_BEFORE_RUN";

/// The places some agent holds a grant on, and the walks still to run (FS-UR-3.1).
#[derive(Default)]
pub(crate) struct BaselineState {
    places: HashSet<PlaceId>,
    queue: VecDeque<PlaceId>,
    running: bool,
}

/// Places whose changes are recorded (FS-UR-1) and kept ahead of a run (FS-UR-3).
pub(crate) fn plain_folder(kind: PlaceKind) -> bool {
    matches!(kind, PlaceKind::PersonsFolder | PlaceKind::WorkspaceFolder)
}

/// FS-UR-4: whether one `stat` says the file is online-only. The file is not opened.
// spec: ordin-desktop/components/FileService#FS-UR-4
pub(crate) fn online_only(meta: &std::fs::Metadata) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt;
        meta.st_flags() & crate::MACOS_SF_DATALESS != 0
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & crate::WINDOWS_RECALL_ON_DATA_ACCESS != 0
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = meta;
        false
    }
}

/// Paths compare as claims do (Internal Logic 6a.2): ignoring case on macOS and Windows.
const FOLDS_CASE: bool = cfg!(any(target_os = "macos", target_os = "windows"));

/// One `run_file_changes` row as read back, with the hash of its `before` version.
struct ChangeRow {
    place_id: PlaceId,
    path: String,
    before: String,
    before_version_id: Option<FileVersionId>,
    before_hash: Option<String>,
    after_hash: Option<String>,
    undone: bool,
}

impl ChangeRow {
    /// FS-UR-5: a created-then-deleted file, or a file put back as it was, is left out.
    fn net_change(&self) -> bool {
        let created_then_gone = self.before == "absent" && self.after_hash.is_none();
        let put_back = self.before == "version"
            && self.after_hash.is_some()
            && self.after_hash == self.before_hash;
        !created_then_gone && !put_back
    }

    fn kind(&self) -> RunChangeKind {
        if self.before == "absent" {
            RunChangeKind::Created
        } else if self.after_hash.is_none() {
            RunChangeKind::Deleted
        } else {
            RunChangeKind::Changed
        }
    }
}

/// Undo order (FS-UR-6.2): created, then changed, then deleted.
fn undo_rank(kind: RunChangeKind) -> u8 {
    match kind {
        RunChangeKind::Created => 0,
        RunChangeKind::Changed => 1,
        RunChangeKind::Deleted => 2,
    }
}

fn bad() -> FileError {
    FileError::DatastoreUnavailable
}

/// The number of folders above a place-relative file, as `walk` counts depth.
fn depth_of(rel: &str) -> usize {
    rel.matches('/').count()
}

/// Removes a place from the rescans-from-ready set when the rescan ends, however it ends.
pub(crate) struct ReadyRescan<'a> {
    service: &'a FileService,
    place_id: PlaceId,
}

impl Drop for ReadyRescan<'_> {
    fn drop(&mut self) {
        lock(&self.service.rescans_from_ready).remove(&self.place_id);
    }
}

impl FileService {
    /// Marks a rescan of a place whose index was ready: its rows stay complete while it runs.
    pub(crate) fn rescan_from_ready(&self, place_id: PlaceId) -> ReadyRescan<'_> {
        lock(&self.rescans_from_ready).insert(place_id);
        ReadyRescan {
            service: self,
            place_id,
        }
    }

    /// FS-UR-1.3: whether the index can tell that a path it does not hold was not there.
    async fn index_complete_for(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        place_id: PlaceId,
        rel: &str,
    ) -> Result<bool, FileError> {
        let row = sqlx::query("SELECT index_state, index_skipped FROM places WHERE id = ?1")
            .bind(place_id.to_string())
            .fetch_optional(&mut **tx)
            .await?;
        let Some(row) = row else { return Ok(false) };
        let state: String = row.try_get("index_state")?;
        let skipped: i64 = row.try_get("index_skipped")?;
        let ready = state == "ready" || lock(&self.rescans_from_ready).contains(&place_id);
        // The index does not say which files it skipped, so any skip leaves every new path unknown.
        Ok(ready && skipped == 0 && depth_of(rel) < MAX_FOLDER_DEPTH)
    }

    /// FS-UR-1: records one change a claim attributes to a run, inside the caller's transaction and
    /// before the run's own version row is inserted. `latest` is the path's latest version before
    /// this change; `had_index_row` whether the index held the path before it; `after_hash` the
    /// file's hash now, or `None` when it is gone.
    // spec: ordin-desktop/components/FileService#FS-UR-1
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn note_run_change(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        claim: &Claim,
        place_id: PlaceId,
        place_kind: PlaceKind,
        rel: &str,
        latest: Option<&FileVersion>,
        had_index_row: bool,
        after_hash: Option<&str>,
    ) -> Result<(), FileError> {
        if !plain_folder(place_kind) {
            return Ok(());
        }
        let run = claim.run_id.to_string();
        let place = place_id.to_string();
        let now = Timestamp::now().to_wire();
        let held: Option<String> = sqlx::query(
            "SELECT path FROM run_file_changes \
             WHERE run_id = ?1 AND place_id = ?2 AND (path = ?3 OR (?4 AND lower(path) = lower(?3))) \
             LIMIT 1",
        )
        .bind(&run)
        .bind(&place)
        .bind(rel)
        .bind(FOLDS_CASE)
        .fetch_optional(&mut **tx)
        .await?
        .map(|row| row.try_get("path"))
        .transpose()?;
        if let Some(path) = held {
            sqlx::query(
                "UPDATE run_file_changes SET after_hash = ?4, last_seen_at = ?5 \
                 WHERE run_id = ?1 AND place_id = ?2 AND path = ?3",
            )
            .bind(&run)
            .bind(&place)
            .bind(path)
            .bind(after_hash)
            .bind(&now)
            .execute(&mut **tx)
            .await?;
            return Ok(());
        }
        let count: i64 =
            sqlx::query("SELECT COUNT(*) AS n FROM run_file_changes WHERE run_id = ?1")
                .bind(&run)
                .fetch_one(&mut **tx)
                .await?
                .try_get("n")?;
        if count >= i64::from(RUN_CHANGES_MAX) {
            if lock(&self.run_changes_full).insert(claim.run_id) {
                log::run_changes_full(claim.run_id);
            }
            return Ok(());
        }
        let (before, before_version) = match latest {
            Some(version) => ("version", Some(version.id.to_string())),
            None if had_index_row => ("not_kept", None),
            None if self.index_complete_for(tx, place_id, rel).await? => ("absent", None),
            // When it cannot be told whether the file existed, it is never treated as new.
            None => ("not_kept", None),
        };
        sqlx::query(
            "INSERT INTO run_file_changes \
                 (run_id, place_id, path, before, before_version_id, after_hash, first_seen_at, last_seen_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
        )
        .bind(&run)
        .bind(&place)
        .bind(rel)
        .bind(before)
        .bind(before_version)
        .bind(after_hash)
        .bind(&now)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    /// FS-UR-1 for a file that is gone: records the removal when a claim covers the path.
    pub(crate) async fn note_run_removal(
        &self,
        place_id: PlaceId,
        rel: &str,
    ) -> Result<(), FileError> {
        let Some(claim) = self.claim_over(place_id, rel).await? else {
            return Ok(());
        };
        let place = match self.place_row(place_id).await {
            Ok(place) => place,
            Err(FileError::PlaceNotFound) => return Ok(()),
            Err(other) => return Err(other),
        };
        let latest = self.latest(place_id, rel).await?;
        let mut tx = self.begin_write().await?;
        self.note_run_change(
            &mut tx,
            &claim,
            place_id,
            place.kind,
            rel,
            latest.as_ref(),
            true,
            None,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// FS-UR-1 for a rename the watcher paired: `from` gone and `to` new, recorded before the
    /// history is carried. `hash` is the file's hash now.
    pub(crate) async fn note_run_rename(
        &self,
        place: &PlaceRow,
        from: &str,
        to: &str,
        hash: Option<&str>,
    ) -> Result<(), FileError> {
        let from_claim = self.claim_over(place.id, from).await?;
        let to_claim = self.claim_over(place.id, to).await?;
        if from_claim.is_none() && to_claim.is_none() {
            return Ok(());
        }
        let from_latest = self.latest(place.id, from).await?;
        let to_latest = self.latest(place.id, to).await?;
        let mut tx = self.begin_write().await?;
        if let Some(claim) = &from_claim {
            self.note_run_change(
                &mut tx,
                claim,
                place.id,
                place.kind,
                from,
                from_latest.as_ref(),
                true,
                None,
            )
            .await?;
        }
        if let Some(claim) = &to_claim {
            self.note_run_change(
                &mut tx,
                claim,
                place.id,
                place.kind,
                to,
                to_latest.as_ref(),
                false,
                hash,
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// FS-UR-2: before a path claim opens, a file with no history in a place holding it keeps its
    /// current bytes as version 1. A file above the limit or online-only is not read.
    // spec: ordin-desktop/components/FileService#FS-UR-2
    pub(crate) async fn keep_before_path_claim(
        &self,
        place_id: PlaceId,
        abs: &Path,
        rel: &str,
    ) -> Result<(), FileError> {
        if self.latest(place_id, rel).await?.is_some() {
            return Ok(());
        }
        let probe = abs.to_path_buf();
        let keep = blocking(move || {
            std::fs::metadata(&probe)
                .ok()
                .filter(|m| m.is_file())
                .map(|m| m.len() <= BASELINE_MAX_FILE_BYTES && !online_only(&m))
        })
        .await?;
        if keep != Some(true) {
            return Ok(());
        }
        let Some(bytes) = self.read_limited(abs).await? else {
            return Ok(());
        };
        self.keep_first(place_id, rel, bytes).await
    }

    /// Version 1 with origin Person; a version that appeared meanwhile is left as it is.
    async fn keep_first(
        &self,
        place_id: PlaceId,
        rel: &str,
        bytes: Vec<u8>,
    ) -> Result<(), FileError> {
        if self.latest(place_id, rel).await?.is_some() {
            return Ok(());
        }
        match self.baseline_pub(place_id, rel, bytes).await {
            Ok(()) | Err(FileError::Invalid("FVER_VERSION_GAP")) => Ok(()),
            Err(other) => Err(other),
        }
    }

    /// Whether a place is a baseline place now (FS-UR-3).
    pub(crate) fn is_baseline_place(&self, place_id: PlaceId) -> bool {
        lock(&self.baseline).places.contains(&place_id)
    }

    /// FS-UR-3.1: called after `publish_grants` stores a workspace's grants. Every place of kind
    /// `persons_folder` or `workspace_folder` named by a grant is a baseline place; one that just
    /// became one has a walk queued.
    // spec: ordin-desktop/components/FileService#FS-UR-3
    pub(crate) fn refresh_baseline_places(&self) {
        let now: HashSet<PlaceId> = lock(&self.granted)
            .values()
            .flatten()
            .filter(|grant| plain_folder(grant.place_kind))
            .map(|grant| grant.grant.place_id)
            .collect();
        let start = {
            let mut guard = lock(&self.baseline);
            let state = &mut *guard;
            let new: Vec<PlaceId> = now.difference(&state.places).copied().collect();
            state.places = now;
            let places = &state.places;
            state.queue.retain(|id| places.contains(id));
            for id in new {
                if !state.queue.contains(&id) {
                    state.queue.push_back(id);
                }
            }
            let start = !state.running && !state.queue.is_empty();
            if start {
                state.running = true;
            }
            start
        };
        if !start {
            return;
        }
        let Some(me) = self.me.upgrade() else {
            lock(&self.baseline).running = false;
            return;
        };
        tokio::spawn(async move {
            loop {
                let next = {
                    let mut state = lock(&me.baseline);
                    let next = state.queue.pop_front();
                    if next.is_none() {
                        state.running = false;
                    }
                    next
                };
                let Some(place_id) = next else { break };
                if me.stopping.load(Ordering::SeqCst) {
                    lock(&me.baseline).running = false;
                    break;
                }
                if let Err(error) = me.baseline_walk(place_id).await {
                    log::baseline_failed(place_id, error.code());
                }
            }
        });
    }

    /// FS-UR-3.2 and 3.4: one walk of a baseline place, keeping version 1 of each file with no
    /// history. Stops when the place is removed or no longer a baseline place.
    pub(crate) async fn baseline_walk(&self, place_id: PlaceId) -> Result<(), FileError> {
        let place = match self.place_row(place_id).await {
            Ok(place) => place,
            Err(FileError::PlaceNotFound) => return Ok(()),
            Err(other) => return Err(other),
        };
        let stop = self.stopping.clone();
        let root = place.root.clone();
        let kind = place.kind;
        let (walked, _) = blocking(move || crate::index::walk(&root, Some(kind), &stop)).await?;
        let (mut kept, mut skipped) = (0u64, 0u64);
        let mut seen = 0usize;
        for entry in walked.iter().filter(|entry| !entry.is_folder) {
            seen += 1;
            if seen.is_multiple_of(500) {
                tokio::task::yield_now().await;
            }
            if self.stopping.load(Ordering::SeqCst) || !self.is_baseline_place(place_id) {
                return Ok(());
            }
            if self.latest(place_id, &entry.rel).await?.is_some() {
                continue;
            }
            match self.baseline_one(&place, &entry.rel).await? {
                None => kept += 1,
                Some(reason) => {
                    skipped += 1;
                    log::baseline_skip(place_id, reason);
                }
            }
        }
        self.record(
            "files_baselined",
            None,
            None,
            "Ordin kept a copy of the files an agent may change.",
            serde_json::json!({
                "place_id": place_id.to_string(),
                "kept": kept,
                "skipped": skipped,
            }),
        )
        .await;
        log::files_baselined(place_id, kept, skipped);
        Ok(())
    }

    /// Keeps one file; `Some(reason)` when it was not kept. Only a datastore failure is an error.
    async fn baseline_one(
        &self,
        place: &PlaceRow,
        rel: &str,
    ) -> Result<Option<&'static str>, FileError> {
        let Ok(abs) = paths::confine(&place.root, rel) else {
            return Ok(Some("unreadable"));
        };
        let probe = abs.clone();
        let meta = blocking(move || {
            std::fs::metadata(&probe)
                .ok()
                .filter(|m| m.is_file())
                .map(|m| (m.len(), online_only(&m)))
        })
        .await?;
        let Some((size, online)) = meta else {
            return Ok(Some("unreadable"));
        };
        if size > BASELINE_MAX_FILE_BYTES {
            return Ok(Some("too_large"));
        }
        if online {
            return Ok(Some("online_only"));
        }
        if self.agent_write_open(place.id, rel).await? {
            return Ok(Some("claimed"));
        }
        let bytes = match self.read_limited(&abs).await {
            Ok(Some(bytes)) => bytes,
            Ok(None) | Err(_) => return Ok(Some("unreadable")),
        };
        // A claim opened while the bytes were read may cover a change to them.
        if self.agent_write_open(place.id, rel).await? {
            return Ok(Some("claimed"));
        }
        match self.keep_first(place.id, rel, bytes).await {
            Ok(()) => Ok(None),
            Err(FileError::DatastoreUnavailable) => Err(FileError::DatastoreUnavailable),
            Err(_) => Ok(Some("unreadable")),
        }
    }

    /// Every change row of a run, ordered by place id then path, with its `before` version's hash.
    async fn change_rows(&self, run_id: RunId) -> Result<Vec<ChangeRow>, FileError> {
        let rows = sqlx::query(
            "SELECT c.place_id AS place_id, c.path AS path, c.before AS before, \
                    c.before_version_id AS before_version_id, v.hash AS before_hash, \
                    c.after_hash AS after_hash, c.undone_at AS undone_at \
             FROM run_file_changes c LEFT JOIN file_versions v ON v.id = c.before_version_id \
             WHERE c.run_id = ?1 ORDER BY c.place_id, c.path",
        )
        .bind(run_id.to_string())
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in &rows {
            let place: String = row.try_get("place_id")?;
            let version: Option<String> = row.try_get("before_version_id")?;
            let undone: Option<String> = row.try_get("undone_at")?;
            out.push(ChangeRow {
                place_id: PlaceId::parse(&place).map_err(|_| bad())?,
                path: row.try_get("path")?,
                before: row.try_get("before")?,
                before_version_id: version
                    .map(|raw| FileVersionId::parse(&raw).map_err(|_| bad()))
                    .transpose()?,
                before_hash: row.try_get("before_hash")?,
                after_hash: row.try_get("after_hash")?,
                undone: undone.is_some(),
            });
        }
        Ok(out)
    }

    /// The files a run created or changed and still left in place, each with the hash the run left
    /// it at (FS-UR-1 `after_hash`). The Ordin Host moves only a file whose hash still matches, so a
    /// file the person changed after the run stays where it is (OrdinHost.md OH-SUB-6).
    // spec: ordin-desktop/components/OrdinHost#OH-SUB-6
    // spec: ordin-desktop/components/FileService#FS-UR-1
    pub async fn run_written_hashes(
        &self,
        run_id: RunId,
    ) -> Result<Vec<(PlaceId, String, String)>, FileError> {
        Ok(self
            .change_rows(run_id)
            .await?
            .into_iter()
            .filter(|row| !row.undone)
            .filter_map(|row| row.after_hash.map(|hash| (row.place_id, row.path, hash)))
            .collect())
    }

    /// FS-UR-5's `not_undoable` for a row not undone, from the disk as it is now.
    async fn not_undoable(&self, row: &ChangeRow) -> Result<Option<String>, FileError> {
        if row.before == "not_kept" {
            return Ok(Some(NOT_KEPT_BEFORE_RUN.to_owned()));
        }
        let place = match self.place_row(row.place_id).await {
            Ok(place) => place,
            Err(FileError::PlaceNotFound) => return Ok(Some("FILE_PLACE_NOT_FOUND".to_owned())),
            Err(other) => return Err(other),
        };
        let abs = match paths::confine(&place.root, &row.path) {
            Ok(abs) => abs,
            Err(error) => return Ok(Some(error.code().to_owned())),
        };
        let deleted = row.kind() == RunChangeKind::Deleted;
        let after = row.after_hash.clone();
        let differs = blocking(move || match std::fs::symlink_metadata(&abs) {
            Err(_) => !deleted,
            Ok(_) if deleted => true,
            Ok(meta) if !meta.is_file() => true,
            Ok(_) => crate::index::hash_streaming(&abs) != after,
        })
        .await?;
        Ok(differs.then(|| CHANGED_SINCE_RUN.to_owned()))
    }

    /// FS-UR-5: what a run changed, as its net effect per file.
    // spec: ordin-desktop/components/FileService#FS-UR-5
    pub async fn run_changes(&self, run_id: RunId, limit: u32) -> Result<RunChanges, FileError> {
        if limit == 0 || limit > RUN_CHANGES_LIMIT_MAX {
            return Err(FileError::Invalid("FILE_LIMIT_INVALID"));
        }
        let rows = self.change_rows(run_id).await?;
        let too_many = rows.len() >= RUN_CHANGES_MAX as usize;
        let kept: Vec<&ChangeRow> = rows.iter().filter(|row| row.net_change()).collect();
        let mut changes = Vec::with_capacity(kept.len().min(limit as usize));
        for row in kept.iter().take(limit as usize) {
            let not_undoable = if row.undone {
                None
            } else {
                self.not_undoable(row).await?
            };
            let kind = row.kind();
            changes.push(RunChange {
                place_id: row.place_id,
                path: row.path.clone(),
                kind,
                before_version_id: if kind == RunChangeKind::Created {
                    None
                } else {
                    row.before_version_id
                },
                not_undoable,
                undone: row.undone,
            });
        }
        Ok(RunChanges {
            changes,
            total: u32::try_from(kept.len()).unwrap_or(u32::MAX),
            too_many,
        })
    }

    /// FS-UR-6: puts back what a run changed, file by file; a file that cannot be put back is
    /// skipped with its code and the others go on.
    // spec: ordin-desktop/components/FileService#FS-UR-6
    pub async fn undo_run(&self, run_id: RunId) -> Result<RunUndone, FileError> {
        let _one_at_a_time = self.undoing.lock().await;
        let open = sqlx::query("SELECT 1 FROM agent_write_claims WHERE run_id = ?1 LIMIT 1")
            .bind(run_id.to_string())
            .fetch_optional(&self.pool)
            .await?;
        if open.is_some() {
            return Err(FileError::RunStillWriting);
        }
        let rows = self.change_rows(run_id).await?;
        if rows.len() >= RUN_CHANGES_MAX as usize {
            return Err(FileError::RunTooManyChanges);
        }
        let mut todo: Vec<ChangeRow> = rows
            .into_iter()
            .filter(|row| row.net_change() && !row.undone)
            .collect();
        todo.sort_by_key(|row| undo_rank(row.kind()));
        let mut done = RunUndone {
            restored: 0,
            binned: 0,
            brought_back: 0,
            skipped: Vec::new(),
        };
        for row in &todo {
            let skip = |code: &str| SkippedChange {
                place_id: row.place_id,
                path: row.path.clone(),
                code: code.to_owned(),
            };
            if let Some(code) = self.not_undoable(row).await? {
                done.skipped.push(skip(&code));
                continue;
            }
            let step = match row.kind() {
                RunChangeKind::Created => self
                    .move_to_bin(row.place_id, &row.path)
                    .await
                    .map(|_| done.binned += 1),
                RunChangeKind::Changed => {
                    let expected = row.after_hash.clone().map(Sha256Hex);
                    self.write_back(row, expected)
                        .await
                        .map(|()| done.restored += 1)
                }
                RunChangeKind::Deleted => {
                    if self.something_at(row).await? {
                        Err(FileError::ChangedMeanwhile {
                            current: Sha256Hex(String::new()),
                        })
                    } else {
                        self.write_back(row, None)
                            .await
                            .map(|()| done.brought_back += 1)
                    }
                }
            };
            match step {
                Ok(()) => self.mark_undone(run_id, row).await?,
                Err(FileError::DatastoreUnavailable) => {
                    return Err(FileError::DatastoreUnavailable)
                }
                Err(FileError::ChangedMeanwhile { .. }) => {
                    done.skipped.push(skip(CHANGED_SINCE_RUN));
                }
                Err(other) => done.skipped.push(skip(other.code())),
            }
        }
        self.record(
            "run_undone",
            None,
            Some(run_id),
            "An agent's changes to files were undone.",
            serde_json::json!({
                "run_id": run_id.to_string(),
                "restored": done.restored,
                "binned": done.binned,
                "brought_back": done.brought_back,
                "skipped": done.skipped.len(),
            }),
        )
        .await;
        log::run_undone(
            run_id,
            done.restored,
            done.binned,
            done.brought_back,
            done.skipped.len(),
        );
        Ok(done)
    }

    /// Writes the row's `before` version back as a new version with origin Person.
    async fn write_back(
        &self,
        row: &ChangeRow,
        expected_hash: Option<Sha256Hex>,
    ) -> Result<(), FileError> {
        let version = row.before_version_id.ok_or(FileError::VersionNotFound)?;
        let bytes = self.read_version(version).await?.bytes;
        self.write_version(WriteVersion {
            place_id: row.place_id,
            path: row.path.clone(),
            bytes,
            origin: FileVersionOrigin::Person,
            expected_hash,
        })
        .await
        .map(|_| ())
    }

    /// Whether anything is at the row's path now.
    async fn something_at(&self, row: &ChangeRow) -> Result<bool, FileError> {
        let place = self.place_row(row.place_id).await?;
        let abs = paths::confine(&place.root, &row.path)?;
        blocking(move || std::fs::symlink_metadata(&abs).is_ok()).await
    }

    async fn mark_undone(&self, run_id: RunId, row: &ChangeRow) -> Result<(), FileError> {
        sqlx::query(
            "UPDATE run_file_changes SET undone_at = ?4 \
             WHERE run_id = ?1 AND place_id = ?2 AND path = ?3",
        )
        .bind(run_id.to_string())
        .bind(row.place_id.to_string())
        .bind(&row.path)
        .bind(Timestamp::now().to_wire())
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
