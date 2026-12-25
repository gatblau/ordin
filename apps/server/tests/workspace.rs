//! A team workspace end to end (TeamCarrier.md and TeamServer.md *Acceptance Criteria*): the real program
//! on `postgres:18.6`, and two desktops' Team Knowledge Services, each with the desktop's own way to a team
//! server and its own Server Connector, over HTTPS.
#![cfg(feature = "team-profile")]

#[path = "../../desktop/src/hosts_team_server.rs"]
#[allow(dead_code)]
mod hosts_team_server;
#[path = "../../../crates/ordin-remote-api/tests/support/mod.rs"]
mod remote;
mod support;
#[path = "support/team.rs"]
mod team;

use hosts_team_server::DesktopTeamServers;
use ordin_memory_service::{TeamMemory as _, TeamSearch};
use ordin_team_knowledge::test_support::{
    agreed, desktop_ready, entity, fact, idle, page, receive, sync, Rig,
};
use ordin_team_knowledge::{
    CarrierRef, SharedTeamMemory, TeamFolderChoice, TeamResultsChoice, TeamServers as _,
};
use ordin_types::{BackendId, KnowledgePageId, TeamId, WorkspaceId};
use team::{Member, Site};

/// A desktop whose Team Knowledge Service reaches the program through its own paired connector.
struct Desk {
    rig: Rig,
    backend: BackendId,
    program: remote::Desktop,
}

async fn desk(site: &Site, git: &Rig, login: &str, name: &str, role: &str) -> Desk {
    let member = Member::paired(&site.invite("Platform", role)).await;
    let backend = member.backend;
    let Member {
        desktop, events, ..
    } = member;
    let mut events = events;
    tokio::spawn(async move { while events.recv().await.is_some() {} });
    let servers = DesktopTeamServers::new(desktop.connector.clone());
    let rig = git.colleague_with(login, name, Some(servers)).await;
    desktop_ready(&rig);
    Desk {
        rig,
        backend,
        program: desktop,
    }
}

fn add_page(rig: &Rig, title: &str, body: &str) -> KnowledgePageId {
    let id = KnowledgePageId::new();
    let bytes = page(id, title, body, "");
    rig.pages.pages.lock().unwrap().insert(id, bytes);
    id
}

fn holds(rig: &Rig, id: KnowledgePageId, body: &str) -> bool {
    let pages = rig.pages.pages.lock().unwrap();
    pages
        .get(&id)
        .is_some_and(|b| String::from_utf8_lossy(b).contains(body))
}

async fn carried_by(rig: &Rig, ws: WorkspaceId) -> &'static str {
    match rig.service.carrier(ws).await.expect("a carrier") {
        CarrierRef::GitFolder { .. } => "git_folder",
        CarrierRef::TeamServer { .. } => "team_server",
    }
}

/// What `team_sync.workspaces` says of the one workspace: is it in use there?
async fn active(owner: &Desk, team: TeamId) -> bool {
    let servers = DesktopTeamServers::new(owner.program.connector.clone());
    let listed = servers.workspaces(owner.backend, team).await.unwrap();
    assert_eq!(listed.len(), 1, "one workspace is known there");
    !listed[0].moved
}

// Two desktops and the running program: a workspace is shared, opened, and followed through a move to a
// repository and back to the same server; a colleague's fact is recalled.
// spec: ordin-desktop/components/TeamCarrier#TC-WR-8
#[tokio::test(flavor = "multi_thread")]
async fn two_desktops_share_a_workspace_through_the_program() {
    let site = Site::started(&["Platform"]).await;
    let team = site.team_id("Platform").await;
    let git = Rig::new().await;
    let a = desk(&site, &git, "asha-patel", "Asha Patel", "owner").await;
    let b = desk(&site, &git, "priya-shah", "Priya Shah", "member").await;
    let ws = a.rig.ws;

    // Asha shares the workspace, with a page, a file that travels on its own and a fact.
    let place = TeamFolderChoice::TeamServer {
        backend: a.backend,
        team_id: team,
    };
    a.rig
        .service
        .share_workspace(ws, place, TeamResultsChoice::TeamFolder {}, vec![])
        .await
        .expect("share");
    idle(&a.rig, ws).await;
    agreed(&a.rig, ws).await;
    let first = add_page(&a.rig, "Checklist", "Tag the build first.");
    let large: Vec<u8> = (0..400_000u32).map(|i| (i % 251) as u8).collect();
    a.rig.workspaces.write_result(ws, "scan.bin", &large, None);
    let contoso = entity("Contoso");
    a.rig.memory.add_entity(contoso.clone());
    let shared = fact("Contoso delivers on Tuesdays", &contoso.id);
    let shared = a.rig.memory.add(shared);
    sync(&a.rig, ws).await.expect("share");

    // Priya opens it from the server and has it all.
    let opened = b
        .rig
        .service
        .open_from_server(b.backend, team, ws)
        .await
        .expect("open");
    let theirs = opened.workspace_id;
    idle(&b.rig, theirs).await;
    receive(&b.rig, theirs).await.expect("receive");
    assert!(holds(&b.rig, first, "Tag the build first."));
    assert_eq!(b.rig.workspaces.result(theirs, "scan.bin"), Some(large));

    // Priya's recall finds Asha's fact on the server, and says who shared it.
    let memory = SharedTeamMemory::new(&b.rig.service);
    match memory.search(theirs, "Contoso Tuesdays", 20).await {
        TeamSearch::Found(found) => {
            assert_eq!(found.iter().map(|f| f.id).collect::<Vec<_>>(), [shared.id]);
            assert!(found[0].shared_by.contains("Asha Patel"));
        }
        other => panic!("{other:?}"),
    }

    // The owner moves it to a repository; Priya follows.
    let repository = CarrierRef::GitFolder {
        repository: git.host.url(),
        folder: "platform/review".into(),
    };
    a.rig
        .service
        .move_workspace(ws, repository)
        .await
        .expect("move to a repository");
    assert!(!active(&a, team).await);
    receive(&b.rig, theirs).await.expect("follow");
    assert_eq!(carried_by(&b.rig, theirs).await, "git_folder");
    let second = add_page(&b.rig, "Second", "Written in the repository.");
    sync(&b.rig, theirs).await.expect("share there");
    receive(&a.rig, ws).await.expect("receive from there");
    assert!(holds(&a.rig, second, "Written in the repository."));

    // And back to the server it left; Priya follows again.
    let server = CarrierRef::TeamServer {
        backend: a.backend,
        team_id: team,
        server_name: String::new(),
    };
    a.rig
        .service
        .move_workspace(ws, server)
        .await
        .expect("move back");
    assert!(active(&a, team).await);
    receive(&b.rig, theirs).await.expect("follow back");
    assert_eq!(carried_by(&b.rig, theirs).await, "team_server");
    let third = add_page(&b.rig, "Third", "On the server again.");
    sync(&b.rig, theirs).await.expect("share on the server");
    receive(&a.rig, ws).await.expect("receive from the server");
    assert!(holds(&a.rig, third, "On the server again."));
    assert!(holds(&a.rig, second, "Written in the repository."));
}
