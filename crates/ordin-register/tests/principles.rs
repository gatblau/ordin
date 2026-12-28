//! Architecture principles on the local tier: migration 5 (DatabaseMigrations.md DM-RG-5), that the
//! three records are stored and read back (SharedTypes.md ST-AP-1), and their rules (RegisterService.md
//! RGS-AP-1 to RGS-AP-7 and RGS-AP-11).

mod support;

use std::time::{Duration, Instant};

use ordin_journal::ModuleMigrations;
use ordin_mcp_front::{CallVia, ProgressSink, ServerName, ToolCallContext, ToolCaller, ToolKey};
use ordin_register::{
    Choice, FieldChoice, ImportPreview, ListPlanning, PlanningActor, PlanningDetail, RegisterError,
    RegisterService, ReportKey, SearchRequest,
};
use ordin_types::domain::register::planning::{PlanningKind, PrincipleArea};
use ordin_types::domain::register::Tier;
use ordin_types::{AgentInstanceId, CodedError, RegisterItemId, RunId, ToolRequestId};
use serde_json::{json, Value};
use support::{four_more, migrate, rows_of, Rig, FIRST};

async fn lines(rig: &Rig, sql: &'static str) -> Vec<String> {
    let pool = rig.store.sqlite().unwrap();
    sqlx::query_scalar(sql).fetch_all(pool).await.unwrap()
}

const VERSION: &str =
    "SELECT CAST(max(version) AS TEXT) FROM schema_migrations WHERE module = 'register'";

/// A register at step 4 with a record of each of the seven kinds, one of them with two versions, and
/// four more registers with the same.
async fn filled() -> (Rig, RegisterItemId) {
    let rig = Rig::at_step(4).await;
    let app = rig.el("application", "CRM").await;
    let database = rig.el("it_component", "PostgreSQL").await;
    rig.relate("uses", app, database).await.unwrap();
    let target = rig.target("One platform", "2028-12-31").await;
    rig.planned(
        json!({ "kind": "target_line", "target": target, "outcome": "retire", "item": app }),
    )
    .await;
    rig.planned(json!({ "kind": "target", "id": target, "name": "One platform", "date": "2028-12-31", "state": "agreed" }))
        .await;
    let pattern = rig
        .planned(json!({ "kind": "pattern", "name": "Web application" }))
        .await;
    let role = rig
        .planned(json!({ "kind": "pattern_role", "pattern": pattern, "name": "Cache", "required": true, "expects": "it_component" }))
        .await;
    rig.planned(json!({ "kind": "pattern_link", "pattern": pattern, "to": role, "link": "calls" }))
        .await;
    let following = rig
        .planned(json!({ "kind": "pattern_following", "pattern": pattern, "application": app }))
        .await;
    rig.planned(json!({ "kind": "pattern_exception", "following": following, "role": role, "reason": "r", "ends_on": "2027-12-31" }))
        .await;
    four_more(&rig.store).await;
    sqlx::query(
        "INSERT INTO register_planning_conflicts (register_id, record_id, theirs, theirs_revision) \
         SELECT register_id, id, '{\"name\":\"Theirs\"}', 4 FROM register_planning WHERE record_kind IN ('target','pattern')",
    )
    .execute(rig.store.sqlite().unwrap())
    .await
    .unwrap();
    (rig, target)
}

/// Every row of the five registers.
async fn kept(rig: &Rig) -> Vec<String> {
    let mut rows = Vec::new();
    for register in lines(rig, "SELECT id FROM register_registers ORDER BY id").await {
        rows.extend(rows_of(&rig.store, &register).await);
    }
    rows
}

/// What a person sees of the records and the reports there were before.
async fn answers(rig: &Rig, target: RegisterItemId) -> Vec<Value> {
    let mut seen = Vec::new();
    let target = json!({ "target": target });
    let mut roadmap = target.clone();
    (roadmap["from"], roadmap["to"]) = (json!("2027-01-01"), json!("2028-12-31"));
    for (key, params) in [
        (ReportKey::Inventory, json!({})),
        (ReportKey::Completeness, json!({})),
        (ReportKey::Landscape, json!({})),
        (ReportKey::LifecycleHorizon, json!({ "months": 12 })),
        (ReportKey::Radar, json!({})),
        (ReportKey::Roadmap, roadmap),
        (ReportKey::MaturityGap, json!({})),
        (ReportKey::DependencyImpact, json!({})),
        (ReportKey::Duplication, json!({})),
        (ReportKey::TechnologyOverlap, json!({})),
        (ReportKey::Portfolio, json!({})),
        (
            ReportKey::Matrix,
            json!({ "rows": "application", "columns": "it_component" }),
        ),
        (ReportKey::TargetGap, target.clone()),
        (ReportKey::PatternCheck, json!({})),
        (ReportKey::TargetView, target),
    ] {
        seen.push(serde_json::to_value(rig.report(key, params).await.unwrap()).unwrap());
    }
    for kind in &PlanningKind::ALL[..7] {
        let page = rig.service.list_planning(list(*kind)).await.unwrap();
        assert_eq!(page.items.len(), 1, "{}", kind.as_str());
        seen.push(serde_json::to_value(page.items).unwrap());
    }
    seen
}

fn list(kind: PlanningKind) -> ListPlanning {
    serde_json::from_value(json!({ "tier": "local", "kind": kind })).unwrap()
}

// Scenario: Happy path — every row is kept
// spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-5
#[tokio::test]
async fn migration_5_keeps_every_row_and_every_answer() {
    let (rig, target) = filled().await;
    let (rows, seen) = (kept(&rig).await, answers(&rig, target).await);
    let counts = "SELECT (SELECT count(*) FROM register_planning) || ' ' || (SELECT count(*) FROM register_planning_versions) || ' ' || \
                  (SELECT count(*) FROM register_planning_conflicts)";
    assert_eq!(lines(&rig, counts).await, ["35 40 10"]);
    let indexes = "SELECT sql FROM sqlite_master WHERE type = 'index' AND name LIKE 'register_planning%' ORDER BY name";
    let before = lines(&rig, indexes).await;
    assert_eq!(before.len(), 3);

    migrate(&rig.store, RegisterService::migrations())
        .await
        .unwrap();
    assert_eq!(lines(&rig, VERSION).await, ["5"]);
    assert_eq!(kept(&rig).await, rows);
    assert_eq!(lines(&rig, indexes).await, before);
    let broken = sqlx::query("PRAGMA foreign_key_check").fetch_all(rig.store.sqlite().unwrap());
    assert!(broken.await.unwrap().is_empty());
    assert_eq!(lines(&rig, "PRAGMA integrity_check").await, ["ok"]);
    let left = "SELECT name FROM sqlite_master WHERE name LIKE 'old_register%' OR sql LIKE '%old_register%'";
    assert!(lines(&rig, left).await.is_empty());
    assert_eq!(answers(&rig, target).await, seen);
}

// Scenario: Edge case — an empty register
// spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-5
// spec: ordin-desktop/components/SharedTypes#ST-AP-1
#[tokio::test]
async fn a_new_register_holds_the_three_records() {
    let rig = Rig::new().await;
    assert_eq!(lines(&rig, VERSION).await, ["5"]);
    let app = rig.el("application", "CRM").await;
    let ids = rig.principle(app).await;
    for (kind, id) in PlanningKind::ALL[7..].iter().zip(ids) {
        let page = rig.service.list_planning(list(*kind)).await.unwrap();
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].record.id(), id);
    }
    // Its assessments are listed, not given with it (RGS-AP-7).
    let detail = rig.service.get_planning(Tier::Local, ids[0]).await.unwrap();
    assert_eq!(detail.children.len(), 1);

    // A principle stands without a parent, the other two only under one.
    let add = |kind: &'static str, parent: Option<&'static str>| {
        sqlx::query("INSERT INTO register_planning (register_id, id, record_kind, parent_id, body, state, version, provenance, updated_at) \
             VALUES (?, ?, ?, ?, '{}', 'new', 1, 'local', '2026-12-27T00:00:00Z')")
        .bind(FIRST)
        .bind(RegisterItemId::new().to_string())
        .bind(kind)
        .bind(parent)
        .execute(rig.store.sqlite().unwrap())
    };
    assert!(add("principle", None).await.is_ok());
    assert!(add("principle", Some("p")).await.is_err());
    for kind in ["principle_assessment", "principle_exception"] {
        assert!(add(kind, Some("p")).await.is_ok(), "{kind}");
        assert!(add(kind, None).await.is_err(), "{kind}");
    }
    assert!(add("other", None).await.is_err());
}

// Scenario: Error path — the step fails at its last statement
// spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-5
#[tokio::test]
async fn migration_5_that_fails_leaves_the_file_as_it_was() {
    let (rig, target) = filled().await;
    let schema = "SELECT coalesce(sql, name) FROM sqlite_master ORDER BY name";
    let before = (kept(&rig).await, lines(&rig, schema).await);
    let seen = answers(&rig, target).await;

    let all = RegisterService::migrations();
    let mut steps = all.sqlite.to_vec();
    let last = "DROP TABLE old_register_planning;";
    assert!(steps[4].2.trim_end().ends_with(last));
    let broken = steps[4].2.replace(last, "DROP TABLE no_such_table;");
    steps[4].2 = Box::leak(broken.into_boxed_str());
    let failing = ModuleMigrations {
        sqlite: Box::leak(steps.into_boxed_slice()),
        ..all
    };
    let error = migrate(&rig.store, failing).await.unwrap_err();
    assert_eq!(error.code(), "JRNL_MIGRATION_FAILED");
    assert_eq!((kept(&rig).await, lines(&rig, schema).await), before);
    assert_eq!(lines(&rig, VERSION).await, ["4"]);
    assert_eq!(answers(&rig, target).await, seen);

    // The step as it is runs on that file.
    migrate(&rig.store, all).await.unwrap();
    assert_eq!(kept(&rig).await, before.0);
}

// spec: ordin-desktop/cross-cutting/ErrorHandling#EH-RG-5
#[test]
fn the_codes_of_principles() {
    let at = || "test".to_owned();
    for (error, code, status, field) in [
        (
            RegisterError::PrincipleIncomplete { at: at() },
            "RGS_PRINCIPLE_INCOMPLETE",
            400,
            "test",
        ),
        (
            RegisterError::PrincipleAgreed { at: at() },
            "RGS_PRINCIPLE_AGREED",
            409,
            "test",
        ),
        (
            RegisterError::AssessmentNote,
            "RGS_ASSESSMENT_NOTE",
            400,
            "note",
        ),
        (
            RegisterError::PrincipleException,
            "RGS_PRINCIPLE_EXCEPTION",
            400,
            "principle",
        ),
    ] {
        assert_eq!((error.code(), error.status()), (code, status));
        assert_eq!((error.at(), error.retryable()), (Some(field), false));
        let row = ordin_types::error_registry::lookup(code).expect(code);
        assert_eq!((row.http_status, row.retryable), (Some(status), false));
    }
}

// ---- the rules (RGS-AP-1 to RGS-AP-7, RGS-AP-11) ----

const AGENT: PlanningActor = PlanningActor::Agent;

/// `fields` with `changes` written over them.
fn with(mut fields: Value, changes: Value) -> Value {
    for (key, value) in changes.as_object().unwrap() {
        fields[key] = value.clone();
    }
    fields
}

/// A draft that can be agreed.
fn draft(name: &str) -> Value {
    json!({ "kind": "principle", "name": name, "statement": "We buy what the market sells.", "rationale": "It is cheaper.",
        "test": "A product was looked for first.", "applies_to": { "types": ["application", "platform"], "tags": ["core", "new"] } })
}

fn assessment(principle: RegisterItemId, element: RegisterItemId, more: Value) -> Value {
    let fields = json!({ "kind": "principle_assessment", "principle": principle, "element": element, "result": "follows" });
    with(fields, more)
}

fn exception(principle: RegisterItemId, element: RegisterItemId) -> Value {
    json!({ "kind": "principle_exception", "principle": principle, "element": element, "reason": "It is replaced next year.",
        "ends_on": "2027-12-31" })
}

async fn detail(rig: &Rig, id: RegisterItemId) -> PlanningDetail {
    rig.service.get_planning(Tier::Local, id).await.unwrap()
}

async fn read(rig: &Rig, id: RegisterItemId) -> Value {
    serde_json::to_value(detail(rig, id).await.record.record).unwrap()
}

/// Sends the whole record again with `changes`, as the form does.
async fn change(rig: &Rig, id: RegisterItemId, changes: Value) -> Result<Value, RegisterError> {
    let out = rig.plan(with(read(rig, id).await, changes)).await?;
    Ok(serde_json::to_value(out.record).unwrap())
}

async fn agreed(rig: &Rig, fields: Value) -> RegisterItemId {
    rig.planned(with(fields, json!({ "state": "agreed" })))
        .await
}

/// "saved", or the code with the field it names.
fn outcome<T>(got: Result<T, RegisterError>) -> String {
    match got {
        Ok(_) => "saved".into(),
        Err(e) => format!("{} {}", e.code(), e.at().unwrap_or_default())
            .trim()
            .into(),
    }
}

/// Deletes with the tool; the refusal's code, or nothing.
async fn agent_deletes(rig: &Rig, id: RegisterItemId) -> String {
    let key = ToolKey {
        server: ServerName::new("register").unwrap(),
        tool: "register".into(),
    };
    let ctx = ToolCallContext {
        run_id: RunId::new(),
        workspace_id: rig.workspace().await,
        agent_instance_id: AgentInstanceId::new(),
        caller: ToolCaller::Ordin,
        scope_id: None,
        coding_task_id: None,
        call_id: ToolRequestId::new(),
        correlation_id: "c".into(),
        deadline: Instant::now() + Duration::from_secs(30),
        cancel: tokio_util::sync::CancellationToken::new(),
        progress: ProgressSink::detached(),
        only_needed_parts: false,
        via: CallVia::Harness,
    };
    let delete = json!({ "action": "delete", "id": id });
    let provider = rig.registers.tool_provider();
    let answer = provider.call(ctx, &key, delete).await;
    answer.err().map(|e| e.code).unwrap_or_default()
}

async fn versions(rig: &Rig) -> i64 {
    rig.count("SELECT count(*) + (SELECT count(*) FROM register_planning_versions) FROM register_planning WHERE state != 'removed'")
        .await
}

// Scenario: Happy path — a principle is drafted, agreed and read back
// spec: ordin-desktop/components/RegisterService#RGS-AP-1
// spec: ordin-desktop/components/RegisterService#RGS-AP-2
#[tokio::test]
async fn a_principle_is_drafted_agreed_and_read_back() {
    let rig = Rig::new().await;
    let [goal, work] = [
        rig.el("objective", "Spend less").await,
        rig.el("initiative", "Move").await,
    ];
    let pattern = rig.planned(json!({ "kind": "pattern", "name": "P" })).await;
    let other = rig.planned(draft("Reuse first")).await;
    let sent = with(
        draft("Buy before build"),
        json!({ "area": "general", "strength": "should", "code": "P-04", "implications": ["Look first."], "sources": ["Board, May"],
            "owner_note": "Ana", "review_on": "2027-06-01", "objectives": [goal], "patterns": [pattern], "initiatives": [work],
            "clashes": [{ "principle": other, "note": "Reuse wins." }] }),
    );
    // A time the caller sends is dropped.
    let early = with(
        sent.clone(),
        json!({ "agreed_at": "2020-01-01T00:00:00.000Z" }),
    );
    let id = rig.planned(early).await;
    let stored = read(&rig, id).await;
    assert!(stored.get("agreed_at").is_none(), "{stored}");
    assert_eq!(stored["state"], "draft");

    let stored = change(&rig, id, json!({ "state": "agreed" }))
        .await
        .unwrap();
    for (key, value) in sent.as_object().unwrap() {
        assert_eq!(&stored[key], value, "{key}");
    }
    let moment = "SELECT recorded_at FROM register_planning_versions WHERE version = 2";
    let moment = lines(&rig, moment).await;
    assert_eq!(stored["agreed_at"], moment[0].as_str());
    assert_eq!(read(&rig, id).await, stored);

    // Later writes keep it, in draft and retired too; agreeing again sets it again.
    for state in ["agreed", "retired", "draft"] {
        let next = change(&rig, id, json!({ "state": state, "owner_note": state })).await;
        assert_eq!(next.unwrap()["agreed_at"], stored["agreed_at"], "{state}");
    }
    let again = change(&rig, id, json!({ "state": "agreed" }))
        .await
        .unwrap();
    assert!(again["agreed_at"].as_str() > stored["agreed_at"].as_str());

    let found = detail(&rig, id).await;
    let names: Vec<_> = found
        .names
        .iter()
        .map(|n| (n.name.as_str(), n.planning_kind, n.gone))
        .collect();
    for expected in [
        ("Spend less", None, false),
        ("Move", None, false),
        ("P", Some(PlanningKind::Pattern), false),
        ("Reuse first", Some(PlanningKind::Principle), false),
    ] {
        assert!(names.contains(&expected), "{expected:?} in {names:?}");
    }
}

// Scenario Outline: What agreeing needs
// spec: ordin-desktop/components/RegisterService#RGS-AP-2
#[tokio::test]
async fn what_agreeing_needs() {
    let rig = Rig::new().await;
    let types = json!({ "types": ["application"] });
    for (n, (applies_to, rationale, test, expected)) in [
        (&types, json!("r"), json!("t"), "saved"),
        (
            &types,
            Value::Null,
            json!("t"),
            "RGS_PRINCIPLE_INCOMPLETE rationale",
        ),
        (
            &types,
            json!("r"),
            Value::Null,
            "RGS_PRINCIPLE_INCOMPLETE test",
        ),
        (&json!({}), json!("r"), Value::Null, "saved"),
        (
            &json!({}),
            Value::Null,
            Value::Null,
            "RGS_PRINCIPLE_INCOMPLETE rationale",
        ),
        // A blank text counts as missing, the rationale first.
        (
            &types,
            json!("  "),
            json!(""),
            "RGS_PRINCIPLE_INCOMPLETE rationale",
        ),
        (
            &types,
            json!("r"),
            json!(" \n"),
            "RGS_PRINCIPLE_INCOMPLETE test",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let fields = with(
            draft("N"),
            json!({ "applies_to": applies_to, "rationale": rationale, "test": test }),
        );
        let id = rig.planned(fields.clone()).await;
        let got = change(&rig, id, json!({ "state": "agreed" })).await;
        assert_eq!(outcome(got), expected, "{n}");
        // The same in one write.
        let got = rig.plan(with(fields, json!({ "state": "agreed" }))).await;
        assert_eq!(outcome(got), expected, "{n}");
    }
}

// Scenario Outline: Agreed wording is fixed
// Scenario: Back to draft and changed
// spec: ordin-desktop/components/RegisterService#RGS-AP-3
#[tokio::test]
async fn agreed_wording_is_fixed() {
    let rig = Rig::new().await;
    let other = rig.planned(draft("Reuse first")).await;
    let id = agreed(&rig, draft("Buy before build")).await;
    let wording = [
        json!({ "statement": "We build." }),
        json!({ "test": "Another test." }),
        json!({ "strength": "should" }),
        json!({ "applies_to": { "types": ["application"], "tags": ["core", "new"] } }),
    ];
    for changes in &wording {
        let before = versions(&rig).await;
        let field = changes.as_object().unwrap().keys().next().unwrap();
        let expected = format!("RGS_PRINCIPLE_AGREED {field}");
        assert_eq!(
            outcome(change(&rig, id, changes.clone()).await),
            expected.as_str()
        );
        // Nor in the write that sets the state.
        for state in ["draft", "retired"] {
            let both = with(changes.clone(), json!({ "state": state }));
            assert_eq!(outcome(change(&rig, id, both).await), expected);
        }
        assert_eq!(versions(&rig).await, before);
    }
    for changes in [
        json!({ "implications": ["Look first."] }),
        json!({ "clashes": [{ "principle": other, "note": "n" }] }),
        json!({ "applies_to": { "types": ["platform", "application"], "tags": ["new", "core"] } }),
        json!({ "name": "Buy first", "rationale": "Another.", "area": "business", "code": "P-1" }),
    ] {
        let saved = change(&rig, id, changes).await.unwrap();
        assert_eq!(saved["state"], "agreed");
    }
    change(&rig, id, json!({ "state": "draft" })).await.unwrap();
    for changes in wording {
        assert_eq!(outcome(change(&rig, id, changes).await), "saved");
    }
    // From draft to agreed is a change of state too.
    let both = json!({ "state": "agreed", "statement": "We rent." });
    let got = change(&rig, id, both).await;
    assert_eq!(outcome(got), "RGS_PRINCIPLE_AGREED statement");
}

// Scenario Outline: Error path — what an agent may not do
// spec: ordin-desktop/components/RegisterService#RGS-AP-4
#[tokio::test]
async fn what_an_agent_may_not_do() {
    let rig = Rig::new().await;
    let [a, b, c] = [
        rig.el("application", "A").await,
        rig.el("application", "B").await,
        rig.el("application", "C").await,
    ];
    let work = rig.el("initiative", "Move").await;
    let firm = agreed(&rig, draft("Agreed")).await;
    let judged = rig.planned(draft("Judged")).await;
    let accepted = rig.planned(draft("Accepted")).await;
    let mine = rig.planned(assessment(judged, a, json!({}))).await;
    let excepted = rig.planned(exception(accepted, a)).await;
    let before = versions(&rig).await;
    for fields in [
        with(draft("New"), json!({ "state": "agreed" })),
        with(draft("New"), json!({ "initiatives": [work] })),
        json!({ "id": judged, "state": "retired" }),
        json!({ "id": judged, "state": "agreed" }),
        json!({ "id": judged, "initiatives": [work] }),
        exception(judged, b),
        json!({ "id": excepted, "reason": "Another." }),
        json!({ "id": mine, "note": "Another." }),
    ] {
        let got = rig.plan_as(AGENT, fields.clone()).await;
        assert_eq!(outcome(got), "RGS_PERSON_ONLY", "{fields}");
    }
    for id in [mine, excepted, firm, judged, accepted] {
        assert_eq!(agent_deletes(&rig, id).await, "RGS_PERSON_ONLY");
    }
    assert_eq!(versions(&rig).await, before);

    // What it may: draft, change words, assess, change and delete its own.
    let own = rig.plan_as(AGENT, draft("Own")).await.unwrap().record.id();
    let words = json!({ "id": own, "statement": "We rent.", "patterns": [] });
    rig.plan_as(AGENT, words).await.unwrap();
    let judged_by_it = assessment(own, c, json!({}));
    let judged_by_it = rig.plan_as(AGENT, judged_by_it).await.unwrap().record.id();
    let changed = json!({ "id": judged_by_it, "result": "departs", "note": "Built here." });
    rig.plan_as(AGENT, changed).await.unwrap();
    assert_eq!(agent_deletes(&rig, judged_by_it).await, "");
    assert_eq!(agent_deletes(&rig, own).await, "");
}

// Scenario: Who made an assessment
// spec: ordin-desktop/components/RegisterService#RGS-AP-5
#[tokio::test]
async fn who_made_an_assessment() {
    let rig = Rig::new().await;
    let app = rig.el("application", "Billing").await;
    let principle = rig.planned(draft("Buy before build")).await;
    let claimed = json!({ "made_by": "person", "made_at": "2020-01-01T00:00:00.000Z", "element_name": "Other" });
    let sent = assessment(principle, app, claimed.clone());
    let id = rig.plan_as(AGENT, sent).await.unwrap().record.id();
    let first = read(&rig, id).await;
    assert_eq!(
        (&first["made_by"], &first["element_name"]),
        (&json!("agent"), &json!("Billing"))
    );
    let moment = "SELECT max(recorded_at) FROM register_planning_versions";
    assert_eq!(first["made_at"], lines(&rig, moment).await[0].as_str());

    // A person saves it unchanged: that confirms it.
    let second = change(&rig, id, json!({})).await.unwrap();
    assert_eq!(second["made_by"], "person");
    assert!(second["made_at"].as_str() > first["made_at"].as_str());
    // The principle's state and types do not matter.
    let process = rig.el("process", "Pay").await;
    rig.planned(assessment(principle, process, json!({}))).await;
}

// Scenario Outline: Areas
// spec: ordin-desktop/components/RegisterService#RGS-AP-1
#[tokio::test]
async fn areas_and_the_other_fields() {
    let rig = Rig::new().await;
    for area in [
        "general",
        "business",
        "product",
        "application",
        "data",
        "technology",
        "security",
        "governance",
    ] {
        let parsed: PrincipleArea = serde_json::from_value(json!(area)).unwrap();
        assert!(!parsed.default_types().is_empty());
        let id = rig
            .planned(with(draft(area), json!({ "area": area })))
            .await;
        assert_eq!(read(&rig, id).await["area"], area);
    }
    let [app, gone] = [
        rig.el("application", "A").await,
        rig.el("objective", "O").await,
    ];
    rig.service.delete(gone).await.unwrap();
    let principle = rig.planned(draft("Code")).await;
    let pattern = rig.planned(json!({ "kind": "pattern", "name": "P" })).await;
    let clash = |id| json!([{ "principle": id, "note": "n" }]);
    for (changes, expected) in [
        (
            json!({ "area": "integration" }),
            "RGS_CORE_FIELD_VALUE area",
        ),
        (
            json!({ "applies_to": { "types": ["process", "process"] } }),
            "RGS_CORE_FIELD_VALUE applies_to",
        ),
        (
            json!({ "applies_to": { "tags": ["core"] } }),
            "RGS_CORE_FIELD_VALUE applies_to",
        ),
        (
            json!({ "objectives": [app] }),
            "RGS_PLANNING_REFERENCE objectives",
        ),
        (
            json!({ "objectives": [gone] }),
            "RGS_PLANNING_REFERENCE objectives",
        ),
        (
            json!({ "initiatives": [app] }),
            "RGS_PLANNING_REFERENCE initiatives",
        ),
        (
            json!({ "patterns": [principle] }),
            "RGS_PLANNING_REFERENCE patterns",
        ),
        (
            json!({ "patterns": [RegisterItemId::new()] }),
            "RGS_PLANNING_REFERENCE patterns",
        ),
        (
            json!({ "clashes": clash(pattern) }),
            "RGS_PLANNING_REFERENCE clashes",
        ),
        // Two principles may have one code.
        (json!({ "code": "P-1" }), "saved"),
        (json!({ "code": "P-1", "patterns": [pattern] }), "saved"),
    ] {
        let got = rig.plan(with(draft("N"), changes.clone())).await;
        assert_eq!(outcome(got), expected, "{changes}");
    }
}

// Scenario Outline: Notes
// spec: ordin-desktop/components/RegisterService#RGS-AP-5
#[tokio::test]
async fn notes() {
    let rig = Rig::new().await;
    let principle = rig.planned(draft("Buy before build")).await;
    for (result, note, expected) in [
        ("follows", Value::Null, "saved"),
        ("departs", Value::Null, "RGS_ASSESSMENT_NOTE note"),
        ("not_relevant", Value::Null, "RGS_ASSESSMENT_NOTE note"),
        ("departs", json!(""), "RGS_ASSESSMENT_NOTE note"),
        ("not_relevant", json!("  "), "RGS_ASSESSMENT_NOTE note"),
        ("departs", json!("Built here."), "saved"),
    ] {
        let app = rig.el("application", "A").await;
        let fields = assessment(principle, app, json!({ "result": result, "note": note }));
        assert_eq!(
            outcome(rig.plan(fields.clone()).await),
            expected,
            "{fields}"
        );
    }
}

// Scenario: Error path — a second one
// spec: ordin-desktop/components/RegisterService#RGS-AP-7
// spec: ordin-desktop/components/RegisterService#RGS-AP-1
#[tokio::test]
async fn one_assessment_and_one_exception_for_each_element() {
    let rig = Rig::new().await;
    let [billing, crm] = [
        rig.el("application", "Billing").await,
        rig.el("application", "CRM").await,
    ];
    let principle = rig.planned(draft("Buy before build")).await;
    let other = rig.planned(draft("Reuse first")).await;
    let first = rig.planned(assessment(principle, billing, json!({}))).await;
    let accepted = rig.planned(exception(principle, billing)).await;
    let before = versions(&rig).await;
    for again in [
        assessment(principle, billing, json!({})),
        exception(principle, billing),
    ] {
        assert_eq!(outcome(rig.plan(again).await), "RGS_PLANNING_DUPLICATE");
    }
    // Neither moves to another principle or element.
    for id in [first, accepted] {
        let moved = change(&rig, id, json!({ "principle": other })).await;
        assert_eq!(outcome(moved), "RGS_CORE_FIELD_VALUE principle");
        let moved = change(&rig, id, json!({ "element": crm })).await;
        assert_eq!(outcome(moved), "RGS_CORE_FIELD_VALUE element");
    }
    assert_eq!(versions(&rig).await, before);
    // A deleted one leaves room.
    rig.service.delete(first).await.unwrap();
    rig.planned(assessment(principle, billing, json!({}))).await;
    rig.planned(assessment(other, billing, json!({}))).await;
}

/// Copies a stored record until its principle, or the register, holds `total` of its kind.
async fn fill(rig: &Rig, id: RegisterItemId, total: usize) {
    let sql = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < ?2), \
        new(id) AS (SELECT printf('00000000-0000-7000-8000-%012d', i + ?3) FROM n) \
        INSERT INTO register_planning (register_id, id, record_kind, parent_id, subject_id, body, state, version, provenance, updated_at) \
        SELECT p.register_id, new.id, p.record_kind, p.parent_id, iif(p.subject_id IS NULL, NULL, new.id), \
        iif(p.subject_id IS NULL, json_set(p.body, '$.id', new.id), json_set(p.body, '$.id', new.id, '$.element', new.id)), \
        p.state, 1, p.provenance, p.updated_at FROM register_planning p, new WHERE p.id = ?1";
    let offset: i64 = rig.count("SELECT count(*) FROM register_planning").await;
    sqlx::query(sql)
        .bind(id.to_string())
        .bind(i64::try_from(total - 1).unwrap())
        .bind(offset * 10_000)
        .execute(rig.store.sqlite().unwrap())
        .await
        .unwrap();
}

// spec: ordin-desktop/components/RegisterService#RGS-AP-7
#[tokio::test]
async fn limits_of_principles() {
    let rig = Rig::new().await;
    let [a, b] = [
        rig.el("application", "A").await,
        rig.el("application", "B").await,
    ];
    let principle = rig.planned(draft("Buy before build")).await;
    let judged = rig.planned(assessment(principle, a, json!({}))).await;
    let accepted = rig.planned(exception(principle, a)).await;
    fill(&rig, principle, 200).await;
    fill(&rig, judged, 5_000).await;
    fill(&rig, accepted, 500).await;
    for one_more in [
        draft("One more"),
        assessment(principle, b, json!({})),
        exception(principle, b),
    ] {
        assert_eq!(outcome(rig.plan(one_more).await), "RGS_PLANNING_LIMIT");
    }
    // Deleted ones do not count, and what is there can be changed.
    change(&rig, principle, json!({ "owner_note": "Ana" }))
        .await
        .unwrap();
    rig.service.delete(judged).await.unwrap();
    rig.planned(assessment(principle, b, json!({}))).await;
}

// Scenario: Both sides of a clash
// spec: ordin-desktop/components/RegisterService#RGS-AP-1
#[tokio::test]
async fn both_sides_of_a_clash() {
    let rig = Rig::new().await;
    let b = rig.planned(draft("B")).await;
    let clash = |id, note| json!({ "clashes": [{ "principle": id, "note": note }] });
    let z = rig.planned(with(draft("Z"), clash(b, "Z's note"))).await;
    let a = rig.planned(with(draft("A"), clash(b, "A's note"))).await;
    let found = |detail: PlanningDetail| -> Vec<_> {
        let each = detail.clashed_by.into_iter();
        each.map(|c| (c.id, c.name, c.note)).collect()
    };
    assert_eq!(
        found(detail(&rig, b).await),
        [
            (a, "A".into(), "A's note".into()),
            (z, "Z".into(), "Z's note".to_owned())
        ]
    );
    assert!(detail(&rig, a).await.clashed_by.is_empty());
    let itself = change(&rig, b, clash(b, "n")).await;
    assert_eq!(outcome(itself), "RGS_PLANNING_REFERENCE clashes");

    // A clash with a principle that is gone stays, and says so; so does a pattern.
    let pattern = rig.planned(json!({ "kind": "pattern", "name": "P" })).await;
    change(&rig, a, json!({ "patterns": [pattern] }))
        .await
        .unwrap();
    rig.service.delete(b).await.unwrap();
    rig.service.delete(pattern).await.unwrap();
    let kept = detail(&rig, a).await;
    for (id, name) in [(b, "B"), (pattern, "P")] {
        let named = kept.names.iter().find(|n| n.id == id).unwrap();
        assert_eq!((named.name.as_str(), named.gone), (name, true));
    }
    let saved = change(&rig, a, json!({ "owner_note": "Ana" })).await;
    assert_eq!(saved.unwrap()["clashes"][0]["principle"], json!(b));
    rig.service.delete(z).await.unwrap();
}

// Scenario: Deleting
// spec: ordin-desktop/components/RegisterService#RGS-AP-7
#[tokio::test]
async fn deleting_a_principle_and_deleting_an_element() {
    let rig = Rig::new().await;
    let [a, b] = [
        rig.el("application", "A").await,
        rig.el("application", "B").await,
    ];
    let principle = agreed(&rig, draft("Buy before build")).await;
    let judged = rig.planned(assessment(principle, a, json!({}))).await;
    rig.planned(assessment(principle, b, json!({}))).await;
    let accepted = rig.planned(exception(principle, a)).await;
    // Its exceptions are read with it, its assessments listed.
    let under = detail(&rig, principle).await.children;
    assert_eq!(under.len(), 1);
    assert_eq!(under[0].record.id(), accepted);

    rig.service.delete(a).await.unwrap();
    for id in [judged, accepted] {
        let kept = detail(&rig, id).await;
        let named = kept.names.iter().find(|n| n.id == a).unwrap();
        assert_eq!((named.name.as_str(), named.gone), ("A", true));
        let saved = change(&rig, id, json!({})).await.unwrap();
        assert_eq!(saved["element_name"], "A");
    }

    let live = "SELECT count(*) FROM register_planning WHERE state != 'removed'";
    assert_eq!(rig.count(live).await, 4);
    rig.service.delete(principle).await.unwrap();
    assert_eq!(rig.count(live).await, 0);
    let moments = "SELECT count(DISTINCT updated_at) FROM register_planning";
    assert_eq!(rig.count(moments).await, 1);
}

// Scenario: Edge case — must becomes should
// spec: ordin-desktop/components/RegisterService#RGS-AP-6
#[tokio::test]
async fn must_becomes_should() {
    let rig = Rig::new().await;
    let [a, b] = [
        rig.el("application", "A").await,
        rig.el("application", "B").await,
    ];
    let principle = agreed(&rig, draft("Buy before build")).await;
    let accepted = rig.planned(exception(principle, a)).await;
    for changes in [
        json!({ "state": "draft" }),
        json!({ "strength": "should" }),
        json!({ "state": "agreed" }),
    ] {
        change(&rig, principle, changes).await.unwrap();
    }
    let new = rig.plan(exception(principle, b)).await;
    assert_eq!(outcome(new), "RGS_PRINCIPLE_EXCEPTION principle");
    // The one that is there is kept and can be changed.
    let kept = change(&rig, accepted, json!({ "reason": "Later." })).await;
    assert_eq!(kept.unwrap()["reason"], "Later.");
}

// Scenario: Existing reads do not change
// spec: ordin-desktop/components/RegisterService#RGS-AP-1
#[tokio::test]
async fn existing_reads_do_not_see_principles() {
    let (rig, target) = filled().await;
    migrate(&rig.store, RegisterService::migrations())
        .await
        .unwrap();
    let search = || async {
        let found = rig.service.search(SearchRequest::all(Tier::Local)).await;
        serde_json::to_value(found.unwrap()).unwrap()
    };
    let before = (answers(&rig, target).await, search().await);
    let app = "SELECT id FROM register_items WHERE register_id = '00000000-0000-7000-8000-000000000001' AND core_type = 'application'";
    let app = RegisterItemId::parse(&lines(&rig, app).await[0]).unwrap();
    rig.principle(app).await;
    assert_eq!((answers(&rig, target).await, search().await), before);
}

/// Puts the other side of a conflict on a record, as a pull does.
async fn conflicting(rig: &Rig, id: RegisterItemId, theirs: &Value) {
    let pool = rig.store.sqlite().unwrap();
    sqlx::query(
        "UPDATE register_planning SET state = 'conflicting', base_revision = 1 WHERE id = ?",
    )
    .bind(id.to_string())
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO register_planning_conflicts (register_id, record_id, theirs, theirs_revision) VALUES (?, ?, ?, 2)")
        .bind(FIRST)
        .bind(id.to_string())
        .bind(theirs.to_string())
        .execute(pool)
        .await
        .unwrap();
}

async fn settle(rig: &Rig, id: RegisterItemId, choices: &[(&str, Choice)]) -> Value {
    let choices = choices.iter().map(|(field, choice)| FieldChoice {
        field: (*field).into(),
        choice: choice.clone(),
    });
    let out = rig.service.resolve_planning(id, choices.collect()).await;
    serde_json::to_value(out.unwrap().record).unwrap()
}

// spec: ordin-desktop/components/RegisterService#RGS-AP-11
#[tokio::test]
async fn the_time_of_the_version_that_was_chosen() {
    use Choice::{KeepMine, TakeTheirs};
    let rig = Rig::new().await;
    let late = "2027-05-05T05:05:05.005Z";
    let id = agreed(&rig, draft("Buy before build")).await;
    let edit = |value: Value| Choice::Edit { value };
    let theirs = json!({ "statement": "We rent.", "agreed_at": late });
    for (choice, theirs_at) in [
        (TakeTheirs, Some(true)),
        (KeepMine, Some(false)),
        (edit(json!("We borrow.")), None),
    ] {
        let mine = read(&rig, id).await;
        conflicting(&rig, id, &with(mine.clone(), theirs.clone())).await;
        // The time is not a field to choose.
        let conflict = detail(&rig, id).await.conflict.unwrap();
        assert_eq!(conflict.fields, ["statement"]);
        let settled = settle(&rig, id, &[("statement", choice)]).await;
        match theirs_at {
            Some(true) => assert_eq!(settled["agreed_at"], late),
            Some(false) => assert_eq!(settled["agreed_at"], mine["agreed_at"]),
            None => {
                assert_ne!(settled["agreed_at"], late);
                assert_ne!(settled["agreed_at"], mine["agreed_at"]);
            }
        }
        // The next round starts from the first wording.
        for changes in [
            json!({ "state": "draft" }),
            json!({ "statement": "We buy." }),
            json!({ "state": "agreed" }),
        ] {
            change(&rig, id, changes).await.unwrap();
        }
    }

    let theirs =
        json!({ "result": "follows", "note": "Theirs.", "made_at": late, "made_by": "person" });
    for (result, note, made_by, theirs_at) in [
        (TakeTheirs, TakeTheirs, "person", Some(true)),
        (KeepMine, KeepMine, "agent", Some(false)),
        (KeepMine, TakeTheirs, "person", None),
    ] {
        let app = rig.el("application", "Billing").await;
        let first = assessment(id, app, json!({ "result": "departs", "note": "Mine." }));
        let judged = rig.plan_as(AGENT, first).await.unwrap().record.id();
        let mine = read(&rig, judged).await;
        conflicting(&rig, judged, &with(mine.clone(), theirs.clone())).await;
        let conflict = detail(&rig, judged).await.conflict.unwrap();
        assert_eq!(conflict.fields, ["note", "result"]);
        let settled = settle(&rig, judged, &[("result", result), ("note", note)]).await;
        assert_eq!(settled["made_by"], made_by);
        match theirs_at {
            Some(true) => assert_eq!(settled["made_at"], late),
            Some(false) => assert_eq!(settled["made_at"], mine["made_at"]),
            None => {
                assert_ne!(settled["made_at"], late);
                assert_ne!(settled["made_at"], mine["made_at"]);
            }
        }
    }
}

async fn preview(rig: &Rig, file: &Value) -> ImportPreview {
    let bytes = serde_json::to_vec(file).unwrap();
    rig.service.read_import(bytes).await.unwrap()
}

// spec: ordin-desktop/components/RegisterService#RGS-AP-3
#[tokio::test]
async fn an_import_and_an_agreed_wording() {
    let rig = Rig::new().await;
    agreed(&rig, draft("Buy before build")).await;
    let file = rig.service.export_file().await.unwrap();
    let file: Value = serde_json::from_slice(&file.bytes).unwrap();
    for (changes, expected) in [
        (json!({ "statement": "We rent." }), "RGS_PRINCIPLE_AGREED"),
        (json!({ "agreed_at": null }), "RGS_CORE_FIELD_VALUE"),
        (
            json!({ "statement": "We rent.", "agreed_at": "2027-05-05T05:05:05.005Z" }),
            "",
        ),
        (json!({ "owner_note": "Ana" }), ""),
    ] {
        let mut other = file.clone();
        other["planning"][0] = with(other["planning"][0].clone(), changes.clone());
        let seen = preview(&rig, &other).await;
        let codes: Vec<&str> = seen.refused.iter().map(|r| r.reason.as_str()).collect();
        let expected: Vec<&str> = Some(expected)
            .filter(|e| !e.is_empty())
            .into_iter()
            .collect();
        assert_eq!(codes, expected, "{changes}");
        assert_eq!(seen.changed, u32::from(expected.is_empty()), "{changes}");
    }
    assert_eq!(preview(&rig, &file).await.changed, 0);
}
