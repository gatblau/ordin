//! Tests of step 4 (background work), step 10 (quit) and the commands the window shell answers, over
//! the real modules of the build with no switch and a fake window shell.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ordin_service_api::commands::{AppOpenLinkInput, OpenWebPage, WebPage};
use ordin_service_api::{command, dispatch};
use ordin_setup::UrlOpener;
use serde_json::json;

use crate::core::{construct, AfterQuit, Core, QuitReason};
use crate::plan::Row;
use crate::prefs::{Appearance, Preferences};
use crate::service_api::{ApiModules, DesktopErrorSentences, DesktopServiceApi};
use crate::shell::{PickerUnavailable, QuitTrigger, Shell};
use crate::test_support::TempDir;
use crate::wiring::ModuleRunner;
use crate::wiring_tests::{build_until, context, inputs};

/// A window shell that records what the core asked of it.
#[derive(Default)]
struct FakeShell {
    /// The files `pick_file` answers in turn; a `None` is a cancelled picker.
    files: Mutex<std::collections::VecDeque<Option<PathBuf>>>,
    folder: Option<PathBuf>,
    save_to: Option<PathBuf>,
    picker_fails: bool,
    quits: Mutex<Vec<QuitTrigger>>,
    appearances: Mutex<Vec<Appearance>>,
}

#[async_trait::async_trait]
impl Shell for FakeShell {
    async fn pick_folder(&self) -> Result<Option<PathBuf>, PickerUnavailable> {
        if self.picker_fails {
            Err(PickerUnavailable)
        } else {
            Ok(self.folder.clone())
        }
    }
    async fn pick_files(&self) -> Result<Vec<PathBuf>, PickerUnavailable> {
        if self.picker_fails {
            return Err(PickerUnavailable);
        }
        Ok(self
            .files
            .lock()
            .unwrap()
            .pop_front()
            .flatten()
            .into_iter()
            .collect())
    }

    async fn pick_file(&self, _title: &str) -> Result<Option<PathBuf>, PickerUnavailable> {
        if self.picker_fails {
            return Err(PickerUnavailable);
        }
        Ok(self.files.lock().unwrap().pop_front().flatten())
    }
    async fn pick_file_of(
        &self,
        title: &str,
        _filter_name: &str,
        _extensions: &[&str],
    ) -> Result<Option<PathBuf>, PickerUnavailable> {
        self.pick_file(title).await
    }
    async fn save_path(&self, _file_name: &str) -> Option<PathBuf> {
        self.save_to.clone()
    }
    fn quit(&self, trigger: QuitTrigger) {
        self.quits.lock().unwrap().push(trigger);
    }
    fn appearance_changed(&self, appearance: Appearance) {
        self.appearances.lock().unwrap().push(appearance);
    }
}

#[derive(Default)]
struct FakeOpener {
    opened: Mutex<Vec<String>>,
}

impl UrlOpener for FakeOpener {
    fn open(&self, url: &str) -> Result<(), String> {
        self.opened.lock().unwrap().push(url.to_owned());
        Ok(())
    }
}

async fn api_with(
    dir: &TempDir,
    shell: Arc<FakeShell>,
    opener: Arc<FakeOpener>,
) -> DesktopServiceApi {
    let runner = build_until(dir, Row::Checker).await;
    let m = &runner.modules;
    let sentences = Arc::new(DesktopErrorSentences {
        localisation: m.localisation.clone().expect("localisation"),
    });
    DesktopServiceApi::new(
        ApiModules {
            backend: m.backend,
            journal: m.journal.clone(),
            localisation: m.localisation.clone(),
            brand: m.brand.clone(),
            setup: None,
            shell: Some(shell),
            preferences: Some(Arc::new(Preferences::new(
                runner.inputs.paths.preferences.clone(),
            ))),
            url_opener: Some(opener),
            folder_revealer: None,
            ..ApiModules::default()
        },
        sentences,
    )
}

// The program's own commands over the window shell (*Commands this program answers itself*).
#[tokio::test]
async fn the_shell_rows_answer_through_the_window_shell() {
    let dir = TempDir::new("shell-rows");
    let export = dir.path().join("export.yaml");
    let shell = Arc::new(FakeShell {
        folder: Some(dir.path().join("chosen")),
        save_to: Some(export.clone()),
        ..FakeShell::default()
    });
    let opener = Arc::new(FakeOpener::default());
    let api = api_with(&dir, shell.clone(), opener.clone()).await;
    let ctx = context();
    let call = |name: &'static str, input: serde_json::Value| {
        let api = &api;
        let ctx = &ctx;
        async move { dispatch(api, ctx, command(name).expect("row"), input).await }
    };

    // app.quit starts step 10 without asking.
    let quit = call("app.quit", json!({})).await.expect("quit");
    assert_eq!(quit, json!({ "stopping_sessions": 0 }));
    assert_eq!(*shell.quits.lock().unwrap(), [QuitTrigger::AppQuit]);

    // app.pick_folder.
    let picked = call("app.pick_folder", json!({})).await.expect("picked");
    assert_eq!(
        picked["folder"],
        json!(dir.path().join("chosen").to_string_lossy())
    );

    // files.save_export: written as UTF-8; a bad name is refused before any dialog.
    let saved = call(
        "files.save_export",
        json!({ "file_name": "export.yaml", "text": "steps: []\n" }),
    )
    .await
    .expect("saved");
    assert_eq!(saved["saved_path"], json!(export.to_string_lossy()));
    assert_eq!(
        std::fs::read_to_string(&export).expect("file"),
        "steps: []\n"
    );
    let bad = call(
        "files.save_export",
        json!({ "file_name": "../x.yaml", "text": "x" }),
    )
    .await
    .expect_err("refused");
    assert_eq!(bad.code, "SVC_INPUT_INVALID");

    // files.save_picture: exactly the bytes sent; what is no PNG is refused before any dialog.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-12
    use base64::Engine as _;
    let png = b"\x89PNG\r\n\x1a\nthe rest of a picture".to_vec();
    let b64 = |bytes: &[u8]| base64::engine::general_purpose::STANDARD.encode(bytes);
    call(
        "files.save_picture",
        json!({ "file_name": "Payments.png", "png_b64": b64(&png) }),
    )
    .await
    .expect("saved");
    assert_eq!(std::fs::read(&export).expect("picture"), png);
    for bad in [b64(b"#!/bin/sh\necho no\n"), "not base64!".to_owned()] {
        let refused = call(
            "files.save_picture",
            json!({ "file_name": "Payments.png", "png_b64": bad }),
        )
        .await
        .expect_err("refused");
        assert_eq!(refused.code, "SVC_INPUT_INVALID");
    }
    assert_eq!(std::fs::read(&export).expect("unchanged"), png);

    // files.save_exports (DSK-EXA-1): every file into the folder picked once; a name already there gains
    // " (2)", so nothing is overwritten.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-EXA-1
    let chosen = dir.path().join("chosen");
    std::fs::create_dir_all(&chosen).expect("folder");
    std::fs::write(chosen.join("A.workflow.yaml"), "kept\n").expect("existing");
    let saved = call(
        "files.save_exports",
        json!({ "files": [
            { "file_name": "A.workflow.yaml", "text": "name: A\n" },
            { "file_name": "B.workflow.yaml", "text": "name: B\n" }
        ] }),
    )
    .await
    .expect("saved");
    assert_eq!(saved["saved"], json!(2));
    assert_eq!(saved["folder"], json!(chosen.to_string_lossy()));
    assert_eq!(
        std::fs::read_to_string(chosen.join("A.workflow.yaml")).expect("a"),
        "kept\n"
    );
    assert_eq!(
        std::fs::read_to_string(chosen.join("A (2).workflow.yaml")).expect("a2"),
        "name: A\n"
    );
    assert_eq!(
        std::fs::read_to_string(chosen.join("B.workflow.yaml")).expect("b"),
        "name: B\n"
    );
    let bad = call(
        "files.save_exports",
        json!({ "files": [{ "file_name": "../x.yaml", "text": "x" }] }),
    )
    .await
    .expect_err("refused");
    assert_eq!(bad.code, "SVC_INPUT_INVALID");

    // app.open_slack_link: a permalink opens; anything else is refused and nothing opens.
    let link = "https://acme.slack.com/archives/C01234567/p1700000000123456";
    call("app.open_slack_link", json!({ "url": link }))
        .await
        .expect("opened");
    let refused = call(
        "app.open_slack_link",
        json!({ "url": "https://evil.example/archives/C01234567/p1700000000123456" }),
    )
    .await
    .expect_err("refused");
    assert_eq!(refused.code, "DSK_LINK_REFUSED");
    assert_eq!(*opener.opened.lock().unwrap(), [link]);

    // The person-only page command (DSK-WEB-1): each named page opens at its fixed address. Its
    // name is a person-only command's, so outside the dispatch site the handler is called directly
    // (Architecture Test, person-only check).
    // spec: ordin-desktop/components/OrdinDesktop#DSK-WEB-1
    for page in [
        WebPage::TelegramBotfather,
        WebPage::AtlassianApiTokens,
        WebPage::ClaudeCodeInstall,
        WebPage::GithubTokens,
    ] {
        api.app_open_web_page(OpenWebPage { page }).expect("opened");
    }
    assert_eq!(
        *opener.opened.lock().unwrap(),
        [
            link,
            "https://t.me/BotFather",
            "https://id.atlassian.com/manage-profile/security/api-tokens",
            "https://claude.com/claude-code",
            "https://github.com/settings/tokens"
        ]
    );

    // DSK-OL-1, DSK-OL-2: a web link from Markdown text opens once in the browser; any other
    // address is refused with DSK_LINK_REFUSED and nothing opens. Person-only, so called directly.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-OL-1
    let before = opener.opened.lock().unwrap().len();
    for url in [
        "https://www.thoughtworks.com/radar/faq",
        "http://example.com/a?b=c",
    ] {
        api.app_open_link(AppOpenLinkInput { url: url.into() })
            .expect("opened");
        assert_eq!(
            opener.opened.lock().unwrap().last().map(String::as_str),
            Some(url)
        );
    }
    assert_eq!(opener.opened.lock().unwrap().len(), before + 2);
    for bad in [
        "javascript:alert(1)",
        "file:///etc/passwd",
        "data:text/html,x",
        "mailto:a@example.com",
        "docs/a.md",
        "ftp://example.com/x",
    ] {
        let refused = api
            .app_open_link(AppOpenLinkInput { url: bad.into() })
            .expect_err("refused");
        assert_eq!(refused.code, "DSK_LINK_REFUSED", "{bad}");
    }
    assert_eq!(opener.opened.lock().unwrap().len(), before + 2);

    // settings.get and settings.change of preferences.json.
    let notifications = call("settings.get", json!({ "section": "notifications" }))
        .await
        .expect("notifications");
    assert_eq!(
        notifications["settings"].as_array().map(Vec::len),
        Some(crate::notifier::RAISED.len())
    );
    let changed = call(
        "settings.change",
        json!({ "key": "display.appearance", "value": "dark" }),
    )
    .await
    .expect("changed");
    assert_eq!(changed["value"], json!("dark"));
    assert_eq!(*shell.appearances.lock().unwrap(), [Appearance::Dark]);
    let invalid = call(
        "settings.change",
        json!({ "key": "notifications.approvals", "value": "yes" }),
    )
    .await
    .expect_err("invalid");
    assert_eq!(invalid.code, "DSK_PREFERENCE_VALUE_INVALID");
    assert_eq!(invalid.action, None);
    let about = call("settings.get", json!({ "section": "about" }))
        .await
        .expect("about");
    assert_eq!(about["settings"], json!([]));
    // brand.get: the build pack with no profile.
    let brand = call("brand.get", json!({})).await.expect("brand");
    assert!(brand["strings"]["product_name"].is_string());
    assert_eq!(brand["refusal"], json!(null));
    // DSK-REC-37: a section the program does not hold, and a key it does not hold.
    let usage = call("settings.get", json!({ "section": "using_your_plan" }))
        .await
        .expect("answered");
    assert_eq!(
        usage,
        json!({ "section": "using_your_plan", "settings": [] })
    );
    let unknown = call(
        "settings.change",
        json!({ "key": "usage.plan_mode", "value": "x" }),
    )
    .await
    .expect_err("unknown key");
    assert_eq!(unknown.code, "SVC_INPUT_INVALID");
}

// Gherkin: Error path — save dialog cancelled; Error Table: the folder picker fails to open.
#[tokio::test]
async fn error_path_a_cancelled_dialog_and_a_failed_picker() {
    let dir = TempDir::new("shell-cancel");
    let shell = Arc::new(FakeShell {
        picker_fails: true,
        ..FakeShell::default()
    });
    let api = api_with(&dir, shell, Arc::new(FakeOpener::default())).await;
    let ctx = context();
    let cancelled = dispatch(
        &api,
        &ctx,
        command("files.save_export").expect("row"),
        json!({ "file_name": "notes.txt", "text": "x" }),
    )
    .await
    .expect_err("cancelled");
    assert_eq!(cancelled.code, "DSK_DIALOG_CANCELLED");
    assert_eq!(cancelled.action, None);
    let picker = dispatch(
        &api,
        &ctx,
        command("app.pick_folder").expect("row"),
        json!({}),
    )
    .await
    .expect_err("picker failed");
    assert_eq!(picker.code, "DSK_PICKER_UNAVAILABLE");
    assert_eq!(picker.action, Some(ordin_types::RepairAction::TryAgain));
}

// OrdinDesktop.md DSK-FO-1: `app.pick_files` cancelled answers no files; a picker that fails to open
// is `DSK_PICKER_UNAVAILABLE`.
// spec: ordin-desktop/components/OrdinDesktop#DSK-FO-1
#[tokio::test]
async fn app_pick_files_cancelled_and_unavailable() {
    let dir = TempDir::new("pick-files");
    let shell = Arc::new(FakeShell::default());
    shell.files.lock().unwrap().push_back(None);
    shell
        .files
        .lock()
        .unwrap()
        .push_back(Some(std::path::PathBuf::from("/tmp/a.md")));
    let api = api_with(&dir, shell, Arc::new(FakeOpener::default())).await;
    let ctx = context();
    let pick = || {
        dispatch(
            &api,
            &ctx,
            command("app.pick_files").expect("row"),
            json!({}),
        )
    };
    assert_eq!(pick().await.expect("cancelled"), json!({ "files": [] }));
    assert_eq!(
        pick().await.expect("chosen"),
        json!({ "files": ["/tmp/a.md"] })
    );

    let dir = TempDir::new("pick-files-fails");
    let shell = Arc::new(FakeShell {
        picker_fails: true,
        ..FakeShell::default()
    });
    let api = api_with(&dir, shell, Arc::new(FakeOpener::default())).await;
    let failed = dispatch(
        &api,
        &ctx,
        command("app.pick_files").expect("row"),
        json!({}),
    )
    .await
    .expect_err("picker failed");
    assert_eq!(failed.code, "DSK_PICKER_UNAVAILABLE");
}

// Smoke (§7.3 row *ordin desktop*, the part with no window): an empty data root with no
// organisation profile constructs the modules in order with defaults, starts the background work of
// step 4 (the Setup Assistant's start checks among it) and quits within 3 s with nothing running.
#[tokio::test]
async fn smoke_start_on_an_empty_data_root_and_quit_within_three_seconds() {
    let dir = TempDir::new("smoke");
    let mut runner = ModuleRunner::new(inputs(&dir));
    construct(&mut runner).await.expect("step 3");
    let core = Core::from_runner(runner).await.expect("step 4");
    let relay = core.modules.hook_relay.clone().expect("row 3.23");
    if cfg!(unix) {
        assert!(
            std::path::Path::new(relay.endpoint()).exists(),
            "hook_relay.start() bound its channel"
        );
    }
    assert_eq!(core.running_local_sessions(), 0);
    let started = Instant::now();
    let after = core.quit(QuitReason::PersonQuit).await;
    assert_eq!(after, AfterQuit::Exit);
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "quit took {:?}",
        started.elapsed()
    );
    assert!(core.connector_cancel.is_cancelled() && core.shutdown_token.is_cancelled());
}

/// The window's updater on a computer where another copy of ordin is installed.
struct OtherCopy {
    other: PathBuf,
}

#[async_trait::async_trait]
impl ordin_setup::AppUpdater for OtherCopy {
    async fn check(
        &self,
        _feed_url: &reqwest::Url,
    ) -> Result<Option<ordin_setup::UpdateOffer>, ordin_setup::UpdaterError> {
        Ok(None)
    }
    async fn download(
        &self,
        _offer: &ordin_setup::UpdateOffer,
    ) -> Result<(), ordin_setup::UpdaterError> {
        Ok(())
    }
    async fn install_and_restart(&self) -> Result<(), ordin_setup::UpdaterError> {
        Ok(())
    }
    async fn install_on_exit(&self) -> Result<(), ordin_setup::UpdaterError> {
        Ok(())
    }
    fn install_kind(&self) -> ordin_setup::InstallKind {
        ordin_setup::InstallKind::PerUser
    }
    fn other_install(&self) -> Option<PathBuf> {
        Some(self.other.clone())
    }
}

// Scenario: Edge case — a second install is reported at start (DSK-SC-1, SVC-SC-1). The start checks
// run on their own task, so `setup.status` is read until their progress has arrived.
#[tokio::test]
async fn edge_case_a_second_install_is_reported_at_start_across_the_service_api() {
    let dir = TempDir::new("second-install");
    let folder = dir.path().join("Applications");
    let mut core_inputs = inputs(&dir);
    core_inputs.updater = Some(Arc::new(OtherCopy {
        other: folder.join("ordin.app"),
    }));
    let mut runner = ModuleRunner::new(core_inputs);
    construct(&mut runner).await.expect("step 3");
    let core = Core::from_runner(runner).await.expect("step 4");
    let api = core.modules.service_api.clone().expect("row 3.48");
    let limit = Instant::now() + Duration::from_secs(30);
    let step = loop {
        let status = dispatch(
            &*api,
            &context(),
            command("setup.status").expect("row"),
            json!({}),
        )
        .await
        .expect("setup.status crosses the Service API with the start report's progress");
        let found = status["progress"]["steps"].as_array().and_then(|steps| {
            steps
                .iter()
                .find(|s| s["check"] == json!("second_install"))
                .cloned()
        });
        if let Some(step) = found {
            break step;
        }
        assert!(
            Instant::now() < limit,
            "no second_install step within 30 s: {status}"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert_eq!(step["state"], json!("failed"));
    assert_eq!(step["message_id"], json!("setup-step-second-install"));
    assert_eq!(step["problem"]["message_id"], json!("setup-second-install"));
    assert_eq!(
        step["problem"]["message_args"]["folder"],
        json!(folder.to_string_lossy())
    );
    // A failed start check does not stop start: the core is running and quits as usual.
    assert!(!core.shutdown_token.is_cancelled());
    assert_eq!(core.quit(QuitReason::PersonQuit).await, AfterQuit::Exit);
}

// Gherkin: Edge case — quit with nothing running does not ask; the journal is shut down.
#[tokio::test]
async fn shutdown_shuts_the_journal_down_and_releases_every_lease() {
    let dir = TempDir::new("shutdown");
    let mut runner = ModuleRunner::new(inputs(&dir));
    construct(&mut runner).await.expect("step 3");
    let core = Core::from_runner(runner).await.expect("step 4");
    let summary = core.shutdown(QuitReason::OperatingSystemEnding).await;
    assert!(summary.journal_shut_down);
    assert_eq!(summary.sessions_stopped + summary.sessions_interrupted, 0);
    // A second quit decision while the first runs does nothing more (10.1).
    assert!(matches!(
        core.quit.decide(QuitTrigger::Menu, 0),
        crate::shell::QuitDecision::Proceed(QuitReason::PersonQuit)
    ));
    assert_eq!(
        core.quit.decide(QuitTrigger::Menu, 0),
        crate::shell::QuitDecision::AlreadyRunning
    );
}

/// An opener the operating system refuses.
struct RefusingOpener;

impl UrlOpener for RefusingOpener {
    fn open(&self, _url: &str) -> Result<(), String> {
        Err("refused".to_owned())
    }
}

// Scenario: Error path — the browser cannot be opened (DSK-REC-38)
#[tokio::test]
async fn error_path_the_browser_cannot_be_opened() {
    let dir = TempDir::new("browser-refused");
    let runner = build_until(&dir, Row::Checker).await;
    let m = &runner.modules;
    let api = DesktopServiceApi::new(
        ApiModules {
            backend: m.backend,
            localisation: m.localisation.clone(),
            url_opener: Some(Arc::new(RefusingOpener)),
            folder_revealer: None,
            ..ApiModules::default()
        },
        Arc::new(DesktopErrorSentences {
            localisation: m.localisation.clone().expect("localisation"),
        }),
    );
    let link = "https://acme.slack.com/archives/C01234567/p1700000000123456";
    let error = dispatch(
        &api,
        &context(),
        command("app.open_slack_link").expect("row"),
        json!({ "url": link }),
    )
    .await
    .expect_err("refused");
    assert_eq!(error.code, "CRED_BROWSER_FAILED");
    assert_eq!(error.action, Some(ordin_types::RepairAction::TryAgain));
    // DSK-WEB-1: the same refusal for a page ordin names.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-WEB-1
    let error = api
        .app_open_web_page(OpenWebPage {
            page: WebPage::AtlassianApiTokens,
        })
        .expect_err("refused");
    assert_eq!(error.code, "CRED_BROWSER_FAILED");
    assert_eq!(error.action, Some(ordin_types::RepairAction::TryAgain));
}

// Scenario: Happy path — a support export is saved (DSK-REC-41); Error path — cancelled.
#[tokio::test]
async fn a_support_export_is_saved_or_cancelled() {
    let dir = TempDir::new("support-export");
    let target = dir.path().join("ordin-support.jsonl");
    let shell = Arc::new(FakeShell {
        save_to: Some(target.clone()),
        ..FakeShell::default()
    });
    let api = api_with(&dir, shell, Arc::new(FakeOpener::default())).await;
    let ctx = context();
    let run = ordin_types::RunId::new();
    let saved = dispatch(
        &api,
        &ctx,
        command("diagnostics.support_export").expect("row"),
        json!({ "run_ids": [run] }),
    )
    .await;
    match saved {
        Ok(out) => {
            assert_eq!(out["saved_path"], json!(target.to_string_lossy()));
            assert!(target.exists());
            // DSK-LOG-5: the log part follows the journal's lines in the same file.
            let saved = std::fs::read_to_string(&target).expect("the saved file");
            assert!(
                saved.contains(r#""record":"logs_not_open""#)
                    || saved.contains(r#""record":"log_line""#),
                "{saved}"
            );
        }
        // A run the journal has no entry for is the Journal's own refusal.
        Err(error) => assert!(error.code.starts_with("JRNL_"), "{}", error.code),
    }
    let cancel_dir = TempDir::new("support-export-cancel");
    let api = api_with(
        &cancel_dir,
        Arc::new(FakeShell::default()),
        Arc::new(FakeOpener::default()),
    )
    .await;
    let cancelled = dispatch(
        &api,
        &ctx,
        command("diagnostics.support_export").expect("row"),
        json!({ "run_ids": [run] }),
    )
    .await
    .expect_err("cancelled or refused");
    assert!(
        cancelled.code == "DSK_DIALOG_CANCELLED" || cancelled.code.starts_with("JRNL_"),
        "{}",
        cancelled.code
    );
}

#[test]
fn a_lower_running_version_is_a_downgrade() {
    assert!(crate::core::downgraded("0.2.0", "0.3.0"));
    assert!(!crate::core::downgraded("0.3.0", "0.3.0"));
    assert!(!crate::core::downgraded("0.4.0", "0.3.0"));
    assert!(!crate::core::downgraded("0.2.0", "not-a-version"));
}

// Scenario: Error path — no client certificate name in the profile (DSK-R1-1): no picker opens.
#[tokio::test]
async fn error_path_a_certificate_needs_the_profile_name() {
    let dir = TempDir::new("certificate-name");
    let runner = build_until(&dir, Row::Checker).await;
    let m = &runner.modules;
    let shell = Arc::new(FakeShell {
        files: Mutex::new(std::collections::VecDeque::from([Some(
            dir.path().join("client.pem"),
        )])),
        ..FakeShell::default()
    });
    let api = DesktopServiceApi::new(
        ApiModules {
            backend: m.backend,
            localisation: m.localisation.clone(),
            identity: m.identity.clone(),
            profile: m.profile.clone(),
            shell: Some(shell.clone()),
            ..ApiModules::default()
        },
        Arc::new(DesktopErrorSentences {
            localisation: m.localisation.clone().expect("localisation"),
        }),
    );
    let error = dispatch(
        &api,
        &context(),
        command("identity.import_client_certificate").expect("row"),
        json!({}),
    )
    .await
    .expect_err("no name");
    assert_eq!(error.code, "CRED_PROVIDER_NOT_CONFIGURED");
    assert_eq!(shell.files.lock().unwrap().len(), 1, "no picker was opened");
}

// Scenario: Happy path — a saved knowledge page reaches memory (DSK-KS-1). Step 4 starts the
// Knowledge Service's memory-index task, so the page is handed to memory with no other call. This
// build has no memory models, so memory answers `MEM_MODEL_UNAVAILABLE` and the page waits for the
// next attempt; the end-to-end job proves the recall with the models.
#[tokio::test]
async fn a_saved_knowledge_page_is_handed_to_memory_after_start() {
    let dir = TempDir::new("knowledge-index");
    let mut runner = ModuleRunner::new(inputs(&dir));
    construct(&mut runner).await.expect("step 3");
    let core = Core::from_runner(runner).await.expect("step 4");
    let m = &core.modules;
    let workspace = m
        .workspaces
        .clone()
        .expect("row 3.35")
        .create("Northwind".to_owned())
        .await
        .expect("a workspace");
    let page = m
        .knowledge
        .clone()
        .expect("row 3.38")
        .write_page(
            ordin_types::domain::places::KnowledgeAuthor::Person,
            ordin_knowledge::WritePage {
                workspace_id: workspace.id,
                page_id: None,
                title: "Supplier terms".to_owned(),
                body_markdown: "Kestrel pays in 30 days.".to_owned(),
                sources: Vec::new(),
                run_id: None,
                tags: None,
                aliases: None,
                page_type: None,
                description: None,
                folder: None,
            },
        )
        .await
        .expect("a page");
    let pool = m
        .journal
        .clone()
        .expect("row 3.1")
        .datastore()
        .sqlite()
        .cloned()
        .expect("the desktop's SQLite datastore");
    let started = Instant::now();
    let attempts = loop {
        let (attempts, indexed): (i64, Option<i64>) = sqlx::query_as(
            "SELECT memory_index_attempts, memory_indexed_version FROM knowledge_pages WHERE id = ?1",
        )
        .bind(page.to_string())
        .fetch_one(&pool)
        .await
        .expect("the page's row");
        if attempts > 0 || indexed.is_some() {
            break attempts;
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the memory-index task did not take the page"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    assert_eq!(
        attempts, 1,
        "memory was asked once and refused for want of models"
    );
    let _ = core.quit(QuitReason::PersonQuit).await;
    assert!(core.shutdown_token.is_cancelled());
}

/// The log lines of the current thread, for the test that installs it; a `#[tokio::test]` runs every
/// task it spawns on that thread.
#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Lines {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Lines {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }
}

// Scenario: Happy path — after a new application version is indexed, start re-plans the agents of the
// bundled repository (DSK-PKG-1, PackageCatalogue.md PKG-REC-3 item 4). An agent installed from the
// bundled repository by an earlier version is `ready`; step 4 starts the Package Catalogue's notices
// loop once `catalogue.start` has indexed the bundled catalogue, and its start sweep re-plans that
// agent. The agent here is no longer in the bundled catalogue, so the re-plan finds no candidate and
// says so (`agent.update_unavailable`); before DSK-PKG-1 nothing started the loop and the agent was
// never looked at.
// spec: ordin-desktop/components/OrdinDesktop#DSK-PKG-1
#[tokio::test]
async fn happy_path_start_re_plans_an_agent_of_the_bundled_repository() {
    let lines = Lines::default();
    let writer = lines.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_max_level(tracing::Level::INFO)
        .with_writer(move || writer.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);

    let dir = TempDir::new("package-sweep");
    // A bundled catalogue that `catalogue.start` can index: one rule.
    let rules = dir.path().join("bundled-catalogue/models/@default/rules");
    std::fs::create_dir_all(&rules).expect("the bundled catalogue");
    std::fs::write(
        rules.join("plain.md"),
        "---\napiVersion: ai.enterprise/v1\nkind: rule\nmetadata:\n  id: urn:ordin:default:rules:plain\n  name: Plain\n  version: 1.0.0\n  owner: ordin\n---\nWrite plainly.\n",
    )
    .expect("a bundled rule");
    let mut runner = ModuleRunner::new(inputs(&dir));
    construct(&mut runner).await.expect("step 3");
    let pool = runner
        .modules
        .journal
        .clone()
        .expect("row 3.1")
        .datastore()
        .sqlite()
        .cloned()
        .expect("the desktop's SQLite datastore");
    let id = ordin_types::AgentInstanceId::new();
    let folder = dir.path().join("agents").join(id.to_string());
    sqlx::query(
        "INSERT INTO agent_instances (id, display_name, package_name, package_version, \
         agent_repository_id, \"commit\", agent_folder_path, lock_file_path, audit_result, authority, \
         parsed_declaration_ref, is_trial_of_own_draft, status, installed_at, agent_identifier, \
         plan_hash, harness) VALUES (?1, 'Document agent', 'document-agent', '0.1.0', ?2, 'ordin-0.1.0', \
         ?3, ?4, 'passed', 'document_only', 'declaration', 0, 'ready', '2026-01-10T00:00:00.000Z', \
         'urn:ordin:default:workspaces:document-agent', 'an-earlier-plan', 'claude_code')",
    )
    .bind(id.to_string())
    .bind(ordin_resolver::model::BUNDLED_REPOSITORY_ID.to_string())
    .bind(folder.to_string_lossy().into_owned())
    .bind(folder.join("ordin.lock").to_string_lossy().into_owned())
    .execute(&pool)
    .await
    .expect("an agent from the bundled repository, installed by an earlier version");

    let core = Core::from_runner(runner).await.expect("step 4");
    let started = Instant::now();
    loop {
        let text = lines.text();
        let swept = text
            .lines()
            .any(|l| l.contains("agent.update") && l.contains(&id.to_string()));
        if swept {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the start sweep did not re-plan the agent from the bundled repository; log:\n{text}"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let _ = core.quit(QuitReason::PersonQuit).await;
    assert!(core.shutdown_token.is_cancelled());
}

#[derive(Default)]
struct FakeRevealer {
    shown: Mutex<Vec<PathBuf>>,
    refuse: bool,
}

impl crate::service_api::FolderRevealer for FakeRevealer {
    fn reveal(&self, path: &std::path::Path) -> Result<(), String> {
        if self.refuse {
            // As a real opener may: the message quotes the path.
            return Err(format!("no file manager for {}", path.display()));
        }
        self.shown.lock().unwrap().push(path.to_path_buf());
        Ok(())
    }
}

/// Every module wired, with a revealer the test holds.
async fn api_with_revealer(
    dir: &TempDir,
    revealer: Arc<FakeRevealer>,
) -> (DesktopServiceApi, ModuleRunner) {
    let runner = crate::wiring_tests::wire_all(dir).await;
    let m = &runner.modules;
    let sentences = Arc::new(DesktopErrorSentences {
        localisation: m.localisation.clone().expect("localisation"),
    });
    let api = DesktopServiceApi::new(
        ApiModules {
            backend: m.backend,
            journal: m.journal.clone(),
            localisation: m.localisation.clone(),
            files: m.files.clone(),
            workspaces: m.workspaces.clone(),
            // `knowledge.write` and `knowledge.list` are answered only with the Knowledge Service
            // (plan 41 FU-010: without it they were SVC_NOT_IN_THIS_VERSION).
            knowledge: m.knowledge.clone(),
            folder_revealer: Some(revealer),
            ..ApiModules::default()
        },
        sentences,
    );
    (api, runner)
}

// DSK-SIF-1, DSK-SIF-2: the item is shown in its folder; a missing one never reaches the revealer;
// a refusal is FILE_REVEAL_FAILED and its log line holds no path.
// spec: ordin-desktop/components/OrdinDesktop#DSK-SIF-1
// spec: ordin-desktop/components/OrdinDesktop#DSK-SIF-2
#[tokio::test]
async fn show_in_folder_reveals_the_item_and_refuses_without_a_path_in_the_log() {
    let lines = Lines::default();
    let writer = lines.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_max_level(tracing::Level::INFO)
        .with_writer(move || writer.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);

    let dir = TempDir::new("show-in-folder");
    let revealer = Arc::new(FakeRevealer::default());
    let (api, _runner) = api_with_revealer(&dir, revealer.clone()).await;
    let ctx = context();
    let folder = dir.path().join("Pay");
    std::fs::create_dir_all(folder.join("designs")).unwrap();
    std::fs::write(folder.join("designs/a.md"), "a").unwrap();
    let place = dispatch(
        &api,
        &ctx,
        command("files.add_place").expect("row"),
        json!({ "path": folder.to_string_lossy(), "friendly_name": "Pay" }),
    )
    .await
    .expect("added");
    let show = |path: &str| {
        dispatch(
            &api,
            &ctx,
            command("files.show_in_folder").expect("row"),
            json!({ "place_id": place["id"], "path": path }),
        )
    };

    assert_eq!(show("designs/a.md").await.expect("shown"), json!({}));
    let root = PathBuf::from(place["path"].as_str().unwrap());
    assert_eq!(
        revealer.shown.lock().unwrap().as_slice(),
        [root.join("designs/a.md")]
    );
    show("").await.expect("the place's own folder");
    assert_eq!(revealer.shown.lock().unwrap().last(), Some(&root));

    assert_eq!(show("gone.md").await.unwrap_err().code, "FILE_NOT_FOUND");
    assert_eq!(
        show("../x").await.unwrap_err().code,
        "FILE_PATH_ESCAPES_PLACE"
    );
    assert_eq!(revealer.shown.lock().unwrap().len(), 2);

    let refusing = Arc::new(FakeRevealer {
        refuse: true,
        ..FakeRevealer::default()
    });
    let dir2 = TempDir::new("show-in-folder-refused");
    let (api2, _runner2) = api_with_revealer(&dir2, refusing).await;
    let folder2 = dir2.path().join("Secret folder name");
    std::fs::create_dir_all(&folder2).unwrap();
    std::fs::write(folder2.join("private-name.md"), "a").unwrap();
    let place2 = dispatch(
        &api2,
        &ctx,
        command("files.add_place").expect("row"),
        json!({ "path": folder2.to_string_lossy(), "friendly_name": null }),
    )
    .await
    .expect("added");
    let refused = dispatch(
        &api2,
        &ctx,
        command("files.show_in_folder").expect("row"),
        json!({ "place_id": place2["id"], "path": "private-name.md" }),
    )
    .await
    .unwrap_err();
    assert_eq!(refused.code, "FILE_REVEAL_FAILED");
    assert_eq!(refused.action, Some(ordin_types::RepairAction::TryAgain));
    let text = lines.text();
    let line = text
        .lines()
        .find(|l| l.contains("folder_reveal_failed"))
        .expect("logged");
    assert!(
        !line.contains("private-name") && !line.contains("Secret folder"),
        "{line}"
    );
}

// FileService.md *Service API command (added)*: `files.move` through the program, a place outside
// the workspace refused, a workspace in the Bin refused.
// spec: ordin-desktop/components/FileService#FS-MV-1
#[tokio::test]
async fn files_move_checks_the_workspace_and_its_places() {
    let dir = TempDir::new("files-move");
    let (api, runner) = api_with_revealer(&dir, Arc::new(FakeRevealer::default())).await;
    let ctx = context();
    let call = |name: &'static str, input: serde_json::Value| {
        let api = &api;
        let ctx = &ctx;
        async move { dispatch(api, ctx, command(name).expect("row"), input).await }
    };
    let workspace = call("workspaces.create", json!({ "name": "Pay" }))
        .await
        .expect("created");
    let places = runner
        .modules
        .workspaces
        .clone()
        .unwrap()
        .places(serde_json::from_value(workspace["id"].clone()).unwrap())
        .await
        .unwrap();
    let own = places
        .iter()
        .find(|p| p.kind == ordin_types::domain::PlaceKind::WorkspaceFolder)
        .expect("the workspace's own folder");
    std::fs::write(std::path::Path::new(&own.path).join("a.md"), "a").unwrap();
    // SVC-GR-6: an own file goes only into a group; "designs" is made as one first.
    call(
        "workspaces.create_group",
        json!({ "workspace_id": workspace["id"], "parent": "", "name": "designs" }),
    )
    .await
    .expect("the group");
    let moved = call(
        "files.move",
        json!({ "workspace_id": workspace["id"], "from_place": own.id, "from": "a.md",
                "to_place": own.id, "to_folder": "designs/", "on_clash": "ask" }),
    )
    .await
    .expect("moved");
    assert_eq!(moved["path"], json!("designs/a.md"));

    // SVC-GR-6 (amended 2026-12-08): a folder dragged within Knowledge is moved, not refused as no
    // group, and no group is made for it.
    let knowledge = std::path::Path::new(&own.path).join("knowledge");
    std::fs::create_dir_all(knowledge.join("Payments")).unwrap();
    std::fs::create_dir_all(knowledge.join("Finance")).unwrap();
    std::fs::write(knowledge.join("Payments/cards.md"), "c").unwrap();
    let moved = call(
        "files.move",
        json!({ "workspace_id": workspace["id"], "from_place": own.id, "from": "knowledge/Payments",
                "to_place": own.id, "to_folder": "knowledge/Finance/", "on_clash": "ask" }),
    )
    .await
    .expect("moved within Knowledge");
    assert_eq!(moved["path"], json!("knowledge/Finance/Payments/"));
    assert!(knowledge.join("Finance/Payments/cards.md").is_file());
    let groups = call(
        "workspaces.groups",
        json!({ "workspace_id": workspace["id"], "parent": "" }),
    )
    .await
    .expect("groups");
    assert!(
        !groups.to_string().contains("knowledge"),
        "no group is made for Knowledge: {groups}"
    );

    let stranger = dir.path().join("Elsewhere");
    std::fs::create_dir_all(&stranger).unwrap();
    let other = call(
        "files.add_place",
        json!({ "path": stranger.to_string_lossy(), "friendly_name": null }),
    )
    .await
    .expect("added");
    let outside = call(
        "files.move",
        json!({ "workspace_id": workspace["id"], "from_place": own.id, "from": "designs/a.md",
                "to_place": other["id"], "to_folder": "", "on_clash": "ask" }),
    )
    .await
    .unwrap_err();
    assert_eq!(outside.code, "FILE_PLACE_NOT_FOUND");

    call(
        "workspaces.move_to_bin",
        json!({ "workspace_id": workspace["id"] }),
    )
    .await
    .expect("binned");
    let binned = call(
        "files.move",
        json!({ "workspace_id": workspace["id"], "from_place": own.id, "from": "designs/a.md",
                "to_place": own.id, "to_folder": "", "on_clash": "ask" }),
    )
    .await
    .unwrap_err();
    assert_eq!(binned.code, "FILE_MOVE_PLACE_REFUSED");
}

// ServiceApi.md SVC-FO-1 to SVC-FO-4: the folder commands through the program, a place outside the
// workspace refused, a workspace in the Bin refused.
// spec: ordin-desktop/components/ServiceApi#SVC-FO-4
#[tokio::test]
async fn folder_commands_check_the_workspace_and_its_places() {
    let dir = TempDir::new("folder-commands");
    let (api, runner) = api_with_revealer(&dir, Arc::new(FakeRevealer::default())).await;
    let ctx = context();
    let call = |name: &'static str, input: serde_json::Value| {
        let api = &api;
        let ctx = &ctx;
        async move { dispatch(api, ctx, command(name).expect("row"), input).await }
    };
    let workspace = call("workspaces.create", json!({ "name": "Pay" }))
        .await
        .expect("created");
    let places = runner
        .modules
        .workspaces
        .clone()
        .unwrap()
        .places(serde_json::from_value(workspace["id"].clone()).unwrap())
        .await
        .unwrap();
    let own = places
        .iter()
        .find(|p| p.kind == ordin_types::domain::PlaceKind::WorkspaceFolder)
        .expect("the workspace's own folder");
    let w = workspace["id"].clone();

    // SVC-FO-1
    let made = call(
        "files.create_folder",
        json!({ "workspace_id": w, "place_id": own.id, "parent": "", "name": "designs" }),
    )
    .await
    .expect("created");
    assert_eq!(made["path"], json!("designs/"));
    assert_eq!(made["is_folder"], json!(true));
    let bad = call(
        "files.create_folder",
        json!({ "workspace_id": w, "place_id": own.id, "parent": "", "name": "CON" }),
    )
    .await
    .unwrap_err();
    assert_eq!(bad.code, "FILE_NAME_INVALID");
    std::fs::write(std::path::Path::new(&own.path).join("designs/a.md"), "a").unwrap();

    // spec: ordin-desktop/components/ServiceApi#SVC-ND-1
    let document = call(
        "files.create_document",
        json!({ "workspace_id": w, "place_id": own.id, "folder": "designs/", "name": "monday" }),
    )
    .await
    .expect("made");
    assert_eq!(document["path"], json!("designs/monday.md"));
    let taken = call(
        "files.create_document",
        json!({ "workspace_id": w, "place_id": own.id, "folder": "designs/", "name": "Monday.md" }),
    )
    .await
    .unwrap_err();
    assert_eq!(taken.code, "FILE_MOVE_NAME_TAKEN");
    let nameless = call(
        "files.create_document",
        json!({ "workspace_id": w, "place_id": own.id, "folder": "designs/" }),
    )
    .await
    .unwrap_err();
    assert_eq!(nameless.code, "SVC_INPUT_INVALID");
    // A group with no folder on disk gets it with its first document.
    call(
        "workspaces.create_group",
        json!({ "workspace_id": w, "parent": "", "name": "meetings" }),
    )
    .await
    .expect("a group");
    call(
        "files.create_document",
        json!({ "workspace_id": w, "place_id": own.id, "folder": "meetings/", "name": "monday" }),
    )
    .await
    .expect("made in the group");
    assert!(std::path::Path::new(&own.path)
        .join("meetings/monday.md")
        .is_file());

    // SVC-FO-2
    let renamed = call(
        "files.rename",
        json!({ "workspace_id": w, "place_id": own.id, "path": "designs/", "new_name": "plans" }),
    )
    .await
    .expect("renamed");
    assert_eq!(renamed["path"], json!("plans/"));

    // SVC-FO-3
    let ticket = call(
        "files.move_folder_to_bin",
        json!({ "workspace_id": w, "place_id": own.id, "path": "plans/" }),
    )
    .await
    .expect("binned");
    assert_eq!(ticket["path"], json!("plans/"));
    // `a.md`, and the document made above.
    assert_eq!(ticket["files"].as_array().unwrap().len(), 2);
    assert!(!std::path::Path::new(&own.path).join("plans").exists());
    let back = call("files.restore_folder_from_bin", json!({ "ticket": ticket }))
        .await
        .expect("restored");
    assert_eq!(back["path"], json!("plans/"));
    assert!(std::path::Path::new(&own.path).join("plans/a.md").exists());

    // SVC-FO-4: a place not of the workspace.
    let stranger = dir.path().join("Elsewhere");
    std::fs::create_dir_all(&stranger).unwrap();
    let other = call(
        "files.add_place",
        json!({ "path": stranger.to_string_lossy(), "friendly_name": null }),
    )
    .await
    .expect("added");
    let outside = call(
        "files.rename",
        json!({ "workspace_id": w, "place_id": other["id"], "path": "a/", "new_name": "b" }),
    )
    .await
    .unwrap_err();
    assert_eq!(outside.code, "FILE_PLACE_NOT_FOUND");

    // SVC-FO-4: a workspace in the Bin.
    call("workspaces.move_to_bin", json!({ "workspace_id": w }))
        .await
        .expect("binned");
    let binned = call(
        "files.move_folder_to_bin",
        json!({ "workspace_id": w, "place_id": own.id, "path": "plans/" }),
    )
    .await
    .unwrap_err();
    assert_eq!(binned.code, "FILE_FOLDER_PLACE_REFUSED");
}

// ServiceApi.md SVC-FO-5 and SVC-FO-6: a page written into a folder is listed with its own folder.
// spec: ordin-desktop/components/ServiceApi#SVC-FO-6
#[tokio::test]
async fn knowledge_write_takes_a_folder() {
    let dir = TempDir::new("knowledge-folder");
    let (api, _runner) = api_with_revealer(&dir, Arc::new(FakeRevealer::default())).await;
    let ctx = context();
    let call = |name: &'static str, input: serde_json::Value| {
        let api = &api;
        let ctx = &ctx;
        async move { dispatch(api, ctx, command(name).expect("row"), input).await }
    };
    let workspace = call("workspaces.create", json!({ "name": "Pay" }))
        .await
        .expect("created");
    let w = workspace["id"].clone();
    call(
        "knowledge.write",
        json!({ "workspace_id": w, "title": "Rates", "body_markdown": "Body.", "folder": "suppliers" }),
    )
    .await
    .expect("written");
    let listed = call("knowledge.list", json!({ "workspace_id": w }))
        .await
        .expect("listed");
    let page = listed["this_workspace"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["title"] == json!("Rates"))
        .expect("the page")
        .clone();
    assert_eq!(page["own_folder"], json!("suppliers"));
    let refused = call(
        "knowledge.write",
        json!({ "workspace_id": w, "title": "X", "body_markdown": "Body.", "folder": "a/b/c/d/e" }),
    )
    .await
    .unwrap_err();
    assert_eq!(refused.code, "KNOW_FOLDER_INVALID");
}

// ServiceApi.md SVC-LF-1, SVC-LF-2, SVC-LF-4 to SVC-LF-6: filing a link through the program, adding
// a link in a folder, an unknown link, and a folder binned and put back with its links.
// spec: ordin-desktop/components/ServiceApi#SVC-LF-1
// spec: ordin-desktop/components/ServiceApi#SVC-LF-4
// spec: ordin-desktop/components/ServiceApi#SVC-LF-5
// spec: ordin-desktop/components/ServiceApi#SVC-LF-6
#[tokio::test]
async fn links_are_filed_in_folders_and_follow_a_bin_and_undo() {
    let dir = TempDir::new("link-filing");
    let (api, runner) = api_with_revealer(&dir, Arc::new(FakeRevealer::default())).await;
    let ctx = context();
    let call = |name: &'static str, input: serde_json::Value| {
        let api = &api;
        let ctx = &ctx;
        async move { dispatch(api, ctx, command(name).expect("row"), input).await }
    };
    let workspace = call("workspaces.create", json!({ "name": "Pay" }))
        .await
        .expect("created");
    let w = workspace["id"].clone();
    let places = runner
        .modules
        .workspaces
        .clone()
        .unwrap()
        .places(serde_json::from_value(w.clone()).unwrap())
        .await
        .unwrap();
    let own = places
        .iter()
        .find(|p| p.kind == ordin_types::domain::PlaceKind::WorkspaceFolder)
        .expect("the workspace's own folder");
    std::fs::create_dir_all(std::path::Path::new(&own.path).join("designs/a")).unwrap();
    std::fs::write(std::path::Path::new(&own.path).join("designs/a/n.md"), "n").unwrap();
    let folder = |name: &str| {
        let path = dir.path().join(name);
        std::fs::create_dir_all(&path).unwrap();
        path.to_string_lossy().into_owned()
    };
    let links = || async {
        call("workspaces.links", json!({ "workspace_id": w }))
            .await
            .expect("links")
    };
    let filed_in = |links: &serde_json::Value, id: &serde_json::Value| {
        links
            .as_array()
            .unwrap()
            .iter()
            .find(|l| &l["id"] == id)
            .expect("the link")["filed_in"]
            .clone()
    };

    // SVC-LF-1 and SVC-LF-2: file and read back.
    let l1 = call(
        "workspaces.add_link",
        json!({ "workspace_id": w, "location": { "kind": "local_folder", "path": folder("One") }, "display_name": null }),
    )
    .await
    .expect("added");
    assert_eq!(l1["filed_in"], json!(""));
    let filed = call(
        "workspaces.file_link",
        json!({ "source_link_id": l1["id"], "folder": "designs/a" }),
    )
    .await
    .expect("filed");
    assert_eq!(filed["filed_in"], json!("designs/a"));
    assert_eq!(filed_in(&links().await, &l1["id"]), json!("designs/a"));

    // An unknown link, and a folder that is not there.
    let unknown = call(
        "workspaces.file_link",
        json!({ "source_link_id": "0192a1d0-1111-7222-8333-444455556666", "folder": "" }),
    )
    .await
    .unwrap_err();
    assert_eq!(unknown.code, "WS_LINK_NOT_FOUND");
    let nowhere = call(
        "workspaces.file_link",
        json!({ "source_link_id": l1["id"], "folder": "nowhere" }),
    )
    .await
    .unwrap_err();
    assert_eq!(nowhere.code, "WS_LINK_FOLDER_NOT_FOUND");

    // SVC-LF-4: add in a folder; a folder that is not there adds nothing.
    let l2 = call(
        "workspaces.add_link",
        json!({ "workspace_id": w, "location": { "kind": "local_folder", "path": folder("Two") }, "display_name": null, "folder": "designs/a" }),
    )
    .await
    .expect("added in a folder");
    assert_eq!(l2["filed_in"], json!("designs/a"));
    let refused = call(
        "workspaces.add_link",
        json!({ "workspace_id": w, "location": { "kind": "local_folder", "path": folder("Three") }, "display_name": null, "folder": "nowhere" }),
    )
    .await
    .unwrap_err();
    assert_eq!(refused.code, "WS_LINK_FOLDER_NOT_FOUND");
    assert_eq!(links().await.as_array().unwrap().len(), 2);

    // SVC-LF-5 and SVC-LF-6: bin and Undo.
    let ticket = call(
        "files.move_folder_to_bin",
        json!({ "workspace_id": w, "place_id": own.id, "path": "designs/" }),
    )
    .await
    .expect("binned");
    let now = links().await;
    assert_eq!(filed_in(&now, &l1["id"]), json!(""));
    assert_eq!(filed_in(&now, &l2["id"]), json!(""));
    call(
        "files.restore_folder_from_bin",
        json!({ "ticket": ticket, "workspace_id": w }),
    )
    .await
    .expect("restored");
    let now = links().await;
    assert_eq!(filed_in(&now, &l1["id"]), json!("designs/a"));
    assert_eq!(filed_in(&now, &l2["id"]), json!("designs/a"));
}

// ServiceApi.md SVC-GR-1 to SVC-GR-6: a group of links with no folder, an own file moved and
// imported into it makes its folder, a move into no group sends nothing, then rename, bin and Undo.
// spec: ordin-desktop/components/ServiceApi#SVC-GR-1
// spec: ordin-desktop/components/ServiceApi#SVC-GR-2
// spec: ordin-desktop/components/ServiceApi#SVC-GR-3
// spec: ordin-desktop/components/ServiceApi#SVC-GR-4
// spec: ordin-desktop/components/ServiceApi#SVC-GR-5
// spec: ordin-desktop/components/ServiceApi#SVC-GR-6
#[tokio::test]
async fn groups_through_the_program_and_own_files_into_them() {
    let dir = TempDir::new("groups");
    let (api, runner) = api_with_revealer(&dir, Arc::new(FakeRevealer::default())).await;
    let ctx = context();
    let call = |name: &'static str, input: serde_json::Value| {
        let api = &api;
        let ctx = &ctx;
        async move { dispatch(api, ctx, command(name).expect("row"), input).await }
    };
    let workspace = call("workspaces.create", json!({ "name": "Pay" }))
        .await
        .expect("created");
    let w = workspace["id"].clone();
    let places = runner
        .modules
        .workspaces
        .clone()
        .unwrap()
        .places(serde_json::from_value(w.clone()).unwrap())
        .await
        .unwrap();
    let own = places
        .iter()
        .find(|p| p.kind == ordin_types::domain::PlaceKind::WorkspaceFolder)
        .expect("the workspace's own folder");
    let root = std::path::PathBuf::from(&own.path);

    // Scenario: A group of links through the program (SVC-GR-1, SVC-GR-2).
    let made = call(
        "workspaces.create_group",
        json!({ "workspace_id": w, "parent": "", "name": "confluence" }),
    )
    .await
    .expect("made");
    assert_eq!(
        made,
        json!({ "path": "confluence", "name": "confluence", "has_folder": false })
    );
    let groups = call(
        "workspaces.groups",
        json!({ "workspace_id": w, "parent": "" }),
    )
    .await
    .expect("groups");
    assert_eq!(
        groups,
        json!([{ "path": "confluence", "name": "confluence", "has_folder": false }])
    );
    assert!(!root.join("confluence").exists());
    let again = call(
        "workspaces.create_group",
        json!({ "workspace_id": w, "parent": "", "name": "confluence" }),
    )
    .await
    .unwrap_err();
    assert_eq!(again.code, "WS_GROUP_EXISTS");

    // A move into no group: WS_GROUP_NOT_FOUND, and the file stays.
    std::fs::write(root.join("a.md"), "a").unwrap();
    let nowhere = call(
        "files.move",
        json!({ "workspace_id": w, "from_place": own.id, "from": "a.md",
                "to_place": own.id, "to_folder": "nowhere/", "on_clash": "ask" }),
    )
    .await
    .unwrap_err();
    assert_eq!(nowhere.code, "WS_GROUP_NOT_FOUND");
    assert!(root.join("a.md").exists());
    assert!(!root.join("nowhere").exists());

    // Scenario: Moving an own file into a group makes its folder (SVC-GR-6).
    let moved = call(
        "files.move",
        json!({ "workspace_id": w, "from_place": own.id, "from": "a.md",
                "to_place": own.id, "to_folder": "confluence/", "on_clash": "ask" }),
    )
    .await
    .expect("moved");
    assert_eq!(moved["path"], json!("confluence/a.md"));
    assert!(root.join("confluence/a.md").exists());

    // An import into a group with no folder makes it too (SVC-GR-6).
    call(
        "workspaces.create_group",
        json!({ "workspace_id": w, "parent": "", "name": "notes" }),
    )
    .await
    .expect("made");
    let source = dir.path().join("b.md");
    std::fs::write(&source, "b").unwrap();
    call(
        "files.import",
        json!({ "place_id": own.id, "folder": "notes/", "sources": [source.to_string_lossy()] }),
    )
    .await
    .expect("imported");
    assert!(root.join("notes/b.md").exists());
    let refused = call(
        "files.import",
        json!({ "place_id": own.id, "folder": "nowhere/", "sources": [source.to_string_lossy()] }),
    )
    .await
    .unwrap_err();
    assert_eq!(refused.code, "WS_GROUP_NOT_FOUND");
    assert!(!root.join("nowhere").exists());

    // SVC-GR-3 to SVC-GR-5: rename, bin and Undo a group with no folder.
    call(
        "workspaces.create_group",
        json!({ "workspace_id": w, "parent": "", "name": "jira" }),
    )
    .await
    .expect("made");
    let renamed = call(
        "workspaces.rename_group",
        json!({ "workspace_id": w, "path": "jira", "new_name": "tickets" }),
    )
    .await
    .expect("renamed");
    assert_eq!(
        renamed,
        json!({ "path": "tickets", "name": "tickets", "has_folder": false })
    );
    let ticket = call(
        "workspaces.bin_group",
        json!({ "workspace_id": w, "path": "tickets" }),
    )
    .await
    .expect("binned");
    assert_eq!(ticket["path"], json!("tickets"));
    assert!(ticket.get("folder_ticket").is_none());
    let listed = call(
        "workspaces.groups",
        json!({ "workspace_id": w, "parent": "" }),
    )
    .await
    .expect("groups");
    assert!(!listed
        .as_array()
        .unwrap()
        .iter()
        .any(|g| g["path"] == json!("tickets")));
    let restored = call("workspaces.restore_group", json!({ "ticket": ticket }))
        .await
        .expect("restored");
    assert_eq!(restored["path"], json!("tickets"));
    let gone = call(
        "workspaces.bin_group",
        json!({ "workspace_id": w, "path": "nowhere" }),
    )
    .await
    .unwrap_err();
    assert_eq!(gone.code, "WS_GROUP_NOT_FOUND");
}

/// The program with the Workspace Service, Ordin Host and preferences.json (DSK-AU).
/// The preferences file the wired program reads: `<data root>/preferences.json`, the data root
/// being `<dir>/data` (`wiring_tests::inputs`). Created so a test can write it before start.
fn preferences_file(dir: &TempDir) -> std::path::PathBuf {
    let data = dir.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    data.join("preferences.json")
}

async fn api_with_autonomy(dir: &TempDir) -> (DesktopServiceApi, ModuleRunner) {
    let runner = crate::wiring_tests::wire_all(dir).await;
    let m = &runner.modules;
    let sentences = Arc::new(DesktopErrorSentences {
        localisation: m.localisation.clone().expect("localisation"),
    });
    let api = DesktopServiceApi::new(
        ApiModules {
            backend: m.backend,
            journal: m.journal.clone(),
            localisation: m.localisation.clone(),
            workspaces: m.workspaces.clone(),
            ordin_host: m.ordin_host.clone(),
            preferences: Some(Arc::new(Preferences::new(
                runner.inputs.paths.preferences.clone(),
            ))),
            ..ApiModules::default()
        },
        sentences,
    );
    (api, runner)
}

// Scenario: A new install answers for the person (DSK-DR-1); an upgraded file without the
// `autonomy` key reads on too (DSK-DR-1 amends DSK-AU-1's "off after an upgrade").
// spec: ordin-desktop/components/OrdinDesktop#DSK-DR-1
#[tokio::test]
async fn happy_path_a_new_install_answers_for_the_person() {
    let dir = TempDir::new("autonomy-new");
    let path = preferences_file(&dir);
    assert!(Preferences::new(path).read().autonomy.enabled);
    // At start the program gives Ordin Host the saved value: on.
    let (_api, runner) = api_with_autonomy(&dir).await;
    assert!(runner
        .modules
        .ordin_host
        .clone()
        .unwrap()
        .autonomy_enabled());
}

// Scenario: An upgrade reads on (DSK-DR-1)
// spec: ordin-desktop/components/OrdinDesktop#DSK-DR-1
#[tokio::test]
async fn happy_path_an_upgrade_reads_on() {
    let dir = TempDir::new("autonomy-upgrade");
    let path = preferences_file(&dir);
    std::fs::write(
        &path,
        r#"{"format":1,"notifications":{"approvals":true,"finished_work":true,"questions":true,"draft_reviews":true,"handovers":true},"appearance":"system"}"#,
    )
    .unwrap();
    assert!(Preferences::new(path).read().autonomy.enabled);
    // At start the program gives Ordin Host the saved value: on.
    let (_api, runner) = api_with_autonomy(&dir).await;
    assert!(runner
        .modules
        .ordin_host
        .clone()
        .unwrap()
        .autonomy_enabled());
}

// Scenario: Happy path — turning it on reaches Ordin (DSK-AU-2); and DSK-AU-3: a workspace's switch
// is refused while the app's is off, and accepted once it is on.
// spec: ordin-desktop/components/OrdinDesktop#DSK-AU-2
// spec: ordin-desktop/components/OrdinDesktop#DSK-AU-3
#[tokio::test]
async fn happy_path_turning_it_on_reaches_ordin() {
    let dir = TempDir::new("autonomy-on");
    // DSK-DR-1 made the default on; this scenario starts from a person's saved off, which is kept
    // (DSK-DR-1, "A person's off is kept").
    std::fs::write(
        preferences_file(&dir),
        r#"{"format":1,"notifications":{"approvals":true,"finished_work":true,"questions":true,"draft_reviews":true,"handovers":true},"appearance":"system","autonomy":{"enabled":false}}"#,
    )
    .unwrap();
    let (api, runner) = api_with_autonomy(&dir).await;
    let host = runner.modules.ordin_host.clone().unwrap();
    // spec: ordin-desktop/components/OrdinDesktop#DSK-DR-1
    assert!(!host.autonomy_enabled());
    let ctx = context();
    let call = |name: &'static str, input: serde_json::Value| {
        let api = &api;
        let ctx = &ctx;
        async move { dispatch(api, ctx, command(name).expect("row"), input).await }
    };
    let section = call("settings.get", json!({ "section": "autonomous_decisions" }))
        .await
        .expect("section");
    assert_eq!(section["settings"][0]["key"], json!("autonomy.enabled"));
    assert_eq!(section["settings"][0]["value"], json!(false));
    assert_eq!(section["settings"].as_array().map(Vec::len), Some(1));
    let workspace = call("workspaces.create", json!({ "name": "Suppliers" }))
        .await
        .expect("created");
    let id = workspace["id"].clone();
    call(
        "workspaces.set_principles",
        json!({ "workspace_id": id, "principles": ["Customers first"], "boundaries": [] }),
    )
    .await
    .expect("saved");
    let refused = call(
        "workspaces.set_autonomy",
        json!({ "workspace_id": id, "on": true }),
    )
    .await
    .expect_err("refused while the app's switch is off");
    assert_eq!(refused.code, "SVC_INPUT_INVALID");

    let changed = call(
        "settings.change",
        json!({ "key": "autonomy.enabled", "value": true }),
    )
    .await
    .expect("changed");
    assert_eq!(changed["value"], json!(true));
    assert!(host.autonomy_enabled());
    let file: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&runner.inputs.paths.preferences).unwrap()).unwrap();
    assert_eq!(file["autonomy"], json!({ "enabled": true }));

    let on = call(
        "workspaces.set_autonomy",
        json!({ "workspace_id": id, "on": true }),
    )
    .await
    .expect("on");
    assert_eq!(on["autonomy_on"], json!(true));
    assert_eq!(on["principles"], json!(["Customers first"]));
    let read = call("workspaces.principles", json!({ "workspace_id": id }))
        .await
        .expect("read");
    assert_eq!(read["autonomy_on"], json!(true));
}

// Scenario: Error case — a value that is not a boolean (DSK-AU-2)
// spec: ordin-desktop/components/OrdinDesktop#DSK-AU-2
#[tokio::test]
async fn error_case_a_value_that_is_not_a_boolean() {
    let dir = TempDir::new("autonomy-invalid");
    let (api, runner) = api_with_autonomy(&dir).await;
    let before = std::fs::read(&runner.inputs.paths.preferences).ok();
    let invalid = dispatch(
        &api,
        &context(),
        command("settings.change").expect("row"),
        json!({ "key": "autonomy.enabled", "value": "yes" }),
    )
    .await
    .expect_err("invalid");
    assert_eq!(invalid.code, "DSK_PREFERENCE_VALUE_INVALID");
    assert_eq!(std::fs::read(&runner.inputs.paths.preferences).ok(), before);
    // The refused change leaves the switch as it was: on by default (DSK-DR-1).
    assert!(runner
        .modules
        .ordin_host
        .clone()
        .unwrap()
        .autonomy_enabled());
}
