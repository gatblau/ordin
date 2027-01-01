//! The LeanIX sign-in window (OrdinDesktop.md DSK-LX-2): the desktop's `ordin_leanix::SignInWindow`.
//!
//! The behaviour of steps 3 to 9 lives here, over a small [`WebHost`] that owns the one real web
//! view. The real host is the Tauri window of `leanix_tauri` (macOS and Windows only); the tests
//! drive a fake host that plays the LeanIX page. The passes pass through here on their way to the
//! adapter and are never logged or kept (step 11).
//!
//! G-DSK-LX-2, chosen here: the page reports by navigating to `https://leanix-sign-in.ordin.invalid/`
//! with a fragment in form encoding. `k` names the report: `passes` (with `w`, the workspace's name as
//! LeanIX writes it, `a`, the pass, and `r`, the renewal pass), `stored` (with `ok=1` or `ok=0`, the result of writing the passes back) and `unread`
//! (the person is signed in but ordin can't read both passes; `a` and `r`, each 0 or 1, say which it saw).
//!
//! The page reports nothing else, and nothing while it loads: WebKit stops loading a page that asks
//! for another address, even when the window cancels that navigation, and it drops the page's own
//! redirect to the organisation's sign-in. Either leaves the person an empty window. That a page has
//! loaded comes from the web view itself, and that it holds no passes from the time passed since.

use std::sync::Arc;
use std::time::Duration;

use ordin_leanix::{is_workspace_name, pass_ends_at, CapturedPasses, SignInWindow, WindowError};
use reqwest::Url;
use secrecy::{ExposeSecret as _, SecretString};
use tokio::sync::{mpsc, Mutex};

/// The window's label (step 1).
pub const LABEL: &str = "leanix-sign-in";
/// The window's title (step 1).
pub const TITLE: &str = "Sign in to LeanIX";
/// The window's size, 900 × 720 (step 1).
pub const SIZE: (f64, f64) = (900.0, 720.0);
/// The window's own web-view profile, a fixed 16-byte value of ordin's (step 2).
pub const PROFILE: [u8; 16] = *b"ordin-leanix-sgn";
/// The reserved host the page reports to (step 3; G-DSK-LX-2). It ends in `.invalid`, so no name
/// lookup can answer it, and the window cancels the navigation before one is tried.
pub const SIGNAL_HOST: &str = "leanix-sign-in.ordin.invalid";

/// Steps 8 and 9: attempts and the pause between them.
const ATTEMPTS: u32 = 5;
const RETRY_PAUSE: Duration = Duration::from_secs(3);
/// How long a loaded page has to report its stored passes before it is taken to hold none.
const NONE_AFTER: Duration = Duration::from_secs(3);
/// The longest a report waits for the page to finish loading.
const LOAD_WAIT_MS: u32 = 10_000;
/// How long a signed-in page has to show passes ordin can read before the sign-in is given up.
const UNREAD_AFTER_MS: u32 = 20_000;

/// What the window tells [`LeanixSignInWindow`]. Built by the host from the page's reports and the
/// window's own events.
#[derive(Clone)]
pub enum Report {
    /// A LeanIX page has loaded in the window.
    Loaded,
    /// The page holds both passes, for the workspace it names.
    Passes {
        workspace: String,
        pass: String,
        renewal_pass: String,
    },
    /// The result of the script of step 6.
    Stored { ok: bool },
    /// The person has been signed in for a while and the page shows no passes ordin can read.
    Unread { pass: bool, renewal_pass: bool },
    /// The window went to a host other than LeanIX's (the organisation's sign-in).
    LeftLeanix,
    /// The window was closed (by the person, or by ordin).
    Closed,
}

impl std::fmt::Debug for Report {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Report::Loaded => f.write_str("Loaded"),
            Report::Passes { .. } => f.write_str("Passes([redacted])"),
            Report::Stored { ok } => write!(f, "Stored({ok})"),
            Report::Unread { pass, renewal_pass } => write!(f, "Unread({pass}, {renewal_pass})"),
            Report::LeftLeanix => f.write_str("LeftLeanix"),
            Report::Closed => f.write_str("Closed"),
        }
    }
}

/// What the window needs when it is made.
pub struct Making {
    pub url: Url,
    pub visible: bool,
    /// The initialisation script of step 3, for this page's host and workspace.
    pub script: String,
    /// The LeanIX host; a navigation elsewhere is [`Report::LeftLeanix`].
    pub leanix_host: String,
    pub reports: mpsc::UnboundedSender<Report>,
}

/// A web-view operation failed; the caller answers `WindowError::Unavailable`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostError;

/// The one real web view. Every method acts on the window labelled [`LABEL`].
#[async_trait::async_trait]
pub trait WebHost: Send + Sync + 'static {
    /// Whether the window exists now.
    fn exists(&self) -> bool;
    /// Makes the window (steps 1 to 3) with its own profile; no user agent is set (step 10).
    async fn make(&self, making: Making) -> Result<(), HostError>;
    /// Shows and focuses the window.
    fn show(&self) -> Result<(), HostError>;
    /// Navigates the window to `url`, without showing it.
    fn navigate(&self, url: &Url) -> Result<(), HostError>;
    /// Runs `script` in the page.
    fn eval(&self, script: &str) -> Result<(), HostError>;
    /// Closes the window when it exists.
    fn close(&self);
    /// Removes the window's profile (step 8).
    async fn remove_profile(&self) -> Result<(), HostError>;
    /// Waits `pause` between attempts (the tests make it instant).
    async fn pause(&self, pause: Duration) {
        tokio::time::sleep(pause).await;
    }
}

/// Reads a report from a navigation the window is asked to make. `None` when the address is not
/// the reserved one, so the navigation goes ahead; `Some` when it is, and the window cancels it.
pub fn report_of(url: &Url) -> Option<Option<Report>> {
    if url.scheme() != "https" || url.host_str() != Some(SIGNAL_HOST) {
        return None;
    }
    // The fragment is in form encoding; read it as the query of a throw-away address.
    let mut form = url.clone();
    form.set_query(Some(url.fragment().unwrap_or_default()));
    let fields: Vec<(String, String)> = form
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    let field = |name: &str| {
        fields
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
    };
    let report = match field("k").as_deref() {
        Some("stored") => Some(Report::Stored {
            ok: field("ok").as_deref() == Some("1"),
        }),
        Some("unread") => Some(Report::Unread {
            pass: field("a").as_deref() == Some("1"),
            renewal_pass: field("r").as_deref() == Some("1"),
        }),
        Some("passes") => match (field("w"), field("a"), field("r")) {
            (Some(workspace), Some(pass), Some(renewal_pass))
                if is_workspace_name(&workspace) && is_jwt(&pass) && is_jwt(&renewal_pass) =>
            {
                Some(Report::Passes {
                    workspace,
                    pass,
                    renewal_pass,
                })
            }
            _ => None,
        },
        _ => None,
    };
    Some(report)
}

/// Three dot-separated base64url parts, the first starting `eyJ`.
fn is_jwt(value: &str) -> bool {
    let parts: Vec<&str> = value.split('.').collect();
    parts.len() == 3
        && value.starts_with("eyJ")
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
}

/// The workspace name of a page address `https://{host}/{workspace}/` (SA-LX-9).
fn workspace_of(page_url: &Url) -> Option<String> {
    page_url
        .path_segments()?
        .find(|s| !s.is_empty())
        .map(str::to_owned)
}

/// A JSON string literal, so values are never joined into script text unescaped (step 6).
fn js(value: &str) -> String {
    serde_json::Value::String(value.to_owned()).to_string()
}

/// Step 3: the initialisation script for the page at `host`, workspace `workspace`. It runs on
/// every page the window loads and does nothing off LeanIX's host. It reads the pass from the
/// `authorization: Bearer` header of the page's own `fetch` and XHR requests and both passes from
/// `localStorage`, and reports by navigating to [`SIGNAL_HOST`], one report at a time and never before
/// the page has loaded.
pub fn init_script(host: &str, workspace: &str) -> String {
    INIT_SCRIPT
        .replace("__HOST__", &js(host))
        .replace("__WS__", &js(workspace))
        .replace("__SIG__", &js(&format!("https://{SIGNAL_HOST}/#")))
        .replace("__LOAD_WAIT__", &LOAD_WAIT_MS.to_string())
        .replace("__UNREAD_AFTER__", &UNREAD_AFTER_MS.to_string())
}

// spec: ordin-desktop/components/OrdinDesktop#DSK-LX-4
const INIT_SCRIPT: &str = r#"
(function () {
  var HOST = __HOST__, WS = __WS__, SIG = __SIG__;
  if (location.hostname !== HOST || window.__ordinLeanix) return;
  window.__ordinLeanix = true;
  var queue = [], busy = false, waited = false;
  function pump() {
    if (busy || !queue.length || !(waited || document.readyState === 'complete')) return;
    busy = true;
    var next = queue.shift();
    try { location.assign(SIG + next); } catch (e) {}
    setTimeout(function () { busy = false; pump(); }, 150);
  }
  window.__ordinLeanixSend = function (text) { queue.push(text); pump(); };
  window.addEventListener('load', function () { setTimeout(pump, 0); });
  setTimeout(function () { waited = true; pump(); }, __LOAD_WAIT__);
  var JWT = /^eyJ[\w-]+\.[\w-]+\.[\w-]+$/;
  var INSIDE = /eyJ[\w-]+\.[\w-]+\.[\w-]+/;
  var header = null, last = '', signedIn = 0, told = false, found = '';
  // Every workspace the page keeps passes for. The page may wrap a pass (in quotes, or in an object).
  function kept() {
    var all = {};
    try {
      for (var i = 0; i < localStorage.length; i++) {
        var key = localStorage.key(i), n = /^lx(Access|Refresh)Token:(.+)$/i.exec(key);
        if (!n) continue;
        var of = all[n[2].toLowerCase()] || (all[n[2].toLowerCase()] = { name: n[2] });
        var m = INSIDE.exec(localStorage.getItem(key) || '');
        if (m) of[n[1].toLowerCase()] = m[0];
      }
    } catch (e) {}
    return all;
  }
  // The workspace of the address when the page keeps passes for it; otherwise the one whose pass the
  // page itself sends. Never just any: the page may still keep an earlier sign-in to another one.
  function check() {
    var all = kept(), at = WS && all[WS.toLowerCase()], pick = null;
    if (at && at.refresh && (at.access || header)) {
      pick = { name: at.name, a: at.access || header, r: at.refresh };
    } else if (header) {
      for (var k in all) if (all[k].access === header && all[k].refresh) pick = { name: all[k].name, a: header, r: all[k].refresh };
    }
    if (!pick) {
      found = 'a=0&r=0';
      for (var j in all) found = 'a=' + (all[j].access ? 1 : 0) + '&r=' + (all[j].refresh ? 1 : 0);
      return false;
    }
    if (pick.a + ' ' + pick.r !== last) {
      last = pick.a + ' ' + pick.r;
      window.__ordinLeanixSend('k=passes&w=' + encodeURIComponent(pick.name) + '&a=' + encodeURIComponent(pick.a) + '&r=' + encodeURIComponent(pick.r));
    }
    return true;
  }
  function seen(value) {
    if (!value) return;
    var m = /^Bearer\s+(\S+)$/i.exec(String(value).trim());
    if (m && JWT.test(m[1])) { header = m[1]; signedIn = signedIn || Date.now(); check(); }
  }
  var originalFetch = window.fetch;
  if (originalFetch) {
    window.fetch = function (input, init) {
      try {
        var h = (init && init.headers) || (input && input.headers);
        if (h) seen(h.get ? h.get('authorization') : (h.authorization || h.Authorization));
      } catch (e) {}
      return originalFetch.apply(this, arguments);
    };
  }
  var originalSet = XMLHttpRequest.prototype.setRequestHeader;
  XMLHttpRequest.prototype.setRequestHeader = function (name, value) {
    try { if (String(name).toLowerCase() === 'authorization') seen(value); } catch (e) {}
    return originalSet.apply(this, arguments);
  };
  check();
  setInterval(check, 1000);
  // Signed in for a while and still nothing to read: say so, so that nobody waits for nothing.
  setInterval(function () {
    if (told || !signedIn || Date.now() - signedIn < __UNREAD_AFTER__ || check()) return;
    told = true;
    window.__ordinLeanixSend('k=unread&' + found);
  }, 1000);
})();
"#;

/// Step 6: the script that writes both passes under the page's two keys and reads them back.
pub fn store_script(host: &str, workspace: &str, pass: &str, renewal_pass: &str) -> String {
    STORE_SCRIPT
        .replace("__HOST__", &js(host))
        .replace("__WS__", &js(workspace))
        .replace("__SIG__", &js(&format!("https://{SIGNAL_HOST}/#")))
        .replace("__A__", &js(pass))
        .replace("__R__", &js(renewal_pass))
}

const STORE_SCRIPT: &str = r#"
(function () {
  var HOST = __HOST__, WS = __WS__, SIG = __SIG__, A = __A__, R = __R__;
  var ok = false;
  try {
    if (location.hostname === HOST) {
      // Under the entry the page already has, in the form the page gave it.
      var put = function (name, value) {
        var key = name + ':' + WS, text = value;
        for (var i = 0; i < localStorage.length; i++) {
          var k = localStorage.key(i);
          if (k.toLowerCase() !== key.toLowerCase()) continue;
          var old = localStorage.getItem(k) || '';
          key = k;
          if (/eyJ[\w-]+\.[\w-]+\.[\w-]+/.test(old)) {
            text = old.replace(/eyJ[\w-]+\.[\w-]+\.[\w-]+/, function () { return value; });
          }
          break;
        }
        localStorage.setItem(key, text);
        return localStorage.getItem(key) === text;
      };
      ok = put('lxAccessToken', A) && put('lxRefreshToken', R);
    }
  } catch (e) { ok = false; }
  var text = 'k=stored&ok=' + (ok ? '1' : '0');
  if (window.__ordinLeanixSend) { window.__ordinLeanixSend(text); } else { try { location.assign(SIG + text); } catch (e) {} }
})();
"#;

/// The receiving end of the current window's reports.
struct State {
    reports: Option<mpsc::UnboundedReceiver<Report>>,
}

/// DSK-LX-2: the desktop's sign-in window over a [`WebHost`]. Calls are taken one at a time.
// spec: ordin-desktop/components/OrdinDesktop#DSK-LX-2
pub struct LeanixSignInWindow<H: WebHost> {
    host: Arc<H>,
    state: Mutex<State>,
}

impl<H: WebHost> LeanixSignInWindow<H> {
    pub fn new(host: Arc<H>) -> Self {
        Self {
            host,
            state: Mutex::new(State { reports: None }),
        }
    }

    /// Makes the window at `page_url`, retried up to 5 times, 3 s apart (step 9). Forgets reports of
    /// any earlier window.
    async fn make(
        &self,
        state: &mut State,
        page_url: &Url,
        visible: bool,
    ) -> Result<(), WindowError> {
        let host = page_url.host_str().ok_or(WindowError::Unavailable)?;
        // None when the person's address names no workspace: the page then says which it is.
        let workspace = workspace_of(page_url).unwrap_or_default();
        for attempt in 1..=ATTEMPTS {
            let (tx, rx) = mpsc::unbounded_channel();
            let making = Making {
                url: page_url.clone(),
                visible,
                script: init_script(host, &workspace),
                leanix_host: host.to_owned(),
                reports: tx,
            };
            if self.host.make(making).await.is_ok() {
                state.reports = Some(rx);
                return Ok(());
            }
            tracing::warn!(component = "desktop", attempt, "leanix_window_make_failed");
            if attempt < ATTEMPTS {
                self.host.pause(RETRY_PAUSE).await;
            }
        }
        Err(WindowError::Unavailable)
    }

    /// The window at `page_url`: an existing one is navigated there (step 7: navigates, never
    /// reloads), otherwise one is made. Reports from before this call are dropped.
    async fn open_at(
        &self,
        state: &mut State,
        page_url: &Url,
        visible: bool,
    ) -> Result<(), WindowError> {
        if self.host.exists() && state.reports.is_some() {
            drain(state);
            self.host
                .navigate(page_url)
                .map_err(|HostError| WindowError::Unavailable)?;
            return Ok(());
        }
        self.make(state, page_url, visible).await
    }
}

/// Drops the reports already waiting.
fn drain(state: &mut State) {
    if let Some(rx) = state.reports.as_mut() {
        while rx.try_recv().is_ok() {}
    }
}

/// The next report, or `None` when the window's sender is gone.
async fn next(state: &mut State) -> Option<Report> {
    match state.reports.as_mut() {
        Some(rx) => rx.recv().await,
        None => None,
    }
}

/// Whether a pass has not ended yet.
fn is_current(pass: &str) -> bool {
    pass_ends_at(pass).is_some_and(|end| end > chrono::Utc::now().timestamp())
}

fn passes(workspace: String, pass: String, renewal_pass: String) -> CapturedPasses {
    CapturedPasses {
        workspace,
        pass: SecretString::from(pass),
        renewal_pass: SecretString::from(renewal_pass),
    }
}

#[async_trait::async_trait]
impl<H: WebHost> SignInWindow for LeanixSignInWindow<H> {
    /// Step 4.
    async fn sign_in(
        &self,
        page_url: &Url,
        timeout: Duration,
    ) -> Result<CapturedPasses, WindowError> {
        let mut state = self.state.lock().await;
        self.open_at(&mut state, page_url, true).await?;
        self.host
            .show()
            .map_err(|HostError| WindowError::Unavailable)?;
        let waited = tokio::time::timeout(timeout, async {
            loop {
                match next(&mut state).await {
                    // An ended pass is from an earlier sign-in: the page is about to renew it or to ask
                    // the person to sign in.
                    Some(Report::Passes {
                        workspace,
                        pass,
                        renewal_pass,
                    }) if is_current(&pass) => return Ok(passes(workspace, pass, renewal_pass)),
                    Some(Report::Closed) | None => return Err(WindowError::ClosedByPerson),
                    Some(Report::Unread { pass, renewal_pass }) => {
                        tracing::warn!(
                            component = "desktop",
                            pass,
                            renewal_pass,
                            "leanix_window_passes_unread"
                        );
                        return Err(WindowError::Unreadable);
                    }
                    Some(_) => {}
                }
            }
        })
        .await;
        let answer = waited.unwrap_or(Err(WindowError::TimedOut));
        if !matches!(answer, Err(WindowError::ClosedByPerson)) {
            self.host.close();
        }
        if answer.is_err() {
            state.reports = None;
        }
        answer
    }

    /// Step 5: never shows the window.
    async fn read_stored(
        &self,
        page_url: &Url,
        timeout: Duration,
    ) -> Result<CapturedPasses, WindowError> {
        let mut state = self.state.lock().await;
        self.open_at(&mut state, page_url, false).await?;
        tokio::time::timeout(timeout, async {
            // Set once the page has loaded: with no passes by then, it holds none.
            let mut none_at = None;
            loop {
                let report = match none_at {
                    Some(at) => tokio::time::timeout_at(at, next(&mut state))
                        .await
                        .unwrap_or(None),
                    None => next(&mut state).await,
                };
                match report {
                    Some(Report::Passes {
                        workspace,
                        pass,
                        renewal_pass,
                    }) => return Ok(passes(workspace, pass, renewal_pass)),
                    Some(Report::Loaded) => {
                        none_at.get_or_insert_with(|| tokio::time::Instant::now() + NONE_AFTER);
                    }
                    Some(Report::LeftLeanix | Report::Closed) | None => {
                        return Err(WindowError::Unavailable)
                    }
                    Some(_) => {}
                }
            }
        })
        .await
        .unwrap_or(Err(WindowError::TimedOut))
    }

    /// Step 6: never shows the window.
    async fn store_passes(
        &self,
        page_url: &Url,
        captured: &CapturedPasses,
    ) -> Result<(), WindowError> {
        let host = page_url.host_str().ok_or(WindowError::Unavailable)?;
        let workspace = workspace_of(page_url).ok_or(WindowError::Unavailable)?;
        let script = store_script(
            host,
            &workspace,
            captured.pass.expose_secret(),
            captured.renewal_pass.expose_secret(),
        );
        let mut state = self.state.lock().await;
        let fresh = !(self.host.exists() && state.reports.is_some());
        // The adapter bounds this call with its own timeout and answers `TimedOut` itself.
        if fresh {
            self.make(&mut state, page_url, false).await?;
            loop {
                match next(&mut state).await {
                    Some(Report::Loaded) => break,
                    Some(Report::LeftLeanix | Report::Closed) | None => {
                        return Err(WindowError::Unavailable)
                    }
                    Some(_) => {}
                }
            }
        } else {
            drain(&mut state);
        }
        self.host
            .eval(&script)
            .map_err(|HostError| WindowError::Unavailable)?;
        loop {
            match next(&mut state).await {
                Some(Report::Stored { ok: true }) => return Ok(()),
                Some(Report::Stored { ok: false } | Report::Closed) | None => {
                    return Err(WindowError::Unavailable)
                }
                Some(_) => {}
            }
        }
    }

    /// Step 8.
    async fn clear_storage(&self) -> Result<(), WindowError> {
        let mut state = self.state.lock().await;
        self.host.close();
        state.reports = None;
        for attempt in 1..=ATTEMPTS {
            if self.host.remove_profile().await.is_ok() {
                return Ok(());
            }
            tracing::warn!(
                component = "desktop",
                attempt,
                "leanix_window_profile_removal_failed"
            );
            if attempt < ATTEMPTS {
                self.host.pause(RETRY_PAUSE).await;
            }
        }
        Err(WindowError::Unavailable)
    }
}

#[cfg(test)]
#[path = "leanix_window_tests.rs"]
mod tests;
