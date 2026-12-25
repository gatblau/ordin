//! The ordin server program run as a process (plan 48 Phase 5): exit statuses, the data root and
//! its lock, the server profile record, `health` and the orderly stop. The PostgreSQL runs use
//! `postgres:18.6` in testcontainers (`DOCKER_HOST`).
// The running-server helpers are used only with the `team-profile` switch.
#![cfg_attr(
    not(all(feature = "team-profile", feature = "personal-profile")),
    allow(unused)
)]

mod support;

use std::path::Path;
use std::time::{Duration, Instant};

use nix::sys::signal::{kill, Signal};
use nix::unistd::Pid;
use sqlx::Connection as _;
use support::*;

#[cfg(feature = "personal-profile")]
/// Inserts the `server_profiles` row the setup command will write (Phase 7).
async fn set_profile_sqlite(data: &Path, profile: &str, shape: Option<&str>) {
    let url = format!("sqlite://{}", data.join("ordin.db").display());
    let mut conn = sqlx::SqliteConnection::connect(&url).await.unwrap();
    sqlx::query("INSERT INTO server_profiles (id, profile, shape, chosen_at) VALUES (?, ?, ?, ?)")
        .bind(uuid::Uuid::now_v7().to_string())
        .bind(profile)
        .bind(shape)
        .bind("2026-12-23T10:00:00.000Z")
        .execute(&mut conn)
        .await
        .unwrap();
    conn.close().await.unwrap();
}

// --- exit 0 and 2 ------------------------------------------------------------------------------

#[test]
fn version_prints_and_exits_0() {
    let data = data_root();
    let out = run(&data, &["--version"], &[]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        format!("ordin-server {}", env!("CARGO_PKG_VERSION"))
    );
    // Before anything else: no data root is made.
    assert!(!data.join("run").exists());
}

#[test]
fn wrong_usage_exits_2() {
    let data = data_root();
    let out = run(&data, &["begin"], &[]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("Usage"));
}

// --- Error Table rows of the parts built (exit 1) ----------------------------------------------

// On SQLite, which only a build with the personal profile opens (FU-013).
#[cfg(feature = "personal-profile")]
#[test]
fn start_with_no_profile_is_not_set_up() {
    let data = data_root();
    let out = run(&data, &["start"], &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out).trim(),
        "error[SERVER_NOT_SET_UP]: Run ordin-server setup first."
    );
    assert!(data.join("run").is_dir() && data.join("logs").is_dir());
}

#[tokio::test]
async fn start_with_no_profile_on_postgres_is_not_set_up() {
    let data = data_root();
    let (url, file) = pg_url_file(&data).await;
    let out = run(
        &data,
        &["start"],
        &[("ORDIN_TEAM_DATABASE_URL_FILE", file.to_str().unwrap())],
    );
    assert_eq!(
        stderr(&out).trim(),
        "error[SERVER_NOT_SET_UP]: Run ordin-server setup first."
    );
    assert_eq!(out.status.code(), Some(1));
    // The URL is never printed.
    assert!(!stderr(&out).contains(&url));
}

#[test]
fn a_bad_log_level_is_env_invalid() {
    let data = data_root();
    let out = run(&data, &["start"], &[("ORDIN_LOG_LEVEL", "loud")]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out).trim(),
        "error[SERVER_ENV_INVALID]: ORDIN_LOG_LEVEL must be error, warn, info or debug."
    );
}

#[test]
fn an_unwritable_root_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    let parent = data_root();
    let data = parent.join("d");
    std::fs::create_dir(&data).unwrap();
    std::fs::set_permissions(&data, std::fs::Permissions::from_mode(0o500)).unwrap();
    let out = run(&data, &["start"], &[]);
    std::fs::set_permissions(&data, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out).trim(),
        format!(
            "error[SERVER_DATA_ROOT_UNWRITABLE]: {} cannot be written by this user.",
            data.display()
        )
    );
}

// On SQLite, which only a build with the personal profile opens (FU-013).
#[cfg(feature = "personal-profile")]
#[tokio::test]
async fn start_on_an_agent_profile_is_a_mismatch() {
    let data = data_root();
    // The first start migrates the store.
    assert_eq!(run(&data, &["start"], &[]).status.code(), Some(1));
    set_profile_sqlite(&data, "agent", Some("single")).await;
    let out = run(&data, &["start"], &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out).trim(),
        "error[SERVER_PROFILE_MISMATCH]: This server is set up for the agent profile; use ordin-server agent start."
    );
}

// On SQLite, which only a build with the personal profile opens (FU-013).
#[cfg(feature = "personal-profile")]
#[tokio::test]
async fn the_personal_profile_is_not_in_this_build() {
    let data = data_root();
    assert_eq!(run(&data, &["start"], &[]).status.code(), Some(1));
    set_profile_sqlite(&data, "personal", None).await;
    let out = run(&data, &["start"], &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out).trim(),
        "error[SVC_NOT_IN_THIS_VERSION]: The personal profile is not in this build of ordin-server."
    );
}

#[test]
fn agent_commands_are_not_in_this_build() {
    let data = data_root();
    let out = run(&data, &["agent", "start", "--serve", "runs"], &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out).trim(),
        "error[SVC_NOT_IN_THIS_VERSION]: The agent profile is not in this build of ordin-server."
    );
}

#[test]
fn health_with_no_server_is_not_running() {
    let data = data_root();
    let out = run(&data, &["health"], &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out).trim(),
        "error[SERVER_NOT_RUNNING]: No ordin server answers on this data directory."
    );
}

// --- a running team-profile server -------------------------------------------------------------

#[cfg(feature = "team-profile")]
#[tokio::test]
async fn a_team_server_answers_health_refuses_a_second_start_and_stops_in_order() {
    let data = data_root();
    let (url, file) = pg_url_file(&data).await;
    let key = secrets_key_file(&data);
    let vars = [
        ("ORDIN_TEAM_DATABASE_URL_FILE", file.to_str().unwrap()),
        ("ORDIN_SECRETS_KEY_FILE", key.to_str().unwrap()),
    ];
    assert_eq!(run(&data, &["start"], &vars).status.code(), Some(1));
    set_profile_pg(&url, "team").await;

    let mut server = start_and_wait(&data, &vars);

    // `health` answers within 5 s.
    let asked = Instant::now();
    let out = run(&data, &["health"], &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(asked.elapsed() < Duration::from_secs(5));

    // The control socket is the owner's only.
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(data.join("run/control.sock"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);

    // A second start on the same data root.
    let out = run(&data, &["start"], &vars);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out).trim(),
        "error[SERVER_ALREADY_RUNNING]: An ordin server already runs on this data directory."
    );

    // The orderly stop on SIGTERM: exit 0, the clean-stop mark, the socket gone.
    kill(Pid::from_raw(server.id() as i32), Signal::SIGTERM).unwrap();
    let status = wait_exit(&mut server, Duration::from_secs(10));
    assert_eq!(status.code(), Some(0));
    assert!(data.join("run/clean-stop").is_file());
    assert!(data.join("run/started").is_file());
    assert!(!data.join("run/control.sock").exists());
    assert_eq!(run(&data, &["health"], &[]).status.code(), Some(1));

    // The log is the daily file `ordin-server.log.<date>`, with the start, ready and stop lines,
    // and never the database URL.
    let logs: Vec<_> = std::fs::read_dir(data.join("logs"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(logs.len(), 1, "{logs:?}");
    assert!(logs[0].starts_with("ordin-server.log."), "{logs:?}");
    let text = std::fs::read_to_string(data.join("logs").join(&logs[0])).unwrap();
    for event in ["\"start\"", "\"ready\"", "\"stop\""] {
        assert!(text.contains(event), "{event} missing from {text}");
    }
    assert!(!text.contains(&url));

    // The next start is clean again, on the same lock.
    let mut again = start_and_wait(&data, &vars);
    assert!(!data.join("run/clean-stop").exists());
    kill(Pid::from_raw(again.id() as i32), Signal::SIGINT).unwrap();
    assert_eq!(
        wait_exit(&mut again, Duration::from_secs(10)).code(),
        Some(0)
    );
}

// A build with only the team profile opens no SQLite file (FU-013, DM-RG-1).
// spec: ordin-desktop/components/TeamServer#TSRV_DATABASE_NOT_SET
#[cfg(all(feature = "team-profile", not(feature = "personal-profile")))]
#[test]
fn a_team_build_without_its_database_refuses_and_makes_no_sqlite_file() {
    let data = data_root();
    let out = run(&data, &["start"], &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out).trim(),
        "error[TSRV_DATABASE_NOT_SET]: The team's store isn't set up yet. Set ORDIN_TEAM_DATABASE_URL and start again."
    );
    let left: Vec<_> = std::fs::read_dir(&data)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.contains("ordin.db"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

// With no secrets key and no session bus, Identity's own code passes through (Internal Logic 4).
#[cfg(feature = "team-profile")]
#[tokio::test]
async fn a_team_server_without_a_secrets_key_is_refused_with_identitys_code() {
    let data = data_root();
    let (url, file) = pg_url_file(&data).await;
    let vars = [("ORDIN_TEAM_DATABASE_URL_FILE", file.to_str().unwrap())];
    assert_eq!(run(&data, &["start"], &vars).status.code(), Some(1));
    set_profile_pg(&url, "team").await;
    let out = run(&data, &["start"], &vars);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).starts_with("error[CRED_SECRET_KEY_MISSING]: "),
        "{}",
        stderr(&out)
    );
}

// systemd's readiness and stop signals (FU-014, Internal Logic 5 and 11).
// spec: ordin-desktop/components/OrdinServer#SERVER_WATCHDOG_SEND_FAILED
#[cfg(feature = "team-profile")]
#[tokio::test]
async fn systemd_is_told_when_the_server_is_ready_and_when_it_stops() {
    let data = data_root();
    let (url, file) = pg_url_file(&data).await;
    let key = secrets_key_file(&data);
    let socket = data.with_extension("notify");
    let receiver = std::os::unix::net::UnixDatagram::bind(&socket).unwrap();
    receiver
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    let next = || {
        let mut buf = [0u8; 64];
        let n = receiver.recv(&mut buf).expect("a signal");
        String::from_utf8_lossy(&buf[..n]).into_owned()
    };
    let vars = [
        ("ORDIN_TEAM_DATABASE_URL_FILE", file.to_str().unwrap()),
        ("ORDIN_SECRETS_KEY_FILE", key.to_str().unwrap()),
        ("NOTIFY_SOCKET", socket.to_str().unwrap()),
        ("WATCHDOG_USEC", "60000000"),
    ];
    // A start that is refused says nothing.
    assert_eq!(run(&data, &["start"], &vars).status.code(), Some(1));
    set_profile_pg(&url, "team").await;
    let mut server = program(&data, &["start"], &vars).spawn().unwrap();
    assert_eq!(next(), "READY=1");
    assert_eq!(run(&data, &["health"], &[]).status.code(), Some(0));
    kill(Pid::from_raw(server.id() as i32), Signal::SIGTERM).unwrap();
    assert_eq!(next(), "STOPPING=1");
    assert_eq!(
        wait_exit(&mut server, Duration::from_secs(20)).code(),
        Some(0)
    );
}
