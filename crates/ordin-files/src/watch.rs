//! Watching places (FileService.md Internal Logic 1.3, 5.1, 5.2, 5a): one `notify` watcher per
//! place root, a per-path debounce, and the start-up rescan.

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use notify::{EventKind, RecursiveMode, Watcher};
use ordin_types::domain::places::PlaceKind;
use ordin_types::time::Timestamp;
use ordin_types::PlaceId;
use sqlx::Row;
use tokio::sync::{broadcast, mpsc, watch};
use tokio::task::JoinHandle;

use crate::attribution::LeftOver;
use crate::error::FileError;
use crate::log;
use crate::moving::Carry;
use crate::paths::{is_listing_path, is_temp_name, relative_to};
use crate::service::{lock, FileService};
use crate::types::{PlaceChange, PlaceChangeKind};
use crate::versions::blocking;
use crate::{
    MAX_FOLDER_DEPTH, WATCH_DEBOUNCE, WATCH_RETRY_FIRST, WATCH_RETRY_LONGEST, WATCH_RETRY_TRIES,
};

/// One path a watcher reported, relative to its place.
pub(crate) struct WatchEvent {
    place_id: PlaceId,
    rel: String,
}

/// One place's paths that are ready to be recorded, or wait for a new try (FS-WR-1, FS-WR-2).
#[derive(Default)]
pub(crate) struct Kept {
    pub(crate) paths: BTreeSet<String>,
    seen: Seen,
    /// Failures since the batch began; they set the pause.
    pub(crate) failed: u32,
    /// Tries since a path last joined; they set the limit.
    pub(crate) tries: u32,
    /// When to try again; `None` for a batch that was never tried.
    pub(crate) next: Option<Instant>,
}

/// What the failed tries of a batch did before they stopped (FS-WR-4).
#[derive(Default)]
pub(crate) struct Seen {
    /// Folders found new: their own row may be written while their files are not.
    new_folders: BTreeSet<String>,
    /// Folders already announced, and as what.
    told: HashMap<String, Told>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Told {
    Gone,
    There,
}

impl Seen {
    /// Notes that `folder` is announced as `what`; false when it already was.
    fn tell(&mut self, folder: &str, what: Told) -> bool {
        self.told.insert(folder.to_owned(), what) != Some(what)
    }
}

/// The pause after the failure that follows `failed` earlier ones.
pub(crate) fn retry_pause(failed: u32) -> Duration {
    WATCH_RETRY_FIRST
        .saturating_mul(2u32.saturating_pow(failed))
        .min(WATCH_RETRY_LONGEST)
}

/// The watchers, the event pump and the background tasks of one service.
#[derive(Default)]
pub(crate) struct WatchState {
    watchers: HashMap<PlaceId, notify::RecommendedWatcher>,
    events: Option<mpsc::UnboundedSender<WatchEvent>>,
    stop: Option<watch::Sender<bool>>,
    tasks: Vec<JoinHandle<()>>,
}

impl FileService {
    /// Starts the watcher task and the start-up rescan of every watched place. Returns at once.
    pub async fn start(self: &Arc<Self>) -> Result<(), FileError> {
        self.ensure_pump();
        let left = self.left_over_claims().await?;
        let ids = self.watched_places().await?;
        let mut to_scan = Vec::new();
        for id in ids {
            let place = self.place_row(id).await?;
            let present = blocking({
                let root = place.root.clone();
                move || root.is_dir()
            })
            .await?;
            if !present {
                log::place_missing(id);
                continue;
            }
            if self.start_watcher(id, place.kind, &place.root).is_ok() {
                to_scan.push(id);
            }
        }
        self.spawn_rescan(to_scan, left);
        Ok(())
    }

    pub(crate) async fn watched_places(&self) -> Result<Vec<PlaceId>, FileError> {
        let rows = sqlx::query("SELECT id FROM places WHERE watched = 1 ORDER BY added_at, id")
            .fetch_all(&self.pool)
            .await?;
        let mut ids = Vec::new();
        for row in &rows {
            let id: String = row.try_get("id")?;
            ids.push(PlaceId::parse(&id).map_err(|_| FileError::DatastoreUnavailable)?);
        }
        Ok(ids)
    }

    /// Flushes pending index writes and stops the watcher (SA-XC-13).
    // spec: ordin-desktop/components/FileService#SA-XC-13
    pub async fn shutdown(&self) {
        self.stopping.store(true, Ordering::SeqCst);
        let (stop, tasks) = {
            let mut state = lock(&self.watching);
            state.watchers.clear();
            state.events = None;
            (state.stop.take(), std::mem::take(&mut state.tasks))
        };
        if let Some(stop) = stop {
            let _ = stop.send(true);
        }
        for task in tasks {
            let _ = task.await;
        }
    }

    pub async fn watch(&self, place_ids: &[PlaceId]) -> Result<(), FileError> {
        self.ensure_pump();
        let mut scan = Vec::new();
        for id in place_ids {
            let place = self.place_row(*id).await?;
            sqlx::query("UPDATE places SET watched = 1 WHERE id = ?1")
                .bind(id.to_string())
                .execute(&self.pool)
                .await?;
            self.start_watcher(*id, place.kind, &place.root)?;
            if place.index_state == "none" {
                scan.push(*id);
            }
        }
        self.spawn_rescan(scan, LeftOver::default());
        Ok(())
    }

    /// Stops the watchers and sets `watched = 0`; the index is kept for search.
    pub async fn unwatch(&self, place_ids: &[PlaceId]) {
        for id in place_ids {
            lock(&self.watching).watchers.remove(id);
            let done = sqlx::query("UPDATE places SET watched = 0 WHERE id = ?1")
                .bind(id.to_string())
                .execute(&self.pool)
                .await;
            if let Err(error) = done {
                tracing::warn!(
                    component = crate::log::COMPONENT,
                    error_class = crate::error::db_class(&error),
                    "files.datastore_failed"
                );
            }
        }
    }

    pub fn subscribe_changes(&self) -> broadcast::Receiver<PlaceChange> {
        self.changes.subscribe()
    }

    /// Creates the event pump on first use.
    fn ensure_pump(&self) {
        let Some(service) = self.me.upgrade() else {
            return;
        };
        let mut state = lock(&self.watching);
        if state.events.is_some() {
            return;
        }
        self.stopping.store(false, Ordering::SeqCst);
        let (tx, rx) = mpsc::unbounded_channel();
        let (stop_tx, stop_rx) = watch::channel(false);
        state.events = Some(tx);
        state.stop = Some(stop_tx);
        state
            .tasks
            .push(tokio::spawn(async move { service.pump(rx, stop_rx).await }));
    }

    /// Rescans `ids`. Claims the last process left are settled first, and its wide claims close for
    /// each place whose rescan succeeded, whatever happened to the others (Internal Logic 6a,
    /// FS-LIVE-4); a place whose rescan failed keeps its row for the next start.
    // spec: ordin-desktop/components/FileService#FS-LIVE-4
    fn spawn_rescan(&self, ids: Vec<PlaceId>, left: LeftOver) {
        let Some(service) = self.me.upgrade() else {
            return;
        };
        let task = tokio::spawn(async move {
            if service.settle_left_over(&left).await.is_err() {
                tracing::warn!(component = crate::log::COMPONENT, "files.claims_left_open");
            }
            let mut failed = BTreeSet::new();
            for id in ids {
                if let Err(error) = service.rescan_place(id).await {
                    log::watch_failed(id, error_class(&error));
                    failed.insert(id);
                }
            }
            if service.close_left_over(left, &failed).await.is_err() {
                tracing::warn!(component = crate::log::COMPONENT, "files.claims_left_open");
            }
        });
        lock(&self.watching).tasks.push(task);
    }

    /// One `notify` watcher on the place root, recursive (Internal Logic 1.3).
    // spec: ordin-desktop/components/FileService#SA-RECON-09
    fn start_watcher(
        &self,
        place_id: PlaceId,
        kind: PlaceKind,
        root: &std::path::Path,
    ) -> Result<(), FileError> {
        let sender = lock(&self.watching)
            .events
            .clone()
            .ok_or(FileError::WatchFailed)?;
        let base = root.to_path_buf();
        let mut watcher =
            notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
                let Ok(event) = result else { return };
                if matches!(event.kind, EventKind::Access(_)) {
                    return;
                }
                for path in &event.paths {
                    let Some(rel) = relative_to(&base, path) else {
                        continue;
                    };
                    if rel.is_empty() || rel.split('/').count() > MAX_FOLDER_DEPTH + 1 {
                        continue;
                    }
                    if rel.split('/').any(is_temp_name) {
                        continue;
                    }
                    // spec: ordin-desktop/components/FileService#FS-GR-3
                    if is_listing_path(kind, &rel) {
                        continue;
                    }
                    let _ = sender.send(WatchEvent { place_id, rel });
                }
            })
            .map_err(|_| {
                log::watch_failed(place_id, "start");
                FileError::WatchFailed
            })?;
        watcher.watch(root, RecursiveMode::Recursive).map_err(|_| {
            log::watch_failed(place_id, "watch");
            FileError::WatchFailed
        })?;
        lock(&self.watching).watchers.insert(place_id, watcher);
        Ok(())
    }

    /// Debounces per path, then handles each place's ready paths together so a rename's two
    /// halves are seen in one batch.
    async fn pump(
        self: Arc<Self>,
        mut rx: mpsc::UnboundedReceiver<WatchEvent>,
        mut stop: watch::Receiver<bool>,
    ) {
        let mut pending: HashMap<(PlaceId, String), Instant> = HashMap::new();
        let mut kept: HashMap<PlaceId, Kept> = HashMap::new();
        let mut tick = tokio::time::interval(Duration::from_millis(100));
        loop {
            tokio::select! {
                Some(event) = rx.recv() => {
                    pending.insert((event.place_id, event.rel), Instant::now());
                }
                _ = tick.tick() => {
                    self.flush_ready(&mut pending, &mut kept, false).await;
                }
                _ = stop.changed() => {
                    while let Ok(event) = rx.try_recv() {
                        pending.insert((event.place_id, event.rel), Instant::now());
                    }
                    self.flush_ready(&mut pending, &mut kept, true).await;
                    break;
                }
            }
        }
    }

    /// Records the paths whose debounce has run out, and the kept ones whose pause has. `force`
    /// takes them all, once, and keeps nothing (shutdown).
    // spec: ordin-desktop/components/FileService#FS-WR-1
    // spec: ordin-desktop/components/FileService#FS-WR-2
    pub(crate) async fn flush_ready(
        &self,
        pending: &mut HashMap<(PlaceId, String), Instant>,
        kept: &mut HashMap<PlaceId, Kept>,
        force: bool,
    ) {
        let ready: Vec<(PlaceId, String)> = pending
            .iter()
            .filter(|(_, at)| force || at.elapsed() >= WATCH_DEBOUNCE)
            .map(|(key, _)| key.clone())
            .collect();
        for key in ready {
            pending.remove(&key);
            // Ordin's own folder changes are dropped now: a later try would be past their window.
            if self.is_quiet(key.0, &key.1) {
                continue;
            }
            let batch = kept.entry(key.0).or_default();
            batch.paths.insert(key.1);
            batch.tries = 0;
        }
        let due: Vec<PlaceId> = kept
            .iter()
            .filter(|(_, batch)| force || batch.next.is_none_or(|next| next <= Instant::now()))
            .map(|(place_id, _)| *place_id)
            .collect();
        for place_id in due {
            let Some(mut batch) = kept.remove(&place_id) else {
                continue;
            };
            let paths = batch.paths.iter().cloned().collect();
            match self.record_batch(place_id, paths, &mut batch.seen).await {
                Ok(()) => {
                    if batch.failed > 0 {
                        log::watch_recovered(place_id, batch.failed);
                    }
                }
                Err(error) => {
                    if batch.failed == 0 {
                        log::watch_failed(place_id, error_class(&error));
                    }
                    if force || !matches!(error, FileError::DatastoreUnavailable) {
                        continue;
                    }
                    // spec: ordin-desktop/components/FileService#FS-WR-3
                    if batch.tries >= WATCH_RETRY_TRIES {
                        log::watch_given_up(place_id, batch.failed);
                        continue;
                    }
                    batch.next = Some(Instant::now() + retry_pause(batch.failed));
                    batch.tries += 1;
                    batch.failed = batch.failed.saturating_add(1);
                    kept.insert(place_id, batch);
                }
            }
        }
    }

    #[cfg(test)]
    pub(crate) async fn process_batch(
        &self,
        place_id: PlaceId,
        paths: Vec<String>,
    ) -> Result<(), FileError> {
        self.record_batch(place_id, paths, &mut Seen::default())
            .await
    }

    /// Internal Logic 5.2: stat each path; gone, new or changed. A vanished and an appeared file
    /// with the same bytes are a rename (5a). A vanished and an appeared folder in one batch whose
    /// files match by their path below the folder are a folder rename (FS-FO-9): each file follows
    /// as `Renamed`, and the folder itself is announced once, with `path` ending in `/`.
    ///
    /// `seen` is what earlier tries of the same batch did before they failed; empty at the first.
    // spec: ordin-desktop/components/FileService#FS-WR-4
    pub(crate) async fn record_batch(
        &self,
        place_id: PlaceId,
        paths: Vec<String>,
        seen: &mut Seen,
    ) -> Result<(), FileError> {
        let place = self.place_row(place_id).await?;
        let mut removed: Vec<(String, crate::index::IndexRow)> = Vec::new();
        let mut created: Vec<String> = Vec::new();
        let mut modified: Vec<String> = Vec::new();
        let mut vanished: Vec<String> = Vec::new();
        let mut appeared: Vec<String> = Vec::new();
        let mut names = ExactNames::default();
        for rel in paths {
            if self.is_quiet(place_id, &rel) {
                continue;
            }
            // Inside a folder this batch already saw go or come: that folder's walk covers it.
            if vanished
                .iter()
                .chain(appeared.iter())
                .any(|f| rel.starts_with(&format!("{f}/")))
            {
                continue;
            }
            let abs = place.root.join(&rel);
            let probe = abs.clone();
            let kind = blocking(move || {
                std::fs::symlink_metadata(&probe).ok().map(|m| {
                    (
                        m.is_dir(),
                        m.is_file(),
                        i64::try_from(m.len()).unwrap_or(i64::MAX),
                        crate::versions::mtime_ns(&m),
                    )
                })
            })
            .await?;
            // A disk that ignores case finds `old` after it became `Old`: that path is gone.
            let kind = if kind.is_some() && !names.holds(&abs).await? {
                None
            } else {
                kind
            };
            match kind {
                None => {
                    if let Some(row) = self.index_row(place_id, &rel).await? {
                        if !row.is_folder {
                            removed.push((rel, row));
                        }
                    } else {
                        // spec: ordin-desktop/components/FileService#FS-FO-9
                        let folder = format!("{rel}/");
                        let files = self.index_files_under(place_id, &folder).await?;
                        let was_folder = self.index_row(place_id, &folder).await?.is_some();
                        if was_folder || !files.is_empty() {
                            removed.extend(files);
                            vanished.push(rel);
                        }
                    }
                }
                Some((true, _, _, mtime)) => {
                    let folder = format!("{rel}/");
                    let again = seen.new_folders.contains(&rel);
                    if again || self.index_row(place_id, &folder).await?.is_none() {
                        seen.new_folders.insert(rel.clone());
                        self.index_folder(place_id, &rel, mtime).await?;
                        for (file, size, mtime) in self.scan_new_folder(&place, &rel).await? {
                            // An earlier try may have recorded some of the files.
                            let known = if again {
                                self.index_row(place_id, &file).await?
                            } else {
                                None
                            };
                            match known {
                                Some(row) if row.size == size && row.mtime_ns == mtime => {}
                                Some(_) => modified.push(file),
                                None if created.contains(&file) => {}
                                None => created.push(file),
                            }
                        }
                        appeared.push(rel);
                    }
                }
                Some((false, true, size, mtime)) => match self.index_row(place_id, &rel).await? {
                    Some(row) if row.size == size && row.mtime_ns == mtime => {}
                    Some(_) => modified.push(rel),
                    None => {
                        if !created.contains(&rel) {
                            created.push(rel);
                        }
                    }
                },
                Some(_) => {}
            }
        }
        // Pair a vanished folder's files with an appeared folder's by their path below it.
        let mut renamed: Vec<(String, String)> = Vec::new();
        let mut folder_renames: Vec<(String, String)> = Vec::new();
        for gone in &vanished {
            let below = format!("{gone}/");
            let mut target: Option<&String> = None;
            for came in &appeared {
                let matches = removed.iter().any(|(from, _)| {
                    from.strip_prefix(&below)
                        .is_some_and(|rest| created.contains(&format!("{came}/{rest}")))
                });
                if matches {
                    target = if target.is_none() { Some(came) } else { None };
                    if target.is_none() {
                        break;
                    }
                }
            }
            if let Some(came) = target {
                if folder_renames.iter().any(|(_, to)| to == came) {
                    continue;
                }
                for (from, _) in &removed {
                    if let Some(rest) = from.strip_prefix(&below) {
                        let to = format!("{came}/{rest}");
                        if created.contains(&to) {
                            renamed.push((from.clone(), to));
                        }
                    }
                }
                folder_renames.push((gone.clone(), came.clone()));
            }
        }
        // Pair vanished and appeared files by their bytes.
        let mut hashes: HashMap<String, String> = HashMap::new();
        if !removed.is_empty() && !created.is_empty() {
            for rel in &created {
                let target = place.root.join(rel);
                if let Some(hash) = blocking(move || {
                    std::fs::read(&target)
                        .ok()
                        .map(|b| crate::versions::hash_of(&b))
                })
                .await?
                {
                    hashes.insert(rel.clone(), hash);
                }
            }
            let paired_from: Vec<String> = renamed.iter().map(|(f, _)| f.clone()).collect();
            let paired_to: Vec<String> = renamed.iter().map(|(_, t)| t.clone()).collect();
            for (from, row) in &removed {
                if paired_from.contains(from) {
                    continue;
                }
                let Some(old_hash) = &row.hash else { continue };
                let matches: Vec<&String> = created
                    .iter()
                    .filter(|c| !paired_to.contains(c) && hashes.get(*c) == Some(old_hash))
                    .collect();
                if let [only] = matches.as_slice() {
                    renamed.push((from.clone(), (*only).clone()));
                }
            }
        }
        // The folders themselves, once each.
        for gone in &vanished {
            match folder_renames.iter().find(|(from, _)| from == gone) {
                Some((from, to)) => {
                    let gone_is_new = seen.tell(from, Told::Gone);
                    if seen.tell(to, Told::There) || gone_is_new {
                        self.emit(folder_change(
                            place_id,
                            to,
                            PlaceChangeKind::Renamed {
                                from: format!("{from}/"),
                            },
                            false,
                        ));
                    }
                }
                None => {
                    if seen.tell(gone, Told::Gone) {
                        self.emit(folder_change(
                            place_id,
                            gone,
                            PlaceChangeKind::Removed,
                            false,
                        ));
                    }
                }
            }
        }
        for came in &appeared {
            if !folder_renames.iter().any(|(_, to)| to == came) && seen.tell(came, Told::There) {
                self.emit(folder_change(
                    place_id,
                    came,
                    PlaceChangeKind::Created,
                    false,
                ));
            }
        }
        let renamed_from: Vec<&String> = renamed.iter().map(|(f, _)| f).collect();
        let renamed_to: Vec<&String> = renamed.iter().map(|(_, t)| t).collect();
        for (from, _) in &removed {
            if renamed_from.contains(&from) {
                continue;
            }
            self.note_run_removal(place_id, from).await?;
            self.remove_index_path(place_id, from).await?;
            self.emit(removed_change(place_id, from));
        }
        for (from, to) in &renamed {
            // FS-UR-1: a rename is two changes, recorded before the history is carried.
            self.note_run_rename(&place, from, to, hashes.get(to).map(String::as_str))
                .await?;
            self.rename_seen(&place, from, to).await?;
        }
        // What is left of a vanished folder's rows: its folders.
        for gone in &vanished {
            self.remove_index_prefix(place_id, &format!("{gone}/"))
                .await?;
        }
        for rel in &created {
            if renamed_to.contains(&rel) {
                continue;
            }
            if let Some(change) = self.record_file(&place, rel, true).await? {
                self.emit(change);
            }
        }
        for rel in &modified {
            if let Some(change) = self.record_file(&place, rel, false).await? {
                self.emit(change);
            }
        }
        Ok(())
    }

    /// `index_changed_file` for one path of a batch. A file that cannot be read or has just gone is
    /// left out, as in a rescan, so the other paths of its batch are still recorded.
    async fn record_file(
        &self,
        place: &crate::service::PlaceRow,
        rel: &str,
        is_new: bool,
    ) -> Result<Option<PlaceChange>, FileError> {
        let abs = place.root.join(rel);
        match self.index_changed_file(place, rel, &abs, is_new).await {
            Err(FileError::NotFound) => Ok(None),
            other => other,
        }
    }

    /// The index rows of the files under a folder (`prefix` ends with `/`).
    async fn index_files_under(
        &self,
        place_id: PlaceId,
        prefix: &str,
    ) -> Result<Vec<(String, crate::index::IndexRow)>, FileError> {
        let rows = sqlx::query(
            "SELECT path, size_bytes, mtime_ns, hash FROM file_index \
             WHERE place_id = ?1 AND is_folder = 0 AND substr(path, 1, length(?2)) = ?2 \
             ORDER BY path",
        )
        .bind(place_id.to_string())
        .bind(prefix)
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in &rows {
            out.push((
                row.try_get("path")?,
                crate::index::IndexRow {
                    is_folder: false,
                    size: row.try_get("size_bytes")?,
                    mtime_ns: row.try_get("mtime_ns")?,
                    hash: row.try_get("hash")?,
                },
            ));
        }
        Ok(out)
    }

    /// A rename made by another app: the history follows the file before `Renamed` is announced.
    async fn rename_seen(
        &self,
        place: &crate::service::PlaceRow,
        from: &str,
        to: &str,
    ) -> Result<(), FileError> {
        match self.carry_history(place.id, from, to).await? {
            Carry::Moved => {}
            Carry::Collision => {
                // Both histories stay where they are.
                log::file_move_history_kept(place.id);
                self.remove_index_path(place.id, from).await?;
                let _ = self.record_file(place, to, true).await?;
            }
        }
        let latest = self.latest(place.id, to).await?;
        self.emit(PlaceChange {
            place_id: place.id,
            path: to.to_owned(),
            change: PlaceChangeKind::Renamed {
                from: from.to_owned(),
            },
            observed_at: Timestamp::now(),
            by_ordin: false,
            version: latest.as_ref().map(|v| v.version),
            origin: latest.map(|v| v.origin),
        });
        Ok(())
    }

    /// Folders inside a folder that appeared whole (moved in, unpacked) are indexed; its files
    /// are returned with their size and time, to be paired with vanished ones or indexed as new.
    async fn scan_new_folder(
        &self,
        place: &crate::service::PlaceRow,
        rel: &str,
    ) -> Result<Vec<(String, i64, i64)>, FileError> {
        let root = place.root.join(rel);
        let stop = self.stopping.clone();
        let (walked, _) = blocking(move || crate::index::walk(&root, None, &stop)).await?;
        let mut files = Vec::new();
        for entry in walked {
            let inner = format!("{rel}/{}", entry.rel);
            if entry.is_folder {
                self.index_folder(place.id, &inner, entry.mtime_ns).await?;
            } else {
                files.push((inner, entry.size, entry.mtime_ns));
            }
        }
        Ok(files)
    }
}

/// The change for a folder itself (FS-FO-9): `path` ends with `/`.
pub(crate) fn folder_change(
    place_id: PlaceId,
    folder: &str,
    change: PlaceChangeKind,
    by_ordin: bool,
) -> PlaceChange {
    PlaceChange {
        place_id,
        path: format!("{}/", folder.trim_end_matches('/')),
        change,
        observed_at: Timestamp::now(),
        by_ordin,
        version: None,
        origin: None,
    }
}

/// Whether a path's last name is on disk with exactly that case. A disk that ignores case
/// (macOS, Windows) still finds `old` after it was renamed `Old`; the listing of the parent tells
/// them apart. Listings are kept for the batch.
#[derive(Default)]
struct ExactNames {
    #[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
    listed: HashMap<std::path::PathBuf, Vec<String>>,
}

impl ExactNames {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    async fn holds(&mut self, abs: &std::path::Path) -> Result<bool, FileError> {
        let (Some(parent), Some(name)) = (abs.parent(), abs.file_name().and_then(|n| n.to_str()))
        else {
            return Ok(true);
        };
        if !self.listed.contains_key(parent) {
            let dir = parent.to_path_buf();
            let names = blocking(move || {
                std::fs::read_dir(&dir)
                    .map(|entries| {
                        entries
                            .filter_map(Result::ok)
                            .filter_map(|e| e.file_name().to_str().map(str::to_owned))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default()
            })
            .await?;
            self.listed.insert(parent.to_path_buf(), names);
        }
        Ok(self.listed[parent].iter().any(|n| n == name))
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    async fn holds(&mut self, _abs: &std::path::Path) -> Result<bool, FileError> {
        Ok(true)
    }
}

fn removed_change(place_id: PlaceId, path: &str) -> PlaceChange {
    PlaceChange {
        place_id,
        path: path.to_owned(),
        change: PlaceChangeKind::Removed,
        observed_at: Timestamp::now(),
        by_ordin: false,
        version: None,
        origin: None,
    }
}

pub(crate) fn error_class(error: &FileError) -> &'static str {
    match error {
        FileError::DatastoreUnavailable => "datastore",
        FileError::WatchFailed => "watch",
        FileError::NotFound => "not_found",
        _ => "other",
    }
}
