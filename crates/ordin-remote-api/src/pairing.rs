//! Pairing: `start_pairing`, `list_pairings`, `end_pairing` and `POST /v1/pairing` (RemoteApi.md
//! Internal Logic 5–7).

use ordin_service_api::pairing::{
    display_code, normalise_code, PairReply, PairRequest, PairingLine,
};
use ordin_service_api::ServiceApiVersion;
use ordin_types::encoding::b64url_encode;
use ordin_types::num::Sha256Hex;
use ordin_types::time::Timestamp;
use ordin_types::DesktopPairingId;
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization as _;
use zeroize::Zeroizing;

use crate::error::RemoteApiError;
use crate::store::{PairAttempt, PairStep};
use crate::{Inner, PairingOffer, PairingSummary, RemoteApi};

/// A code is valid this long (2D-4).
const CODE_VALID_MS: i64 = 10 * 60 * 1000;
/// Wrong codes are counted over this window (2D-4).
const ATTEMPT_WINDOW_MS: i64 = 10 * 60 * 1000;
/// This many wrong codes in the window stop pairing (2D-4).
const ATTEMPTS_TO_STOP: i64 = 5;
/// The hash a pending pairing holds before its code is used (Shared Context).
const NO_KEY_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Why `POST /v1/pairing` refused (Error Table).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PairFailure {
    Input,
    Version,
    Name,
    Code,
    Expired,
    Stopped,
    TooMany,
    Datastore,
}

impl PairFailure {
    // spec: ordin-desktop/components/RemoteApi#RAPI-WR-4
    pub(crate) fn code(self) -> &'static str {
        match self {
            PairFailure::Input => "SVC_INPUT_INVALID",
            PairFailure::Version => "SVC_VERSION_UNSUPPORTED",
            PairFailure::Name => "DESK_NAME_INVALID",
            PairFailure::Code => "DESK_CODE_INVALID",
            PairFailure::Expired => "DESK_CODE_EXPIRED",
            PairFailure::Stopped => "DESK_PAIRING_STOPPED",
            PairFailure::TooMany => "DESK_TOO_MANY",
            PairFailure::Datastore => "RAPI_DATASTORE",
        }
    }

    pub(crate) fn status(self) -> u16 {
        match self {
            PairFailure::Input | PairFailure::Name => 422,
            PairFailure::Version => 409,
            PairFailure::Code
            | PairFailure::Expired
            | PairFailure::Stopped
            | PairFailure::TooMany => 403,
            PairFailure::Datastore => 503,
        }
    }

    /// Wrong, expired and stopped codes share one sentence so a caller cannot tell them apart
    /// (Internal Logic 5.6).
    pub(crate) fn sentence_code(self) -> &'static str {
        match self {
            PairFailure::Expired | PairFailure::Stopped => PairFailure::Code.code(),
            other => other.code(),
        }
    }
}

impl From<sqlx::Error> for PairFailure {
    fn from(error: sqlx::Error) -> Self {
        let _ = RemoteApiError::from(error);
        PairFailure::Datastore
    }
}

impl From<RemoteApiError> for PairFailure {
    fn from(_: RemoteApiError) -> Self {
        PairFailure::Datastore
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest: [u8; 32] = Sha256::digest(bytes).into();
    Sha256Hex::from_digest(&digest).0
}

/// Fills `buf` from the operating system's random source.
fn fill_random(buf: &mut [u8]) -> Result<(), RemoteApiError> {
    use rand::TryRng as _;
    // `RAPI_DATASTORE` (503, retryable) is the crate's one "try again" code.
    // spec: ordin-desktop/components/RemoteApi#RAPI-WR-3
    rand::rngs::SysRng
        .try_fill_bytes(buf)
        .map_err(|_| RemoteApiError::Datastore)
}

/// 8 symbols of the 32-symbol alphabet. 256 is a multiple of 32, so the low five bits of a random
/// byte pick a symbol without modulo bias (Internal Logic 6: no bias).
fn new_code() -> Result<String, RemoteApiError> {
    let alphabet = ordin_service_api::pairing::CODE_ALPHABET.as_bytes();
    let mut bytes = [0u8; 8];
    fill_random(&mut bytes)?;
    Ok(bytes
        .iter()
        .map(|b| alphabet[usize::from(b & 0x1f)] as char)
        .collect())
}

impl RemoteApi {
    /// Starts a pairing: a new pending row and a code valid 10 minutes.
    // spec: ordin-desktop/components/RemoteApi#start_pairing
    pub async fn start_pairing(&self) -> Result<PairingOffer, RemoteApiError> {
        let inner = &self.inner;
        let code = new_code()?;
        let id = DesktopPairingId::new();
        let now = Timestamp::now();
        let expires = Timestamp::from_unix_millis(now.unix_millis() + CODE_VALID_MS)
            .map_err(|_| RemoteApiError::Datastore)?;
        inner
            .store
            .start_pairing(id, NO_KEY_HASH, expires, &sha256_hex(code.as_bytes()))
            .await?;
        let pairing_line = inner.listening_row().await?.map(|row| {
            PairingLine {
                host: row.address.to_string(),
                port: row.port,
                fingerprint: row.fingerprint,
                code: code.clone(),
            }
            .format()
        });
        Ok(PairingOffer {
            desktop_pairing_id: id,
            code: display_code(&code),
            expires_at: expires,
            pairing_line,
        })
    }

    /// Every pairing, oldest first.
    pub async fn list_pairings(&self) -> Result<Vec<PairingSummary>, RemoteApiError> {
        self.inner.store.list_pairings().await
    }

    /// Ends a pairing; its key is refused from the next request on.
    // spec: ordin-desktop/components/RemoteApi#end_pairing
    pub async fn end_pairing(&self, id: DesktopPairingId) -> Result<(), RemoteApiError> {
        self.inner.end(id).await
    }

    /// Ends a pairing inside the caller's PostgreSQL transaction, for the Team Server's member
    /// removal (TeamServer.md TS-PG-2): `ended` and its pending code gone, nothing committed. An
    /// already ended pairing is left as it is; an unknown id answers `DESK_UNKNOWN`. After the caller
    /// commits, the 2 s key-cache reload refuses the key and ends the stream (Internal Logic 7). On a
    /// SQLite datastore it answers `RAPI_DATASTORE`.
    // spec: ordin-desktop/components/RemoteApi#RAPI-PG-4
    #[cfg(feature = "team-profile")]
    pub async fn end_pairing_in(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        id: DesktopPairingId,
    ) -> Result<(), RemoteApiError> {
        if !matches!(
            self.inner.journal.datastore(),
            ordin_journal::Datastore::Postgres(_)
        ) {
            return Err(RemoteApiError::Datastore);
        }
        crate::store::end_in(tx, id).await
    }
}

impl Inner {
    /// Internal Logic 7: set `ended`, reload the cache, record it.
    pub(crate) async fn end(&self, id: DesktopPairingId) -> Result<(), RemoteApiError> {
        let changed = self.store.end(id).await?;
        if changed == 0 {
            return Err(RemoteApiError::UnknownPairing);
        }
        self.reload_keys().await?;
        self.rate.forget(id);
        self.replays.forget(id);
        self.record(
            "remote_api_desktop_unpaired",
            "A desktop's pairing was ended.",
            serde_json::json!({ "desktop_pairing_id": id.to_string() }),
        )
        .await;
        Ok(())
    }

    /// `POST /v1/pairing` (Internal Logic 5).
    // spec: ordin-desktop/components/RemoteApi#DESK_CODE_INVALID
    pub(crate) async fn pair(&self, body: &[u8]) -> Result<PairReply, PairFailure> {
        let request: PairRequest = serde_json::from_slice(body).map_err(|_| PairFailure::Input)?;
        if !ServiceApiVersion::desktop_accepts(request.api_version, ServiceApiVersion::CURRENT) {
            return Err(PairFailure::Version);
        }
        let name: String = request
            .computer_name
            .nfc()
            .collect::<String>()
            .trim()
            .to_owned();
        if !(1..=63).contains(&name.chars().count()) {
            return Err(PairFailure::Name);
        }
        let code = normalise_code(&request.code).map_err(|_| PairFailure::Code)?;

        let now = Timestamp::now();
        let window_start =
            Timestamp::from_unix_millis(now.unix_millis() - ATTEMPT_WINDOW_MS).unwrap_or(now);
        // The key is drawn before the transaction so the store's one transaction holds every write.
        let mut key = Zeroizing::new([0u8; 32]);
        fill_random(key.as_mut_slice())?;
        let key_hash = sha256_hex(key.as_slice());
        let step = self
            .store
            .pair(PairAttempt {
                now,
                window_start,
                code_hash: &sha256_hex(code.as_bytes()),
                attempts_to_stop: ATTEMPTS_TO_STOP,
                max_paired: self.cfg.max_paired_desktops,
                key_hash: &key_hash,
                computer_name: &name,
            })
            .await?;
        let desktop_pairing_id = match step {
            PairStep::Stopped => return Err(PairFailure::Stopped),
            PairStep::WrongCode => return Err(PairFailure::Code),
            PairStep::Expired => return Err(PairFailure::Expired),
            PairStep::TooMany => return Err(PairFailure::TooMany),
            PairStep::Paired(id) => id,
        };
        let id = desktop_pairing_id.to_string();
        // The Team Server adds the invited membership before the caches are read again (RAPI-TS-1).
        #[cfg(feature = "team-profile")]
        self.notify_paired(desktop_pairing_id, &name).await;
        self.reload_keys().await?;
        self.record(
            "remote_api_desktop_paired",
            "A desktop was paired.",
            serde_json::json!({ "desktop_pairing_id": id, "computer_name": name }),
        )
        .await;
        Ok(PairReply {
            desktop_pairing_id,
            desktop_key: b64url_encode(key.as_slice()),
            backend: self.backend,
            server_name: self.cfg.server_name.clone(),
            api_version: ServiceApiVersion::CURRENT,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_code_is_eight_symbols_of_the_alphabet() {
        let code = new_code().unwrap();
        assert_eq!(code.len(), 8);
        assert!(normalise_code(&code).is_ok(), "{code}");
    }

    #[test]
    fn expired_and_stopped_share_the_wrong_code_sentence() {
        assert_eq!(PairFailure::Expired.sentence_code(), "DESK_CODE_INVALID");
        assert_eq!(PairFailure::Stopped.sentence_code(), "DESK_CODE_INVALID");
        assert_eq!(PairFailure::Name.sentence_code(), "DESK_NAME_INVALID");
    }
}
