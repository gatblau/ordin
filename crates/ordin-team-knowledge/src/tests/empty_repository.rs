//! TeamKnowledgeService.md amendment 2026-12-11: a team workspace starts in a repository that holds
//! none (TW-ER-1 to TW-ER-6), against a local bare repository with no refs (no network).

use std::sync::Arc;
use std::time::Duration;

use git2::{Oid, Repository};
use ordin_projects::RepoPermission;

use super::support::*;
use super::team::shared;
use crate::files;
use crate::model::TeamBusy;

/// The host's repository emptied: a bare repository with no branch at all.
fn emptied(rig: &Rig) {
    let path = rig.host.base.join(format!("{REPO}.git"));
    std::fs::remove_dir_all(&path).expect("remove");
    std::fs::create_dir_all(&path).expect("dir");
    Repository::init_bare(&path).expect("bare");
}

fn read_only(rig: &Rig) {
    *rig.repos.permission.lock().unwrap() = Ok(RepoPermission::Read);
}

async fn idle(rig: &Rig, ws: ordin_types::WorkspaceId) {
    for _ in 0..400 {
        if rig.service.busy(ws).is_none() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the long command did not end");
}

// Scenario: An empty repository offers to start a team workspace (TW-ER-2)
// spec: ordin-desktop/components/TeamKnowledgeService#TW-ER-1
// spec: ordin-desktop/components/TeamKnowledgeService#TW-ER-2
#[tokio::test]
async fn an_empty_repository_offers_to_start_a_team_workspace() {
    let rig = Rig::new().await;
    emptied(&rig);
    let e = rig
        .service
        .workspace_open_preview(rig.host.url(), "main".into(), String::new())
        .await
        .unwrap_err();
    assert_eq!(e.code, "TEAM_WS_NOT_A_TEAM_WORKSPACE");
    assert_eq!(e.can_start, Some(true));
}

// Scenario: A read-only person cannot start one (TW-ER-2)
// spec: ordin-desktop/components/TeamKnowledgeService#TW-ER-2
#[tokio::test]
async fn a_read_only_person_cannot_start_one() {
    let rig = Rig::new().await;
    emptied(&rig);
    read_only(&rig);
    let e = rig
        .service
        .workspace_open_preview(rig.host.url(), "main".into(), String::new())
        .await
        .unwrap_err();
    assert_eq!(e.code, "TEAM_WS_NOT_A_TEAM_WORKSPACE");
    assert_eq!(e.can_start, Some(false));
    let e = rig
        .service
        .start_workspace(
            rig.host.url(),
            "main".into(),
            String::new(),
            "Team space".into(),
        )
        .await
        .unwrap_err();
    assert_eq!(e.code, "TEAM_READ_ONLY");
}

// TW-ER-1: a named branch missing from a remote that has other branches stays unsuitable.
// spec: ordin-desktop/components/TeamKnowledgeService#TW-ER-1
#[tokio::test]
async fn a_missing_branch_beside_others_is_not_suitable() {
    let rig = Rig::new().await;
    let e = rig
        .service
        .workspace_open_preview(rig.host.url(), "nope".into(), String::new())
        .await
        .unwrap_err();
    assert_eq!(e.code, "TEAM_LINK_NOT_SUITABLE");
}

// TW-ER-2: a repository holding only other files (a README) also offers to start one.
// spec: ordin-desktop/components/TeamKnowledgeService#TW-ER-2
#[tokio::test]
async fn a_readme_only_repository_offers_to_start_one() {
    let rig = Rig::new().await;
    let e = rig
        .service
        .workspace_open_preview(rig.host.url(), "main".into(), String::new())
        .await
        .unwrap_err();
    assert_eq!(e.code, "TEAM_WS_NOT_A_TEAM_WORKSPACE");
    assert_eq!(e.can_start, Some(true));
}

// Scenario: Starting a team workspace in an empty repository (TW-ER-3, TW-ER-4, TW-ER-6)
// spec: ordin-desktop/components/TeamKnowledgeService#TW-BG-1
// spec: ordin-desktop/components/TeamKnowledgeService#TW-BG-2
// spec: ordin-desktop/components/TeamKnowledgeService#TW-ER-3
// spec: ordin-desktop/components/TeamKnowledgeService#TW-ER-4
// spec: ordin-desktop/components/TeamKnowledgeService#TW-ER-6
#[tokio::test]
async fn starting_a_team_workspace_in_an_empty_repository() {
    let rig = Rig::new().await;
    emptied(&rig);
    let opened = rig
        .service
        .start_workspace(
            rig.host.url(),
            "main".into(),
            String::new(),
            "Team space".into(),
        )
        .await
        .expect("started");
    let ws = opened.workspace_id;
    // TW-BG-1: the reply comes before Team Knowledge is on.
    assert_eq!(opened.status.busy, Some(TeamBusy::Opening));
    assert!(opened.status.binding.is_none(), "no binding at reply time");
    idle(&rig, ws).await;
    assert_eq!(rig.workspaces.name_of(ws), "Team space");
    let proposal = rig.push.last();
    assert_eq!(proposal.workspace_id, ws);
    assert_eq!(
        proposal.review_branch, None,
        "no review check before the first share"
    );
    let clone = Repository::open_bare(&proposal.clone_path).expect("clone");
    let commit = clone
        .find_commit(Oid::from_str(&proposal.commit).expect("oid"))
        .expect("commit");
    assert_eq!(commit.parent_count(), 0, "the first commit has no parent");
    assert!(
        crate::git::blob_at(&clone, commit.id(), "", files::DESCRIPTION_FILE).is_some(),
        "the commit holds ordin-team-workspace.json"
    );
    // The person approves: the repository's default branch now holds that commit.
    push_to_host(&proposal.clone_path, &proposal.commit, &rig.host, "main");
    assert_eq!(rig.host.tip().to_string(), proposal.commit);
    assert!(rig
        .journal_kinds()
        .await
        .contains(&"team_knowledge_workspace_started".to_owned()));
}

// TW-ER-3 step 3: a folder that already holds a team workspace is taken.
// spec: ordin-desktop/components/TeamKnowledgeService#TW-ER-5
#[tokio::test]
async fn a_folder_holding_a_team_workspace_is_taken() {
    let (rig, _, _) = shared().await;
    let other = rig.colleague("sam-okafor", "Sam").await;
    let e = other
        .service
        .start_workspace(rig.host.url(), "main".into(), FOLDER.into(), "Mine".into())
        .await
        .unwrap_err();
    assert_eq!(e.code, "TEAM_WS_FOLDER_TAKEN");
}

// TW-ER-3 step 2: a name of 1–80 characters after trimming.
#[tokio::test]
async fn a_blank_name_is_refused() {
    let rig = Rig::new().await;
    emptied(&rig);
    let e = rig
        .service
        .start_workspace(rig.host.url(), "main".into(), String::new(), "   ".into())
        .await
        .unwrap_err();
    assert_eq!(e.code, "TEAM_WS_NAME_IN_USE");
}

fn hold(rig: &Rig) -> Arc<tokio::sync::Notify> {
    let hold = Arc::new(tokio::sync::Notify::new());
    crate::service::lock(&rig.service.seams).hold_start = Some(hold.clone());
    hold
}

fn workspace_count(rig: &Rig) -> usize {
    rig.workspaces.state.lock().unwrap().workspaces.len()
}

// Scenario: TW-BG starting a team workspace answers before the slow work
// spec: ordin-desktop/components/TeamKnowledgeService#TW-BG-1
#[tokio::test]
async fn a_start_answers_before_team_knowledge_is_on() {
    let rig = Rig::new().await;
    emptied(&rig);
    let hold = hold(&rig);
    let opened = rig
        .service
        .start_workspace(
            rig.host.url(),
            "main".into(),
            String::new(),
            "Team space".into(),
        )
        .await
        .expect("started");
    let ws = opened.workspace_id;
    assert_eq!(opened.status.busy, Some(TeamBusy::Opening));
    assert!(opened.status.binding.is_none());
    assert!(
        !rig.journal_kinds()
            .await
            .contains(&"team_knowledge_turned_on".to_owned()),
        "the reply comes before team.turned_on"
    );
    hold.notify_one();
    idle(&rig, ws).await;
    let status = rig.service.status(ws).await.unwrap();
    assert!(status.binding.is_some());
    assert_eq!(status.last_error, None);
    assert_eq!(rig.push.last().workspace_id, ws, "the share is proposed");
}

// Scenario: TW-BG a second press while starting finds the same workspace
// spec: ordin-desktop/components/TeamKnowledgeService#TW-BG-4
#[tokio::test]
async fn a_second_press_while_starting_finds_the_same_workspace() {
    let rig = Rig::new().await;
    emptied(&rig);
    let hold = hold(&rig);
    let before = workspace_count(&rig);
    let first = rig
        .service
        .start_workspace(
            rig.host.url(),
            "main".into(),
            String::new(),
            "Team space".into(),
        )
        .await
        .expect("started");
    let again = rig
        .service
        .start_workspace(
            rig.host.url(),
            "main".into(),
            String::new(),
            "Another name".into(),
        )
        .await
        .expect("the same workspace");
    assert_eq!(again.workspace_id, first.workspace_id);
    assert_eq!(workspace_count(&rig), before + 1, "no second workspace");
    hold.notify_one();
    idle(&rig, first.workspace_id).await;
}

// Scenario: TW-BG a failure after the reply keeps the workspace
// spec: ordin-desktop/components/TeamKnowledgeService#TW-BG-3
#[tokio::test]
async fn a_failure_after_the_reply_keeps_the_workspace() {
    let rig = Rig::new().await;
    emptied(&rig);
    let hold = hold(&rig);
    let opened = rig
        .service
        .start_workspace(
            rig.host.url(),
            "main".into(),
            String::new(),
            "Team space".into(),
        )
        .await
        .expect("started");
    let ws = opened.workspace_id;
    // The host stops answering after the reply.
    crate::service::lock(&rig.service.seams).remote_base = Some("http://127.0.0.1:9".into());
    hold.notify_one();
    idle(&rig, ws).await;
    assert_eq!(
        rig.workspaces.name_of(ws),
        "Team space",
        "the workspace is kept"
    );
    let status = rig.service.status(ws).await.unwrap();
    assert!(status.binding.is_none(), "no Team Knowledge");
    assert_eq!(status.busy, None);
    assert_eq!(status.last_error, Some("TEAM_REMOTE_UNREACHABLE"));
    assert!(rig
        .journal_kinds()
        .await
        .contains(&"team_knowledge_workspace_start_failed".to_owned()));
}
