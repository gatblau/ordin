//! The `leanix.*` commands through `DesktopServiceApi` (SVC-LX-1, SVC-LX-2; DSK-LX-1 steps 4 and 5),
//! over the real Journal, Approval Service, Identity Service and LeanIX Service on SQLite, with LeanIX
//! as a wiremock stub serving the adapter's committed fixtures and the window as `FakeSignInWindow`.

use std::path::PathBuf;
use std::sync::atomic::AtomicI64;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine as _;
use ordin_approval::{ApprovalConfig, ApprovalService};
use ordin_identity::{IdentityConfig, IdentityService, KeySource, Program, SecretBackendConfig};
use ordin_journal::{
    ApplyMode, Datastore, DatastoreConfig, Journal, JournalOptions, MigrationRegistry,
    ModuleMigrations, SystemClock, MIGRATIONS,
};
use ordin_leanix::FakeSignInWindow;
use ordin_leanix_service::LeanixService;
use ordin_mcp_front::{McpError, ServerName, ToolProvider, ToolRegistry};
use ordin_service_api::commands::leanix as api;
use ordin_service_api::{Done, ErrorSentences, ServiceApi};
use ordin_types::{AgentInstanceId, BackendId, WorkspaceId};
use wiremock::matchers::{body_string_contains, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::service_api::{ApiModules, DesktopServiceApi};
use crate::test_support::TempDir;

const GRAPHQL: &str = "/services/pathfinder/v1/graphql";
const T: i64 = 1_900_000_000;

fn fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/ordin-leanix/tests/fixtures")
        .join(name);
    std::fs::read_to_string(path).expect("fixture")
}

fn jwt(marker: &str, exp: i64) -> String {
    let claims = URL_SAFE_NO_PAD.encode(format!(r#"{{"exp":{exp}}}"#));
    format!("eyJhbGciOiJub25lIn0.{claims}.sig-{marker}")
}

/// Takes the MCP Front's place as the service's registry.
#[derive(Default)]
struct Registry;

impl ToolRegistry for Registry {
    fn register(&self, _: Arc<dyn ToolProvider>) -> Result<(), McpError> {
        Ok(())
    }
    fn tools_changed(&self, _: &ServerName) {}
    fn served_tools(&self, _: &ServerName) -> Option<Vec<String>> {
        None
    }
}

fn context() -> ordin_service_api::CallContext {
    let request_id = ordin_types::CommandRequestId::new();
    ordin_service_api::CallContext {
        correlation_id: request_id.to_string(),
        request_id,
        origin: ordin_service_api::CallOrigin::LocalScreens,
        deadline: std::time::Instant::now() + Duration::from_secs(5),
        cancel: tokio_util::sync::CancellationToken::new(),
    }
}

/// Each code's sentence, without the Localisation row.
struct Sentences;

impl ErrorSentences for Sentences {
    fn sentence(&self, code: &str) -> String {
        format!("The sentence of {code}.")
    }
    fn action(&self, _code: &str) -> Option<ordin_types::RepairAction> {
        None
    }
}

/// The log lines written while a test runs.
#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl Lines {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }
}

impl std::io::Write for Lines {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct Env {
    _dir: TempDir,
    mock: MockServer,
    window: Arc<FakeSignInWindow>,
    service: Arc<LeanixService>,
    api: DesktopServiceApi,
}

async fn env() -> Env {
    let dir = TempDir::new("leanix-commands");
    let store = Datastore::open(DatastoreConfig::Sqlite {
        path: dir.path().join("journal.db"),
        backup_dir: dir.path().join("backups"),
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
            local_computer_name: "Test computer".to_owned(),
            approvers: None,
        },
    )
    .await
    .expect("approvals");
    let key_file = dir.path().join("secrets.key");
    std::fs::write(&key_file, STANDARD.encode([7u8; 32])).unwrap();
    let identity = Arc::new(
        IdentityService::new(
            IdentityConfig {
                program: Program::Desktop,
                data_root: dir.path().to_path_buf(),
                keychain_service: "io.gatblau.ordin.leanix-desktop-test".to_owned(),
                secret_backend: SecretBackendConfig::EncryptedFile {
                    key_source: KeySource::KeyFile(key_file),
                },
                github_app_client_id: None,
                microsoft_client_id: None,
                http: reqwest::Client::new(),
                browser: None,
            },
            Some(pool.into()),
        )
        .await
        .expect("identity"),
    );
    let mock = MockServer::start().await;
    let window = Arc::new(FakeSignInWindow::default());
    let adapter = Arc::new(
        crate::leanix::adapter(
            identity,
            Some(Arc::clone(&window) as Arc<dyn ordin_leanix::SignInWindow>),
            reqwest::Client::new(),
        )
        .with_base_for_tests(reqwest::Url::parse(&mock.uri()).unwrap())
        .with_clock_for_tests(Arc::new(AtomicI64::new(T)))
        .with_backoff_unit_for_tests(10),
    );
    let service = crate::leanix::start_service(
        adapter,
        approvals.clone(),
        journal.clone(),
        Arc::new(Registry),
        Arc::new(NoNames),
    )
    .await
    .expect("service");
    let api = DesktopServiceApi::new(
        ApiModules {
            journal: Some(Arc::new(journal)),
            approval: Some(approvals),
            leanix: Some(Arc::clone(&service)),
            ..ApiModules::default()
        },
        Arc::new(Sentences),
    );
    Env {
        _dir: dir,
        mock,
        window,
        service,
        api,
    }
}

impl Env {
    async fn workspace_check_answers(&self) {
        Mock::given(method("POST"))
            .and(path(GRAPHQL))
            .and(body_string_contains("WorkspaceCheck"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_raw(fixture("graphql-tenant-check.json"), "application/json"),
            )
            .mount(&self.mock)
            .await;
    }

    async fn connect(
        &self,
        address: &str,
    ) -> Result<api::LeanixWorkspace, ordin_service_api::ServiceError> {
        self.api
            .leanix_connect(
                &context(),
                api::LeanixConnectInput {
                    address: address.to_owned(),
                },
            )
            .await
    }
}

// Scenario: Happy path — connect takes one address and returns the workspace (SVC-LX-2)
// spec: ordin-desktop/components/ServiceApi#SVC-LX-2
#[tokio::test]
async fn connect_takes_one_address_and_returns_the_workspace_with_no_pass() {
    let lines = Lines::default();
    let writer = lines.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .finish();
    let capture = tracing::Dispatch::new(subscriber);
    // With a single registered dispatcher, tracing-core asks only the registering thread's default
    // whether a call site is wanted, so a sibling test's thread (with none) marks shared call sites
    // "never" and this capture misses them. A second live dispatcher makes it ask every one.
    let _second = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
    let _guard = tracing::dispatcher::set_default(&capture);

    let env = env().await;
    env.workspace_check_answers().await;
    env.window
        .set_sign_in(Ok((jwt("PASS", T + 3600), jwt("RENEW", T + 86_400))));
    let ws = env
        .connect("https://xx-1.leanix.net/AcmeWs/dashboard")
        .await
        .expect("connected");
    assert_eq!(
        ws,
        api::LeanixWorkspace {
            host: "xx-1.leanix.net".to_owned(),
            workspace: "AcmeWs".to_owned(),
        }
    );
    let result = serde_json::to_string(&ws).unwrap();
    assert!(!result.contains("sig-PASS") && !result.contains("sig-RENEW"));
    let logged = lines.text();
    assert!(!logged.is_empty(), "the run logged something to check");
    assert!(
        !logged.contains("sig-PASS") && !logged.contains("sig-RENEW"),
        "no log line holds the LeanIX pass"
    );
    let status = env
        .api
        .leanix_status(&context(), Done {})
        .await
        .expect("status");
    assert_eq!(status.workspace, Some(ws));
    assert!(!status.needs_sign_in);
}

// Scenario: Edge case — sign in again needs no input; it opens the window for the kept address.
// spec: ordin-desktop/components/ServiceApi#SVC-LX-2
#[tokio::test]
async fn sign_in_again_opens_the_window_for_the_kept_address() {
    let env = env().await;
    env.workspace_check_answers().await;
    env.window
        .set_sign_in(Ok((jwt("PASS", T + 3600), jwt("RENEW", T + 86_400))));
    env.connect("https://xx-1.leanix.net/AcmeWs/")
        .await
        .expect("connected");
    let ws = env
        .api
        .leanix_sign_in_again(&context(), Done {})
        .await
        .expect("signed in again");
    assert_eq!(ws.workspace, "AcmeWs");
    let shown = env.window.shown();
    assert_eq!(shown.len(), 2);
    assert_eq!(shown[0], shown[1], "the kept address");
}

// An address that is not LeanIX's answers the adapter's code and opens no window.
#[tokio::test]
async fn an_address_that_is_not_leanix_opens_no_window() {
    let env = env().await;
    let e = env
        .connect("https://example.com/AcmeWs/")
        .await
        .expect_err("refused");
    assert_eq!(e.code, "LEANIX_ADDRESS_INVALID");
    assert!(!e.message.is_empty() && e.message != e.code, "a sentence");
    assert!(env.window.shown().is_empty());
}

// Scenario: Error path — removing a workspace removes its LeanIX rows (DSK-LX-1)
// spec: ordin-desktop/components/OrdinDesktop#DSK-LX-1
#[tokio::test]
async fn removing_a_workspace_removes_its_leanix_rows() {
    let env = env().await;
    let ws = WorkspaceId::new();
    let other = WorkspaceId::new();
    for (workspace, access) in [
        (ws, api::LeanixAccess::Read),
        (other, api::LeanixAccess::ReadAndChange),
    ] {
        env.api
            .leanix_set_access(
                &context(),
                api::LeanixSetAccessInput {
                    workspace_id: workspace,
                    agent_instance_id: AgentInstanceId::new(),
                    access: Some(access),
                },
            )
            .await
            .expect("granted");
    }
    let access = |workspace| api::LeanixAccessInput {
        workspace_id: workspace,
    };
    assert_eq!(
        env.api
            .leanix_access(&context(), access(ws))
            .await
            .unwrap()
            .len(),
        1
    );
    env.api.leanix_workspace_removed(ws).await;
    assert!(env
        .api
        .leanix_access(&context(), access(ws))
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        env.api
            .leanix_access(&context(), access(other))
            .await
            .unwrap()
            .len(),
        1,
        "another workspace keeps its rows"
    );
    let changes = env
        .api
        .leanix_changes(
            &context(),
            api::LeanixChangesInput {
                workspace_id: ws,
                cursor: None,
            },
        )
        .await
        .unwrap();
    assert!(changes.items.is_empty() && changes.next_cursor.is_none());
}

// A change that does not exist in the workspace answers the service's code through the API.
#[tokio::test]
async fn try_again_of_an_unknown_change_is_refused_with_the_services_code() {
    let env = env().await;
    let e = env
        .api
        .leanix_try_again(
            &context(),
            api::LeanixTryAgainInput {
                workspace_id: WorkspaceId::new(),
                change_id: api::LeanixChangeId(uuid::Uuid::now_v7()),
            },
        )
        .await
        .expect_err("refused");
    assert_eq!(e.code, "LXS_CHANGE_NOT_FOUND");
}

const FS_ID: &str = "00000000-0000-4000-8000-000000000016";

fn json_reply(body: String) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body, "application/json")
}

fn tool_context(ws: WorkspaceId, agent: AgentInstanceId) -> ordin_mcp_front::ToolCallContext {
    ordin_mcp_front::ToolCallContext {
        run_id: ordin_types::RunId::new(),
        workspace_id: ws,
        agent_instance_id: agent,
        caller: ordin_mcp_front::ToolCaller::Agent,
        scope_id: None,
        coding_task_id: None,
        call_id: ordin_types::ToolRequestId::new(),
        correlation_id: "end-to-end".to_owned(),
        deadline: std::time::Instant::now() + Duration::from_secs(60),
        cancel: tokio_util::sync::CancellationToken::new(),
        progress: ordin_mcp_front::ProgressSink::detached(),
        only_needed_parts: false,
        via: ordin_mcp_front::CallVia::Harness,
    }
}

fn tool(name: &str) -> ordin_mcp_front::ToolKey {
    ordin_mcp_front::ToolKey {
        server: ServerName::new("leanix").unwrap(),
        tool: name.to_owned(),
    }
}

// Plan 45 Phase 8 behaviour, RFC 34 criteria 2–10 end to end through the desktop: connect, allow
// an agent, ask for a lifecycle change, check-only run accepted, card text, approve through
// `approval.decide`, exactly one mutation, `leanix_change_status` answers `applied`.
// spec: ordin-desktop/components/LeanixService#LXS-AN-1
#[tokio::test]
async fn end_to_end_a_lifecycle_change_is_checked_approved_and_applied_once() {
    use ordin_service_api::commands::approval::{ApprovalGetInput, ApprovalPress};
    use ordin_types::wire::approval::PressDecision;

    let env = env().await;
    env.workspace_check_answers().await;
    env.window
        .set_sign_in(Ok((jwt("PASS", T + 3600), jwt("RENEW", T + 86_400))));
    env.connect("https://xx-1.leanix.net/AcmeWs/")
        .await
        .expect("connected");

    let ws = WorkspaceId::new();
    let agent = AgentInstanceId::new();
    env.api
        .leanix_set_access(
            &context(),
            api::LeanixSetAccessInput {
                workspace_id: ws,
                agent_instance_id: agent,
                access: Some(api::LeanixAccess::ReadAndChange),
            },
        )
        .await
        .expect("allowed");

    let fact_sheet = serde_json::json!({
        "id": FS_ID, "name": "Customer Analytics", "type": "BusinessCapability", "rev": 7,
        "lifecycle": { "phases": [
            { "phase": "plan", "startDate": "2026-01-01" },
            { "phase": "active", "startDate": "2026-06-01" }
        ] }
    });
    Mock::given(method("POST"))
        .and(path(GRAPHQL))
        .and(body_string_contains("query FactSheet("))
        .respond_with(json_reply(
            serde_json::json!({ "data": { "factSheet": fact_sheet } }).to_string(),
        ))
        .mount(&env.mock)
        .await;
    Mock::given(method("POST"))
        .and(path(GRAPHQL))
        .and(body_string_contains("CheckUpdateFactSheet"))
        .respond_with(json_reply(fixture("graphql-check-only-update.json")))
        .mount(&env.mock)
        .await;
    Mock::given(method("POST"))
        .and(path(GRAPHQL))
        .and(body_string_contains("mutation UpdateFactSheet"))
        .respond_with(json_reply(
            serde_json::json!({ "data": { "updateFactSheet": { "factSheet": {
                "id": FS_ID, "name": "Customer Analytics", "type": "BusinessCapability", "rev": 8
            } } } })
            .to_string(),
        ))
        .mount(&env.mock)
        .await;

    let tools = env.service.tool_provider();
    let args = serde_json::json!({ "id": FS_ID, "changes": [{ "kind": "replace_lifecycle", "phases": [
        { "phase": "plan", "start_date": "2026-01-01" },
        { "phase": "active", "start_date": "2026-06-01" },
        { "phase": "phaseOut", "start_date": "2027-03-01" } ] }] });
    let out = tools
        .call(
            tool_context(ws, agent),
            &tool("leanix_change_fact_sheet"),
            args,
        )
        .await
        .expect("asked");
    let v = out.structured.clone().unwrap();
    assert_eq!(v["state"], "waiting_for_you");
    let change = v["change_id"].as_str().unwrap().to_owned();
    let approval: ordin_types::ApprovalId = v["approval_id"].as_str().unwrap().parse().unwrap();

    let updates = |bodies: Vec<wiremock::Request>| -> Vec<serde_json::Value> {
        bodies
            .into_iter()
            .filter(|r| r.url.path() == GRAPHQL)
            .map(|r| String::from_utf8_lossy(&r.body).into_owned())
            .filter(|b| b.contains("updateFactSheet"))
            .map(|b| serde_json::from_str(&b).unwrap())
            .collect()
    };
    let checks = updates(env.mock.received_requests().await.unwrap());
    assert_eq!(checks.len(), 1, "one check-only run before the card");
    assert!(checks[0]["query"]
        .as_str()
        .unwrap()
        .contains("validateOnly: true"));

    let record = env
        .api
        .approval_get(
            &context(),
            ApprovalGetInput {
                approval_id: approval,
            },
        )
        .await
        .expect("card");
    assert_eq!(record.card.question, "Change Customer Analytics in LeanIX?");
    assert_eq!(record.card.where_line, "LeanIX · AcmeWs");
    assert!(record.card.changes.contains("Phase out"));
    assert!(record.card.changes.ends_with("Drafted by an agent"));

    env.api
        .approval_decide(
            &context(),
            ApprovalPress {
                card_ref: record.card.buttons.approve.clone(),
                decision: PressDecision::Approve,
            },
        )
        .await
        .expect("approved");

    let mut state = serde_json::Value::Null;
    for _ in 0..200 {
        let out = tools
            .call(
                tool_context(ws, agent),
                &tool("leanix_change_status"),
                serde_json::json!({ "change_id": change }),
            )
            .await
            .expect("status");
        state = out.structured.unwrap()["state"].clone();
        // "applying" lasts while the one mutation is on its way.
        if state != "waiting_for_you" && state != "applying" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(state, "applied");
    let all = updates(env.mock.received_requests().await.unwrap());
    assert_eq!(all.len(), 2, "one check and exactly one mutation");
    assert!(!all[1]["query"].as_str().unwrap().contains("validateOnly"));
    assert_eq!(
        all[1]["variables"]["patches"],
        all[0]["variables"]["patches"]
    );

    let listed = env
        .api
        .leanix_changes(
            &context(),
            api::LeanixChangesInput {
                workspace_id: ws,
                cursor: None,
            },
        )
        .await
        .expect("changes");
    assert_eq!(listed.items.len(), 1);
    assert_eq!(listed.items[0].state, api::LeanixChangeState::Applied);
}

/// No agent has a name in these tests.
struct NoNames;

#[async_trait::async_trait]
impl ordin_leanix_service::AgentNames for NoNames {
    async fn display_name(
        &self,
        _: ordin_types::WorkspaceId,
        _: ordin_types::AgentInstanceId,
    ) -> Option<String> {
        None
    }
}
