//! The shared register end to end (RegisterRuntime.md and RegisterService.md *Acceptance Criteria*): the
//! real program on `postgres:18.6`, and the desktops' own Register Service, Approval Service and Server
//! Connector, each over its own SQLite file.
#![cfg(feature = "team-profile")]

#[path = "../../../crates/ordin-remote-api/tests/support/mod.rs"]
mod remote;
mod support;
#[path = "support/team.rs"]
mod team;

use std::sync::Arc;
use std::time::{Duration, Instant};

use ordin_approval::{ApprovalConfig, ApprovalService, PressOrigin};
use ordin_journal::{
    ApplyMode, Datastore, DatastoreConfig, Journal, JournalOptions, MigrationRegistry, SystemClock,
    MIGRATIONS,
};
use ordin_mcp_front::{
    CallVia, ProgressSink, ServerName, ToolCallContext, ToolCaller, ToolFailure, ToolKey,
    ToolOutput,
};
use ordin_register::{
    Choice, ConnectorBatch, ConnectorPicks, DeleteWhat, ElementDetail, ElementInput, FieldChoice,
    Need, Pick, PlanningActor, PlanningDetail, PlanningInput, PublishAsker, PublishOutcome,
    PublishRequest, PullOutcome, Register, RegisterAccess, RegisterError, RegisterService,
    RegisterStatus, RelationInput, ReportAnswer, ReportKey, ReportRequest, SearchRequest,
};
use ordin_server_connector::{ConnectorConfig, ServerConnector};
use ordin_service_api::commands::ConnectServer;
use ordin_types::domain::register::planning::PlanningRecord;
use ordin_types::domain::register::{
    ConnectorName, DraftState, ExtraFieldDecl, Provenance, RegisterAt, SharedRevision,
    TeamFunction, TeamRole, Tier,
};
use ordin_types::domain::runs::ApprovalState;
use ordin_types::wire::approval::{ApprovalContent, ApprovalPress, PressDecision};
use ordin_types::{
    AgentInstanceId, ApprovalId, BackendId, RegisterItemId, RunId, TeamId, ToolRequestId,
    WorkspaceId,
};
use serde_json::{json, Value};
use team::Site;
use tokio_util::sync::CancellationToken;

/// A desktop with the register: paired with the server and connected to its team.
struct Desk {
    /// Every register of the desktop, and the one it works in.
    registers: RegisterService,
    register: Register,
    approvals: Arc<ApprovalService>,
    connector: Arc<ServerConnector>,
    store: Datastore,
    backend: BackendId,
    team: TeamId,
    workspace: WorkspaceId,
    agent: AgentInstanceId,
    stop: CancellationToken,
    dir: std::path::PathBuf,
}

impl Drop for Desk {
    fn drop(&mut self) {
        self.stop.cancel();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Desk {
    async fn paired(site: &Site, name: &str, role: &str) -> Desk {
        let line = site.invite("Platform", role);
        Desk::joined(line, site.team_id("Platform").await, name).await
    }

    /// Paired by its pairing line with a server that has the team `team`.
    async fn joined(line: String, team: TeamId, name: &str) -> Desk {
        let dir = std::env::temp_dir().join(format!("ordin-desk-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Datastore::open(DatastoreConfig::Sqlite {
            path: dir.join("desktop.db"),
            backup_dir: dir.join("backups"),
        })
        .await
        .unwrap();
        let mut registry = MigrationRegistry::new();
        for module in [
            MIGRATIONS,
            ApprovalService::migrations(),
            ServerConnector::migrations(),
            RegisterService::migrations(),
        ] {
            registry.register(module).unwrap();
        }
        registry
            .apply(&store, ApplyMode::ApplyPending)
            .await
            .unwrap();
        let options = JournalOptions {
            automatic_pruning: false,
            prune_interval: Duration::from_secs(86_400),
            clock: Arc::new(SystemClock),
        };
        let journal = Journal::start(store.clone(), options).await.unwrap();
        let approvals = ApprovalService::new(
            store.clone(),
            Arc::new(journal.clone()),
            ApprovalConfig {
                backend: BackendId::new(),
                local_computer_name: name.to_owned(),
                approvers: None,
            },
        )
        .await
        .unwrap();
        let connector = Arc::new(
            ServerConnector::new(
                ConnectorConfig {
                    computer_name: name.to_owned(),
                    client_certificate: None,
                    read_cache_bytes: 1 << 20,
                },
                journal.clone(),
                Arc::new(remote::FakeKeys::default()),
            )
            .unwrap(),
        );
        let stop = CancellationToken::new();
        let (events, mut received) = tokio::sync::mpsc::channel(256);
        connector.start(events, stop.clone()).await.unwrap();
        tokio::spawn(async move { while received.recv().await.is_some() {} });
        let view = connector
            .connect(ConnectServer::PairingLine { line })
            .await
            .expect("pair");
        // The register migration 4 makes of the one before it.
        sqlx::query(
            "INSERT INTO register_registers (id, name, name_key, adopt, created_at) VALUES \
             ('00000000-0000-7000-8000-000000000001', 'My architecture', 'my architecture', 1, '2026-12-01T00:00:00Z')",
        )
        .execute(store.sqlite().unwrap())
        .await
        .unwrap();
        let registers =
            RegisterService::new(journal, approvals.clone(), connector.clone()).unwrap();
        registers.start(stop.clone()).await.unwrap();
        let register = registers.adopted().await.unwrap();
        let workspace = WorkspaceId::new();
        let main = register.id();
        registers.set_workspace(workspace, main).await.unwrap();
        registers.set_enabled_in(workspace, true).await.unwrap();
        let desk = Desk {
            registers,
            register,
            approvals,
            connector,
            store,
            backend: view.backend.expect("a backend"),
            team,
            workspace,
            agent: AgentInstanceId::new(),
            stop,
            dir,
        };
        let deadline = Instant::now() + Duration::from_secs(30);
        while desk.connector.team_servers().await.unwrap().is_empty() {
            assert!(Instant::now() < deadline, "not connected");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        desk
    }

    /// Paired, and the register connected to the team.
    async fn new(site: &Site, name: &str, role: &str) -> Desk {
        let desk = Desk::paired(site, name, role).await;
        let status = desk
            .register
            .connect_team(desk.backend, desk.team)
            .await
            .unwrap();
        assert_eq!(status.team, Some((desk.backend.to_string(), desk.team)));
        desk
    }

    async fn element(&self, id: Option<RegisterItemId>, fields: Value) -> RegisterItemId {
        let fields = fields.as_object().unwrap().clone();
        self.register
            .upsert_element(ElementInput { id, fields }, None, Provenance::Local)
            .await
            .unwrap()
            .element
            .id
    }

    async fn app(&self, name: &str) -> RegisterItemId {
        self.element(None, json!({ "core_type": "application", "name": name }))
            .await
    }

    async fn rename(&self, id: RegisterItemId, name: &str) {
        let fields = json!({ "core_type": "application", "name": name });
        self.element(Some(id), fields).await;
    }

    async fn relate(&self, kind: &str, from: RegisterItemId, to: RegisterItemId) -> RegisterItemId {
        let fields = json!({ "kind": kind, "from": from, "to": to });
        let fields = fields.as_object().unwrap().clone();
        self.register
            .upsert_relation(RelationInput { id: None, fields }, None, Provenance::Local)
            .await
            .unwrap()
            .relation
            .id
    }

    async fn publish(&self, items: Option<Vec<RegisterItemId>>) -> PublishOutcome {
        self.try_publish(items).await.unwrap()
    }

    async fn try_publish(
        &self,
        items: Option<Vec<RegisterItemId>>,
    ) -> Result<PublishOutcome, RegisterError> {
        let request = PublishRequest {
            items,
            message: "Review".into(),
        };
        self.register.publish(request, PublishAsker::Person).await
    }

    async fn pull(&self) -> PullOutcome {
        self.register.pull().await.unwrap()
    }

    async fn get(&self, id: RegisterItemId) -> ElementDetail {
        self.register.get(Tier::Local, id).await.unwrap()
    }

    /// The local name, draft state and base revision of an item.
    async fn now(&self, id: RegisterItemId) -> (String, DraftState, Option<i64>) {
        let element = self.get(id).await.element;
        let meta = element.meta.unwrap();
        (
            element.element.name,
            meta.state,
            meta.base_revision.map(|r| r.0),
        )
    }

    /// Writes a planning record as the person.
    async fn plan(&self, id: Option<RegisterItemId>, fields: Value) -> RegisterItemId {
        let fields = fields.as_object().unwrap().clone();
        self.register
            .upsert_planning(PlanningInput { id, fields }, None, PlanningActor::Person)
            .await
            .unwrap()
            .record
            .id()
    }

    async fn planning(&self, tier: Tier, id: RegisterItemId) -> PlanningDetail {
        self.register.get_planning(tier, id).await.unwrap()
    }

    /// The note, draft state and base revision of a line.
    async fn line(&self, id: RegisterItemId) -> (Option<String>, DraftState, Option<i64>) {
        let out = self.planning(Tier::Local, id).await.record;
        let PlanningRecord::TargetLine(line) = out.record else {
            panic!("a line")
        };
        let meta = out.meta.unwrap();
        (line.note, meta.state, meta.base_revision.map(|r| r.0))
    }

    async fn gap(&self, tier: Tier, target: RegisterItemId) -> ReportAnswer {
        let params = json!({ "target": target }).as_object().unwrap().clone();
        let key = ReportKey::TargetGap;
        self.register
            .report(ReportRequest { tier, key, params })
            .await
            .unwrap()
    }

    async fn stored_state(&self, id: RegisterItemId) -> String {
        sqlx::query_scalar("SELECT state FROM register_items WHERE id = ?")
            .bind(id.to_string())
            .fetch_one(self.store.sqlite().unwrap())
            .await
            .unwrap()
    }

    /// One call of the `register` tool by this desktop's agent.
    async fn tool(&self, arguments: Value) -> Result<ToolOutput, ToolFailure> {
        let key = ToolKey {
            server: ServerName::new("register").unwrap(),
            tool: "register".into(),
        };
        let ctx = ToolCallContext {
            run_id: RunId::new(),
            workspace_id: self.workspace,
            agent_instance_id: self.agent,
            caller: ToolCaller::Agent,
            scope_id: None,
            coding_task_id: None,
            call_id: ToolRequestId::new(),
            correlation_id: "c".into(),
            deadline: Instant::now() + Duration::from_secs(30),
            cancel: CancellationToken::new(),
            progress: ProgressSink::detached(),
            only_needed_parts: false,
            via: CallVia::Harness,
        };
        self.registers
            .tool_provider()
            .call(ctx, &key, arguments)
            .await
    }

    async fn level(&self, level: RegisterAccess) {
        self.registers
            .set_access(self.workspace, self.agent, Some(level))
            .await
            .unwrap();
    }

    /// An agent's publish of everything changed; the card's id.
    async fn agent_publish(&self) -> ApprovalId {
        let answer = self
            .tool(json!({ "action": "publish", "message": "Review by the agent" }))
            .await
            .unwrap()
            .structured
            .unwrap();
        assert_eq!(answer["outcome"], "awaiting_approval", "{answer}");
        serde_json::from_value(answer["approval_id"].clone()).unwrap()
    }

    async fn press(&self, id: ApprovalId, decision: PressDecision) -> Result<(), &'static str> {
        let buttons = self.approvals.get(id).await.unwrap().card.buttons;
        let card_ref = match decision {
            PressDecision::Reject => buttons.reject,
            _ => buttons.approve,
        };
        let press = ApprovalPress { card_ref, decision };
        self.approvals
            .decide(press, PressOrigin::LocalScreen)
            .await
            .map(drop)
            .map_err(|e| e.code())
    }

    async fn request_state(&self, id: ApprovalId) -> String {
        sqlx::query_scalar("SELECT state FROM register_publish_requests WHERE approval_id = ?")
            .bind(id.to_string())
            .fetch_one(self.store.sqlite().unwrap())
            .await
            .unwrap()
    }

    /// Waits until the request behind a card has left `pending` and its changes were settled.
    async fn settled(&self, id: ApprovalId, state: &str) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while self.request_state(id).await != state {
            assert!(
                Instant::now() < deadline,
                "{} is not {state}",
                self.request_state(id).await
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

fn published(revision: i64, items: u32) -> PublishOutcome {
    PublishOutcome::Published {
        revision: SharedRevision(revision),
        items,
    }
}

fn choose(field: &str, choice: Choice) -> FieldChoice {
    FieldChoice {
        field: field.into(),
        choice,
    }
}

// Exit criterion: `setup functions off register` answers TSRV_FUNCTION_OFF through the real program.
// spec: ordin-desktop/components/RegisterRuntime#register_shared.read
#[tokio::test(flavor = "multi_thread")]
async fn the_register_function_switched_off_through_the_program() {
    let mut site = Site::new().await;
    site.setup(&["profile", "team"]);
    site.listen();
    site.setup(&["team", "create", "Platform"]);
    site.setup(&["functions", "off", "register"]);
    site.start();
    let desk = Desk::new(&site, "ANA-MBP", "member").await;
    let app = desk.app("Billing").await;
    let code = |r: Result<PublishOutcome, RegisterError>| r.unwrap_err().code();
    assert_eq!(code(desk.try_publish(None).await), "TSRV_FUNCTION_OFF");
    assert_eq!(
        desk.register.pull().await.unwrap_err().code(),
        "TSRV_FUNCTION_OFF"
    );
    let mut search = SearchRequest::all(Tier::Shared);
    search.limit = 10;
    let read = desk.register.search(search).await;
    assert_eq!(read.unwrap_err().code(), "TSRV_FUNCTION_OFF");
    // Nothing local changed.
    assert_eq!(
        desk.now(app).await,
        ("Billing".into(), DraftState::New, None)
    );

    site.stop();
    site.setup(&["functions", "on", "register"]);
    site.start();
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        match desk.try_publish(None).await {
            Ok(outcome) => break assert_eq!(outcome, published(1, 1)),
            Err(error) => assert!(Instant::now() < deadline, "{error:?}"),
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// Every paired desktop joins a second team as well.
async fn joined_too(site: &Site, name: &str) {
    let team = site.team_id(name).await;
    let mut conn = <sqlx::PgConnection as sqlx::Connection>::connect(&site.url)
        .await
        .unwrap();
    sqlx::query("INSERT INTO team_core.memberships (team_id, desktop_pairing_id, role, display_name, joined_at) SELECT $1, desktop_pairing_id, role, display_name, joined_at FROM team_core.memberships")
        .bind(team.0)
        .execute(&mut conn)
        .await
        .unwrap();
    // The connector asks for the teams again when an event names a team it does not know.
    let other = team::Member::paired(&site.invite(name, "member")).await;
    other.publish(team, "a page").await;
}

/// Connects a register to a team its desktop has just joined.
async fn connected(register: &Register, backend: BackendId, team: TeamId) -> RegisterStatus {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match register.connect_team(backend, team).await {
            Ok(status) => break status,
            Err(error) => assert!(Instant::now() < deadline, "{error:?}"),
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// The names of the elements the server holds for a team.
async fn held_for(site: &Site, team: TeamId) -> Vec<String> {
    let mut conn = <sqlx::PgConnection as sqlx::Connection>::connect(&site.url)
        .await
        .unwrap();
    sqlx::query_scalar(
        "SELECT body->>'name' FROM register_runtime.items WHERE team_id = $1 AND NOT deleted ORDER BY 1",
    )
    .bind(team.0)
    .fetch_all(&mut conn)
    .await
    .unwrap()
}

// Scenario: Happy path — two teams
// Scenario: Error path — a team that is taken
// spec: ordin-desktop/components/RegisterService#RGS-NR-7
// spec: ordin-desktop/components/RegisterService#RGS_TEAM_TAKEN
#[tokio::test(flavor = "multi_thread")]
async fn two_registers_are_shared_with_two_teams() {
    let site = Site::started(&["Platform", "Data"]).await;
    let mut ana = Desk::new(&site, "ANA-MBP", "member").await;
    let ben = Desk::new(&site, "BEN-MBP", "member").await;
    let (north, south) = (ana.team, site.team_id("Data").await);
    let workspace_id = WorkspaceId::new();
    let made = ana.registers.create("Second".into(), Some(workspace_id));
    made.await.unwrap();
    let at = RegisterAt::Main { workspace_id };
    let second = ana.registers.at(at, Need::Change).await.unwrap();
    let first = std::mem::replace(&mut ana.register, second.clone());

    // A team is one register's: the refusal leaves the second one as it was.
    ana.app("Payments").await;
    let before = format!("{:?}", second.status().await.unwrap());
    let taken = second.connect_team(ana.backend, north).await.unwrap_err();
    assert_eq!(taken.code(), "RGS_TEAM_TAKEN");
    assert_eq!(format!("{:?}", second.status().await.unwrap()), before);

    joined_too(&site, "Data").await;
    connected(&second, ana.backend, south).await;
    let taken = second.connect_team(ana.backend, north).await.unwrap_err();
    assert_eq!(taken.code(), "RGS_TEAM_TAKEN");
    let team = second.status().await.unwrap().team;
    assert_eq!(team, Some((ana.backend.to_string(), south)));

    // What each register publishes reaches its own team only.
    ana.register = first.clone();
    ana.app("Billing").await;
    ana.publish(None).await;
    assert_eq!(held_for(&site, north).await, ["Billing"]);
    assert!(held_for(&site, south).await.is_empty());
    ana.register = second.clone();
    ana.publish(None).await;
    assert_eq!(held_for(&site, north).await, ["Billing"]);
    assert_eq!(held_for(&site, south).await, ["Payments"]);

    // An agent's card names the register of its workspace, and is carried out on that one alone.
    ana.app("Cards").await;
    let before = std::mem::replace(&mut ana.workspace, workspace_id);
    ana.registers
        .set_enabled_in(workspace_id, true)
        .await
        .unwrap();
    let top = RegisterAccess::ReadEditAndAskToPublish;
    ana.level(top).await;
    let card = ana.agent_publish().await;
    let shown = ana.approvals.get(card).await.unwrap().card;
    assert!(
        shown.changes.contains("1 changes of \"Second\""),
        "{shown:?}"
    );
    ana.press(card, PressDecision::Approve).await.unwrap();
    ana.settled(card, "sent").await;
    assert_eq!(held_for(&site, north).await, ["Billing"]);
    assert_eq!(held_for(&site, south).await, ["Cards", "Payments"]);

    // Switched off in its workspace, a waiting card is withdrawn, and the card of another workspace waits. One
    // whose withdrawal failed sends nothing when it is approved.
    // spec: ordin-desktop/components/RegisterService#RGS-SW-6
    ana.app("Loans").await;
    let withdrawn = ana.agent_publish().await;
    let id = second.id();
    ana.registers.set_workspace(before, id).await.unwrap();
    ana.workspace = before;
    ana.level(top).await;
    let others = ana.agent_publish().await;
    ana.workspace = workspace_id;
    let switch = |on| ana.registers.set_enabled_in(workspace_id, on);
    switch(false).await.unwrap();
    ana.settled(withdrawn, "withdrawn").await;
    ana.settled(others, "pending").await;
    assert!(ana.press(withdrawn, PressDecision::Approve).await.is_err());
    switch(true).await.unwrap();
    let kept = ana.agent_publish().await;
    let pool = ana.store.sqlite().unwrap();
    sqlx::query("CREATE TRIGGER fails BEFORE UPDATE ON register_publish_requests BEGIN SELECT RAISE(ABORT, 'no'); END")
        .execute(pool)
        .await
        .unwrap();
    let refused = switch(false).await.unwrap_err();
    assert_eq!(refused.code(), "RGS_STORE");
    sqlx::query("DROP TRIGGER fails")
        .execute(pool)
        .await
        .unwrap();
    ana.press(kept, PressDecision::Approve).await.unwrap();
    ana.settled(kept, "withdrawn").await;
    assert_eq!(held_for(&site, south).await, ["Cards", "Payments"]);
    switch(true).await.unwrap();

    // A newer revision, a pull and a read of the shared tier are for the one register of the team.
    ben.app("Invoices").await;
    ben.publish(None).await;
    ana.registers.team_revision(ana.backend, north, 2).await;
    let newer = |status: RegisterStatus| status.newer_revision;
    assert_eq!(
        newer(first.status().await.unwrap()),
        Some(SharedRevision(2))
    );
    assert_eq!(newer(second.status().await.unwrap()), None);
    assert_eq!(second.pull().await.unwrap().updated, 0);
    assert_eq!(first.pull().await.unwrap().updated, 1);
    for (register, names) in [(&first, 2), (&second, 2)] {
        let shared = register.search(SearchRequest::all(Tier::Shared)).await;
        assert_eq!(shared.unwrap().items.len(), names);
    }
}

/// Connecting, publishing and pulling one register leaves another that holds the same ids as it was.
// spec: ordin-desktop/components/RegisterService#RGS-NR-2
#[tokio::test(flavor = "multi_thread")]
async fn a_team_reaches_only_the_register_connected_to_it() {
    let site = Site::started(&["Platform"]).await;
    let mut ana = Desk::paired(&site, "ANA-MBP", "owner").await;
    let ben = Desk::new(&site, "BEN-PC", "member").await;
    let (a, b) = (ana.app("Billing").await, ana.app("Payments").await);
    ana.relate("depends_on", a, b).await;
    let date = json!({ "kind": "target", "name": "Stage", "date": "2028-12-31" });
    let target = ana.plan(None, date).await;

    // A second register, with the same content under the same ids.
    let workspace_id = WorkspaceId::new();
    for sql in [
        "INSERT INTO register_registers (id, name, name_key, created_at) VALUES ('00000000-0000-7000-8000-000000000002', ?1, ?1, '')",
        "INSERT INTO register_workspaces (workspace_id, register_id, role) VALUES (?1, '00000000-0000-7000-8000-000000000002', 'main')",
    ] {
        let done = sqlx::query(sql).bind(workspace_id.to_string());
        done.execute(ana.store.sqlite().unwrap()).await.unwrap();
    }
    let at = RegisterAt::Main { workspace_id };
    let other = ana.registers.at(at, Need::Change).await.unwrap();
    let file = ana.register.export_file().await.unwrap().bytes;
    let preview = other.read_import(file).await.unwrap();
    other.apply_import(preview.import_id, true).await.unwrap();
    let state = |register: Register| async move {
        let mut seen = vec![format!("{:?}", register.status().await.unwrap())];
        for id in [a, b] {
            seen.push(format!(
                "{:?}",
                register.get(Tier::Local, id).await.unwrap()
            ));
        }
        seen.push(format!(
            "{:?}",
            register.get_planning(Tier::Local, target).await
        ));
        seen
    };
    let before = state(other.clone()).await;

    ana.register
        .connect_team(ana.backend, ana.team)
        .await
        .unwrap();
    assert_eq!(ana.publish(None).await, published(1, 4));
    ben.pull().await;
    ben.rename(a, "Billing 2").await;
    ben.publish(None).await;
    ana.registers.team_revision(ana.backend, ana.team, 2).await;
    let newer = ana.register.status().await.unwrap().newer_revision;
    assert_eq!(newer, Some(SharedRevision(2)));
    assert_eq!(ana.pull().await.updated, 1);
    assert_eq!(ana.now(a).await.0, "Billing 2");
    assert_eq!(state(other.clone()).await, before);

    // The second register has no team of its own.
    ana.register = other;
    assert_eq!(
        ana.register.pull().await.unwrap_err().code(),
        "RGS_NOT_CONNECTED"
    );
    assert_eq!(
        ana.try_publish(None).await.unwrap_err().code(),
        "RGS_NOT_CONNECTED"
    );
}

// Scenario: Draft states through a publish, an edit, a pull and a deletion; and where each value came from.
// spec: ordin-desktop/components/RegisterRuntime#register_shared.publish
#[tokio::test(flavor = "multi_thread")]
async fn draft_states_through_publish_edit_pull_and_delete() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "owner").await;
    let ben = Desk::new(&site, "BEN-PC", "member").await;
    let (a, b) = (ana.app("Billing").await, ana.app("Payments").await);
    let link = ana.relate("depends_on", a, b).await;
    assert_eq!(ana.publish(None).await, published(1, 3));
    assert_eq!(
        ana.now(a).await,
        ("Billing".into(), DraftState::Clean, Some(1))
    );
    assert_eq!(ana.register.status().await.unwrap().changes, 0);
    // Nothing is left to publish.
    assert_eq!(
        ana.try_publish(None).await.unwrap_err().code(),
        "RGS_STATE_TRANSITION"
    );

    let pulled = ben.pull().await;
    assert_eq!((pulled.updated, pulled.new_conflicts), (3, 0));
    let detail = ben.get(a).await;
    assert_eq!(detail.element.element.provenance, Provenance::Shared);
    assert_eq!(detail.relations[0].relation.id, link);
    let status = ben.register.status().await.unwrap();
    assert_eq!(status.shared_revision, Some(SharedRevision(1)));
    assert!(status.last_pull.is_some());
    // The same revision again changes nothing.
    assert_eq!(ben.pull().await.updated, 0);

    ben.rename(a, "Billing 2").await;
    assert_eq!(
        ben.now(a).await,
        ("Billing 2".into(), DraftState::Edited, Some(1))
    );
    assert_eq!(
        ben.get(a).await.element.element.provenance,
        Provenance::Local
    );
    assert_eq!(ben.publish(Some(vec![a])).await, published(2, 1));
    // The publisher's own change comes back as nothing new.
    let own = ben.pull().await;
    assert_eq!((own.updated, own.revision), (0, SharedRevision(2)));
    assert_eq!(ana.pull().await.updated, 1);
    assert_eq!(
        ana.now(a).await,
        ("Billing 2".into(), DraftState::Clean, Some(2))
    );

    ana.register.delete(b).await.unwrap();
    assert_eq!(ana.stored_state(b).await, "deleted");
    // The relation goes with its element, though only the element was chosen.
    assert_eq!(ana.publish(Some(vec![b])).await, published(3, 2));
    assert_eq!(ana.stored_state(b).await, "removed");
    assert_eq!(ana.stored_state(link).await, "removed");
    ben.pull().await;
    assert_eq!(ben.stored_state(b).await, "removed");
    assert!(ben.get(a).await.relations.is_empty());

    // The shared tier's reads, through the service, name the tier and the revision.
    let shared = ben.register.get(Tier::Shared, a).await.unwrap().element;
    assert_eq!(
        (shared.tier, shared.revision),
        (Tier::Shared, Some(SharedRevision(2)))
    );
    let report = ReportRequest {
        tier: Tier::Shared,
        key: ReportKey::Inventory,
        params: Default::default(),
    };
    let report = ben.register.report(report).await.unwrap();
    assert_eq!(
        (report.tier, report.revision),
        (Tier::Shared, Some(SharedRevision(3)))
    );
    let gone = ben.register.history(Tier::Shared, b, None, None).await;
    assert_eq!(gone.unwrap_err().code(), "RRT_NOT_FOUND");
}

// Exit criterion: a stale base refuses the whole change set, and both items keep their draft states.
// spec: ordin-desktop/components/RegisterRuntime#RRT_STALE_BASE
#[tokio::test(flavor = "multi_thread")]
async fn a_stale_base_refuses_the_whole_publish() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "member").await;
    let ben = Desk::new(&site, "BEN-PC", "member").await;
    let e = ana.app("E").await;
    ana.publish(None).await;
    ben.pull().await;
    ben.rename(e, "E by Ben").await;
    assert_eq!(ben.publish(None).await, published(2, 1));

    ana.rename(e, "E by Ana").await;
    let f = ana.app("F").await;
    let refused = PublishOutcome::Refused {
        conflicts: vec![e],
        problems: vec![],
    };
    assert_eq!(ana.publish(None).await, refused);
    assert_eq!(
        ana.now(e).await,
        ("E by Ana".into(), DraftState::Edited, Some(1))
    );
    assert_eq!(ana.now(f).await, ("F".into(), DraftState::New, None));
    ben.pull().await;
    let unknown = ben.register.get(Tier::Shared, f).await;
    assert_eq!(unknown.unwrap_err().code(), "RRT_NOT_FOUND");
}

// Exit criterion: a pull never discards a local edit or a local deletion; and the conflict is resolved
// field by field.
// spec: ordin-desktop/components/RegisterRuntime#register_shared.pull
#[tokio::test(flavor = "multi_thread")]
async fn a_pull_never_discards_a_local_edit() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "member").await;
    let ben = Desk::new(&site, "BEN-PC", "member").await;
    let app = |name: &str, description: &str| json!({ "core_type": "application", "name": name, "description": description });
    let edited = ana.element(None, app("Edited", "one")).await;
    let deleted = ana.app("Deleted").await;
    let dropped = ana.app("Dropped").await;
    let kept = ana.app("Kept").await;
    let link = ana.relate("depends_on", deleted, kept).await;
    ana.publish(None).await;
    ben.pull().await;

    ben.element(Some(edited), app("Edited by Ben", "two")).await;
    ben.rename(deleted, "Deleted, changed by Ben").await;
    ben.register.delete(dropped).await.unwrap();
    ben.rename(kept, "Kept by Ben").await;
    assert_eq!(ben.publish(None).await, published(2, 4));

    ana.element(Some(edited), app("Edited by Ana", "three"))
        .await;
    ana.register.delete(deleted).await.unwrap();
    ana.rename(dropped, "Dropped, changed by Ana").await;
    let pulled = ana.pull().await;
    assert_eq!((pulled.updated, pulled.new_conflicts), (1, 3));
    let conflicting = DraftState::Conflicting;
    assert_eq!(
        ana.now(edited).await,
        ("Edited by Ana".into(), conflicting, Some(1))
    );
    assert_eq!(
        ana.now(deleted).await,
        ("Deleted".into(), conflicting, Some(1))
    );
    assert_eq!(
        ana.now(dropped).await,
        ("Dropped, changed by Ana".into(), conflicting, Some(1))
    );
    assert_eq!(
        ana.now(kept).await,
        ("Kept by Ben".into(), DraftState::Clean, Some(2))
    );
    // Pulling again counts no conflict twice and changes nothing.
    assert_eq!(ana.pull().await.new_conflicts, 0);

    let status = ana.register.status().await.unwrap();
    assert_eq!((status.conflicts, status.changes), (3, 1), "{status:?}");
    let refused = ana.try_publish(None).await.unwrap_err();
    assert_eq!(refused.code(), "RGS_CONFLICTS_UNRESOLVED");

    // The other side comes with the item, with the fields that need a choice.
    let conflict = ana.get(edited).await.conflict.unwrap();
    assert_eq!(conflict.fields, ["description", "name"]);
    assert_eq!(conflict.theirs["name"], "Edited by Ben");
    assert_eq!(conflict.theirs_revision, Some(SharedRevision(2)));
    let one = vec![choose("name", Choice::KeepMine)];
    let refused = ana.register.resolve(edited, one).await.unwrap_err();
    assert_eq!(refused.code(), "RGS_RESOLVE_INCOMPLETE");
    let both = vec![
        choose("name", Choice::TakeTheirs),
        choose(
            "description",
            Choice::Edit {
                value: json!("both"),
            },
        ),
    ];
    let resolved = ana.register.resolve(edited, both).await.unwrap().element;
    assert_eq!(
        (resolved.name.as_str(), resolved.description.as_str()),
        ("Edited by Ben", "both")
    );
    assert_eq!(ana.now(edited).await.1, DraftState::Edited);

    // The item someone else deleted: its one choice is the deletion.
    let conflict = ana.get(dropped).await.conflict.unwrap();
    assert_eq!(
        (conflict.theirs, conflict.fields),
        (Value::Null, vec!["deleted".to_owned()])
    );
    let keep = vec![choose("deleted", Choice::KeepMine)];
    ana.register.resolve(dropped, keep).await.unwrap();
    let take = vec![choose("name", Choice::TakeTheirs)];
    ana.register.resolve(deleted, take).await.unwrap();
    assert_eq!(ana.stored_state(link).await, "deleted");

    assert_eq!(ana.publish(None).await, published(3, 4));
    ben.pull().await;
    assert_eq!(ben.get(edited).await.element.element.description, "both");
    assert_eq!(ben.now(dropped).await.0, "Dropped, changed by Ana");
    assert_eq!(ben.now(deleted).await.0, "Deleted, changed by Ben");
    assert_eq!(ben.stored_state(link).await, "removed");
}

/// A relation in conflict, and the choice to accept a deletion.
#[tokio::test(flavor = "multi_thread")]
async fn a_relation_and_a_deletion_are_resolved_too() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "member").await;
    let ben = Desk::new(&site, "BEN-PC", "member").await;
    let (a, b) = (ana.app("A").await, ana.app("B").await);
    let gone = ana.app("Gone").await;
    let link = ana.relate("depends_on", a, b).await;
    ana.publish(None).await;
    ben.pull().await;
    let describe = |desk: &Desk, text: &str| {
        let fields = json!({ "kind": "depends_on", "from": a, "to": b, "description": text });
        let input = RelationInput {
            id: Some(link),
            fields: fields.as_object().unwrap().clone(),
        };
        let register = desk.register.clone();
        async move {
            register
                .upsert_relation(input, None, Provenance::Local)
                .await
        }
    };
    describe(&ben, "nightly").await.unwrap();
    ben.register.delete(gone).await.unwrap();
    ben.publish(None).await;
    describe(&ana, "hourly").await.unwrap();
    ana.rename(gone, "Gone?").await;
    assert_eq!(ana.pull().await.new_conflicts, 2);

    // The element the relation starts from is found by the state of its relation.
    let mut conflicting = SearchRequest::all(Tier::Local);
    conflicting.states = vec![DraftState::Conflicting];
    let mut found: Vec<RegisterItemId> = ana
        .register
        .search(conflicting)
        .await
        .unwrap()
        .items
        .iter()
        .map(|i| i.element.id)
        .collect();
    found.sort();
    let mut want = vec![a, gone];
    want.sort();
    assert_eq!(found, want);
    let relation = &ana.get(a).await.relations[0];
    assert_eq!(relation.conflict.as_ref().unwrap().fields, ["description"]);

    let mine = vec![choose("description", Choice::KeepMine)];
    let answered = ana.register.resolve(link, mine).await.unwrap();
    assert_eq!(answered.element.id, a);
    let accept = vec![choose("deleted", Choice::TakeTheirs)];
    ana.register.resolve(gone, accept).await.unwrap();
    assert_eq!(ana.stored_state(gone).await, "removed");
    assert_eq!(ana.publish(None).await, published(3, 1));
}

/// Two desktops declare the same field; the element that uses it brings its declaration along.
#[tokio::test(flavor = "multi_thread")]
async fn a_declared_field_travels_and_two_declarations_conflict() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "member").await;
    let ben = Desk::new(&site, "BEN-PC", "member").await;
    let decl = |label: &str| -> ExtraFieldDecl {
        serde_json::from_value(json!({
            "core_type": "application", "key": "seats", "label": label, "kind": "number", "enum_values": []
        }))
        .unwrap()
    };
    ana.register.declare_field(decl("Seats")).await.unwrap();
    let seats = json!({ "core_type": "application", "name": "A", "extra": { "seats": { "kind": "number", "value": 5 } } });
    let a = ana.element(None, seats).await;
    assert_eq!(ana.publish(Some(vec![a])).await, published(1, 2));

    ben.register.declare_field(decl("Users")).await.unwrap();
    let pulled = ben.pull().await;
    assert_eq!((pulled.updated, pulled.new_conflicts), (1, 1));
    assert_eq!(ben.register.declarations().await.unwrap(), [decl("Users")]);
    assert_eq!(ben.get(a).await.element.element.extra.len(), 1);
    // Declaring the field again settles it.
    ben.register
        .declare_field(decl("Seats in use"))
        .await
        .unwrap();
    assert_eq!(ben.publish(None).await, published(2, 1));
    ana.pull().await;
    assert_eq!(
        ana.register.declarations().await.unwrap(),
        [decl("Seats in use")]
    );
}

/// More than one page of changes, where a relation arrives a page before its ends.
#[tokio::test(flavor = "multi_thread")]
async fn a_relation_waits_for_an_end_on_a_later_page() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "member").await;
    let (a, b) = (ana.app("A").await, ana.app("B").await);
    let link = ana.relate("depends_on", a, b).await;
    ana.publish(None).await;
    for n in 0..510 {
        ana.app(&format!("N{n}")).await;
    }
    assert_eq!(ana.publish(None).await, published(2, 510));
    ana.rename(a, "A last").await;
    assert_eq!(ana.publish(None).await, published(3, 1));

    let ben = Desk::new(&site, "BEN-PC", "reader").await;
    let pulled = ben.pull().await;
    assert_eq!((pulled.updated, pulled.revision), (513, SharedRevision(3)));
    assert_eq!(ben.get(a).await.relations[0].relation.id, link);
    let status = ben.register.status().await.unwrap();
    assert_eq!(
        (status.changes, status.shared_revision),
        (0, Some(SharedRevision(3)))
    );

    // A reader edits and does not publish.
    ben.rename(b, "B by Ben").await;
    assert_eq!(
        ben.try_publish(None).await.unwrap_err().code(),
        "RGS_ROLE_REFUSED"
    );
}

/// The server accepted the publish and its answer was lost: the next pull settles the item.
#[tokio::test(flavor = "multi_thread")]
async fn a_publish_whose_answer_was_lost_is_no_conflict() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "member").await;
    let a = ana.app("A").await;
    ana.publish(None).await;
    ana.rename(a, "A2").await;
    let pool = ana.store.sqlite().unwrap();
    ana.publish(None).await;
    sqlx::query("UPDATE register_items SET state = 'edited', base_revision = 1")
        .execute(pool)
        .await
        .unwrap();
    let pulled = ana.pull().await;
    assert_eq!((pulled.updated, pulled.new_conflicts), (1, 0));
    assert_eq!(ana.now(a).await, ("A2".into(), DraftState::Clean, Some(2)));
}

// Scenario: An agent's publish waits for the card; exit criterion: the card is used once.
// spec: ordin-desktop/components/RegisterService#register_publish_requests
#[tokio::test(flavor = "multi_thread")]
async fn an_agents_publish_card_is_used_once() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "member").await;
    let (a, b) = (ana.app("Billing").await, ana.app("Old").await);
    ana.publish(None).await;
    ana.level(RegisterAccess::ReadEditAndAskToPublish).await;
    ana.rename(a, "Billing 2").await;
    ana.register.delete(b).await.unwrap();
    let c = ana.app("New one").await;

    let id = ana.agent_publish().await;
    assert_eq!(ana.request_state(id).await, "pending");
    assert_eq!(
        ana.now(a).await.1,
        DraftState::Edited,
        "nothing is sent before the person decides"
    );
    let card = ana.approvals.get(id).await.unwrap().card;
    assert_eq!(card.where_line, "The register of Platform");
    let Some(ApprovalContent::Message { text, .. }) = &card.content else {
        panic!("{card:?}")
    };
    for line in [
        "Changed: Billing 2",
        "name: Billing -> Billing 2",
        "Deleted: Old",
        "New: New one",
    ] {
        assert!(text.contains(line), "{line} in {text}");
    }

    ana.press(id, PressDecision::Approve).await.unwrap();
    ana.settled(id, "sent").await;
    let deadline = Instant::now() + Duration::from_secs(10);
    while ana.now(c).await.1 != DraftState::Clean {
        assert!(Instant::now() < deadline, "not published");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(
        ana.now(a).await,
        ("Billing 2".into(), DraftState::Clean, Some(2))
    );

    // The same card again publishes nothing, whatever changed since.
    ana.rename(a, "Billing 3").await;
    assert!(ana.press(id, PressDecision::Approve).await.is_err());
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        ana.now(a).await,
        ("Billing 3".into(), DraftState::Edited, Some(2))
    );
    let shared = ana.register.get(Tier::Shared, a).await.unwrap().element;
    assert_eq!(shared.element.name, "Billing 2");
}

/// An agent on a second desktop changes one field of an element the first one published; the first pulls it
/// and finds every other field as it was.
// spec: ordin-desktop/components/RegisterService#RGS-PU-1
#[tokio::test(flavor = "multi_thread")]
async fn an_agents_change_to_one_field_reaches_a_teammate_whole() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "member").await;
    let ben = Desk::new(&site, "BEN-PC", "member").await;
    let app = ana
        .element(
            None,
            json!({
                "core_type": "application", "name": "Payroll", "description": "old", "tags": ["payroll"],
                "lifecycle": [{"phase": "active", "start": "2026-01-01"}], "owner_note": "Finance",
                "criticality": "high", "business_fit": "adequate", "fit_assessed_on": "2026-12-01"
            }),
        )
        .await;
    ana.publish(None).await;
    let before = ana.get(app).await.element.element;
    ben.pull().await;

    ben.level(RegisterAccess::ReadEditAndAskToPublish).await;
    ben.tool(json!({ "action": "upsert", "element": { "id": app, "description": "new" } }))
        .await
        .unwrap();
    let card = ben.agent_publish().await;
    ben.press(card, PressDecision::Approve).await.unwrap();
    ben.settled(card, "sent").await;
    let deadline = Instant::now() + Duration::from_secs(10);
    while ben.now(app).await.1 != DraftState::Clean {
        assert!(Instant::now() < deadline, "not published");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    ana.pull().await;
    let mut after = serde_json::to_value(ana.get(app).await.element.element).unwrap();
    let mut expected = serde_json::to_value(before).unwrap();
    expected["description"] = json!("new");
    for side in [&mut after, &mut expected] {
        side.as_object_mut().unwrap().remove("provenance");
    }
    assert_eq!(after, expected);
}

/// A local write between the card and the decision withdraws the card; a rejected one sends nothing.
#[tokio::test(flavor = "multi_thread")]
async fn an_edit_withdraws_an_agents_card_and_a_rejection_sends_nothing() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "member").await;
    ana.level(RegisterAccess::ReadEditAndAskToPublish).await;
    let a = ana.app("Billing").await;
    let first = ana.agent_publish().await;
    ana.rename(a, "Billing 2").await;
    assert_eq!(ana.request_state(first).await, "withdrawn");
    assert_ne!(
        ana.approvals.get(first).await.unwrap().state,
        ApprovalState::Pending
    );
    assert!(ana.press(first, PressDecision::Approve).await.is_err());

    let second = ana.agent_publish().await;
    ana.press(second, PressDecision::Reject).await.unwrap();
    ana.settled(second, "rejected").await;
    assert_eq!(
        ana.now(a).await,
        ("Billing 2".into(), DraftState::New, None)
    );
    let empty = ana.register.get(Tier::Shared, a).await;
    assert_eq!(empty.unwrap_err().code(), "RRT_NOT_FOUND");
}

/// A card that waits is withdrawn when the workspace it was asked from takes another register, and when
/// its register is deleted; the team's register stays as it is.
// spec: ordin-desktop/components/RegisterService#RGS-OR-2
// spec: ordin-desktop/components/RegisterService#RGS-NR-4
#[tokio::test(flavor = "multi_thread")]
async fn a_card_goes_with_the_choice_or_the_register_it_was_asked_for() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "member").await;
    let ben = Desk::new(&site, "BEN-PC", "member").await;
    ana.level(RegisterAccess::ReadEditAndAskToPublish).await;
    let a = ana.app("Billing").await;
    ana.publish(None).await;
    ana.rename(a, "Billing 2").await;
    let first = ana.register.id();
    let second = ana.registers.create("Second".into(), None).await.unwrap();
    let set = |workspace_id, main| ana.registers.set_workspace(workspace_id, main);
    set(ana.workspace, first).await.unwrap();
    let other = WorkspaceId::new();
    set(other, first).await.unwrap();

    let card = ana.agent_publish().await;
    set(ana.workspace, first).await.unwrap();
    set(other, second.id).await.unwrap();
    assert_eq!(ana.request_state(card).await, "pending");
    set(ana.workspace, second.id).await.unwrap();
    assert_eq!(ana.request_state(card).await, "withdrawn");
    assert!(ana.press(card, PressDecision::Approve).await.is_err());

    set(ana.workspace, first).await.unwrap();
    let card = ana.agent_publish().await;
    let contents = ana.registers.contents(first).await.unwrap();
    assert_eq!((contents.elements, contents.unpublished), (1, 1));
    let deleted = ana.registers.delete_register(first, contents).await;
    deleted.unwrap();
    assert_eq!(ana.request_state(card).await, "withdrawn");
    assert!(ana.press(card, PressDecision::Approve).await.is_err());
    ben.pull().await;
    assert_eq!(ben.now(a).await.0, "Billing");
}

// Scenario Outline: the permissions of `pull` and `publish` with a connected team.
#[tokio::test(flavor = "multi_thread")]
async fn an_agent_pulls_and_asks_to_publish_by_its_level() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "member").await;
    ana.app("Billing").await;
    let pull = json!({ "action": "pull" });
    let publish = json!({ "action": "publish", "message": "m" });
    for (level, may_pull, may_publish) in [
        (RegisterAccess::Read, false, false),
        (RegisterAccess::ReadAndEdit, true, false),
        (RegisterAccess::ReadEditAndAskToPublish, true, true),
    ] {
        ana.level(level).await;
        for (arguments, may) in [(&pull, may_pull), (&publish, may_publish)] {
            match ana.tool(arguments.clone()).await {
                Ok(_) => assert!(may, "{level:?} {arguments}"),
                Err(failure) => {
                    assert!(!may, "{level:?} {arguments}: {failure:?}");
                    assert_eq!(failure.code, "RGS_PERMISSION");
                }
            }
        }
    }
    let empty = json!({ "action": "publish", "message": "" });
    assert_eq!(
        ana.tool(empty).await.unwrap_err().code,
        "RGS_FILTER_OPERATOR"
    );
}

// Exit criterion (FU-004): an import over a clean and an edited item, and the person's choice.
// spec: ordin-desktop/components/RegisterService#RGS-CI-4
// spec: ordin-desktop/components/RegisterService#RGS-CI-8
#[tokio::test(flavor = "multi_thread")]
async fn an_import_changes_clean_items_and_leaves_edited_ones_to_the_person() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "member").await;
    let row = |id: &str, name: &str| json!({ "external_id": id, "item": { "element": { "core_type": "application", "supplied": { "name": name }, "parent": "no" } } });
    let read = |rows: Vec<Value>| {
        let register = ana.register.clone();
        let batch = json!({ "connector": "fixture", "scope": "main", "rows": rows,
            "covers": { "elements": [], "relations": [] } });
        let batch: ConnectorBatch = serde_json::from_value(batch).unwrap();
        async move { register.read_change_set(batch).await.unwrap() }
    };
    let first = read(vec![row("clean", "Clean"), row("edited", "Edited")]).await;
    let picks = ConnectorPicks::default();
    let done = ana.register.apply_change_set(first.import_id, picks).await;
    assert_eq!(done.unwrap().added, 2);
    ana.publish(None).await;
    let mut ids = std::collections::HashMap::new();
    for item in ana
        .register
        .search(SearchRequest::all(Tier::Local))
        .await
        .unwrap()
        .items
    {
        ids.insert(item.element.name.clone(), item.element.id);
    }
    let (clean, edited) = (ids["Clean"], ids["Edited"]);
    assert_eq!(ana.now(clean).await.1, DraftState::Clean);
    ana.rename(edited, "Edited here").await;

    let rows = vec![
        row("clean", "Clean, imported"),
        row("edited", "Edited, imported"),
        row("fresh", "Fresh"),
        row("odd", ""),
    ];
    let preview = read(rows).await;
    assert_eq!((preview.added, preview.changed), (1, 1));
    assert_eq!(preview.conflicts_total, 1);
    assert_eq!(preview.conflicts[0].id, edited);
    assert_eq!(preview.refused_total, 1);
    assert_eq!(preview.refused[0].external_id, "odd");
    // Until it is applied, everything is as it was.
    assert_eq!(ana.now(clean).await.0, "Clean");

    let picks = ConnectorPicks {
        take_theirs: Pick::These(vec![(edited, "name".into())]),
        ..Default::default()
    };
    let done = ana
        .register
        .apply_change_set(preview.import_id, picks)
        .await;
    assert_eq!(done.unwrap().changed, 2);
    let taken = ana.get(clean).await.element;
    let name = ConnectorName::try_from("fixture".to_owned()).unwrap();
    assert_eq!(taken.element.provenance, Provenance::Connector { name });
    // Both are to be published, like any other change.
    for (id, name) in [(clean, "Clean, imported"), (edited, "Edited, imported")] {
        assert_eq!(
            ana.now(id).await,
            (name.into(), DraftState::Edited, Some(1))
        );
    }
    ana.publish(None).await;
    assert_eq!(ana.now(clean).await.1, DraftState::Clean);
}

/// Connecting needs a team this desktop belongs to, and another team starts from the whole draft.
#[tokio::test(flavor = "multi_thread")]
async fn connecting_to_another_team_starts_from_the_whole_draft() {
    let site = Site::started(&["Platform", "Data"]).await;
    let ana = Desk::paired(&site, "ANA-MBP", "member").await;
    let shared = ana.register.search(SearchRequest::all(Tier::Shared)).await;
    assert_eq!(shared.unwrap_err().code(), "RGS_NOT_CONNECTED");
    assert_eq!(
        ana.register.pull().await.unwrap_err().code(),
        "RGS_NOT_CONNECTED"
    );
    let data = site.team_id("Data").await;
    let stranger = ana.register.connect_team(ana.backend, data).await;
    assert_eq!(stranger.unwrap_err().code(), "RGS_NOT_CONNECTED");
    ana.register
        .connect_team(ana.backend, ana.team)
        .await
        .unwrap();
    let (a, b) = (ana.app("A").await, ana.app("B").await);
    ana.publish(None).await;
    ana.register.delete(b).await.unwrap();
    ana.registers.team_revision(ana.backend, ana.team, 7).await;
    let status = ana.register.status().await.unwrap();
    assert_eq!(status.newer_revision, Some(SharedRevision(7)));

    // The desktop joins the second team as well.
    joined_too(&site, "Data").await;
    let status = connected(&ana.register, ana.backend, data).await;
    assert_eq!(
        (status.shared_revision, status.newer_revision),
        (None, None)
    );
    assert_eq!(ana.now(a).await, ("A".into(), DraftState::New, None));
    assert_eq!(ana.stored_state(b).await, "removed");
    assert_eq!(ana.publish(None).await, published(2, 1));
}

/// The connector's list of team servers: each connected one, with this desktop's teams and roles and the
/// functions that are on.
// spec: ordin-desktop/components/ServerConnector#SC-TS-1
#[tokio::test(flavor = "multi_thread")]
async fn the_connector_lists_its_team_servers() {
    let site = Site::started(&["Platform", "Data"]).await;
    let desk = Desk::paired(&site, "ANA-MBP", "reader").await;
    let servers = desk.connector.team_servers().await.unwrap();
    assert_eq!(servers.len(), 1);
    assert_eq!(servers[0].backend, desk.backend);
    // Only the team this desktop belongs to.
    let teams: Vec<_> = servers[0]
        .teams
        .iter()
        .map(|t| (t.team_id, t.team_name.as_str(), t.role))
        .collect();
    assert_eq!(teams, [(desk.team, "Platform", TeamRole::Reader)]);
    assert!(servers[0].functions.contains(&TeamFunction::Register));
}

// ---- planning records (RGS-TP-14) ----

fn target_of(date: &str, more: Value) -> Value {
    let mut target = json!({ "kind": "target", "name": "One platform", "date": date });
    target
        .as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    target
}

fn retire(target: RegisterItemId, item: RegisterItemId, more: Value) -> Value {
    let mut line =
        json!({ "kind": "target_line", "target": target, "outcome": "retire", "item": item });
    line.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    line
}

/// The plan's closing journey: a target with a stage goes from one desktop to another, both tiers report
/// the same, two people edit two lines, one line edited twice is a conflict, and an agent cannot agree.
// spec: ordin-desktop/components/RegisterService#RGS-TP-14
#[tokio::test(flavor = "multi_thread")]
async fn a_target_is_shared_line_by_line() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "member").await;
    let ben = Desk::new(&site, "BEN-PC", "member").await;
    let (a, b) = (ana.app("Classic").await, ana.app("Billing").await);
    let dated = json!({ "core_type": "initiative", "name": "Move", "start": "2027-01-01", "end": "2027-06-30" });
    let work = ana.element(None, dated).await;
    let target = ana.plan(None, target_of("2028-12-31", json!({}))).await;
    let stage = target_of("2027-12-31", json!({ "name": "First", "leads_to": target }));
    let stage = ana.plan(None, stage).await;
    let l1 = ana
        .plan(None, retire(target, a, json!({ "initiatives": [work] })))
        .await;
    let l2 = ana.plan(None, retire(target, b, json!({}))).await;
    // One line brings what it needs: its target, its item and its initiative.
    assert_eq!(ana.publish(Some(vec![l1])).await, published(1, 4));
    assert_eq!(ana.register.status().await.unwrap().changes, 3);
    assert_eq!(ana.publish(None).await, published(2, 3));

    let pulled = ben.pull().await;
    assert_eq!((pulled.updated, pulled.new_conflicts), (7, 0));
    assert_eq!(ben.planning(Tier::Local, target).await.children.len(), 2);
    assert_eq!(ben.pull().await.updated, 0);
    let (local, shared) = (
        ben.gap(Tier::Local, target).await,
        ben.gap(Tier::Shared, target).await,
    );
    assert_eq!(shared.revision, Some(SharedRevision(2)));
    for (mine, theirs) in local.figures.iter().zip(&shared.figures) {
        assert_eq!((&mine.key, &mine.value), (&theirs.key, &theirs.value));
    }
    assert_eq!(local.figures.len(), shared.figures.len());
    let line = |id, note: &str, item, by: Value| {
        let mut fields = retire(target, item, by);
        fields["note"] = json!(note);
        (Some(id), fields)
    };
    let own = json!({ "initiatives": [work] });

    // Two lines from one revision: no conflict.
    let (id, fields) = line(l1, "Ana", a, own.clone());
    ana.plan(id, fields).await;
    let (id, fields) = line(l2, "Ben", b, json!({}));
    ben.plan(id, fields).await;
    assert_eq!(ana.publish(None).await, published(3, 1));
    assert_eq!(ben.publish(None).await, published(4, 1));

    // One line twice: refused, then settled field by field.
    let (id, fields) = line(l1, "Ben too", a, own);
    ben.plan(id, fields).await;
    let refused = PublishOutcome::Refused {
        conflicts: vec![l1],
        problems: vec![],
    };
    assert_eq!(ben.publish(None).await, refused);
    let pulled = ben.pull().await;
    assert_eq!(pulled.new_conflicts, 1);
    assert_eq!(
        ben.line(l1).await,
        (Some("Ben too".into()), DraftState::Conflicting, Some(1))
    );
    assert_eq!(ben.register.status().await.unwrap().conflicts, 1);
    let blocked = ben.try_publish(None).await.unwrap_err();
    assert_eq!(blocked.code(), "RGS_CONFLICTS_UNRESOLVED");
    let conflict = ben.planning(Tier::Local, l1).await.conflict.unwrap();
    assert_eq!(conflict.fields, ["note"]);
    assert_eq!(conflict.theirs["note"], "Ana");
    ben.register
        .resolve_planning(l1, vec![choose("note", Choice::KeepMine)])
        .await
        .unwrap();
    assert_eq!(ben.publish(None).await, published(5, 1));

    // A target deleted with its lines leaves the other desktop with none of them.
    ana.pull().await;
    assert_eq!(ana.line(l1).await.0.as_deref(), Some("Ben too"));
    ana.register.delete(target).await.unwrap();
    // What a publish will delete is listed when it is asked for by its state, and only then.
    let lines = |states: &[&str]| {
        let list = json!({ "tier": "local", "kind": "target_line", "states": states });
        ana.register
            .list_planning(serde_json::from_value(list).unwrap())
    };
    assert_eq!(lines(&["deleted"]).await.unwrap().items.len(), 2);
    assert_eq!(lines(&[]).await.unwrap().items.len(), 0);
    assert_eq!(ana.publish(Some(vec![target])).await, published(6, 3));
    ben.pull().await;
    let gone = ben.register.get_planning(Tier::Local, l2).await;
    assert_eq!(gone.unwrap_err().code(), "RGS_NOT_FOUND");
    assert_eq!(
        ben.planning(Tier::Local, stage)
            .await
            .record
            .meta
            .unwrap()
            .state,
        DraftState::Clean
    );
}

// Scenario: An agent's publish card names planning changes
// spec: ordin-desktop/components/RegisterService#RGS-TP-14
#[tokio::test(flavor = "multi_thread")]
async fn an_agents_card_lists_a_target_and_its_lines() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "member").await;
    ana.level(RegisterAccess::ReadEditAndAskToPublish).await;
    let (a, b) = (ana.app("Classic").await, ana.app("Billing").await);
    ana.publish(None).await;
    let write = |record: Value| {
        let ana = &ana;
        async move {
            ana.tool(json!({ "action": "upsert_planning", "record": record }))
                .await
                .map(|out| out.structured.unwrap()["record"]["id"].clone())
                .map_err(|refused| refused.code)
        }
    };
    let target = write(target_of("2028-12-31", json!({}))).await.unwrap();
    let id: RegisterItemId = serde_json::from_value(target.clone()).unwrap();
    for item in [a, b] {
        write(retire(id, item, json!({}))).await.unwrap();
    }
    let agreed = target_of("2028-12-31", json!({ "id": id, "state": "agreed" }));
    assert_eq!(write(agreed).await.unwrap_err(), "RGS_PERSON_ONLY");

    let card = ana.agent_publish().await;
    let shown = ana.approvals.get(card).await.unwrap().card;
    let affects = serde_json::to_string(&shown.affects).unwrap();
    let Some(ApprovalContent::Message { text, .. }) = &shown.content else {
        panic!("{shown:?}")
    };
    for name in [
        "Target: One platform",
        "Target line: Retire Classic",
        "Target line: Retire Billing",
    ] {
        assert!(affects.contains(name), "{name} in {affects}");
        assert!(text.contains(&format!("New: {name}")), "{name} in {text}");
    }
    ana.press(card, PressDecision::Approve).await.unwrap();
    ana.settled(card, "sent").await;
    let deadline = Instant::now() + Duration::from_secs(10);
    while ana.register.get_planning(Tier::Shared, id).await.is_err() {
        assert!(Instant::now() < deadline, "not published");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// The names in the `changes` report between two revisions.
async fn changed_names(desk: &Desk, from: i64, to: i64) -> Vec<String> {
    let params = json!({ "from": from, "to": to });
    let request = ReportRequest {
        tier: Tier::Shared,
        key: ReportKey::Changes,
        params: params.as_object().unwrap().clone(),
    };
    let answer = desk.register.report(request).await.unwrap();
    let rows = answer
        .figures
        .iter()
        .filter_map(|f| f.value["rows"].as_array());
    let names = rows.flatten().filter_map(|r| r["name"].as_str());
    names.map(str::to_owned).collect()
}

/// A field the service writes, and the record's draft state.
async fn time(desk: &Desk, id: RegisterItemId, key: &str) -> (String, DraftState) {
    let out = desk.planning(Tier::Local, id).await.record;
    let state = out.meta.unwrap().state;
    let body = serde_json::to_value(out.record).unwrap();
    (body[key].as_str().unwrap().to_owned(), state)
}

/// A principle, its assessment and its exception between two desktops: what a publish takes along, what
/// the records are called, and that the times the service writes are no conflict.
// Scenario: Edge case — two versions with one wording
// spec: ordin-desktop/components/RegisterService#RGS-AP-11
#[tokio::test(flavor = "multi_thread")]
async fn principles_and_their_times_between_two_desktops() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "member").await;
    let ben = Desk::new(&site, "BEN-PC", "member").await;
    let app = ana.app("Billing").await;
    let pattern = json!({ "kind": "pattern", "name": "Web application" });
    let pattern = ana.plan(None, pattern).await;
    let reuse = json!({ "kind": "principle", "name": "Reuse first", "statement": "We reuse." });
    let reuse = ana.plan(None, reuse).await;
    let buy = |more: Value| {
        let mut buy = json!({ "kind": "principle", "name": "Buy before build", "statement": "We buy.", "rationale": "r", "test": "t",
            "applies_to": { "types": ["application"] }, "patterns": [pattern], "clashes": [{ "principle": reuse, "note": "n" }] });
        buy.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        buy
    };
    let principle = ana.plan(None, buy(json!({}))).await;
    // The principle brings the pattern and the principle it names.
    assert_eq!(ana.publish(Some(vec![principle])).await, published(1, 3));
    let judged = |more: Value| {
        let mut judged = json!({ "kind": "principle_assessment", "principle": principle, "element": app, "result": "departs", "note": "Built here." });
        judged
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        judged
    };
    let assessment = ana.plan(None, judged(json!({}))).await;
    let exception = json!({ "kind": "principle_exception", "principle": principle, "element": app, "reason": "r", "ends_on": "2028-12-31" });
    ana.plan(None, exception).await;

    ana.level(RegisterAccess::ReadEditAndAskToPublish).await;
    let card = ana.agent_publish().await;
    let shown = ana.approvals.get(card).await.unwrap().card;
    let affects = serde_json::to_string(&shown.affects).unwrap();
    let named = [
        "Principle assessment: Billing, Buy before build",
        "Principle exception: Billing, Buy before build",
    ];
    for name in named {
        assert!(affects.contains(name), "{name} in {affects}");
    }
    ana.press(card, PressDecision::Reject).await.unwrap();
    assert_eq!(ana.publish(None).await, published(2, 3));
    let names = changed_names(&ana, 0, 2).await;
    for name in named
        .into_iter()
        .chain(["Principle: Buy before build", "Principle: Reuse first"])
    {
        assert!(names.iter().any(|n| n == name), "{name} in {names:?}");
    }
    assert_eq!(ben.pull().await.updated, 6);

    // Both agree the same words, and both confirm the assessment, at different times.
    let agreed = json!({ "state": "agreed" });
    for desk in [&ana, &ben] {
        desk.plan(Some(principle), buy(agreed.clone())).await;
        desk.plan(Some(assessment), judged(json!({}))).await;
    }
    let (ana_agreed, _) = time(&ana, principle, "agreed_at").await;
    let (ana_made, _) = time(&ana, assessment, "made_at").await;
    assert_ne!(time(&ben, principle, "agreed_at").await.0, ana_agreed);
    assert_eq!(ana.publish(None).await, published(3, 2));
    let pulled = ben.pull().await;
    assert_eq!((pulled.updated, pulled.new_conflicts), (2, 0));
    let clean = DraftState::Clean;
    assert_eq!(
        time(&ben, principle, "agreed_at").await,
        (ana_agreed, clean)
    );
    assert_eq!(time(&ben, assessment, "made_at").await, (ana_made, clean));

    // A confirmation alone reaches a desktop that changed nothing, and stays where it was made.
    ana.plan(Some(assessment), judged(json!({}))).await;
    let (made, _) = time(&ana, assessment, "made_at").await;
    ana.pull().await;
    assert_eq!(
        time(&ana, assessment, "made_at").await,
        (made.clone(), DraftState::Edited)
    );
    assert_eq!(ana.publish(None).await, published(4, 1));
    assert_eq!(ben.pull().await.updated, 1);
    assert_eq!(time(&ben, assessment, "made_at").await, (made, clean));
    assert_eq!(
        export(&ben).await["planning"],
        export(&ana).await["planning"]
    );

    // Two results are a conflict, about the result and the note alone.
    ana.plan(Some(assessment), judged(json!({ "note": "Ana" })))
        .await;
    ben.plan(Some(assessment), judged(json!({ "note": "Ben" })))
        .await;
    assert_eq!(ana.publish(None).await, published(5, 1));
    assert_eq!(ben.pull().await.new_conflicts, 1);
    let conflict = ben.planning(Tier::Local, assessment).await.conflict;
    assert_eq!(conflict.unwrap().fields, ["note"]);
    ben.register
        .resolve_planning(assessment, vec![choose("note", Choice::TakeTheirs)])
        .await
        .unwrap();
    assert_eq!(
        time(&ben, assessment, "made_at").await.0,
        time(&ana, assessment, "made_at").await.0
    );
}

/// The figures of the check, without what is a tier's own: the time it wrote an element, and the search
/// a figure opens.
async fn principle_check(desk: &Desk, tier: Tier, params: Value) -> Value {
    let request = ReportRequest {
        tier,
        key: ReportKey::PrincipleCheck,
        params: params.as_object().unwrap().clone(),
    };
    let answer = desk.register.report(request).await.unwrap();
    let mut figures = serde_json::to_value(answer.figures).unwrap();
    for figure in figures.as_array_mut().unwrap() {
        figure.as_object_mut().unwrap().remove("drill_down");
        for row in figure["value"].as_array_mut().unwrap() {
            if let Some(row) = row.as_object_mut() {
                row.remove("element_changed_at");
            }
        }
    }
    figures
}

// Scenario: Happy path — two desktops, one check
// spec: ordin-desktop/components/RegisterRuntime#RRT-AP-4
// spec: ordin-desktop/components/RegisterService#RGS-AP-7
#[tokio::test(flavor = "multi_thread")]
async fn two_desktops_and_the_server_give_one_principle_check() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "member").await;
    let ben = Desk::new(&site, "BEN-PC", "member").await;
    let apps = [
        ana.app("Billing").await,
        ana.app("Classic").await,
        ana.app("Ledger").await,
    ];
    let work = ana
        .element(None, json!({ "core_type": "initiative", "name": "Move" }))
        .await;
    ana.relate("changes", work, apps[1]).await;
    let target = ana.plan(None, target_of("2028-12-31", json!({}))).await;
    ana.plan(None, retire(target, apps[0], json!({}))).await;
    let principle = json!({ "kind": "principle", "name": "Buy before build", "statement": "We buy.", "rationale": "r", "test": "t",
        "applies_to": { "types": ["application"] }, "state": "agreed" });
    let principle = ana.plan(None, principle).await;
    let judged = |element: RegisterItemId, result: &str| json!({ "kind": "principle_assessment", "principle": principle, "element": element, "result": result, "note": "n" });
    ana.plan(None, judged(apps[0], "follows")).await;
    ana.plan(None, judged(apps[1], "departs")).await;
    let exception = json!({ "kind": "principle_exception", "principle": principle, "element": apps[1], "reason": "r", "ends_on": "2028-12-31" });
    ana.plan(None, exception).await;
    publish_all(&ana).await;
    ben.pull().await;
    for params in [
        json!({}),
        json!({ "element": apps[1] }),
        json!({ "target": target }),
        json!({ "initiative": work }),
        json!({ "results": ["accepted"] }),
    ] {
        let shared = principle_check(&ana, Tier::Shared, params.clone()).await;
        assert!(
            !shared[0]["value"].as_array().unwrap().is_empty(),
            "{params}"
        );
        for desk in [&ana, &ben] {
            assert_eq!(
                principle_check(desk, Tier::Local, params.clone()).await,
                shared,
                "{params}"
            );
        }
    }

    // Both assess the third one before they hear of each other: both are kept, the published one is
    // read, and the second cannot be published until one of the two is gone.
    let theirs = ana.plan(None, judged(apps[2], "departs")).await;
    let mine = ben.plan(None, judged(apps[2], "follows")).await;
    publish_all(&ana).await;
    let pulled = ben.pull().await;
    assert_eq!((pulled.updated, pulled.new_conflicts), (1, 0));
    let check = principle_check(&ben, Tier::Local, json!({ "element": apps[2] })).await;
    let rows = check
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["key"] == "rows");
    let row = &rows.unwrap()["value"][0];
    assert_eq!(
        (&row["result"], &row["assessment"]["id"], &row["second"]),
        (&json!("departs"), &json!(theirs), &json!(mine))
    );
    let refused = ben.try_publish(None).await.unwrap_err();
    assert_eq!(refused.code(), "RRT_INVALID");
    ben.register.delete(mine).await.unwrap();
    let everywhere = principle_check(&ana, Tier::Shared, json!({})).await;
    assert_eq!(
        principle_check(&ben, Tier::Local, json!({})).await,
        everywhere
    );
}

// Scenario: Edge case — an older team server. The server is the real Remote API over a stub that answers
// the register's commands of before and refuses the new one as an older program does.
// spec: ordin-desktop/components/RegisterService#RGS_SERVER_TOO_OLD
#[tokio::test(flavor = "multi_thread")]
async fn an_older_team_server_keeps_elements_moving() {
    let team = TeamId::new();
    let theirs = RegisterItemId::new();
    let server = remote::Server::start().await;
    let backend = server.backend();
    let script = move |method: &str| {
        Some(match method {
            "service_hello" => Ok(json!({
                "api_version": { "major": 1, "minor": 0 }, "backend": backend, "backend_name": "Team",
                "profile": "team", "last_seq": 0, "groups": ["register_shared", "team"]
            })),
            "team_mine" => Ok(json!([{
                "team_id": team, "name": "Platform", "role": "member", "functions": ["register"], "revision": 1
            }])),
            "register_shared_pull" => Ok(json!({
                "items": [{ "revision": 1, "change": { "op": "upsert_element", "base": 1, "element": {
                    "id": theirs, "core_type": "application", "name": "Theirs", "status": "active"
                } } }],
                "revision": 1
            })),
            "register_shared_pull_planning" => Err("SVC_COMMAND_UNKNOWN"),
            "register_shared_read" => Err("SVC_INPUT_INVALID"),
            "register_shared_publish" => Ok(json!({ "revision": 2 })),
            _ => return None,
        })
    };
    assert!(server.mock.script.set(Box::new(script)).is_ok());
    let line = server
        .api
        .start_pairing()
        .await
        .unwrap()
        .pairing_line
        .unwrap();
    let ana = Desk::joined(line, team, "ANA-MBP").await;
    ana.register.connect_team(ana.backend, team).await.unwrap();
    let pulled = ana.pull().await;
    assert_eq!((pulled.updated, pulled.revision), (1, SharedRevision(1)));
    assert_eq!(ana.now(theirs).await.0, "Theirs");

    let sent = || {
        let calls = server.mock.calls.lock().unwrap();
        calls
            .iter()
            .filter(|c| c.method == "register_shared_publish")
            .count()
    };
    let target = ana.plan(None, target_of("2028-12-31", json!({}))).await;
    let goal = json!({ "core_type": "objective", "name": "Goal" });
    let goal = ana.element(None, goal).await;
    let sales = json!({ "core_type": "business_capability", "name": "Sales" });
    let sales = ana.element(None, sales).await;
    let improves = ana.relate("improves", goal, sales).await;
    let before = ana.register.status().await.unwrap().changes;
    for chosen in [Some(vec![target]), Some(vec![improves]), None] {
        let refused = ana.try_publish(chosen).await.unwrap_err();
        assert_eq!(refused.code(), "RGS_SERVER_TOO_OLD");
    }
    assert_eq!(
        (sent(), ana.register.status().await.unwrap().changes),
        (0, before)
    );
    let state = ana
        .planning(Tier::Local, target)
        .await
        .record
        .meta
        .unwrap()
        .state;
    assert_eq!(state, DraftState::New);
    let read = ana.register.get_planning(Tier::Shared, target).await;
    assert_eq!(read.unwrap_err().code(), "RGS_SERVER_TOO_OLD");
    // What the older server knows still goes.
    assert_eq!(ana.publish(Some(vec![goal])).await, published(2, 1));
    assert_eq!(sent(), 1);
}

/// Everything of the local register, out of a file.
async fn import(desk: &Desk, file: &Value) -> u32 {
    let bytes = serde_json::to_vec(file).unwrap();
    let preview = desk.register.read_import(bytes).await.unwrap();
    assert_eq!(preview.refused, []);
    let done = desk.register.apply_import(preview.import_id, true).await;
    done.unwrap().added
}

async fn export(desk: &Desk) -> Value {
    let file = desk.register.export_file().await.unwrap();
    let mut file: Value = serde_json::from_slice(&file.bytes).unwrap();
    file.as_object_mut().unwrap().remove("made_at");
    file
}

/// Publishes until nothing is left; how many items went each time.
async fn publish_all(desk: &Desk) -> Vec<u32> {
    let mut sent = Vec::new();
    while desk.register.status().await.unwrap().changes > 0 {
        match desk.publish(None).await {
            PublishOutcome::Published { items, .. } => sent.push(items),
            other => panic!("{other:?}"),
        }
    }
    sent
}

// Scenario: Edge case — more than one change set holds
// spec: ordin-desktop/components/RegisterService#RGS-IO-5
#[tokio::test(flavor = "multi_thread")]
async fn a_large_register_is_published_in_parts() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "member").await;
    let ben = Desk::new(&site, "BEN-MBP", "member").await;
    // Ids fall as the levels rise, so parents come after their children in the order of ids.
    let mut ids: Vec<RegisterItemId> = (0..3_000).map(|_| RegisterItemId::new()).collect();
    ids.sort_unstable();
    ids.reverse();
    let elements: Vec<Value> = ids
        .iter()
        .enumerate()
        .map(|(n, id)| {
            let parent = (n >= 300).then(|| ids[n - 300]);
            json!({ "id": id, "core_type": "business_capability", "name": format!("C{n}"), "status": "active", "parent": parent })
        })
        .collect();
    let goal = RegisterItemId::new();
    let mut elements = elements;
    elements
        .push(json!({ "id": goal, "core_type": "objective", "name": "Goal", "status": "active" }));
    let relations: Vec<Value> = ids
        .iter()
        .take(1_800)
        .map(
            |id| json!({ "id": RegisterItemId::new(), "kind": "improves", "from": goal, "to": id }),
        )
        .collect();
    let target = RegisterItemId::new();
    let mut planning = vec![
        json!({ "kind": "target", "id": target, "name": "T", "date": "2028-12-31", "status": "active", "state": "agreed" }),
    ];
    planning.extend(ids.iter().take(198).map(|id| {
        json!({ "kind": "target_line", "id": RegisterItemId::new(), "target": target, "outcome": "retire", "item": id })
    }));
    let file = json!({ "format": "ordin-register", "version": 1, "made_at": "2026-12-26T09:00:00.000Z",
        "app_version": "0", "fields": [], "elements": elements, "relations": relations, "planning": planning });
    assert_eq!(import(&ana, &file).await, 5_000);

    assert_eq!(ana.publish(None).await, published(1, 2_000));
    assert_eq!(ana.register.status().await.unwrap().changes, 3_000);
    let rest = publish_all(&ana).await;
    assert_eq!(rest.iter().sum::<u32>(), 3_000, "{rest:?}");
    assert!(rest.iter().all(|n| *n <= 2_000), "{rest:?}");
    ben.pull().await;
    let theirs = export(&ben).await;
    assert_eq!(theirs, export(&ana).await);

    // Everything deleted goes in parts too, and comes back from the file.
    let all = DeleteWhat::Everything;
    let count = ana.register.count_deletion(all.clone()).await.unwrap();
    ana.register.delete_many(all, count).await.unwrap();
    assert_eq!(ana.register.status().await.unwrap().changes, 5_000);
    assert_eq!(publish_all(&ana).await.iter().sum::<u32>(), 5_000);
    ben.pull().await;
    assert_eq!(export(&ben).await["elements"], json!([]));
    // spec: ordin-desktop/components/RegisterRuntime#RRT-TP-8
    assert_eq!(import(&ana, &file).await, 5_000);
    assert_eq!(publish_all(&ana).await.iter().sum::<u32>(), 5_000);
    ben.pull().await;
    assert_eq!(export(&ben).await, theirs);
}

// Scenario: a pattern with connections, on both computers
// spec: ordin-desktop/components/RegisterService#RGS-TP-15
#[tokio::test(flavor = "multi_thread")]
async fn a_pattern_is_shared_with_its_connections() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "member").await;
    let ben = Desk::new(&site, "BEN-MBP", "member").await;
    let pattern = json!({ "kind": "pattern", "name": "Web application", "application_place": { "column": 0, "row": 0 } });
    let pattern = ana.plan(None, pattern).await;
    let role = json!({ "kind": "pattern_role", "pattern": pattern, "name": "Database", "required": true,
        "expects": "it_component", "block": "data_store", "place": { "column": 1, "row": 0 } });
    let role = ana.plan(None, role).await;
    let link = json!({ "kind": "pattern_link", "pattern": pattern, "from": null, "to": role, "link": "stores_in", "label": "SQL" });
    let link = ana.plan(None, link).await;
    assert_eq!(ana.publish(None).await, published(1, 3));
    assert_eq!(ben.pull().await.updated, 3);
    assert_eq!(
        export(&ben).await["planning"],
        export(&ana).await["planning"]
    );
    let shared = ben.planning(Tier::Shared, pattern).await;
    assert!(shared.children.iter().any(|c| c.record.id() == link));
    // A role goes with its connections.
    ben.register.delete(role).await.unwrap();
    assert_eq!(ben.publish(None).await, published(2, 2));
    ana.pull().await;
    assert_eq!(export(&ana).await["planning"].as_array().unwrap().len(), 1);
}

// Scenario: Error path — two halves of a circle, one on each computer
// spec: ordin-desktop/components/RegisterRuntime#RRT-TP-7
// spec: ordin-desktop/components/RegisterService#RGS_WAITS_LOOP
#[tokio::test(flavor = "multi_thread")]
async fn two_people_close_a_circle_of_initiatives() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "member").await;
    let ben = Desk::new(&site, "BEN-MBP", "member").await;
    let named = |name: &str| json!({ "core_type": "initiative", "name": name });
    let a = ana.element(None, named("A")).await;
    let b = ana.element(None, named("B")).await;
    ana.publish(None).await;
    ben.pull().await;
    ana.relate("waits_for", b, a).await;
    let theirs = ben.relate("waits_for", a, b).await;
    assert_eq!(ana.publish(None).await, published(2, 1));
    let RegisterError::Server(refused) = ben.try_publish(None).await.unwrap_err() else {
        panic!("a refusal of the server")
    };
    assert_eq!(refused.items, [(theirs, "RGS_WAITS_LOOP".to_owned())]);
    assert_eq!(ben.register.status().await.unwrap().changes, 1);
}
