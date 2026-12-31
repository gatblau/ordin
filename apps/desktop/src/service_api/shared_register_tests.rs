//! Two programs that share a register through one bare repository, by the commands the screens send
//! (ServiceApi.md SVC-RG-13; OrdinDesktop.md DSK-RG-15). Every module is the real one; a folder of
//! bare repositories and a loopback answer of the host's API stand in for the host.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ordin_identity::{IdentityConfig, IdentityService, KeySource, Program, SecretBackendConfig};
use ordin_service_api::{command, dispatch};
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;
use wiremock::matchers::{method, path_regex};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::DesktopServiceApi;
use crate::core::StepRunner;
use crate::plan::{start_steps, Row, Step};
use crate::test_support::TempDir;
use crate::wiring::ModuleRunner;
use crate::wiring_tests::{context, inputs};
use ordin_team_knowledge::SyncTiming;

pub(super) const REPOSITORY: &str = "https://github.com/acme/architecture";
const TEAM: &str = "https://github.com/acme/team";

pub(super) struct Host {
    dir: TempDir,
    api: MockServer,
}

impl Host {
    pub(super) async fn new(name: &str) -> Host {
        let dir = TempDir::new(name);
        for repository in ["architecture", "team"] {
            let bare = dir.path().join(format!("acme/{repository}.git"));
            let mut options = git2::RepositoryInitOptions::new();
            options.bare(true).mkpath(true).initial_head("main");
            git2::Repository::init_opts(&bare, &options).expect("bare");
        }
        let api = MockServer::start().await;
        let body = json!({ "default_branch": "main", "permissions": { "push": true } });
        Mock::given(method("GET"))
            .and(path_regex("^/repos/acme/[a-z]+$"))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&api)
            .await;
        Host { dir, api }
    }

    pub(super) fn commits(&self) -> usize {
        let bare = self.dir.path().join("acme/architecture.git");
        let repo = git2::Repository::open_bare(bare).expect("bare");
        let mut walk = repo.revwalk().expect("walk");
        walk.push_ref("refs/heads/main").expect("main");
        walk.count()
    }
}

/// The agents of a team's repository are read from the stand-in too, so that no test here waits for the
/// network.
struct Mirrors(std::path::PathBuf);

#[async_trait::async_trait]
impl ordin_catalogue::TeamMirrors for Mirrors {
    async fn mirror(&self, _host: &str, repository: &str) -> Option<std::path::PathBuf> {
        Some(self.0.join(format!("{repository}.git")))
    }
}

/// An Identity that keeps its secrets in a file, as the test machines have no keychain.
async fn signed_in(dir: &TempDir, runner: &ModuleRunner, login: &str) -> Arc<IdentityService> {
    let key = dir.path().join("secrets.key");
    std::fs::write(&key, [7u8; 32]).expect("key");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let own = std::fs::Permissions::from_mode(0o600);
        std::fs::set_permissions(&key, own).expect("key mode");
    }
    let journal = runner.modules.journal.as_ref().expect("journal");
    let pool = journal.datastore().sqlite().expect("sqlite").clone();
    let config = IdentityConfig {
        program: Program::Desktop,
        data_root: dir.path().join("data"),
        keychain_service: "ordin-shared-register-test".to_owned(),
        secret_backend: SecretBackendConfig::EncryptedFile {
            key_source: KeySource::KeyFile(key),
        },
        github_app_client_id: None,
        microsoft_client_id: None,
        http: reqwest::Client::new(),
        browser: None,
    };
    let identity = IdentityService::new(config, Some(pool.into())).await;
    let identity = identity.expect("identity");
    let seeded = identity.seed_github_for_tests(login, "stand-in-token");
    // Started again on the same folder, the sign-in is there already.
    match seeded.await {
        Ok(_) => {}
        Err(e) if ordin_types::CodedError::code(&e) == "CRED_DUPLICATE" => {}
        Err(e) => panic!("signed in: {e:?}"),
    }
    Arc::new(identity)
}

pub(super) struct Installed {
    pub(super) runner: ModuleRunner,
    pub(super) dir: TempDir,
}

impl Installed {
    async fn new(host: &Host, login: &str) -> Installed {
        Installed::on(TempDir::new(login), host, login, |_| {}).await
    }

    /// With a shorter schedule. It is set before the schedule starts, which reads its first wait once.
    async fn timed(host: &Host, login: &str, timing: SyncTiming) -> Installed {
        Installed::start(TempDir::new(login), host, login, Some(timing), |_| {}).await
    }

    /// On this folder, as after a restart. `leanix` runs once the LeanIX row is there.
    pub(super) async fn on(
        dir: TempDir,
        host: &Host,
        login: &str,
        leanix: impl Fn(&mut ModuleRunner),
    ) -> Installed {
        Installed::start(dir, host, login, None, leanix).await
    }

    async fn start(
        dir: TempDir,
        host: &Host,
        login: &str,
        timing: Option<SyncTiming>,
        leanix: impl Fn(&mut ModuleRunner),
    ) -> Installed {
        #[cfg(not(feature = "leanix"))]
        let _ = leanix;
        let mut runner = ModuleRunner::new(inputs(&dir));
        let mut without_store = None;
        for step in start_steps() {
            // The sandbox compiles its engine once it has a secret store, for a minute, and no test here
            // uses it: it gets the Identity without one.
            let sandbox = step == Step::Construct(Row::Sandbox);
            if sandbox {
                std::mem::swap(&mut runner.modules.identity, &mut without_store);
            }
            let ran = runner.run(step).await;
            if sandbox {
                std::mem::swap(&mut runner.modules.identity, &mut without_store);
            }
            ran.unwrap_or_else(|e| panic!("{step:?}: {e:?}"));
            #[cfg(feature = "leanix")]
            if step == Step::Construct(Row::Leanix) {
                leanix(&mut runner);
            }
            if step == Step::Construct(Row::Catalogue) {
                let catalogue = runner.modules.catalogue.as_ref().expect("catalogue");
                catalogue.install_team_mirrors(Arc::new(Mirrors(host.dir.path().to_owned())));
            }
            if step == Step::Construct(Row::Identity) {
                let signed_in = Some(signed_in(&dir, &runner, login).await);
                without_store = std::mem::replace(&mut runner.modules.identity, signed_in);
            }
        }
        let m = &runner.modules;
        let projects = m.projects.as_ref().expect("projects");
        projects
            .use_test_host(&host.api.uri(), "stand-in-token")
            .expect("the host");
        let team = m.team_knowledge.as_ref().expect("team knowledge");
        team.use_test_remotes(host.dir.path());
        if let Some(timing) = timing {
            team.set_sync_timing(timing);
        }
        // As step 4 of the start does.
        let push = m.push.clone().expect("push");
        tokio::spawn(async move { push.run(CancellationToken::new()).await });
        tokio::spawn(team.clone().run(CancellationToken::new()));
        let register = m.register.as_ref().expect("register");
        register.set_first_names(Arc::new(crate::functions::FirstRegister {
            workspaces: m.workspaces.clone().expect("workspaces"),
            team: m.team_knowledge.clone(),
        }));
        let started = register.start(CancellationToken::new());
        started.await.expect("started");
        Installed { runner, dir }
    }

    pub(super) fn api(&self) -> Arc<DesktopServiceApi> {
        self.runner.modules.service_api.clone().expect("commands")
    }

    pub(super) async fn send(&self, name: &str, input: Value) -> Result<Value, (String, String)> {
        let mut ctx = context();
        ctx.deadline = Instant::now() + Duration::from_secs(60);
        dispatch(&*self.api(), &ctx, command(name).expect("row"), input)
            .await
            .map_err(|e| (e.code, e.message))
    }

    pub(super) async fn ok(&self, name: &str, input: Value) -> Value {
        let answer = self.send(name, input).await;
        answer.unwrap_or_else(|e| panic!("{name}: {e:?}"))
    }

    /// A new workspace with a new register.
    pub(super) async fn workspace(&self, name: &str) -> Value {
        let made = self.ok("workspaces.create", json!({ "name": name })).await;
        let input = json!({ "name": name, "main_of": made["id"] });
        self.ok("register.create", input).await;
        main(&made["id"])
    }

    async fn element(&self, at: &Value, name: &str) -> Value {
        let element = json!({ "core_type": "application", "name": name });
        let input = json!({ "at": at, "element": element });
        self.ok("register.upsert_element", input).await["element"].clone()
    }

    pub(super) async fn publish(&self, at: &Value) -> Value {
        self.ok(
            "register.publish",
            json!({ "at": at, "message": "Changes" }),
        )
        .await
    }

    /// The names of the register's applications, in order.
    pub(super) async fn names(&self, at: &Value) -> Vec<String> {
        let input = json!({ "at": at, "tier": "local", "limit": 50 });
        let found = self.ok("register.search", input).await;
        let mut names: Vec<String> = found["items"]
            .as_array()
            .expect("items")
            .iter()
            .map(|e| e["element"]["name"].as_str().expect("name").to_owned())
            .collect();
        names.sort();
        names
    }

    /// The person approves the one card that waits.
    async fn approve(&self, workspace: &Value) {
        let input = json!({ "workspace_id": workspace, "cursor": null });
        let pending = self.ok("approval.list_pending", input).await;
        let buttons = &pending["items"][0]["card"]["buttons"];
        let press = json!({ "card_ref": buttons["approve"], "decision": "approve" });
        self.ok("approval.decide", press).await;
    }

    /// The status of a team workspace, once nothing runs in it.
    async fn settled(&self, workspace: &Value) -> Value {
        self.until(workspace, |_| true).await
    }

    /// Waits until the changes of the register were sent, by nobody's press.
    async fn sent(&self, at: &Value) {
        for _ in 0..400 {
            let status = self.ok("register.status", json!({ "at": at })).await;
            if status["changes"] == 0 && status["shared"]["in_step"] == true {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("the changes were not sent");
    }

    /// Waits until the register has these applications.
    async fn has(&self, at: &Value, names: &[&str]) {
        let mut last = None;
        for _ in 0..400 {
            let input = json!({ "at": at, "tier": "local", "limit": 50 });
            // Until it has come, there is none.
            if self.send("register.search", input).await.is_ok() {
                let found = self.names(at).await;
                if found == names {
                    return;
                }
                last = Some(found);
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("it did not come: {last:?}");
    }

    /// The status, once nothing runs in the workspace and `met` holds.
    async fn until(&self, workspace: &Value, met: impl Fn(&Value) -> bool) -> Value {
        let mut last = None;
        for _ in 0..400 {
            let input = json!({ "ws": workspace });
            let status = self.send("team_knowledge.status", input).await;
            last = Some(format!("{status:?}"));
            match status {
                Ok(status) if status["busy"].is_null() && met(&status) => return status,
                // Until a start or an open has turned it on.
                Ok(_) => {}
                Err((code, _)) if code == "TEAM_NOT_ON" => {}
                Err(other) => panic!("{other:?}"),
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("it did not come: {last:?}");
    }
}

fn main(workspace: &Value) -> Value {
    json!({ "in": "main", "workspace_id": workspace })
}

// Scenario: Happy path — a round trip
// Scenario: Error path — the same element
// spec: ordin-desktop/components/ServiceApi#SVC-RG-13
// spec: ordin-desktop/components/OrdinDesktop#DSK-RG-15
#[tokio::test]
async fn two_programs_share_one_register() {
    let host = Host::new("shared-register-host").await;
    let (ana, ben) = tokio::join!(
        Installed::new(&host, "ana-silva"),
        Installed::new(&host, "ben-okoro")
    );
    let at = ana.workspace("Payments").await;
    let register = json!({ "workspace_id": at["workspace_id"] });
    let register = ana.ok("register.workspace", register).await["main"]["id"].clone();
    let billing = ana.element(&at, "Billing").await;
    let look = json!({ "address": REPOSITORY });
    let look = ana.ok("register.look_at_folder", look).await;
    assert!(look["holds"].is_null(), "{look}");
    let connect = json!({ "at": at, "address": REPOSITORY, "offer_in": [] });
    let status = ana.ok("register.connect_folder", connect).await;
    assert_eq!(status["shared"]["place"]["repository"], "acme/architecture");
    let sent = ana.publish(&at).await;
    assert_eq!(sent["outcome"], "published", "{sent}");

    // Ben opens it in a workspace that had none, where Architecture was not shown.
    let workspace = json!({ "name": "Ben's" });
    let workspace = ben.ok("workspaces.create", workspace).await["id"].clone();
    let there = main(&workspace);
    let open = json!({ "workspace_id": workspace, "address": REPOSITORY });
    let opened = ben.ok("register.open_shared", open).await;
    assert_eq!(opened["name"], "Payments");
    assert_eq!(ben.names(&there).await, ["Billing"]);
    let functions = json!({ "workspace_id": workspace });
    let functions = ben.ok("workspaces.functions", functions).await;
    let shown = functions.to_string();
    assert!(
        shown.contains(r#""function":"architecture""#),
        "{functions}"
    );

    // Both change the same element: the second is refused, settles it and publishes.
    let rename = |at: &Value, name: &str| json!({ "at": at, "element": { "id": billing["id"], "core_type": "application", "name": name } });
    ana.ok("register.upsert_element", rename(&at, "Billing by Ana"))
        .await;
    ben.ok("register.upsert_element", rename(&there, "Billing by Ben"))
        .await;
    ana.publish(&at).await;
    let commits = host.commits();
    let refused = ben.publish(&there).await;
    assert_eq!(refused["outcome"], "refused", "{refused}");
    assert_eq!(refused["conflicts"], json!([billing["id"]]));
    assert_eq!(host.commits(), commits);
    let choices = json!([{ "field": "name", "choice": { "choice": "keep_mine" } }]);
    let resolve = json!({ "at": there, "id": billing["id"], "choices": choices });
    ben.ok("register.resolve", resolve).await;
    assert_eq!(ben.publish(&there).await["outcome"], "published");
    let pulled = ana.ok("register.pull", json!({ "at": at })).await;
    assert_eq!(pulled["updated"], 1, "{pulled}");
    assert_eq!(pulled["left_out"], 0);
    assert_eq!(ana.names(&at).await, ["Billing by Ben"]);

    // A second register cannot take the place, and the refusal names the first.
    let other = ana.workspace("Standards").await;
    let connect = json!({ "at": other, "address": REPOSITORY, "offer_in": [] });
    let taken = ana.send("register.connect_folder", connect.clone()).await;
    assert_eq!(taken.unwrap_err().0, "RGS_FOLDER_TAKEN");
    // spec: ordin-desktop/cross-cutting/ErrorHandling#EH-RG-8
    let mut said = std::collections::BTreeSet::new();
    for locale in ["en-GB", "de-DE", "es-ES", "fr-FR"] {
        let set = json!({ "locale": locale });
        ana.ok("localisation.set_locale", set).await;
        let taken = ana.send("register.connect_folder", connect.clone()).await;
        let (_, sentence) = taken.unwrap_err();
        assert!(sentence.contains("Payments"), "{locale}: {sentence}");
        said.insert(sentence);
    }
    assert_eq!(said.len(), 4, "{said:?}");

    // AC 18: a second workspace with the same register has the same content, from one copy.
    let second = json!({ "name": "Beside" });
    let second = ana.ok("workspaces.create", second).await["id"].clone();
    let use_it = json!({ "workspace_id": second, "main": register });
    ana.ok("register.set_workspace", use_it).await;
    assert_eq!(ana.names(&main(&second)).await, ana.names(&at).await);
    let copies = ana.dir.path().join("data/team-knowledge/repos");
    let copies = std::fs::read_dir(copies).expect("copies").count();
    assert_eq!(copies, 1);

    let stopped = ana.ok("register.stop_sharing", json!({ "at": at })).await;
    assert!(stopped["shared"].is_null());
    assert_eq!(ana.names(&at).await, ["Billing by Ben"]);
}

// Scenario: Happy path — connect and offer
// spec: ordin-desktop/components/ServiceApi#SVC-RG-13
// spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-5
#[tokio::test]
async fn a_team_workspace_offers_its_register() {
    let host = Host::new("offered-register-host").await;
    let (ana, ben) = tokio::join!(
        Installed::new(&host, "ana-silva"),
        Installed::new(&host, "ben-okoro")
    );
    let team = json!({ "url": TEAM, "branch": "main", "path": "knowledge", "name": "Payments" });
    let started = ana.ok("team_knowledge.start_workspace", team.clone()).await;
    let workspace = started["workspace_id"].clone();
    ana.settled(&workspace).await;
    ana.approve(&workspace).await;
    let shared = |s: &Value| s["team_workspace"]["state"] == "team";
    ana.until(&workspace, shared).await;
    let at = main(&workspace);
    let input = json!({ "name": "Payments", "main_of": workspace });
    ana.ok("register.create", input).await;
    ana.element(&at, "Billing").await;
    // A workspace that is no team workspace does not undo the connection.
    let alone = ana.workspace("Alone").await["workspace_id"].clone();
    let connect = json!({ "at": at, "address": REPOSITORY, "offer_in": [alone, workspace] });
    let status = ana.ok("register.connect_folder", connect).await;
    assert!(status["shared"].is_object(), "{status}");
    ana.publish(&at).await;
    let named = ana.settled(&workspace).await;
    let synced = named["team_workspace"]["sync"]["last_synced_at"].clone();
    assert_eq!(
        named["team_workspace"]["register"]["name"], "Payments",
        "{named}"
    );
    assert_eq!(named["team_workspace"]["register_offered"], false);
    ana.ok("team_knowledge.sync_now", json!({ "ws": workspace }))
        .await;
    let sent = |s: &Value| s["team_workspace"]["sync"]["last_synced_at"] != synced;
    ana.until(&workspace, sent).await;

    let opened = ben.ok("team_knowledge.open_workspace", team).await;
    let theirs = opened["workspace_id"].clone();
    let offered = |s: &Value| s["team_workspace"]["register_offered"] == true;
    ben.until(&theirs, offered).await;
    // While the team offers one, showing Architecture makes no other.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-17
    let show = json!({ "workspace_id": theirs, "function": "architecture", "on": true });
    ben.ok("workspaces.set_function", show).await;
    let used = json!({ "workspace_id": theirs });
    let used = ben.ok("register.workspace", used).await;
    assert!(used["main"].is_null(), "{used}");
    let ws = json!({ "ws": theirs });
    let declined = ben.ok("team_knowledge.decline_register", ws.clone()).await;
    assert_eq!(declined["team_workspace"]["register_offered"], false);
    let accepted = ben.ok("team_knowledge.accept_register", ws.clone()).await;
    assert_eq!(accepted["name"], "Payments");
    assert_eq!(ben.names(&main(&theirs)).await, ["Billing"]);

    // Ana stops sharing: the workspace names no register, and nobody is offered one.
    ana.ok("register.stop_sharing", json!({ "at": at })).await;
    let named = ana.settled(&workspace).await;
    assert!(named["team_workspace"]["register"].is_null(), "{named}");
    let none = ana.send("team_knowledge.accept_register", json!({ "ws": workspace }));
    assert_eq!(none.await.unwrap_err().0, "RGS_SHARED_GONE");
}

// Edge case: the program starts where there is no network and a register is shared.
// spec: ordin-desktop/components/RegisterService#RGS-GS-10
#[tokio::test]
async fn the_start_does_not_wait_for_the_network() {
    let host = Host::new("no-network-host").await;
    let ana = Installed::new(&host, "ana-silva").await;
    let at = ana.workspace("Payments").await;
    let connect = json!({ "at": at, "address": REPOSITORY, "offer_in": [] });
    ana.ok("register.connect_folder", connect).await;
    let team = ana.runner.modules.team_knowledge.as_ref().expect("team");
    team.use_test_remotes(Path::new("/nowhere"));
    let register = ana.runner.modules.register.as_ref().expect("register");
    let began = Instant::now();
    let started = register.start(CancellationToken::new());
    started.await.expect("started");
    assert!(began.elapsed() < Duration::from_secs(2));
    let status = ana.ok("register.status", json!({ "at": at })).await;
    assert!(status["shared"].is_object(), "{status}");
}

// Scenarios: Happy path — shared with the workspace and kept in step; Edge cases — paused, sharing was stopped
// spec: ordin-desktop/components/OrdinDesktop#DSK-RG-18
// spec: ordin-desktop/components/OrdinDesktop#DSK-RG-19
// spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-6
// spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-8
#[tokio::test]
async fn the_architecture_of_a_team_workspace_is_kept_in_step() {
    let host = Host::new("own-register-host").await;
    let timing = SyncTiming {
        cycle: Duration::from_secs(1),
        share_after: Duration::from_millis(200),
    };
    let (ana, ben) = tokio::join!(
        Installed::timed(&host, "ana-silva", timing),
        Installed::timed(&host, "ben-okoro", timing)
    );
    let stop = CancellationToken::new();
    for one in [&ana, &ben] {
        tokio::spawn(one.api().keep_architectures_shared(stop.clone()));
    }
    let team = json!({ "url": TEAM, "branch": "main", "path": "", "name": "Payments" });
    let started = ana.ok("team_knowledge.start_workspace", team.clone()).await;
    let workspace = started["workspace_id"].clone();
    // The register is there before the team is.
    let show = json!({ "workspace_id": workspace, "function": "architecture", "on": true });
    ana.ok("workspaces.set_function", show).await;
    let at = main(&workspace);
    ana.element(&at, "Billing").await;
    ana.settled(&workspace).await;
    ana.approve(&workspace).await;

    let named = |s: &Value| s["team_workspace"]["register"]["name"] == "Payments";
    let status = ana.until(&workspace, named).await;
    let place = &status["team_workspace"]["register"]["place"];
    assert_eq!(place["repository"], "acme/team", "{status}");
    assert_eq!(status["team_workspace"]["register_waits"], false);
    // Nobody publishes, and nothing is left to send.
    ana.sent(&at).await;
    ana.ok("team_knowledge.sync_now", json!({ "ws": workspace }))
        .await;

    // Ben is asked about nothing: the architecture comes with the workspace.
    let opened = ben.ok("team_knowledge.open_workspace", team).await;
    let theirs = opened["workspace_id"].clone();
    ben.settled(&theirs).await;
    ben.has(&main(&theirs), &["Billing"]).await;
    ben.ok("team_knowledge.keep_in_step", json!({ "ws": theirs }))
        .await;
    ben.element(&main(&theirs), "Claims").await;
    ana.has(&at, &["Billing", "Claims"]).await;

    // While syncing is paused, what changes here stays here.
    let ws = json!({ "ws": workspace });
    ana.ok("team_knowledge.pause_sync", ws.clone()).await;
    ana.element(&at, "Ledger").await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let register = ana.ok("register.status", json!({ "at": at })).await;
    assert_eq!(register["changes"], 1, "{register}");
    assert_eq!(register["shared"]["in_step"], false, "{register}");
    ana.ok("team_knowledge.resume_sync", ws).await;
    ben.has(&main(&theirs), &["Billing", "Claims", "Ledger"])
        .await;

    // What the person has stopped is not shared again.
    stop.cancel();
    ana.ok("register.stop_sharing", json!({ "at": at })).await;
    ana.api().share_architectures().await;
    let register = ana.ok("register.status", json!({ "at": at })).await;
    assert!(register["shared"].is_null(), "{register}");
    let status = ana.settled(&workspace).await;
    assert_eq!(status["team_workspace"]["register_waits"], false);
}

// Scenarios: Edge case — another workspace uses it; Error path — the repository cannot be reached
// spec: ordin-desktop/components/OrdinDesktop#DSK-RG-18
#[tokio::test]
async fn an_architecture_that_cannot_be_shared_by_itself_is_asked_about() {
    let host = Host::new("asked-register-host").await;
    let ana = Installed::new(&host, "ana-silva").await;
    let team = json!({ "url": TEAM, "branch": "main", "path": "", "name": "Payments" });
    let started = ana.ok("team_knowledge.start_workspace", team).await;
    let workspace = started["workspace_id"].clone();
    ana.settled(&workspace).await;
    ana.approve(&workspace).await;
    let shared = |s: &Value| s["team_workspace"]["state"] == "team";
    ana.until(&workspace, shared).await;
    let show = json!({ "workspace_id": workspace, "function": "architecture", "on": true });
    ana.ok("workspaces.set_function", show).await;
    let at = main(&workspace);
    let waits = |s: Value| s["team_workspace"]["register_waits"].clone();
    let is_shared = || async {
        let status = ana.ok("register.status", json!({ "at": at })).await;
        status["shared"].is_object()
    };
    assert_eq!(waits(ana.settled(&workspace).await), true);

    let used = json!({ "workspace_id": workspace });
    let used = ana.ok("register.workspace", used).await["main"]["id"].clone();
    let beside = ana.ok("workspaces.create", json!({ "name": "Beside" }));
    let beside = beside.await["id"].clone();
    let both = json!({ "workspace_id": beside, "main": used });
    ana.ok("register.set_workspace", both).await;
    assert_eq!(waits(ana.settled(&workspace).await), false);
    ana.api().share_architectures().await;
    assert!(!is_shared().await);

    // Only this workspace uses it again, and there is no network.
    let own = json!({ "name": "Beside", "main_of": beside });
    ana.ok("register.create", own).await;
    assert_eq!(waits(ana.settled(&workspace).await), true);
    let knowledge = ana.runner.modules.team_knowledge.as_ref().expect("team");
    knowledge.use_test_remotes(Path::new("/nowhere"));
    ana.api().share_architectures().await;
    assert!(!is_shared().await);
    assert_eq!(waits(ana.settled(&workspace).await), false);
}
