//! The team profile end to end (OrdinServer.md SRV-TS-1; TeamServer.md *Acceptance Criteria*): the
//! real program on `postgres:18.6`, set up with its own setup commands and reached by real desktop
//! Server Connectors over HTTPS.
#![cfg(feature = "team-profile")]

#[path = "../../../crates/ordin-remote-api/tests/support/mod.rs"]
mod remote;
mod support;
#[path = "support/team.rs"]
mod team;

use base64::Engine as _;
use ordin_types::WorkspaceId;
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::Connection as _;
use std::time::Duration;
use team::{publish, Member, Site};

// Behavioural check: two paired connectors see each other's publish within 5 s.
#[tokio::test(flavor = "multi_thread")]
async fn two_members_see_each_others_publish() {
    let server = Site::started(&["Platform"]).await;
    let team = server.team_id("Platform").await;
    let mut a = Member::paired(&server.invite("Platform", "owner")).await;
    let mut b = Member::paired(&server.invite("Platform", "member")).await;

    let mine = b.call("team.mine", json!({})).await.unwrap();
    assert_eq!(mine[0]["name"], "Platform", "{mine}");
    assert_eq!(mine[0]["role"], "member", "{mine}");

    assert_eq!(a.publish(team, "one").await, 1);
    assert_eq!(b.team_revision().await, (team, 1));
    assert_eq!(a.team_revision().await, (team, 1));
    assert_eq!(b.publish(team, "two").await, 2);
    assert_eq!(a.team_revision().await, (team, 2));

    // A file goes up from one and comes down to the other.
    let bytes = b"minutes of the review";
    let sha: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);
    a.call(
        "team_sync.put_file",
        json!({ "team_id": team, "sha256": sha, "bytes_b64": b64 }),
    )
    .await
    .unwrap();
    let file = b
        .call(
            "team_sync.get_file",
            json!({ "team_id": team, "sha256": sha }),
        )
        .await
        .unwrap();
    assert_eq!(file["bytes_b64"], json!(b64));

    // Only an owner invites; the owner's invitation is a line a third desktop pairs with.
    let invite = json!({ "team_id": team, "role": "reader" });
    let refused = b.call("team.invite", invite.clone()).await;
    assert_eq!(refused.unwrap_err(), "TSRV_ROLE_REFUSED");
    let invited = a.call("team.invite", invite).await.unwrap();
    let c = Member::paired(invited["pairing_line"].as_str().unwrap()).await;
    let refused = c.call("team_sync.publish", publish(team, "three")).await;
    assert_eq!(refused.unwrap_err(), "TSRV_ROLE_REFUSED");
    let members = a
        .call("team.members", json!({ "team_id": team }))
        .await
        .unwrap();
    assert_eq!(members.as_array().unwrap().len(), 3, "{members}");

    // A command of a group this backend does not answer.
    let other = a.call("workspaces.list", json!({})).await;
    assert_eq!(other.unwrap_err(), "SVC_NOT_IN_THIS_VERSION");
}

// Scenario Outline: Two teams are separated for every function (the commands of this phase).
#[tokio::test(flavor = "multi_thread")]
async fn two_teams_are_separated() {
    let server = Site::started(&["Platform", "Data"]).await;
    let (platform, data) = (
        server.team_id("Platform").await,
        server.team_id("Data").await,
    );
    let member = Member::paired(&server.invite("Data", "owner")).await;
    for (command, input) in [
        ("team_sync.pull", json!({ "team_id": platform, "since": 0 })),
        ("team_sync.publish", publish(platform, "one")),
        (
            "team_memory.search",
            json!({ "team_id": platform, "workspace_id": WorkspaceId::new(), "query": "releases", "limit": 10 }),
        ),
        (
            "register_shared.read",
            json!({ "team_id": platform, "request": { "search": { "tier": "shared", "limit": 10 } } }),
        ),
    ] {
        let answer = member.call(command, input).await;
        assert_eq!(answer.unwrap_err(), "TSRV_NOT_A_MEMBER", "{command}");
    }
    // The same desktop's own team answers.
    let own = json!({ "team_id": data, "since": 0 });
    assert_eq!(
        member.call("team_sync.pull", own).await.unwrap()["items"],
        json!([])
    );
}

// Scenario: Live feed and catch-up; and the orderly stop with members connected.
#[tokio::test(flavor = "multi_thread")]
async fn live_feed_and_catch_up() {
    let mut server = Site::started(&["Platform"]).await;
    let team = server.team_id("Platform").await;
    let a = Member::paired(&server.invite("Platform", "owner")).await;
    let mut b = Member::paired(&server.invite("Platform", "member")).await;
    for revision in 1..=10 {
        assert_eq!(a.publish(team, &format!("page {revision}")).await, revision);
        assert_eq!(b.team_revision().await, (team, revision));
    }
    b.close();
    for revision in 11..=14 {
        assert_eq!(a.publish(team, &format!("page {revision}")).await, revision);
    }
    b.reopen().await;
    let since = json!({ "team_id": team, "since": 10 });
    let page = b.call("team_sync.pull", since).await.unwrap();
    let mut got: Vec<(i64, String)> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            (
                item["revision"].as_i64().unwrap(),
                item["content"]["title"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    got.sort();
    let want: Vec<_> = (11..=14).map(|r| (r, format!("page {r}"))).collect();
    assert_eq!(got, want);

    // Live again after the reconnection.
    assert_eq!(a.publish(team, "page 15").await, 15);
    assert_eq!(b.team_revision().await, (team, 15));

    // SIGTERM with two open streams: within the bounds, and clean.
    server.stop();
    assert!(server.data.join("run/clean-stop").is_file());
}

/// The Transfer budget, which both commands of a file have.
const TRANSFER: Duration = Duration::from_secs(60);

// TS-WR-1: the largest file goes up from one member and comes down to another; one byte more is
// refused by the Team Server, not by the wire.
// spec: ordin-desktop/components/TeamServer#TS-WR-1
#[tokio::test(flavor = "multi_thread")]
async fn the_largest_file_goes_up_and_comes_down() {
    let server = Site::started(&["Platform"]).await;
    let team = server.team_id("Platform").await;
    let a = Member::paired(&server.invite("Platform", "owner")).await;
    let b = Member::paired(&server.invite("Platform", "member")).await;
    let engine = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    // Bytes that do not repeat within a block, so a lost or moved part changes the file.
    let mut bytes: Vec<u8> = (0..ordin_service_api::MAX_TEAM_FILE_BYTES as u32 / 4)
        .flat_map(|n| n.wrapping_mul(2_654_435_761).to_le_bytes())
        .collect();
    assert_eq!(bytes.len(), 50 * 1024 * 1024);
    let put = |bytes: &[u8]| {
        let sha = format!("{:x}", Sha256::digest(bytes));
        let input = json!({ "team_id": team, "sha256": sha, "bytes_b64": engine.encode(bytes) });
        (sha, input)
    };
    let (sha, input) = put(&bytes);
    a.ask("team_sync.put_file", input, TRANSFER).await.unwrap();
    let wanted = json!({ "team_id": team, "sha256": sha });
    let file = b.ask("team_sync.get_file", wanted, TRANSFER).await.unwrap();
    let got = engine.decode(file["bytes_b64"].as_str().unwrap()).unwrap();
    assert!(got == bytes, "the file came down changed");

    bytes.push(0);
    let (_, input) = put(&bytes);
    let refused = a.ask("team_sync.put_file", input, TRANSFER).await;
    assert_eq!(refused.unwrap_err()["code"], "TSRV_FILE_TOO_LARGE");
}

/// A change set of one page for each title, each with `size` bytes of text.
fn pages(team: ordin_types::TeamId, titles: &[&str], size: usize) -> serde_json::Value {
    let mut input = publish(team, titles[0]);
    let changes: Vec<_> = titles
        .iter()
        .map(|title| {
            json!({
                "item_id": ordin_types::TeamItemId::new(),
                "item_kind": "knowledge_page",
                "content": { "title": title, "body": "x".repeat(size) },
            })
        })
        .collect();
    input["change_set"]["changes"] = json!(changes);
    input
}

// TS-WR-2: every page of the largest items fits the connector's reply, and none is left out.
// spec: ordin-desktop/components/TeamServer#TS-WR-2
#[tokio::test(flavor = "multi_thread")]
async fn pages_of_the_largest_items_reach_the_other_member() {
    const MIB: usize = 1024 * 1024;
    let server = Site::started(&["Platform"]).await;
    let team = server.team_id("Platform").await;
    let a = Member::paired(&server.invite("Platform", "owner")).await;
    let b = Member::paired(&server.invite("Platform", "member")).await;
    // One item as large as a change set may bring, then three that fit a page two at a time.
    for change_set in [
        pages(team, &["largest"], 8 * MIB - 1024),
        pages(team, &["one", "two"], 3 * MIB),
        pages(team, &["three"], 3 * MIB),
    ] {
        a.ask("team_sync.publish", change_set, TRANSFER)
            .await
            .unwrap();
    }
    let mut got: Vec<Vec<String>> = Vec::new();
    let mut cursor = serde_json::Value::Null;
    loop {
        let mut input = json!({ "team_id": team, "since": 0 });
        if !cursor.is_null() {
            input["cursor"] = cursor.take();
        }
        let mut page = b.ask("team_sync.pull", input, TRANSFER).await.unwrap();
        assert_eq!(page["revision"], 3);
        let titles = page["items"].as_array().unwrap().iter();
        got.push(
            titles
                .map(|item| item["content"]["title"].as_str().unwrap().to_owned())
                .collect(),
        );
        cursor = page["next"].take();
        if cursor.is_null() {
            break;
        }
    }
    assert_eq!(got.iter().map(Vec::len).collect::<Vec<_>>(), [1, 2, 1]);
    let mut all = got.concat();
    all.sort();
    assert_eq!(all, ["largest", "one", "three", "two"]);
}

// TS-WR-3: a refusal's details reach the desktop.
// spec: ordin-desktop/components/TeamServer#TS-WR-3
#[tokio::test(flavor = "multi_thread")]
async fn a_refusal_says_where_a_workspace_went_and_what_is_still_held() {
    let server = Site::started(&["Platform"]).await;
    let team = server.team_id("Platform").await;
    let a = Member::paired(&server.invite("Platform", "owner")).await;
    let ask = |command: &'static str, input| a.ask(command, input, Duration::from_secs(20));

    let moving = publish(team, "one");
    ask("team_sync.publish", moving.clone()).await.unwrap();
    let to = "https://git.example.org/platform/design";
    let workspace = &moving["change_set"]["workspace_id"];
    let moved = json!({ "team_id": team, "workspace_id": workspace, "to": to });
    ask("team_sync.mark_moved", moved).await.unwrap();
    let refused = ask("team_sync.publish", moving).await.unwrap_err();
    assert_eq!(refused["code"], "TSRV_WORKSPACE_MOVED");
    assert_eq!(refused["moved_to"], to);
    assert!(refused.get("oldest").is_none(), "{refused}");

    // The activity up to revision 3 is past its days.
    for revision in 2..=5 {
        assert_eq!(a.publish(team, &format!("page {revision}")).await, revision);
    }
    let mut conn = sqlx::PgConnection::connect(&server.url).await.unwrap();
    sqlx::query("DELETE FROM team_core.activity WHERE revision <= 3")
        .execute(&mut conn)
        .await
        .unwrap();
    conn.close().await.unwrap();
    let old = json!({ "team_id": team, "since": 1 });
    let refused = ask("team_sync.pull", old).await.unwrap_err();
    assert_eq!(refused["code"], "TSRV_PULL_TOO_OLD");
    assert_eq!(refused["oldest"], 4);

    let sha = "a".repeat(64);
    let missing = json!({ "team_id": team, "sha256": sha });
    let refused = ask("team_sync.get_file", missing).await.unwrap_err();
    assert_eq!(refused["code"], "TSRV_FILE_MISSING");
    assert_eq!(refused["sha256"], sha);
}
