//! The import from LeanIX by the commands the screens send (ServiceApi.md SVC-CI-1; OrdinDesktop.md
//! DSK-CI-1). Every module is the real one; a stand-in answers for LeanIX, and a bare repository is the
//! place the register is shared through. All names and ids are invented.

use std::sync::atomic::AtomicI64;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use ordin_leanix::{FakeSignInWindow, SignInWindow};
use serde_json::{json, Map, Value};
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

use super::shared_register_tests::{Host, Installed, REPOSITORY};
use crate::core::{Core, QuitReason};
use crate::test_support::TempDir;

const T: i64 = 1_900_000_000;
const APP: &str = "00000001-0000-4000-8000-000000000001";
const PORTAL: &str = "00000001-0000-4000-8000-000000000002";
const PAYING: &str = "00000002-0000-4000-8000-000000000001";
const REL: &str = "relApplicationToBusinessCapability";

/// LeanIX with two applications and a business capability, one of them related to it.
#[derive(Clone, Default)]
struct Stand {
    delay: Arc<Mutex<Duration>>,
}

impl Respond for Stand {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let answer = |body: Value| ResponseTemplate::new(200).set_body_json(body);
        let body: Value = serde_json::from_slice(&request.body).unwrap_or_default();
        let query = body["query"].as_str().unwrap_or_default();
        if query.contains("WorkspaceCheck") {
            return answer(json!({ "data": { "allFactSheets": { "totalCount": 3 } } }));
        }
        if request.url.path().ends_with("dataModel") {
            let types =
                json!({ "Application": { "fields": {} }, "BusinessCapability": { "fields": {} } });
            let relation = json!({ "fields": {},
                "from": { "name": REL, "factSheetType": "Application" },
                "to": { "name": "back", "factSheetType": "BusinessCapability" } });
            let relations = json!({ (REL): relation });
            return answer(json!({ "data": { "factSheets": types, "relations": relations } }));
        }
        let fs_type = &body["variables"]["filter"]["facetFilters"][0]["keys"][0];
        let end = json!({ "node": { "id": "00000003-0000-4000-8000-000000000001", "factSheet": { "id": PAYING } } });
        let list =
            |edges: Value| json!({ "totalCount": edges.as_array().map(Vec::len), "edges": edges });
        let sheets = match fs_type.as_str() {
            Some("Application") => vec![
                (APP, "Billing", list(json!([end]))),
                (PORTAL, "Portal", list(json!([]))),
            ],
            _ => vec![(PAYING, "Paying", Value::Null)],
        };
        let edges: Vec<Value> = sheets
            .into_iter()
            .map(|(id, name, relation)| {
                let mut node = Map::new();
                for word in query.split(' ').filter(|w| w.starts_with("rel")) {
                    node.insert(word.to_owned(), list(json!([])));
                }
                if node.contains_key(REL) {
                    node.insert(REL.to_owned(), relation);
                }
                node.insert("id".to_owned(), json!(id));
                node.insert("name".to_owned(), json!(name));
                node.insert("type".to_owned(), fs_type.clone());
                json!({ "node": node })
            })
            .collect();
        let page = json!({ "hasNextPage": false, "endCursor": null });
        let all = json!({ "totalCount": edges.len(), "pageInfo": page, "edges": edges });
        answer(json!({ "data": { "allFactSheets": all } })).set_delay(*self.delay.lock().unwrap())
    }
}

struct Leanix {
    stand: Stand,
    mock: MockServer,
    window: Arc<FakeSignInWindow>,
}

impl Leanix {
    async fn new() -> Leanix {
        let (stand, mock) = (Stand::default(), MockServer::start().await);
        let answers = Mock::given(any()).respond_with(stand.clone());
        answers.mount(&mock).await;
        let window = Arc::new(FakeSignInWindow::default());
        let pass = |exp: i64| {
            let claims = URL_SAFE_NO_PAD.encode(format!(r#"{{"exp":{exp}}}"#));
            format!("eyJhbGciOiJub25lIn0.{claims}.sig")
        };
        window.set_sign_in(Ok((pass(T + 3_600), pass(T + 86_400))));
        Leanix {
            stand,
            mock,
            window,
        }
    }

    /// The program on `dir`, with its one LeanIX Adapter asking the stand-in.
    async fn installed(&self, dir: TempDir, host: &Host) -> Installed {
        let base = reqwest::Url::parse(&self.mock.uri()).unwrap();
        Installed::on(dir, host, "ana-silva", |runner| {
            let identity = runner.modules.identity.clone().expect("identity");
            let window = Arc::clone(&self.window) as Arc<dyn SignInWindow>;
            let adapter = crate::leanix::adapter(identity, Some(window), reqwest::Client::new())
                .with_base_for_tests(base.clone())
                .with_clock_for_tests(Arc::new(AtomicI64::new(T)))
                .with_backoff_unit_for_tests(10);
            runner.modules.leanix_adapter = Some(Arc::new(adapter));
        })
        .await
    }
}

async fn connect(program: &Installed) {
    let adapter = program.runner.modules.leanix_adapter.clone();
    let address = "https://xx-1.leanix.net/AcmeWs/dashboard";
    let connected = adapter.expect("the adapter").connect(address).await;
    connected.expect("connected");
}

const NOTHING_MORE: &str =
    r#"{ "take_theirs": "none", "delete_gone": "none", "bring_back": "none" }"#;

// Scenario: Happy path — read, look, import
// Scenario: Happy path — one sign-in
// Scenario: Edge case — an agent asks
// spec: ordin-desktop/components/ServiceApi#SVC-CI-1
// spec: ordin-desktop/components/OrdinDesktop#DSK-CI-1
#[tokio::test]
async fn a_register_is_filled_from_leanix_and_published() {
    let host = Host::new("leanix-import-host").await;
    let leanix = Leanix::new().await;
    let ana = leanix.installed(TempDir::new("leanix-import"), &host).await;
    let at = ana.workspace("Payments").await;
    let only_at = json!({ "at": at });

    let choices = ana.ok("register.leanix_choices", only_at.clone()).await;
    assert!(choices["workspace"].is_null(), "{choices}");
    let types = json!({ "at": at, "types": ["application", "business_capability"] });
    let refused = ana.send("register.leanix_read", types.clone()).await;
    assert_eq!(refused.unwrap_err().0, "LEANIX_NOT_CONNECTED");
    connect(&ana).await;
    let choices = ana.ok("register.leanix_choices", only_at.clone()).await;
    assert_eq!(choices["workspace"], "AcmeWs");
    assert_eq!(choices["needs_sign_in"], false);

    let none = json!({ "at": at, "types": [] });
    let (code, said) = ana
        .send("register.leanix_read", none)
        .await
        .expect_err("no type");
    assert_eq!(code, "LXI_NOTHING_CHOSEN");
    assert!(!said.is_empty() && !said.contains("LXI_"), "{said}");

    let read = ana.ok("register.leanix_read", types).await;
    let preview = &read["preview"];
    assert_eq!(
        (&preview["added"], &preview["changed"]),
        (&json!(4), &json!(0)),
        "{read}"
    );
    assert_eq!(ana.names(&at).await, Vec::<String>::new(), "nothing yet");
    assert!(ana
        .ok("register.leanix_progress", json!({}))
        .await
        .is_null());

    let picks: Value = serde_json::from_str(NOTHING_MORE).unwrap();
    let apply = json!({ "at": at, "import_id": preview["import_id"], "picks": picks });
    let done = ana.ok("register.leanix_apply", apply).await;
    assert_eq!(
        done,
        json!({ "added": 4, "changed": 0, "kept": 0, "deleted": 0, "brought_back": 0 })
    );
    assert_eq!(ana.names(&at).await, ["Billing", "Paying", "Portal"]);

    // An element says where it is from.
    let search = json!({ "at": at, "tier": "local", "text": "Billing", "limit": 5 });
    let found = ana.ok("register.search", search).await;
    let get = json!({ "at": at, "tier": "local", "id": found["items"][0]["element"]["id"] });
    let detail = ana.ok("register.get", get).await;
    let source = &detail["sources"][0];
    assert_eq!(
        (&source["connector"], &source["scope"], &source["differs"]),
        (
            &json!("leanix"),
            &json!("xx-1.leanix.net/AcmeWs"),
            &json!([])
        )
    );

    // What came in is published like any other change.
    let place = json!({ "at": at, "address": REPOSITORY, "offer_in": [] });
    ana.ok("register.connect_folder", place).await;
    assert_eq!(ana.publish(&at).await["outcome"], "published");
    assert!(host.commits() > 0);

    // No agent is offered any of it.
    let front = ana.runner.modules.mcp_front.clone().expect("the front");
    let server = ordin_mcp_front::ServerName::new("register").unwrap();
    let tools = ordin_mcp_front::ToolRegistry::served_tools(&*front, &server);
    let tools = tools.expect("the register's tools");
    assert!(!tools.is_empty());
    assert!(!tools.iter().any(|t| t.contains("leanix")), "{tools:?}");
}

// Scenario: Edge case — progress while reading
// Scenario: Error path — closed while reading
// spec: ordin-desktop/components/ServiceApi#SVC-CI-1
// spec: ordin-desktop/components/OrdinDesktop#DSK-CI-1
#[tokio::test]
async fn closing_while_reading_leaves_the_register_as_it_was() {
    let host = Host::new("leanix-closed-host").await;
    let leanix = Leanix::new().await;
    let ana = leanix.installed(TempDir::new("leanix-closed"), &host).await;
    let at = ana.workspace("Payments").await;
    connect(&ana).await;
    let element = json!({ "core_type": "application", "name": "Mine" });
    let element = json!({ "at": at, "element": element });
    ana.ok("register.upsert_element", element).await;
    *leanix.stand.delay.lock().unwrap() = Duration::from_secs(20);

    // Stopped by the person.
    let types = json!({ "at": at, "types": ["application"] });
    let reading = async {
        while ana
            .ok("register.leanix_progress", json!({}))
            .await
            .is_null()
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let progress = ana.ok("register.leanix_progress", json!({})).await;
        assert_eq!(progress["core_type"], "application");
        assert!(progress["read"].is_u64() && progress["total"].is_u64());
        ana.ok("register.leanix_stop", json!({})).await;
    };
    let (read, ()) = tokio::join!(ana.send("register.leanix_read", types.clone()), reading);
    assert_eq!(read.unwrap_err().0, "LXI_STOPPED");

    // Ended by closing Ordin.
    let api = ana.api();
    let Installed { runner, dir } = ana;
    let core = Core::from_runner(runner).await.expect("step 4");
    let import = core.modules.leanix_import.clone().expect("the import");
    let read = tokio::spawn(async move {
        let mut ctx = crate::wiring_tests::context();
        ctx.deadline = std::time::Instant::now() + Duration::from_secs(60);
        let row = ordin_service_api::command("register.leanix_read").expect("row");
        ordin_service_api::dispatch(&*api, &ctx, row, types).await
    });
    while import.progress().is_none() {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    core.shutdown(QuitReason::OperatingSystemEnding).await;
    assert_eq!(read.await.unwrap().unwrap_err().code, "LXI_STOPPED");
    drop((core, import));

    let again = leanix.installed(dir, &host).await;
    assert_eq!(again.names(&at).await, ["Mine"]);
    let progress = again.ok("register.leanix_progress", json!({})).await;
    assert!(progress.is_null());
}
