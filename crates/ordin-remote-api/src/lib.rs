//! The Remote API (RemoteApi.md): the personal-profile ordin server's way in for the person's paired
//! ordin desktops. It listens on one private address over TLS 1.3 with the server owner's
//! certificate, pairs desktops through the setup command's one-time code, keeps each desktop key only
//! as a hash, checks the key on every bearer route in constant time, refuses an address for 10
//! minutes after 10 failed key checks in a minute, and ends a pairing at once when asked.
#![forbid(unsafe_code)]

mod commands;
mod error;
mod events;
mod http;
mod keys;
mod listen;
mod pairing;
mod prune;
mod serve;
mod store;
#[cfg(feature = "team-profile")]
mod teams;
mod tls;

use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError};

use ordin_approval::ApprovalService;
use ordin_identity::ServerSecrets;
use ordin_journal::{Journal, ModuleMigrations, NewJournalEntry};
use ordin_organisation_profile::OrganisationProfileService;
use ordin_service_api::{ErrorSentences, ServiceApi};
use ordin_types::domain::server::PairingState;
use ordin_types::num::Sha256Hex;
use ordin_types::time::Timestamp;
use ordin_types::{BackendId, DesktopPairingId};
use tokio::sync::{mpsc, oneshot};

pub use error::{RemoteApiError, ALL_CODES};
#[cfg(feature = "team-profile")]
pub use teams::{KnowledgeEvents, TeamDirectory, TeamKnowledge, TEAM_MAX_PAIRED_DESKTOPS};

/// The module name under which the program registers this crate's migrations, and the `component`
/// of its journal entries.
pub const MODULE: &str = "remote_api";

/// What the program passes in at construction.
#[derive(Debug, Clone)]
pub struct RemoteApiConfig {
    /// The server's display name sent to desktops ("Northwind server").
    pub server_name: String,
    /// Commands a pairing may send per second (token bucket); default 50, burst 100.
    pub commands_per_second: u32,
    /// Most desktops paired at once; default 10.
    pub max_paired_desktops: u32,
}

/// How `serve` ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Serving {
    /// The organisation profile forbids listening.
    Off,
    /// `cancel` fired.
    Stopped,
}

/// The listening settings the setup command hands over.
pub struct ListenSettings {
    /// Loopback or private (RFC 1918, RFC 4193) address.
    pub address: IpAddr,
    /// 1025–65535.
    pub port: u16,
    /// PEM of the server certificate followed by its chain, read once by the setup command.
    pub certificate_chain_pem: String,
    /// PEM of the private key, read once by the setup command; stored only in the secret store.
    pub key_pem: zeroize::Zeroizing<String>,
}

/// The stored listening settings, without the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListenSummary {
    pub address: IpAddr,
    pub port: u16,
    /// SHA-256 of the leaf certificate's DER, lower-case hex (the pairing line's fingerprint).
    pub fingerprint: Sha256Hex,
    pub changed_at: Timestamp,
}

/// A started pairing, for the setup command to print.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairingOffer {
    pub desktop_pairing_id: DesktopPairingId,
    /// Display form `ABCD-EFGH`.
    pub code: String,
    pub expires_at: Timestamp,
    /// Present when an address is configured: `ordin-pair:1:<host>:<port>:<fingerprint>:<code>`.
    pub pairing_line: Option<String>,
}

/// One pairing, without its key hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairingSummary {
    pub desktop_pairing_id: DesktopPairingId,
    pub computer_name: String,
    pub state: PairingState,
    pub paired_at: Option<Timestamp>,
    pub last_connected_at: Option<Timestamp>,
}

/// A change of listening settings sent to a running `serve`, with the place for its outcome.
pub(crate) type ListenNotice = oneshot::Sender<Result<(), RemoteApiError>>;

pub(crate) struct Inner {
    pub(crate) cfg: RemoteApiConfig,
    pub(crate) api: Arc<dyn ServiceApi>,
    pub(crate) sentences: Arc<dyn ErrorSentences>,
    /// Used by `approval.decide` (Internal Logic 8.2).
    pub(crate) approvals: Arc<ApprovalService>,
    pub(crate) journal: Journal,
    pub(crate) secrets: Arc<dyn ServerSecrets>,
    pub(crate) profile: Arc<OrganisationProfileService>,
    pub(crate) backend: BackendId,
    /// The engine's store, picked from the Journal's datastore (RAPI-PG-1).
    pub(crate) store: Arc<dyn store::RemoteApiStore>,
    pub(crate) keys: keys::Keys,
    /// The per-pairing token buckets (Internal Logic 8.1).
    pub(crate) rate: commands::RateLimits,
    /// The request-id replay cache (Internal Logic 8.4).
    pub(crate) replays: commands::Replays,
    /// The open event streams (Internal Logic 9).
    pub(crate) streams: Arc<events::Streams>,
    /// Set while `serve` runs in this process (Internal Logic 13.5).
    pub(crate) listen_notices: Mutex<Option<mpsc::Sender<ListenNotice>>>,
    /// The Team Server and its memberships (RAPI-TS-1 to RAPI-TS-3).
    #[cfg(feature = "team-profile")]
    pub(crate) teams: teams::Teams,
}

/// The Remote API. Cheap to clone.
#[derive(Clone)]
pub struct RemoteApi {
    pub(crate) inner: Arc<Inner>,
}

impl RemoteApi {
    /// This crate's migrations; the program registers them.
    pub fn migrations() -> ModuleMigrations {
        ModuleMigrations {
            module: MODULE,
            sqlite: &[
                (1, "desktop pairings", include_str!("sql/sqlite_v1.sql")),
                (2, "listening settings", include_str!("sql/sqlite_v2.sql")),
            ],
            // spec: ordin-desktop/components/RemoteApi#RAPI-PG-2
            // spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-PG-1
            postgres: &[(
                1,
                "desktop pairings and listening settings",
                store::POSTGRES_V1,
            )],
        }
    }

    pub fn new(
        cfg: RemoteApiConfig,
        api: Arc<dyn ServiceApi>,
        sentences: Arc<dyn ErrorSentences>,
        approvals: Arc<ApprovalService>,
        journal: Journal,
        secrets: Arc<dyn ServerSecrets>,
        profile: Arc<OrganisationProfileService>,
    ) -> RemoteApi {
        let backend = BackendId(journal.backend_uuid());
        let store = store::open(journal.datastore());
        RemoteApi {
            inner: Arc::new(Inner {
                cfg,
                api,
                sentences,
                approvals,
                journal,
                secrets,
                profile,
                backend,
                store,
                keys: keys::Keys::new(),
                rate: commands::RateLimits::default(),
                replays: commands::Replays::default(),
                streams: Arc::new(events::Streams::default()),
                listen_notices: Mutex::new(None),
                #[cfg(feature = "team-profile")]
                teams: teams::Teams::default(),
            }),
        }
    }
}

impl Inner {
    /// Appends a security record; a failure is logged and never changes the outcome of the call.
    pub(crate) async fn record(&self, kind: &str, summary: &str, data: serde_json::Value) {
        let entry = NewJournalEntry {
            kind: kind.to_owned(),
            component: MODULE.to_owned(),
            run_id: None,
            crew_run_id: None,
            workspace_id: None,
            summary: summary.to_owned(),
            data,
        };
        if let Err(error) = self.journal.append_entry(entry).await {
            tracing::warn!(target: "ordin::remote_api", kind, code = ordin_types::CodedError::code(&error), "rapi.record_failed");
        }
    }
}

/// A poisoned lock still holds consistent data here (every critical section is a plain update).
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
