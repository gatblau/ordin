//! Gherkin "Feature: Team Knowledge Service — a team workspace stays in step by itself (ADR-141)",
//! its Error Table rows, the schedule under a paused clock and migration step 5 (plan 42 Phase 5).

use std::time::Duration;

use ordin_journal::{ApplyMode, Datastore, DatastoreConfig, MigrationRegistry, MIGRATIONS};
use ordin_push::{PushError, PushNotice};
use ordin_types::domain::TeamAccess;
use ordin_types::{KnowledgePageId, WorkspaceId};
use sqlx::Row;

use super::support::*;
use super::team::{opened_by_priya, shared};
use crate::files;
use crate::model::*;
use crate::service::{lock, TeamKnowledgeService};
use crate::store;
use crate::team_sync::{first_offset, SyncEvent, SyncTiming};

const MIB: u64 = 1_048_576;

/// W in state team with its standing approval approved (the Background).
async fn team() -> Rig {
    let (rig, _, _) = shared().await;
    let row = rig
        .service
        .synced_team(rig.ws)
        .await
        .unwrap()
        .expect("team");
    assert!(row.approval.is_some(), "the first share's approval stands");
    rig
}

async fn sync_share(rig: &Rig) -> Result<(), crate::TeamError> {
    let guard = rig.service.workspace_lock(rig.ws);
    let _held = guard.lock().await;
    rig.service.sync_share(rig.ws).await
}

async fn sync_get(rig: &Rig, ws: WorkspaceId, cycle: bool) -> Result<(), crate::TeamError> {
    let guard = rig.service.workspace_lock(ws);
    let _held = guard.lock().await;
    rig.service.sync_get(ws, cycle).await
}

async fn sync_state(rig: &Rig, ws: WorkspaceId) -> TeamSyncState {
    rig.service
        .status(ws)
        .await
        .unwrap()
        .team_workspace
        .expect("team workspace")
        .sync
        .state
}

pub(super) async fn replaced_rows(
    rig: &Rig,
    ws: WorkspaceId,
) -> Vec<(String, String, String, String)> {
    let pool = rig.service.pool().unwrap().clone();
    sqlx::query("SELECT by_login, change, subject, replaced_by FROM team_activity WHERE workspace_id = ?1 AND kind = 'replaced'")
        .bind(ws.to_string())
        .fetch_all(&pool)
        .await
        .unwrap()
        .iter()
        .map(|r| {
            (
                r.get::<String, _>("by_login"),
                r.get::<String, _>("change"),
                r.get::<String, _>("subject"),
                r.get::<String, _>("replaced_by"),
            )
        })
        .collect()
}

fn add_page(rig: &Rig, title: &str, body: &str) -> KnowledgePageId {
    let id = KnowledgePageId::new();
    rig.pages
        .pages
        .lock()
        .unwrap()
        .insert(id, page(id, title, body, ""));
    id
}

async fn wait_for(mut done: impl FnMut() -> bool) {
    for _ in 0..400 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the condition was not met");
}

// Scenario: Happy path — a change is shared 2 minutes after the last change (TW-SY-3)
// Behavioural check (plan 42 Phase 5): an edited page is shared after the wait, with no card.
#[tokio::test]
async fn happy_path_a_change_is_shared_after_the_last_change() {
    let rig = team().await;
    rig.service.set_sync_timing(SyncTiming {
        cycle: Duration::from_secs(300),
        share_after: Duration::from_millis(300),
    });
    let standing = rig
        .service
        .synced_team(rig.ws)
        .await
        .unwrap()
        .unwrap()
        .approval;
    let before = rig.push.count();
    add_page(&rig, "Supplier rates", "Rates for Q3.");
    rig.service.on_sync_event(SyncEvent::Pages(rig.ws)).await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    // A second save restarts the wait: nothing is sent yet.
    rig.service.on_sync_event(SyncEvent::Pages(rig.ws)).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(rig.push.count(), before, "the wait restarted");
    wait_for(|| rig.push.count() == before + 1).await;
    rig.wait_idle().await;
    let p = rig.push.last();
    assert_eq!(
        p.standing, standing,
        "sent under the standing approval, with no card"
    );
    assert_eq!(p.review_branch, None, "TW-SY-6: straight to the branch");
    rig.approve(&p).await;
    let pages: Vec<String> = rig
        .host
        .files()
        .keys()
        .filter(|k| k.starts_with("pages/"))
        .cloned()
        .collect();
    assert_eq!(pages.len(), 1, "the branch holds the page");
    let status = rig.service.status(rig.ws).await.unwrap();
    let sync = status.team_workspace.unwrap().sync;
    assert_eq!(sync.state, TeamSyncState::InStep);
    assert!(sync.last_synced_at.is_some());
}

// TW-SY-3 under a paused clock: 120 s after the last change, each change restarting the wait.
#[tokio::test]
async fn schedule_share_timer_waits_120_seconds_after_the_last_change() {
    let rig = Rig::new().await;
    let fired = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    lock(&rig.service.seams).record_due = Some(fired.clone());
    tokio::time::pause();
    let start = tokio::time::Instant::now();
    rig.service.arm_share_timer(rig.ws);
    tokio::time::advance(Duration::from_secs(60)).await;
    rig.service.arm_share_timer(rig.ws);
    tokio::time::advance(Duration::from_secs(119)).await;
    tokio::task::yield_now().await;
    assert!(
        lock(&fired).is_empty(),
        "no share 119 s after the last change"
    );
    tokio::time::advance(Duration::from_secs(2)).await;
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
    let fired = lock(&fired).clone();
    assert_eq!(fired.len(), 1, "one share for both changes");
    let waited = fired[0].1 - start;
    assert!(
        waited >= Duration::from_secs(180) && waited <= Duration::from_secs(181),
        "{waited:?}"
    );
    assert!(rig.service.is_dirty(rig.ws));
}

// TW-SY-3 / SA-TEAM-SY-06: the first 300 s cycle at an offset in [0, 300) s; the defaults are the spec's.
#[tokio::test]
async fn schedule_cycle_is_300_seconds_with_a_spread_first_offset() {
    assert_eq!(
        SyncTiming::default(),
        SyncTiming {
            cycle: Duration::from_secs(300),
            share_after: Duration::from_secs(120),
        }
    );
    let mut seen = std::collections::HashSet::new();
    for _ in 0..200 {
        let o = first_offset(Duration::from_secs(300));
        assert!(o < Duration::from_secs(300));
        seen.insert(o.as_secs() / 30);
    }
    assert!(seen.len() > 3, "the offsets are spread: {seen:?}");
    assert_eq!(first_offset(Duration::ZERO), Duration::ZERO);
}

// Scenario: Happy path — a colleague's workflow is taken in at the 5-minute get (TW-SY-2)
#[tokio::test]
async fn happy_path_a_colleagues_workflow_is_taken_in_at_the_get() {
    let asha = team().await;
    let (priya, pws) = opened_by_priya(&asha).await;
    asha.workflows.save(asha.ws, "Clause check", "v1");
    sync_share(&asha).await.unwrap();
    let p = asha.push.last();
    asha.approve(&p).await;
    assert!(
        asha.host
            .files()
            .keys()
            .any(|k| k.starts_with("workflows/") && k.ends_with(".workflow.yaml")),
        "the workflow file is in the team folder"
    );
    sync_get(&priya, pws, true).await.unwrap();
    let w = priya.workflows.of(pws, "Clause check").expect("taken in");
    assert_eq!(w.versions.len(), 1);
    assert_eq!(w.notes, vec!["From your team: asha-patel".to_owned()]);
}

// Scenario: Edge case — the later share wins and the earlier is listed (TW-SY-7)
// Plan 42 Phase 5: two shares of one workflow, the later wins with one `replaced` entry.
#[tokio::test]
async fn edge_case_the_later_share_wins_and_the_earlier_is_listed() {
    let asha = team().await;
    let (priya, pws) = opened_by_priya(&asha).await;
    asha.workflows.save(asha.ws, "Clause check", "v1");
    sync_share(&asha).await.unwrap();
    asha.approve(&asha.push.last()).await;
    sync_get(&priya, pws, false).await.unwrap();
    // Priya's standing card is approved, and she shares her change.
    let card = priya
        .push
        .sync_cards
        .lock()
        .unwrap()
        .last()
        .cloned()
        .expect("a card");
    assert_eq!(card.workspace_id, pws);
    priya
        .service
        .sync_decided(pws, ordin_types::ApprovalId::new(), true)
        .await;
    priya.workflows.save(pws, "Clause check", "priya's change");
    {
        let guard = priya.service.workspace_lock(pws);
        let _held = guard.lock().await;
        priya.service.sync_share(pws).await.unwrap();
    }
    let pp = priya.push.last();
    push_to_host(&pp.clone_path, &pp.commit, &asha.host, &pp.branch);
    // Asha changed it too since the last sync.
    asha.workflows
        .save(asha.ws, "Clause check", "asha's change");
    sync_get(&asha, asha.ws, false).await.unwrap();
    let w = asha.workflows.of(asha.ws, "Clause check").unwrap();
    assert_eq!(
        w.versions.last().unwrap(),
        &workflow_yaml("Clause check", "asha's change"),
        "this computer's version is kept"
    );
    assert_eq!(
        replaced_rows(&asha, asha.ws).await,
        vec![(
            "priya-shah".to_owned(),
            "workflow_changed".to_owned(),
            "Clause check".to_owned(),
            "asha-patel".to_owned()
        )]
    );
    // Asha's next share is the later share: it writes her version.
    sync_share(&asha).await.unwrap();
    let p = asha.push.last();
    asha.approve(&p).await;
    let path = asha
        .host
        .files()
        .keys()
        .find(|k| k.starts_with("workflows/"))
        .cloned()
        .unwrap();
    assert_eq!(
        asha.host.file(&path).unwrap(),
        workflow_yaml("Clause check", "asha's change").into_bytes()
    );
}

// Scenario: Error — the host refuses the push (TW-SY-25); Error Table row PUSH_REVIEW_REQUIRED.
// spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-25
#[tokio::test]
async fn error_the_host_refuses_the_push() {
    let rig = team().await;
    add_page(&rig, "Supplier rates", "Rates.");
    sync_share(&rig).await.unwrap();
    let first = rig.push.last();
    assert_eq!(first.review_branch, None);
    rig.service
        .on_notice(PushNotice::TeamShareFailed {
            share_id: first.share_id,
            code: "PUSH_REVIEW_REQUIRED",
        })
        .await;
    assert_eq!(
        rig.push.last().share_id,
        first.share_id,
        "no other share is proposed"
    );
    assert_eq!(sync_state(&rig, rig.ws).await, TeamSyncState::PushRefused);
    assert!(
        rig.service.share_allowed(rig.ws).await,
        "the next cycle tries again"
    );
    assert_eq!(TeamSyncState::PushRefused.wire_name(), "push_refused");
}

// Scenario: Edge case — paused, then resumed (TW-SY-10); Error Table row TEAM_WS_SYNC_PAUSED.
#[tokio::test]
async fn edge_case_paused_then_resumed() {
    let rig = team().await;
    let status = rig.service.pause_sync(rig.ws).await.unwrap();
    assert_eq!(
        status.team_workspace.unwrap().sync.state,
        TeamSyncState::Paused
    );
    assert_eq!(
        rig.service.sync_now(rig.ws).await.unwrap_err().code,
        "TEAM_WS_SYNC_PAUSED"
    );
    let gets = |kinds: Vec<String>| kinds.iter().filter(|k| *k == "team_knowledge_got").count();
    let before = gets(rig.journal_kinds().await);
    add_page(&rig, "Supplier rates", "Rates.");
    rig.service.on_sync_event(SyncEvent::Pages(rig.ws)).await;
    rig.service.sync_cycle().await;
    rig.wait_idle().await;
    assert_eq!(
        gets(rig.journal_kinds().await),
        before,
        "nothing is fetched while paused"
    );
    assert!(rig.service.is_dirty(rig.ws), "the change is still marked");
    let proposals = rig.push.count();
    rig.service.resume_sync(rig.ws).await.unwrap();
    rig.wait_idle().await;
    assert!(gets(rig.journal_kinds().await) > before, "a get ran");
    assert_eq!(rig.push.count(), proposals + 1, "a share ran");
}

// Scenario: Edge case — a local folder over 500 MiB stays here (TW-SY-9); Error Table row TEAM_WS_FOLDER_TOO_LARGE.
#[tokio::test]
async fn edge_case_a_local_folder_over_500_mib_stays_here() {
    let rig = team().await;
    // 620 MiB in all: 31 scans of 20 MiB.
    let names: Vec<String> = (0..31).map(|n| format!("scan-{n}.pdf")).collect();
    let files: Vec<(&str, u64)> = names.iter().map(|n| (n.as_str(), 20 * MIB)).collect();
    let scans = rig.workspaces.local_folder(rig.ws, "Scans", &files);
    let offered = rig.status().await.team_workspace.unwrap().folders_offered;
    assert!(offered
        .iter()
        .any(|o| o.source_link_id == scans.id && o.folder_too_large));
    let e = rig
        .service
        .copy_folder(rig.ws, scans.id, true)
        .await
        .unwrap_err();
    assert_eq!(e.code, "TEAM_WS_FOLDER_TOO_LARGE");
    assert!(
        rig.workspaces
            .links_of(rig.ws)
            .iter()
            .any(|l| l.id == scans.id),
        "Scans stays linked on this computer"
    );
    assert!(rig.workspaces.doc_keys(rig.ws).is_empty());
    let offered = rig.status().await.team_workspace.unwrap().folders_offered;
    assert!(offered.is_empty(), "answered");
}

// Scenario: Happy path — a local folder is copied and a large file stays (TW-SY-9);
// Error Table row TEAM_WS_DOCUMENT_TOO_LARGE.
#[tokio::test]
async fn happy_path_a_local_folder_is_copied_and_a_large_file_stays() {
    let rig = team().await;
    let contracts = rig.workspaces.local_folder(
        rig.ws,
        "Contracts",
        &[
            ("a.md", MIB),
            ("b.md", MIB),
            ("c.md", MIB),
            ("video.mp4", 80 * MIB),
        ],
    );
    let status = rig
        .service
        .copy_folder(rig.ws, contracts.id, true)
        .await
        .unwrap();
    let keys = rig.workspaces.doc_keys(rig.ws);
    assert_eq!(keys.len(), 1);
    assert_eq!(keys[0].1, "Contracts");
    let key = keys[0].0.clone();
    for f in ["a.md", "b.md", "c.md"] {
        assert!(rig.workspaces.document(rig.ws, &key, f).is_some());
    }
    assert!(rig.workspaces.document(rig.ws, &key, "video.mp4").is_none());
    let video = files::document_path(&key, "video.mp4");
    assert!(status
        .problems
        .iter()
        .any(|p| p.path == video && p.code == "TEAM_WS_DOCUMENT_TOO_LARGE"));
    // The share carries the folder and its three files.
    sync_share(&rig).await.unwrap();
    let p = rig.push.last();
    rig.approve(&p).await;
    let files = rig.host.files();
    assert!(files.contains_key(&files::documents_folder_path(&key)));
    for f in ["a.md", "b.md", "c.md"] {
        assert!(files.contains_key(&files::document_path(&key, f)), "{f}");
    }
    assert!(!files.contains_key(&video));
    let unsent =
        <FakeWorkspaces as crate::ports::TeamWorkspaces>::unsent_documents(&rig.workspaces, rig.ws)
            .await
            .unwrap();
    assert!(unsent.is_empty(), "marked sent");
}

// Scenario: Happy path — a copied folder is named in the status, and
// Edge case — only system files stayed behind (TW-SY-28).
#[tokio::test]
async fn a_copied_folder_is_named_in_the_status_and_system_files_are_not_counted() {
    let rig = team().await;
    let contracts = rig.workspaces.local_folder(
        rig.ws,
        "Contracts",
        &[("a.md", MIB), ("video.mp4", 80 * MIB)],
    );
    rig.service
        .copy_folder(rig.ws, contracts.id, true)
        .await
        .unwrap();
    let key = rig.workspaces.doc_keys(rig.ws)[0].0.clone();
    let pool = rig.service.pool().unwrap().clone();
    for p in [".DS_Store", "notes/._a.md", "Thumbs.db", "desktop.ini"] {
        store::put_problem(
            &pool,
            rig.ws,
            &files::document_path(&key, p),
            "TEAM_WS_DOCUMENT_TOO_LARGE",
            "",
        )
        .await
        .unwrap();
    }
    let team = rig.status().await.team_workspace.unwrap();
    assert_eq!(team.documents_folders.len(), 1);
    assert_eq!(team.documents_folders[0].key, key);
    assert_eq!(team.documents_folders[0].name, "Contracts");
    assert_eq!(team.folders_copied.len(), 1);
    assert_eq!(team.folders_copied[0].name, "Contracts");
    // Only the large video counts; the four system files do not.
    assert_eq!(team.folders_copied[0].left_here, 1);
}

// Scenario: Edge case — a copy older than 14 days (TW-SY-28).
#[tokio::test]
async fn a_copy_older_than_14_days_is_listed_but_not_said() {
    let rig = team().await;
    let contracts = rig
        .workspaces
        .local_folder(rig.ws, "Contracts", &[("a.md", MIB)]);
    rig.service
        .copy_folder(rig.ws, contracts.id, true)
        .await
        .unwrap();
    let pool = rig.service.pool().unwrap().clone();
    sqlx::query("UPDATE team_workspace_documents SET decided_at = '2000-01-01T00:00:00.000Z' WHERE workspace_id = ?1")
        .bind(rig.ws.to_string())
        .execute(&pool)
        .await
        .unwrap();
    let team = rig.status().await.team_workspace.unwrap();
    assert_eq!(team.documents_folders.len(), 1);
    assert!(team.folders_copied.is_empty());
}

// TW-SY-2 steps 1 and 2: a colleague gets the copied folder and its files.
#[tokio::test]
async fn happy_path_a_colleague_gets_the_copied_documents() {
    let asha = team().await;
    let (priya, pws) = opened_by_priya(&asha).await;
    let contracts = asha
        .workspaces
        .local_folder(asha.ws, "Contracts", &[("a.md", 10)]);
    asha.service
        .copy_folder(asha.ws, contracts.id, true)
        .await
        .unwrap();
    sync_share(&asha).await.unwrap();
    asha.approve(&asha.push.last()).await;
    sync_get(&priya, pws, false).await.unwrap();
    let keys = priya.workspaces.doc_keys(pws);
    assert_eq!(keys.len(), 1);
    assert_eq!(keys[0].1, "Contracts");
    assert_eq!(
        priya.workspaces.document(pws, &keys[0].0, "a.md"),
        Some(b"a.md".to_vec())
    );
}

// Scenario: Error — no network (TW-SY-12)
#[tokio::test]
async fn error_no_network() {
    let rig = team().await;
    lock(&rig.service.seams).fail_fetch = Some("TEAM_REMOTE_UNREACHABLE");
    rig.service.sync_cycle().await;
    rig.wait_idle().await;
    let status = rig.status().await;
    assert_eq!(
        status.team_workspace.unwrap().sync.state,
        TeamSyncState::WaitingForNetwork
    );
    assert_eq!(status.last_error, None, "no error line");
    // The next cycle tries again, and a fetch that works brings it back in step.
    lock(&rig.service.seams).fail_fetch = None;
    rig.service.sync_cycle().await;
    rig.wait_idle().await;
    assert_eq!(sync_state(&rig, rig.ws).await, TeamSyncState::InStep);
}

// Scenario: Error — the sign-in has expired (TW-SY-12)
#[tokio::test]
async fn error_the_sign_in_has_expired() {
    let rig = team().await;
    lock(&rig.service.seams).fail_fetch = Some("TEAM_SIGN_IN_NEEDED");
    rig.service.sync_cycle().await;
    rig.wait_idle().await;
    let status = rig.status().await;
    assert_eq!(
        status.team_workspace.unwrap().sync.state,
        TeamSyncState::SignInNeeded
    );
    assert_eq!(status.last_error, None);
    assert!(!rig.service.share_allowed(rig.ws).await);
}

// Scenario: Error — read-only access gets only (TW-SY-12)
#[tokio::test]
async fn error_read_only_access_gets_only() {
    let rig = team().await;
    let pool = rig.service.pool().unwrap().clone();
    crate::store::set_access(&pool, rig.ws, TeamAccess::ReadOnly)
        .await
        .unwrap();
    let before = rig.push.count();
    add_page(&rig, "Supplier rates", "Rates.");
    rig.service.sync_now(rig.ws).await.unwrap();
    rig.wait_idle().await;
    assert_eq!(rig.push.count(), before, "no share is proposed");
    assert_eq!(sync_state(&rig, rig.ws).await, TeamSyncState::ReadOnly);
    assert!(!rig.service.share_allowed(rig.ws).await);
}

// Scenario: Happy path — opening records the standing approval (TW-SY-23)
#[tokio::test]
async fn happy_path_opening_is_the_consent() {
    let asha = team().await;
    let (priya, pws) = opened_by_priya(&asha).await;
    let cards = priya.push.sync_cards.lock().unwrap().clone();
    assert_eq!(cards.len(), 1, "one consent recorded");
    assert_eq!(
        cards[0].card.question,
        "Keep Supplier review in step with your team in acme/supplier-team?"
    );
    assert_eq!(cards[0].card.verb, "Keep in step");
    // No card waits: the workspace syncs at once.
    assert_ne!(sync_state(&priya, pws).await, TeamSyncState::NeedsApproval);
    let approval = priya
        .service
        .synced_team(pws)
        .await
        .unwrap()
        .unwrap()
        .approval
        .expect("standing approval");
    // keep_in_step records nothing more once approved.
    priya.service.keep_in_step(pws).await.unwrap();
    assert_eq!(priya.push.sync_cards.lock().unwrap().len(), 1);
    add_page(&priya, "Notes", "x");
    {
        let guard = priya.service.workspace_lock(pws);
        let _held = guard.lock().await;
        priya.service.sync_share(pws).await.unwrap();
    }
    assert_eq!(
        priya.push.last().standing,
        Some(approval),
        "no further card"
    );
}

// Scenario: Happy path — an earlier team workspace adopts its consent (TW-SY-24)
#[tokio::test]
async fn happy_path_an_earlier_team_workspace_adopts_its_consent() {
    let asha = team().await;
    let (priya, pws) = opened_by_priya(&asha).await;
    priya.service.set_sync_approval(pws, None).await.unwrap();
    assert_eq!(sync_state(&priya, pws).await, TeamSyncState::NeedsApproval);
    priya.service.sync_start().await;
    assert_ne!(sync_state(&priya, pws).await, TeamSyncState::NeedsApproval);
    assert_eq!(priya.push.sync_cards.lock().unwrap().len(), 2);
}

// Scenario: Edge case — Turn on syncing records the consent (TW-SY-23 step 2)
#[tokio::test]
async fn edge_case_turn_on_syncing_records_the_consent() {
    let asha = team().await;
    let (priya, pws) = opened_by_priya(&asha).await;
    priya.service.set_sync_approval(pws, None).await.unwrap();
    priya.service.keep_in_step(pws).await.unwrap();
    assert_ne!(sync_state(&priya, pws).await, TeamSyncState::NeedsApproval);
}

// Scenario: Edge case — quitting shares what changed (TW-SY-13)
#[tokio::test]
async fn edge_case_quitting_shares_what_changed() {
    let rig = team().await;
    let before = rig.push.count();
    add_page(&rig, "Supplier rates", "Rates.");
    rig.service.on_sync_event(SyncEvent::Pages(rig.ws)).await;
    let started = std::time::Instant::now();
    rig.service.share_before_quit(Duration::from_secs(10)).await;
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "within 10 seconds"
    );
    assert_eq!(
        rig.push.count(),
        before + 1,
        "a share was sent before the program exits"
    );
}

// TW-SY-13: the quit share returns at its deadline even when a share cannot finish.
#[tokio::test]
async fn quit_share_returns_at_the_deadline() {
    let rig = team().await;
    rig.service.on_sync_event(SyncEvent::Pages(rig.ws)).await;
    let guard = rig.service.workspace_lock(rig.ws);
    let held = guard.lock().await;
    let started = std::time::Instant::now();
    rig.service
        .share_before_quit(Duration::from_millis(200))
        .await;
    let took = started.elapsed();
    drop(held);
    assert!(took < Duration::from_secs(2), "{took:?}");
}

// Error Table row: TEAM_WS_WORKFLOW_NOT_TAKEN (a colleague's workflow cannot be taken in).
#[tokio::test]
async fn error_row_a_workflow_is_not_taken() {
    let asha = team().await;
    let (priya, pws) = opened_by_priya(&asha).await;
    asha.workflows.save(asha.ws, "Clause check", "v1");
    sync_share(&asha).await.unwrap();
    asha.approve(&asha.push.last()).await;
    *priya.workflows.refuse_take.lock().unwrap() = Some("WFF_FORMAT_NEWER");
    sync_get(&priya, pws, false).await.unwrap();
    assert!(
        priya.workflows.of(pws, "Clause check").is_none(),
        "nothing changed here"
    );
    let problems = priya.service.status(pws).await.unwrap().problems;
    assert!(problems
        .iter()
        .any(|p| p.code == "TEAM_WS_WORKFLOW_NOT_TAKEN" && p.path.starts_with("workflows/")));
    // Tried again only when the file changes.
    *priya.workflows.refuse_take.lock().unwrap() = None;
    sync_get(&priya, pws, false).await.unwrap();
    assert!(priya.workflows.of(pws, "Clause check").is_none());
}

// Error Table row: PUSH_APPROVAL_MISSING (the standing approval is gone).
#[tokio::test]
async fn error_row_the_standing_approval_is_missing() {
    let rig = team().await;
    add_page(&rig, "Supplier rates", "Rates.");
    *rig.push.refuse.lock().unwrap() = Some(PushError::new("PUSH_APPROVAL_MISSING", "gone"));
    sync_share(&rig).await.unwrap();
    assert_eq!(sync_state(&rig, rig.ws).await, TeamSyncState::NeedsApproval);
    assert!(
        rig.service.is_dirty(rig.ws),
        "nothing sent; the change waits"
    );
    assert_eq!(rig.status().await.last_error, None);
}

// Error Table row: a changed item with no attributable earlier author → no row.
#[tokio::test]
async fn error_row_a_replaced_item_with_no_author_adds_no_row() {
    let rig = team().await;
    // A colleague's commit whose author name has no " (<login>)" suffix.
    let key = "0192b000-0000-7000-8000-000000000001";
    let path = files::workflow_path(key);
    let id = rig.workflows.save(rig.ws, "Clause check", "mine");
    let pool = rig.service.pool().unwrap().clone();
    sqlx::query(
        "INSERT INTO team_workspace_workflows (workspace_id, key, workflow_id) VALUES (?1, ?2, ?3)",
    )
    .bind(rig.ws.to_string())
    .bind(key)
    .bind(id.to_string())
    .execute(&pool)
    .await
    .unwrap();
    rig.host.commit(
        &[(
            path.as_str(),
            Some(workflow_yaml("Clause check", "theirs").as_bytes()),
        )],
        "Someone",
    );
    sync_get(&rig, rig.ws, false).await.unwrap();
    assert!(replaced_rows(&rig, rig.ws).await.is_empty());
}

// TW-SY-14: leaving deletes the sync rows.
#[tokio::test]
async fn leaving_deletes_the_sync_rows() {
    let rig = team().await;
    rig.workflows.save(rig.ws, "Clause check", "v1");
    sync_share(&rig).await.unwrap();
    rig.approve(&rig.push.last()).await;
    rig.service.leave_workspace(rig.ws).await.unwrap();
    let pool = rig.service.pool().unwrap().clone();
    for table in [
        "team_workspace_workflows",
        "team_workspace_documents",
        "team_sync_files",
    ] {
        let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM {table} WHERE workspace_id = ?1"
        )))
        .bind(rig.ws.to_string())
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(n, 0, "{table}");
    }
}

// Errors of the new methods on a workspace that is not a team workspace.
#[tokio::test]
async fn the_new_methods_refuse_a_workspace_that_is_not_a_team_workspace() {
    let rig = Rig::new().await;
    rig.on().await;
    for code in [
        rig.service.sync_now(rig.ws).await.unwrap_err().code,
        rig.service.pause_sync(rig.ws).await.unwrap_err().code,
        rig.service.resume_sync(rig.ws).await.unwrap_err().code,
        rig.service.keep_in_step(rig.ws).await.unwrap_err().code,
        rig.service
            .copy_folder(rig.ws, rig.link.id, true)
            .await
            .unwrap_err()
            .code,
    ] {
        assert_eq!(code, "TEAM_WS_NOT_TEAM");
    }
}

// Migration v4 → v5: a database at step 4 keeps every row after step 5 (Data Model).
#[tokio::test]
async fn migration_v4_to_v5_keeps_every_row() {
    let dir = TempDir::new();
    let open = || async {
        Datastore::open(DatastoreConfig::Sqlite {
            path: dir.path().join("journal.db"),
            backup_dir: dir.path().join("backups"),
        })
        .await
        .expect("datastore")
    };
    let all = TeamKnowledgeService::migrations();
    let store = open().await;
    let mut registry = MigrationRegistry::new();
    registry.register(MIGRATIONS).unwrap();
    registry
        .register(ordin_journal::ModuleMigrations {
            module: all.module,
            sqlite: &all.sqlite[..4],
            postgres: &[],
        })
        .unwrap();
    registry
        .apply(&store, ApplyMode::ApplyPending)
        .await
        .unwrap();
    let pool = store.sqlite().unwrap().clone();
    let ws = WorkspaceId::new().to_string();
    sqlx::query("INSERT INTO team_workspaces (workspace_id, state, workspace_key, turned_on_here, synced_description, results_kind, results_place_key, created_at) VALUES (?1, 'team', ?1, 1, NULL, 'team_folder', NULL, '2026-12-01T00:00:00.000Z')")
        .bind(&ws)
        .execute(&pool)
        .await
        .unwrap();
    for n in 0..3 {
        sqlx::query("INSERT INTO team_activity (id, workspace_id, mine, kind, by_login, by_confirmed, at, results) VALUES (?1, ?2, 1, 'run', NULL, 1, '2026-12-01T00:00:00.000Z', '[]')")
            .bind(ordin_types::TeamActivityId::new().to_string())
            .bind(&ws)
            .execute(&pool)
            .await
            .unwrap();
        let _ = n;
    }
    for name in ["a.md", "b.md"] {
        sqlx::query("INSERT INTO team_workspace_files (workspace_id, path, kind, blob, local_sha256, synced_at) VALUES (?1, ?2, 'result', ?3, NULL, '2026-12-01T00:00:00.000Z')")
            .bind(&ws)
            .bind(format!("results/{name}"))
            .bind("a".repeat(40))
            .execute(&pool)
            .await
            .unwrap();
    }
    drop(pool);
    drop(store);
    let store = open().await;
    let mut registry = MigrationRegistry::new();
    registry.register(MIGRATIONS).unwrap();
    registry
        .register(TeamKnowledgeService::migrations())
        .unwrap();
    registry
        .apply(&store, ApplyMode::ApplyPending)
        .await
        .unwrap();
    let pool = store.sqlite().unwrap().clone();
    let count = |table: &'static str| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(format!(
                "SELECT count(*) FROM {table}"
            )))
            .fetch_one(&pool)
            .await
            .unwrap()
        }
    };
    assert_eq!(count("team_workspaces").await, 1);
    assert_eq!(count("team_activity").await, 3);
    assert_eq!(count("team_workspace_files").await, 2);
    assert_eq!(count("team_sync_files").await, 0);
    // TW-SY-16 to TW-SY-19 amend step 5: its migration test also checks the new table exists.
    assert_eq!(count("team_workspace_dashboards").await, 0);
    let row = sqlx::query("SELECT sync_paused, sync_approval_id FROM team_workspaces")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(row.get::<i64, _>("sync_paused"), 0);
    assert_eq!(row.get::<Option<String>, _>("sync_approval_id"), None);
    let broken: Vec<sqlx::sqlite::SqliteRow> = sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert!(broken.is_empty());
}

// The new file names are recognised, and an older reader's walk ignores them (TW-SY Shared Context 1).
#[test]
fn the_new_paths_are_recognised() {
    let key = "0192b000-0000-7000-8000-000000000001";
    assert_eq!(
        files::classify(&files::workflow_path(key)),
        Some(files::PathKind::Workflow { key: key.into() })
    );
    assert_eq!(
        files::classify(&files::documents_folder_path(key)),
        Some(files::PathKind::DocumentsFolder { key: key.into() })
    );
    assert_eq!(
        files::classify(&files::document_path(key, "sub/a.md")),
        Some(files::PathKind::Document {
            key: key.into(),
            path: "sub/a.md".into()
        })
    );
    for change in [
        "page_changed",
        "workflow_changed",
        "workflow_removed",
        "document_changed",
        "document_removed",
    ] {
        assert!(files::TEAM_CHANGES.contains(&change));
    }
}

// The sync card carries no Git word (§E step 8's unit test, extended to TW-SY-5's card).
#[tokio::test]
async fn the_sync_card_has_no_git_word() {
    let rig = team().await;
    let b = rig.service.bound(rig.ws).await.unwrap();
    let card = crate::text::sync_card("Q3 supplier review", &b, None);
    let mut all = vec![
        card.question.clone(),
        card.verb.clone(),
        card.changes.clone(),
    ];
    for a in &card.affects {
        if let ordin_types::wire::approval::AffectedItem::Record { label } = a {
            all.push(label.clone());
        }
    }
    for text in all {
        let lower = text.to_lowercase();
        for w in crate::text::GIT_WORDS {
            assert!(!lower.contains(w), "{w} in {text}");
        }
    }
}

// TW-SY-5 step 6: a result for a SharePoint results place goes under the standing approval, no card.
#[tokio::test]
async fn a_result_is_published_under_the_standing_approval() {
    use super::team::{run_writing, sharepoint_folder, RESULTS_SP};
    let (rig, analyst, _) = shared().await;
    let link = rig.workspaces.link(
        rig.ws,
        ordin_types::domain::SourceLinkKind::SharepointLocation,
        RESULTS_SP,
        "Supplier results",
    );
    rig.workspaces
        .state
        .lock()
        .unwrap()
        .locations
        .insert(RESULTS_SP.to_owned(), sharepoint_folder());
    rig.service
        .set_results_place(
            rig.ws,
            TeamResultsChoice::Link {
                source_link_id: link.id,
            },
        )
        .await
        .unwrap();
    let standing = rig
        .service
        .synced_team(rig.ws)
        .await
        .unwrap()
        .unwrap()
        .approval
        .unwrap();
    run_writing(&rig, analyst, "Kestrel quote.md").await;
    assert!(
        rig.push.published.lock().unwrap().is_empty(),
        "no card per result"
    );
    let standing_published = rig.push.standing_published.lock().unwrap().clone();
    assert_eq!(standing_published.len(), 1);
    assert_eq!(standing_published[0].1, standing);
}

// SA-TEAM-SY-04 and TW-SY-1: a run's entry is a change; its results travel in the scheduled share.
#[tokio::test]
async fn a_run_is_a_change_shared_by_the_schedule() {
    use super::team::run_writing;
    let (rig, analyst, _) = shared().await;
    let before = rig.push.count();
    run_writing(&rig, analyst, "Kestrel quote.md").await;
    assert_eq!(rig.push.count(), before, "no share of its own");
    assert!(rig.service.is_dirty(rig.ws));
    sync_share(&rig).await.unwrap();
    let p = rig.push.last();
    assert!(p.standing.is_some());
    rig.approve(&p).await;
    assert!(rig.host.files().contains_key("results/Kestrel quote.md"));
}
