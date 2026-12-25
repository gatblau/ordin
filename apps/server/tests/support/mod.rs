//! Test support of the ordin server program: the program run as a process over a data root of its own.
#![allow(dead_code)]

pub mod pg;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use sqlx::Connection as _;

pub const BIN: &str = env!("CARGO_BIN_EXE_ordin-server");

/// A data root of its own (short: the control socket's path is limited to about 100 bytes).
pub fn data_root() -> PathBuf {
    let id = uuid::Uuid::now_v7().simple().to_string();
    let dir = std::env::temp_dir().join(format!("os-{}", &id[20..]));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The program with only the variables a test gives it.
pub fn program(data: &Path, args: &[&str], vars: &[(&str, &str)]) -> Command {
    let mut cmd = Command::new(BIN);
    cmd.args(args)
        .env_clear()
        .env("ORDIN_DATA_DIR", data)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in vars {
        cmd.env(k, v);
    }
    cmd
}

pub fn run(data: &Path, args: &[&str], vars: &[(&str, &str)]) -> Output {
    program(data, args, vars).output().unwrap()
}

pub fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// The URL of an empty PostgreSQL database, in a `0600` file as the program reads it.
pub async fn pg_url_file(data: &Path) -> (String, PathBuf) {
    let url = pg::empty_database().await;
    let file = data.with_extension("url");
    std::fs::write(&file, format!("{url}\n")).unwrap();
    (url, file)
}

/// A 32-byte key of the encrypted secrets file, as a container secret gives it.
pub fn secrets_key_file(data: &Path) -> PathBuf {
    let file = data.with_extension("key");
    std::fs::write(&file, [7u8; 32]).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    file
}

/// Inserts the `server_profiles` row the setup command will write (Phase 7).
pub async fn set_profile_pg(url: &str, profile: &str) {
    let mut conn = sqlx::PgConnection::connect(url).await.unwrap();
    sqlx::query(
        "INSERT INTO server_profiles (id, profile, shape, chosen_at) VALUES ($1, $2, NULL, now())",
    )
    .bind(uuid::Uuid::now_v7())
    .bind(profile)
    .execute(&mut conn)
    .await
    .unwrap();
    conn.close().await.unwrap();
}

/// Starts the server and waits until `health` answers 0 (at most 15 s).
pub fn start_and_wait(data: &Path, vars: &[(&str, &str)]) -> Child {
    let mut child = program(data, &["start"], vars).spawn().unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if run(data, &["health"], &[]).status.code() == Some(0) {
            return child;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    let out = child.wait_with_output().unwrap();
    panic!("the server did not become healthy: {}", stderr(&out));
}

pub fn wait_exit(child: &mut Child, within: Duration) -> std::process::ExitStatus {
    let deadline = Instant::now() + within;
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        assert!(Instant::now() < deadline, "the server did not stop in time");
        std::thread::sleep(Duration::from_millis(50));
    }
}
