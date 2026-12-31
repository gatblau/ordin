//! The LeanIX sign-in window: owned by this crate, implemented by the desktop program (ADR-100;
//! OrdinDesktop.md DSK-LX-2).

use std::time::Duration;

use secrecy::SecretString;

/// The LeanIX sign-in window. How an implementation reads and writes the page's passes is fixed in
/// OrdinDesktop.md DSK-LX-2 (SA-LX-10).
// spec: ordin-desktop/components/LeanixAdapter#SA-LX-10
#[async_trait::async_trait]
pub trait SignInWindow: Send + Sync + 'static {
    /// Shows the window at `page_url` and waits until the loaded LeanIX page holds a current pass and
    /// a renewal pass, whichever workspace the person signed in to (the answer names it), the person closes the window, or `timeout` passes. Closes the window before answering.
    async fn sign_in(
        &self,
        page_url: &url::Url,
        timeout: Duration,
    ) -> Result<CapturedPasses, WindowError>;
    /// Loads `page_url` in the same window, never shown, reads the two passes the page has stored and
    /// waits for them for at most `timeout`. It must not show any window, whatever the page does.
    async fn read_stored(
        &self,
        page_url: &url::Url,
        timeout: Duration,
    ) -> Result<CapturedPasses, WindowError>;
    /// Writes both passes into the window's page storage under the two keys the LeanIX page uses,
    /// without showing the window. Called after every renewal.
    async fn store_passes(
        &self,
        page_url: &url::Url,
        passes: &CapturedPasses,
    ) -> Result<(), WindowError>;
    /// Removes the window's browser storage (cookies, local storage, cache). Called on Disconnect.
    async fn clear_storage(&self) -> Result<(), WindowError>;
}

/// The pass (without the "Bearer " prefix) and the renewal pass the page keeps.
// spec: ordin-desktop/components/LeanixAdapter#LXA-WS-3
pub struct CapturedPasses {
    /// The workspace the page keeps them for, as LeanIX writes its name.
    pub workspace: String,
    pub pass: SecretString,
    pub renewal_pass: SecretString,
}

impl std::fmt::Debug for CapturedPasses {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CapturedPasses")
            .field("workspace", &self.workspace)
            .field("pass", &"[redacted]")
            .field("renewal_pass", &"[redacted]")
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowError {
    /// The person closed the shown window before a pass was read.
    ClosedByPerson,
    /// The passes were not read or written within the timeout.
    TimedOut,
    /// The window could not be made or loaded, or the page held no stored passes.
    Unavailable,
    // spec: ordin-desktop/components/LeanixAdapter#LXA-WS-3
    /// The person is signed in, but the page keeps its passes in a way ordin can't read.
    Unreadable,
}

impl WindowError {
    /// The `reason` of `leanix.renewal_failed`.
    pub(crate) fn reason(self) -> &'static str {
        match self {
            WindowError::ClosedByPerson => "closed",
            WindowError::TimedOut => "timed_out",
            WindowError::Unavailable => "unavailable",
            WindowError::Unreadable => "unreadable",
        }
    }
}
