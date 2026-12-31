//! Gherkin "Feature: Team Carrier" and its Error Table, against a real Team Server on PostgreSQL 18
//! and a real Git folder (TeamCarrier.md). Every member joined through a real invitation and pairing;
//! only the Server Connector's transport is replaced, by calls in process.

#[path = "../../../ordin-remote-api/tests/support/mod.rs"]
mod remote;

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ordin_push::PushNotice;
use ordin_service_api::CallOrigin;
use ordin_team_server::{TeamServer, TeamServerConfig, TeamServerError};
use ordin_types::domain::register::{
    TeamChangeSet, TeamFunction, TeamPullPage, TeamRevision, TeamRole,
};
use ordin_types::domain::TeamAccess;
use ordin_types::num::Sha256Hex;
use ordin_types::{
    ApprovalId, BackendId, DesktopPairingId, KnowledgePageId, ServerConnectionId, TeamId,
    WorkspaceId,
};
use tokio::sync::broadcast;

use super::support::*;
use crate::carrier::{CarrierRef, TeamRoleOrGitAccess, WakeReason};
use crate::files;
use crate::model::*;
use crate::ports::*;
use crate::service::lock;

const SERVER: &str = "Platform team server";

// ---------------------------------------------------------------- the team server and its members

struct TeamHost {
    server: Arc<TeamServer>,
    remote: remote::Server,
    backend: BackendId,
    team: TeamId,
    feed: broadcast::Sender<TeamFeed>,
    _dir: TempDir,
}

impl TeamHost {
    async fn start(memory: bool) -> Arc<TeamHost> {
        let dir = TempDir::new();
        let remote = remote::Server::start_built(
            remote::Server::build_full(None, 200, 50, vec![TeamServer::migrations()]).await,
        )
        .await;
        let server = TeamServer::open(
            remote.store.postgres().cloned(),
            TeamServerConfig {
                retention_days: 400,
                file_store: dir.path().join("team-files"),
                max_file_bytes: 64 * 1024 * 1024,
            },
            remote.api.clone(),
            true,
            memory,
        )
        .await
        .expect("open the team server");
        let team = server.create_team("Platform").await.expect("team");
        Arc::new(TeamHost {
            backend: remote.backend(),
            server,
            remote,
            team,
            feed: broadcast::channel(64).0,
            _dir: dir,
        })
    }

    async fn join(self: &Arc<Self>, role: TeamRole) -> Arc<Member> {
        let line = self
            .server
            .invite(self.team, &CallOrigin::LocalScreens, role)
            .await
            .expect("invite")
            .pairing_line
            .expect("a line");
        let code = line.rsplit(':').next().expect("code").to_owned();
        let (status, body) = self.remote.pair_raw(&code, "Laptop").await;
        assert_eq!(status, 200, "{body}");
        Arc::new(Member {
            host: self.clone(),
            pairing: DesktopPairingId::parse(
                body["result"]["desktop_pairing_id"].as_str().expect("id"),
            )
            .expect("id"),
            connection: ServerConnectionId::new(),
            up: AtomicBool::new(true),
            uploads: AtomicUsize::new(0),
            published: Mutex::default(),
        })
    }

    async fn carried(&self, by: &Member, key: WorkspaceId) -> Vec<(String, serde_json::Value)> {
        let mut out = Vec::new();
        let page = self
            .server
            .pull(self.team, &by.origin(), TeamRevision(0), None, None)
            .await
            .expect("pull");
        for i in page.items {
            if i.workspace_id == Some(key) {
                if let Some(c) = i.content {
                    out.push((c["path"].as_str().unwrap_or_default().to_owned(), c));
                }
            }
        }
        out
    }
}

/// One desktop's connection: `TeamServers` over the Team Server, with this member's pairing.
struct Member {
    host: Arc<TeamHost>,
    pairing: DesktopPairingId,
    connection: ServerConnectionId,
    up: AtomicBool,
    uploads: AtomicUsize,
    published: Mutex<Vec<TeamChangeSet>>,
}

fn refused(e: TeamServerError) -> TeamServerCallError {
    TeamServerCallError {
        code: e.code.to_owned(),
        retryable: e.retryable,
    }
}

impl Member {
    fn origin(&self) -> CallOrigin {
        CallOrigin::PairedDesktop {
            desktop_pairing_id: self.pairing,
            computer_name: "Laptop".into(),
        }
    }

    fn reach(&self) -> Result<(), TeamServerCallError> {
        if self.up.load(Ordering::SeqCst) {
            Ok(())
        } else {
            Err(TeamServerCallError {
                code: "SCN_UNREACHABLE".into(),
                retryable: true,
            })
        }
    }
}

#[async_trait::async_trait]
impl TeamServers for Member {
    async fn team_servers(&self) -> Vec<TeamServerHere> {
        if self.reach().is_err() {
            return Vec::new();
        }
        let mut functions = Vec::new();
        for f in [TeamFunction::Workspace, TeamFunction::Memory] {
            if self.host.server.function_built(f) {
                functions.push(f);
            }
        }
        vec![TeamServerHere {
            connection: self.connection,
            backend: self.host.backend,
            name: SERVER.into(),
            teams: self
                .host
                .server
                .mine(self.pairing)
                .await
                .expect("mine")
                .into_iter()
                .map(|t| TeamServerTeam {
                    team_id: t.team_id,
                    team_name: t.name,
                    role: t.role,
                })
                .collect(),
            functions,
        }]
    }
    async fn publish(
        &self,
        _backend: BackendId,
        team: TeamId,
        cs: TeamChangeSet,
    ) -> Result<TeamRevision, TeamServerCallError> {
        self.reach()?;
        let (revision, _) = self
            .host
            .server
            .apply_change_set(team, &self.origin(), cs.clone())
            .await
            .map_err(refused)?;
        lock(&self.published).push(cs);
        let _ = self.host.feed.send(TeamFeed {
            backend: self.host.backend,
            team_id: team,
            revision,
        });
        Ok(revision)
    }
    async fn pull(
        &self,
        _backend: BackendId,
        team: TeamId,
        since: TeamRevision,
        cursor: Option<String>,
    ) -> Result<TeamPullPage, TeamServerCallError> {
        self.reach()?;
        self.host
            .server
            .pull(team, &self.origin(), since, None, cursor.as_deref())
            .await
            .map_err(refused)
    }
    async fn upload(
        &self,
        _backend: BackendId,
        team: TeamId,
        sha256: &Sha256Hex,
        path: &Path,
    ) -> Result<(), TeamServerCallError> {
        self.reach()?;
        self.uploads.fetch_add(1, Ordering::SeqCst);
        let bytes = std::fs::read(path).expect("the file to send");
        self.host
            .server
            .put_file(team, &self.origin(), sha256, &bytes)
            .await
            .map_err(refused)
    }
    async fn download(
        &self,
        _backend: BackendId,
        team: TeamId,
        sha256: &Sha256Hex,
        to: &Path,
    ) -> Result<(), TeamServerCallError> {
        self.reach()?;
        let bytes = self
            .host
            .server
            .get_file(team, &self.origin(), sha256)
            .await
            .map_err(refused)?;
        std::fs::write(to, bytes).expect("write the file");
        Ok(())
    }
    async fn workspaces(
        &self,
        _backend: BackendId,
        team: TeamId,
    ) -> Result<Vec<TeamServerWorkspace>, TeamServerCallError> {
        self.reach()?;
        Ok(self
            .host
            .server
            .workspaces(team, &self.origin())
            .await
            .map_err(refused)?
            .into_iter()
            .map(|w| TeamServerWorkspace {
                workspace_id: w.workspace_id,
                name: w.name,
                moved: w.carrier_state == "moved",
                moved_to: w.moved_to,
            })
            .collect())
    }
    async fn mark_moved(
        &self,
        _backend: BackendId,
        team: TeamId,
        workspace: WorkspaceId,
        to: Option<String>,
    ) -> Result<(), TeamServerCallError> {
        self.reach()?;
        self.host
            .server
            .mark_moved(team, &self.origin(), workspace, to.as_deref())
            .await
            .map_err(refused)
    }
    async fn search_memory(
        &self,
        _backend: BackendId,
        team: TeamId,
        workspace: WorkspaceId,
        query: &str,
        limit: u32,
    ) -> Result<Vec<serde_json::Value>, TeamServerCallError> {
        self.reach()?;
        let found = self
            .host
            .server
            .memory_search(team, &self.origin(), workspace, query, limit)
            .await
            .map_err(refused)?;
        Ok(found.into_iter().map(|f| f.fact).collect())
    }
    fn feed(&self) -> broadcast::Receiver<TeamFeed> {
        self.host.feed.subscribe()
    }
}

// ---------------------------------------------------------------- desktops

#[derive(Debug, Clone, Copy, PartialEq)]
enum Carried {
    GitFolder,
    TeamServer,
}

/// Asha's desktop, paired as `role`, over a Git host of its own.
async fn asha(host: &Arc<TeamHost>, role: TeamRole) -> (Rig, Arc<Member>) {
    let seed = Rig::new().await;
    let member = host.join(role).await;
    let rig = seed
        .colleague_with("asha-patel", "Asha Patel", Some(member.clone()))
        .await;
    desktop_ready(&rig);
    // The seed holds the Git host's folder; it lives as long as the desktop.
    std::mem::forget(seed);
    (rig, member)
}

async fn priya(of: &Rig, host: &Arc<TeamHost>, role: TeamRole) -> (Rig, Arc<Member>) {
    let member = host.join(role).await;
    let rig = of
        .colleague_with("priya-shah", "Priya Shah", Some(member.clone()))
        .await;
    desktop_ready(&rig);
    (rig, member)
}

fn choice(host: &TeamHost) -> TeamFolderChoice {
    TeamFolderChoice::TeamServer {
        backend: host.backend,
        team_id: host.team,
    }
}

/// Shares the rig's workspace through `by` and approves its one card.
async fn share_first(rig: &Rig, host: &TeamHost, by: Carried) {
    let place = match by {
        Carried::GitFolder => rig.choice(),
        Carried::TeamServer => choice(host),
    };
    rig.service
        .share_workspace(rig.ws, place, TeamResultsChoice::TeamFolder {}, vec![])
        .await
        .expect("share");
    idle(rig, rig.ws).await;
    match by {
        Carried::GitFolder => {
            let p = rig.push.last();
            rig.approve(&p).await;
        }
        Carried::TeamServer => {
            assert_eq!(rig.push.count(), 0, "no Git share is proposed");
            agreed(rig, rig.ws).await;
        }
    }
    let status = rig.status().await;
    assert_eq!(status.last_error, None);
    assert_eq!(
        status.team_workspace.expect("team").state,
        TeamWorkspaceState::Team
    );
}

async fn open(rig: &Rig, host: &TeamHost, of: &Rig, by: Carried) -> WorkspaceId {
    let opened = match by {
        Carried::GitFolder => {
            rig.service
                .open_workspace(
                    of.host.url(),
                    "main".into(),
                    FOLDER.into(),
                    "Shared review".into(),
                )
                .await
        }
        Carried::TeamServer => {
            rig.service
                .open_from_server(host.backend, host.team, of.ws)
                .await
        }
    }
    .expect("open");
    idle(rig, opened.workspace_id).await;
    let status = rig.service.status(opened.workspace_id).await.unwrap();
    assert_eq!(status.last_error, None);
    opened.workspace_id
}

fn add_page(rig: &Rig, title: &str, body: &str) -> KnowledgePageId {
    let id = KnowledgePageId::new();
    lock(&rig.pages.pages).insert(id, page(id, title, body, ""));
    id
}

fn holds_page(rig: &Rig, id: KnowledgePageId, body: &str) -> bool {
    lock(&rig.pages.pages)
        .get(&id)
        .is_some_and(|b| String::from_utf8_lossy(b).contains(body))
}

fn add_fact(rig: &Rig, statement: &str) -> ordin_memory_service::TeamFact {
    let e = entity("Contoso");
    rig.memory.add_entity(e.clone());
    rig.memory.add(fact(statement, &e.id))
}

async fn carrier_of(rig: &Rig, ws: WorkspaceId) -> CarrierRef {
    rig.service.carrier(ws).await.expect("a carrier")
}

// ---------------------------------------------------------------- the one suite, both carriers

async fn suite(by: Carried) {
    let host = TeamHost::start(true).await;
    let (a, a_link) = asha(&host, TeamRole::Owner).await;
    let agent = a.agents.put(
        a.ws,
        "Supplier analyst",
        "urn:ordin:acme:workspaces:supplier-analyst",
    );
    let _ = agent;
    share_first(&a, &host, by).await;
    // The same consent card, naming the place.
    let question = match by {
        Carried::GitFolder => a.push.last().card.question,
        Carried::TeamServer => lock(&a.push.sync_cards)[0].card.question.clone(),
    };
    let place = match by {
        Carried::GitFolder => "acme/supplier-team",
        Carried::TeamServer => SERVER,
    };
    assert_eq!(
        question,
        format!("Keep Q3 supplier review in step with your team in {place}?")
    );

    // A shares a page, a result (one of them large and not text) and a fact.
    let page_id = add_page(&a, "Release checklist", "Tag the build first.");
    let fact = add_fact(&a, "Contoso delivers on Tuesdays");
    a.workspaces
        .write_result(a.ws, "summary.md", b"# Summary\n", None);
    let large: Vec<u8> = (0..400_000u32).map(|i| (i % 251) as u8).collect();
    a.workspaces.write_result(a.ws, "scan.bin", &large, None);
    sync(&a, a.ws).await.expect("share");
    let status = a.status().await;
    assert_eq!(status.last_error, None);

    // B opens the workspace and has all four.
    let (b, b_link) = priya(&a, &host, TeamRole::Member).await;
    lock(&b.agents.library).insert("urn:ordin:acme:workspaces:supplier-analyst".into());
    let ws = open(&b, &host, &a, by).await;
    receive(&b, ws).await.expect("receive");
    assert!(holds_page(&b, page_id, "Tag the build first."));
    assert!(b
        .memory
        .facts()
        .iter()
        .any(|f| f.id == fact.id && f.statement == "Contoso delivers on Tuesdays"));
    assert!(b
        .agents
        .in_workspace(ws, "urn:ordin:acme:workspaces:supplier-analyst")
        .is_some());
    assert_eq!(
        b.workspaces.result(ws, "summary.md").as_deref(),
        Some(&b"# Summary\n"[..])
    );
    assert_eq!(b.workspaces.result(ws, "scan.bin"), Some(large));
    // A is named as the author.
    assert!(holds_page(&b, page_id, "Asha Patel"));
    assert!(b
        .memory
        .facts()
        .iter()
        .any(|f| f.id == fact.id && f.shared_by.contains("Asha Patel")));

    if by == Carried::TeamServer {
        // The Catalogue Service reads the agents from the mirror (TW-SY-15): it holds them under
        // the name another local clone fetches.
        let binding = b.service.bound(ws).await.unwrap();
        let mirror = b
            .service
            .mirror_of(&binding.host, &binding.repository)
            .await
            .expect("a mirror");
        let repo = git2::Repository::open_bare(&mirror).unwrap();
        let tree = repo
            .find_reference("refs/heads/main")
            .and_then(|r| r.peel_to_tree())
            .unwrap();
        assert!(tree.get_path(Path::new("agents/ordin")).is_ok());
        assert_eq!(
            b.service
                .mirror_of("github.com", "acme/supplier-team")
                .await,
            None
        );
    }

    // B changes the page; A has the change, and nothing A holds is taken for new.
    lock(&b.pages.pages).insert(
        page_id,
        page(page_id, "Release checklist", "Tag it, then build.", ""),
    );
    sync(&b, ws).await.expect("share back");
    receive(&a, a.ws).await.expect("receive back");
    assert!(holds_page(&a, page_id, "Tag it, then build."));

    // A removes the page; it goes from B.
    lock(&a.pages.pages).remove(&page_id);
    sync(&a, a.ws).await.expect("share the removal");
    receive(&b, ws).await.expect("receive the removal");
    assert!(!lock(&b.pages.pages).contains_key(&page_id));

    // The same status on both desktops, and nothing left to share.
    for (rig, ws) in [(&a, a.ws), (&b, ws)] {
        let status = rig.service.status(ws).await.unwrap();
        let team = status.team_workspace.expect("team");
        assert_eq!(team.state, TeamWorkspaceState::Team);
        assert_eq!(team.sync.state, TeamSyncState::InStep);
        assert_eq!(
            carrier_of(rig, ws).await.label(),
            match by {
                Carried::GitFolder => "git_folder",
                Carried::TeamServer => "team_server",
            }
        );
    }
    if by == Carried::TeamServer {
        // Facts go to the memory function, all else to the workspace function; the file was sent once.
        let sent = lock(&a_link.published).clone();
        assert!(sent.iter().any(|c| c.function == TeamFunction::Memory
            && c.changes.iter().any(|i| i.item_kind == "memory_fact")));
        assert!(sent
            .iter()
            .filter(|c| c.function == TeamFunction::Workspace)
            .all(|c| c.changes.iter().all(|i| i.item_kind != "memory_fact")));
        assert!(sent
            .iter()
            .all(|c| c.author == "Asha Patel (asha-patel)" && c.workspace_id == Some(a.ws)));
        assert_eq!(a_link.uploads.load(Ordering::SeqCst), 1);
        assert_eq!(b_link.uploads.load(Ordering::SeqCst), 0);
        assert_eq!(a.push.count() + b.push.count(), 0, "nothing went to Git");
    }
}

// Scenario Outline: One suite, both carriers — git_folder
#[tokio::test]
async fn one_suite_both_carriers_git_folder() {
    suite(Carried::GitFolder).await;
}

// Scenario Outline: One suite, both carriers — team_server
#[tokio::test]
async fn one_suite_both_carriers_team_server() {
    suite(Carried::TeamServer).await;
}

// Scenario: Side by side on one desktop
#[tokio::test]
async fn side_by_side_on_one_desktop() {
    let host = TeamHost::start(true).await;
    let (a, link) = asha(&host, TeamRole::Owner).await;
    share_first(&a, &host, Carried::GitFolder).await;
    let w1 = a.ws;
    let w2 = a.workspaces.workspace("Platform work");
    a.service
        .share_workspace(w2, choice(&host), TeamResultsChoice::TeamFolder {}, vec![])
        .await
        .expect("share W2");
    idle(&a, w2).await;
    let approval = a
        .service
        .status(w2)
        .await
        .unwrap()
        .last_share
        .expect("waits")
        .approval_id;
    a.service
        .on_notice(PushNotice::TeamSyncDecided {
            workspace_id: w2,
            approval_id: approval,
            approved: true,
        })
        .await;
    let id = add_page(&a, "Checklist", "Shared from both.");
    sync(&a, w1).await.expect("W1");
    sync(&a, w2).await.expect("W2");
    let in_git = a.host.files();
    assert!(
        in_git.keys().any(|p| p.contains(&id.to_string())),
        "{in_git:?}"
    );
    let on_server = host.carried(&link, w2).await;
    assert!(on_server.iter().any(|(p, _)| p.contains(&id.to_string())));
    assert!(host.carried(&link, w1).await.is_empty());
    assert_eq!(carrier_of(&a, w1).await.label(), "git_folder");
    assert!(matches!(
        carrier_of(&a, w2).await,
        CarrierRef::TeamServer { server_name, .. } if server_name == SERVER
    ));
    // The workspace's details name each carrier.
    let line = |s: TeamKnowledgeStatus| s.header_line.expect("a line");
    assert!(line(a.service.status(w1).await.unwrap()).contains("acme/supplier-team"));
    assert_eq!(line(a.service.status(w2).await.unwrap()), SERVER);
}

// Scenario: Move from Git to a team server and back
#[tokio::test]
async fn move_from_git_to_a_team_server_and_back() {
    let host = TeamHost::start(true).await;
    let (a, a_link) = asha(&host, TeamRole::Owner).await;
    share_first(&a, &host, Carried::GitFolder).await;
    let first = add_page(&a, "Checklist", "Before the move.");
    add_fact(&a, "Contoso delivers on Tuesdays");
    a.workspaces
        .write_result(a.ws, "summary.md", b"# S\n", None);
    sync(&a, a.ws).await.unwrap();
    let (b, _) = priya(&a, &host, TeamRole::Member).await;
    let ws = open(&b, &host, &a, Carried::GitFolder).await;
    let before = a.host.files();

    let to = CarrierRef::TeamServer {
        backend: host.backend,
        team_id: host.team,
        server_name: "ignored".into(),
    };
    let moved = a.service.move_workspace(a.ws, to).await.expect("move");
    assert!(moved.copied_items as usize >= before.len() - 1, "{moved:?}");
    assert_eq!(moved.new_carrier.label(), "team_server");
    // The team folder holds moved.json naming the server and is otherwise unchanged.
    let mut after = a.host.files();
    assert!(after.remove("moved.json").is_some(), "{after:?}");
    assert_eq!(after, before);
    let text = String::from_utf8(a.host.file("moved.json").expect("marker")).unwrap();
    assert!(
        text.contains(SERVER) && text.contains("team_server"),
        "{text}"
    );
    // Every file of the folder is on the server.
    let there = host.carried(&a_link, a.ws).await;
    for p in before.keys() {
        assert!(there.iter().any(|(q, _)| q == p), "{p} is missing");
    }

    // The member's desktop follows at its next sync, with everything it had.
    receive(&b, ws).await.expect("follow");
    assert_eq!(carrier_of(&b, ws).await.label(), "team_server");
    assert!(holds_page(&b, first, "Before the move."));
    let second = add_page(&b, "Second", "After the move.");
    sync(&b, ws).await.expect("share on the server");
    receive(&a, a.ws).await.expect("receive from the server");
    assert!(holds_page(&a, second, "After the move."));

    // Back to a repository, in another folder of it.
    let back = CarrierRef::GitFolder {
        repository: a.host.url(),
        folder: "platform/review".into(),
    };
    a.service
        .move_workspace(a.ws, back)
        .await
        .expect("move back");
    assert_eq!(carrier_of(&a, a.ws).await.label(), "git_folder");
    let listed = a_link.workspaces(host.backend, host.team).await.unwrap();
    assert!(listed.iter().any(|w| w.workspace_id == a.ws && w.moved));
    receive(&b, ws).await.expect("follow back");
    assert_eq!(carrier_of(&b, ws).await.label(), "git_folder");
    assert!(holds_page(&b, second, "After the move."));
    let third = add_page(&b, "Third", "Back on Git.");
    sync(&b, ws).await.expect("share on Git again");
    receive(&a, a.ws).await.expect("receive from Git again");
    assert!(holds_page(&a, third, "Back on Git."));

    // And once more to the team server it left (TC-WR-8).
    let to = CarrierRef::TeamServer {
        backend: host.backend,
        team_id: host.team,
        server_name: SERVER.into(),
    };
    a.service.move_workspace(a.ws, to).await.expect("return");
    let listed = a_link.workspaces(host.backend, host.team).await.unwrap();
    assert!(listed.iter().any(|w| w.workspace_id == a.ws && !w.moved));
    receive(&b, ws).await.expect("follow again");
    assert_eq!(carrier_of(&b, ws).await.label(), "team_server");
    let fourth = add_page(&b, "Fourth", "On the server again.");
    sync(&b, ws).await.expect("share on the server again");
    receive(&a, a.ws).await.expect("receive once more");
    assert!(holds_page(&a, fourth, "On the server again."));
    assert!(holds_page(&a, third, "Back on Git."));
}

// TC-WR-8: a return that fails leaves the server's mark as it was.
#[tokio::test]
async fn a_return_that_fails_leaves_the_mark() {
    let host = TeamHost::start(true).await;
    let (a, link) = asha(&host, TeamRole::Owner).await;
    share_first(&a, &host, Carried::TeamServer).await;
    let back = CarrierRef::GitFolder {
        repository: a.host.url(),
        folder: "platform/review".into(),
    };
    a.service.move_workspace(a.ws, back).await.expect("to Git");
    let was = link.workspaces(host.backend, host.team).await.unwrap();
    // The repository takes no push, so the marker cannot be written there.
    *lock(&a.push.sends_to) = None;
    let to = CarrierRef::TeamServer {
        backend: host.backend,
        team_id: host.team,
        server_name: SERVER.into(),
    };
    let err = a.service.move_workspace(a.ws, to).await.unwrap_err();
    assert_eq!(err.code, "TEAM_PUSH_FAILED");
    assert_eq!(carrier_of(&a, a.ws).await.label(), "git_folder");
    let now = link.workspaces(host.backend, host.team).await.unwrap();
    assert!(now[0].moved);
    assert_eq!(now[0].moved_to, was[0].moved_to);
}

// Error Table: Move asked by a non-owner; Move destination is the current carrier; no carrier.
#[tokio::test]
async fn a_move_by_a_non_owner_or_to_the_same_place_is_refused() {
    let host = TeamHost::start(true).await;
    let (a, _) = asha(&host, TeamRole::Member).await;
    let to = CarrierRef::TeamServer {
        backend: host.backend,
        team_id: host.team,
        server_name: SERVER.into(),
    };
    let none = a.service.move_workspace(a.ws, to.clone()).await;
    assert_eq!(none.unwrap_err().code, "TCAR_NOT_TEAM");
    share_first(&a, &host, Carried::GitFolder).await;
    let before = a.host.files();
    let refused = a.service.move_workspace(a.ws, to.clone()).await;
    assert_eq!(refused.unwrap_err().code, "TCAR_NOT_OWNER");
    // The right the caller states is not enough: the server's own answer decides.
    let claimed = a
        .service
        .carriers()
        .move_to(
            a.ws,
            to.clone(),
            TeamRoleOrGitAccess::TeamRole(TeamRole::Owner),
        )
        .await;
    assert_eq!(claimed.unwrap_err().code, "TCAR_NOT_OWNER");
    assert_eq!(a.host.files(), before);
    assert_eq!(carrier_of(&a, a.ws).await.label(), "git_folder");

    let (o, _) = asha(&host, TeamRole::Owner).await;
    share_first(&o, &host, Carried::TeamServer).await;
    let same = o.service.move_workspace(o.ws, to).await;
    assert_eq!(same.unwrap_err().code, "TCAR_SAME_CARRIER");
}

// Internal Logic 7: a failure before the marker leaves the old carrier in use.
#[tokio::test]
async fn a_move_that_fails_leaves_the_old_carrier() {
    let host = TeamHost::start(true).await;
    let (a, link) = asha(&host, TeamRole::Owner).await;
    share_first(&a, &host, Carried::TeamServer).await;
    let page_id = add_page(&a, "Checklist", "Kept.");
    sync(&a, a.ws).await.unwrap();
    // The host takes no push: the copy never arrives.
    *lock(&a.push.sends_to) = None;
    let to = CarrierRef::GitFolder {
        repository: a.host.url(),
        folder: "platform/review".into(),
    };
    let err = a.service.move_workspace(a.ws, to).await.unwrap_err();
    assert_eq!(err.code, "TEAM_PUSH_FAILED");
    assert_eq!(lock(&a.push.withdrawn).len(), 1, "the push waits no longer");
    assert_eq!(carrier_of(&a, a.ws).await.label(), "team_server");
    let listed = link.workspaces(host.backend, host.team).await.unwrap();
    assert!(listed.iter().all(|w| !w.moved));
    // It still shares through the server.
    lock(&a.pages.pages).insert(page_id, page(page_id, "Checklist", "Still here.", ""));
    sync(&a, a.ws).await.expect("share");
    assert!(host
        .carried(&link, a.ws)
        .await
        .iter()
        .any(|(_, c)| c.to_string().contains("Still here.")));
}

// Scenario: Error path — a reader cannot share
#[tokio::test]
async fn a_reader_cannot_share() {
    let host = TeamHost::start(true).await;
    let (a, _) = asha(&host, TeamRole::Owner).await;
    share_first(&a, &host, Carried::TeamServer).await;
    let shared = add_page(&a, "Checklist", "Readable.");
    sync(&a, a.ws).await.unwrap();
    let (b, link) = priya(&a, &host, TeamRole::Reader).await;
    let ws = open(&b, &host, &a, Carried::TeamServer).await;
    receive(&b, ws).await.expect("a reader receives");
    assert!(holds_page(&b, shared, "Readable."));
    add_page(&b, "Mine", "Not to be sent.");
    let err = b
        .service
        .carriers()
        .for_workspace(ws)
        .unwrap()
        .share(crate::ShareBatch {
            workspace_id: ws,
            items: vec![],
            author: "Priya Shah".into(),
            agent: None,
        })
        .await
        .unwrap_err();
    assert_eq!(err.code, "TCAR_READ_ONLY");
    assert!(lock(&link.published).is_empty(), "nothing is sent");
    assert_eq!(
        b.service.status(ws).await.unwrap().binding.unwrap().access,
        TeamAccess::ReadOnly
    );
}

// Error Table: Carrier unreachable; Internal Logic 4: retried at the next wake.
#[tokio::test]
async fn a_server_that_cannot_be_reached_is_tried_again() {
    let host = TeamHost::start(true).await;
    let (a, link) = asha(&host, TeamRole::Owner).await;
    share_first(&a, &host, Carried::TeamServer).await;
    let id = add_page(&a, "Checklist", "Kept for later.");
    link.up.store(false, Ordering::SeqCst);
    let carrier = a.service.carriers().for_workspace(a.ws).unwrap();
    let err = carrier
        .share(crate::ShareBatch {
            workspace_id: a.ws,
            items: vec![],
            author: "Asha Patel".into(),
            agent: None,
        })
        .await
        .unwrap_err();
    assert_eq!(err.code, "TCAR_UNREACHABLE");
    assert!(err.retryable);
    assert!(!carrier.status(a.ws).await.unwrap().reachable);
    // The cycle says nothing but that it waits (TW-SY-12).
    sync(&a, a.ws).await.expect("quiet");
    let status = a.status().await;
    assert_eq!(status.last_error, None);
    assert_eq!(
        status.team_workspace.unwrap().sync.state,
        TeamSyncState::WaitingForNetwork
    );
    link.up.store(true, Ordering::SeqCst);
    sync(&a, a.ws).await.expect("shared at the next wake");
    assert!(host
        .carried(&link, a.ws)
        .await
        .iter()
        .any(|(p, _)| p.contains(&id.to_string())));
}

// TW-TC-1 and DSK-RG-1: a `team_revision` event wakes the receive within one second.
#[tokio::test]
async fn a_feed_event_wakes_receive_within_a_second() {
    let host = TeamHost::start(true).await;
    let (a, _) = asha(&host, TeamRole::Owner).await;
    share_first(&a, &host, Carried::TeamServer).await;
    let (b, link) = priya(&a, &host, TeamRole::Member).await;
    let ws = open(&b, &host, &a, Carried::TeamServer).await;
    let shutdown = tokio_util::sync::CancellationToken::new();
    let running = tokio::spawn({
        let (service, stop) = (b.service.clone(), shutdown.clone());
        async move { service.run(stop).await }
    });
    // The first gets at start are done before the clock starts.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    idle(&b, ws).await;
    let carrier = b.service.carriers().for_workspace(ws).unwrap();
    let wake = tokio::spawn(async move { carrier.wake(ws).await });
    tokio::time::sleep(Duration::from_millis(50)).await;
    let id = add_page(&a, "Checklist", "Arrives at once.");
    sync(&a, a.ws).await.unwrap();
    let sent = Instant::now();
    while !holds_page(&b, id, "Arrives at once.") {
        assert!(sent.elapsed() < Duration::from_secs(1), "not woken in time");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(matches!(wake.await.unwrap(), WakeReason::Feed { .. }));
    assert!(link.up.load(Ordering::SeqCst));
    shutdown.cancel();
    let _ = running.await;
}

// MS-TS-1: recall's team search reads the facts back as shared, and says when the server is away.
// spec: ordin-desktop/components/MemoryService#MS-TS-1
#[tokio::test]
async fn recall_searches_the_teams_facts() {
    use ordin_memory_service::{TeamMemory, TeamSearch};
    let host = TeamHost::start(true).await;
    let (a, link) = asha(&host, TeamRole::Owner).await;
    let shared = crate::SharedTeamMemory::new(&a.service);
    assert!(matches!(
        shared.search(a.ws, "release", 20).await,
        TeamSearch::NotCarried
    ));
    let fact = add_fact(&a, "The release window is on Tuesday.");
    share_first(&a, &host, Carried::TeamServer).await;
    match shared.search(a.ws, "release window", 20).await {
        TeamSearch::Found(found) => {
            assert_eq!(found.iter().map(|f| f.id).collect::<Vec<_>>(), [fact.id]);
            assert_eq!(found[0].statement, "The release window is on Tuesday.");
            assert!(!found[0].shared_by.is_empty());
        }
        other => panic!("{other:?}"),
    }
    match shared.search(a.ws, "giraffe", 20).await {
        TeamSearch::Found(found) => assert!(found.is_empty()),
        other => panic!("{other:?}"),
    }
    link.up.store(false, Ordering::SeqCst);
    assert!(matches!(
        shared.search(a.ws, "release", 20).await,
        TeamSearch::Unavailable
    ));
}

// With the memory function off, facts stay on this computer and are not taken for removed.
#[tokio::test]
async fn facts_stay_here_when_the_team_does_not_share_memory() {
    let host = TeamHost::start(false).await;
    let (a, link) = asha(&host, TeamRole::Owner).await;
    let kept = add_fact(&a, "Contoso delivers on Tuesdays");
    share_first(&a, &host, Carried::TeamServer).await;
    let id = add_page(&a, "Checklist", "Goes.");
    sync(&a, a.ws).await.expect("share");
    receive(&a, a.ws).await.expect("receive");
    let there = host.carried(&link, a.ws).await;
    assert!(there.iter().any(|(p, _)| p.contains(&id.to_string())));
    assert!(there.iter().all(|(p, _)| !p.contains(&kept.id.to_string())));
    assert!(a.memory.facts().iter().any(|f| f.id == kept.id));
}

// Received content is data: an item naming a path outside the workspace, or not its own, is left out.
#[tokio::test]
async fn items_that_do_not_check_are_left_out() {
    let host = TeamHost::start(true).await;
    let (a, link) = asha(&host, TeamRole::Owner).await;
    share_first(&a, &host, Carried::TeamServer).await;
    let change = |path: &str, id| ordin_types::domain::register::TeamChange {
        item_id: id,
        item_kind: "result".into(),
        content: Some(serde_json::json!({ "path": path, "text": "x" })),
        base: None,
        file: None,
    };
    let own = |p: &str| crate::server_items::item_id(a.ws, p);
    let changes = vec![
        change("results/../../escape.md", own("results/../../escape.md")),
        change("results/.git/config", own("results/.git/config")),
        change("results/wrong.md", ordin_types::TeamItemId::new()),
        change("results/good.md", own("results/good.md")),
    ];
    link.publish(
        host.backend,
        host.team,
        TeamChangeSet {
            id: ordin_types::TeamChangeSetId::new(),
            function: TeamFunction::Workspace,
            workspace_id: Some(a.ws),
            author: "Someone (someone)".into(),
            agent: None,
            changes,
        },
    )
    .await
    .unwrap();
    receive(&a, a.ws).await.expect("receive");
    let held = a.service.get_now(a.ws).await.unwrap().1.files;
    let results: Vec<&String> = held.keys().filter(|p| p.starts_with("results/")).collect();
    assert_eq!(results, ["results/good.md"]);
}

// A rejected first share leaves nothing shared and the workspace as it was.
#[tokio::test]
async fn a_rejected_first_share_sends_nothing() {
    let host = TeamHost::start(true).await;
    let (a, link) = asha(&host, TeamRole::Owner).await;
    a.service
        .share_workspace(
            a.ws,
            choice(&host),
            TeamResultsChoice::TeamFolder {},
            vec![],
        )
        .await
        .unwrap();
    idle(&a, a.ws).await;
    let approval: ApprovalId = a.status().await.last_share.unwrap().approval_id;
    a.service
        .on_notice(PushNotice::TeamSyncDecided {
            workspace_id: a.ws,
            approval_id: approval,
            approved: false,
        })
        .await;
    assert!(lock(&link.published).is_empty());
    assert!(a.status().await.team_workspace.is_none());
    assert_eq!(
        a.service.carrier(a.ws).await.unwrap_err().code,
        "TCAR_NOT_TEAM"
    );
}

// The wire shapes of items: memory as its own JSON, text as text, other bytes as a file.
#[test]
fn items_come_back_byte_for_byte() {
    let key = WorkspaceId::new();
    let f = fact("Contoso delivers on Tuesdays", &entity("Contoso").id);
    let bytes = files::render_fact(&f, "");
    let path = format!("facts/{}.json", f.id);
    for (path, bytes) in [
        (path.as_str(), bytes.as_slice()),
        ("results/a.md", b"# A\n".as_slice()),
        ("results/a.bin", &[0u8, 159, 146, 150]),
    ] {
        let encoded = crate::server_items::encode(path, bytes);
        let id = crate::server_items::item_id(key, path);
        let (p, decoded) = crate::server_items::decode(key, id, &encoded.content)
            .unwrap_or_else(|| panic!("{path}"));
        assert_eq!(p, path);
        match decoded {
            crate::server_items::Decoded::Bytes(b) => assert_eq!(b, bytes),
            crate::server_items::Decoded::File { sha256, bytes: n } => {
                assert_eq!((sha256, n), encoded.file.clone().expect("a file"));
            }
        }
        // Another workspace's item, or another path's, is not taken.
        assert!(crate::server_items::decode(WorkspaceId::new(), id, &encoded.content).is_none());
    }
    assert!(crate::server_items::encode("results/a.bin", &[0u8, 159])
        .file
        .is_some());
}
