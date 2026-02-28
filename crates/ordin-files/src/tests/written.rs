//! FS-RUN-1: the files a run wrote.

use ordin_types::time::Timestamp;
use ordin_types::RunId;

use super::support::*;
use crate::types::WriteVersion;
use crate::{FileVersionOrigin, PlaceKind};

async fn write_as(fx: &Fixture, place: &crate::Place, path: &str, run_id: RunId, text: &str) {
    fx.service
        .write_version(WriteVersion {
            place_id: place.id,
            path: path.into(),
            bytes: text.as_bytes().to_vec(),
            origin: FileVersionOrigin::Run {
                run_id,
                tool: "Write".into(),
            },
            expected_hash: None,
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn happy_path_each_file_once_newest_first() {
    let fx = fixture().await;
    let place = fx.place("P", PlaceKind::PersonsFolder).await;
    let (r, s) = (RunId::new(), RunId::new());
    let since = Timestamp::now();
    write_as(&fx, &place, "a.md", r, "1").await;
    tokio::time::sleep(std::time::Duration::from_millis(3)).await;
    write_as(&fx, &place, "a.md", r, "2").await;
    tokio::time::sleep(std::time::Duration::from_millis(3)).await;
    write_as(&fx, &place, "b.md", r, "1").await;
    write_as(&fx, &place, "c.md", s, "1").await;
    let written = fx.service.files_written_by_run(r, since, 50).await.unwrap();
    let paths: Vec<&str> = written.iter().map(|w| w.path.as_str()).collect();
    assert_eq!(paths, ["b.md", "a.md"]);
    let newest = fx.service.versions(place.id, "a.md").await.unwrap();
    assert_eq!(written[1].file_version_id, newest.last().unwrap().id);
    assert!(written.iter().all(|w| w.place_id == place.id));
    let one = fx.service.files_written_by_run(r, since, 1).await.unwrap();
    assert_eq!(one.len(), 1);
}

#[tokio::test]
async fn edge_case_versions_before_since_are_not_read() {
    let fx = fixture().await;
    let place = fx.place("P", PlaceKind::PersonsFolder).await;
    let r = RunId::new();
    write_as(&fx, &place, "a.md", r, "1").await;
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let since = Timestamp::now();
    let written = fx.service.files_written_by_run(r, since, 50).await.unwrap();
    assert!(written.is_empty());
}

#[tokio::test]
async fn error_path_a_limit_outside_1_to_200_is_refused() {
    let fx = fixture().await;
    for limit in [0, 201] {
        let err = fx
            .service
            .files_written_by_run(RunId::new(), Timestamp::now(), limit)
            .await
            .unwrap_err();
        assert_eq!(err.code(), "FILE_LIMIT_INVALID");
    }
}
