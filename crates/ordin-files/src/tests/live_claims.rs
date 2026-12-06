//! A write claim refuses only while its run is alive (FileService.md FS-LIVE-1 to FS-LIVE-6):
//! one test per Gherkin scenario and Error Table row of the amendment.

use std::time::Duration;

use ordin_types::RunId;

use super::support::*;
use crate::types::{MoveEntry, OnClash};
use crate::{AgentWriteTarget, FileError, FileService, Place, PlaceKind};

async fn claim_file(fx: &Fixture, place: &Place, path: &str, run: RunId) {
    let abs = fx.root(place).join(path);
    fx.service
        .open_agent_write(run, "Write", AgentWriteTarget::File(abs))
        .await
        .unwrap();
}

async fn claim_rows(fx: &Fixture, run: RunId) -> Vec<Option<String>> {
    let rows: Vec<(Option<String>,)> =
        sqlx::query_as("SELECT place_id FROM agent_write_claims WHERE run_id = ?1")
            .bind(run.to_string())
            .fetch_all(fx.pool())
            .await
            .unwrap();
    rows.into_iter().map(|(place,)| place).collect()
}

async fn until_no_claims(fx: &Fixture, run: RunId) {
    let gone = async {
        while !claim_rows(fx, run).await.is_empty() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(5), gone)
        .await
        .expect("the run's claims are settled in the background");
}

// spec: ordin-desktop/components/FileService#FS-LIVE-1
// spec: ordin-desktop/components/FileService#FS-LIVE-2
#[tokio::test]
async fn happy_a_claim_left_by_a_crashed_run_does_not_refuse_a_rename() {
    let fx = fixture().await;
    let own = fx.place("Own", PlaceKind::WorkspaceFolder).await;
    fx.put(&own, "other/a.md", b"a");
    let x = RunId::new();
    claim_file(&fx, &own, "other/a.md", x).await;
    fx.runs.end(x);

    fx.service
        .rename_entry(own.id, "other", "Old outputs")
        .await
        .unwrap();

    assert!(fx.root(&own).join("Old outputs/a.md").exists());
    assert!(!fx.root(&own).join("other").exists());
    assert!(fx.service.orphans_met.lock().unwrap().contains(&x));
    until_no_claims(&fx, x).await;
}

// spec: ordin-desktop/components/FileService#FS-LIVE-2
#[tokio::test]
async fn a_run_not_alive_is_met_once_per_process() {
    let fx = fixture().await;
    let own = fx.place("Own", PlaceKind::WorkspaceFolder).await;
    fx.put(&own, "page.md", b"a");
    let x = RunId::new();
    claim_file(&fx, &own, "page.md", x).await;
    fx.runs.end(x);

    assert!(!fx
        .service
        .agent_write_open(own.id, "page.md")
        .await
        .unwrap());
    assert!(!fx
        .service
        .agent_write_open(own.id, "page.md")
        .await
        .unwrap());

    assert_eq!(fx.service.orphans_met.lock().unwrap().len(), 1);
}

// spec: ordin-desktop/components/FileService#FS-LIVE-1
#[tokio::test]
async fn error_a_live_runs_claim_still_refuses() {
    let fx = fixture().await;
    let own = fx.place("Own", PlaceKind::WorkspaceFolder).await;
    fx.put(&own, "other/b.md", b"b");
    let y = RunId::new();
    claim_file(&fx, &own, "other/b.md", y).await;

    let error = fx
        .service
        .move_folder_to_bin(own.id, "other")
        .await
        .unwrap_err();

    assert!(matches!(error, FileError::MoveInUse { by_run } if by_run == y));
    assert!(fx.root(&own).join("other/b.md").exists());
}

// The refusal carries its run to the screen (FS-LIVE-5; ErrorHandling.md EH-HOLD-1).
// spec: ordin-desktop/components/FileService#FS-LIVE-5
#[test]
fn the_in_use_refusal_names_its_run_and_no_other_error_does() {
    use ordin_types::CodedError;
    let run = RunId::new();
    assert_eq!(
        FileError::MoveInUse { by_run: run }.held_by_run(),
        Some(run)
    );
    assert_eq!(FileError::MoveIntoItself.held_by_run(), None);
}

// spec: ordin-desktop/components/FileService#FS-LIVE-1
#[tokio::test]
async fn edge_a_dead_runs_claim_does_not_hide_a_live_one_beneath_it() {
    let fx = fixture().await;
    let own = fx.place("Own", PlaceKind::WorkspaceFolder).await;
    fx.put(&own, "notes/c.md", b"c");
    let x = RunId::new();
    fx.service
        .open_agent_write(x, "Bash", AgentWriteTarget::Anywhere)
        .await
        .unwrap();
    fx.runs.end(x);
    let y = RunId::new();
    claim_file(&fx, &own, "notes/c.md", y).await;

    let error = fx
        .service
        .move_entry(MoveEntry {
            from_place: own.id,
            from: "notes".to_owned(),
            to_place: own.id,
            to_folder: "elsewhere/".to_owned(),
            on_clash: OnClash::Ask,
        })
        .await
        .unwrap_err();

    assert!(matches!(error, FileError::MoveInUse { by_run } if by_run == y));
}

// spec: ordin-desktop/components/FileService#FS-LIVE-3
#[tokio::test]
async fn edge_pushes_are_not_held_by_a_run_that_is_gone() {
    let fx = fixture().await;
    let place = fx.place("Linked", PlaceKind::WorkingCopy).await;
    fx.put(&place, "page.md", b"a");
    let x = RunId::new();
    claim_file(&fx, &place, "page.md", x).await;
    assert!(fx
        .service
        .agent_write_open(place.id, "page.md")
        .await
        .unwrap());

    fx.runs.end(x);

    assert!(!fx
        .service
        .agent_write_open(place.id, "page.md")
        .await
        .unwrap());
}

// spec: ordin-desktop/components/FileService#FS-LIVE-4
#[tokio::test]
async fn edge_one_unreadable_place_does_not_keep_every_claim() {
    let fx = fixture().await;
    let _p = fx.place("P", PlaceKind::WorkingCopy).await;
    let q = fx.place("Q", PlaceKind::WorkingCopy).await;
    let x = RunId::new();
    fx.service
        .open_agent_write(x, "Bash", AgentWriteTarget::Anywhere)
        .await
        .unwrap();
    // The last process ended without closing it; Q's folder cannot be rescanned at the next start.
    fx.runs.end(x);
    let moved = fx.dir.0.join("q-away");
    std::fs::rename(fx.root(&q), &moved).unwrap();

    let next = second_service(&fx).await;
    next.start().await.unwrap();
    let only_q = async {
        loop {
            let rows = claim_rows(&fx, x).await;
            if rows == vec![Some(q.id.to_string())] {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(5), only_q)
        .await
        .expect("the wide claim closes for P and a row stays for Q");

    assert!(next
        .claim_at_or_under(q.id, "a.md")
        .await
        .unwrap()
        .is_none());
    next.shutdown().await;
}

// spec: ordin-desktop/components/FileService#FS-LIVE-1
#[tokio::test]
async fn edge_before_liveness_is_set_nothing_refuses() {
    let fx = fixture().await;
    let own = fx.place("Own", PlaceKind::WorkspaceFolder).await;
    fx.put(&own, "left/a.md", b"a");
    let x = RunId::new();
    claim_file(&fx, &own, "left/a.md", x).await;
    let unset: std::sync::Arc<FileService> = FileService::new_with_bin(
        crate::FileServiceDeps {
            journal: fx.journal.clone(),
            rules: fx.rules.clone(),
            agent_folders: fx.agent_folders.clone(),
            data_root: fx.data_root.clone(),
        },
        fx.bin.clone(),
    )
    .await
    .unwrap();

    unset.rename_entry(own.id, "left", "Kept").await.unwrap();

    assert!(fx.root(&own).join("Kept/a.md").exists());
}
