//! SetupAssistant.md amendment 2026-12-06 (SET-LSI-1 to SET-LSI-7): one test per added Error Table
//! row and per added scenario. Each test gives the search a stand-in environment, so nothing of the
//! machine running the tests is found or run.
#![cfg(unix)]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ordin_types::CodedError;

use super::*;
use crate::language::LanguageEnv;
use crate::language_install::clean_line;

fn stand_in(env: &Env, path: &[&Path], more: &[(&str, &str)]) {
    let mut vars: BTreeMap<String, OsString> = BTreeMap::new();
    if !path.is_empty() {
        vars.insert("PATH".to_owned(), std::env::join_paths(path).expect("join"));
    }
    vars.insert(
        "HOME".to_owned(),
        env.dir.path().join("home").into_os_string(),
    );
    for (name, value) in more {
        vars.insert((*name).to_owned(), OsString::from(value));
    }
    env.tuning().language_env = Some(LanguageEnv { vars });
}

fn collector() -> (Arc<Mutex<Vec<String>>>, impl Fn(String) + Send + Sync) {
    let lines = Arc::new(Mutex::new(Vec::new()));
    let sink = lines.clone();
    (lines, move |line: String| {
        sink.lock().expect("lines").push(line)
    })
}

// Scenario: Happy path — gopls is installed with the person's go (SET-LSI-1, SET-LSI-3, SET-LSI-4, SET-LSI-5)
#[tokio::test]
async fn happy_gopls_is_installed_with_the_persons_go() {
    let env = Env::new().await;
    let bin = env.dir.path().join("go-bin");
    std::fs::create_dir_all(&bin).expect("bin");
    let args_file = env.dir.path().join("args");
    write_script(
        &bin.join("go"),
        &format!(
            "echo \"$@\" > '{}'\necho 'go: downloading golang.org/x/tools/gopls v0.24.0'\nexit 0",
            args_file.display()
        ),
    );
    stand_in(&env, &[&bin], &[]);
    let (lines, sink) = collector();
    env.setup
        .install_language_server("go", &sink)
        .await
        .expect("installed");
    assert_eq!(
        std::fs::read_to_string(&args_file).expect("args").trim(),
        "install golang.org/x/tools/gopls@latest"
    );
    assert!(lines
        .lock()
        .expect("lines")
        .contains(&"go: downloading golang.org/x/tools/gopls v0.24.0".to_owned()));
}

// Scenario: Error path — no toolchain (SET-LSI-2, SET-LSI-3)
// Row: The language's toolchain is not found at any SET-LSI-2 place
#[tokio::test]
async fn error_no_toolchain_is_toolchain_missing_and_runs_nothing() {
    let env = Env::new().await;
    let empty = env.dir.path().join("empty");
    std::fs::create_dir_all(&empty).expect("empty");
    stand_in(&env, &[&empty], &[]);
    let (lines, sink) = collector();
    let error = env
        .setup
        .install_language_server("typescript", &sink)
        .await
        .expect_err("missing");
    assert_eq!(error.code(), "SETUP_LANGUAGE_TOOLCHAIN_MISSING");
    assert!(!error.retryable());
    assert!(lines.lock().expect("lines").is_empty());
    assert!(!env.setup.language_toolchain_found("typescript"));
}

// Scenario: Error path — the toolchain fails (SET-LSI-5)
// Row: The toolchain exited non-zero, was refused, failed to start or ran over 10 minutes
#[tokio::test]
async fn error_the_toolchain_fails_is_install_failed_and_retryable() {
    let env = Env::new().await;
    let bin = env.dir.path().join("cargo-bin");
    std::fs::create_dir_all(&bin).expect("bin");
    write_script(
        &bin.join("rustup"),
        "echo 'network unreachable' >&2\nexit 1",
    );
    stand_in(&env, &[&bin], &[]);
    assert!(env.setup.language_toolchain_found("rust"));
    let (lines, sink) = collector();
    let error = env
        .setup
        .install_language_server("rust", &sink)
        .await
        .expect_err("failed");
    assert_eq!(error.code(), "SETUP_LANGUAGE_SERVER_INSTALL_FAILED");
    assert!(error.retryable());
    assert!(lines
        .lock()
        .expect("lines")
        .contains(&"network unreachable".to_owned()));
}

// Row: ... or ran over 10 minutes (SET-LSI-5, with a short stand-in limit)
#[tokio::test]
async fn error_a_toolchain_over_its_time_is_killed_and_install_failed() {
    let env = Env::new().await;
    let bin = env.dir.path().join("slow-bin");
    std::fs::create_dir_all(&bin).expect("bin");
    // Only the install sleeps; the run that waits for the file to be executable passes no arguments.
    write_script(
        &bin.join("go"),
        "[ \"$1\" = install ] && /bin/sleep 30\nexit 0",
    );
    stand_in(&env, &[&bin], &[]);
    env.setup
        .use_language_install_timeout(Duration::from_millis(300));
    let (_lines, sink) = collector();
    let error = env
        .setup
        .install_language_server("go", &sink)
        .await
        .expect_err("timed out");
    assert_eq!(error.code(), "SETUP_LANGUAGE_SERVER_INSTALL_FAILED");
}

// Scenario: Edge — only the listed variables reach the toolchain (SET-LSI-3)
#[tokio::test]
async fn edge_only_the_listed_variables_reach_the_toolchain() {
    let env = Env::new().await;
    let bin = env.dir.path().join("env-bin");
    std::fs::create_dir_all(&bin).expect("bin");
    write_script(&bin.join("go"), "/usr/bin/env\nexit 0");
    stand_in(
        &env,
        &[&bin],
        &[
            ("GOPROXY", "https://proxy.example"),
            ("SECRET_TOKEN", "do-not-pass"),
        ],
    );
    let (lines, sink) = collector();
    env.setup
        .install_language_server("go", &sink)
        .await
        .expect("installed");
    let lines = lines.lock().expect("lines");
    assert!(lines.iter().any(|l| l == "GOPROXY=https://proxy.example"));
    assert!(!lines.iter().any(|l| l.contains("SECRET_TOKEN")));
}

// Row: Language outside SET-LSI-1
#[tokio::test]
async fn error_a_language_outside_the_table_is_not_approved() {
    let env = Env::new().await;
    let (_lines, sink) = collector();
    let error = env
        .setup
        .install_language_server("java", &sink)
        .await
        .expect_err("refused");
    assert_eq!(error.code(), "SETUP_LANGUAGE_SERVER_NOT_APPROVED");
}

// SET-LSI-2: the toolchain's own folder is searched after PATH.
#[tokio::test]
async fn the_toolchains_own_folder_is_searched_after_path() {
    let env = Env::new().await;
    let dir = &env.dir;
    let cargo_bin = dir.path().join(".cargo").join("bin");
    std::fs::create_dir_all(&cargo_bin).expect("bin");
    write_script(&cargo_bin.join("rustup"), "exit 0");
    let none = |_: &str| None;
    let found = crate::find_language_toolchain("rust", None, Some(dir.path()), &none);
    assert_eq!(found, Some(cargo_bin.join("rustup")));
    assert_eq!(
        crate::find_language_toolchain("java", None, Some(dir.path()), &none),
        None
    );
}

// SET-LSI-4: a line is cut to 300 characters with its control characters removed.
#[test]
fn a_line_is_cut_and_cleaned() {
    assert_eq!(clean_line("a\u{1b}[31mb\tc"), "a[31mbc");
    assert_eq!(clean_line(&"x".repeat(400)).chars().count(), 300);
}
