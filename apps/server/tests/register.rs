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
    Choice, ElementDetail, ElementInput, FieldChoice, ImportBatch, ImportItem, ImportRow,
    PublishAsker, PublishOutcome, PublishRequest, PullOutcome, RegisterAccess, RegisterError,
    RegisterService, RelationInput, ReportKey, ReportRequest, SearchRequest,
};
use ordin_server_connector::{ConnectorConfig, ServerConnector};
use ordin_service_api::commands::ConnectServer;
use ordin_types::domain::register::{
    ConnectorName, DraftState, ExtraFieldDecl, Provenance, SharedRevision, TeamFunction, TeamRole,
    Tier,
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
    register: RegisterService,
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
            .connect(ConnectServer::PairingLine {
                line: site.invite("Platform", role),
            })
            .await
            .expect("pair");
        let register = RegisterService::new(journal, approvals.clone(), connector.clone()).unwrap();
        register.start(stop.clone()).await.unwrap();
        let desk = Desk {
            register,
            approvals,
            connector,
            store,
            backend: view.backend.expect("a backend"),
            team: site.team_id("Platform").await,
            workspace: WorkspaceId::new(),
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
        self.register
            .tool_provider()
            .call(ctx, &key, arguments)
            .await
    }

    async fn level(&self, level: RegisterAccess) {
        self.register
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
    let refused = PublishOutcome::Refused { conflicts: vec![e] };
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

// Exit criterion (FU-004): the import manifest over a clean and an edited item, and its resolution.
// spec: ordin-desktop/components/RegisterService#RGS_UNKNOWN_TYPE
#[tokio::test(flavor = "multi_thread")]
async fn an_import_updates_clean_items_and_leaves_edited_ones_to_the_person() {
    let site = Site::started(&["Platform"]).await;
    let ana = Desk::new(&site, "ANA-MBP", "member").await;
    let row = |id: &str, core_type: &str, name: &str| ImportRow {
        scope: "main".into(),
        external_id: id.into(),
        external_revision: None,
        item: ImportItem::Element {
            fields: json!({ "core_type": core_type, "name": name })
                .as_object()
                .unwrap()
                .clone(),
        },
    };
    let connector = || ConnectorName::try_from("fixture".to_owned()).unwrap();
    let import = |rows: Vec<ImportRow>| {
        let register = ana.register.clone();
        async move {
            register
                .import_change_set(connector(), ImportBatch { rows })
                .await
                .unwrap()
        }
    };
    let first = import(vec![
        row("clean", "application", "Clean"),
        row("edited", "application", "Edited"),
    ])
    .await;
    assert_eq!(first.created, 2);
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

    let manifest = import(vec![
        row("clean", "application", "Clean, imported"),
        row("edited", "application", "Edited, imported"),
        row("fresh", "application", "Fresh"),
        row("odd", "spaceship", "Odd"),
    ])
    .await;
    assert_eq!((manifest.created, manifest.updated), (1, 1));
    assert_eq!(manifest.conflicts, [edited]);
    assert_eq!(manifest.rejected.len(), 1);
    assert_eq!(
        (
            manifest.rejected[0].index,
            manifest.rejected[0].reason.as_str()
        ),
        (3, "RGS_UNKNOWN_TYPE")
    );
    let taken = ana.get(clean).await.element;
    assert_eq!(taken.element.name, "Clean, imported");
    assert_eq!(
        taken.element.provenance,
        Provenance::Connector { name: connector() }
    );
    assert_eq!(taken.meta.unwrap().state, DraftState::Clean);
    assert_eq!(
        ana.now(edited).await,
        ("Edited here".into(), DraftState::Conflicting, Some(1))
    );

    let choice = vec![choose("name", Choice::TakeTheirs)];
    ana.register.resolve(edited, choice).await.unwrap();
    assert_eq!(
        ana.now(edited).await,
        ("Edited, imported".into(), DraftState::Edited, Some(1))
    );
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
    ana.register.team_revision(ana.backend, ana.team, 7).await;
    let status = ana.register.status().await.unwrap();
    assert_eq!(status.newer_revision, Some(SharedRevision(7)));

    // The desktop joins the second team as well.
    let mut conn = <sqlx::PgConnection as sqlx::Connection>::connect(&site.url)
        .await
        .unwrap();
    sqlx::query("INSERT INTO team_core.memberships (team_id, desktop_pairing_id, role, display_name, joined_at) SELECT $1, desktop_pairing_id, role, display_name, joined_at FROM team_core.memberships")
        .bind(data.0)
        .execute(&mut conn)
        .await
        .unwrap();
    // The connector asks for the teams again when an event names a team it does not know.
    let deadline = Instant::now() + Duration::from_secs(10);
    let other = team::Member::paired(&site.invite("Data", "member")).await;
    other.publish(data, "a page").await;
    let status = loop {
        match ana.register.connect_team(ana.backend, data).await {
            Ok(status) => break status,
            Err(error) => assert!(Instant::now() < deadline, "{error:?}"),
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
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
