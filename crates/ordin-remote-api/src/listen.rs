//! `configure_listening` and `listening` (RemoteApi.md Internal Logic 13, 14).

use std::net::IpAddr;
use std::time::Duration;

use ordin_types::num::Sha256Hex;
use ordin_types::time::Timestamp;
use tokio::sync::oneshot;

use crate::error::RemoteApiError;
use crate::tls::{is_private, material, server_config};
use crate::{lock, Inner, ListenSettings, ListenSummary, RemoteApi};

/// How long `configure_listening` waits for a running `serve` to re-bind (Internal Logic 13.5).
const REBIND_WAIT: Duration = Duration::from_secs(5);

/// The `remote_api_listening` row.
pub(crate) struct ListeningRow {
    pub(crate) address: IpAddr,
    pub(crate) port: u16,
    pub(crate) certificate_chain_pem: String,
    pub(crate) fingerprint: Sha256Hex,
    pub(crate) changed_at: Timestamp,
}

impl Inner {
    /// The stored row; a row that does not parse reads as `AddressNotPrivate` at start, so it is
    /// returned with what it holds.
    pub(crate) async fn listening_row(&self) -> Result<Option<ListeningRow>, RemoteApiError> {
        let Some(crate::store::ListeningColumns {
            address,
            port,
            certificate_chain_pem,
            fingerprint,
            changed_at,
        }) = self.store.listening().await?
        else {
            return Ok(None);
        };
        Ok(Some(ListeningRow {
            address: address
                .parse()
                .map_err(|_| RemoteApiError::AddressNotPrivate)?,
            port: u16::try_from(port).map_err(|_| RemoteApiError::AddressNotPrivate)?,
            certificate_chain_pem,
            fingerprint: Sha256Hex(fingerprint),
            changed_at: changed_at.unwrap_or_else(Timestamp::now),
        }))
    }

    pub(crate) fn listening_allowed(&self) -> bool {
        self.profile.current().document.server.listening_allowed
    }

    pub(crate) fn client_certificate_required(&self) -> bool {
        self.profile
            .current()
            .document
            .server
            .client_certificate_required
    }
}

impl RemoteApi {
    /// Stores the listening settings (`Some`) or switches listening off (`None`). A running `serve`
    /// re-binds and this call waits up to 5 s for the outcome.
    // spec: ordin-desktop/components/RemoteApi#configure_listening
    pub async fn configure_listening(
        &self,
        s: Option<ListenSettings>,
    ) -> Result<(), RemoteApiError> {
        let inner = &self.inner;
        let data = match s {
            Some(s) => {
                if !is_private(s.address) {
                    return Err(RemoteApiError::AddressNotPrivate);
                }
                if s.port < 1025 {
                    return Err(RemoteApiError::PortInvalid);
                }
                if !inner.listening_allowed() {
                    // spec: ordin-desktop/components/RemoteApi#RAPI_LISTENING_FORBIDDEN
                    return Err(RemoteApiError::ListeningForbidden);
                }
                let parsed = material(&s.certificate_chain_pem, &s.key_pem)?;
                server_config(&parsed, inner.client_certificate_required())?;
                // The key is stored before the row, so a row never names a key that is not there.
                inner
                    .secrets
                    .put_remote_api_tls_key(s.key_pem)
                    .await
                    .map_err(|_| RemoteApiError::SecretStore)?;
                inner
                    .store
                    .put_listening(
                        &s.address.to_string(),
                        s.port,
                        &s.certificate_chain_pem,
                        &parsed.fingerprint.0,
                        Timestamp::now(),
                    )
                    .await?;
                serde_json::json!({
                    "address": s.address.to_string(),
                    "port": s.port,
                    "fingerprint": parsed.fingerprint.0,
                })
            }
            None => {
                inner.store.delete_listening().await?;
                inner
                    .secrets
                    .delete_remote_api_tls_key()
                    .await
                    .map_err(|_| RemoteApiError::SecretStore)?;
                serde_json::json!({ "off": true })
            }
        };
        inner
            .record(
                "remote_api_listening_changed",
                "The listening settings changed.",
                data,
            )
            .await;
        let notices = lock(&inner.listen_notices).clone();
        let Some(notices) = notices else {
            return Ok(());
        };
        let (reply, outcome) = oneshot::channel();
        if notices.send(reply).await.is_err() {
            // `serve` ended meanwhile; the next start binds.
            return Ok(());
        }
        match tokio::time::timeout(REBIND_WAIT, outcome).await {
            Ok(Ok(result)) => result,
            _ => Err(RemoteApiError::BindFailed),
        }
    }

    /// The stored listening settings, without the key; `None` when listening is not set.
    pub async fn listening(&self) -> Result<Option<ListenSummary>, RemoteApiError> {
        Ok(self.inner.listening_row().await?.map(|row| ListenSummary {
            address: row.address,
            port: row.port,
            fingerprint: row.fingerprint,
            changed_at: row.changed_at,
        }))
    }
}
