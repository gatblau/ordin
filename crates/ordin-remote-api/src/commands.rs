//! The command route's own rules: the per-pairing token bucket, the request-id replay cache, and
//! `approval.decide` through the Approval Service (RemoteApi.md Internal Logic 8.1, 8.2, 8.4).

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ordin_approval::PressOrigin;
use ordin_service_api::commands::approval::ApprovalPress;
use ordin_service_api::{
    accept, handle, CallOrigin, CommandOutcome, CommandReply, Incoming, ServiceError,
};
use ordin_types::{DesktopPairingId, RepairAction};
use serde_json::Value;
use tokio::sync::OnceCell;

use crate::{lock, Inner};

/// A reply is answered again from the cache for this long (LW-3).
const REPLAY_FOR: Duration = Duration::from_secs(10 * 60);
/// Most cached replies per pairing; the oldest is evicted first.
const REPLAYS_PER_PAIRING: usize = 10_000;
/// A reply larger than this is not cached (*Performance*): a resend dispatches again.
const MAX_CACHED_REPLY_BYTES: usize = 256 * 1024;
/// `approval.decide` answers within the `Interactive` deadline (Internal Logic 8.2).
const DECIDE_DEADLINE: Duration = Duration::from_secs(10);

/// The status and JSON of one reply.
pub(crate) type Reply = (u16, String);

// ---------------------------------------------------------------- the token bucket

struct Bucket {
    tokens: f64,
    at: Instant,
}

/// One token bucket per pairing (memory only).
#[derive(Default)]
pub(crate) struct RateLimits {
    buckets: Mutex<HashMap<DesktopPairingId, Bucket>>,
}

impl RateLimits {
    /// Takes one token; `false` when the pairing's bucket is empty. The bucket refills at
    /// `per_second` and holds twice that (Internal Logic 8.1).
    // spec: ordin-desktop/components/RemoteApi#SVC_RATE_LIMITED
    pub(crate) fn take(&self, pairing: DesktopPairingId, per_second: u32, now: Instant) -> bool {
        let rate = f64::from(per_second.max(1));
        let burst = rate * 2.0;
        let mut buckets = lock(&self.buckets);
        let bucket = buckets.entry(pairing).or_insert(Bucket {
            tokens: burst,
            at: now,
        });
        let elapsed = now.saturating_duration_since(bucket.at).as_secs_f64();
        bucket.tokens = (bucket.tokens + elapsed * rate).min(burst);
        bucket.at = now;
        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            true
        } else {
            false
        }
    }

    /// Forgets an ended pairing's bucket.
    pub(crate) fn forget(&self, pairing: DesktopPairingId) {
        lock(&self.buckets).remove(&pairing);
    }
}

// ---------------------------------------------------------------- the replay cache

struct Replayed {
    at: Instant,
    reply: Arc<OnceCell<Reply>>,
}

#[derive(Default)]
struct PairingReplays {
    by_id: HashMap<String, Replayed>,
    /// Request ids, oldest first.
    order: VecDeque<String>,
}

impl PairingReplays {
    fn expire(&mut self, now: Instant) {
        while let Some(oldest) = self.order.front() {
            let old = self
                .by_id
                .get(oldest)
                .is_none_or(|r| now.saturating_duration_since(r.at) > REPLAY_FOR);
            if !old && self.order.len() <= REPLAYS_PER_PAIRING {
                break;
            }
            if let Some(id) = self.order.pop_front() {
                self.by_id.remove(&id);
            }
        }
    }
}

/// Per pairing, `request_id → reply`, kept 10 minutes (Internal Logic 8.4).
// spec: ordin-desktop/components/RemoteApi#RAPI-WR-5
#[derive(Default)]
pub(crate) struct Replays {
    pairings: Mutex<HashMap<DesktopPairingId, PairingReplays>>,
}

impl Replays {
    /// The cell holding the reply of `request_id`, created when absent.
    fn cell(
        &self,
        pairing: DesktopPairingId,
        request_id: &str,
        now: Instant,
    ) -> Arc<OnceCell<Reply>> {
        let mut pairings = lock(&self.pairings);
        let replays = pairings.entry(pairing).or_default();
        replays.expire(now);
        if let Some(found) = replays.by_id.get(request_id) {
            return found.reply.clone();
        }
        let reply = Arc::new(OnceCell::new());
        replays.by_id.insert(
            request_id.to_owned(),
            Replayed {
                at: now,
                reply: reply.clone(),
            },
        );
        replays.order.push_back(request_id.to_owned());
        replays.expire(now);
        reply
    }

    /// Drops the entry of `request_id`: its reply is not kept (too large, or not sent).
    fn drop_entry(&self, pairing: DesktopPairingId, request_id: &str) {
        let mut pairings = lock(&self.pairings);
        if let Some(replays) = pairings.get_mut(&pairing) {
            replays.by_id.remove(request_id);
            replays.order.retain(|id| id != request_id);
        }
    }

    /// Forgets an ended pairing's replies.
    pub(crate) fn forget(&self, pairing: DesktopPairingId) {
        lock(&self.pairings).remove(&pairing);
    }
}

/// The envelope's `request_id`, read without checking the rest (the Service API checks it).
fn request_id_of(body: &[u8]) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Id {
        request_id: String,
    }
    serde_json::from_slice::<Id>(body)
        .ok()
        .map(|id| id.request_id)
}

// ---------------------------------------------------------------- dispatch

/// What the command route hands over once the key and the body are checked.
pub(crate) struct Command<'a> {
    pub(crate) body: &'a [u8],
    pub(crate) routed_name: &'a str,
    pub(crate) origin: CallOrigin,
    pub(crate) deadline: Instant,
    pub(crate) cancel: tokio_util::sync::CancellationToken,
}

impl Inner {
    /// Runs one command, through the replay cache when it changes something. Returns the reply and
    /// whether it was answered from the cache.
    // spec: ordin-desktop/components/RemoteApi#LW-3
    pub(crate) async fn run_command(&self, command: Command<'_>) -> (Reply, bool) {
        let changes = ordin_service_api::command(command.routed_name)
            .is_some_and(|meta| meta.effect == ordin_service_api::Effect::Change);
        let pairing = match &command.origin {
            CallOrigin::PairedDesktop {
                desktop_pairing_id, ..
            } => Some(*desktop_pairing_id),
            CallOrigin::LocalScreens => None,
        };
        let keyed = match (changes, pairing, request_id_of(command.body)) {
            (true, Some(pairing), Some(id)) => Some((pairing, id)),
            _ => None,
        };
        let Some((pairing, request_id)) = keyed else {
            return (self.dispatch(command).await, false);
        };
        let cell = self.replays.cell(pairing, &request_id, Instant::now());
        let mut ran = false;
        let reply = cell
            .get_or_init(|| {
                ran = true;
                self.dispatch(command)
            })
            .await
            .clone();
        if ran && (reply.0 == 0 || reply.1.len() > MAX_CACHED_REPLY_BYTES) {
            self.replays.drop_entry(pairing, &request_id);
        }
        (reply, !ran)
    }

    /// `approval.decide` through the Approval Service; every other command through `handle`.
    async fn dispatch(&self, command: Command<'_>) -> Reply {
        let incoming = Incoming {
            body: command.body,
            routed_name: command.routed_name,
            origin: command.origin.clone(),
            this_backend: self.backend,
            groups: self.api.groups(),
        };
        if command.routed_name == "approval.decide" {
            if let CallOrigin::PairedDesktop { computer_name, .. } = &command.origin {
                // A refused envelope falls through to `handle`, which refuses it the same way.
                if let Ok(accepted) = accept(&incoming) {
                    return self
                        .decide(accepted.request_id, accepted.input, computer_name.clone())
                        .await;
                }
            }
        }
        let reply = handle(
            self.api.as_ref(),
            self.sentences.as_ref(),
            incoming,
            command.deadline,
            command.cancel,
        )
        .await;
        (reply.http_status, reply.json)
    }

    /// Internal Logic 8.2: the press is checked by the Approval Service with the desktop's name; a
    /// refusal is a domain refusal (status 200).
    // spec: ordin-desktop/components/RemoteApi#APPR_CARD_ALREADY_DECIDED
    async fn decide(
        &self,
        request_id: ordin_types::CommandRequestId,
        input: Value,
        computer_name: String,
    ) -> Reply {
        let press: ApprovalPress = match serde_json::from_value(input) {
            Ok(press) => press,
            Err(_) => return self.error_reply(request_id, 422, "SVC_INPUT_INVALID", None),
        };
        let decided = tokio::time::timeout(
            DECIDE_DEADLINE,
            self.approvals
                .decide(press, PressOrigin::PairedDesktop { computer_name }),
        )
        .await;
        match decided {
            Ok(Ok(outcome)) => {
                let reply = CommandReply {
                    request_id,
                    outcome: CommandOutcome::Ok { result: outcome },
                };
                match serde_json::to_string(&reply) {
                    Ok(json) => (200, json),
                    Err(_) => self.error_reply(request_id, 500, "SVC_INTERNAL", None),
                }
            }
            Ok(Err(error)) => self.error_reply(request_id, 200, error.code(), None),
            Err(_elapsed) => self.error_reply(
                request_id,
                503,
                "SVC_DEADLINE",
                Some(RepairAction::TryAgain),
            ),
        }
    }

    fn error_reply(
        &self,
        request_id: ordin_types::CommandRequestId,
        status: u16,
        code: &str,
        action: Option<RepairAction>,
    ) -> Reply {
        let reply: CommandReply<Value> = CommandReply {
            request_id,
            outcome: CommandOutcome::Error {
                error: ServiceError {
                    code: code.to_owned(),
                    message: self.sentences.sentence(code),
                    action: action.or_else(|| self.sentences.action(code)),
                    reference: None,
                    held_by_run: None,
                    can_start: None,
                    oldest: None,
                    moved_to: None,
                    sha256: None,
                    conflicts: None,
                    items: None,
                },
            },
        };
        (status, serde_json::to_string(&reply).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bucket_allows_a_burst_of_twice_the_rate_then_refills() {
        let limits = RateLimits::default();
        let pairing = DesktopPairingId::new();
        let start = Instant::now();
        for i in 0..10 {
            assert!(limits.take(pairing, 5, start), "token {i}");
        }
        assert!(
            !limits.take(pairing, 5, start),
            "the burst is twice the rate"
        );
        assert!(limits.take(pairing, 5, start + Duration::from_millis(250)));
        assert!(!limits.take(pairing, 5, start + Duration::from_millis(250)));
        let other = DesktopPairingId::new();
        assert!(limits.take(other, 5, start), "buckets are per pairing");
    }

    #[test]
    fn replays_expire_after_ten_minutes_and_are_bounded() {
        let replays = Replays::default();
        let pairing = DesktopPairingId::new();
        let start = Instant::now();
        let first = replays.cell(pairing, "r1", start);
        assert!(Arc::ptr_eq(&first, &replays.cell(pairing, "r1", start)));
        let later = start + REPLAY_FOR + Duration::from_secs(1);
        replays.cell(pairing, "r2", later);
        assert!(
            !Arc::ptr_eq(&first, &replays.cell(pairing, "r1", later)),
            "an entry older than 10 minutes is gone"
        );
        for i in 0..REPLAYS_PER_PAIRING + 5 {
            replays.cell(pairing, &format!("n{i}"), later);
        }
        let held = lock(&replays.pairings)[&pairing].by_id.len();
        assert_eq!(held, REPLAYS_PER_PAIRING);
    }

    #[test]
    fn a_request_id_is_read_from_an_envelope_only() {
        assert_eq!(
            request_id_of(br#"{"request_id":"abc","x":1}"#).as_deref(),
            Some("abc")
        );
        assert_eq!(request_id_of(b"not json"), None);
    }
}
