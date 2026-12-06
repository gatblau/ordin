//! ProjectService.md amendment 2026-12-06 (PRJ-LHC-1 to PRJ-LHC-8): Settings › Code's health check
//! and install, one test per added Error Table row and per added scenario, against the stand-in
//! language server and the stand-in installer.

use std::sync::Arc;
use std::time::Duration;

use ordin_types::domain::{LanguageHelperProblem, LanguageHelperState};
use ordin_types::CodedError;
use serde_json::json;

use super::support::{fixture, Fixture};
use crate::service::lock;

async fn ready() -> Fixture {
    let f = fixture().await;
    f.service.reconcile_settings().await.unwrap();
    f
}

// Scenario: Happy path — a found helper that answers is ready (PRJ-LHC-1)
#[tokio::test]
async fn happy_path_a_found_helper_that_answers_is_ready() {
    let f = ready().await;
    let health = f.service.check_language_helper("go").await.unwrap();
    assert_eq!(health.state, LanguageHelperState::Ready, "{health:?}");
    assert!(health.version.is_some());
    assert_eq!(health.source.as_deref(), Some("path"));
    assert!(health.answer_ms.is_some());
    assert!(
        lock(&f.service.lsp.instances).is_empty(),
        "no check instance is left running"
    );
    let go = f
        .service
        .language_plugins()
        .await
        .unwrap()
        .into_iter()
        .find(|p| p.language == "go")
        .unwrap();
    assert!(go.server_found.is_some(), "the outcome is kept (PRJ-LSF-5)");
}

// Scenario: Error path — not installed, with the toolchain (PRJ-LHC-1)
#[tokio::test]
async fn error_path_not_installed_with_the_toolchain() {
    let f = ready().await;
    *f.installer.program.lock().unwrap() = None;
    let health = f.service.check_language_helper("go").await.unwrap();
    assert_eq!(health.state, LanguageHelperState::NotInstalled);
    assert_eq!(health.toolchain_page, None);
}

// Scenario: Error path — can't install yet (PRJ-LHC-1)
#[tokio::test]
async fn error_path_cant_install_yet() {
    let f = ready().await;
    *f.installer.program.lock().unwrap() = None;
    *f.installer.toolchain.lock().unwrap() = false;
    let health = f.service.check_language_helper("rust").await.unwrap();
    assert_eq!(health.state, LanguageHelperState::CannotInstall);
    assert_eq!(health.toolchain_page.as_deref(), Some("rustup_install"));
}

// Scenario: Error path — found but not answering (PRJ-LHC-1)
// Unix only: the silent helper is a shell script.
#[cfg(unix)]
#[tokio::test]
async fn error_path_found_but_not_answering() {
    let f = ready().await;
    let silent = super::standin::linked_script(&f.dir.0, "silent-helper", "exec sleep 30");
    *f.installer.program.lock().unwrap() = Some(silent);
    lock(&f.service.tunables).language_check_timeout = Duration::from_millis(200);
    let health = f.service.check_language_helper("go").await.unwrap();
    assert_eq!(health.state, LanguageHelperState::NotWorking);
    assert_eq!(health.problem, Some(LanguageHelperProblem::NoAnswer));
    assert!(lock(&f.service.lsp.instances).is_empty());
}

// PRJ-LHC-1 step 3: the Setup Assistant's other codes name the problem.
#[tokio::test]
async fn the_setup_assistants_codes_name_the_problem() {
    let f = ready().await;
    *f.installer.program.lock().unwrap() = None;
    for (code, problem) in [
        (
            "SETUP_LANGUAGE_SERVER_PATH_INVALID",
            LanguageHelperProblem::PathInvalid,
        ),
        (
            "SETUP_LANGUAGE_SERVER_CHECK_FAILED",
            LanguageHelperProblem::VersionUnreadable,
        ),
        (
            "SETUP_LANGUAGE_SERVER_UNTESTED",
            LanguageHelperProblem::VersionUntested,
        ),
        ("SOMETHING_ELSE", LanguageHelperProblem::NoAnswer),
    ] {
        *f.installer.refusal.lock().unwrap() = code.to_owned();
        let health = f.service.check_language_helper("go").await.unwrap();
        assert_eq!(health.state, LanguageHelperState::NotWorking, "{code}");
        assert_eq!(health.problem, Some(problem), "{code}");
    }
}

// PRJ-LHC-1 step 2: a plug-in turned off is off, and nothing runs.
#[tokio::test]
async fn a_language_turned_off_is_off() {
    let f = ready().await;
    f.service
        .configure_language("go", None, false, json!({}))
        .await
        .unwrap();
    let calls = f.installer.calls.lock().unwrap().len();
    let health = f.service.check_language_helper("go").await.unwrap();
    assert_eq!(health.state, LanguageHelperState::Off);
    assert_eq!(f.installer.calls.lock().unwrap().len(), calls);
}

// Scenario: Happy path — install, then ready (PRJ-LHC-3, PRJ-LHC-4)
#[tokio::test]
async fn happy_path_install_then_ready() {
    let f = ready().await;
    let placed = f.installer.program.lock().unwrap().clone();
    *f.installer.program.lock().unwrap() = None;
    *f.installer.installs_program.lock().unwrap() = placed;
    *f.installer.install_lines.lock().unwrap() = vec!["go: downloading gopls".to_owned()];
    let hold = Arc::new(tokio::sync::Notify::new());
    *f.installer.install_hold.lock().unwrap() = Some(hold.clone());
    let started = f.service.install_language_helper("go").await.unwrap();
    assert_eq!(started.state, LanguageHelperState::Installing);
    let mut running = started;
    for _ in 0..100 {
        running = f.service.check_language_helper("go").await.unwrap();
        if !running.install_lines.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(running.state, LanguageHelperState::Installing);
    assert_eq!(running.install_lines, ["go: downloading gopls"]);
    hold.notify_one();
    let mut health = running;
    for _ in 0..200 {
        health = f.service.check_language_helper("go").await.unwrap();
        if health.state != LanguageHelperState::Installing {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(health.state, LanguageHelperState::Ready, "{health:?}");
    assert_eq!(health.install_failed, Some(false));
}

// Scenario: Error path — the install fails (PRJ-LHC-4)
#[tokio::test]
async fn error_path_the_install_fails() {
    let f = ready().await;
    *f.installer.program.lock().unwrap() = None;
    *f.installer.install_lines.lock().unwrap() = vec!["network unreachable".to_owned()];
    *f.installer.install_failure.lock().unwrap() =
        Some("SETUP_LANGUAGE_SERVER_INSTALL_FAILED".to_owned());
    f.service.install_language_helper("go").await.unwrap();
    let mut health = f.service.check_language_helper("go").await.unwrap();
    for _ in 0..200 {
        if health.state != LanguageHelperState::Installing {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
        health = f.service.check_language_helper("go").await.unwrap();
    }
    assert_eq!(health.install_failed, Some(true));
    assert!(health
        .install_lines
        .contains(&"network unreachable".to_owned()));
    let after = f.service.check_language_helper("go").await.unwrap();
    assert!(after.install_lines.is_empty(), "shown once");
    assert_eq!(after.install_failed, None);
}

// Scenario: Edge — one install per language (PRJ-LHC-3)
#[tokio::test]
async fn edge_one_install_per_language() {
    let f = ready().await;
    *f.installer.program.lock().unwrap() = None;
    let hold = Arc::new(tokio::sync::Notify::new());
    *f.installer.install_hold.lock().unwrap() = Some(hold.clone());
    f.service.install_language_helper("go").await.unwrap();
    let again = f.service.install_language_helper("go").await.unwrap();
    assert_eq!(again.state, LanguageHelperState::Installing);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(*f.installer.installs.lock().unwrap(), 1);
    hold.notify_one();
}

// PRJ-LHC-3: no toolchain, nothing starts.
#[tokio::test]
async fn install_with_no_toolchain_starts_nothing() {
    let f = ready().await;
    *f.installer.program.lock().unwrap() = None;
    *f.installer.toolchain.lock().unwrap() = false;
    let health = f.service.install_language_helper("rust").await.unwrap();
    assert_eq!(health.state, LanguageHelperState::CannotInstall);
    assert_eq!(health.toolchain_page.as_deref(), Some("rustup_install"));
    assert_eq!(*f.installer.installs.lock().unwrap(), 0);
}

// Row: check_language_helper or install_language_helper for a language outside PRJ-LSF-1
#[tokio::test]
async fn row_a_language_not_offered_is_refused() {
    let f = ready().await;
    for language in ["java", "cobol"] {
        let error = f
            .service
            .check_language_helper(language)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "PROJ_LANGUAGE_NOT_OFFERED");
        let error = f
            .service
            .install_language_helper(language)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "PROJ_LANGUAGE_NOT_OFFERED");
    }
}
