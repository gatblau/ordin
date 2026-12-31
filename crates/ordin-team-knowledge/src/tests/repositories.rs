//! TW-SY-33 (amendment 2026-12-14, decision 120): a code repository linked to a team workspace as a
//! folder travels by its remote address, never its path or sign-in details.

use ordin_types::domain::places::SourceLinkKind;

use super::support::*;
use super::team::shared;
use crate::files::{self, TeamWorkspaceFile};

fn description(host: &Host) -> TeamWorkspaceFile {
    files::parse_description(&host.file(files::DESCRIPTION_FILE).expect("description"))
        .expect("readable")
}

/// A repository folder of this computer whose origin is `host/repository` on `branch`.
fn folder(
    rig: &Rig,
    host: &str,
    repository: &str,
    branch: &str,
) -> ordin_workspaces::TeamRepository {
    let link = rig.workspaces.link(
        rig.ws,
        SourceLinkKind::GitRepositoryFolder,
        "/Users/someone/code/portal",
        "portal",
    );
    let repo = ordin_workspaces::TeamRepository {
        source_link_id: link.id,
        place_id: link.place_id.expect("a folder has a place"),
        host_name: host.into(),
        repository: repository.into(),
        branch: branch.into(),
        display_name: "portal".into(),
    };
    rig.workspaces
        .state
        .lock()
        .unwrap()
        .repositories
        .entry(rig.ws)
        .or_default()
        .push(repo.clone());
    repo
}

async fn share(rig: &Rig) {
    let p = rig.share().await.expect("share");
    rig.approve(&p).await;
}

// Scenario: Happy path — a linked code repository reaches a colleague
#[tokio::test]
async fn happy_path_a_repository_folder_travels_by_its_address() {
    let (rig, _, _) = shared().await;
    folder(&rig, "github.com", "acme/portal", "main");
    share(&rig).await;
    let d = description(&rig.host);
    let p = d
        .places
        .iter()
        .find(|p| {
            p.kind == "git_remote" && p.location == "git:https://github.com/acme/portal#main:"
        })
        .expect("the repository travels by its address");
    assert_eq!(p.display_name, "portal");
    let text = String::from_utf8(rig.host.file(files::DESCRIPTION_FILE).unwrap()).unwrap();
    assert!(!text.contains("/Users/someone"), "no path travels: {text}");
    assert!(files::description_ok(&d));
}

// Scenario: Edge case — the same repository is written once
#[tokio::test]
async fn edge_case_a_repository_linked_twice_is_written_once() {
    let (rig, _, _) = shared().await;
    rig.workspaces.link(
        rig.ws,
        SourceLinkKind::GitRemote,
        "git:https://github.com/acme/portal#main:",
        "portal",
    );
    folder(&rig, "GitHub.com", "Acme/Portal", "develop");
    share(&rig).await;
    let d = description(&rig.host);
    let n = d
        .places
        .iter()
        .filter(|p| p.location.to_lowercase().contains("github.com/acme/portal"))
        .count();
    assert_eq!(n, 1);
}

// Scenario: Edge case — the team's own repository is not a place
#[tokio::test]
async fn edge_case_the_teams_own_repository_is_not_a_place() {
    let (rig, _, _) = shared().await;
    let own = files::parse_description(&rig.host.file(files::DESCRIPTION_FILE).unwrap()).unwrap();
    let before = own.places.len();
    let origin = rig.link.origin_location.clone();
    let (host, repository, _, _) = crate::service::parse_origin(&origin).expect("rig origin");
    folder(&rig, &host, &repository, "main");
    share(&rig).await;
    assert_eq!(description(&rig.host).places.len(), before);
}

// Scenario: Happy path — a colleague gets the repository as a link
#[tokio::test]
async fn happy_path_a_colleague_gets_the_repository_as_a_link() {
    let (rig, _, _) = shared().await;
    let mut d = description(&rig.host);
    d.places.push(files::TeamPlaceEntry {
        key: uuid::Uuid::now_v7().hyphenated().to_string(),
        kind: "git_remote".into(),
        location: "git:https://github.com/acme/portal#main:".into(),
        display_name: "portal".into(),
        changed_by: "priya-shah".into(),
        changed_at: ordin_types::time::Timestamp::now(),
    });
    rig.host.commit(
        &[(files::DESCRIPTION_FILE, Some(&files::render(&d)))],
        "Priya Shah (priya-shah)",
    );
    rig.get().await.unwrap();
    assert!(rig
        .workspaces
        .links_of(rig.ws)
        .iter()
        .any(|l| l.kind == SourceLinkKind::GitRemote
            && l.origin_location == "git:https://github.com/acme/portal#main:"));
}

// Scenario: Edge case — a colleague's removal never unlinks a folder here
#[tokio::test]
async fn edge_case_a_colleagues_removal_keeps_the_folder_here() {
    let (rig, _, _) = shared().await;
    let repo = folder(&rig, "github.com", "acme/portal", "main");
    share(&rig).await;
    let mut d = description(&rig.host);
    d.places.retain(|p| !p.location.contains("acme/portal"));
    rig.host.commit(
        &[(files::DESCRIPTION_FILE, Some(&files::render(&d)))],
        "Priya Shah (priya-shah)",
    );
    rig.get().await.unwrap();
    assert!(rig
        .workspaces
        .links_of(rig.ws)
        .iter()
        .any(|l| l.id == repo.source_link_id));
}
