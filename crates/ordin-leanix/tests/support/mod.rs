//! The integration tests' environment: a real Identity Service over a real SQLite file and an
//! encrypted secret file, a wiremock LeanIX, `FakeSignInWindow` and a fixed clock.
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::atomic::AtomicI64;
use std::sync::{Arc, Mutex};

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine as _;
use ordin_identity::{
    IdentityConfig, IdentityService, KeySource, Program, SecretBackendConfig, SQLITE_MIGRATIONS,
};
use ordin_leanix::{FakeSignInWindow, LeanixAdapter, LeanixAdapterDeps};
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::SqlitePool;
use wiremock::matchers::{body_string_contains, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

pub const ADDRESS: &str = "https://xx-1.leanix.net/AcmeWs/dashboard";
pub const HOST: &str = "xx-1.leanix.net";
pub const WS: &str = "AcmeWs";
pub const PAGE: &str = "https://xx-1.leanix.net/AcmeWs/";
pub const GRAPHQL: &str = "/services/pathfinder/v1/graphql";
pub const RENEWAL: &str = "/services/mtm/v1/oauth2/token";
/// 10:00:00 of the tests' clock.
pub const T: i64 = 1_900_000_000;
pub const FS_ID: &str = "00000000-0000-4000-8000-000000000016";

/// A JWT-shaped pass whose middle segment holds `exp`; `marker` sits in the signature segment.
pub fn jwt(marker: &str, exp: i64) -> String {
    let claims = URL_SAFE_NO_PAD.encode(format!(r#"{{"exp":{exp},"lxTokenType":"test"}}"#));
    format!("eyJhbGciOiJub25lIn0.{claims}.sig-{marker}")
}

pub fn fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    std::fs::read_to_string(path).expect("fixture")
}

pub fn json_reply(body: String) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body, "application/json")
}

pub struct Env {
    pub dir: PathBuf,
    pub pool: SqlitePool,
    pub identity: Arc<IdentityService>,
    pub window: Arc<FakeSignInWindow>,
    pub mock: MockServer,
    pub clock: Arc<AtomicI64>,
    pub adapter: Arc<LeanixAdapter>,
}

impl Env {
    pub async fn new() -> Env {
        let dir = std::env::temp_dir().join(format!("ordin-leanix-{}", uuid_like()));
        std::fs::create_dir_all(&dir).unwrap();
        let key_file = dir.join("secrets.key");
        std::fs::write(&key_file, STANDARD.encode([7u8; 32])).unwrap();
        let options = SqliteConnectOptions::new()
            .filename(dir.join("journal.db"))
            .create_if_missing(true);
        let pool = SqlitePool::connect_with(options).await.unwrap();
        for (_, _, sql) in SQLITE_MIGRATIONS {
            sqlx::raw_sql(*sql).execute(&pool).await.unwrap();
        }
        let config = IdentityConfig {
            program: Program::Desktop,
            data_root: dir.clone(),
            keychain_service: "io.gatblau.ordin.leanix-test".to_owned(),
            secret_backend: SecretBackendConfig::EncryptedFile {
                key_source: KeySource::KeyFile(key_file),
            },
            github_app_client_id: None,
            microsoft_client_id: None,
            http: reqwest::Client::new(),
            browser: None,
        };
        let identity = Arc::new(
            IdentityService::new(config, Some(pool.clone().into()))
                .await
                .unwrap(),
        );
        let mock = MockServer::start().await;
        let clock = Arc::new(AtomicI64::new(T));
        let window = Arc::new(FakeSignInWindow::default());
        let adapter = Arc::new(build(&identity, &window, &mock, &clock));
        Env {
            dir,
            pool,
            identity,
            window,
            mock,
            clock,
            adapter,
        }
    }

    /// A second adapter over the same Identity and stub, as after a restart of Ordin.
    pub fn restarted(&self, window: &Arc<FakeSignInWindow>) -> LeanixAdapter {
        build(&self.identity, window, &self.mock, &self.clock)
    }

    pub fn at(&self, t: i64) {
        self.clock.store(t, std::sync::atomic::Ordering::SeqCst);
    }

    pub async fn tenant_check(&self) {
        Mock::given(method("POST"))
            .and(path(GRAPHQL))
            .and(body_string_contains("WorkspaceCheck"))
            .respond_with(json_reply(fixture("graphql-tenant-check.json")))
            .mount(&self.mock)
            .await;
    }

    pub async fn fact_sheet_reply(&self) {
        Mock::given(method("POST"))
            .and(path(GRAPHQL))
            .and(body_string_contains("query FactSheet("))
            .respond_with(json_reply(fixture("graphql-fact-sheet-with-parent.json")))
            .mount(&self.mock)
            .await;
    }

    /// Connected through the window with a pass of `life_s` and renewal pass `renewal`.
    pub async fn connected(&self, pass: &str, life_s: i64, renewal: &str) -> String {
        let pass = jwt(pass, T + life_s);
        let renewal = jwt(renewal, T + 14 * 86_400);
        self.window.set_sign_in(Ok((pass.clone(), renewal)));
        self.tenant_check().await;
        self.adapter.connect(ADDRESS).await.expect("connected");
        pass
    }

    /// The renewal address answers 200 with these two passes (lives from T).
    pub async fn renewal_answers(
        &self,
        pass: &str,
        life_s: i64,
        renewal: &str,
    ) -> (String, String) {
        let pass = jwt(pass, T + life_s);
        let renewal = jwt(renewal, T + 86_400);
        Mock::given(method("POST"))
            .and(path(RENEWAL))
            .respond_with(json_reply(
                serde_json::json!({
                    "access_token": pass, "refresh_token": renewal, "token_type": "bearer",
                    "expires_in": life_s, "scope": "", "expired": false
                })
                .to_string(),
            ))
            .mount(&self.mock)
            .await;
        (pass, renewal)
    }

    pub async fn requests_to(&self, p: &str) -> Vec<wiremock::Request> {
        self.mock
            .received_requests()
            .await
            .unwrap_or_default()
            .into_iter()
            .filter(|r| r.url.path() == p)
            .collect()
    }

    pub async fn fact_sheet_requests(&self) -> Vec<wiremock::Request> {
        self.requests_to(GRAPHQL)
            .await
            .into_iter()
            .filter(|r| String::from_utf8_lossy(&r.body).contains("query FactSheet("))
            .collect()
    }
}

fn build(
    identity: &Arc<IdentityService>,
    window: &Arc<FakeSignInWindow>,
    mock: &MockServer,
    clock: &Arc<AtomicI64>,
) -> LeanixAdapter {
    LeanixAdapter::new(LeanixAdapterDeps {
        identity: Arc::clone(identity),
        window: Arc::clone(window) as Arc<dyn ordin_leanix::SignInWindow>,
        http: reqwest::Client::new(),
    })
    .with_base_for_tests(url::Url::parse(&mock.uri()).unwrap())
    .with_clock_for_tests(Arc::clone(clock))
    .with_backoff_unit_for_tests(10)
}

fn uuid_like() -> String {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    format!(
        "{}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )
}

/// Captures this crate's tracing output while the guard lives.
#[derive(Clone, Default)]
pub struct Captured(pub Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Captured {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }
    pub fn install(&self) -> tracing::subscriber::DefaultGuard {
        let writer = self.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_env_filter(tracing_subscriber::EnvFilter::new("ordin_leanix=trace"))
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        let guard = tracing::subscriber::set_default(subscriber);
        // Parallel tests share callsites; a callsite first hit on a thread with no subscriber caches
        // "never interested", so the interest is rebuilt once this thread's subscriber is in place.
        tracing::callsite::rebuild_interest_cache();
        guard
    }
}

pub fn bearer(r: &wiremock::Request) -> String {
    r.headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_owned()
}
