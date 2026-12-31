//! The key check of the bearer routes and the failed-check lockout (RemoteApi.md Internal Logic 3, 4).

use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::sync::{Mutex, RwLock};
use std::time::{Duration, Instant};

use ordin_service_api::CallOrigin;
use ordin_types::encoding::b64url_decode_exact;
use ordin_types::time::Timestamp;
use ordin_types::DesktopPairingId;
use sha2::{Digest, Sha256};
use subtle::{ConditionallySelectable, ConstantTimeEq};

use crate::error::RemoteApiError;
use crate::{lock, Inner};

/// 10 failures within this window lock the address (2D-4).
const FAILURE_WINDOW: Duration = Duration::from_secs(60);
const FAILURES_TO_LOCK: usize = 10;
/// How long a locked address is refused (2D-4).
pub(crate) const LOCK_FOR: Duration = Duration::from_secs(10 * 60);
/// How often the cache is read again from the datastore (Internal Logic 3.1).
pub(crate) const RELOAD_EVERY: Duration = Duration::from_secs(2);

/// One `paired` row of the cache.
#[derive(Clone)]
struct Cached {
    id: DesktopPairingId,
    computer_name: String,
    hash: [u8; 32],
}

#[derive(Default)]
struct AddressFailures {
    times: VecDeque<Instant>,
    locked_until: Option<Instant>,
}

/// The pairing cache and the per-address failures (memory only).
pub(crate) struct Keys {
    cache: RwLock<Vec<Cached>>,
    failures: Mutex<HashMap<IpAddr, AddressFailures>>,
}

/// Why a key check refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refused {
    /// 429 `DESK_ADDRESS_LOCKED`.
    Locked,
    /// 401 `SVC_UNAUTHENTICATED`.
    Unauthenticated,
    /// 429 `SVC_RATE_LIMITED`: the key was right but the pairing's bucket is empty (Internal Logic 8.1).
    RateLimited,
}

impl Keys {
    pub(crate) fn new() -> Keys {
        Keys {
            cache: RwLock::new(Vec::new()),
            failures: Mutex::new(HashMap::new()),
        }
    }
}

/// `Bearer ` and 43 characters of base64url, decoded to 32 bytes.
fn bearer_key(header: Option<&str>) -> Option<zeroize::Zeroizing<Vec<u8>>> {
    let token = header?.strip_prefix("Bearer ")?;
    if token.len() != 43 {
        return None;
    }
    b64url_decode_exact(token, 32, "SVC_UNAUTHENTICATED")
        .ok()
        .map(zeroize::Zeroizing::new)
}

impl Inner {
    /// Reads the `paired` rows into the cache (Internal Logic 3.1).
    pub(crate) async fn reload_keys(&self) -> Result<(), RemoteApiError> {
        let rows = self.store.paired_keys().await?;
        let mut cache = Vec::with_capacity(rows.len());
        for crate::store::PairedKey {
            id,
            computer_name,
            hash,
        } in rows
        {
            let Some(hash) = hex32(&hash) else {
                continue;
            };
            cache.push(Cached {
                id,
                computer_name,
                hash,
            });
        }
        let paired: std::collections::HashSet<DesktopPairingId> =
            cache.iter().map(|c| c.id).collect();
        *self
            .keys
            .cache
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = cache;
        // A pairing that left `paired` loses its stream, also when another process ended it
        // (Internal Logic 9.6).
        self.streams.end_unless(|id| paired.contains(id));
        // A removed membership stops that team's events within one reload (RAPI-TS-3).
        #[cfg(feature = "team-profile")]
        self.reload_teams().await;
        Ok(())
    }

    /// Checks the bearer header of a request from `ip` (Internal Logic 3.2–3.4).
    // spec: ordin-desktop/components/RemoteApi#SA-XC-01
    pub(crate) async fn check_key(
        &self,
        ip: IpAddr,
        header: Option<&str>,
    ) -> Result<CallOrigin, Refused> {
        let now = Instant::now();
        {
            let mut failures = lock(&self.keys.failures);
            if let Some(entry) = failures.get_mut(&ip) {
                match entry.locked_until {
                    Some(until) if until > now => return Err(Refused::Locked),
                    Some(_) => entry.locked_until = None,
                    None => {}
                }
            }
        }
        if let Some(key) = bearer_key(header) {
            let digest: [u8; 32] = Sha256::digest(key.as_slice()).into();
            let cache = self
                .keys
                .cache
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone();
            // Every row is visited whatever the result; the index of the match is selected without a
            // branch on the comparison.
            let mut found = subtle::Choice::from(0u8);
            let mut index = 0u32;
            for (i, row) in cache.iter().enumerate() {
                let same = row.hash.ct_eq(&digest);
                index = u32::conditional_select(&index, &(i as u32), same);
                found |= same;
            }
            if bool::from(found) {
                let row = &cache[index as usize];
                return Ok(CallOrigin::PairedDesktop {
                    desktop_pairing_id: row.id,
                    computer_name: row.computer_name.clone(),
                });
            }
        }
        self.key_failed(ip, now).await;
        Err(Refused::Unauthenticated)
    }

    /// Counts a failure for `ip`; the tenth inside a minute locks it for 10 minutes (Internal Logic 4).
    // spec: ordin-desktop/components/RemoteApi#DESK_ADDRESS_LOCKED
    async fn key_failed(&self, ip: IpAddr, now: Instant) {
        let (count, locked) = {
            let mut failures = lock(&self.keys.failures);
            let entry = failures.entry(ip).or_default();
            while entry
                .times
                .front()
                .is_some_and(|t| now.duration_since(*t) > FAILURE_WINDOW)
            {
                entry.times.pop_front();
            }
            entry.times.push_back(now);
            let count = entry.times.len();
            if count >= FAILURES_TO_LOCK {
                entry.times.clear();
                entry.locked_until = Some(now + LOCK_FOR);
                (count, true)
            } else {
                (count, false)
            }
        };
        tracing::warn!(target: "ordin::remote_api", client_ip = %ip, failures_in_minute = count, "rapi.key_failed");
        if locked {
            let until = Timestamp::from_unix_millis(
                Timestamp::now().unix_millis() + LOCK_FOR.as_millis() as i64,
            )
            .unwrap_or_else(|_| Timestamp::now());
            self.record(
                "remote_api_address_locked",
                "An address was refused for 10 minutes after 10 failed key checks.",
                serde_json::json!({ "address": ip.to_string(), "until": until.to_wire() }),
            )
            .await;
        }
    }
}

/// 64 lower-case hex characters to 32 bytes.
pub(crate) fn hex32(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, pair) in text.as_bytes().chunks(2).enumerate() {
        let s = std::str::from_utf8(pair).ok()?;
        out[i] = u8::from_str_radix(s, 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bearer_key_is_43_base64url_characters() {
        let good = "AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE";
        assert_eq!(
            bearer_key(Some(&format!("Bearer {good}"))).map(|k| k.to_vec()),
            Some(vec![1u8; 32])
        );
        for bad in [
            None,
            Some("Bearer"),
            Some("Basic AQEB"),
            Some("Bearer AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQ"),
            Some("Bearer AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE="),
            Some("bearer AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE"),
        ] {
            assert!(bearer_key(bad).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn hex_reads_only_64_characters() {
        assert_eq!(hex32(&"00".repeat(32)), Some([0u8; 32]));
        assert_eq!(hex32("abc"), None);
        assert_eq!(hex32(&"zz".repeat(32)), None);
    }
}
