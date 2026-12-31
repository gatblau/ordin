//! Team servers (ServerConnector.md, amendment *Team servers*): which connected servers carry teams, and
//! the files sent to and fetched from one, against the hand-written loopback stand-in.
#![cfg(feature = "team-workspace")]

mod support;

use std::time::Duration;

use ordin_server_connector::{ConnectorError, FileCallError, ServerConnector};
use ordin_types::domain::server::ServerConnectionState;
use ordin_types::num::Sha256Hex;
use ordin_types::TeamId;
use serde_json::{json, Value};
use support::sse::{Session, SseStandIn, Step};
use support::*;
use tokio_util::sync::CancellationToken;

const TEAM: &str = "0192a1d0-1111-7222-8333-444455556668";
/// `shared bytes`, its digest and its base64url text.
const BYTES: &[u8] = b"shared bytes";
const BYTES_B64: &str = "c2hhcmVkIGJ5dGVz";

fn digest() -> Sha256Hex {
    use sha2::Digest as _;
    let hex: String = sha2::Sha256::digest(BYTES)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    serde_json::from_value(Value::String(hex)).expect("a digest")
}

fn team_id() -> TeamId {
    TeamId::parse(TEAM).expect("team id")
}

fn answer(result: Value) -> Session {
    let body = json!({ "kind": "ok", "request_id": "0192a1d0-1111-7222-8333-444455556669", "result": result });
    Session::status(200, &body.to_string())
}

fn hello(profile: &str) -> Session {
    answer(json!({
        "api_version": { "major": 1, "minor": 0 },
        "backend": BACKEND,
        "backend_name": SERVER_NAME,
        "profile": profile,
        "last_seq": 0,
        "groups": ["service", "team"],
    }))
}

struct Up {
    env: Env,
    stand_in: SseStandIn,
    connector: ServerConnector,
    cancel: CancellationToken,
    _rx: tokio::sync::mpsc::Receiver<ordin_server_connector::ServerEvent>,
}

impl Drop for Up {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

/// A desktop connected to a server that gives `answers` in turn, one for each command.
async fn up(answers: Vec<Session>) -> Up {
    let env = Env::new().await;
    let mut sessions = vec![Session::ok(vec![Step::Hold])];
    sessions.extend(answers);
    let stand_in = SseStandIn::start(sessions).await;
    env.seed(Seed::new(stand_in.port, "connected")).await;
    let connector = env.connector(1.0);
    let (tx, rx) = bridge();
    let cancel = CancellationToken::new();
    connector.start(tx, cancel.clone()).await.expect("start");
    assert!(
        eventually(Duration::from_secs(5), || async {
            !stand_in.events_requests().is_empty()
                && connector.list().await.expect("list")[0].state
                    == ServerConnectionState::Connected
        })
        .await,
        "the server connects"
    );
    Up {
        env,
        stand_in,
        connector,
        cancel,
        _rx: rx,
    }
}

fn commands(up: &Up) -> Vec<String> {
    let seen = up.stand_in.requests();
    seen.into_iter()
        .map(|r| r.path)
        .filter(|p| p != "/v1/events")
        .collect()
}

// spec: ordin-desktop/components/ServerConnector#SC-TS-1
#[tokio::test]
async fn happy_path_a_team_server_lists_its_teams() {
    let up = up(vec![
        hello("team"),
        answer(json!([{
            "team_id": TEAM, "name": "Platform", "role": "member",
            "functions": ["workspace", "memory"], "revision": 4,
        }])),
    ])
    .await;
    let servers = up.connector.team_servers().await.expect("the servers");
    assert_eq!(servers.len(), 1);
    assert_eq!(servers[0].name, SERVER_NAME);
    assert_eq!(servers[0].backend, backend());
    assert_eq!(servers[0].teams.len(), 1);
    assert_eq!(servers[0].teams[0].team_name, "Platform");
    assert_eq!(json!(servers[0].teams[0].role), json!("member"));
    assert_eq!(json!(servers[0].functions), json!(["workspace", "memory"]));
    // Asked once for each connection: the stand-in has no further answer to give.
    let again = up.connector.team_servers().await.expect("the servers");
    assert_eq!(again, servers);
    assert_eq!(commands(&up).len(), 2);
}

// spec: ordin-desktop/components/ServerConnector#SC-TS-1
#[tokio::test]
async fn edge_case_a_personal_server_is_not_a_team_server() {
    let up = up(vec![hello("personal_server")]).await;
    assert_eq!(up.connector.team_servers().await.expect("the servers"), []);
}

// spec: ordin-desktop/components/ServerConnector#SC-TS-2
#[tokio::test]
async fn a_file_is_sent_and_fetched_whole() {
    let up = up(vec![
        answer(json!({})),
        answer(json!({ "bytes_b64": BYTES_B64 })),
    ])
    .await;
    let from = up.env.dir.path().join("from.bin");
    let to = up.env.dir.path().join("to.bin");
    std::fs::write(&from, BYTES).expect("a file");
    up.connector
        .upload(backend(), team_id(), &digest(), &from)
        .await
        .expect("sent");
    up.connector
        .download(backend(), team_id(), &digest(), &to)
        .await
        .expect("fetched");
    assert_eq!(std::fs::read(&to).expect("the file"), BYTES);
    let seen = up.stand_in.requests();
    let sent = seen
        .iter()
        .find(|r| r.path == "/v1/team_sync/put_file")
        .expect("put_file");
    let body: Value = serde_json::from_str(&sent.body).expect("json");
    assert_eq!(
        body["input"],
        json!({ "team_id": TEAM, "sha256": digest(), "bytes_b64": BYTES_B64 })
    );
}

// spec: ordin-desktop/components/ServerConnector#SC-TS-2
#[tokio::test]
async fn error_path_upload_of_a_file_with_the_wrong_hash() {
    let refusal = json!({
        "kind": "error",
        "request_id": "0192a1d0-1111-7222-8333-444455556669",
        "error": { "code": "TSRV_FILE_HASH", "message": "A sentence." },
    });
    let up = up(vec![Session::status(422, &refusal.to_string())]).await;
    let from = up.env.dir.path().join("from.bin");
    std::fs::write(&from, b"other bytes").expect("a file");
    let refused = up
        .connector
        .upload(backend(), team_id(), &digest(), &from)
        .await;
    match refused {
        Err(FileCallError::Refused(e)) => assert_eq!(e.code, "TSRV_FILE_HASH"),
        other => panic!("not refused by the server: {other:?}"),
    }
}

// spec: ordin-desktop/components/ServerConnector#SC-TS-2
#[tokio::test]
async fn a_fetched_file_that_is_not_the_one_asked_for_is_not_kept() {
    let up = up(vec![answer(json!({ "bytes_b64": "b3RoZXI" }))]).await;
    let folder = up.env.dir.path().join("in");
    std::fs::create_dir(&folder).expect("a folder");
    let got = up
        .connector
        .download(backend(), team_id(), &digest(), &folder.join("to.bin"))
        .await;
    assert!(matches!(got, Err(FileCallError::Changed)), "{got:?}");
    assert_eq!(std::fs::read_dir(&folder).expect("the folder").count(), 0);
}

// spec: ordin-desktop/components/ServerConnector#SC-TS-2
#[tokio::test]
async fn a_file_needs_a_known_server_and_must_be_readable() {
    let env = Env::new().await;
    let connector = env.connector(1.0);
    let missing = env.dir.path().join("missing.bin");
    let sent = connector
        .upload(backend(), team_id(), &digest(), &missing)
        .await;
    assert!(matches!(sent, Err(FileCallError::Disk)), "{sent:?}");
    std::fs::write(&missing, BYTES).expect("a file");
    let sent = connector
        .upload(backend(), team_id(), &digest(), &missing)
        .await;
    assert!(
        matches!(
            sent,
            Err(FileCallError::Connector(ConnectorError::UnknownServer))
        ),
        "{sent:?}"
    );
}
