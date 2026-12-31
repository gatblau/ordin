//! The LeanIX Service on the real Journal, Approval Service and Identity Service on SQLite, with
//! LeanIX as a wiremock stub serving the committed fixtures and the window as `FakeSignInWindow`.
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::atomic::AtomicI64;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine as _;
use ordin_approval::{ApprovalConfig, ApprovalService, PressOrigin};
use ordin_identity::{IdentityConfig, IdentityService, KeySource, Program, SecretBackendConfig};
use ordin_journal::{
    ApplyMode, Datastore, DatastoreConfig, Journal, JournalOptions, MigrationRegistry,
    ModuleMigrations, SystemClock, MIGRATIONS,
};
use ordin_leanix::{FakeSignInWindow, LeanixAdapter, LeanixAdapterDeps};
use ordin_leanix_service::{LeanixService, LeanixServiceDeps};
use ordin_mcp_front::{
    CallVia, McpError, ProgramProfile, ProgressSink, ServerName, ToolCallContext, ToolCaller,
    ToolFailure, ToolKey, ToolOutput, ToolProvider, ToolRegistry,
};
use ordin_types::wire::approval::{ApprovalPress, PressDecision};
use ordin_types::{AgentInstanceId, ApprovalId, BackendId, RunId, ToolRequestId, WorkspaceId};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use wiremock::matchers::{body_string_contains, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

pub const GRAPHQL: &str = "/services/pathfinder/v1/graphql";
pub const BOOKMARKS: &str = "/services/pathfinder/v1/bookmarks";
pub const FS_ID: &str = "00000000-0000-4000-8000-000000000016";
pub const T: i64 = 1_900_000_000;

pub fn fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../ordin-leanix/tests/fixtures")
        .join(name);
    std::fs::read_to_string(path).expect("fixture")
}

pub fn json_reply(body: impl Into<String>) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body.into(), "application/json")
}

fn jwt(marker: &str, exp: i64) -> String {
    let claims = URL_SAFE_NO_PAD.encode(format!(r#"{{"exp":{exp}}}"#));
    format!("eyJhbGciOiJub25lIn0.{claims}.sig-{marker}")
}

/// Records `tools_changed`.
#[derive(Default)]
pub struct Registry {
    pub changed: Mutex<u32>,
}

impl ToolRegistry for Registry {
    fn register(&self, _: Arc<dyn ToolProvider>) -> Result<(), McpError> {
        Ok(())
    }
    fn tools_changed(&self, _: &ServerName) {
        *self.changed.lock().unwrap() += 1;
    }
    fn served_tools(&self, _: &ServerName) -> Option<Vec<String>> {
        None
    }
}

/// The agent directory: one name per known agent; an agent not in it has no name.
#[derive(Default)]
pub struct Names(Mutex<Vec<(WorkspaceId, AgentInstanceId, String)>>);

impl Names {
    pub fn add(&self, ws: WorkspaceId, agent: AgentInstanceId, name: &str) {
        self.0.lock().unwrap().push((ws, agent, name.to_owned()));
    }
}

#[async_trait::async_trait]
impl ordin_leanix_service::AgentNames for Names {
    async fn display_name(&self, ws: WorkspaceId, agent: AgentInstanceId) -> Option<String> {
        let known = self.0.lock().unwrap();
        known
            .iter()
            .find(|(w, a, _)| *w == ws && *a == agent)
            .map(|(_, _, n)| n.clone())
    }
}

pub struct Env {
    pub names: Arc<Names>,
    pub dir: PathBuf,
    pub store: Datastore,
    pub pool: SqlitePool,
    pub journal: Journal,
    pub approvals: Arc<ApprovalService>,
    pub identity: Arc<IdentityService>,
    pub window: Arc<FakeSignInWindow>,
    pub mock: MockServer,
    pub adapter: Arc<LeanixAdapter>,
    pub registry: Arc<Registry>,
    pub service: Arc<LeanixService>,
    pub tools: Arc<dyn ToolProvider>,
    pub ws: WorkspaceId,
    pub agent: AgentInstanceId,
}

impl Env {
    /// A desktop with LeanIX connected to xx-1.leanix.net/AcmeWs.
    pub async fn connected() -> Env {
        let env = Env::new().await;
        Mock::given(method("POST"))
            .and(path(GRAPHQL))
            .and(body_string_contains("WorkspaceCheck"))
            .respond_with(json_reply(fixture("graphql-tenant-check.json")))
            .mount(&env.mock)
            .await;
        env.window
            .set_sign_in(Ok((jwt("PASS", T + 3600), jwt("RENEW", T + 86_400))));
        env.service
            .connect("https://xx-1.leanix.net/AcmeWs/".to_owned())
            .await
            .expect("connected");
        env.mock.reset().await;
        env
    }

    pub async fn new() -> Env {
        let _ = tracing_subscriber::fmt()
            .with_env_filter(tracing_subscriber::EnvFilter::new(
                "ordin_leanix_service=warn",
            ))
            .with_test_writer()
            .try_init();
        let dir =
            std::env::temp_dir().join(format!("ordin-leanix-service-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Datastore::open(DatastoreConfig::Sqlite {
            path: dir.join("journal.db"),
            backup_dir: dir.join("backups"),
        })
        .await
        .expect("datastore");
        let mut registry = MigrationRegistry::new();
        registry.register(MIGRATIONS).unwrap();
        registry
            .register(ModuleMigrations {
                module: ordin_identity::MODULE_NAME,
                sqlite: ordin_identity::SQLITE_MIGRATIONS,
                postgres: &[],
            })
            .unwrap();
        registry.register(ApprovalService::migrations()).unwrap();
        registry.register(LeanixService::migrations()).unwrap();
        registry
            .apply(&store, ApplyMode::ApplyPending)
            .await
            .expect("migrations");
        let pool = store.sqlite().unwrap().clone();
        let journal = Journal::start(
            store.clone(),
            JournalOptions {
                automatic_pruning: false,
                prune_interval: Duration::from_secs(24 * 3600),
                clock: Arc::new(SystemClock),
            },
        )
        .await
        .expect("journal");
        let approvals = ApprovalService::new(
            store.clone(),
            Arc::new(journal.clone()),
            ApprovalConfig {
                backend: BackendId(journal.backend_uuid()),
                local_computer_name: "Asha's laptop".to_owned(),
                approvers: None,
            },
        )
        .await
        .expect("approvals");
        let key_file = dir.join("secrets.key");
        std::fs::write(&key_file, STANDARD.encode([7u8; 32])).unwrap();
        let identity = Arc::new(
            IdentityService::new(
                IdentityConfig {
                    program: Program::Desktop,
                    data_root: dir.clone(),
                    keychain_service: "io.gatblau.ordin.leanix-service-test".to_owned(),
                    secret_backend: SecretBackendConfig::EncryptedFile {
                        key_source: KeySource::KeyFile(key_file),
                    },
                    github_app_client_id: None,
                    microsoft_client_id: None,
                    http: reqwest::Client::new(),
                    browser: None,
                },
                Some(pool.clone().into()),
            )
            .await
            .expect("identity"),
        );
        let mock = MockServer::start().await;
        let window = Arc::new(FakeSignInWindow::default());
        let adapter = Arc::new(
            LeanixAdapter::new(LeanixAdapterDeps {
                identity: Arc::clone(&identity),
                window: Arc::clone(&window) as Arc<dyn ordin_leanix::SignInWindow>,
                http: reqwest::Client::new(),
            })
            .with_base_for_tests(url::Url::parse(&mock.uri()).unwrap())
            .with_clock_for_tests(Arc::new(AtomicI64::new(T)))
            .with_backoff_unit_for_tests(10),
        );
        let registry = Arc::new(Registry::default());
        let names = Arc::new(Names::default());
        let service = start(&adapter, &approvals, &journal, &registry, &names).await;
        let tools = service.tool_provider();
        Env {
            names,
            dir,
            store,
            pool,
            journal,
            approvals,
            identity,
            window,
            mock,
            adapter,
            registry,
            service,
            tools,
            ws: WorkspaceId::new(),
            agent: AgentInstanceId::new(),
        }
    }

    /// The service started again over the same journal and adapter, as after a restart.
    pub async fn restart(&mut self) {
        self.service.shutdown().await;
        self.service = start(
            &self.adapter,
            &self.approvals,
            &self.journal,
            &self.registry,
            &self.names,
        )
        .await;
        self.tools = self.service.tool_provider();
    }

    pub fn ctx(&self, caller: ToolCaller) -> ToolCallContext {
        ToolCallContext {
            run_id: RunId::new(),
            workspace_id: self.ws,
            agent_instance_id: self.agent,
            caller,
            scope_id: None,
            coding_task_id: None,
            call_id: ToolRequestId::new(),
            correlation_id: "test".to_owned(),
            deadline: Instant::now() + Duration::from_secs(60),
            cancel: tokio_util::sync::CancellationToken::new(),
            progress: ProgressSink::detached(),
            only_needed_parts: false,
            via: CallVia::Harness,
        }
    }

    pub fn key(tool: &str) -> ToolKey {
        ToolKey {
            server: ServerName::new("leanix").unwrap(),
            tool: tool.to_owned(),
        }
    }

    pub async fn call(
        &self,
        caller: ToolCaller,
        tool: &str,
        args: Value,
    ) -> Result<ToolOutput, ToolFailure> {
        self.tools
            .call(self.ctx(caller), &Env::key(tool), args)
            .await
    }

    /// An agent with this permission in the workspace.
    pub async fn agent_with(&self, access: ordin_leanix_service::LeanixAccess) {
        self.service
            .set_access(self.ws, self.agent, Some(access))
            .await
            .unwrap();
    }

    pub async fn press(&self, approval: ApprovalId, decision: PressDecision) {
        let record = self.approvals.get(approval).await.unwrap();
        let card_ref = match decision {
            PressDecision::Reject => record.card.buttons.reject.clone(),
            _ => record.card.buttons.approve.clone(),
        };
        self.approvals
            .decide(
                ApprovalPress { card_ref, decision },
                PressOrigin::LocalScreen,
            )
            .await
            .expect("pressed");
    }

    /// The change's state once it leaves `from` (the approval task runs on journal events).
    /// The state the change settles in after `from`. `applying` lasts only while the update is in
    /// flight, so it is passed over: a reply can land between two reads.
    pub async fn state_after(&self, change_id: &str, from: &str) -> String {
        for _ in 0..200 {
            let state: String = sqlx::query_scalar("SELECT state FROM leanix_changes WHERE id = ?")
                .bind(change_id)
                .fetch_one(&self.pool)
                .await
                .unwrap();
            if state != from && state != "applying" {
                return state;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        from.to_owned()
    }

    pub async fn graphql_bodies(&self) -> Vec<String> {
        self.mock
            .received_requests()
            .await
            .unwrap_or_default()
            .into_iter()
            .filter(|r| r.url.path() == GRAPHQL)
            .map(|r| String::from_utf8_lossy(&r.body).into_owned())
            .collect()
    }

    pub async fn count(&self, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql).fetch_one(&self.pool).await.unwrap()
    }

    /// The base read of a Fact Sheet, answering `fact_sheet` with this JSON.
    pub async fn fact_sheet_reads(&self, fact_sheet: Value) {
        Mock::given(method("POST"))
            .and(path(GRAPHQL))
            .and(body_string_contains("query FactSheet("))
            .respond_with(json_reply(
                json!({ "data": { "factSheet": fact_sheet } }).to_string(),
            ))
            .mount(&self.mock)
            .await;
    }

    pub async fn check_update_answers(&self, reply: ResponseTemplate) {
        Mock::given(method("POST"))
            .and(path(GRAPHQL))
            .and(body_string_contains("CheckUpdateFactSheet"))
            .respond_with(reply)
            .mount(&self.mock)
            .await;
    }

    pub async fn update_answers(&self, reply: ResponseTemplate) {
        Mock::given(method("POST"))
            .and(path(GRAPHQL))
            .and(body_string_contains("mutation UpdateFactSheet"))
            .respond_with(reply)
            .mount(&self.mock)
            .await;
    }
}

async fn start(
    adapter: &Arc<LeanixAdapter>,
    approvals: &Arc<ApprovalService>,
    journal: &Journal,
    registry: &Arc<Registry>,
    names: &Arc<Names>,
) -> Arc<LeanixService> {
    LeanixService::start(LeanixServiceDeps {
        adapter: Arc::clone(adapter),
        approvals: Arc::clone(approvals),
        journal: journal.clone(),
        registry: Arc::clone(registry) as Arc<dyn ToolRegistry>,
        program: ProgramProfile::Desktop,
        agent_names: Arc::clone(names) as Arc<dyn ordin_leanix_service::AgentNames>,
    })
    .await
    .expect("the service starts")
}

/// "Customer Analytics" at rev 7, with a lifecycle of three phases.
pub fn customer_analytics() -> Value {
    json!({
        "id": FS_ID, "name": "Customer Analytics", "type": "BusinessCapability", "rev": 7,
        "lifecycle": { "phases": [
            { "phase": "plan", "startDate": "2026-01-01" },
            { "phase": "active", "startDate": "2026-06-01" },
            { "phase": "phaseOut", "startDate": "2027-03-01" }
        ] }
    })
}

pub fn applied_reply() -> ResponseTemplate {
    json_reply(
        json!({ "data": { "updateFactSheet": { "factSheet": {
            "id": FS_ID, "name": "Customer Analytics", "type": "BusinessCapability", "rev": 8
        } } } })
        .to_string(),
    )
}
