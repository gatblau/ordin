//! Team Server against PostgreSQL 18 in a test container (TeamServer.md *Acceptance Criteria* and
//! *Error Table*, TS-PG-1 to TS-PG-3; RemoteApi.md RAPI-TS-1 to RAPI-TS-4). A real Remote API serves on
//! loopback over the same database, so every member joins through a real invitation and pairing, and
//! the team feed is read from the real `GET /v1/events` stream.

#[path = "../../ordin-remote-api/tests/support/mod.rs"]
mod remote;

use std::sync::Arc;
use std::time::{Duration, Instant};

use ordin_remote_api::TEAM_MAX_PAIRED_DESKTOPS;
use ordin_service_api::CallOrigin;
use ordin_team_server::{TeamServer, TeamServerConfig};
use ordin_types::domain::register::{
    TeamChange, TeamChangeSet, TeamFileRef, TeamFunction, TeamRevision, TeamRole,
};
use ordin_types::domain::server::PairingState;
use ordin_types::num::Sha256Hex;
use ordin_types::{DesktopPairingId, TeamChangeSetId, TeamId, TeamItemId, WorkspaceId};
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;

struct Rig {
    server: Arc<TeamServer>,
    remote: remote::Server,
    _dir: tempdir::Dir,
}

mod tempdir {
    pub struct Dir(pub std::path::PathBuf);
    impl Dir {
        pub fn new() -> Dir {
            let p = std::env::temp_dir().join(format!("ordin-ts-{}", uuid::Uuid::now_v7()));
            std::fs::create_dir_all(&p).unwrap();
            Dir(p)
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

async fn rig() -> Rig {
    rig_with(true, true).await
}

/// A serving Remote API on an empty PostgreSQL database with the team profile's 200 desktops
/// (RAPI-TS-4), and the Team Server opened on the same database.
async fn rig_with(workspace: bool, memory: bool) -> Rig {
    let dir = tempdir::Dir::new();
    let remote = remote::Server::start_built(
        remote::Server::build_full(
            None,
            TEAM_MAX_PAIRED_DESKTOPS,
            50,
            vec![TeamServer::migrations()],
        )
        .await,
    )
    .await;
    let config = TeamServerConfig {
        retention_days: 400,
        file_store: dir.0.join("team-files"),
        max_file_bytes: 1024,
    };
    let server = TeamServer::open(
        remote.store.postgres().cloned(),
        config,
        remote.api.clone(),
        workspace,
        memory,
    )
    .await
    .expect("open the team server");
    Rig {
        server,
        remote,
        _dir: dir,
    }
}

/// The server's own command line (SRV-TS-2).
fn setup() -> CallOrigin {
    CallOrigin::LocalScreens
}

/// The origin the Remote API gives a paired desktop's command.
fn me(pairing: DesktopPairingId) -> CallOrigin {
    CallOrigin::PairedDesktop {
        desktop_pairing_id: pairing,
        computer_name: "Ana".into(),
    }
}

/// The code at the end of a pairing line.
fn code_of(line: &str) -> String {
    line.rsplit(':').next().expect("a code").to_owned()
}

/// A desktop pairs with a printed invitation line; returns its pairing and key.
async fn pair_with(rig: &Rig, line: &str) -> (DesktopPairingId, String) {
    let (status, body) = rig.remote.pair_raw(&code_of(line), "Ana").await;
    assert_eq!(status, 200, "{body}");
    let id =
        DesktopPairingId::parse(body["result"]["desktop_pairing_id"].as_str().unwrap()).unwrap();
    (
        id,
        body["result"]["desktop_key"].as_str().unwrap().to_owned(),
    )
}

/// A member joined through an invitation and a real pairing, with its key.
async fn join_keyed(rig: &Rig, team: TeamId, role: TeamRole) -> (DesktopPairingId, String) {
    let invitation = rig.server.invite(team, &setup(), role).await.unwrap();
    let line = invitation.pairing_line.expect("a pairing line");
    let (id, key) = pair_with(rig, &line).await;
    assert!(
        rig.server
            .mine(id)
            .await
            .unwrap()
            .iter()
            .any(|t| t.team_id == team),
        "the paired notice added the membership"
    );
    (id, key)
}

async fn join(rig: &Rig, team: TeamId, role: TeamRole) -> DesktopPairingId {
    join_keyed(rig, team, role).await.0
}

fn page(id: TeamItemId, body: &str) -> TeamChange {
    TeamChange {
        item_id: id,
        item_kind: "knowledge_page".into(),
        content: Some(serde_json::json!({"title": "Release checklist", "body": body})),
        base: None,
        file: None,
    }
}

fn change_set(function: TeamFunction, ws: WorkspaceId, changes: Vec<TeamChange>) -> TeamChangeSet {
    TeamChangeSet {
        id: TeamChangeSetId::new(),
        function,
        workspace_id: Some(ws),
        author: "Ana (ANA-MBP)".into(),
        agent: None,
        changes,
    }
}

async fn revision(rig: &Rig, team: TeamId) -> i64 {
    sqlx::query_scalar("SELECT revision FROM team_core.team_revisions WHERE team_id = $1")
        .bind(team.0)
        .fetch_one(rig.server.pool())
        .await
        .unwrap()
}

async fn publish(rig: &Rig, team: TeamId, by: DesktopPairingId) -> TeamRevision {
    rig.server
        .apply_change_set(
            team,
            &me(by),
            change_set(
                TeamFunction::Workspace,
                WorkspaceId::new(),
                vec![page(TeamItemId::new(), "x")],
            ),
        )
        .await
        .unwrap()
        .0
}

// ---------------------------------------------------------------- the event stream

/// One SSE frame: `id`, `event`, `data`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Sse {
    id: String,
    event: String,
    data: String,
}

/// A desktop's open `GET /v1/events`, read frame by frame.
struct Feed {
    frames: mpsc::UnboundedReceiver<Sse>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn feed(rig: &Rig, key: &str, last_event_id: Option<&str>) -> Feed {
    let mut request = remote::client()
        .get(rig.remote.url("/v1/events"))
        .header("authorization", format!("Bearer {key}"));
    if let Some(id) = last_event_id {
        request = request.header("last-event-id", id);
    }
    let mut response = request.send().await.expect("open the stream");
    assert_eq!(response.status().as_u16(), 200);
    let (tx, frames) = mpsc::unbounded_channel();
    let task = tokio::spawn(async move {
        let mut text = String::new();
        while let Ok(Some(chunk)) = response.chunk().await {
            text.push_str(&String::from_utf8_lossy(&chunk));
            while let Some(end) = text.find("\n\n") {
                let block: String = text.drain(..end + 2).collect();
                let mut frame = Sse {
                    id: String::new(),
                    event: String::new(),
                    data: String::new(),
                };
                for line in block.lines() {
                    if let Some(v) = line.strip_prefix("id:") {
                        frame.id = v.trim().to_owned();
                    } else if let Some(v) = line.strip_prefix("event:") {
                        frame.event = v.trim().to_owned();
                    } else if let Some(v) = line.strip_prefix("data:") {
                        frame.data = v.trim().to_owned();
                    }
                }
                if !frame.event.is_empty() && tx.send(frame).is_err() {
                    return;
                }
            }
        }
    });
    Feed { frames, task }
}

impl Feed {
    /// The next `team_revision` frame within `within`, or `None`.
    async fn team_event(&mut self, within: Duration) -> Option<Sse> {
        let until = tokio::time::Instant::now() + within;
        loop {
            match tokio::time::timeout_at(until, self.frames.recv()).await {
                Ok(Some(frame)) if frame.event == "team_revision" => return Some(frame),
                Ok(Some(_)) => continue,
                Ok(None) | Err(_) => return None,
            }
        }
    }
}

// Scenario: Happy path — invite, pair and publish as a member.
#[tokio::test]
async fn happy_path_invite_pair_and_publish() {
    let rig = rig().await;
    let team = rig.server.create_team("Platform").await.unwrap();
    let a = join(&rig, team, TeamRole::Member).await;
    let mine = rig.server.mine(a).await.unwrap();
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].name, "Platform");
    assert_eq!(mine[0].role, TeamRole::Member);
    let ws = WorkspaceId::new();
    let (rev, replaced) = rig
        .server
        .apply_change_set(
            team,
            &me(a),
            change_set(
                TeamFunction::Workspace,
                ws,
                vec![page(TeamItemId::new(), "one")],
            ),
        )
        .await
        .unwrap();
    assert_eq!(rev, TeamRevision(1));
    assert!(replaced.is_empty());
}

// Scenario: Error path — a reader cannot publish.
#[tokio::test]
async fn reader_cannot_publish() {
    let rig = rig().await;
    let team = rig.server.create_team("Platform").await.unwrap();
    let reader = join(&rig, team, TeamRole::Reader).await;
    let err = rig
        .server
        .apply_change_set(
            team,
            &me(reader),
            change_set(
                TeamFunction::Workspace,
                WorkspaceId::new(),
                vec![page(TeamItemId::new(), "x")],
            ),
        )
        .await
        .unwrap_err();
    assert_eq!(err.code, "TSRV_ROLE_REFUSED");
    assert_eq!(revision(&rig, team).await, 0);
}

// Scenario: Only an owner changes roles; and the last owner stays (TSRV_LAST_OWNER).
#[tokio::test]
async fn only_an_owner_changes_roles_and_the_last_owner_stays() {
    let rig = rig().await;
    let team = rig.server.create_team("Platform").await.unwrap();
    let owner = join(&rig, team, TeamRole::Owner).await;
    let member = join(&rig, team, TeamRole::Member).await;
    let err = rig
        .server
        .set_role(team, &me(member), owner, TeamRole::Reader)
        .await
        .unwrap_err();
    assert_eq!(err.code, "TSRV_ROLE_REFUSED");
    for result in [
        rig.server
            .set_role(team, &me(owner), owner, TeamRole::Member)
            .await,
        rig.server.remove(team, &me(owner), owner).await,
    ] {
        assert_eq!(result.unwrap_err().code, "TSRV_LAST_OWNER");
    }
    rig.server
        .set_role(team, &me(owner), member, TeamRole::Owner)
        .await
        .unwrap();
    rig.server.remove(team, &me(member), owner).await.unwrap();
    assert_eq!(rig.server.role_of(team, owner).await.unwrap(), None);
}

// Scenario Outline: Two teams are separated for every function. `register_shared.read` and
// `team_knowledge.ask` belong to the Register Runtime (Phase 7) and the Team Knowledge Server
// (Phase 8); every command here goes through the same `authorise`.
#[tokio::test]
async fn two_teams_are_separated() {
    let rig = rig().await;
    let platform = rig.server.create_team("Platform").await.unwrap();
    let data = rig.server.create_team("Data").await.unwrap();
    let d = join(&rig, data, TeamRole::Owner).await;
    let ws = WorkspaceId::new();
    let caller = &me(d);
    let codes = [
        rig.server
            .pull(platform, caller, TeamRevision(0), None, None)
            .await
            .map(|_| ())
            .unwrap_err()
            .code,
        rig.server
            .apply_change_set(
                platform,
                caller,
                change_set(
                    TeamFunction::Workspace,
                    ws,
                    vec![page(TeamItemId::new(), "x")],
                ),
            )
            .await
            .map(|_| ())
            .unwrap_err()
            .code,
        rig.server
            .memory_search(platform, caller, ws, "release", 10)
            .await
            .map(|_| ())
            .unwrap_err()
            .code,
        rig.server
            .members(platform, caller)
            .await
            .map(|_| ())
            .unwrap_err()
            .code,
        rig.server
            .activity(platform, caller, None)
            .await
            .map(|_| ())
            .unwrap_err()
            .code,
        rig.server
            .get_file(platform, caller, &Sha256Hex("a".repeat(64)))
            .await
            .map(|_| ())
            .unwrap_err()
            .code,
        rig.server
            .workspaces(platform, caller)
            .await
            .map(|_| ())
            .unwrap_err()
            .code,
    ];
    for code in codes {
        assert_eq!(code, "TSRV_NOT_A_MEMBER");
    }
    // An unknown team answers the same, so a team's existence is not revealed.
    let unknown = rig
        .server
        .pull(TeamId::new(), caller, TeamRevision(0), None, None)
        .await
        .unwrap_err();
    assert_eq!(unknown.code, "TSRV_NOT_A_MEMBER");
}

// Scenario: Later share wins.
#[tokio::test]
async fn later_share_wins() {
    let rig = rig().await;
    let team = rig.server.create_team("Platform").await.unwrap();
    let a = join(&rig, team, TeamRole::Member).await;
    let b = join(&rig, team, TeamRole::Member).await;
    let ws = WorkspaceId::new();
    let p = TeamItemId::new();
    for n in 0..5 {
        rig.server
            .apply_change_set(
                team,
                &me(a),
                change_set(TeamFunction::Workspace, ws, vec![page(p, &format!("v{n}"))]),
            )
            .await
            .unwrap();
    }
    let mut from_a = page(p, "A");
    from_a.base = Some(TeamRevision(5));
    let mut from_b = page(p, "B");
    from_b.base = Some(TeamRevision(5));
    rig.server
        .apply_change_set(
            team,
            &me(a),
            change_set(TeamFunction::Workspace, ws, vec![from_a]),
        )
        .await
        .unwrap();
    let (rev, replaced) = rig
        .server
        .apply_change_set(
            team,
            &me(b),
            change_set(TeamFunction::Workspace, ws, vec![from_b]),
        )
        .await
        .unwrap();
    assert_eq!(rev, TeamRevision(7));
    assert_eq!(replaced, vec![p]);
    let pulled = rig
        .server
        .pull(team, &me(a), TeamRevision(0), None, None)
        .await
        .unwrap();
    assert_eq!(pulled.items.len(), 1);
    assert_eq!(pulled.items[0].revision, TeamRevision(7));
    assert_eq!(pulled.items[0].content.as_ref().unwrap()["body"], "B");
    let kept: serde_json::Value = sqlx::query_scalar(
        "SELECT content FROM team_workspace.item_versions WHERE team_id = $1 AND item_id = $2 AND revision = 6",
    )
    .bind(team.0)
    .bind(p.0)
    .fetch_one(rig.server.pool())
    .await
    .unwrap();
    assert_eq!(kept["body"], "A");
    let activity = rig.server.activity(team, &me(a), None).await.unwrap();
    assert_eq!(activity.rows[0].revision, TeamRevision(7));
    assert_eq!(activity.rows[0].replaced, vec![p]);
}

// Scenario: Live feed and catch-up. The other member's open stream receives `team_revision`.
#[tokio::test]
async fn live_feed_and_catch_up() {
    let rig = rig().await;
    let team = rig.server.create_team("Platform").await.unwrap();
    let a = join(&rig, team, TeamRole::Member).await;
    let (b, b_key) = join_keyed(&rig, team, TeamRole::Reader).await;
    let mut b_feed = feed(&rig, &b_key, None).await;
    let ws = WorkspaceId::new();
    let sent = Instant::now();
    rig.server
        .apply_change_set(
            team,
            &me(a),
            change_set(
                TeamFunction::Workspace,
                ws,
                vec![page(TeamItemId::new(), "x")],
            ),
        )
        .await
        .unwrap();
    let got = b_feed
        .team_event(Duration::from_secs(5))
        .await
        .expect("team_revision within 5 s");
    assert!(sent.elapsed() < Duration::from_secs(5));
    assert_eq!(got.id, format!("{team}:1"));
    let data: serde_json::Value = serde_json::from_str(&got.data).unwrap();
    assert_eq!(data["function"], "workspace");
    assert_eq!(data["revision"], 1);
    for _ in 2..=14 {
        rig.server
            .apply_change_set(
                team,
                &me(a),
                change_set(
                    TeamFunction::Workspace,
                    ws,
                    vec![page(TeamItemId::new(), "x")],
                ),
            )
            .await
            .unwrap();
    }
    let page = rig
        .server
        .pull(team, &me(b), TeamRevision(10), None, None)
        .await
        .unwrap();
    let revs: Vec<i64> = page.items.iter().map(|i| i.revision.0).collect();
    assert_eq!(revs, vec![11, 12, 13, 14]);
    assert_eq!(page.revision, TeamRevision(14));
    assert_eq!(page.next, None);
}

// Internal Logic 7: 500 a page with a cursor; `function` narrows the result; a removal is a tombstone.
#[tokio::test]
async fn pull_pages_narrows_and_delivers_removals() {
    let rig = rig().await;
    let team = rig.server.create_team("Platform").await.unwrap();
    let a = join(&rig, team, TeamRole::Member).await;
    let ws = WorkspaceId::new();
    let changes: Vec<TeamChange> = (0..600)
        .map(|n| page(TeamItemId::new(), &n.to_string()))
        .collect();
    let gone = changes[0].item_id;
    rig.server
        .apply_change_set(
            team,
            &me(a),
            change_set(TeamFunction::Workspace, ws, changes),
        )
        .await
        .unwrap();
    let fact = TeamChange {
        item_id: TeamItemId::new(),
        item_kind: "memory_fact".into(),
        content: Some(serde_json::json!({"statement": "Releases ship on Tuesdays"})),
        base: None,
        file: None,
    };
    rig.server
        .apply_change_set(
            team,
            &me(a),
            change_set(TeamFunction::Memory, ws, vec![fact]),
        )
        .await
        .unwrap();
    let mut removal = page(gone, "");
    removal.content = None;
    rig.server
        .apply_change_set(
            team,
            &me(a),
            change_set(TeamFunction::Workspace, ws, vec![removal]),
        )
        .await
        .unwrap();
    let first = rig
        .server
        .pull(team, &me(a), TeamRevision(0), None, None)
        .await
        .unwrap();
    assert_eq!(first.items.len(), 500);
    let next = first.next.clone().expect("a second page");
    let second = rig
        .server
        .pull(team, &me(a), TeamRevision(0), None, Some(&next))
        .await
        .unwrap();
    assert_eq!(second.items.len(), 101);
    assert_eq!(second.next, None);
    let last = second.items.last().unwrap();
    assert_eq!((last.item_id, last.content.clone()), (gone, None));
    let memory = rig
        .server
        .pull(
            team,
            &me(a),
            TeamRevision(0),
            Some(TeamFunction::Memory),
            None,
        )
        .await
        .unwrap();
    assert_eq!(memory.items.len(), 1);
    assert_eq!(memory.items[0].item_kind, "memory_fact");
}

// Scenario: Retention keeps the newest version.
#[tokio::test]
async fn retention_keeps_the_newest_version() {
    let rig = rig().await;
    let team = rig.server.create_team("Platform").await.unwrap();
    let a = join(&rig, team, TeamRole::Member).await;
    let ws = WorkspaceId::new();
    let p = TeamItemId::new();
    for body in ["old", "new"] {
        rig.server
            .apply_change_set(
                team,
                &me(a),
                change_set(TeamFunction::Workspace, ws, vec![page(p, body)]),
            )
            .await
            .unwrap();
    }
    let pool = rig.server.pool();
    sqlx::query(
        "UPDATE team_workspace.item_versions SET replaced_at = now() - interval '401 days'",
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("UPDATE team_core.activity SET at = now() - interval '401 days'")
        .execute(pool)
        .await
        .unwrap();
    let report = rig.server.retention(chrono::Utc::now()).await.unwrap();
    assert_eq!((report.versions, report.activity), (1, 2));
    let current: serde_json::Value =
        sqlx::query_scalar("SELECT content FROM team_workspace.items WHERE item_id = $1")
            .bind(p.0)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(current["body"], "new");
}

// Scenario: A kept version keeps its file (TS-RT).
// spec: ordin-desktop/components/TeamServer#TS-RT-2
#[tokio::test]
async fn a_kept_version_keeps_its_file() {
    let rig = rig().await;
    let team = rig.server.create_team("Platform").await.unwrap();
    let a = join(&rig, team, TeamRole::Member).await;
    let ws = WorkspaceId::new();
    let id = TeamItemId::new();
    let mut shas = Vec::new();
    // Three files: the replaced one, the current one, and one nothing ever names.
    for bytes in [b"first".as_slice(), b"second", b"never named"] {
        let digest: [u8; 32] = Sha256::digest(bytes).into();
        let sha = Sha256Hex::from_digest(&digest);
        rig.server
            .put_file(team, &me(a), &sha, bytes)
            .await
            .unwrap();
        if bytes != b"never named" {
            let mut doc = page(id, "doc");
            doc.file = Some(TeamFileRef {
                sha256: sha.clone(),
                bytes: bytes.len() as u64,
            });
            rig.server
                .apply_change_set(
                    team,
                    &me(a),
                    change_set(TeamFunction::Workspace, ws, vec![doc]),
                )
                .await
                .unwrap();
        }
        shas.push(sha);
    }
    let pool = rig.server.pool();
    let now = chrono::Utc::now();
    // An upload waiting for its publish is kept: every file is newer than the cutoff.
    assert_eq!(rig.server.retention(now).await.unwrap().files, 0);

    sqlx::query("UPDATE team_core.files SET stored_at = now() - interval '500 days'")
        .execute(pool)
        .await
        .unwrap();
    let report = rig.server.retention(now).await.unwrap();
    assert_eq!((report.versions, report.files), (0, 1));
    assert_eq!(
        rig.server.get_file(team, &me(a), &shas[0]).await.unwrap(),
        b"first"
    );
    assert_eq!(
        rig.server
            .get_file(team, &me(a), &shas[2])
            .await
            .unwrap_err()
            .code,
        "TSRV_FILE_MISSING"
    );

    // Once the version itself is past the retention days, its file goes with it.
    sqlx::query(
        "UPDATE team_workspace.item_versions SET replaced_at = now() - interval '401 days'",
    )
    .execute(pool)
    .await
    .unwrap();
    let report = rig.server.retention(now).await.unwrap();
    assert_eq!((report.versions, report.files), (1, 1));
    assert_eq!(
        rig.server
            .get_file(team, &me(a), &shas[0])
            .await
            .unwrap_err()
            .code,
        "TSRV_FILE_MISSING"
    );
    assert_eq!(
        rig.server.get_file(team, &me(a), &shas[1]).await.unwrap(),
        b"second"
    );
}

// Error Table: Pull from a revision no longer held.
#[tokio::test]
async fn pull_too_old_names_the_oldest() {
    let rig = rig().await;
    let team = rig.server.create_team("Platform").await.unwrap();
    let a = join(&rig, team, TeamRole::Member).await;
    let ws = WorkspaceId::new();
    for _ in 0..5 {
        rig.server
            .apply_change_set(
                team,
                &me(a),
                change_set(
                    TeamFunction::Workspace,
                    ws,
                    vec![page(TeamItemId::new(), "x")],
                ),
            )
            .await
            .unwrap();
    }
    sqlx::query("DELETE FROM team_core.activity WHERE revision <= 3")
        .execute(rig.server.pool())
        .await
        .unwrap();
    let err = rig
        .server
        .pull(team, &me(a), TeamRevision(1), None, None)
        .await
        .unwrap_err();
    assert_eq!(err.code, "TSRV_PULL_TOO_OLD");
    assert_eq!(err.oldest, Some(TeamRevision(4)));
    // From 0 every current item is delivered.
    let all = rig
        .server
        .pull(team, &me(a), TeamRevision(0), None, None)
        .await
        .unwrap();
    assert_eq!(all.items.len(), 5);
    assert!(rig
        .server
        .pull(team, &me(a), TeamRevision(3), None, None)
        .await
        .is_ok());
}

// Error Table: Change set over 2,000 changes or 8 MiB.
#[tokio::test]
async fn change_set_too_large() {
    let rig = rig().await;
    let team = rig.server.create_team("Platform").await.unwrap();
    let a = join(&rig, team, TeamRole::Member).await;
    let ws = WorkspaceId::new();
    let many = (0..2_001).map(|_| page(TeamItemId::new(), "x")).collect();
    let big = vec![page(TeamItemId::new(), &"x".repeat(8 * 1024 * 1024))];
    for changes in [many, big] {
        let err = rig
            .server
            .apply_change_set(
                team,
                &me(a),
                change_set(TeamFunction::Workspace, ws, changes),
            )
            .await
            .unwrap_err();
        assert_eq!(err.code, "TSRV_CHANGE_SET_TOO_LARGE");
    }
    assert_eq!(revision(&rig, team).await, 0);
}

// Error Table: Referenced file not uploaded; file hash mismatch; file too large; and a file round trip.
#[tokio::test]
async fn files_are_checked_and_kept_per_team() {
    let rig = rig().await;
    let team = rig.server.create_team("Platform").await.unwrap();
    let a = join(&rig, team, TeamRole::Member).await;
    let bytes = b"release notes".to_vec();
    let digest: [u8; 32] = Sha256::digest(&bytes).into();
    let sha = Sha256Hex::from_digest(&digest);
    let ws = WorkspaceId::new();
    let mut doc = page(TeamItemId::new(), "doc");
    doc.item_kind = "document".into();
    doc.file = Some(TeamFileRef {
        sha256: sha.clone(),
        bytes: bytes.len() as u64,
    });
    let err = rig
        .server
        .apply_change_set(
            team,
            &me(a),
            change_set(TeamFunction::Workspace, ws, vec![doc.clone()]),
        )
        .await
        .unwrap_err();
    assert_eq!(err.code, "TSRV_FILE_MISSING");
    assert_eq!(err.sha256.as_deref(), Some(sha.0.as_str()));
    let wrong = rig
        .server
        .put_file(team, &me(a), &Sha256Hex("0".repeat(64)), &bytes)
        .await
        .unwrap_err();
    assert_eq!(wrong.code, "TSRV_FILE_HASH");
    let large = vec![0u8; 1025];
    let large_digest: [u8; 32] = Sha256::digest(&large).into();
    let too_large = rig
        .server
        .put_file(team, &me(a), &Sha256Hex::from_digest(&large_digest), &large)
        .await
        .unwrap_err();
    assert_eq!(too_large.code, "TSRV_FILE_TOO_LARGE");
    rig.server
        .put_file(team, &me(a), &sha, &bytes)
        .await
        .unwrap();
    assert_eq!(
        rig.server.get_file(team, &me(a), &sha).await.unwrap(),
        bytes
    );
    rig.server
        .apply_change_set(
            team,
            &me(a),
            change_set(TeamFunction::Workspace, ws, vec![doc]),
        )
        .await
        .unwrap();
    // Another team cannot read it, even as its owner.
    let other = rig.server.create_team("Data").await.unwrap();
    let o = join(&rig, other, TeamRole::Owner).await;
    assert_eq!(
        rig.server
            .get_file(other, &me(o), &sha)
            .await
            .unwrap_err()
            .code,
        "TSRV_FILE_MISSING"
    );
}

// Error Table: Publish to a moved workspace; pulls still answer.
#[tokio::test]
async fn moved_workspace_refuses_publish() {
    let rig = rig().await;
    let team = rig.server.create_team("Platform").await.unwrap();
    let owner = join(&rig, team, TeamRole::Owner).await;
    let member = join(&rig, team, TeamRole::Member).await;
    let ws = WorkspaceId::new();
    let mut description = page(TeamItemId::new(), "");
    description.item_kind = "description".into();
    description.content = Some(serde_json::json!({"name": "Supplier onboarding"}));
    rig.server
        .apply_change_set(
            team,
            &me(member),
            change_set(TeamFunction::Workspace, ws, vec![description]),
        )
        .await
        .unwrap();
    let listed = rig.server.workspaces(team, &me(member)).await.unwrap();
    assert_eq!(
        (listed[0].name.as_str(), listed[0].carrier_state.as_str()),
        ("Supplier onboarding", "active")
    );
    assert_eq!(
        rig.server
            .mark_moved(
                team,
                &me(member),
                ws,
                Some("git:https://example.org/acme/a.git")
            )
            .await
            .unwrap_err()
            .code,
        "TSRV_ROLE_REFUSED"
    );
    rig.server
        .mark_moved(
            team,
            &me(owner),
            ws,
            Some("git:https://example.org/acme/a.git"),
        )
        .await
        .unwrap();
    let err = rig
        .server
        .apply_change_set(
            team,
            &me(member),
            change_set(
                TeamFunction::Workspace,
                ws,
                vec![page(TeamItemId::new(), "x")],
            ),
        )
        .await
        .unwrap_err();
    assert_eq!(err.code, "TSRV_WORKSPACE_MOVED");
    assert_eq!(
        err.moved_to.as_deref(),
        Some("git:https://example.org/acme/a.git")
    );
    assert!(rig
        .server
        .pull(team, &me(member), TeamRevision(0), None, None)
        .await
        .is_ok());
    let listed = rig.server.workspaces(team, &me(member)).await.unwrap();
    assert_eq!(listed[0].carrier_state, "moved");
    assert_eq!(
        listed[0].moved_to.as_deref(),
        Some("git:https://example.org/acme/a.git")
    );

    // TS-WR-6: only an owner brings it back, and then it takes changes again.
    let refused = rig.server.mark_moved(team, &me(member), ws, None).await;
    assert_eq!(refused.unwrap_err().code, "TSRV_ROLE_REFUSED");
    rig.server
        .mark_moved(team, &me(owner), ws, None)
        .await
        .unwrap();
    let listed = rig.server.workspaces(team, &me(member)).await.unwrap();
    assert_eq!(
        (listed[0].carrier_state.as_str(), &listed[0].moved_to),
        ("active", &None)
    );
    rig.server
        .apply_change_set(
            team,
            &me(member),
            change_set(
                TeamFunction::Workspace,
                ws,
                vec![page(TeamItemId::new(), "x")],
            ),
        )
        .await
        .unwrap();
}

// Error Table: Invitation lapsed.
#[tokio::test]
async fn invitation_lapses_after_ten_minutes() {
    let rig = rig().await;
    let team = rig.server.create_team("Platform").await.unwrap();
    let invitation = rig
        .server
        .invite(team, &setup(), TeamRole::Member)
        .await
        .unwrap();
    sqlx::query("UPDATE team_core.invitations SET expires_at = now() - interval '1 second'")
        .execute(rig.server.pool())
        .await
        .unwrap();
    // The pairing itself still completes (its code is the Remote API's), but joins no team.
    let (paired, _) = pair_with(&rig, &invitation.pairing_line.unwrap()).await;
    assert!(rig.server.mine(paired).await.unwrap().is_empty());
    let err = rig.server.paired(paired, paired, None).await.unwrap_err();
    assert_eq!(err.code, "TSRV_INVITATION_LAPSED");
    // Only an owner invites.
    let member = join(&rig, team, TeamRole::Member).await;
    assert_eq!(
        rig.server
            .invite(team, &me(member), TeamRole::Member)
            .await
            .unwrap_err()
            .code,
        "TSRV_ROLE_REFUSED"
    );
}

// Error Table: Function switched off — by `functions off`, and when the build leaves it out.
#[tokio::test]
async fn a_function_switched_off_answers_function_off() {
    let rig = rig().await;
    let team = rig.server.create_team("Platform").await.unwrap();
    let a = join(&rig, team, TeamRole::Member).await;
    let ws = WorkspaceId::new();
    rig.server
        .set_function(TeamFunction::Workspace, false)
        .await
        .unwrap();
    let err = rig
        .server
        .apply_change_set(
            team,
            &me(a),
            change_set(
                TeamFunction::Workspace,
                ws,
                vec![page(TeamItemId::new(), "x")],
            ),
        )
        .await
        .unwrap_err();
    assert_eq!(err.code, "TSRV_FUNCTION_OFF");
    let register = rig
        .server
        .apply_change_set(
            team,
            &me(a),
            change_set(
                TeamFunction::Register,
                ws,
                vec![page(TeamItemId::new(), "x")],
            ),
        )
        .await
        .unwrap_err();
    assert_eq!(register.code, "TSRV_FUNCTION_OFF");
    let without_memory = rig_with(true, false).await;
    let t = without_memory.server.create_team("Platform").await.unwrap();
    let m = join(&without_memory, t, TeamRole::Member).await;
    assert_eq!(
        without_memory
            .server
            .memory_search(t, &me(m), ws, "x", 5)
            .await
            .unwrap_err()
            .code,
        "TSRV_FUNCTION_OFF"
    );
}

// Error Table: Database URL not set at start.
#[tokio::test]
async fn start_is_refused_without_a_database() {
    let dir = tempdir::Dir::new();
    let config = TeamServerConfig::from_vars(&dir.0, 1024, |_| None);
    let remote = remote::Server::build(None, 10).await;
    let err = TeamServer::open(None, config, remote.api.clone(), true, true)
        .await
        .err()
        .expect("refused");
    assert_eq!(err.code, "TSRV_DATABASE_NOT_SET");
    assert_eq!(TeamServerConfig::database_url(|_| None), None);
}

// Error Table: Database unavailable.
#[tokio::test]
async fn an_unreachable_database_is_retryable() {
    let dir = tempdir::Dir::new();
    let config = TeamServerConfig::from_vars(&dir.0, 1024, |_| None);
    let remote = remote::Server::build(None, 10).await;
    let unreachable = sqlx::postgres::PgPoolOptions::new()
        .acquire_timeout(Duration::from_secs(1))
        .connect_lazy("postgres://nobody:none@127.0.0.1:1/none")
        .unwrap();
    let err = TeamServer::open(Some(unreachable), config, remote.api.clone(), true, true)
        .await
        .err()
        .expect("refused");
    assert_eq!(err.code, "TSRV_STORE");
    assert!(err.retryable);
}

// Internal Logic 10: team memory search finds shared facts of one workspace with who shared them.
#[tokio::test]
async fn team_memory_search_finds_shared_facts() {
    let rig = rig().await;
    let team = rig.server.create_team("Platform").await.unwrap();
    let a = join(&rig, team, TeamRole::Member).await;
    let ws = WorkspaceId::new();
    let other_ws = WorkspaceId::new();
    let fact = |statement: &str| TeamChange {
        item_id: TeamItemId::new(),
        item_kind: "memory_fact".into(),
        content: Some(serde_json::json!({"statement": statement})),
        base: None,
        file: None,
    };
    rig.server
        .apply_change_set(
            team,
            &me(a),
            change_set(
                TeamFunction::Memory,
                ws,
                vec![
                    fact("Releases ship on Tuesdays"),
                    fact("Invoices close monthly"),
                ],
            ),
        )
        .await
        .unwrap();
    rig.server
        .apply_change_set(
            team,
            &me(a),
            change_set(
                TeamFunction::Memory,
                other_ws,
                vec![fact("Releases freeze in August")],
            ),
        )
        .await
        .unwrap();
    let found = rig
        .server
        .memory_search(team, &me(a), ws, "releases", 10)
        .await
        .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].fact["statement"], "Releases ship on Tuesdays");
    assert_eq!(found[0].shared_by, "Ana (ANA-MBP)");
    assert_eq!(
        rig.server
            .memory_search(team, &me(a), ws, "releases", 51)
            .await
            .unwrap_err()
            .code,
        "SVC_INPUT_INVALID"
    );
}

// Configuration CFG-TS-1: defaults, the 30-day floor, and the database URL from a file.
#[test]
fn configuration_defaults_and_floor() {
    let root = std::path::Path::new("/data");
    let config = TeamServerConfig::from_vars(root, 5_000, |_| None);
    assert_eq!(config.retention_days, 400);
    assert_eq!(config.file_store, root.join("team-files"));
    assert_eq!(config.max_file_bytes, 5_000);
    let low = TeamServerConfig::from_vars(root, 5_000, |k| {
        (k == "ORDIN_TEAM_RETENTION_DAYS").then(|| "7".to_owned())
    });
    assert_eq!(low.retention_days, 30);
    let dir = tempdir::Dir::new();
    let file = dir.0.join("url");
    std::fs::write(&file, "postgres://u:p@h/d\n").unwrap();
    let path = file.to_string_lossy().into_owned();
    let url = TeamServerConfig::database_url(|k| match k {
        "ORDIN_TEAM_DATABASE_URL_FILE" => Some(path.clone()),
        "ORDIN_TEAM_DATABASE_URL" => Some("postgres://ignored".into()),
        _ => None,
    });
    assert_eq!(url.as_deref(), Some("postgres://u:p@h/d"));
}

// SRV-TS-3: the stop waits for an open transaction and begins no new one.
// spec: ordin-desktop/components/OrdinServer#SRV-TS-3
#[tokio::test]
async fn the_stop_waits_for_open_transactions_and_begins_none() {
    let rig = rig().await;
    let team = rig.server.create_team("Platform").await.unwrap();
    let owner = join(&rig, team, TeamRole::Owner).await;
    // Another session holds the team's row, so the publish waits inside its transaction.
    let mut other = rig.server.pool().begin().await.unwrap();
    sqlx::query("SELECT revision FROM team_core.team_revisions WHERE team_id = $1 FOR UPDATE")
        .bind(team.0)
        .execute(&mut *other)
        .await
        .unwrap();
    let publishing = tokio::spawn({
        let server = rig.server.clone();
        let set = change_set(
            TeamFunction::Workspace,
            WorkspaceId::new(),
            vec![page(TeamItemId::new(), "one")],
        );
        async move { server.apply_change_set(team, &me(owner), set).await }
    });
    tokio::time::sleep(Duration::from_millis(500)).await;
    let finishing = tokio::spawn({
        let server = rig.server.clone();
        async move { server.finish_transactions().await }
    });
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!finishing.is_finished(), "a transaction is still open");
    other.rollback().await.unwrap();
    assert_eq!(publishing.await.unwrap().unwrap().0, TeamRevision(1));
    tokio::time::timeout(Duration::from_secs(5), finishing)
        .await
        .unwrap()
        .unwrap();
    let refused = rig.server.create_team("Data").await.unwrap_err();
    assert_eq!((refused.code, refused.retryable), ("TSRV_STORE", true));
}

// ---------------------------------------------------------------- RAPI-TS and TS-PG

// RAPI-TS: Happy path — an event reaches only members.
#[tokio::test]
async fn rapi_ts_an_event_reaches_only_members() {
    let rig = rig().await;
    let t1 = rig.server.create_team("Platform").await.unwrap();
    let t2 = rig.server.create_team("Data").await.unwrap();
    let (p1, k1) = join_keyed(&rig, t1, TeamRole::Member).await;
    let (_p2, k2) = join_keyed(&rig, t2, TeamRole::Member).await;
    let mut f1 = feed(&rig, &k1, None).await;
    let mut f2 = feed(&rig, &k2, None).await;
    for _ in 0..5 {
        publish(&rig, t1, p1).await;
    }
    for expected in 1..=5 {
        let got = f1
            .team_event(Duration::from_secs(5))
            .await
            .expect("P1 receives T1's events");
        assert_eq!(got.id, format!("{t1}:{expected}"));
    }
    assert_eq!(
        f2.team_event(Duration::from_millis(1_500)).await,
        None,
        "P2 receives nothing"
    );
}

// RAPI-TS: Edge case — resume per team.
#[tokio::test]
async fn rapi_ts_resume_per_team() {
    let rig = rig().await;
    let t1 = rig.server.create_team("Platform").await.unwrap();
    let (p1, k1) = join_keyed(&rig, t1, TeamRole::Member).await;
    for _ in 0..5 {
        publish(&rig, t1, p1).await;
    }
    let mut f1 = feed(&rig, &k1, Some(&format!("{t1}:3"))).await;
    let ids: Vec<String> = [
        f1.team_event(Duration::from_secs(5)).await,
        f1.team_event(Duration::from_secs(5)).await,
    ]
    .into_iter()
    .map(|f| f.expect("caught up").id)
    .collect();
    assert_eq!(ids, vec![format!("{t1}:4"), format!("{t1}:5")]);
    // Live events follow the catch-up without a repeat.
    publish(&rig, t1, p1).await;
    assert_eq!(
        f1.team_event(Duration::from_secs(5)).await.unwrap().id,
        format!("{t1}:6")
    );
}

// RAPI-TS-4: a team-profile server pairs more than a personal server's 10 desktops.
#[tokio::test]
async fn rapi_ts_a_team_server_pairs_more_than_ten_desktops() {
    let rig = rig().await;
    let team = rig.server.create_team("Platform").await.unwrap();
    for _ in 0..11 {
        join(&rig, team, TeamRole::Reader).await;
    }
    assert_eq!(rig.server.members(team, &setup()).await.unwrap().len(), 11);
}

async fn state_of(rig: &Rig, pairing: DesktopPairingId) -> PairingState {
    rig.remote
        .api
        .list_pairings()
        .await
        .unwrap()
        .into_iter()
        .find(|p| p.desktop_pairing_id == pairing)
        .unwrap()
        .state
}

async fn command_status(rig: &Rig, key: &str) -> u16 {
    command_answer(rig, key).await.0
}

async fn command_answer(rig: &Rig, key: &str) -> (u16, serde_json::Value) {
    let url = rig.remote.url("/v1/approval/list_pending");
    let body = remote::envelope(
        "approval.list_pending",
        rig.remote.backend(),
        serde_json::json!({}),
    );
    remote::post(&url, Some(key), body).await
}

// TS-PG: Happy path — removing a member's only membership ends the pairing.
#[tokio::test]
async fn ts_pg_removing_the_only_membership_ends_the_pairing() {
    let rig = rig().await;
    let team = rig.server.create_team("Platform").await.unwrap();
    join(&rig, team, TeamRole::Owner).await;
    let (p1, key) = join_keyed(&rig, team, TeamRole::Member).await;
    assert_eq!(command_status(&rig, &key).await, 200);
    rig.server.remove(team, &setup(), p1).await.unwrap();
    assert_eq!(rig.server.role_of(team, p1).await.unwrap(), None);
    assert_eq!(state_of(&rig, p1).await, PairingState::Ended);
    let deadline = Instant::now() + Duration::from_millis(2_500);
    while command_status(&rig, &key).await != 401 {
        assert!(
            Instant::now() < deadline,
            "the key was still accepted 2 s after the removal"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let (_, body) = command_answer(&rig, &key).await;
    assert_eq!(body["error"]["code"], "SVC_UNAUTHENTICATED", "{body}");
}

// TS-PG: Edge case — a member of two teams (RAPI-TS-3: that team's events stop within 2 s).
#[tokio::test]
async fn ts_pg_a_member_of_two_teams_stays_paired_and_loses_one_teams_events() {
    let rig = rig().await;
    let t1 = rig.server.create_team("Platform").await.unwrap();
    let t2 = rig.server.create_team("Data").await.unwrap();
    let o1 = join(&rig, t1, TeamRole::Owner).await;
    let o2 = join(&rig, t2, TeamRole::Owner).await;
    let (p1, key) = join_keyed(&rig, t1, TeamRole::Member).await;
    // P1 accepts T2's invitation through the same pairing.
    let invitation = rig
        .server
        .invite(t2, &setup(), TeamRole::Member)
        .await
        .unwrap();
    let pending = sqlx::query_scalar::<_, uuid::Uuid>(
        "SELECT desktop_pairing_id FROM team_core.invitations WHERE id = $1",
    )
    .bind(invitation.invitation_id.0)
    .fetch_one(rig.server.pool())
    .await
    .unwrap();
    assert_eq!(
        rig.server
            .paired(p1, DesktopPairingId(pending), Some("Ana"))
            .await
            .unwrap(),
        Some(t2)
    );
    rig.server.remove(t1, &me(o1), p1).await.unwrap();
    assert_eq!(state_of(&rig, p1).await, PairingState::Paired);
    // Past one membership reload.
    tokio::time::sleep(Duration::from_millis(2_500)).await;
    let mut f = feed(&rig, &key, None).await;
    publish(&rig, t1, o1).await;
    publish(&rig, t2, o2).await;
    let got = f
        .team_event(Duration::from_secs(5))
        .await
        .expect("T2's event");
    assert_eq!(got.id, format!("{t2}:1"));
    assert_eq!(
        f.team_event(Duration::from_millis(1_000)).await,
        None,
        "no event of T1"
    );
    assert_eq!(command_status(&rig, &key).await, 200);
}

// TS-PG: Error path — a failure halfway keeps both. Another transaction holds the pairing's row, so
// the removal stops after deleting the membership and before ending the pairing; it is abandoned there
// (the future is dropped), and its transaction rolls back.
#[tokio::test]
async fn ts_pg_a_removal_that_fails_halfway_keeps_the_member_and_the_pairing() {
    let rig = rig().await;
    let team = rig.server.create_team("Platform").await.unwrap();
    join(&rig, team, TeamRole::Owner).await;
    let (p1, key) = join_keyed(&rig, team, TeamRole::Member).await;
    let pool = rig.server.pool();
    let mut holder = pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM remote_api.desktop_pairings WHERE id = $1 FOR UPDATE")
        .bind(p1.0)
        .execute(&mut *holder)
        .await
        .unwrap();
    let outcome = tokio::time::timeout(
        Duration::from_secs(1),
        rig.server.remove(team, &setup(), p1),
    )
    .await;
    assert!(outcome.is_err(), "the removal waited on the pairing's row");
    holder.rollback().await.unwrap();
    // Wait until the abandoned transaction has released its locks.
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let waiting: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() \
             AND state LIKE 'idle in transaction%'",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        if waiting == 0 || Instant::now() > deadline {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(
        rig.server.role_of(team, p1).await.unwrap(),
        Some(TeamRole::Member)
    );
    assert_eq!(state_of(&rig, p1).await, PairingState::Paired);
    tokio::time::sleep(Duration::from_millis(2_500)).await;
    assert_eq!(command_status(&rig, &key).await, 200);
}
