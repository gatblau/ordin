//! Gherkin "Feature: Team Knowledge Service — minutes shared one meeting at a time (TW-SY-31,
//! TW-SY-32)" and its Error Table. The rig's `TeamMinutes` is the program's, over the real Journal
//! (OrdinDesktop.md DSK-TW-SY-6).

use ordin_journal::{Journal, NewMinutes};
use ordin_types::wire::minutes::MinutesSource;
use ordin_types::{MinutesId, WorkspaceId};

use super::support::*;
use super::team::{opened_by_priya, shared};

async fn keep_here(j: &Journal, ws: WorkspaceId, title: &str, body: &str) -> MinutesId {
    j.keep_minutes(NewMinutes {
        workspace_id: ws,
        title: title.to_owned(),
        source: MinutesSource::TranscriptFile,
        source_name: "standup.vtt".to_owned(),
        body: body.to_owned(),
        recording: None,
        run_id: None,
    })
    .await
    .unwrap()
    .id
}

fn minutes_files(rig: &Rig) -> Vec<String> {
    rig.host
        .files()
        .keys()
        .filter(|k| k.starts_with("minutes/"))
        .cloned()
        .collect()
}

async fn share(rig: &Rig, ws: WorkspaceId) {
    {
        let guard = rig.service.workspace_lock(ws);
        let _held = guard.lock().await;
        rig.service.sync_share(ws).await.unwrap();
    }
    rig.approve(&rig.push.last()).await;
}

async fn get(rig: &Rig, ws: WorkspaceId) {
    let guard = rig.service.workspace_lock(ws);
    let _held = guard.lock().await;
    rig.service.sync_get(ws, false).await.unwrap();
}

async fn two() -> (Rig, Rig, WorkspaceId) {
    let (asha, _, _) = shared().await;
    let (priya, pws) = opened_by_priya(&asha).await;
    get(&priya, pws).await;
    priya
        .service
        .sync_decided(pws, ordin_types::ApprovalId::new(), true)
        .await;
    (asha, priya, pws)
}

// Scenario: Happy path — minutes stay here until shared
// spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-31
#[tokio::test]
async fn happy_path_minutes_stay_here_until_shared() {
    let (asha, priya, pws) = two().await;
    let m = keep_here(&asha.journal, asha.ws, "Weekly sync", "We agreed the plan.").await;
    let _private = keep_here(&asha.journal, asha.ws, "One to one", "Private.").await;
    assert!(asha
        .service
        .shared_minutes(asha.ws)
        .await
        .unwrap()
        .is_empty());

    asha.service
        .set_minutes_shared(asha.ws, m, true)
        .await
        .unwrap();
    assert_eq!(asha.service.shared_minutes(asha.ws).await.unwrap(), vec![m]);
    share(&asha, asha.ws).await;
    let files = minutes_files(&asha);
    assert_eq!(files.len(), 1);
    let bytes = asha.host.file(&files[0]).unwrap();
    let file = crate::files::parse_minutes(&bytes).unwrap();
    assert_eq!(file.title, "Weekly sync");
    assert_eq!(file.body, "We agreed the plan.");
    assert_eq!(file.changed_by, "asha-patel");

    // Scenario: Happy path — a colleague's shared minutes arrive (TW-SY-32)
    get(&priya, pws).await;
    let there = priya.journal.list_minutes(pws, None).await.unwrap().items;
    assert_eq!(there.len(), 1);
    let got = priya.journal.minutes(there[0].id).await.unwrap().unwrap();
    assert_eq!(got.title, "Weekly sync");
    assert_eq!(got.body, "We agreed the plan.");
    assert!(got.recording.is_none());
    assert_eq!(
        priya.service.shared_minutes(pws).await.unwrap(),
        vec![got.id]
    );
}

// Scenario: Edge case — the person stops sharing
// spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-31
#[tokio::test]
async fn edge_case_stopping_removes_the_file_and_keeps_the_minutes() {
    let (asha, priya, pws) = two().await;
    let m = keep_here(&asha.journal, asha.ws, "Weekly sync", "Plan agreed.").await;
    asha.service
        .set_minutes_shared(asha.ws, m, true)
        .await
        .unwrap();
    share(&asha, asha.ws).await;
    get(&priya, pws).await;
    assert_eq!(
        priya
            .journal
            .list_minutes(pws, None)
            .await
            .unwrap()
            .items
            .len(),
        1
    );

    asha.service
        .set_minutes_shared(asha.ws, m, false)
        .await
        .unwrap();
    share(&asha, asha.ws).await;
    assert!(minutes_files(&asha).is_empty());
    assert!(asha.journal.minutes(m).await.unwrap().is_some());

    // Unchanged on the colleague's computer → removed there too (TW-SY-32 item 3).
    get(&priya, pws).await;
    assert!(priya
        .journal
        .list_minutes(pws, None)
        .await
        .unwrap()
        .items
        .is_empty());
}

// TW-SY-32 item 2: an edit made by the colleague comes back.
// spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-32
#[tokio::test]
async fn happy_path_an_edit_travels_back() {
    let (asha, priya, pws) = two().await;
    let m = keep_here(&asha.journal, asha.ws, "Weekly sync", "Plan agreed.").await;
    asha.service
        .set_minutes_shared(asha.ws, m, true)
        .await
        .unwrap();
    share(&asha, asha.ws).await;
    get(&priya, pws).await;
    let id = priya.journal.list_minutes(pws, None).await.unwrap().items[0].id;
    let rev = priya.journal.minutes(id).await.unwrap().unwrap().revision;
    priya
        .journal
        .update_minutes_body(id, "Plan agreed; Priya owns the follow-up.".into(), rev)
        .await
        .unwrap();
    share(&priya, pws).await;
    get(&asha, asha.ws).await;
    assert_eq!(
        asha.journal.minutes(m).await.unwrap().unwrap().body,
        "Plan agreed; Priya owns the follow-up."
    );
}

// Scenario: Error case — minutes not in the workspace
// spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-31
#[tokio::test]
async fn error_case_minutes_not_in_the_workspace() {
    let (asha, _, _) = two().await;
    let err = asha
        .service
        .set_minutes_shared(asha.ws, MinutesId::new(), true)
        .await
        .unwrap_err();
    assert_eq!(err.code, "TEAM_WS_MINUTES_NOT_FOUND");
}

// TW-SY-31 item 2: not a team workspace.
#[tokio::test]
async fn error_case_not_a_team_workspace() {
    let rig = Rig::new().await;
    let err = rig.service.shared_minutes(rig.ws).await.unwrap_err();
    assert_eq!(err.code, "TEAM_WS_NOT_TEAM");
}
