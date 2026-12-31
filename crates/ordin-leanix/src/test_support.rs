//! `test-support` only: `FakeSignInWindow`, the API base-address override and the test clock.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use secrecy::{ExposeSecret as _, SecretString};

use crate::adapter::LeanixAdapter;
use crate::window::{CapturedPasses, SignInWindow, WindowError};

type Answer = Result<(String, String), WindowError>;

/// A test double of `SignInWindow` that answers scripted passes or a `WindowError`, records whether
/// it was shown and records every `read_stored`, `store_passes` and `clear_storage` call.
pub struct FakeSignInWindow {
    sign_in: Mutex<Answer>,
    stored: Mutex<Answer>,
    store_answer: Mutex<Result<(), WindowError>>,
    clear_answer: Mutex<Result<(), WindowError>>,
    shown: Mutex<Vec<String>>,
    read_stored_calls: Mutex<u32>,
    stores: Mutex<Vec<(String, String)>>,
    clears: Mutex<u32>,
    workspace: Mutex<Option<String>>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn captured(workspace: String, (pass, renewal): (String, String)) -> CapturedPasses {
    CapturedPasses {
        workspace,
        pass: SecretString::from(pass),
        renewal_pass: SecretString::from(renewal),
    }
}

impl Default for FakeSignInWindow {
    fn default() -> Self {
        FakeSignInWindow {
            sign_in: Mutex::new(Err(WindowError::Unavailable)),
            stored: Mutex::new(Err(WindowError::Unavailable)),
            store_answer: Mutex::new(Ok(())),
            clear_answer: Mutex::new(Ok(())),
            shown: Mutex::new(Vec::new()),
            read_stored_calls: Mutex::new(0),
            stores: Mutex::new(Vec::new()),
            clears: Mutex::new(0),
            workspace: Mutex::new(None),
        }
    }
}

impl FakeSignInWindow {
    /// `sign_in` answers these passes; the page then holds them, so `read_stored` does too.
    pub fn answering(pass: &str, renewal_pass: &str) -> Self {
        let fake = FakeSignInWindow::default();
        fake.set_sign_in(Ok((pass.to_owned(), renewal_pass.to_owned())));
        fake
    }
    pub fn set_sign_in(&self, answer: Answer) {
        if let Ok(passes) = &answer {
            *lock(&self.stored) = Ok(passes.clone());
        }
        *lock(&self.sign_in) = answer;
    }
    /// The workspace the page names; by default the one in the address it is opened at.
    pub fn set_workspace(&self, name: &str) {
        *lock(&self.workspace) = Some(name.to_owned());
    }
    fn workspace(&self, page_url: &url::Url) -> String {
        lock(&self.workspace).clone().unwrap_or_else(|| {
            let mut parts = page_url.path_segments().into_iter().flatten();
            parts.next().unwrap_or_default().to_owned()
        })
    }
    pub fn set_stored(&self, answer: Answer) {
        *lock(&self.stored) = answer;
    }
    pub fn set_store_answer(&self, answer: Result<(), WindowError>) {
        *lock(&self.store_answer) = answer;
    }
    pub fn set_clear_answer(&self, answer: Result<(), WindowError>) {
        *lock(&self.clear_answer) = answer;
    }
    /// The page addresses the window was shown at, in order.
    pub fn shown(&self) -> Vec<String> {
        lock(&self.shown).clone()
    }
    pub fn read_stored_calls(&self) -> u32 {
        *lock(&self.read_stored_calls)
    }
    /// Every `store_passes` call: (pass, renewal pass).
    pub fn stores(&self) -> Vec<(String, String)> {
        lock(&self.stores).clone()
    }
    pub fn clears(&self) -> u32 {
        *lock(&self.clears)
    }
}

#[async_trait::async_trait]
impl SignInWindow for FakeSignInWindow {
    async fn sign_in(
        &self,
        page_url: &url::Url,
        _: Duration,
    ) -> Result<CapturedPasses, WindowError> {
        lock(&self.shown).push(page_url.to_string());
        let workspace = self.workspace(page_url);
        lock(&self.sign_in).clone().map(|p| captured(workspace, p))
    }
    async fn read_stored(
        &self,
        page_url: &url::Url,
        _: Duration,
    ) -> Result<CapturedPasses, WindowError> {
        *lock(&self.read_stored_calls) += 1;
        let workspace = self.workspace(page_url);
        lock(&self.stored).clone().map(|p| captured(workspace, p))
    }
    async fn store_passes(&self, _: &url::Url, passes: &CapturedPasses) -> Result<(), WindowError> {
        let pair = (
            passes.pass.expose_secret().to_owned(),
            passes.renewal_pass.expose_secret().to_owned(),
        );
        lock(&self.stores).push(pair.clone());
        let answer = *lock(&self.store_answer);
        if answer.is_ok() {
            *lock(&self.stored) = Ok(pair);
        }
        answer
    }
    async fn clear_storage(&self) -> Result<(), WindowError> {
        *lock(&self.clears) += 1;
        let answer = *lock(&self.clear_answer);
        if answer.is_ok() {
            *lock(&self.stored) = Err(WindowError::Unavailable);
        }
        answer
    }
}

impl LeanixAdapter {
    /// Every request goes to `base`'s scheme, host and port (a wiremock stub); a request for any
    /// other host fails the test.
    pub fn with_base_for_tests(mut self, base: url::Url) -> Self {
        self.base = Some(base);
        self
    }
    /// The adapter reads the time from `clock` (seconds since the epoch).
    pub fn with_clock_for_tests(mut self, clock: Arc<AtomicI64>) -> Self {
        self.clock = Arc::new(move || clock.load(Ordering::SeqCst));
        self
    }
    /// Back-off steps of `unit_ms` instead of one second.
    pub fn with_backoff_unit_for_tests(mut self, unit_ms: u64) -> Self {
        self.backoff_unit_ms = unit_ms;
        self
    }
    /// Whether the cache holds a pass.
    pub async fn holds_pass_for_tests(&self) -> bool {
        self.cache.lock().await.entry.is_some()
    }
}
