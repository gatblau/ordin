//! Shared test helpers: a real Journal and Approval Service on a temporary SQLite file, or on an
//! empty `postgres:18.6` database for a suite's `_pg` binary (RAPI-PG-5), with every migration the
//! Remote API needs, a hand-written `ServerSecrets`, a `ServiceApi` generated with
//! `for_each_command!` that records each call's origin, an organisation profile signed with a test key
//! and served over HTTPS on loopback, the Remote API serving on loopback with the committed
//! certificate fixture, and a real desktop `ServerConnector` as the client.
#![allow(dead_code)]

pub mod pg;

use std::collections::HashMap;
use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine as _;
use ed25519_dalek::{Signer as _, SigningKey};
use ordin_approval::{ApprovalConfig, ApprovalService};
use ordin_identity::{CredError, DesktopKeyStore, ServerSecrets};
pub use ordin_journal::Datastore;
use ordin_journal::{
    ApplyMode, DatastoreConfig, Journal, JournalOptions, MigrationRegistry, ModuleMigrations,
    SystemClock, MIGRATIONS,
};
use ordin_organisation_profile::{
    InstallerSettings, OrganisationProfileService, ProfileMode, ProfileOptions, ProfilePool,
};
use ordin_remote_api::{ListenSettings, RemoteApi, RemoteApiConfig, RemoteApiError, Serving};
use ordin_server_connector::{ConnectorConfig, ServerConnector, DEFAULT_READ_CACHE_BYTES};
use ordin_service_api::*;
use ordin_types::encoding::b64url_encode;
use ordin_types::{BackendId, RepairAction};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, SqlitePool};
use tokio_util::sync::CancellationToken;

/// The engine a suite runs on: a suite's `_pg` binary (`tests/<suite>_pg.rs`, which includes
/// `tests/<suite>.rs`) runs every test body on PostgreSQL, the suite's own binary on SQLite. The Team
/// Server's suites, the server program's team suite and the team carrier's suite include this file too
/// and run on PostgreSQL only (DM-RG-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    Sqlite,
    Postgres,
}

pub fn engine() -> Engine {
    if env!("CARGO_CRATE_NAME").ends_with("_pg")
        || ["ordin-team-server", "ordin-server", "ordin-team-knowledge"]
            .contains(&env!("CARGO_PKG_NAME"))
    {
        Engine::Postgres
    } else {
        Engine::Sqlite
    }
}

pub const COMPUTER: &str = "Asha's laptop";
pub const SERVER_NAME: &str = "Northwind server";

// ---------------------------------------------------------------- temporary folder

pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new() -> TempDir {
        let dir = std::env::temp_dir().join(format!("ordin-remote-api-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&dir).expect("temporary folder");
        TempDir(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// ---------------------------------------------------------------- certificate fixtures

/// Read from this crate's folder, also when another crate's tests include this file.
fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!(
        "{}/../../crates/ordin-remote-api/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap_or_else(|_| panic!("fixture {name} is missing"))
}

fn pem(label: &str, der: &[u8]) -> String {
    let text = base64::engine::general_purpose::STANDARD.encode(der);
    let mut out = format!("-----BEGIN {label}-----\n");
    for line in text.as_bytes().chunks(64) {
        out.push_str(std::str::from_utf8(line).expect("base64 is ASCII"));
        out.push('\n');
    }
    out.push_str(&format!("-----END {label}-----\n"));
    out
}

/// The committed leaf certificate as PEM.
pub fn chain_pem() -> String {
    pem("CERTIFICATE", &fixture("leaf_a.der"))
}

/// Its PKCS #8 key as PEM.
pub fn key_pem() -> String {
    pem("PRIVATE KEY", &fixture("leaf_a.key.der"))
}

/// Lower-case hex SHA-256 of the leaf certificate.
pub fn fingerprint() -> String {
    Sha256::digest(fixture("leaf_a.der"))
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn settings(address: IpAddr, port: u16) -> ListenSettings {
    ListenSettings {
        address,
        port,
        certificate_chain_pem: chain_pem(),
        key_pem: zeroize::Zeroizing::new(key_pem()),
    }
}

/// A loopback port nothing listens on at the time of the call.
///
/// Each call in a test program gives another port, below the range the operating system hands out by
/// itself (from 32768 on Linux, 49152 on Windows and macOS). A port a test has closed is therefore
/// not taken by another test or by a database container starting next to it.
pub fn free_port() -> u16 {
    const FIRST: u16 = 20_000;
    const COUNT: u16 = 12_000;
    static NEXT: AtomicU16 = AtomicU16::new(0);
    let start = (std::process::id() % u32::from(COUNT)) as u16;
    for _ in 0..COUNT {
        let step = NEXT.fetch_add(1, Ordering::Relaxed) % COUNT;
        let port = FIRST + (start + step) % COUNT;
        if std::net::TcpListener::bind((loopback(), port)).is_ok() {
            return port;
        }
    }
    panic!("no free port");
}

pub fn loopback() -> IpAddr {
    IpAddr::V4(Ipv4Addr::LOCALHOST)
}

/// Waits until `port` accepts a TCP connection (`true`) or `within` passes (`false`).
pub async fn accepts(port: u16, within: Duration) -> bool {
    let until = Instant::now() + within;
    loop {
        if tokio::net::TcpStream::connect(SocketAddr::new(loopback(), port))
            .await
            .is_ok()
        {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

// ---------------------------------------------------------------- secrets

/// An in-memory `ServerSecrets` that can be made to fail.
#[derive(Default)]
pub struct FakeSecrets {
    pub key: Mutex<Option<String>>,
    pub fail: Mutex<bool>,
}

fn unavailable() -> CredError {
    CredError::Retryable {
        code: "CRED_KEYCHAIN_UNAVAILABLE",
    }
}

#[async_trait::async_trait]
impl ServerSecrets for FakeSecrets {
    async fn remote_api_tls_key(&self) -> Result<Option<zeroize::Zeroizing<String>>, CredError> {
        if *self.fail.lock().unwrap() {
            return Err(unavailable());
        }
        Ok(self
            .key
            .lock()
            .unwrap()
            .clone()
            .map(zeroize::Zeroizing::new))
    }

    async fn put_remote_api_tls_key(
        &self,
        pem: zeroize::Zeroizing<String>,
    ) -> Result<(), CredError> {
        if *self.fail.lock().unwrap() {
            return Err(unavailable());
        }
        *self.key.lock().unwrap() = Some(pem.to_string());
        Ok(())
    }

    async fn delete_remote_api_tls_key(&self) -> Result<(), CredError> {
        if *self.fail.lock().unwrap() {
            return Err(unavailable());
        }
        *self.key.lock().unwrap() = None;
        Ok(())
    }
}

// ---------------------------------------------------------------- the ServiceApi

pub type Reply = Pin<Box<dyn Future<Output = Result<Value, ServiceError>> + Send>>;

/// One recorded call: the method and the paired desktop's computer name, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub method: &'static str,
    pub computer_name: Option<String>,
}

#[derive(Default)]
pub struct Mock {
    pub calls: Mutex<Vec<Call>>,
    /// The groups this build answers, when not all of them.
    pub only_groups: std::sync::OnceLock<&'static [&'static str]>,
    /// The code every command is refused with, when set.
    pub refuse: std::sync::OnceLock<&'static str>,
    /// What a method answers, by its name: a result or a refusal's code; `None` leaves it as it is.
    pub script: std::sync::OnceLock<Script>,
}

pub type Script = Box<dyn Fn(&str) -> Option<Result<Value, &'static str>> + Send + Sync>;

fn every_group() -> &'static [&'static str] {
    static GROUPS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    GROUPS.get_or_init(|| {
        let mut groups: Vec<&'static str> = CATALOGUE.iter().map(|m| m.module).collect();
        groups.sort_unstable();
        groups.dedup();
        groups
    })
}

/// The result shape of the commands the tests send.
fn default_result(method: &str) -> Value {
    match method {
        "approval_list_pending" | "memory_things" => json!({ "items": [], "next_cursor": null }),
        _ => json!({}),
    }
}

macro_rules! mock_methods {
    ($( ($module:ident, $verb:ident, $method:ident, $input:ty, $result:ty, $scope:ident, $effect:ident); )*) => {
        #[async_trait::async_trait]
        impl ServiceApi for Mock {
            $(
                async fn $method(&self, ctx: &CallContext, _input: $input) -> Result<$result, ServiceError> {
                    let computer_name = match &ctx.origin {
                        CallOrigin::PairedDesktop { computer_name, .. } => Some(computer_name.clone()),
                        CallOrigin::LocalScreens => None,
                    };
                    self.calls.lock().unwrap().push(Call { method: stringify!($method), computer_name });
                    let scripted = self.script.get().and_then(|script| script(stringify!($method)));
                    let result = match (self.refuse.get(), scripted) {
                        (Some(code), _) => Err(*code),
                        (None, Some(scripted)) => scripted,
                        (None, None) => Ok(default_result(stringify!($method))),
                    };
                    let result = result.map_err(|code| {
                        serde_json::from_value::<ServiceError>(json!({ "code": code, "message": "The module's sentence." }))
                            .expect("an error object")
                    })?;
                    Ok(serde_json::from_value(result)
                        .expect("result has the command's shape"))
                }
            )*

            fn groups(&self) -> &'static [&'static str] {
                self.only_groups.get().copied().unwrap_or_else(every_group)
            }
        }
    };
}

ordin_service_api::for_each_command!(mock_methods);

/// Sentences that name the code.
pub struct Sentences;

impl ErrorSentences for Sentences {
    fn sentence(&self, code: &str) -> String {
        format!("Sentence for {code}.")
    }

    fn action(&self, _code: &str) -> Option<RepairAction> {
        None
    }
}

// ---------------------------------------------------------------- the organisation profile

/// The `server` section of a signed profile, or `None` for the built-in defaults.
pub type ProfileServer = Option<Value>;

/// The profile's HTTPS address on loopback, with the committed certificate fixture.
struct Site {
    handle: axum_server::Handle<SocketAddr>,
    port: u16,
}

impl Drop for Site {
    fn drop(&mut self) {
        self.handle.shutdown();
    }
}

async fn serve_profile(document: Vec<u8>, jws: String) -> Site {
    use axum::routing::get;
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .expect("versions")
        .with_no_client_auth()
        .with_single_cert(
            vec![rustls::pki_types::CertificateDer::from(fixture(
                "leaf_a.der",
            ))],
            rustls::pki_types::PrivateKeyDer::Pkcs8(rustls::pki_types::PrivatePkcs8KeyDer::from(
                fixture("leaf_a.key.der"),
            )),
        )
        .expect("certificate");
    let app = axum::Router::new()
        .route(
            "/profile.json",
            get(move || async move { document.clone() }),
        )
        .route("/profile.json.jws", get(move || async move { jws.clone() }));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    listener.set_nonblocking(true).expect("non-blocking");
    let port = listener.local_addr().expect("addr").port();
    let handle = axum_server::Handle::new();
    let server = axum_server::from_tcp_rustls(
        listener,
        axum_server::tls_rustls::RustlsConfig::from_config(Arc::new(config)),
    )
    .expect("server")
    .handle(handle.clone());
    tokio::spawn(async move {
        let _ = server.serve(app.into_make_service()).await;
    });
    Site { handle, port }
}

fn kid_of(raw: &[u8; 32]) -> String {
    let digest = Sha256::digest(raw);
    digest
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>()[..16]
        .to_owned()
}

/// Serves a profile with `server` signed by a test key, writes `installer.json` naming it, and waits
/// for the first fetch.
async fn signed_profile(
    root: &Path,
    pool: ProfilePool,
    server: Value,
) -> (OrganisationProfileService, Site) {
    let key = SigningKey::from_bytes(&[1u8; 32]);
    let document = serde_json::to_vec(
        &json!({ "format_version": 1, "profile_version": "1.0.0", "server": server }),
    )
    .unwrap();
    let header = b64url_encode(
        format!(
            r#"{{"alg":"EdDSA","kid":"{}"}}"#,
            kid_of(key.verifying_key().as_bytes())
        )
        .as_bytes(),
    );
    let input = format!("{header}.{}", b64url_encode(&document));
    let jws = format!(
        "{header}..{}",
        b64url_encode(&key.sign(input.as_bytes()).to_bytes())
    );
    let site = serve_profile(document, jws).await;
    let installer = InstallerSettings {
        profile_url: Some(format!("https://127.0.0.1:{}/profile.json", site.port)),
        profile_signing_keys: vec![b64url_encode(key.verifying_key().as_bytes())],
        update_feed_url: None,
    };
    std::fs::write(
        root.join("installer.json"),
        serde_json::to_vec(&installer).unwrap(),
    )
    .unwrap();
    let service = OrganisationProfileService::start(
        ProfileMode::Read {
            pool,
            data_root: root.to_path_buf(),
            // The profile's address presents the self-signed fixture.
            http: client(),
            build_defaults: InstallerSettings::default(),
        },
        ProfileOptions {
            refresh_interval: Duration::from_secs(3600),
            clock: Arc::new(ordin_organisation_profile_clock::Wall),
        },
    )
    .await
    .expect("profile service");
    for _ in 0..1000 {
        if service.status().active_version.is_some() {
            return (service, site);
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!(
        "the signed profile was not activated: {:?}",
        service.status()
    );
}

/// The wall clock for the profile service.
pub mod ordin_organisation_profile_clock {
    pub struct Wall;
    impl ordin_organisation_profile::Clock for Wall {
        fn now(&self) -> ordin_types::time::Timestamp {
            ordin_types::time::Timestamp::now()
        }
    }
}

// ---------------------------------------------------------------- the server

pub fn config(max_paired_desktops: u32) -> RemoteApiConfig {
    RemoteApiConfig {
        server_name: SERVER_NAME.to_owned(),
        commands_per_second: 50,
        max_paired_desktops,
    }
}

/// A Remote API over a real Journal, not yet serving.
pub struct Server {
    pub api: RemoteApi,
    pub journal: Journal,
    /// The datastore the Remote API runs on (`engine()`).
    pub store: Datastore,
    /// Its connection string, on the PostgreSQL run (the Team Server opens the same database).
    pub database_url: Option<String>,
    pub secrets: Arc<FakeSecrets>,
    pub mock: Arc<Mock>,
    pub approvals: Arc<ApprovalService>,
    pub port: u16,
    pub cancel: CancellationToken,
    pub serving: Option<tokio::task::JoinHandle<Result<Serving, RemoteApiError>>>,
    _site: Option<Site>,
    _dir: TempDir,
}

impl Server {
    /// Built with the profile `server` section (or the defaults), and `max_paired_desktops`.
    pub async fn build(profile: ProfileServer, max_paired_desktops: u32) -> Server {
        Server::build_with(profile, max_paired_desktops, 50).await
    }

    /// As `build`, with `commands_per_second` for the token bucket.
    pub async fn build_with(
        profile: ProfileServer,
        max_paired_desktops: u32,
        commands_per_second: u32,
    ) -> Server {
        Server::build_full(
            profile,
            max_paired_desktops,
            commands_per_second,
            Vec::new(),
        )
        .await
    }

    /// As `build_with`, with more modules registered after the Remote API in the one registry (the
    /// Team Server's suites add `TeamServer::migrations()`, RAPI-PG-2).
    pub async fn build_full(
        profile: ProfileServer,
        max_paired_desktops: u32,
        commands_per_second: u32,
        more: Vec<ModuleMigrations>,
    ) -> Server {
        let dir = TempDir::new();
        let database_url = match engine() {
            Engine::Sqlite => None,
            Engine::Postgres => Some(pg::empty_database().await),
        };
        let store = match engine() {
            Engine::Sqlite => Datastore::open(DatastoreConfig::Sqlite {
                path: dir.path().join("journal.db"),
                backup_dir: dir.path().join("backups"),
            })
            .await
            .expect("open the SQLite datastore"),
            Engine::Postgres => Datastore::open(DatastoreConfig::Postgres {
                url: ordin_journal::DatabaseUrl::new(database_url.clone().expect("a database")),
                max_connections: 10,
            })
            .await
            .expect("open the PostgreSQL datastore"),
        };
        let mut registry = MigrationRegistry::new();
        registry.register(MIGRATIONS).expect("journal");
        registry
            .register(ApprovalService::migrations())
            .expect("approval");
        registry
            .register(ModuleMigrations {
                module: ordin_organisation_profile::MODULE_NAME,
                sqlite: ordin_organisation_profile::SQLITE_MIGRATIONS,
                postgres: ordin_organisation_profile::POSTGRES_MIGRATIONS,
            })
            .expect("organisation profile");
        registry
            .register(RemoteApi::migrations())
            .expect("remote api");
        for module in more {
            registry.register(module).expect("a further module");
        }
        registry
            .apply(&store, ApplyMode::ApplyPending)
            .await
            .expect("apply the migrations");
        let profile_pool = match &store {
            Datastore::Sqlite(pool) => ProfilePool::Sqlite(pool.clone()),
            Datastore::Postgres(pool) => ProfilePool::Postgres(pool.clone()),
        };
        let journal = Journal::start(
            store.clone(),
            JournalOptions {
                automatic_pruning: false,
                prune_interval: Duration::from_secs(24 * 3600),
                clock: Arc::new(SystemClock),
            },
        )
        .await
        .expect("start the journal");
        let approvals = ApprovalService::new(
            store.clone(),
            Arc::new(journal.clone()),
            ApprovalConfig {
                backend: BackendId(journal.backend_uuid()),
                local_computer_name: "server".to_owned(),
                approvers: None,
            },
        )
        .await
        .expect("approval service");
        let (profile, site) = match profile {
            None => (
                OrganisationProfileService::start(
                    ProfileMode::NotUsed,
                    ProfileOptions {
                        refresh_interval: Duration::from_secs(3600),
                        clock: Arc::new(ordin_organisation_profile_clock::Wall),
                    },
                )
                .await
                .expect("profile defaults"),
                None,
            ),
            Some(server) => {
                let (service, site) = signed_profile(dir.path(), profile_pool, server).await;
                (service, Some(site))
            }
        };
        let secrets = Arc::new(FakeSecrets::default());
        let mock = Arc::new(Mock::default());
        let mut cfg = config(max_paired_desktops);
        cfg.commands_per_second = commands_per_second;
        let api = RemoteApi::new(
            cfg,
            mock.clone(),
            Arc::new(Sentences),
            approvals.clone(),
            journal.clone(),
            secrets.clone(),
            Arc::new(profile),
        );
        Server {
            api,
            journal,
            store,
            database_url,
            secrets,
            mock,
            approvals,
            port: free_port(),
            cancel: CancellationToken::new(),
            serving: None,
            _site: site,
            _dir: dir,
        }
    }

    /// Default profile, listening on loopback, serving.
    pub async fn start() -> Server {
        Server::start_with(None, 10).await
    }

    pub async fn start_with(profile: ProfileServer, max_paired_desktops: u32) -> Server {
        Server::start_built(Server::build(profile, max_paired_desktops).await).await
    }

    /// Default profile, serving, with `commands_per_second` for the token bucket.
    pub async fn start_rate(commands_per_second: u32) -> Server {
        Server::start_built(Server::build_with(None, 10, commands_per_second).await).await
    }

    /// Listening on loopback, serving.
    pub async fn start_built(mut server: Server) -> Server {
        server
            .api
            .configure_listening(Some(settings(loopback(), server.port)))
            .await
            .expect("configure listening");
        server.serve();
        assert!(
            accepts(server.port, Duration::from_secs(5)).await,
            "the Remote API did not start listening"
        );
        server
    }

    pub fn serve(&mut self) {
        let api = self.api.clone();
        let cancel = self.cancel.clone();
        self.serving = Some(tokio::spawn(async move { api.serve(cancel).await }));
    }

    pub fn url(&self, path: &str) -> String {
        format!("https://127.0.0.1:{}{path}", self.port)
    }

    pub fn backend(&self) -> BackendId {
        BackendId(self.journal.backend_uuid())
    }

    /// The journal entries of `kind` (their `data`), oldest first.
    pub async fn entries(&self, kind: &str) -> Vec<Value> {
        let rows: Vec<(String,)> = match &self.store {
            Datastore::Sqlite(pool) => sqlx::query_as(
                "SELECT data FROM journal_entries WHERE kind = ?1 ORDER BY recorded_at",
            )
            .bind(kind)
            .fetch_all(pool)
            .await
            .expect("journal entries"),
            Datastore::Postgres(pool) => sqlx::query_as(
                "SELECT data::text FROM journal_entries WHERE kind = $1 ORDER BY recorded_at",
            )
            .bind(kind)
            .fetch_all(pool)
            .await
            .expect("journal entries"),
        };
        rows.into_iter()
            .map(|(d,)| serde_json::from_str(&d).expect("data is JSON"))
            .collect()
    }

    /// The SQLite pool, on the SQLite run.
    pub fn sqlite(&self) -> Option<&SqlitePool> {
        match &self.store {
            Datastore::Sqlite(pool) => Some(pool),
            Datastore::Postgres(_) => None,
        }
    }

    /// The PostgreSQL pool, on the PostgreSQL run.
    pub fn postgres(&self) -> Option<&PgPool> {
        match &self.store {
            Datastore::Sqlite(_) => None,
            Datastore::Postgres(pool) => Some(pool),
        }
    }

    /// Runs one statement with no parameters: `sqlite` on the SQLite run, `postgres` on the other.
    pub async fn exec(&self, sqlite: &'static str, postgres: &'static str) {
        match &self.store {
            Datastore::Sqlite(pool) => {
                sqlx::query(sqlite).execute(pool).await.expect("statement");
            }
            Datastore::Postgres(pool) => {
                sqlx::query(postgres)
                    .execute(pool)
                    .await
                    .expect("statement");
            }
        }
    }

    /// One row of a query with no parameters, read as `T` on either engine.
    pub async fn one_row<T>(&self, sqlite: &'static str, postgres: &'static str) -> T
    where
        T: Send + Unpin,
        for<'r> T:
            sqlx::FromRow<'r, sqlx::sqlite::SqliteRow> + sqlx::FromRow<'r, sqlx::postgres::PgRow>,
    {
        match &self.store {
            Datastore::Sqlite(pool) => sqlx::query_as(sqlite).fetch_one(pool).await.expect("row"),
            Datastore::Postgres(pool) => {
                sqlx::query_as(postgres).fetch_one(pool).await.expect("row")
            }
        }
    }

    /// Writes the `remote_api_listening` row directly, with the fixture certificate.
    pub async fn listening_row(&self, address: &str, port: u16, changed_at: &str) {
        match &self.store {
            Datastore::Sqlite(pool) => {
                sqlx::query("INSERT INTO remote_api_listening VALUES (1, ?1, ?2, ?3, ?4, ?5)")
                    .bind(address)
                    .bind(i64::from(port))
                    .bind(chain_pem())
                    .bind(fingerprint())
                    .bind(changed_at)
                    .execute(pool)
                    .await
                    .expect("listening row");
            }
            Datastore::Postgres(pool) => {
                sqlx::query(
                    "INSERT INTO remote_api.remote_api_listening VALUES (1, $1, $2, $3, $4, $5::timestamptz)",
                )
                .bind(address)
                .bind(i32::from(port))
                .bind(chain_pem())
                .bind(fingerprint())
                .bind(changed_at)
                .execute(pool)
                .await
                .expect("listening row");
            }
        }
    }

    /// Starts a pairing and returns its code without the hyphen.
    pub async fn code(&self) -> String {
        self.api
            .start_pairing()
            .await
            .expect("start pairing")
            .code
            .replace('-', "")
    }

    /// Pairs over HTTPS with `code`; returns the status and the body.
    pub async fn pair_raw(&self, code: &str, computer_name: &str) -> (u16, Value) {
        let body = json!({
            "api_version": { "major": 1, "minor": 0 },
            "code": code,
            "computer_name": computer_name,
        });
        post(&self.url("/v1/pairing"), None, body.to_string()).await
    }

    /// Pairs a desktop and returns its key text.
    pub async fn paired_key(&self) -> String {
        let code = self.code().await;
        let (status, body) = self.pair_raw(&code, COMPUTER).await;
        assert_eq!(status, 200, "{body}");
        body["result"]["desktop_key"]
            .as_str()
            .expect("a key")
            .to_owned()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

// ---------------------------------------------------------------- an HTTPS client

/// HTTPS to the loopback server; the certificate is the committed self-signed fixture.
pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .danger_accept_invalid_certs(true)
        .build()
        .expect("client")
}

pub async fn post(url: &str, key: Option<&str>, body: String) -> (u16, Value) {
    let mut request = client()
        .post(url)
        .header("content-type", "application/json")
        .body(body);
    if let Some(key) = key {
        request = request.header("authorization", format!("Bearer {key}"));
    }
    let response = request.send().await.expect("send");
    let status = response.status().as_u16();
    let bytes = response.bytes().await.expect("body");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// A command envelope for `command` addressed to `backend`.
pub fn envelope(command: &str, backend: BackendId, input: Value) -> String {
    json!({
        "api_version": { "major": 1, "minor": 0 },
        "request_id": uuid::Uuid::now_v7().to_string(),
        "command": command,
        "backend": backend,
        "input": input,
    })
    .to_string()
}

// ---------------------------------------------------------------- the desktop

/// An in-memory `DesktopKeyStore`.
#[derive(Default)]
pub struct FakeKeys {
    pub items: Mutex<HashMap<String, [u8; 32]>>,
}

#[async_trait::async_trait]
impl DesktopKeyStore for FakeKeys {
    async fn put_desktop_key(&self, keychain_ref: &str, key: &[u8; 32]) -> Result<(), CredError> {
        self.items
            .lock()
            .unwrap()
            .insert(keychain_ref.to_owned(), *key);
        Ok(())
    }

    async fn get_desktop_key(
        &self,
        keychain_ref: &str,
    ) -> Result<Option<zeroize::Zeroizing<[u8; 32]>>, CredError> {
        Ok(self
            .items
            .lock()
            .unwrap()
            .get(keychain_ref)
            .map(|k| zeroize::Zeroizing::new(*k)))
    }

    async fn delete_desktop_key(&self, keychain_ref: &str) -> Result<(), CredError> {
        self.items.lock().unwrap().remove(keychain_ref);
        Ok(())
    }

    async fn client_certificate(
        &self,
        _name: &str,
    ) -> Result<Option<Arc<rustls::sign::CertifiedKey>>, CredError> {
        Ok(None)
    }
}

/// The real desktop connector over its own Journal.
pub struct Desktop {
    pub connector: Arc<ServerConnector>,
    journal: Journal,
    keys: Arc<FakeKeys>,
    _dir: TempDir,
}

impl Desktop {
    pub async fn new() -> Desktop {
        let dir = TempDir::new();
        let store = Datastore::open(DatastoreConfig::Sqlite {
            path: dir.path().join("desktop.db"),
            backup_dir: dir.path().join("backups"),
        })
        .await
        .expect("open the desktop datastore");
        let mut registry = MigrationRegistry::new();
        registry.register(MIGRATIONS).expect("journal");
        registry
            .register(ServerConnector::migrations())
            .expect("server connector");
        registry
            .apply(&store, ApplyMode::ApplyPending)
            .await
            .expect("apply the migrations");
        let journal = Journal::start(
            store,
            JournalOptions {
                automatic_pruning: false,
                prune_interval: Duration::from_secs(24 * 3600),
                clock: Arc::new(SystemClock),
            },
        )
        .await
        .expect("start the desktop journal");
        let keys = Arc::new(FakeKeys::default());
        Desktop {
            connector: Arc::new(Desktop::connector(&journal, &keys)),
            journal,
            keys,
            _dir: dir,
        }
    }

    fn connector(journal: &Journal, keys: &Arc<FakeKeys>) -> ServerConnector {
        ServerConnector::new(
            ConnectorConfig {
                computer_name: COMPUTER.to_owned(),
                client_certificate: None,
                read_cache_bytes: DEFAULT_READ_CACHE_BYTES,
            },
            journal.clone(),
            keys.clone(),
        )
        .expect("connector")
    }

    /// The desktop program started again: a new connector over the same store and keys.
    pub fn restart(&mut self) {
        self.connector = Arc::new(Desktop::connector(&self.journal, &self.keys));
    }
}
