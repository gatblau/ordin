//! SetupAssistant.md amendment 2026-12-06 (SET-LSF-1 to SET-LSF-9): one test per added Error Table
//! row and per added scenario. Each test gives the search a stand-in environment (`PATH`, `HOME` and
//! the installers' variables) so nothing of the machine running the tests is found.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use ordin_types::{CodedError, RepairAction};

use super::*;
use crate::language::{version_of_for_tests, LanguageEnv};

const ERRORS_SETUP: &str =
    include_str!("../../../ordin-localisation/catalogues/en-GB/errors-setup.ftl");

/// A stand-in environment: `PATH` and `HOME` plus any other variables.
fn stand_in(env: &Env, path: &[&Path], home: &Path, more: &[(&str, &Path)]) {
    let mut vars: BTreeMap<String, OsString> = BTreeMap::new();
    if !path.is_empty() {
        vars.insert("PATH".to_owned(), std::env::join_paths(path).expect("join"));
    }
    vars.insert("HOME".to_owned(), home.as_os_str().to_owned());
    for (name, value) in more {
        vars.insert((*name).to_owned(), value.as_os_str().to_owned());
    }
    env.tuning().language_env = Some(LanguageEnv { vars });
}

/// A program at `<folder>/<name>` that prints `output` and exits with `status`.
fn program(folder: &Path, name: &str, output: &str, status: i32) -> PathBuf {
    std::fs::create_dir_all(folder).expect("folder");
    let file = folder.join(name);
    let echo = if output.is_empty() {
        String::new()
    } else {
        format!("echo '{output}'\n")
    };
    write_script(&file, &format!("{echo}exit {status}"));
    file
}

fn env_path(launch: &crate::LanguageServerLaunch) -> &str {
    launch
        .env
        .iter()
        .find(|(k, _)| k == "PATH")
        .map(|(_, v)| v.as_str())
        .expect("PATH")
}

fn ends_with_folder(path_value: &str, folder: &Path) -> bool {
    std::env::split_paths(path_value).last().as_deref() == Some(folder)
}

// Scenario: Happy path — gopls on PATH is found and its version read (SET-LSF-4, SET-LSF-5, SET-LSF-8)
#[tokio::test]
async fn happy_gopls_on_path_is_found_and_its_version_read() {
    let env = Env::new().await;
    let bin = env.dir.path().join("usr-local-go").join("bin");
    let gopls = program(&bin, "gopls", "golang.org/x/tools/gopls v0.20.0", 0);
    let home = env.dir.path().join("home");
    stand_in(&env, &[&bin], &home, &[]);
    let launch = env
        .setup
        .ensure_language_server("go", "gopls", "", None)
        .await
        .expect("found");
    assert_eq!(launch.program, gopls);
    assert!(launch.args.is_empty());
    assert!(ends_with_folder(env_path(&launch), &bin));
    assert_eq!(launch.version, "0.20.0");
    assert_eq!(launch.source, "path");
    assert!(!env.dir.path().join("language-servers").exists());
}

// Scenario: Happy path — rust-analyzer in the person's cargo folder is found from a short PATH (SET-LSF-4)
#[tokio::test]
async fn happy_rust_analyzer_in_the_cargo_folder_is_found_from_a_short_path() {
    let env = Env::new().await;
    let home = env.dir.path().join("home");
    let cargo_bin = home.join(".cargo").join("bin");
    let ra = program(
        &cargo_bin,
        "rust-analyzer",
        "rust-analyzer 1.87.0 (17067e9 2025-05-09)",
        0,
    );
    let short = env.dir.path().join("short");
    std::fs::create_dir_all(&short).expect("short");
    stand_in(&env, &[&short], &home, &[]);
    let launch = env
        .setup
        .ensure_language_server("rust", "rust-analyzer", "", None)
        .await
        .expect("found");
    assert_eq!(launch.program, ra);
    assert_eq!(launch.version, "1.87.0");
    assert_eq!(launch.source, "own_folder");
}

// Scenario: Happy path — an npm-installed TypeScript server starts with --stdio and finds node (SET-LSF-4, SET-LSF-8)
#[cfg(not(windows))]
#[tokio::test]
async fn happy_an_npm_installed_typescript_server_starts_with_stdio_and_finds_node() {
    let env = Env::new().await;
    let home = env.dir.path().join("home");
    let older = home.join(".nvm/versions/node/v20.1.0/bin");
    program(&older, "typescript-language-server", "4.0.0", 0);
    let bin = home.join(".nvm/versions/node/v22.11.0/bin");
    let server = program(&bin, "typescript-language-server", "4.3.4", 0);
    program(&bin, "node", "v22.11.0", 0);
    let short = env.dir.path().join("short");
    std::fs::create_dir_all(&short).expect("short");
    stand_in(&env, &[&short], &home, &[]);
    let launch = env
        .setup
        .ensure_language_server("typescript", "typescript-language-server", "", None)
        .await
        .expect("found");
    assert_eq!(launch.program, server, "the newest Node version first");
    assert_eq!(launch.args, vec!["--stdio".to_owned()]);
    assert!(ends_with_folder(env_path(&launch), &bin));
    assert_eq!(launch.version, "4.3.4");
}

// Scenario: Happy path — the person's set path is used and PATH is not searched (SET-LSF-4)
#[tokio::test]
async fn happy_the_set_path_is_used_and_path_is_not_searched() {
    let env = Env::new().await;
    let tools = env.dir.path().join("opt").join("tools");
    let set = program(&tools, "gopls", "golang.org/x/tools/gopls v0.19.1", 0);
    let on_path = env.dir.path().join("on-path");
    program(&on_path, "gopls", "golang.org/x/tools/gopls v0.20.0", 0);
    stand_in(&env, &[&on_path], &env.dir.path().join("home"), &[]);
    let launch = env
        .setup
        .ensure_language_server("go", "gopls", "", Some(&set))
        .await
        .expect("found");
    assert_eq!(launch.program, set);
    assert_eq!(launch.version, "0.19.1");
    assert_eq!(launch.source, "set_path");
}

// Scenario: Error path — the set path holds no program (SET-LSF-4, SET-LSF-7)
// Row: The person's set path is not an absolute path to an executable regular file
#[tokio::test]
async fn error_the_set_path_holds_no_program() {
    let env = Env::new().await;
    stand_in(&env, &[], &env.dir.path().join("home"), &[]);
    let missing = env.dir.path().join("opt").join("tools").join("missing");
    let not_executable = env.dir.path().join("plain");
    std::fs::write(&not_executable, "text").expect("file");
    for given in [
        missing,
        PathBuf::from("bin/gopls"),
        env.dir.path().to_path_buf(),
        not_executable,
    ] {
        let error = env
            .setup
            .ensure_language_server("go", "gopls", "", Some(&given))
            .await
            .expect_err("invalid");
        assert_eq!(
            error.code(),
            "SETUP_LANGUAGE_SERVER_PATH_INVALID",
            "{given:?}"
        );
        assert!(!error.retryable());
        assert_eq!(error.repair(), None);
    }
    assert!(ERRORS_SETUP.contains("error-setup-language-server-path-invalid = There's no program at the path you set for this language helper. Choose its file again in Settings › Code."));
}

// Scenario Outline: Error path — a missing server names its install command (SET-LSF-7)
// Row: No server file found at any SET-LSF-4 place
#[tokio::test]
async fn error_a_missing_server_names_its_install_command() {
    let env = Env::new().await;
    let empty = env.dir.path().join("empty");
    std::fs::create_dir_all(&empty).expect("empty");
    stand_in(&env, &[&empty], &env.dir.path().join("home"), &[]);
    for (language, file, command) in [
        ("go", "gopls", "go install golang.org/x/tools/gopls@latest"),
        (
            "rust",
            "rust-analyzer",
            "rustup component add rust-analyzer",
        ),
        (
            "typescript",
            "typescript-language-server",
            "npm install -g typescript-language-server typescript",
        ),
    ] {
        let error = env
            .setup
            .ensure_language_server(language, file, "", None)
            .await
            .expect_err("missing");
        assert_eq!(
            error.code(),
            "SETUP_LANGUAGE_SERVER_NOT_FOUND",
            "{language}"
        );
        assert!(!error.retryable());
        let id = format!("error-setup-language-server-missing-{language} = ");
        let line = ERRORS_SETUP
            .lines()
            .find(|l| l.starts_with(&id))
            .unwrap_or_else(|| panic!("no {id}"));
        assert!(line.contains(command), "{line}");
        assert!(!line.contains(" IT "), "{line}");
    }
}

// Scenario: Error path — Java is not offered (SET-LSF-3)
// Row: Language outside go, rust, typescript, or a server name that is not the language's own
#[tokio::test]
async fn error_java_is_not_offered() {
    let env = Env::new().await;
    stand_in(&env, &[], &env.dir.path().join("home"), &[]);
    for (language, server) in [("java", "jdtls"), ("go", "rust-analyzer"), ("cobol", "x")] {
        let error = env
            .setup
            .ensure_language_server(language, server, "", None)
            .await
            .expect_err("refused");
        assert_eq!(error.code(), "SETUP_LANGUAGE_SERVER_NOT_APPROVED");
        assert!(!error.retryable());
    }
}

// Scenario: Error path — a version the company did not test (SET-LSF-6)
// Row: Version read differs from the tested version
#[tokio::test]
async fn error_a_version_the_company_did_not_test() {
    let env = Env::new().await;
    let bin = env.dir.path().join("bin");
    program(&bin, "gopls", "golang.org/x/tools/gopls v0.19.1", 0);
    stand_in(&env, &[&bin], &env.dir.path().join("home"), &[]);
    let error = env
        .setup
        .ensure_language_server("go", "gopls", "0.20.0", None)
        .await
        .expect_err("untested");
    assert_eq!(error.code(), "SETUP_LANGUAGE_SERVER_UNTESTED");
    assert!(!error.retryable());
    // The same version with a leading `v` passes.
    let launch = env
        .setup
        .ensure_language_server("go", "gopls", "v0.19.1", None)
        .await
        .expect("tested");
    assert_eq!(launch.version, "0.19.1");
}

// Scenario: Error path — a server that prints no version (SET-LSF-5)
// Row: Version command failed, timed out, was refused, or printed no version
#[tokio::test]
async fn error_a_server_that_prints_no_version() {
    let env = Env::new().await;
    let failing = env.dir.path().join("failing");
    program(&failing, "gopls", "", 2);
    let wordy = env.dir.path().join("wordy");
    program(&wordy, "gopls", "gopls devel", 0);
    for bin in [failing, wordy] {
        stand_in(&env, &[&bin], &env.dir.path().join("home"), &[]);
        let error = env
            .setup
            .ensure_language_server("go", "gopls", "", None)
            .await
            .expect_err("no version");
        assert_eq!(error.code(), "SETUP_LANGUAGE_SERVER_CHECK_FAILED");
        assert!(error.retryable());
        assert_eq!(error.repair(), Some(RepairAction::TryAgain));
    }
}

// Scenario: Edge case — a server installed while Ordin is open is found by the next call (SET-LSF-4)
#[tokio::test]
async fn edge_a_server_installed_while_ordin_is_open_is_found_by_the_next_call() {
    let env = Env::new().await;
    let home = env.dir.path().join("home");
    stand_in(&env, &[], &home, &[]);
    let first = env
        .setup
        .ensure_language_server("rust", "rust-analyzer", "", None)
        .await
        .expect_err("missing");
    assert_eq!(first.code(), "SETUP_LANGUAGE_SERVER_NOT_FOUND");
    let ra = program(
        &home.join(".cargo").join("bin"),
        "rust-analyzer",
        "rust-analyzer 1.87.0 (17067e9 2025-05-09)",
        0,
    );
    let launch = env
        .setup
        .ensure_language_server("rust", "rust-analyzer", "", None)
        .await
        .expect("found");
    assert_eq!(launch.program, ra);
}

/// SET-LSF-4 step 3: `GOBIN`, else the first `GOPATH` entry's `bin`, else `<home>/go/bin`; step 4:
/// `CARGO_HOME/bin` before `<home>/.cargo/bin`.
#[tokio::test]
async fn the_installers_own_folders_follow_their_variables() {
    let env = Env::new().await;
    let home = env.dir.path().join("home");
    let gobin = env.dir.path().join("gobin");
    let gopath = env.dir.path().join("gopath");
    let in_gobin = program(&gobin, "gopls", "gopls v0.20.0", 0);
    let in_gopath = program(&gopath.join("bin"), "gopls", "gopls v0.20.0", 0);
    let in_home = program(&home.join("go").join("bin"), "gopls", "gopls v0.20.0", 0);
    let other = env.dir.path().join("other");
    let joined = std::env::join_paths([&gopath, &other]).expect("join");
    let cases: [(&[(&str, &Path)], &PathBuf); 3] = [
        (&[("GOBIN", &gobin), ("GOPATH", &gopath)], &in_gobin),
        (&[("GOPATH", Path::new(&joined))], &in_gopath),
        (&[], &in_home),
    ];
    for (vars, expected) in cases {
        stand_in(&env, &[], &home, vars);
        let launch = env
            .setup
            .ensure_language_server("go", "gopls", "", None)
            .await
            .expect("found");
        assert_eq!(&launch.program, expected);
        assert_eq!(launch.source, "own_folder");
    }
    let cargo_home = env.dir.path().join("cargo-home");
    let in_cargo = program(
        &cargo_home.join("bin"),
        "rust-analyzer",
        "rust-analyzer 1.87.0",
        0,
    );
    program(
        &home.join(".cargo").join("bin"),
        "rust-analyzer",
        "rust-analyzer 1.86.0",
        0,
    );
    stand_in(&env, &[], &home, &[("CARGO_HOME", &cargo_home)]);
    let launch = env
        .setup
        .ensure_language_server("rust", "rust-analyzer", "", None)
        .await
        .expect("found");
    assert_eq!(launch.program, in_cargo);
    // The public search agrees with the call.
    let lookup = |name: &str| (name == "CARGO_HOME").then(|| cargo_home.as_os_str().to_owned());
    assert_eq!(
        crate::find_language_server("rust", None, Some(&home), &lookup),
        Some(in_cargo)
    );
    assert_eq!(
        crate::find_language_server("java", None, Some(&home), &lookup),
        None
    );
}

/// SET-LSF-5: the first token of the version form, without a leading `v` or trailing punctuation.
#[test]
fn the_version_token_is_read_as_stated() {
    for (output, expected) in [
        ("golang.org/x/tools/gopls v0.20.0", Some("0.20.0")),
        (
            "golang.org/x/tools/gopls v0.24.0\n    golang.org/x/tools/gopls@v0.24.0",
            Some("0.24.0"),
        ),
        ("rust-analyzer 1.87.0 (17067e9 2025-05-09)", Some("1.87.0")),
        ("4.3.4", Some("4.3.4")),
        ("version 1.2.3,", Some("1.2.3")),
        ("gopls devel", None),
        ("", None),
    ] {
        assert_eq!(
            version_of_for_tests(output).as_deref(),
            expected,
            "{output:?}"
        );
    }
}
