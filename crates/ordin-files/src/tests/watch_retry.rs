//! A folder change that could not be recorded is tried again (FileService.md FS-WR-1 to FS-WR-4).
//! A trigger in the real SQLite database refuses chosen rows, so a batch fails at a known point.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use tokio::sync::broadcast;

use super::support::*;
use crate::types::{PlaceChange, PlaceChangeKind, WriteVersion};
use crate::watch::{retry_pause, Kept, Seen};
use crate::{
    FileError, FileVersionOrigin, Place, PlaceKind, WATCH_RETRY_LONGEST, WATCH_RETRY_TRIES,
};

async fn run(fx: &Fixture, sql: &str) {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
        .execute(fx.pool())
        .await
        .unwrap();
}

/// Refuses an index row whose path matches, until `allow`.
async fn refuse(fx: &Fixture, path: &str) {
    run(
        fx,
        &format!(
            "CREATE TRIGGER refuse BEFORE INSERT ON file_index WHEN NEW.path GLOB '{path}' \
             BEGIN SELECT RAISE(ABORT, 'refused by the test'); END"
        ),
    )
    .await;
}

async fn allow(fx: &Fixture) {
    run(fx, "DROP TRIGGER refuse").await;
}

fn drain(rx: &mut broadcast::Receiver<PlaceChange>) -> Vec<(String, PlaceChangeKind)> {
    let mut out = Vec::new();
    while let Ok(change) = rx.try_recv() {
        out.push((change.path, change.change));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn created(path: &str) -> (String, PlaceChangeKind) {
    (path.to_owned(), PlaceChangeKind::Created)
}

fn ready(place: &Place, paths: &[&str]) -> HashMap<(crate::PlaceId, String), Instant> {
    let long_ago = Instant::now() - Duration::from_secs(5);
    paths
        .iter()
        .map(|path| ((place.id, (*path).to_owned()), long_ago))
        .collect()
}

#[tokio::test]
async fn a_failed_batch_is_kept_and_recorded_at_the_next_try() {
    let fx = fixture().await;
    let place = fx.place("W", PlaceKind::WorkspaceFolder).await;
    fx.put(&place, "a.md", b"alpha");
    let mut changes = fx.service.subscribe_changes();
    let mut kept = HashMap::new();
    refuse(&fx, "a.md").await;
    fx.service
        .flush_ready(&mut ready(&place, &["a.md"]), &mut kept, false)
        .await;
    assert!(drain(&mut changes).is_empty());
    assert_eq!((kept[&place.id].failed, kept[&place.id].tries), (1, 1));
    allow(&fx).await;

    // Its pause has not run out: nothing is tried, and a path that joins waits with it.
    fx.put(&place, "b.md", b"beta");
    kept.get_mut(&place.id).unwrap().next = Some(Instant::now() + Duration::from_secs(60));
    fx.service
        .flush_ready(&mut ready(&place, &["b.md"]), &mut kept, false)
        .await;
    assert!(drain(&mut changes).is_empty());
    assert_eq!(kept[&place.id].paths.len(), 2);
    assert_eq!(
        kept[&place.id].tries, 0,
        "a path that joins starts the count again"
    );

    kept.get_mut(&place.id).unwrap().next = Some(Instant::now());
    fx.service
        .flush_ready(&mut HashMap::new(), &mut kept, false)
        .await;
    assert_eq!(drain(&mut changes), [created("a.md"), created("b.md")]);
    assert!(kept.is_empty());
}

#[tokio::test]
async fn the_paths_are_dropped_after_the_last_try() {
    let fx = fixture().await;
    let place = fx.place("W", PlaceKind::WorkspaceFolder).await;
    fx.put(&place, "a.md", b"alpha");
    refuse(&fx, "a.md").await;
    let mut kept: HashMap<_, Kept> = HashMap::new();
    let mut pending = ready(&place, &["a.md"]);
    let mut tries = 0;
    loop {
        fx.service.flush_ready(&mut pending, &mut kept, false).await;
        tries += 1;
        match kept.get_mut(&place.id) {
            Some(batch) => batch.next = None,
            None => break,
        }
        assert!(tries < 100, "the tries never end");
    }
    assert_eq!(
        tries,
        WATCH_RETRY_TRIES + 1,
        "the first try and the further ones"
    );
}

#[tokio::test]
async fn shutting_down_tries_once_more_and_keeps_nothing() {
    let fx = fixture().await;
    let place = fx.place("W", PlaceKind::WorkspaceFolder).await;
    fx.put(&place, "a.md", b"alpha");
    let mut changes = fx.service.subscribe_changes();
    refuse(&fx, "a.md").await;
    let mut kept = HashMap::new();
    fx.service
        .flush_ready(&mut ready(&place, &["a.md"]), &mut kept, false)
        .await;
    allow(&fx).await;
    fx.service
        .flush_ready(&mut HashMap::new(), &mut kept, true)
        .await;
    assert_eq!(drain(&mut changes), [created("a.md")]);
    assert!(kept.is_empty());
}

#[tokio::test]
async fn a_place_that_is_gone_is_not_tried_again() {
    let fx = fixture().await;
    let place = fx.place("W", PlaceKind::PersonsFolder).await;
    fx.service.remove_place(place.id).await.unwrap();
    let mut kept = HashMap::new();
    fx.service
        .flush_ready(&mut ready(&place, &["a.md"]), &mut kept, false)
        .await;
    assert!(kept.is_empty());
}

#[tokio::test]
async fn a_new_folder_recorded_without_all_its_files_is_finished_by_the_next_try() {
    let fx = fixture().await;
    let place = fx.place("W", PlaceKind::WorkspaceFolder).await;
    for file in ["new/a.md", "new/b.md", "new/sub/c.md"] {
        fx.put(&place, file, file.as_bytes());
    }
    let mut changes = fx.service.subscribe_changes();
    refuse(&fx, "new/b.md").await;
    let mut seen = Seen::default();
    let batch = vec!["new".to_owned()];
    let error = fx
        .service
        .record_batch(place.id, batch.clone(), &mut seen)
        .await
        .unwrap_err();
    assert!(matches!(error, FileError::DatastoreUnavailable));
    let mut all = drain(&mut changes);
    allow(&fx).await;
    // One that was recorded changes before the next try.
    fx.put(&place, "new/a.md", b"longer than it was before");

    fx.service
        .record_batch(place.id, batch, &mut seen)
        .await
        .unwrap();

    all.extend(drain(&mut changes));
    all.sort_by(|a, b| a.0.cmp(&b.0));
    let modified = ("new/a.md".to_owned(), PlaceChangeKind::Modified);
    let (first, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(|c| *c != modified);
    assert_eq!(rest.len(), 1, "the later change is told once");
    assert_eq!(
        first,
        [
            created("new/"),
            created("new/a.md"),
            created("new/b.md"),
            created("new/sub/c.md")
        ]
    );
    let found = fx.service.search(&[place.id], "longer", 5).await.unwrap();
    assert_eq!(found.hits.len(), 1, "one text row, not two");
}

#[tokio::test]
async fn a_folder_rename_that_stopped_half_way_keeps_every_history() {
    let fx = fixture().await;
    let place = fx.place("W", PlaceKind::WorkspaceFolder).await;
    for file in ["old/a.md", "old/b.md"] {
        fx.put(&place, file, file.as_bytes());
        let bytes = format!("{file} again").into_bytes();
        fx.service
            .write_version(WriteVersion {
                place_id: place.id,
                path: file.to_owned(),
                bytes,
                origin: FileVersionOrigin::Person,
                expected_hash: None,
            })
            .await
            .unwrap();
    }
    fx.service.rescan_place(place.id).await.unwrap();
    let mut changes = fx.service.subscribe_changes();
    std::fs::rename(fx.root(&place).join("old"), fx.root(&place).join("new")).unwrap();
    run(
        &fx,
        "CREATE TRIGGER refuse BEFORE UPDATE OF path ON file_versions WHEN NEW.path = 'new/b.md' \
         BEGIN SELECT RAISE(ABORT, 'refused by the test'); END",
    )
    .await;
    let mut seen = Seen::default();
    let batch = vec!["new".to_owned(), "old".to_owned()];
    fx.service
        .record_batch(place.id, batch.clone(), &mut seen)
        .await
        .unwrap_err();
    allow(&fx).await;
    fx.service
        .record_batch(place.id, batch, &mut seen)
        .await
        .unwrap();

    for file in ["new/a.md", "new/b.md"] {
        assert_eq!(fx.service.versions(place.id, file).await.unwrap().len(), 2);
    }
    let renamed = |to: &str, from: &str| {
        let from = from.to_owned();
        (to.to_owned(), PlaceChangeKind::Renamed { from })
    };
    assert_eq!(
        drain(&mut changes),
        [
            renamed("new/", "old/"),
            renamed("new/a.md", "old/a.md"),
            renamed("new/b.md", "old/b.md")
        ]
    );
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM file_index WHERE path GLOB 'old*'")
        .fetch_one(fx.pool())
        .await
        .unwrap();
    assert_eq!(left, 0);
}

// Unix only: a file nobody may read.
#[cfg(unix)]
#[tokio::test]
async fn a_file_that_cannot_be_read_does_not_stop_the_others() {
    use std::os::unix::fs::PermissionsExt;
    let fx = fixture().await;
    let place = fx.place("W", PlaceKind::WorkspaceFolder).await;
    let sealed = fx.put(&place, "a.md", b"sealed");
    fx.put(&place, "b.md", b"beta");
    std::fs::set_permissions(&sealed, std::fs::Permissions::from_mode(0o000)).unwrap();
    let mut changes = fx.service.subscribe_changes();
    fx.service
        .process_batch(place.id, vec!["a.md".into(), "b.md".into()])
        .await
        .unwrap();
    assert_eq!(drain(&mut changes), [created("b.md")]);
}

#[test]
fn the_pause_doubles_up_to_its_longest() {
    let pauses: Vec<u64> = (0..7).map(|n| retry_pause(n).as_secs()).collect();
    assert_eq!(pauses, [1, 2, 4, 8, 16, 30, 30]);
    assert_eq!(retry_pause(u32::MAX), WATCH_RETRY_LONGEST);
}
