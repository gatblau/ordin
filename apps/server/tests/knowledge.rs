//! A team's knowledge sources end to end (TeamKnowledgeServer.md TKN-BD-1, TKN-BD-6 to TKN-BD-8): the
//! real program on `postgres:18.6`, reached by real desktop Server Connectors over HTTPS. Reading a
//! source is the crate's own suite, which has stand-ins for the sources.
#![cfg(feature = "team-profile")]

#[path = "../../desktop/src/hosts_team_server.rs"]
#[allow(dead_code)]
mod hosts_team_server;
#[path = "../../../crates/ordin-remote-api/tests/support/mod.rs"]
mod remote;
mod support;
#[path = "support/team.rs"]
mod team;

use std::io::Write as _;
use std::process::{Output, Stdio};
use std::time::Duration;

use hosts_team_server::TeamQuestions;
use ordin_knowledge_query_client::TeamServersToAsk as _;
use serde_json::{json, Value};
use team::{Member, Site};

const TOKEN: &str = "stand-in-token-for-docs";

/// `ordin-server setup source-credential add …` with the token on standard input.
fn add_credential(site: &Site, name: &str, host: &str, token: &str) -> Output {
    let args = [
        "setup",
        "source-credential",
        "add",
        name,
        "--kind",
        "git",
        "--host",
        host,
    ];
    let mut child = support::program(&site.data, &args, &site.vars())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, "{token}").unwrap();
    drop(stdin);
    child.wait_with_output().unwrap()
}

fn question(words: &str) -> String {
    json!({
        "request_id": uuid::Uuid::now_v7(),
        "query": words,
        "limit": 5,
        "hop_budget": 1,
        "visited": [],
        "deadline_ms": 900,
        "more_until_ms": 4_000,
    })
    .to_string()
}

async fn asked(member: &Member, team: ordin_types::TeamId) -> reqwest::Response {
    member
        .desktop
        .connector
        .ask_knowledge(
            member.backend,
            team,
            question("how do we deploy"),
            Duration::from_secs(6),
        )
        .await
        .expect("a response")
}

// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-1
#[tokio::test(flavor = "multi_thread")]
async fn a_credential_is_added_named_and_deleted_and_never_shown() {
    let site = Site::started(&["Platform"]).await;
    let added = add_credential(&site, "docs", "git.example.org", TOKEN);
    assert_eq!(added.status.code(), Some(0), "{}", support::stderr(&added));
    assert!(!team::stdout(&added).contains(TOKEN));
    let listed = site.setup(&["source-credential", "list"]);
    assert_eq!(listed, ["docs: git, git.example.org"]);

    // A name that could not be a secret's, and no token at all.
    for (name, token) in [("Docs/..", TOKEN), ("empty", "")] {
        let refused = add_credential(&site, name, "git.example.org", token);
        assert_ne!(refused.status.code(), Some(0), "{name}");
        assert!(support::stderr(&refused).contains("SVC_INPUT_INVALID"));
    }

    // It is for its own host only: an owner cannot have it sent to an address of theirs.
    let owner = Member::paired(&site.invite("Platform", "owner")).await;
    let elsewhere = json!({
        "team_id": site.team_id("Platform").await,
        "source": { "kind": "git", "url": "https://git.attacker.example/a.git", "branch": "main" },
        "readable_by_every_member": true,
        "credential": "docs",
    });
    let refused = owner.call("team_knowledge.add_source", elsewhere).await;
    assert_eq!(refused.unwrap_err(), "TKN_SOURCE_INVALID");

    site.setup(&["source-credential", "remove", "docs"]);
    assert_eq!(site.setup(&["source-credential", "list"]).len(), 1);
    assert!(!site.setup(&["source-credential", "list"])[0].contains("git.example.org"));
}

// Scenario: Error path — an address on the server itself; Error path — pairing-only team adds a
// per-person source.
#[tokio::test(flavor = "multi_thread")]
async fn sources_are_the_owners_to_add_and_everyones_to_see() {
    let site = Site::started(&["Platform"]).await;
    let team = site.team_id("Platform").await;
    let owner = Member::paired(&site.invite("Platform", "owner")).await;
    let reader = Member::paired(&site.invite("Platform", "reader")).await;
    let add = |url: &str, readable: bool| {
        json!({
            "team_id": team,
            "source": { "kind": "git", "url": url, "branch": "main" },
            "readable_by_every_member": readable,
        })
    };
    let fine = "https://git.example.org/platform-docs.git";
    for (who, input, code) in [
        (
            &owner,
            add("https://127.0.0.1/repo.git", true),
            "TKN_SOURCE_INVALID",
        ),
        (&owner, add(fine, false), "TKN_SOURCE_NEEDS_PER_PERSON"),
        (&reader, add(fine, true), "TSRV_ROLE_REFUSED"),
    ] {
        let refused = who.call("team_knowledge.add_source", input).await;
        assert_eq!(refused.unwrap_err(), code);
    }
    let of_team = json!({ "team_id": team });
    let none = reader.call("team_knowledge.sources", of_team.clone()).await;
    assert_eq!(none.unwrap(), json!([]));

    // A name no test network resolves cannot be added; the row is written as the function writes it.
    let mut conn = <sqlx::PgConnection as sqlx::Connection>::connect(&site.url)
        .await
        .unwrap();
    let id = ordin_types::KnowledgeSourceId::new();
    sqlx::query(
        "INSERT INTO team_knowledge.sources \
         (team_id, id, spec, source_key, branch, readable_by_every_member, stated_by, stated_at, \
          state) \
         VALUES ($1, $2, $3, 'git.example.org/platform-docs', 'main', TRUE, 'Ana', now(), 'ready')",
    )
    .bind(team.0)
    .bind(id.0)
    .bind(json!({ "kind": "git", "url": fine, "branch": "main" }))
    .execute(&mut conn)
    .await
    .unwrap();
    let seen = reader.call("team_knowledge.sources", of_team.clone()).await;
    let seen = seen.unwrap();
    assert_eq!(seen[0]["stated_by"], "Ana", "{seen}");
    assert_eq!(seen[0]["readable_by_every_member"], true, "{seen}");

    // TKN-BD-8: whoever invites is told first what the new member may read.
    let lines = site.setup(&["team", "invite", "Platform", "--role", "reader"]);
    assert_eq!(lines.len(), 4, "{lines:?}");
    assert_eq!(lines[1], format!("  {fine} (main)"));

    let nightly = json!({ "team_id": team, "on": true });
    let refused = reader
        .call("team_knowledge.set_nightly_check", nightly.clone())
        .await;
    assert_eq!(refused.unwrap_err(), "TSRV_ROLE_REFUSED");
    let on = owner
        .call("team_knowledge.set_nightly_check", nightly)
        .await;
    on.unwrap();

    let gone = json!({ "team_id": team, "source_id": id });
    let removed = owner
        .call("team_knowledge.remove_source", gone.clone())
        .await;
    removed.unwrap();
    let again = owner.call("team_knowledge.remove_source", gone).await;
    assert_eq!(again.unwrap_err(), "TKN_SOURCE_UNKNOWN");
}

// Scenario: Error path — a removed member is refused; and the switch of the function.
// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-7
#[tokio::test(flavor = "multi_thread")]
async fn a_question_is_answered_to_members_only() {
    let site = Site::started(&["Platform", "Data"]).await;
    let (team, other) = (site.team_id("Platform").await, site.team_id("Data").await);
    let member = Member::paired(&site.invite("Platform", "reader")).await;

    let answer = asked(&member, team).await;
    assert_eq!(answer.status(), 200);
    let kind = answer.headers()["content-type"].to_str().unwrap();
    assert!(kind.starts_with("text/event-stream"), "{kind}");
    let text = answer.text().await.unwrap();
    let names: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix("event: "))
        .collect();
    assert_eq!(names, ["result", "done"], "{text}");
    let data = text.lines().find_map(|l| l.strip_prefix("data: ")).unwrap();
    let result: Value = serde_json::from_str(data).unwrap();
    assert_eq!(result["hits"], json!([]), "{result}");

    async fn refusal(answer: reqwest::Response) -> (u16, String) {
        let status = answer.status().as_u16();
        let body: Value = answer.json().await.unwrap();
        (status, body["error"]["code"].as_str().unwrap().to_owned())
    }
    let not_mine = refusal(asked(&member, other).await).await;
    assert_eq!(not_mine, (403, "TSRV_NOT_A_MEMBER".to_owned()));

    site.setup(&["functions", "off", "knowledge"]);
    let off = refusal(asked(&member, team).await).await;
    assert_eq!(off, (409, "TSRV_FUNCTION_OFF".to_owned()));
    site.setup(&["functions", "on", "knowledge"]);
    assert_eq!(asked(&member, team).await.status(), 200);
}

// Scenario: Happy path — a desktop asks its team server. The desktop's own way to it, and a real answer.
// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-17
#[tokio::test(flavor = "multi_thread")]
async fn a_desktop_asks_its_team_server() {
    let site = Site::started(&["Platform"]).await;
    let team = site.team_id("Platform").await;
    let member = Member::paired(&site.invite("Platform", "reader")).await;
    // The rows as a read of the source writes them: no test network has the source itself.
    let mut conn = <sqlx::PgConnection as sqlx::Connection>::connect(&site.url)
        .await
        .unwrap();
    let source = ordin_types::KnowledgeSourceId::new();
    let spec =
        json!({ "kind": "git", "url": "https://git.example.org/docs.git", "branch": "main" });
    for sql in [
        "INSERT INTO team_knowledge.sources (team_id, id, spec, source_key, branch, \
         readable_by_every_member, stated_by, stated_at, state, last_head, last_read_at) \
         VALUES ($1, $2, $3, 'git.example.org/docs', 'main', TRUE, 'Ana', now(), 'ready', 'abc', now())",
        "INSERT INTO team_knowledge.documents (team_id, source_id, path, version, left_out, title, kind, status) \
         SELECT $1, $2, 'deploy.md', 'v1', FALSE, 'Deploying', 'page', 'stable' WHERE $3::jsonb IS NOT NULL",
        "INSERT INTO team_knowledge.passages (team_id, source_id, path, n, heading, body, words) \
         SELECT $1, $2, 'deploy.md', 0, 'Deploying', 'We deploy on Tuesdays.', \
         to_tsvector('english', 'We deploy on Tuesdays.') WHERE $3::jsonb IS NOT NULL",
    ] {
        sqlx::query(sql)
            .bind(team.0)
            .bind(source.0)
            .bind(&spec)
            .execute(&mut conn)
            .await
            .unwrap();
    }

    let questions = TeamQuestions(member.desktop.connector.clone());
    let teams = questions.teams().await;
    assert_eq!(teams.len(), 1);
    assert_eq!(
        (teams[0].team_id, teams[0].name.as_str()),
        (team, "Platform")
    );
    let within = Duration::from_secs(6);
    let answer = questions
        .ask(&teams[0], question("when do we deploy"), within)
        .await
        .expect("a response");
    let text = answer.text().await.unwrap();
    let data = text.lines().find_map(|l| l.strip_prefix("data: ")).unwrap();
    let result: Value = serde_json::from_str(data).unwrap();
    assert_eq!(result["hits"].as_array().unwrap().len(), 1, "{result}");
    assert_eq!(result["hits"][0]["path"], "deploy.md", "{result}");

    // A server that no longer offers knowledge is not asked once the desktop knows it.
    site.setup(&["functions", "off", "knowledge"]);
    let off = questions
        .ask(&teams[0], question("when do we deploy"), within)
        .await
        .expect("a response");
    assert_eq!(off.status(), 409);
    assert!(questions.teams().await.is_empty());
}
