//! DSK-LX-2's scenarios over a fake web host that plays the LeanIX page: what the page stores lives
//! in a profile that outlives the window (and the program), as the real web-view profile does.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use ordin_leanix::{CapturedPasses, SignInWindow, WindowError};
use reqwest::Url;
use secrecy::SecretString;
use tokio::sync::mpsc;

use super::*;

// Made-up JWT-shaped values (three base64url parts); not real passes.
// PASS ends in 2100, ENDED ended in 1970.
const PASS: &str = "eyJhbGciOiJub25lIn0.eyJleHAiOjQxMDI0NDQ4MDB9.c2ln";
const ENDED: &str = "eyJhbGciOiJub25lIn0.eyJleHAiOjF9.c2ln";
const RENEWAL: &str = "eyJhbGciOiJub25lIn0.eyJleHAiOjJ9.c2ln";
const PAGE: &str = "https://xx-1.leanix.net/AcmeWs/";
const WAIT: Duration = Duration::from_secs(5);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn page() -> Url {
    Url::parse(PAGE).expect("page")
}

/// The web-view profile: the page's local storage, kept until removed.
#[derive(Default)]
struct Profile {
    stored: Option<(String, String)>,
}

#[derive(Default)]
struct Calls {
    makes: Vec<(Url, bool)>,
    make_failures_left: u32,
    navigations: Vec<Url>,
    shows: u32,
    closes: u32,
    pauses: Vec<Duration>,
    removals: u32,
    removal_failures_left: u32,
    scripts: Vec<String>,
    visible: bool,
    exists: bool,
}

struct FakeHost {
    profile: Arc<Mutex<Profile>>,
    calls: Mutex<Calls>,
    reports: Mutex<Option<mpsc::UnboundedSender<Report>>>,
    /// When the window loads LeanIX, the page sends `LeftLeanix` (the organisation's sign-in).
    signed_out_page_leaves: bool,
}

impl FakeHost {
    fn new(profile: Arc<Mutex<Profile>>) -> Arc<Self> {
        Arc::new(Self {
            profile,
            calls: Mutex::new(Calls::default()),
            reports: Mutex::new(None),
            signed_out_page_leaves: false,
        })
    }

    fn send(&self, report: Report) {
        if let Some(tx) = lock(&self.reports).as_ref() {
            let _ = tx.send(report);
        }
    }

    /// The page has loaded: the web view says so, then the page reports its stored passes, if any.
    fn page_loaded(&self) {
        self.send(Report::Loaded);
        let stored = lock(&self.profile).stored.clone();
        match stored {
            Some((pass, renewal_pass)) => self.send(Report::Passes {
                workspace: "AcmeWs".into(),
                pass,
                renewal_pass,
            }),
            None if self.signed_out_page_leaves => self.send(Report::LeftLeanix),
            None => {}
        }
    }

    /// The person finishes signing in inside the shown window.
    fn person_signs_in(&self) {
        lock(&self.profile).stored = Some((PASS.into(), RENEWAL.into()));
        self.send(Report::Passes {
            workspace: "AcmeWs".into(),
            pass: PASS.into(),
            renewal_pass: RENEWAL.into(),
        });
    }

    /// The person closes the shown window.
    fn person_closes(&self) {
        {
            let mut calls = lock(&self.calls);
            calls.exists = false;
            calls.visible = false;
        }
        self.send(Report::Closed);
    }

    fn calls(&self) -> std::sync::MutexGuard<'_, Calls> {
        lock(&self.calls)
    }
}

/// The JSON string literal after `name = ` in a script.
fn literal_after(script: &str, name: &str) -> String {
    let at = script.find(&format!("{name} = ")).expect("name") + name.len() + 3;
    serde_json::Deserializer::from_str(&script[at..])
        .into_iter::<String>()
        .next()
        .expect("literal")
        .expect("string")
}

#[async_trait::async_trait]
impl WebHost for FakeHost {
    fn exists(&self) -> bool {
        self.calls().exists
    }

    async fn make(&self, making: Making) -> Result<(), HostError> {
        {
            let mut calls = self.calls();
            calls.makes.push((making.url.clone(), making.visible));
            if calls.make_failures_left > 0 {
                calls.make_failures_left -= 1;
                return Err(HostError);
            }
            calls.exists = true;
            calls.visible = making.visible;
        }
        *lock(&self.reports) = Some(making.reports);
        self.page_loaded();
        Ok(())
    }

    fn show(&self) -> Result<(), HostError> {
        let mut calls = self.calls();
        calls.shows += 1;
        calls.visible = true;
        Ok(())
    }

    fn navigate(&self, url: &Url) -> Result<(), HostError> {
        self.calls().navigations.push(url.clone());
        self.page_loaded();
        Ok(())
    }

    fn eval(&self, script: &str) -> Result<(), HostError> {
        self.calls().scripts.push(script.to_owned());
        let pass = literal_after(script, "A");
        let renewal = literal_after(script, "R");
        lock(&self.profile).stored = Some((pass, renewal));
        self.send(Report::Stored { ok: true });
        Ok(())
    }

    fn close(&self) {
        let mut calls = self.calls();
        if calls.exists {
            calls.closes += 1;
        }
        calls.exists = false;
        calls.visible = false;
    }

    async fn remove_profile(&self) -> Result<(), HostError> {
        let mut calls = self.calls();
        calls.removals += 1;
        if calls.removal_failures_left > 0 {
            calls.removal_failures_left -= 1;
            return Err(HostError);
        }
        lock(&self.profile).stored = None;
        Ok(())
    }

    async fn pause(&self, pause: Duration) {
        self.calls().pauses.push(pause);
    }
}

fn window(host: &Arc<FakeHost>) -> LeanixSignInWindow<FakeHost> {
    LeanixSignInWindow::new(host.clone())
}

fn stored_profile() -> Arc<Mutex<Profile>> {
    Arc::new(Mutex::new(Profile {
        stored: Some((PASS.into(), RENEWAL.into())),
    }))
}

fn values(p: &CapturedPasses) -> (String, String) {
    (
        p.pass.expose_secret().to_owned(),
        p.renewal_pass.expose_secret().to_owned(),
    )
}

// Scenario: Happy path — the window is shown for sign-in and closed after it.
#[tokio::test]
async fn sign_in_shows_the_window_at_the_address_and_closes_it_after_the_passes() {
    let host = FakeHost::new(Arc::default());
    let w = Arc::new(window(&host));
    let call = {
        let w = w.clone();
        tokio::spawn(async move { w.sign_in(&page(), WAIT).await })
    };
    tokio::time::sleep(Duration::from_millis(50)).await;
    {
        let calls = host.calls();
        assert_eq!(calls.makes, vec![(page(), true)]);
        assert!(calls.visible, "shown while the person signs in");
    }
    host.person_signs_in();
    let passes = call.await.expect("task").expect("passes");
    assert_eq!(values(&passes), (PASS.into(), RENEWAL.into()));
    let calls = host.calls();
    assert!(!calls.exists, "closed after sign-in");
    assert_eq!(calls.closes, 1);
}

#[tokio::test]
async fn sign_in_answers_closed_by_person_when_the_person_closes_the_window() {
    let host = FakeHost::new(Arc::default());
    let w = Arc::new(window(&host));
    let call = {
        let w = w.clone();
        tokio::spawn(async move { w.sign_in(&page(), WAIT).await })
    };
    tokio::time::sleep(Duration::from_millis(50)).await;
    host.person_closes();
    assert_eq!(
        call.await.expect("task").err(),
        Some(WindowError::ClosedByPerson)
    );
}

#[tokio::test]
async fn sign_in_times_out_and_closes_the_window() {
    let host = FakeHost::new(Arc::default());
    let answer = window(&host)
        .sign_in(&page(), Duration::from_millis(100))
        .await;
    assert_eq!(answer.err(), Some(WindowError::TimedOut));
    assert!(!host.calls().exists, "closed after the timeout");
}

// "Sign in again" after a long time away: the page still keeps the ended passes when it opens.
#[tokio::test]
async fn sign_in_passes_over_an_ended_pass_and_waits_for_the_new_one() {
    let ended = Arc::new(Mutex::new(Profile {
        stored: Some((ENDED.into(), RENEWAL.into())),
    }));
    let host = FakeHost::new(ended);
    let w = Arc::new(window(&host));
    let call = {
        let w = w.clone();
        tokio::spawn(async move { w.sign_in(&page(), WAIT).await })
    };
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!call.is_finished(), "still waiting for the person");
    host.person_signs_in();
    let passes = call.await.expect("task").expect("passes");
    assert_eq!(values(&passes), (PASS.into(), RENEWAL.into()));
}

// An address with no workspace opens LeanIX's first page, and the page names the workspace.
#[tokio::test]
async fn sign_in_at_an_address_without_a_workspace_answers_the_pages_workspace() {
    let host = FakeHost::new(stored_profile());
    let bare = Url::parse("https://xx-1.leanix.net/").expect("url");
    let passes = window(&host).sign_in(&bare, WAIT).await.expect("passes");
    assert_eq!(passes.workspace, "AcmeWs");
    assert_eq!(host.calls().makes, vec![(bare, true)]);
}

// Signed in, but the passes can't be read: the wait ends and the window closes.
#[tokio::test]
async fn sign_in_ends_when_the_signed_in_page_shows_no_readable_passes() {
    let host = FakeHost::new(Arc::default());
    let w = Arc::new(window(&host));
    let call = {
        let w = w.clone();
        tokio::spawn(async move { w.sign_in(&page(), WAIT).await })
    };
    tokio::time::sleep(Duration::from_millis(50)).await;
    host.send(Report::Unread {
        pass: true,
        renewal_pass: false,
    });
    assert_eq!(
        call.await.expect("task").err(),
        Some(WindowError::Unreadable)
    );
    assert!(!host.calls().exists, "closed");
}

// Scenario: Happy path — the passes are read from the page's storage and reported by navigation.
#[test]
fn a_report_to_the_reserved_address_is_read_and_cancelled() {
    let url = Url::parse(&format!(
        "https://{SIGNAL_HOST}/#k=passes&w=AcmeWs&a={PASS}&r={RENEWAL}"
    ))
    .expect("url");
    match report_of(&url) {
        Some(Some(Report::Passes {
            workspace,
            pass,
            renewal_pass,
        })) => {
            assert_eq!(workspace, "AcmeWs");
            assert_eq!((pass.as_str(), renewal_pass.as_str()), (PASS, RENEWAL));
        }
        other => panic!("not read as passes: {other:?}"),
    }
    // Any other address goes ahead; the LeanIX page is not a report.
    assert!(report_of(&page()).is_none());
    assert!(
        report_of(&Url::parse("http://leanix-sign-in.ordin.invalid/#k=loaded").expect("url"))
            .is_none()
    );
    assert!(matches!(
        report_of(&Url::parse(&format!("https://{SIGNAL_HOST}/#k=unread&a=1&r=0")).expect("url")),
        Some(Some(Report::Unread {
            pass: true,
            renewal_pass: false
        }))
    ));
    // A malformed report on the reserved host is still cancelled, and carries nothing.
    let bad = Url::parse(&format!(
        "https://{SIGNAL_HOST}/#k=passes&w=AcmeWs&a=nope&r=nope"
    ))
    .expect("url");
    assert!(matches!(report_of(&bad), Some(None)));
    assert!(matches!(
        report_of(&Url::parse(&format!("https://{SIGNAL_HOST}/#k=stored&ok=1")).expect("url")),
        Some(Some(Report::Stored { ok: true }))
    ));
}

#[test]
fn the_initialisation_script_reads_the_two_keys_of_the_workspace_and_reports_to_the_reserved_host()
{
    let script = init_script("xx-1.leanix.net", "AcmeWs");
    assert!(script.contains(r#"var HOST = "xx-1.leanix.net", WS = "AcmeWs""#));
    assert!(script.contains("/^lx(Access|Refresh)Token:(.+)$/i"));
    assert!(script.contains("all[WS.toLowerCase()]"));
    // Without a workspace in the address, only the passes the page itself sends are taken.
    assert!(script.contains("all[k].access === header && all[k].refresh"));
    // A pass inside quotes or an object is found too.
    assert!(script.contains("INSIDE.exec(localStorage.getItem(key)"));
    assert!(script.contains(&format!("https://{SIGNAL_HOST}/#")));
    assert!(
        script.contains("authorization"),
        "reads the page's own request header"
    );
    for placeholder in [
        "__HOST__",
        "__WS__",
        "__SIG__",
        "__A__",
        "__R__",
        "__LOAD_WAIT__",
        "__UNREAD_AFTER__",
    ] {
        assert!(!script.contains(placeholder), "{placeholder} is filled");
    }
}

// The sign-in window of 0.2.1-test.7 was empty on macOS: WebKit stops loading a page that asks for
// another address, and drops its redirect to the organisation's sign-in. The page's only reports are
// the passes and the result of writing them, and they wait for the page to load.
#[test]
fn the_page_reports_nothing_while_it_loads_and_nothing_without_passes() {
    let script = init_script("xx-1.leanix.net", "AcmeWs");
    assert_eq!(script.matches("__ordinLeanixSend('").count(), 2);
    // The second is sent only once the page sends a pass of its own, so never while the person signs in.
    assert!(script
        .contains("if (told || !signedIn || Date.now() - signedIn < 20000 || check()) return;"));
    assert!(script.contains("__ordinLeanixSend('k=passes&w='"));
    assert!(script.contains("!(waited || document.readyState === 'complete')) return;"));
    // That the page has loaded comes from the web view.
    assert!(include_str!("leanix_tauri.rs").contains(".on_page_load("));
}

// Scenario: Edge case — a stored read is never shown.
#[tokio::test]
async fn read_stored_answers_the_stored_passes_and_never_shows_the_window() {
    let host = FakeHost::new(stored_profile());
    let w = window(&host);
    let passes = w.read_stored(&page(), WAIT).await.expect("passes");
    assert_eq!(values(&passes), (PASS.into(), RENEWAL.into()));
    // A second read uses the hidden window that exists, by navigating, never showing it.
    w.read_stored(&page(), WAIT).await.expect("passes again");
    let calls = host.calls();
    assert_eq!(calls.makes, vec![(page(), false)]);
    assert_eq!(calls.navigations, vec![page()]);
    assert_eq!(calls.shows, 0);
    assert!(!calls.visible);
}

#[tokio::test]
async fn read_stored_on_a_page_that_goes_to_the_organisation_sign_in_answers_unavailable_unshown() {
    let host = Arc::new(FakeHost {
        signed_out_page_leaves: true,
        ..Arc::try_unwrap(FakeHost::new(Arc::default()))
            .ok()
            .expect("one owner")
    });
    let answer = window(&host).read_stored(&page(), WAIT).await;
    assert_eq!(answer.err(), Some(WindowError::Unavailable));
    assert_eq!(host.calls().shows, 0);
}

#[tokio::test]
async fn read_stored_times_out_when_the_page_never_reports() {
    struct Silent(Arc<FakeHost>);
    #[async_trait::async_trait]
    impl WebHost for Silent {
        fn exists(&self) -> bool {
            self.0.exists()
        }
        async fn make(&self, making: Making) -> Result<(), HostError> {
            // Keeps the sender alive and reports nothing.
            *lock(&self.0.reports) = Some(making.reports);
            self.0.calls().exists = true;
            Ok(())
        }
        fn show(&self) -> Result<(), HostError> {
            self.0.show()
        }
        fn navigate(&self, _url: &Url) -> Result<(), HostError> {
            Ok(())
        }
        fn eval(&self, _script: &str) -> Result<(), HostError> {
            Ok(())
        }
        fn close(&self) {}
        async fn remove_profile(&self) -> Result<(), HostError> {
            Ok(())
        }
    }
    let w = LeanixSignInWindow::new(Arc::new(Silent(FakeHost::new(Arc::default()))));
    let answer = w.read_stored(&page(), Duration::from_millis(100)).await;
    assert_eq!(answer.err(), Some(WindowError::TimedOut));
}

// Scenario: Happy path — written passes are read back after a restart.
#[tokio::test]
async fn written_passes_are_read_back_after_a_restart_without_a_sign_in() {
    let profile = stored_profile();
    let new_pass = "eyJhbGciOiJub25lIn0.eyJleHAiOjN9.bmV3";
    let new_renewal = "eyJhbGciOiJub25lIn0.eyJleHAiOjR9.bmV3";
    {
        let host = FakeHost::new(profile.clone());
        let w = window(&host);
        let captured = CapturedPasses {
            workspace: "AcmeWs".into(),
            pass: SecretString::from(new_pass.to_owned()),
            renewal_pass: SecretString::from(new_renewal.to_owned()),
        };
        w.store_passes(&page(), &captured).await.expect("stored");
        let calls = host.calls();
        assert_eq!(calls.shows, 0, "the write never shows the window");
        assert_eq!(calls.makes, vec![(page(), false)]);
    }
    // The program restarts: a new window over the same profile.
    let host = FakeHost::new(profile);
    let passes = window(&host)
        .read_stored(&page(), WAIT)
        .await
        .expect("passes");
    assert_eq!(values(&passes), (new_pass.into(), new_renewal.into()));
    assert_eq!(host.calls().shows, 0, "no sign-in is asked");
}

#[test]
fn the_store_script_carries_the_values_as_json_literals_never_joined_text() {
    let hostile = r#"x"; alert(1); var y = ""#;
    let script = store_script("xx-1.leanix.net", "AcmeWs", hostile, RENEWAL);
    assert_eq!(literal_after(&script, "A"), hostile);
    assert_eq!(literal_after(&script, "R"), RENEWAL);
    assert!(!script.contains(r#""x"; alert(1)"#));
    assert!(script.contains("put('lxAccessToken', A) && put('lxRefreshToken', R)"));
    for placeholder in [
        "__HOST__",
        "__WS__",
        "__SIG__",
        "__A__",
        "__R__",
        "__LOAD_WAIT__",
        "__UNREAD_AFTER__",
    ] {
        assert!(!script.contains(placeholder), "{placeholder} is filled");
    }
}

#[tokio::test]
async fn a_store_the_page_refuses_answers_unavailable() {
    struct Refusing(Arc<FakeHost>);
    #[async_trait::async_trait]
    impl WebHost for Refusing {
        fn exists(&self) -> bool {
            self.0.exists()
        }
        async fn make(&self, making: Making) -> Result<(), HostError> {
            self.0.make(making).await
        }
        fn show(&self) -> Result<(), HostError> {
            self.0.show()
        }
        fn navigate(&self, url: &Url) -> Result<(), HostError> {
            self.0.navigate(url)
        }
        fn eval(&self, _script: &str) -> Result<(), HostError> {
            self.0.send(Report::Stored { ok: false });
            Ok(())
        }
        fn close(&self) {}
        async fn remove_profile(&self) -> Result<(), HostError> {
            Ok(())
        }
    }
    let w = LeanixSignInWindow::new(Arc::new(Refusing(FakeHost::new(stored_profile()))));
    let captured = CapturedPasses {
        workspace: "AcmeWs".into(),
        pass: SecretString::from(PASS.to_owned()),
        renewal_pass: SecretString::from(RENEWAL.to_owned()),
    };
    assert_eq!(
        w.store_passes(&page(), &captured).await.err(),
        Some(WindowError::Unavailable)
    );
}

// Scenario: Edge case — the window with no stored passes answers Unavailable.
#[tokio::test]
async fn read_stored_with_neither_key_answers_unavailable() {
    let host = FakeHost::new(Arc::default());
    let answer = window(&host).read_stored(&page(), WAIT).await;
    assert_eq!(answer.err(), Some(WindowError::Unavailable));
    assert_eq!(host.calls().shows, 0);
}

// Scenario: Edge case — sign-in after a sign-out navigates and does not reload.
#[tokio::test]
async fn sign_in_after_a_sign_out_navigates_to_the_address() {
    let host = FakeHost::new(Arc::default());
    let w = Arc::new(window(&host));
    // A hidden read leaves the window on the signed-out page.
    assert_eq!(
        w.read_stored(&page(), WAIT).await.err(),
        Some(WindowError::Unavailable)
    );
    let call = {
        let w = w.clone();
        tokio::spawn(async move { w.sign_in(&page(), WAIT).await })
    };
    tokio::time::sleep(Duration::from_millis(50)).await;
    host.person_signs_in();
    call.await.expect("task").expect("passes");
    let calls = host.calls();
    assert_eq!(calls.navigations, vec![page()], "navigated to the address");
    assert_eq!(calls.makes.len(), 1, "the existing window was used");
}

// Scenario: Error path — the LeanIX page cannot call ordin.
#[test]
fn no_capability_file_names_the_leanix_window() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities");
    let mut files = 0;
    for entry in std::fs::read_dir(&dir).expect("capabilities") {
        let path = entry.expect("entry").path();
        let text = std::fs::read_to_string(&path).expect("read");
        files += 1;
        assert!(
            !text.contains(LABEL) && !text.contains("\"*\""),
            "{} must not grant the LeanIX window anything",
            path.display()
        );
    }
    assert!(files > 0);
}

// Scenario: Happy path — disconnecting removes the stored sign-in.
#[tokio::test]
async fn clear_storage_removes_the_profile_so_the_page_asks_for_a_sign_in() {
    let host = FakeHost::new(stored_profile());
    let w = Arc::new(window(&host));
    w.read_stored(&page(), WAIT).await.expect("signed in");
    w.clear_storage().await.expect("cleared");
    {
        let calls = host.calls();
        assert!(!calls.exists, "the window is closed before removal");
        assert_eq!(calls.removals, 1);
    }
    assert!(lock(&host.profile).stored.is_none());
    // The next sign-in opens a window that holds nothing: the person must sign in.
    let call = {
        let w = w.clone();
        tokio::spawn(async move { w.sign_in(&page(), Duration::from_millis(300)).await })
    };
    assert_eq!(call.await.expect("task").err(), Some(WindowError::TimedOut));
}

#[tokio::test]
async fn profile_removal_is_retried_five_times_three_seconds_apart() {
    let host = FakeHost::new(stored_profile());
    host.calls().removal_failures_left = 2;
    window(&host).clear_storage().await.expect("third try");
    assert_eq!(host.calls().removals, 3);
    assert_eq!(host.calls().pauses, vec![Duration::from_secs(3); 2]);

    let host = FakeHost::new(stored_profile());
    host.calls().removal_failures_left = 99;
    assert_eq!(
        window(&host).clear_storage().await.err(),
        Some(WindowError::Unavailable)
    );
    assert_eq!(host.calls().removals, 5);
}

// Scenario: Edge case — on Windows a locked profile is retried.
#[tokio::test]
async fn a_window_that_fails_three_times_is_made_on_the_fourth_attempt() {
    let host = FakeHost::new(stored_profile());
    host.calls().make_failures_left = 3;
    window(&host)
        .read_stored(&page(), WAIT)
        .await
        .expect("fourth attempt");
    let calls = host.calls();
    assert_eq!(calls.makes.len(), 4);
    assert_eq!(calls.pauses, vec![Duration::from_secs(3); 3]);
}

#[tokio::test]
async fn after_five_failed_attempts_the_call_answers_unavailable() {
    let host = FakeHost::new(stored_profile());
    host.calls().make_failures_left = 99;
    assert_eq!(
        window(&host).read_stored(&page(), WAIT).await.err(),
        Some(WindowError::Unavailable)
    );
    assert_eq!(host.calls().makes.len(), 5);
}

// Scenario: Error path — the program never changes the user agent. The real window is built only
// on macOS and Windows, so this reads the builder's source.
#[test]
fn the_window_builder_sets_no_user_agent() {
    let source = include_str!("leanix_tauri.rs");
    assert!(!source.contains(".user_agent("));
    assert!(source.contains(".profile_identifier(PROFILE)"));
    assert!(source.contains(".initialization_script(script)"));
}

// Scenario: Edge case — the window is closed at shutdown.
#[test]
fn the_shell_closes_the_leanix_window_on_exit() {
    let source = include_str!("window.rs");
    assert!(source.contains("RunEvent::Exit => crate::leanix_tauri::close_on_shutdown(_app)"));
}

#[test]
fn the_passes_never_appear_in_a_report_debug_line() {
    let report = Report::Passes {
        workspace: "AcmeWs".into(),
        pass: PASS.into(),
        renewal_pass: RENEWAL.into(),
    };
    let line = format!("{report:?}");
    assert!(!line.contains("eyJ"), "{line}");
}
