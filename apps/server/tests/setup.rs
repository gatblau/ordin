//! The team profile's setup commands, backup and restore (OrdinServer.md SRV-TS-2, TeamServer.md
//! Internal Logic 12), run as processes by an unprivileged user on `postgres:18.6`, with real desktop
//! Server Connectors as the members. Backup and restore run the real `pg_dump`, `pg_restore` and `psql`.
#![cfg(feature = "team-profile")]

#[path = "../../../crates/ordin-remote-api/tests/support/mod.rs"]
mod remote;
mod support;
#[path = "support/team.rs"]
mod team;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use base64::Engine as _;
use ordin_server_connector::ServerEvent;
use ordin_types::WorkspaceId;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::Connection as _;
use team::{files_ending, publish, Member, Site};

const NOT_SET_UP: &str = "error[SERVER_NOT_SET_UP]: Run ordin-server setup first.";

// Scenario: Happy path — set up without administrator rights; and the behavioural check: the line
// `setup team invite` prints is one a desktop pairs with.
// spec: ordin-desktop/components/OrdinServer#SRV-TS-2
#[tokio::test(flavor = "multi_thread")]
async fn set_up_without_administrator_rights() {
    assert!(
        !nix::unistd::geteuid().is_root(),
        "this journey is an unprivileged user's; run the tests as one"
    );
    let mut site = Site::new().await;
    // Nothing works before the profile is chosen.
    assert_eq!(site.refused(&["team", "list"]), NOT_SET_UP);
    let lines = site.setup(&["profile", "team"]);
    assert_eq!(lines.len(), 1);
    assert!(
        lines[0].contains("`ordin-server setup listen`"),
        "{lines:?}"
    );
    let immutable = "error[SERVER_PROFILE_IMMUTABLE]: The profile is fixed for this installation.";
    assert_eq!(site.refused(&["profile", "team"]), immutable);

    assert_eq!(site.setup(&["team", "list"]), ["There are no teams yet."]);
    site.setup(&["team", "create", "Platform"]);
    assert_eq!(
        site.refused(&["team", "create", " Platform "]),
        "error[SVC_INPUT_INVALID]: There is already a team called \"Platform\"."
    );
    // No address yet, so no line a desktop could use.
    let invite = ["team", "invite", "Platform", "--role", "member"];
    let not_listening = "error[SERVER_LISTENING_NOT_SET]: Run ordin-server setup listen first.";
    assert_eq!(site.refused(&invite), not_listening);
    site.listen();

    // With no server running the invitation is made in-process, and holds once the server starts.
    let owner = site.invite("Platform", "owner");
    site.start();
    assert_eq!(site.refused(&["profile", "team"]), immutable);
    let a = Member::paired(&owner).await;
    // With the server running it goes through the control socket.
    let lines = site.setup(&invite);
    assert!(lines[0].contains("“Platform”"), "{lines:?}");
    assert!(!lines.concat().contains('\u{2068}'), "{lines:?}");
    let b = Member::paired(&lines[1]).await;
    let mine = b.call("team.mine", json!({})).await.unwrap();
    assert_eq!(
        (&mine[0]["name"], &mine[0]["role"]),
        (&json!("Platform"), &json!("member"))
    );
    let mine = a.call("team.mine", json!({})).await.unwrap();
    assert_eq!(mine[0]["role"], "owner");
}

// Scenario: Edge case — no database configured, for `start` and for every setup command.
// spec: ordin-desktop/components/TeamServer#TSRV_DATABASE_NOT_SET
#[test]
fn no_database_configured() {
    let data = support::data_root();
    for args in [
        &["start"][..],
        &["setup", "profile", "team"],
        &["setup", "team", "list"],
        &["setup", "backup"],
        &["setup", "restore", "/none.dump"],
    ] {
        // A build with the personal profile starts on its own store instead.
        if args == ["start"] && cfg!(feature = "personal-profile") {
            continue;
        }
        let out = support::run(&data, args, &[]);
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        let said = support::stderr(&out);
        assert!(
            said.starts_with("error[TSRV_DATABASE_NOT_SET]: "),
            "{args:?}: {said}"
        );
    }
    assert!(!data.join("ordin.db").exists());
}

// `setup listen`: the refusals, a running server listening at once, and `--off`.
// spec: ordin-desktop/components/OrdinServer#SERVER_LISTEN_ADDRESS_REFUSED
#[tokio::test(flavor = "multi_thread")]
async fn listening_is_checked_and_reaches_a_running_server() {
    let mut site = Site::new().await;
    site.setup(&["profile", "team"]);
    let (certificate, key) = site.pem_files();
    let (certificate, key) = (certificate.to_str().unwrap(), key.to_str().unwrap());
    let listen = |address: &str, port: &str, certificate: &str| {
        let args = ["listen", "--address", address, "--port", port];
        site.refused(&[&args[..], &["--certificate", certificate, "--key", key]].concat())
    };
    assert_eq!(
        listen("203.0.113.7", "8443", certificate),
        "error[SERVER_LISTEN_ADDRESS_REFUSED]: Only a loopback or private address can be used."
    );
    for port in ["443", "70000"] {
        assert_eq!(
            listen("127.0.0.1", port, certificate),
            "error[SERVER_PORT_INVALID]: Choose a port from 1025 to 65535."
        );
    }
    for file in ["/none.pem", key] {
        let said = listen("127.0.0.1", "8443", file);
        assert!(
            said.starts_with("error[RAPI_TLS_MATERIAL_INVALID]: "),
            "{said}"
        );
    }
    let usage = site.run(&["setup", "listen", "--address", "127.0.0.1"]);
    assert_eq!(usage.status.code(), Some(2));

    site.start();
    let port = site.listen();
    assert!(remote::accepts(port, Duration::from_secs(2)).await);
    site.setup(&["listen", "--off"]);
    let deadline = Instant::now() + Duration::from_secs(5);
    while remote::accepts(port, Duration::ZERO).await {
        assert!(Instant::now() < deadline, "still listening");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    // The key never reaches the log.
    for log in files_ending(&site.data.join("logs"), "") {
        assert!(!std::fs::read_to_string(log)
            .unwrap()
            .contains("PRIVATE KEY"));
    }
}

// Roles, removal and the names that do not single a computer out.
// spec: ordin-desktop/components/TeamServer#TS-PG-3
#[tokio::test(flavor = "multi_thread")]
async fn roles_and_removal() {
    let site = Site::started(&["Platform"]).await;
    let a = Member::paired(&site.invite("Platform", "owner")).await;
    let name = remote::COMPUTER;
    let listed = [String::from("Platform"), format!("  {name}: owner")];
    assert_eq!(site.setup(&["team", "list"]), listed);

    let last = site.refused(&["team", "set-role", "Platform", name, "reader"]);
    assert!(last.starts_with("error[TSRV_LAST_OWNER]: "), "{last}");
    let last = site.refused(&["team", "remove", "Platform", name]);
    assert!(last.starts_with("error[TSRV_LAST_OWNER]: "), "{last}");
    assert_eq!(
        site.refused(&["team", "remove", "Platform", "Nobody's"]),
        "error[TSRV_NOT_A_MEMBER]: No computer called \"Nobody's\" is in \"Platform\"."
    );
    assert_eq!(
        site.refused(&["team", "remove", "Data", name]),
        "error[TSRV_NOT_A_MEMBER]: There is no team called \"Data\"."
    );

    // Two computers of one name: the person is asked to end it from that computer.
    let b = Member::paired(&site.invite("Platform", "reader")).await;
    let said = site.refused(&["team", "remove", "Platform", name]);
    assert!(
        said.starts_with("error[SERVER_PAIRING_NAME_AMBIGUOUS]: "),
        "{said}"
    );

    // One of each name again: the role changes, then the member goes and the key with it.
    rename(&site, "reader", "Ben's laptop").await;
    site.setup(&["team", "set-role", "Platform", "Ben's laptop", "member"]);
    let team = site.team_id("Platform").await;
    assert_eq!(b.publish(team, "one").await, 1);
    site.setup(&["team", "remove", "Platform", "Ben's laptop"]);
    let members = a
        .call("team.members", json!({ "team_id": team }))
        .await
        .unwrap();
    assert_eq!(members.as_array().unwrap().len(), 1, "{members}");
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let views = b.desktop.connector.list().await.unwrap();
        if serde_json::to_value(views[0].state).unwrap() != json!("connected") {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the removed computer is still connected"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Gives the team's one member of `role` another computer name; every test desktop has the same.
async fn rename(site: &Site, role: &str, name: &str) {
    use sqlx::Connection as _;
    let mut conn = sqlx::PgConnection::connect(&site.url).await.unwrap();
    // The name is the pairing record's (TeamServer.md TS-WR-8).
    let done = sqlx::query(
        "UPDATE remote_api.desktop_pairings SET computer_name = $1 WHERE id IN \
         (SELECT desktop_pairing_id FROM team_core.memberships WHERE role = $2)",
    )
    .bind(name)
    .bind(role)
    .execute(&mut conn)
    .await
    .unwrap();
    assert_eq!(done.rows_affected(), 1);
    conn.close().await.unwrap();
}

// Scenario: Error path — a function switched off, for each of the three functions while the server runs.
// spec: ordin-desktop/components/TeamServer#TSRV_FUNCTION_OFF
#[tokio::test(flavor = "multi_thread")]
async fn a_function_switched_off() {
    let site = Site::started(&["Platform"]).await;
    let team = site.team_id("Platform").await;
    let a = Member::paired(&site.invite("Platform", "owner")).await;
    let search =
        json!({ "team_id": team, "workspace_id": WorkspaceId::new(), "query": "x", "limit": 5 });

    site.setup(&["functions", "off", "workspace"]);
    site.setup(&["functions", "off", "memory"]);
    site.setup(&["functions", "off", "register"]);
    site.setup(&["functions", "off", "knowledge"]);
    let answer = a.call("team_sync.publish", publish(team, "one")).await;
    assert_eq!(answer.unwrap_err(), "TSRV_FUNCTION_OFF");
    let answer = a.call("team_memory.search", search.clone()).await;
    assert_eq!(answer.unwrap_err(), "TSRV_FUNCTION_OFF");
    let read =
        json!({ "team_id": team, "request": { "search": { "tier": "shared", "limit": 0 } } });
    let answer = a.call("register_shared.read", read.clone()).await;
    assert_eq!(answer.unwrap_err(), "TSRV_FUNCTION_OFF");
    let mine = a.call("team.mine", json!({})).await.unwrap();
    assert_eq!(mine[0]["functions"], json!([]));

    site.setup(&["functions", "on", "workspace"]);
    site.setup(&["functions", "on", "memory"]);
    assert_eq!(a.publish(team, "one").await, 1);
    assert_eq!(
        a.call("team_memory.search", search).await.unwrap(),
        json!([])
    );
    site.setup(&["functions", "on", "register"]);
    let answer = a.call("register_shared.read", read).await.unwrap();
    assert_eq!(answer["tier"], "shared");
}

async fn whole(member: &Member, team: ordin_types::TeamId) -> Value {
    let everything = json!({ "team_id": team, "since": 0 });
    member.call("team_sync.pull", everything).await.unwrap()
}

// Scenario: Restore reproduces revision T.
#[tokio::test(flavor = "multi_thread")]
async fn restore_reproduces_revision_t() {
    let mut site = Site::started(&["Platform"]).await;
    let team = site.team_id("Platform").await;
    let mut a = Member::paired(&site.invite("Platform", "owner")).await;
    for revision in 1..=20 {
        assert_eq!(a.publish(team, &format!("page {revision}")).await, revision);
    }
    let bytes = b"minutes of the review";
    let sha: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);
    let file = json!({ "team_id": team, "sha256": sha, "bytes_b64": b64 });
    a.call("team_sync.put_file", file).await.unwrap();
    let at_20 = whole(&a, team).await;
    assert_eq!(at_20["revision"], 20);

    // The backup is made while the server runs.
    let lines = site.setup(&["backup"]);
    let backups = site.data.join("team-backups");
    let dumps = files_ending(&backups, ".dump");
    assert_eq!(dumps.len(), 1, "{dumps:?}");
    let dump = dumps[0].to_str().unwrap();
    assert_eq!(lines, [format!("Backup written: {dump}")]);
    assert!(dump.ends_with("Z-r20.dump"), "{dump}");
    assert_eq!(files_ending(&backups, "").len(), 2);
    assert!(std::fs::read(dump).unwrap().starts_with(b"PGDMP"));
    for file in files_ending(&backups, "") {
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{file:?}");
    }

    for revision in 21..=25 {
        assert_eq!(a.publish(team, &format!("page {revision}")).await, revision);
    }
    assert_eq!(
        site.refused(&["restore", dump]),
        "error[SERVER_ALREADY_RUNNING]: An ordin server already runs on this data directory."
    );
    assert_eq!(whole(&a, team).await["revision"], 25);

    site.stop();
    // The shared files are lost with the rest.
    std::fs::remove_dir_all(site.data.join("team-files")).unwrap();
    site.setup(&["restore", dump]);
    // Everything the desktop was sent before the restore.
    while a.events.try_recv().is_ok() {}
    site.start();

    // The desktop stayed open: it comes back by itself, is told to load everything again, and does.
    let until = tokio::time::Instant::now() + Duration::from_secs(60);
    loop {
        let event = tokio::time::timeout_at(until, a.events.recv())
            .await
            .expect("no reset after the restore")
            .expect("the stream ended");
        if matches!(event, ServerEvent::Reset { .. }) {
            break;
        }
    }
    a.connected().await;
    assert_eq!(whole(&a, team).await, at_20);
    let file = json!({ "team_id": team, "sha256": sha });
    assert_eq!(
        a.call("team_sync.get_file", file).await.unwrap()["bytes_b64"],
        json!(b64)
    );
    assert_eq!(a.publish(team, "page 21 again").await, 21);
}

// A backup or restore that cannot be made says why and changes nothing.
#[tokio::test(flavor = "multi_thread")]
async fn a_backup_or_restore_that_fails_leaves_everything_as_it_was() {
    let site = Site::new().await;
    assert_eq!(site.refused(&["backup"]), NOT_SET_UP);
    site.setup(&["profile", "team"]);
    site.setup(&["team", "create", "Platform"]);

    // Without the PostgreSQL client programs.
    let mut vars = site.vars();
    vars.retain(|(name, _)| *name != "PATH");
    vars.push(("PATH", "/nowhere"));
    let out = support::run(&site.data, &["setup", "backup"], &vars);
    assert_eq!(out.status.code(), Some(70));
    assert_eq!(
        support::stderr(&out).trim(),
        "error: pg_dump was not found. Install the PostgreSQL 18 client programs, then run this again."
    );
    let backups = site.data.join("team-backups");
    assert!(files_ending(&backups, "").is_empty());

    site.setup(&["backup"]);
    let dump = files_ending(&backups, ".dump").remove(0);
    let dump = dump.to_str().unwrap();
    site.setup(&["team", "create", "Later"]);

    // A dump cut short, and one without its archive.
    let cut = backups.join("cut.dump");
    let whole = std::fs::read(dump).unwrap();
    std::fs::write(&cut, &whole[..whole.len() / 2]).unwrap();
    std::fs::copy(archive_of(dump), backups.join("cut.files.tar")).unwrap();
    let said = site.refused(&["restore", cut.to_str().unwrap()]);
    assert!(said.starts_with("error: pg_restore failed: "), "{said}");
    std::fs::remove_file(backups.join("cut.files.tar")).unwrap();
    let said = site.refused(&["restore", cut.to_str().unwrap()]);
    assert!(said.contains("belongs beside the .dump file"), "{said}");
    assert_eq!(site.setup(&["team", "list"]), ["Later", "Platform"]);

    // Into an empty database, as after losing the old one.
    let mut other = Site::new().await;
    other.setup(&["restore", dump]);
    assert_eq!(other.setup(&["team", "list"]), ["Platform"]);
    other.start();
}

async fn sql(site: &Site, statements: &'static str) {
    let mut conn = sqlx::PgConnection::connect(&site.url).await.unwrap();
    sqlx::raw_sql(statements).execute(&mut conn).await.unwrap();
    conn.close().await.unwrap();
}

// A backup and a database of two versions, either way round: the restored server starts.
// spec: ordin-desktop/components/TeamServer#TS-WR-5
#[tokio::test(flavor = "multi_thread")]
async fn a_backup_restores_over_the_database_of_another_version() {
    let mut site = Site::new().await;
    site.setup(&["profile", "team"]);
    site.listen();
    site.setup(&["team", "create", "Platform"]);
    let backups = site.data.join("team-backups");
    site.setup(&["backup"]);
    let whole = files_ending(&backups, ".dump").remove(0);

    // A later version's step: tables of its own, one of them referring to an older one.
    let later = "CREATE SCHEMA team_later; \
         CREATE TABLE team_later.notes (id INT PRIMARY KEY); \
         CREATE TABLE team_core.later (team_id UUID REFERENCES team_core.teams); \
         CREATE TABLE later (id INT PRIMARY KEY); \
         CREATE FUNCTION later_check() RETURNS int LANGUAGE sql AS 'SELECT 1'; \
         INSERT INTO schema_migrations (module, version, description, checksum, applied_at) \
           SELECT module, 99, 'later', checksum, applied_at FROM schema_migrations \
           WHERE module = 'team_server' AND version = 1";
    sql(&site, later).await;
    site.setup(&["restore", whole.to_str().unwrap()]);
    let mut conn = sqlx::PgConnection::connect(&site.url).await.unwrap();
    let left: Vec<String> = sqlx::query_scalar(
        "SELECT relname::text FROM pg_class WHERE relname IN ('notes', 'later') \
         UNION ALL SELECT nspname::text FROM pg_namespace WHERE nspname = 'team_later' \
         UNION ALL SELECT proname::text FROM pg_proc WHERE proname = 'later_check'",
    )
    .fetch_all(&mut conn)
    .await
    .unwrap();
    conn.close().await.unwrap();
    assert!(left.is_empty(), "{left:?}");
    site.start();
    site.stop();

    // An earlier version's backup: the team server's last two steps are not in it, and the start runs them.
    sql(
        &site,
        "ALTER TABLE team_core.memberships DROP CONSTRAINT memberships_pairing_fk; \
         ALTER TABLE team_core.invitations DROP CONSTRAINT invitations_pairing_fk; \
         ALTER TABLE team_workspace.item_versions DROP COLUMN file_sha256; \
         DELETE FROM schema_migrations WHERE module = 'team_server' AND version IN (2, 3)",
    )
    .await;
    site.setup(&["backup"]);
    let earlier = files_ending(&backups, ".dump")
        .into_iter()
        .find(|dump| *dump != whole)
        .unwrap();
    site.setup(&["restore", whole.to_str().unwrap()]);
    site.setup(&["restore", earlier.to_str().unwrap()]);
    site.start();
    let a = Member::paired(&site.invite("Platform", "owner")).await;
    assert_eq!(a.publish(site.team_id("Platform").await, "one").await, 1);
}

fn archive_of(dump: &str) -> String {
    let name = Path::new(dump)
        .to_str()
        .unwrap()
        .strip_suffix(".dump")
        .unwrap();
    format!("{name}.files.tar")
}
