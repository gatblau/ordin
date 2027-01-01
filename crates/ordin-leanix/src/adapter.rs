//! The adapter: credential lookup, the pass cache, sign-in and renewal by request
//! (LeanixAdapter.md Internal Logic §1.1, §1.2, §3, §4, §5, §8).

use std::sync::Arc;

use ordin_identity::{CredError, IdentityService};
use ordin_types::{CodedError as _, CredentialId};
use secrecy::{ExposeSecret as _, SecretString};
use tokio::sync::Mutex;

use crate::address::{workspace_ok, LeanixAddress, LeanixSite};
use crate::error::{code, fail, LeanixError};
use crate::types::LeanixWorkspace;
use crate::window::{CapturedPasses, SignInWindow, WindowError};
use crate::{jwt, RENEW_MARGIN_S, RENEW_TIMEOUT, SIGN_IN_TIMEOUT};

/// The reason codes Identity keeps when LeanIX needs the person to sign in again (ID-LX-8).
const REFUSED_REASON: &str = "LEANIX_SIGN_IN_NEEDED";

pub struct LeanixAdapterDeps {
    pub identity: Arc<IdentityService>,
    /// The program's implementation of the LeanIX sign-in window (OrdinDesktop.md DSK-LX-2).
    pub window: Arc<dyn SignInWindow>,
    /// The program's shared client (User-Agent ordin/<version>).
    pub http: reqwest::Client,
}

/// The LeanIX Adapter. Constructed only by the desktop program.
pub struct LeanixAdapter {
    pub(crate) identity: Arc<IdentityService>,
    pub(crate) window: Arc<dyn SignInWindow>,
    pub(crate) http: reqwest::Client,
    pub(crate) cache: Mutex<Cache>,
    /// `test-support` only: every request goes to this scheme, host and port instead.
    pub(crate) base: Option<url::Url>,
    pub(crate) clock: Arc<dyn Fn() -> i64 + Send + Sync>,
    pub(crate) backoff_unit_ms: u64,
}

/// The pass and the renewal pass of one credential, held in memory only (Security).
pub(crate) struct Entry {
    pub credential_id: CredentialId,
    pub pass: SecretString,
    pub renewal_pass: SecretString,
    /// The pass's `exp`, seconds since the epoch.
    pub expires_at: i64,
}

#[derive(Default)]
pub(crate) struct Cache {
    pub entry: Option<Entry>,
    pub renewal_failed_for: Option<CredentialId>,
}

impl std::fmt::Debug for LeanixAdapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LeanixAdapter { [redacted] }")
    }
}

fn copy(secret: &SecretString) -> SecretString {
    SecretString::from(secret.expose_secret().to_owned())
}

impl LeanixAdapter {
    pub fn new(deps: LeanixAdapterDeps) -> Self {
        LeanixAdapter {
            identity: deps.identity,
            window: deps.window,
            http: deps.http,
            cache: Mutex::new(Cache::default()),
            base: None,
            clock: Arc::new(|| chrono::Utc::now().timestamp()),
            backoff_unit_ms: 1000,
        }
    }

    pub(crate) fn now(&self) -> i64 {
        (self.clock)()
    }

    /// Checks the address, opens the sign-in window, checks the pass with one read and keeps the
    /// address through Identity (Internal Logic §3). The pass is never logged, echoed or returned.
    // spec: ordin-desktop/components/LeanixAdapter#SA-LX-9
    // spec: ordin-desktop/components/LeanixAdapter#LXA-WS-2
    pub async fn connect(&self, page_address: &str) -> Result<LeanixWorkspace, LeanixError> {
        let site = LeanixSite::parse(page_address)?;
        let kept = self
            .identity
            .leanix_address()
            .await
            .map_err(identity_error)?;
        if let Some(kept) = &kept {
            let same = |hint: &String| hint.eq_ignore_ascii_case(&kept.workspace);
            if kept.host != site.host || !site.workspace_hint.as_ref().is_none_or(same) {
                return fail(code::ALREADY_CONNECTED);
            }
        }
        self.sign_in_at(&site.page_url(), &site.host, kept.map(|k| k.workspace))
            .await
    }

    /// Opens the sign-in window for the kept address (Internal Logic §4).
    pub async fn sign_in_again(&self) -> Result<LeanixWorkspace, LeanixError> {
        let Some(kept) = self
            .identity
            .leanix_address()
            .await
            .map_err(identity_error)?
        else {
            return fail(code::NOT_CONNECTED);
        };
        let address = LeanixAddress {
            host: kept.host,
            workspace: kept.workspace,
        };
        self.sign_in_at(
            &address.page_url(),
            &address.host,
            Some(address.workspace.clone()),
        )
        .await
    }

    /// The connected workspace, or Ok(None) when no credential exists. No network call and no window.
    pub async fn workspace(&self) -> Result<Option<LeanixWorkspace>, LeanixError> {
        Ok(self
            .identity
            .leanix_address()
            .await
            .map_err(identity_error)?
            .map(|a| LeanixWorkspace {
                host: a.host,
                workspace: a.workspace,
            }))
    }

    /// Whether the kept LeanIX credential is marked as needing sign-in, or the last renewal was
    /// refused. No network call and no window.
    // LeanixAdapter.md Public Interface `needs_sign_in`, read by LeanixService.md §8 `status`.
    pub async fn needs_sign_in(&self) -> Result<bool, LeanixError> {
        match self.identity.leanix_access().await {
            Ok(Some(a)) => Ok(self.cache.lock().await.renewal_failed_for == Some(a.credential_id)),
            Ok(None) => Ok(false),
            Err(e) if e.code() == "CRED_SIGN_IN_REQUIRED" => Ok(true),
            Err(e) => Err(identity_error(e)),
        }
    }

    /// Drops both passes and removes the window's browser storage (Internal Logic §8).
    pub async fn forget_session(&self) -> Result<(), LeanixError> {
        {
            let mut cache = self.cache.lock().await;
            cache.entry = None;
            cache.renewal_failed_for = None;
        }
        if self.window.clear_storage().await.is_err() {
            tracing::warn!(target: "ordin_leanix", "leanix.window_clear_failed");
            return fail(code::WINDOW_UNAVAILABLE);
        }
        Ok(())
    }

    /// §3 steps 2 to 6, for `connect` and `sign_in_again`.
    /// The workspace is the one the page names; with `kept`, it must be that one.
    // spec: ordin-desktop/components/LeanixAdapter#LXA-WS-2
    async fn sign_in_at(
        &self,
        page: &url::Url,
        host: &str,
        kept: Option<String>,
    ) -> Result<LeanixWorkspace, LeanixError> {
        let shown = tokio::time::timeout(
            SIGN_IN_TIMEOUT + std::time::Duration::from_secs(5),
            self.window.sign_in(page, SIGN_IN_TIMEOUT),
        )
        .await
        .unwrap_or(Err(WindowError::TimedOut));
        let passes = match shown {
            Ok(passes) => passes,
            Err(WindowError::ClosedByPerson) => return fail(code::SIGN_IN_CANCELLED),
            Err(WindowError::TimedOut | WindowError::Unreadable) => {
                return fail(code::SIGN_IN_FAILED)
            }
            Err(WindowError::Unavailable) => return fail(code::WINDOW_UNAVAILABLE),
        };
        if !workspace_ok(&passes.workspace) {
            return fail(code::SIGN_IN_FAILED);
        }
        let workspace = match kept {
            Some(kept) if kept.eq_ignore_ascii_case(&passes.workspace) => kept,
            Some(_) => return fail(code::ALREADY_CONNECTED),
            None => passes.workspace,
        };
        let address = &LeanixAddress {
            host: host.to_owned(),
            workspace,
        };
        let now = self.now();
        let expires_at = jwt::exp_of(passes.pass.expose_secret())
            .filter(|exp| *exp > now)
            .ok_or_else(|| LeanixError::of(code::SIGN_IN_FAILED))?;
        if !jwt::shape_ok(passes.renewal_pass.expose_secret()) {
            return fail(code::SIGN_IN_FAILED);
        }
        self.workspace_check(address, &passes.pass).await?;
        let credential = self
            .identity
            .save_leanix_address(&address.host, &address.workspace)
            .await
            .map_err(|e| match e.code() {
                "CRED_DUPLICATE" => LeanixError::of(code::ALREADY_CONNECTED),
                _ => identity_error(e),
            })?;
        {
            let mut cache = self.cache.lock().await;
            cache.entry = Some(Entry {
                credential_id: credential.id,
                pass: passes.pass,
                renewal_pass: passes.renewal_pass,
                expires_at,
            });
            cache.renewal_failed_for = None;
        }
        tracing::info!(target: "ordin_leanix", host = address.host.as_str(), "leanix.connected");
        Ok(LeanixWorkspace {
            host: address.host.clone(),
            workspace: address.workspace.clone(),
        })
    }

    /// §1.1: the credential and its address.
    pub(crate) async fn access(&self) -> Result<(LeanixAddress, CredentialId), LeanixError> {
        match self.identity.leanix_access().await {
            Ok(Some(a)) => Ok((
                LeanixAddress {
                    host: a.host,
                    workspace: a.workspace,
                },
                a.credential_id,
            )),
            Ok(None) => fail(code::NOT_CONNECTED),
            Err(e) => Err(identity_error(e)),
        }
    }

    /// §1.2: a pass good for at least `RENEW_MARGIN`, read from storage or renewed while holding the
    /// lock, so any number of concurrent calls cause one renewal request.
    pub(crate) async fn pass_for(
        &self,
        address: &LeanixAddress,
        credential_id: CredentialId,
    ) -> Result<SecretString, LeanixError> {
        let mut cache = self.cache.lock().await;
        if cache.renewal_failed_for == Some(credential_id) {
            return fail(code::SIGN_IN_NEEDED);
        }
        let held = cache
            .entry
            .as_ref()
            .is_some_and(|e| e.credential_id == credential_id);
        if !held {
            cache.entry = None;
            if !self.read_stored(&mut cache, address, credential_id).await? {
                self.renew_locked(&mut cache, address, credential_id)
                    .await?;
            }
        } else if cache
            .entry
            .as_ref()
            .is_some_and(|e| e.expires_at - self.now() < RENEW_MARGIN_S)
        {
            self.renew_locked(&mut cache, address, credential_id)
                .await?;
        }
        cache
            .entry
            .as_ref()
            .map(|e| copy(&e.pass))
            .ok_or_else(|| LeanixError::of(code::SIGN_IN_NEEDED))
    }

    /// §1.4 / §1.5 on a first 401: the pass `refused` is dropped and renewed once, unless another call
    /// already replaced it.
    pub(crate) async fn renew_after_refusal(
        &self,
        address: &LeanixAddress,
        credential_id: CredentialId,
        refused: &SecretString,
    ) -> Result<(), LeanixError> {
        let mut cache = self.cache.lock().await;
        let same = cache.entry.as_ref().is_some_and(|e| {
            e.credential_id == credential_id && e.pass.expose_secret() == refused.expose_secret()
        });
        if same {
            self.renew_locked(&mut cache, address, credential_id).await
        } else {
            Ok(())
        }
    }

    /// A second 401: Identity marks the credential; the passes are dropped.
    pub(crate) async fn refused_twice(&self, credential_id: CredentialId) -> LeanixError {
        {
            let mut cache = self.cache.lock().await;
            cache.entry = None;
        }
        let _ = self
            .identity
            .report_refused(credential_id, REFUSED_REASON)
            .await;
        LeanixError::of(code::SIGN_IN_NEEDED)
    }

    /// §5 step 1. True when the stored pass is good beyond the margin and now sits in the cache;
    /// false when it is due and the cache holds the stored renewal pass for step 2.
    async fn read_stored(
        &self,
        cache: &mut Cache,
        address: &LeanixAddress,
        credential_id: CredentialId,
    ) -> Result<bool, LeanixError> {
        let page = address.page_url();
        let read =
            tokio::time::timeout(RENEW_TIMEOUT, self.window.read_stored(&page, RENEW_TIMEOUT))
                .await
                .unwrap_or(Err(WindowError::TimedOut));
        let passes = match read {
            Ok(passes) => passes,
            Err(e) => {
                return Err(self
                    .refused(cache, address, credential_id, e.reason())
                    .await)
            }
        };
        let exp = jwt::exp_of(passes.pass.expose_secret());
        // spec: ordin-desktop/components/LeanixAdapter#LXA-WS-4
        // The page may hold passes for another workspace too; they are never used for this one.
        let ours = passes.workspace.eq_ignore_ascii_case(&address.workspace);
        let (Some(expires_at), true) = (
            exp,
            ours && jwt::shape_ok(passes.renewal_pass.expose_secret()),
        ) else {
            return Err(self
                .refused(cache, address, credential_id, "unreadable")
                .await);
        };
        cache.entry = Some(Entry {
            credential_id,
            pass: passes.pass,
            renewal_pass: passes.renewal_pass,
            expires_at,
        });
        if expires_at - self.now() > RENEW_MARGIN_S {
            tracing::info!(target: "ordin_leanix", host = address.host.as_str(), "leanix.passes_read");
            return Ok(true);
        }
        Ok(false)
    }

    /// §5 steps 2 to 6, holding the cache lock.
    // spec: ordin-desktop/components/LeanixAdapter#SA-LX-12
    async fn renew_locked(
        &self,
        cache: &mut Cache,
        address: &LeanixAddress,
        credential_id: CredentialId,
    ) -> Result<(), LeanixError> {
        let Some(renewal_pass) = cache
            .entry
            .as_ref()
            .filter(|e| e.credential_id == credential_id)
            .map(|e| copy(&e.renewal_pass))
        else {
            return Err(self
                .refused(cache, address, credential_id, "unreadable")
                .await);
        };
        let answer = self.renewal_request(address, &renewal_pass).await;
        let (pass, renewal) = match answer {
            Renewal::Passes(pass, renewal) => (pass, renewal),
            Renewal::Refused => {
                return Err(self.refused(cache, address, credential_id, "refused").await)
            }
            Renewal::Unavailable => return fail(code::UNAVAILABLE),
            Renewal::Invalid => return fail(code::RESPONSE_INVALID),
        };
        let now = self.now();
        let Some(expires_at) = jwt::exp_of(pass.expose_secret())
            .filter(|exp| *exp > now)
            .filter(|_| jwt::shape_ok(renewal.expose_secret()))
        else {
            return Err(self
                .refused(cache, address, credential_id, "unreadable")
                .await);
        };
        cache.entry = Some(Entry {
            credential_id,
            pass,
            renewal_pass: renewal,
            expires_at,
        });
        tracing::info!(
            target: "ordin_leanix",
            host = address.host.as_str(),
            life_s = expires_at - now,
            "leanix.pass_renewed"
        );
        // Step 6: write both back into the window's page storage; a failure does not fail the call.
        if let Some(entry) = cache.entry.as_ref() {
            let passes = CapturedPasses {
                workspace: address.workspace.clone(),
                pass: copy(&entry.pass),
                renewal_pass: copy(&entry.renewal_pass),
            };
            let page = address.page_url();
            let stored =
                tokio::time::timeout(RENEW_TIMEOUT, self.window.store_passes(&page, &passes))
                    .await
                    .unwrap_or(Err(WindowError::TimedOut));
            if stored.is_err() {
                tracing::warn!(
                    target: "ordin_leanix",
                    host = address.host.as_str(),
                    "leanix.passes_store_failed"
                );
            }
        }
        Ok(())
    }

    /// §5 steps 2 and 3: LeanIX's own renewal request with the renewal pass. One attempt; no window.
    async fn renewal_request(
        &self,
        address: &LeanixAddress,
        renewal_pass: &SecretString,
    ) -> Renewal {
        let url = self.route(address.renewal_url());
        let body = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("refresh_token", renewal_pass.expose_secret())
            .append_pair("client_id", "local")
            .append_pair("grant_type", "refresh_token")
            .append_pair("workspace", &address.workspace)
            .finish();
        let sent = self
            .http
            .post(url)
            .header(
                reqwest::header::CONTENT_TYPE,
                "application/x-www-form-urlencoded",
            )
            .body(body)
            .timeout(RENEW_TIMEOUT)
            .send()
            .await;
        let response = match sent {
            Ok(r) => r,
            Err(_) => return Renewal::Unavailable,
        };
        let status = response.status().as_u16();
        match status {
            200 => {}
            400 | 401 => return Renewal::Refused,
            429 | 500..=599 => return Renewal::Unavailable,
            _ => return Renewal::Invalid,
        }
        let Ok(bytes) = crate::http::read_capped(response).await else {
            return Renewal::Invalid;
        };
        let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
            return Renewal::Invalid;
        };
        let text = |key: &str| json.get(key).and_then(|v| v.as_str()).map(str::to_owned);
        match (text("access_token"), text("refresh_token")) {
            (Some(pass), Some(renewal)) => {
                Renewal::Passes(SecretString::from(pass), SecretString::from(renewal))
            }
            _ => Renewal::Refused,
        }
    }

    /// §5 step 7: empty the cache, mark, tell Identity, answer LEANIX_SIGN_IN_NEEDED. No window.
    async fn refused(
        &self,
        cache: &mut Cache,
        address: &LeanixAddress,
        credential_id: CredentialId,
        reason: &'static str,
    ) -> LeanixError {
        cache.entry = None;
        cache.renewal_failed_for = Some(credential_id);
        let _ = self
            .identity
            .report_refused(credential_id, REFUSED_REASON)
            .await;
        tracing::warn!(
            target: "ordin_leanix",
            host = address.host.as_str(),
            reason = reason,
            "leanix.renewal_failed"
        );
        LeanixError::of(code::SIGN_IN_NEEDED)
    }

    /// The address a request goes to: `url` itself, or under `test-support` the same path on the stub.
    pub(crate) fn route(&self, url: url::Url) -> url::Url {
        match &self.base {
            None => url,
            Some(base) => {
                let mut routed = base.clone();
                routed.set_path(url.path());
                routed.set_query(url.query());
                routed
            }
        }
    }
}

enum Renewal {
    Passes(SecretString, SecretString),
    Refused,
    Unavailable,
    Invalid,
}

/// §1.1 and §3 step 5: an Identity failure seen by the adapter.
pub(crate) fn identity_error(e: CredError) -> LeanixError {
    if e.code() == "CRED_SIGN_IN_REQUIRED" {
        LeanixError::of(code::SIGN_IN_NEEDED)
    } else if e.retryable() {
        LeanixError::of(code::UNAVAILABLE)
    } else {
        LeanixError::of(code::SIGN_IN_NEEDED)
    }
}
