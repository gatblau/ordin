//! `serve`: start, re-bind on `configure_listening`, stop on `cancel` or when the profile forbids
//! listening (RemoteApi.md Internal Logic 1, 13.5).

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum_server::tls_rustls::RustlsConfig;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::error::RemoteApiError;
use crate::listen::ListeningRow;
use crate::tls::{is_private, material, server_config};
use crate::{http, keys, lock, Inner, ListenNotice, RemoteApi, Serving};

/// In-flight requests are waited for this long on stop (Internal Logic 1.6).
const STOP_WAIT: Duration = Duration::from_secs(5);

/// One bound listener.
struct Listener {
    handle: axum_server::Handle<SocketAddr>,
    task: tokio::task::JoinHandle<()>,
}

impl Listener {
    async fn stop(self) {
        self.handle.graceful_shutdown(Some(STOP_WAIT));
        let _ = tokio::time::timeout(STOP_WAIT + Duration::from_secs(1), self.task).await;
    }
}

/// Ends every open event stream, then stops the listener (Internal Logic 1.6, 13.5).
async fn stop(inner: &Inner, listener: Option<Listener>) {
    inner.streams.end_all();
    if let Some(listener) = listener {
        listener.stop().await;
    }
}

/// Ends the journal subscription when `serve` returns.
struct Unsubscribed<'a>(&'a Inner, ordin_journal::SubscriptionId);

impl Drop for Unsubscribed<'_> {
    fn drop(&mut self) {
        self.0.journal.unsubscribe(self.1);
        self.0.streams.end_all();
    }
}

/// Clears the notice sender when `serve` returns, so `configure_listening` stops waiting for it.
struct NoticesCleared<'a>(&'a Inner);

impl Drop for NoticesCleared<'_> {
    fn drop(&mut self) {
        *lock(&self.0.listen_notices) = None;
    }
}

impl RemoteApi {
    /// True while `serve` runs past its start: its address is bound, or none is configured yet.
    pub fn is_serving(&self) -> bool {
        lock(&self.inner.listen_notices).is_some()
    }

    /// Serves until `cancel`. Returns at once with `Ok(Serving::Off)` when the profile forbids
    /// listening. With no listening settings stored it opens no port and waits for
    /// `configure_listening` or `cancel`; `cancel` then returns `Ok(Serving::Stopped)`.
    // spec: ordin-desktop/components/RemoteApi#SA-RECON-01
    pub async fn serve(&self, cancel: CancellationToken) -> Result<Serving, RemoteApiError> {
        let inner = &self.inner;
        if !inner.listening_allowed() {
            tracing::info!(target: "ordin::remote_api", reason = "profile", "rapi.off");
            return Ok(Serving::Off);
        }
        let mut current = match inner.listening_row().await? {
            None => {
                tracing::info!(target: "ordin::remote_api", reason = "not_configured", "rapi.off");
                None
            }
            Some(row) => Some(bind(self.inner.clone(), &row).await?),
        };
        inner.reload_keys().await?;
        // One subscription feeds every open stream (Internal Logic 9.8).
        let subscription = inner.journal.subscribe(Arc::new(crate::events::FanOut {
            backend: inner.backend,
            streams: Arc::clone(&inner.streams),
        }));
        let _unsubscribed = Unsubscribed(inner, subscription);

        let (notices, mut changes) = mpsc::channel::<ListenNotice>(4);
        *lock(&inner.listen_notices) = Some(notices);
        let _cleared = NoticesCleared(inner);

        // The pairing cache is read again every 2 s, so a pairing ended by another process is seen.
        let reload_stop = cancel.child_token();
        let _reload_stopped = reload_stop.clone().drop_guard();
        let reloader = self.inner.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = reload_stop.cancelled() => return,
                    _ = tokio::time::sleep(keys::RELOAD_EVERY) => {
                        let _ = reloader.reload_keys().await;
                    }
                }
            }
        });

        let mut profile = inner.profile.subscribe();
        let mut profile_open = true;
        loop {
            tokio::select! {
                _ = cancel.cancelled() => {
                    stop(inner, current).await;
                    return Ok(Serving::Stopped);
                }
                changed = profile.changed(), if profile_open => {
                    if changed.is_err() {
                        profile_open = false;
                        continue;
                    }
                    if !inner.listening_allowed() {
                        stop(inner, current).await;
                        tracing::info!(target: "ordin::remote_api", reason = "profile", "rapi.off");
                        return Ok(Serving::Off);
                    }
                }
                Some(reply) = changes.recv() => {
                    stop(inner, current.take()).await;
                    let outcome = match inner.listening_row().await {
                        Ok(None) => Ok(None),
                        Ok(Some(row)) => bind(self.inner.clone(), &row).await.map(Some),
                        Err(error) => Err(error),
                    };
                    match outcome {
                        Ok(listener) => {
                            current = listener;
                            let _ = reply.send(Ok(()));
                        }
                        Err(error) => {
                            tracing::warn!(target: "ordin::remote_api", code = ordin_types::CodedError::code(&error), "rapi.bind_failed");
                            let _ = reply.send(Err(error));
                        }
                    }
                }
            }
        }
    }
}

/// Internal Logic 1.2–1.5: checks the stored settings, builds the TLS configuration and binds.
async fn bind(inner: Arc<Inner>, row: &ListeningRow) -> Result<Listener, RemoteApiError> {
    if !is_private(row.address) || row.port < 1025 {
        return Err(RemoteApiError::AddressNotPrivate);
    }
    let key = inner
        .secrets
        .remote_api_tls_key()
        .await
        .map_err(|_| RemoteApiError::SecretStore)?
        .ok_or(RemoteApiError::TlsMaterialInvalid)?;
    let parsed = material(&row.certificate_chain_pem, &key)?;
    let config = server_config(&parsed, inner.client_certificate_required())?;
    let address = SocketAddr::new(row.address, row.port);
    let listener = std::net::TcpListener::bind(address).map_err(|_| {
        tracing::warn!(target: "ordin::remote_api", %address, "rapi.bind_failed");
        RemoteApiError::BindFailed
    })?;
    listener
        .set_nonblocking(true)
        .map_err(|_| RemoteApiError::BindFailed)?;
    let server = axum_server::from_tcp_rustls(listener, RustlsConfig::from_config(config))
        .map_err(|_| RemoteApiError::BindFailed)?;
    let handle = axum_server::Handle::new();
    let app = http::router(inner).into_make_service_with_connect_info::<SocketAddr>();
    let task = tokio::spawn({
        let server = server.handle(handle.clone());
        async move {
            if server.serve(app).await.is_err() {
                tracing::warn!(target: "ordin::remote_api", "rapi.bind_failed");
            }
        }
    });
    tracing::info!(target: "ordin::remote_api", address = %row.address, port = row.port, "rapi.listening");
    Ok(Listener { handle, task })
}
