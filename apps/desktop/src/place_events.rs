//! `place_changed` (ServiceApi.md SVC-FO-7): the File Service's changes, gathered per place into
//! the set of folders that changed, sent at most once every 500 ms per place for places of a
//! workspace that is not in ordin's Bin. The Service API crate does not reach the File Service, so
//! the program that holds both runs this task, as it does for `setup_progress`.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ordin_files::{FileService, PlaceChange, PlaceChangeKind};
use ordin_journal::Journal;
use ordin_types::PlaceId;
use ordin_workspaces::{WorkspaceListFilter, WorkspaceService};
use tokio::sync::broadcast::error::RecvError;
use tokio_util::sync::CancellationToken;

/// One event per place at most this often; the first at most this long after a quiet period.
// spec: ordin-desktop/components/ServiceApi#SVC-FO-7
pub(crate) const PLACE_EVENT_WINDOW: Duration = Duration::from_millis(500);
/// More changed folders than this become `["*"]`.
pub(crate) const PLACE_EVENT_MAX_FOLDERS: usize = 50;
/// How often the window is checked.
const TICK: Duration = Duration::from_millis(100);

/// The folder a path is in: `a/b.md` → `a/`, `b.md` → "" (the place's root). A folder's own path
/// (ending with `/`) is in its parent.
fn folder_of(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(at) => format!("{}/", &trimmed[..at]),
        None => String::new(),
    }
}

/// The folders one change touches (SVC-FO-7): the folder the path is in; for a folder change, the
/// folder itself too; for a rename, the same for `from`.
pub(crate) fn folders_of(change: &PlaceChange) -> Vec<String> {
    let mut out = Vec::new();
    let mut add = |path: &str| {
        out.push(folder_of(path));
        if path.ends_with('/') {
            out.push(path.to_owned());
        }
    };
    add(&change.path);
    if let PlaceChangeKind::Renamed { from } = &change.change {
        add(from);
    }
    out
}

/// The per-place sets and their windows.
#[derive(Default)]
pub(crate) struct Coalescer {
    pending: HashMap<PlaceId, (Instant, BTreeSet<String>)>,
}

impl Coalescer {
    pub(crate) fn add(&mut self, change: &PlaceChange, now: Instant) {
        let entry = self
            .pending
            .entry(change.place_id)
            .or_insert_with(|| (now, BTreeSet::new()));
        entry.1.extend(folders_of(change));
    }

    /// The places whose window has passed, with `folders` as the event carries them.
    pub(crate) fn ready(&mut self, now: Instant) -> Vec<(PlaceId, Vec<String>)> {
        let due: Vec<PlaceId> = self
            .pending
            .iter()
            .filter(|(_, (since, _))| now.duration_since(*since) >= PLACE_EVENT_WINDOW)
            .map(|(id, _)| *id)
            .collect();
        let mut out = Vec::with_capacity(due.len());
        for id in due {
            if let Some((_, folders)) = self.pending.remove(&id) {
                let folders = if folders.len() > PLACE_EVENT_MAX_FOLDERS {
                    vec!["*".to_owned()]
                } else {
                    folders.into_iter().collect()
                };
                out.push((id, folders));
            }
        }
        out
    }
}

/// The places of every workspace not in ordin's Bin.
async fn live_places(workspaces: &WorkspaceService) -> HashSet<PlaceId> {
    let mut out = HashSet::new();
    let Ok(list) = workspaces.list(WorkspaceListFilter::NotInBin).await else {
        return out;
    };
    for workspace in list {
        if let Ok(places) = workspaces.places(workspace.id).await {
            out.extend(places.into_iter().map(|p| p.id));
        }
    }
    out
}

/// Runs until `shutdown` is cancelled.
pub(crate) async fn run(
    files: Arc<FileService>,
    workspaces: Arc<WorkspaceService>,
    journal: Arc<Journal>,
    shutdown: CancellationToken,
) {
    let mut changes = files.subscribe_changes();
    let mut coalescer = Coalescer::default();
    let mut tick = tokio::time::interval(TICK);
    loop {
        tokio::select! {
            () = shutdown.cancelled() => break,
            received = changes.recv() => match received {
                Ok(change) => coalescer.add(&change, Instant::now()),
                // Changes were missed: nothing names their folders, so every open folder of every
                // place rereads at its next event; the File Service's channel holds 4 096.
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => break,
            },
            _ = tick.tick() => {
                let ready = coalescer.ready(Instant::now());
                if ready.is_empty() {
                    continue;
                }
                let live = live_places(&workspaces).await;
                for (place_id, folders) in ready {
                    if !live.contains(&place_id) {
                        continue;
                    }
                    let data = serde_json::json!({ "place_id": place_id, "folders": folders });
                    if let Err(e) = journal.append_event("place_changed", data).await {
                        tracing::warn!(
                            component = "desktop",
                            place_id = place_id.to_string().as_str(),
                            code = ordin_types::CodedError::code(&e),
                            "place_event_failed"
                        );
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use ordin_files::PlaceChangeKind;
    use ordin_types::time::Timestamp;

    use super::*;

    fn change(place: PlaceId, path: &str, kind: PlaceChangeKind) -> PlaceChange {
        PlaceChange {
            place_id: place,
            path: path.to_owned(),
            change: kind,
            observed_at: Timestamp::now(),
            by_ordin: false,
            version: None,
            origin: None,
        }
    }

    #[test]
    fn the_folders_a_change_touches() {
        let p = PlaceId::new();
        let cases = [
            (
                change(p, "inbox/a.md", PlaceChangeKind::Created),
                vec!["inbox/"],
            ),
            (change(p, "a.md", PlaceChangeKind::Modified), vec![""]),
            (
                change(p, "x/y/", PlaceChangeKind::Created),
                vec!["x/", "x/y/"],
            ),
            (
                change(p, "top/", PlaceChangeKind::Removed),
                vec!["", "top/"],
            ),
            (
                change(
                    p,
                    "new/a.md",
                    PlaceChangeKind::Renamed {
                        from: "old/a.md".to_owned(),
                    },
                ),
                vec!["new/", "old/"],
            ),
            (
                change(
                    p,
                    "new/",
                    PlaceChangeKind::Renamed {
                        from: "old/".to_owned(),
                    },
                ),
                vec!["", "new/", "", "old/"],
            ),
        ];
        for (c, want) in cases {
            assert_eq!(folders_of(&c), want, "{}", c.path);
        }
    }

    // spec: ordin-desktop/components/ServiceApi#SVC-FO-7
    #[test]
    fn place_changed_coalesces() {
        // 1 000 files written into one folder over 2 s, then quiet for 2 s.
        let p = PlaceId::new();
        let start = Instant::now();
        let mut c = Coalescer::default();
        let mut events = Vec::new();
        for ms in 0..4_000u64 {
            let now = start + Duration::from_millis(ms);
            if ms < 2_000 && ms % 2 == 0 {
                c.add(
                    &change(p, &format!("inbox/{ms}.md"), PlaceChangeKind::Created),
                    now,
                );
            }
            if ms % 100 == 0 {
                events.extend(c.ready(now));
            }
        }
        assert!(events.len() <= 5, "{} events", events.len());
        assert!(!events.is_empty());
        for (place, folders) in &events {
            assert_eq!(*place, p);
            assert_eq!(folders, &vec!["inbox/".to_owned()]);
        }
    }

    #[test]
    fn the_first_event_comes_within_the_window() {
        let p = PlaceId::new();
        let start = Instant::now();
        let mut c = Coalescer::default();
        c.add(&change(p, "a/x.md", PlaceChangeKind::Created), start);
        assert!(c.ready(start + Duration::from_millis(400)).is_empty());
        let out = c.ready(start + PLACE_EVENT_WINDOW);
        assert_eq!(out, vec![(p, vec!["a/".to_owned()])]);
        assert!(
            c.ready(start + Duration::from_secs(5)).is_empty(),
            "quiet again"
        );
    }

    #[test]
    fn edge_more_than_50_folders() {
        let p = PlaceId::new();
        let start = Instant::now();
        let mut c = Coalescer::default();
        for n in 0..60 {
            c.add(
                &change(p, &format!("f{n}/a.md"), PlaceChangeKind::Modified),
                start,
            );
        }
        assert_eq!(
            c.ready(start + PLACE_EVENT_WINDOW),
            vec![(p, vec!["*".to_owned()])]
        );
    }

    #[test]
    fn places_are_kept_apart() {
        let (p, q) = (PlaceId::new(), PlaceId::new());
        let start = Instant::now();
        let mut c = Coalescer::default();
        c.add(&change(p, "a/x.md", PlaceChangeKind::Created), start);
        c.add(&change(q, "b/y.md", PlaceChangeKind::Created), start);
        let mut out = c.ready(start + PLACE_EVENT_WINDOW);
        out.sort_by_key(|(id, _)| *id == q);
        assert_eq!(
            out,
            vec![(p, vec!["a/".to_owned()]), (q, vec!["b/".to_owned()])]
        );
    }
}
