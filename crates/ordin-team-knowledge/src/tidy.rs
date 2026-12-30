//! Tidying the copies of repositories (TW-TD-1 to TW-TD-3). Each fetch that brings something adds a pack
//! and libgit2 never joins them, so the packs and the loose objects are now and then written into one
//! pack. One thread does it, a copy at a time; nothing waits for it, and stopping it anywhere leaves a
//! copy that can be read.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use git2::{Odb, Oid, Repository};

use crate::service::lock;

/// A copy is tidied when it has more packs, or more loose objects, than this.
pub const MAX_PACKS: usize = 100;
pub const MAX_LOOSE: usize = 5_000;
/// And was not tidied, or tried, in this time.
const REST: Duration = Duration::from_secs(24 * 3_600);
/// The work folder inside the copy.
pub const WORK: &str = "tidy";

type CopyLock = Arc<tokio::sync::Mutex<()>>;

/// Why a copy was not tidied; the `reason` of the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// The copy cannot be read, or the new pack cannot be written.
    Disk,
    /// The new pack lacks an object.
    Check,
}

impl Stop {
    fn reason(self) -> &'static str {
        match self {
            Stop::Disk => "disk",
            Stop::Check => "check",
        }
    }
}

/// The copies that wait, and when each was last tried. Kept in memory only.
#[derive(Default)]
pub struct Tidying {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    waiting: VecDeque<(PathBuf, CopyLock)>,
    tried: HashMap<PathBuf, Instant>,
    running: bool,
    now: Option<PathBuf>,
    /// The copy in `now` was removed while it was being tidied.
    removed: bool,
}

impl Tidying {
    /// After a successful fetch, with the copy's lock held by the caller: puts the copy in the queue.
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-TD-1
    pub fn look_at(self: &Arc<Self>, path: PathBuf, copy_lock: CopyLock) {
        let mut state = lock(&self.state);
        if state.now.as_ref() == Some(&path) {
            state.removed = false;
        }
        let rests = state.tried.get(&path).is_some_and(|t| t.elapsed() < REST);
        if rests || state.waiting.iter().any(|(p, _)| *p == path) {
            return;
        }
        state.waiting.push_back((path, copy_lock));
        if state.running {
            return;
        }
        // A thread of its own and not the runtime's, so that the end of the program never waits for it.
        let me = Arc::clone(self);
        let started = std::thread::Builder::new()
            .name("team-tidy".to_owned())
            .spawn(move || me.work());
        match started {
            Ok(_) => state.running = true,
            Err(_) => state.waiting.clear(),
        }
    }

    fn work(&self) {
        loop {
            let (path, copy_lock) = {
                let mut state = lock(&self.state);
                let Some(next) = state.waiting.pop_front() else {
                    state.running = false;
                    return;
                };
                state.now = Some(next.0.clone());
                state.removed = false;
                next
            };
            if needs_tidying(&path) {
                lock(&self.state).tried.insert(path.clone(), Instant::now());
                tidy_logged(&path, &copy_lock);
            }
            self.leave(&path, &copy_lock);
        }
    }

    /// The work on `path` is over. What was being written may have kept a removal from finishing, so
    /// it is done again, with the lock held: a copy that was fetched anew meanwhile stays.
    fn leave(&self, path: &Path, copy_lock: &CopyLock) {
        loop {
            {
                let mut state = lock(&self.state);
                if !state.removed {
                    state.now = None;
                    return;
                }
            }
            let _held = copy_lock.blocking_lock();
            if std::mem::take(&mut lock(&self.state).removed) {
                let _ = std::fs::remove_dir_all(path);
            }
        }
    }

    /// Removes a copy that is no longer used.
    pub fn remove_copy(&self, path: &Path) {
        let mut state = lock(&self.state);
        state.waiting.retain(|(p, _)| p != path);
        state.tried.remove(path);
        if state.now.as_deref() == Some(path) {
            state.removed = true;
        }
        drop(state);
        let _ = std::fs::remove_dir_all(path);
    }

    /// Nothing waits and nothing runs.
    #[cfg(test)]
    pub fn idle(&self) -> bool {
        !lock(&self.state).running
    }

    /// As if the last tidying of every copy were more than 24 hours ago.
    #[cfg(test)]
    pub fn a_day_later(&self) {
        lock(&self.state).tried.clear();
    }
}

fn tidy_logged(path: &Path, copy_lock: &tokio::sync::Mutex<()>) {
    let started = Instant::now();
    match tidy(path, copy_lock) {
        Ok(done) => {
            tracing::info!(target: "ordin::team_knowledge", packs_before = done.before, packs_after = done.after, kept = done.kept, elapsed_ms = started.elapsed().as_millis() as u64, "team.copy_tidied");
        }
        Err(stop) => {
            tracing::warn!(target: "ordin::team_knowledge", reason = stop.reason(), "team.copy_not_tidied");
        }
    }
}

/// What a tidying did: packs before and after, and the old files that could not be deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tidied {
    pub before: usize,
    pub after: usize,
    pub kept: usize,
}

/// The whole of TW-TD-2, on the calling thread. The lock is taken only to put the new pack in its place.
// spec: ordin-desktop/components/TeamKnowledgeService#TW-TD-2
// spec: ordin-desktop/components/TeamKnowledgeService#TW-TD-3
pub fn tidy(path: &Path, copy_lock: &tokio::sync::Mutex<()>) -> Result<Tidied, Stop> {
    let _ = std::fs::remove_dir_all(path.join(WORK));
    let done = (|| {
        let noted = note(path)?;
        let name = write(path, &noted)?;
        check(path, &noted)?;
        let _held = copy_lock.blocking_lock();
        put_pack(path, &name)?;
        put_index(path, &name)?;
        let kept = delete_old(path, &noted, &name);
        Ok(Tidied {
            before: noted.before,
            after: pack_files(path)?.0.len(),
            kept,
        })
    })();
    let _ = std::fs::remove_dir_all(path.join(WORK));
    done
}

fn disk<E>(_: E) -> Stop {
    Stop::Disk
}

fn pack_dir(path: &Path) -> PathBuf {
    path.join("objects").join("pack")
}

fn work_dir(path: &Path) -> PathBuf {
    path.join(WORK).join("pack")
}

/// The names, without an ending, of the packs that have their index, and of the files that lack the
/// other half: what a tidying that was stopped left behind.
fn pack_files(path: &Path) -> Result<(Vec<String>, Vec<PathBuf>), Stop> {
    let dir = pack_dir(path);
    let (mut whole, mut halves) = (Vec::new(), Vec::new());
    for entry in std::fs::read_dir(&dir).map_err(disk)? {
        let file = entry.map_err(disk)?.path();
        let Some(stem) = file.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if !stem.starts_with("pack-") {
            continue;
        }
        match file.extension().and_then(|e| e.to_str()) {
            Some("idx") if file.with_extension("pack").exists() => whole.push(stem.to_owned()),
            Some("idx") => halves.push(file),
            Some("pack") if !file.with_extension("idx").exists() => halves.push(file),
            _ => {}
        }
    }
    Ok((whole, halves))
}

fn loose_files(path: &Path) -> Result<Vec<(Oid, PathBuf)>, Stop> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(path.join("objects")).map_err(disk)? {
        let dir = entry.map_err(disk)?.path();
        let Some(head) = dir.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if head.len() != 2 || !dir.is_dir() {
            continue;
        }
        for file in std::fs::read_dir(&dir).map_err(disk)? {
            let file = file.map_err(disk)?.path();
            let id = file
                .file_name()
                .and_then(|n| n.to_str())
                .filter(|tail| tail.len() == 38)
                .and_then(|tail| Oid::from_str(&format!("{head}{tail}")).ok());
            // Anything else is a file that is still being written.
            if let Some(id) = id {
                out.push((id, file));
            }
        }
    }
    Ok(out)
}

fn needs_tidying(path: &Path) -> bool {
    pack_files(path).is_ok_and(|(packs, _)| packs.len() > MAX_PACKS)
        || loose_files(path).is_ok_and(|loose| loose.len() > MAX_LOOSE)
}

/// What is there now, but for the largest pack (step 1).
pub struct Noted {
    before: usize,
    packs: Vec<String>,
    halves: Vec<PathBuf>,
    loose: Vec<PathBuf>,
    /// Every object of `packs` and `loose`, once.
    pub objects: Vec<Oid>,
}

pub fn note(path: &Path) -> Result<Noted, Stop> {
    let (mut packs, halves) = pack_files(path)?;
    let before = packs.len();
    let dir = pack_dir(path);
    let size =
        |name: &String| std::fs::metadata(dir.join(format!("{name}.pack"))).map_or(0, |m| m.len());
    if let Some(largest) = packs.iter().max_by_key(|name| size(name)).cloned() {
        packs.retain(|name| *name != largest);
    }
    let mut seen = HashSet::new();
    let mut objects = Vec::new();
    for name in &packs {
        for id in index_objects(&dir.join(format!("{name}.idx")))? {
            if seen.insert(id) {
                objects.push(id);
            }
        }
    }
    let mut loose = Vec::new();
    for (id, file) in loose_files(path)? {
        if seen.insert(id) {
            objects.push(id);
        }
        loose.push(file);
    }
    Ok(Noted {
        before,
        packs,
        halves,
        loose,
        objects,
    })
}

/// The ids in a pack's index: version 2 is a magic number, the version, 256 running totals and then the
/// ids in order. Another version is not one that libgit2 writes.
fn index_objects(file: &Path) -> Result<Vec<Oid>, Stop> {
    const HEAD: usize = 8 + 256 * 4;
    let bytes = std::fs::read(file).map_err(disk)?;
    if bytes.len() < HEAD || bytes[..8] != [0xff, b't', b'O', b'c', 0, 0, 0, 2] {
        return Err(Stop::Disk);
    }
    let total = u32::from_be_bytes([
        bytes[HEAD - 4],
        bytes[HEAD - 3],
        bytes[HEAD - 2],
        bytes[HEAD - 1],
    ]) as usize;
    let (ids, _) = bytes
        .get(HEAD..HEAD + total * 20)
        .ok_or(Stop::Disk)?
        .as_chunks::<20>();
    ids.iter()
        .map(|id| Oid::from_bytes(id).map_err(disk))
        .collect()
}

/// One new pack with every noted object, in the work folder (step 2); its name without an ending.
pub fn write(path: &Path, noted: &Noted) -> Result<String, Stop> {
    // Not with its parents: a copy that was removed meanwhile is not made again.
    std::fs::create_dir(path.join(WORK)).map_err(disk)?;
    let work = work_dir(path);
    std::fs::create_dir(&work).map_err(disk)?;
    let repo = Repository::open_bare(path).map_err(disk)?;
    let mut builder = repo.packbuilder().map_err(disk)?;
    builder.set_threads(1);
    for id in &noted.objects {
        builder.insert_object(*id, None).map_err(disk)?;
    }
    builder.write(&work, 0).map_err(disk)?;
    let index = std::fs::read_dir(&work)
        .map_err(disk)?
        .filter_map(|e| Some(e.ok()?.path()))
        .find(|p| p.extension().is_some_and(|e| e == "idx"))
        .ok_or(Stop::Disk)?;
    // On the disk before anything old is deleted; not every system lets a file be flushed from here.
    for file in [index.with_extension("pack"), index.clone()] {
        if let Ok(file) = std::fs::File::open(file) {
            let _ = file.sync_all();
        }
    }
    let name = index.file_stem().and_then(|s| s.to_str());
    name.map(str::to_owned).ok_or(Stop::Disk)
}

/// The new pack, opened by itself, holds every noted object (step 3).
pub fn check(path: &Path, noted: &Noted) -> Result<(), Stop> {
    let alone = Odb::new().map_err(disk)?;
    let work = path.join(WORK);
    alone
        .add_disk_alternate(work.to_str().ok_or(Stop::Disk)?)
        .map_err(disk)?;
    for id in &noted.objects {
        alone.read_header(*id).map_err(|_| Stop::Check)?;
    }
    Ok(())
}

/// Step 4, with the copy's lock held. The pack goes before its index, by which it is found.
pub fn put_pack(path: &Path, name: &str) -> Result<(), Stop> {
    put(path, &format!("{name}.pack"))
}

pub fn put_index(path: &Path, name: &str) -> Result<(), Stop> {
    put(path, &format!("{name}.idx"))
}

fn put(path: &Path, file: &str) -> Result<(), Stop> {
    let to = pack_dir(path).join(file);
    // Joining the same objects again gives the same pack, which is there already.
    if to.exists() {
        return Ok(());
    }
    std::fs::rename(work_dir(path).join(file), to).map_err(disk)
}

/// Deletes the noted files and no others; how many could not be deleted. A pack goes before its index,
/// so that one that is in use stays whole and the next tidying notes it again.
pub fn delete_old(path: &Path, noted: &Noted, new: &str) -> usize {
    let dir = pack_dir(path);
    let mut kept = 0;
    for name in noted.packs.iter().filter(|name| *name != new) {
        if gone(&dir.join(format!("{name}.pack"))) {
            kept += usize::from(!gone(&dir.join(format!("{name}.idx"))));
        } else {
            kept += 2;
        }
    }
    for half in &noted.halves {
        let other = if half.extension().is_some_and(|e| e == "idx") {
            half.with_extension("pack")
        } else {
            half.with_extension("idx")
        };
        if !other.exists() {
            kept += usize::from(!gone(half));
        }
    }
    for file in &noted.loose {
        kept += usize::from(!gone(file));
    }
    kept
}

fn gone(file: &Path) -> bool {
    match std::fs::remove_file(file) {
        Ok(()) => true,
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}
