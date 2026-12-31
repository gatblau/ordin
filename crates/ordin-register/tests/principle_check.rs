//! The check of the architecture principles (RegisterService.md RGS-AP-8 to RGS-AP-10), through the
//! service's public interface.

mod support;

use std::time::Instant;

use ordin_register::{PlanningActor, RegisterError, ReportAnswer, ReportKey};
use ordin_types::domain::register::Tier;
use ordin_types::RegisterItemId;
use serde_json::{json, Value};
use support::{figure, Rig};

/// `fields` with `changes` written over them.
fn with(mut fields: Value, changes: Value) -> Value {
    for (key, value) in changes.as_object().unwrap() {
        fields[key] = value.clone();
    }
    fields
}

/// An agreed principle for applications.
async fn principle(rig: &Rig, name: &str, changes: Value) -> RegisterItemId {
    let fields = json!({ "kind": "principle", "name": name, "statement": "We buy.", "rationale": "It is cheaper.",
        "test": "A product was looked for first.", "applies_to": { "types": ["application"] }, "state": "agreed" });
    rig.planned(with(fields, changes)).await
}

async fn assess(
    rig: &Rig,
    principle: RegisterItemId,
    element: RegisterItemId,
    result: &str,
) -> RegisterItemId {
    rig.planned(
        json!({ "kind": "principle_assessment", "principle": principle, "element": element,
        "result": result, "note": "Seen." }),
    )
    .await
}

async fn accept(
    rig: &Rig,
    principle: RegisterItemId,
    element: RegisterItemId,
    ends_on: &str,
) -> Result<(), RegisterError> {
    let fields = json!({ "kind": "principle_exception", "principle": principle, "element": element,
        "reason": "It is replaced.", "ends_on": ends_on });
    rig.plan(fields).await.map(drop)
}

/// Sends the whole record again with `changes`, as the form does.
async fn change(rig: &Rig, id: RegisterItemId, changes: Value) {
    let detail = rig.service.get_planning(Tier::Local, id).await.unwrap();
    let fields = serde_json::to_value(&detail.record.record).unwrap();
    rig.planned(with(fields, changes)).await;
}

async fn check(rig: &Rig, params: Value) -> ReportAnswer {
    rig.report(ReportKey::PrincipleCheck, params).await.unwrap()
}

fn rows(report: &ReportAnswer) -> &Vec<Value> {
    figure(report, "rows").as_array().unwrap()
}

/// The element and the result of every row.
fn stands(report: &ReportAnswer) -> Vec<(&str, &str)> {
    rows(report)
        .iter()
        .map(|r| {
            let element = r["element"]["name"].as_str().unwrap();
            (element, r["result"].as_str().unwrap())
        })
        .collect()
}

// Scenario Outline: The check, one row of the table at a time
// spec: ordin-desktop/components/RegisterService#RGS-AP-8
#[tokio::test]
async fn the_check_one_row_of_the_table_at_a_time() {
    let rig = Rig::new().await;
    for (n, (strength, assessed, ends_on, result)) in [
        ("must", Some("follows"), None, "follows"),
        ("must", Some("follows"), Some("2027-12-31"), "follows"),
        ("must", Some("not_relevant"), None, "not_relevant"),
        ("must", Some("departs"), Some("2027-03-31"), "accepted"),
        ("must", None, Some("2027-12-31"), "accepted"),
        ("must", Some("departs"), Some("2027-03-30"), "departs"),
        ("must", None, Some("2027-03-30"), "departs"),
        ("must", Some("departs"), None, "departs"),
        ("should", Some("departs"), None, "departs_explained"),
        ("should", None, Some("2027-12-31"), "not_assessed"),
        ("must", None, None, "not_assessed"),
    ]
    .into_iter()
    .enumerate()
    {
        rig.set_today("2027-01-01");
        let tag = format!("case-{n}");
        let element = json!({ "core_type": "application", "name": "App", "tags": [tag] });
        let element = rig.element(element).await.unwrap().element.id;
        let applies = json!({ "types": ["application"], "tags": [tag] });
        let p = principle(&rig, "P", json!({ "applies_to": applies })).await;
        if let Some(assessed) = assessed {
            assess(&rig, p, element, assessed).await;
        }
        if let Some(ends_on) = ends_on {
            accept(&rig, p, element, ends_on).await.unwrap();
        }
        if strength == "should" {
            change(&rig, p, json!({ "state": "draft" })).await;
            change(&rig, p, json!({ "strength": "should" })).await;
            change(&rig, p, json!({ "state": "agreed" })).await;
        }
        rig.set_today("2027-03-31");
        let report = check(&rig, json!({ "principle": p })).await;
        assert_eq!(stands(&report), [("App", result)], "case {n}");
        let summary = &figure(&report, "summary")[0];
        for of in [
            "follows",
            "not_relevant",
            "accepted",
            "departs",
            "departs_explained",
            "not_assessed",
        ] {
            assert_eq!(summary[of], u8::from(of == result), "case {n}: {of}");
        }
        assert_eq!(summary["total"], 1);
        let row = &rows(&report)[0];
        assert_eq!(row["assessment"]["result"], json!(assessed));
        assert_eq!(row["exception"]["ends_on"], json!(ends_on));
        if let Some(ends_on) = ends_on {
            assert_eq!(row["exception"]["ended"], ends_on == "2027-03-30");
        }
    }
}

// Scenario Outline: What has no row
// spec: ordin-desktop/components/RegisterService#RGS-AP-8
#[tokio::test]
async fn what_has_no_row() {
    let rig = Rig::new().await;
    let app = json!({ "core_type": "application", "name": "App", "tags": ["core"] });
    let app = rig.element(app).await.unwrap().element.id;
    let p = principle(&rig, "P", json!({})).await;
    let empty = |report: &ReportAnswer| (rows(report).len(), figure(report, "summary").clone());

    // A tag that differs in case only is another tag.
    let tagged = json!({ "applies_to": { "types": ["application"], "tags": ["Core"] } });
    let tagged = principle(&rig, "Tagged", tagged).await;
    let report = check(&rig, json!({ "principle": tagged })).await;
    assert!(rows(&report).is_empty());
    assert_eq!(figure(&report, "summary")[0]["total"], 0);

    let guidance = principle(&rig, "Guidance", json!({ "applies_to": { "types": [] } })).await;
    let drafted = principle(&rig, "Draft", json!({})).await;
    assess(&rig, drafted, app, "departs").await;
    change(&rig, drafted, json!({ "state": "draft" })).await;
    let retired = principle(&rig, "Retired", json!({})).await;
    change(&rig, retired, json!({ "state": "retired" })).await;
    for id in [guidance, drafted, retired] {
        let report = check(&rig, json!({ "principle": id })).await;
        assert_eq!(empty(&report), (0, json!([])));
    }

    assess(&rig, p, app, "departs").await;
    let old = rig.el("application", "Old").await;
    assess(&rig, p, old, "departs").await;
    rig.edit(
        old,
        json!({ "core_type": "application", "name": "Old", "status": "archived" }),
    )
    .await
    .unwrap();
    let gone = rig.el("application", "Gone").await;
    assess(&rig, p, gone, "departs").await;
    rig.service.delete(gone).await.unwrap();
    rig.el("platform", "Of another type").await;
    let report = check(&rig, json!({ "principle": p })).await;
    assert_eq!(stands(&report), [("App", "departs")]);
}

// spec: ordin-desktop/components/RegisterService#RGS-AP-8
#[tokio::test]
async fn what_the_check_refuses() {
    let rig = Rig::new().await;
    let app = rig.el("application", "App").await;
    let target = rig.target("T", "2028-12-31").await;
    let p = principle(&rig, "P", json!({})).await;
    let ask = |params: Value| rig.report(ReportKey::PrincipleCheck, params);
    for (params, at) in [
        (json!({ "area": "integration" }), "area"),
        (json!({ "results": ["unknown"] }), "results"),
        (json!({ "results": "departs" }), "results"),
        (json!({ "element": app, "target": target }), "target"),
        (json!({ "element": app, "initiative": app }), "initiative"),
        (json!({ "target": target, "initiative": app }), "initiative"),
        (json!({ "pattern": app }), "pattern"),
    ] {
        let error = ask(params.clone()).await.unwrap_err();
        let found = (error.code(), error.at());
        assert_eq!(found, ("RGS_REPORT_PARAM", Some(at)), "{params}");
    }
    let archived = rig.el("application", "Old").await;
    let fields = json!({ "core_type": "application", "name": "Old", "status": "archived" });
    rig.edit(archived, fields).await.unwrap();
    for params in [
        json!({ "principle": app }),
        json!({ "principle": RegisterItemId::new() }),
        json!({ "element": p }),
        json!({ "element": archived }),
        json!({ "target": p }),
        json!({ "initiative": app }),
    ] {
        let error = ask(params.clone()).await.unwrap_err();
        assert_eq!(error, RegisterError::NotFound, "{params}");
    }
}

// spec: ordin-desktop/components/RegisterService#RGS-AP-9
#[tokio::test]
async fn the_order_the_filters_and_the_counts() {
    let rig = Rig::new().await;
    let [a, b, c, _] = [
        rig.el("application", "A").await,
        rig.el("application", "B").await,
        rig.el("application", "C").await,
        rig.el("application", "D").await,
    ];
    let secure = principle(&rig, "Secure", json!({ "area": "security" })).await;
    let zebra = principle(&rig, "Zebra", json!({})).await;
    let buy = principle(&rig, "Buy", json!({ "code": "P-04" })).await;
    assess(&rig, buy, a, "follows").await;
    let by_agent = json!({ "kind": "principle_assessment", "principle": buy, "element": b,
        "result": "not_relevant", "note": "Rented." });
    rig.plan_as(PlanningActor::Agent, by_agent).await.unwrap();
    assess(&rig, buy, c, "departs").await;

    let all = check(&rig, json!({})).await;
    let summary = figure(&all, "summary").as_array().unwrap();
    let listed: Vec<_> = summary
        .iter()
        .map(|s| s["principle"]["id"].clone())
        .collect();
    assert_eq!(listed, [json!(buy), json!(zebra), json!(secure)]);
    assert_eq!(
        summary[0],
        json!({ "principle": { "id": buy, "name": "Buy", "code": "P-04", "area": "general", "strength": "must" },
            "follows": 1, "not_relevant": 1, "accepted": 0, "departs": 1, "departs_explained": 0, "not_assessed": 1,
            "total": 4, "by_agent": 1, "earlier_wording": 0, "suggested": 0 })
    );
    let in_order = [
        ("C", "departs"),
        ("D", "not_assessed"),
        ("B", "not_relevant"),
        ("A", "follows"),
    ];
    assert_eq!(stands(&all)[..4], in_order);
    assert_eq!(rows(&all).len(), 12);

    let some = json!({ "principle": buy, "results": ["follows", "departs"] });
    let some = check(&rig, some).await;
    assert_eq!(stands(&some), [("C", "departs"), ("A", "follows")]);
    assert_eq!(figure(&some, "summary")[0], summary[0]);
    let security = check(&rig, json!({ "area": "security" })).await;
    assert_eq!(figure(&security, "summary").as_array().unwrap().len(), 1);
    assert_eq!(rows(&security).len(), 4);
}

// Scenario: An earlier wording
// spec: ordin-desktop/components/RegisterService#RGS-AP-9
#[tokio::test]
async fn an_earlier_wording() {
    let rig = Rig::new().await;
    let app = rig.el("application", "App").await;
    let p = principle(&rig, "P", json!({})).await;
    assess(&rig, p, app, "follows").await;
    let fields = json!({ "core_type": "application", "name": "App", "description": "New." });
    rig.edit(app, fields).await.unwrap();
    let report = check(&rig, json!({})).await;
    let row = &rows(&report)[0];
    assert_eq!(row["assessment"]["earlier_wording"], false);
    let time = |v: &Value| v.as_str().unwrap().to_owned();
    assert!(time(&row["element_changed_at"]) > time(&row["assessment"]["made_at"]));

    change(&rig, p, json!({ "state": "draft" })).await;
    change(&rig, p, json!({ "statement": "We rent." })).await;
    change(&rig, p, json!({ "state": "agreed" })).await;
    let report = check(&rig, json!({})).await;
    assert_eq!(rows(&report)[0]["assessment"]["earlier_wording"], true);
    assert_eq!(figure(&report, "summary")[0]["earlier_wording"], 1);
}

// Scenario: A suggestion is not a result
// spec: ordin-desktop/components/RegisterService#RGS-AP-9
#[tokio::test]
async fn a_suggestion_is_not_a_result() {
    let rig = Rig::new().await;
    let app = rig.el("application", "App").await;
    let database = rig.el("it_component", "Database").await;
    let queue = rig.el("it_component", "Queue").await;
    let uses_queue = rig.relate("uses", app, queue).await.unwrap().relation.id;
    rig.relate("uses", app, database).await.unwrap();
    let mut patterns = Vec::new();
    // Both are met; the one without a required role never counts.
    for name in ["No required role", "Web", "Zoned"] {
        let pattern = rig
            .planned(json!({ "kind": "pattern", "name": name }))
            .await;
        rig.planned(json!({ "kind": "pattern_following", "pattern": pattern, "application": app }))
            .await;
        patterns.push(pattern);
    }
    let role = |pattern: RegisterItemId, name: &str, approved: RegisterItemId| {
        json!({ "kind": "pattern_role", "pattern": pattern, "name": name, "required": true,
            "expects": "it_component", "approved": [approved] })
    };
    rig.planned(role(patterns[1], "Stores", database)).await;
    let queues = rig.planned(role(patterns[1], "Queues", queue)).await;
    rig.planned(role(patterns[2], "Stores", database)).await;
    let p = principle(&rig, "P", json!({ "patterns": patterns })).await;

    let report = check(&rig, json!({})).await;
    assert_eq!(stands(&report), [("App", "not_assessed")]);
    let web = json!({ "pattern": { "id": patterns[1], "name": "Web" } });
    assert_eq!(rows(&report)[0]["suggestion"], web);
    let summary = &figure(&report, "summary")[0];
    assert_eq!(
        (&summary["suggested"], &summary["follows"]),
        (&json!(1), &json!(0))
    );

    // One required role is met by an exception instead.
    change(&rig, p, json!({ "patterns": [patterns[0], patterns[1]] })).await;
    rig.service.delete(uses_queue).await.unwrap();
    let list = json!({ "tier": "local", "kind": "pattern_following", "parent": patterns[1] });
    let list = serde_json::from_value(list).unwrap();
    let following = rig.service.list_planning(list).await.unwrap().items[0]
        .record
        .id();
    rig.planned(
        json!({ "kind": "pattern_exception", "following": following, "role": queues,
        "reason": "Later.", "ends_on": "2027-12-31" }),
    )
    .await;
    let report = check(&rig, json!({})).await;
    assert_eq!(rows(&report)[0]["suggestion"], json!(null));
    assert_eq!(figure(&report, "summary")[0]["suggested"], 0);

    // An archived pattern suggests nothing, and neither does a met one for an assessed element.
    change(&rig, p, json!({ "patterns": [patterns[2]] })).await;
    let report = check(&rig, json!({})).await;
    assert_eq!(rows(&report)[0]["suggestion"]["pattern"]["name"], "Zoned");
    change(&rig, patterns[2], json!({ "status": "archived" })).await;
    let report = check(&rig, json!({})).await;
    assert_eq!(rows(&report)[0]["suggestion"], json!(null));
    change(&rig, patterns[2], json!({ "status": "active" })).await;
    assess(&rig, p, app, "departs").await;
    let report = check(&rig, json!({})).await;
    assert_eq!(rows(&report)[0]["suggestion"], json!(null));
}

// Scenario: One target and one initiative
// spec: ordin-desktop/components/RegisterService#RGS-AP-10
#[tokio::test]
async fn one_element_one_target_and_one_initiative() {
    let rig = Rig::new().await;
    let billing = rig.el("application", "Billing").await;
    let next = rig.el("application", "Next").await;
    rig.el("application", "Other").await;
    let work = rig.el("initiative", "Work").await;
    let changes = rig
        .relate("changes", work, billing)
        .await
        .unwrap()
        .relation
        .id;
    let target = rig.target("T", "2028-12-31").await;
    rig.planned(
        json!({ "kind": "target_line", "target": target, "outcome": "replace", "item": billing, "replacement": next }),
    )
    .await;
    let p = principle(&rig, "P", json!({})).await;
    assess(&rig, p, billing, "departs").await;
    let versions = "SELECT (SELECT count(*) FROM register_versions) + (SELECT count(*) FROM register_planning_versions)";
    let before = rig.count(versions).await;

    let departs = ("Billing", "departs");
    let report = check(&rig, json!({ "element": billing })).await;
    assert_eq!(stands(&report), [departs]);
    assert_eq!(figure(&report, "summary")[0]["total"], 1);
    let report = check(&rig, json!({ "target": target })).await;
    assert_eq!(stands(&report), [departs, ("Next", "not_assessed")]);
    let report = check(&rig, json!({ "initiative": work })).await;
    assert_eq!(stands(&report), [departs]);
    assert_eq!(rig.count(versions).await, before);

    // A change that ends today still counts, and one that ended yesterday does not.
    let ends = json!({ "id": changes, "kind": "changes", "from": work, "to": billing, "valid_to": "2027-01-01" });
    let relation = serde_json::from_value(ends).unwrap();
    rig.service
        .upsert_relation(relation, None, Default::default())
        .await
        .unwrap();
    let report = check(&rig, json!({ "initiative": work })).await;
    assert_eq!(stands(&report), [departs]);
    rig.set_today("2027-01-02");
    let report = check(&rig, json!({ "initiative": work })).await;
    assert!(rows(&report).is_empty());
}

// spec: ordin-desktop/components/RegisterService#RGS-AP-7
#[tokio::test]
async fn of_two_assessments_the_published_one_is_read() {
    let rig = Rig::new().await;
    let app = rig.el("application", "App").await;
    let p = principle(&rig, "P", json!({})).await;
    let mine = assess(&rig, p, app, "follows").await;
    // As a pull leaves it: a second one with a higher id. It was edited here since, so the record
    // itself reads as local.
    let theirs = RegisterItemId::new();
    let copy = "INSERT INTO register_planning (register_id, id, record_kind, parent_id, subject_id, body, state, base_revision, version, provenance, updated_at) \
        SELECT register_id, ?2, record_kind, parent_id, subject_id, json_set(body, '$.id', ?2, '$.result', 'departs'), 'edited', ?3, 1, 'local', updated_at \
        FROM register_planning WHERE id = ?1";
    let pool = rig.store.sqlite().unwrap();
    sqlx::query(copy)
        .bind(mine.to_string())
        .bind(theirs.to_string())
        .bind(3)
        .execute(pool)
        .await
        .unwrap();
    let report = check(&rig, json!({})).await;
    assert_eq!(stands(&report), [("App", "departs")]);
    let row = &rows(&report)[0];
    assert_eq!(row["assessment"]["id"], json!(theirs));
    assert_eq!(row["second"], json!(mine));

    // Between two alike, the lower id.
    let alike = "UPDATE register_planning SET base_revision = NULL WHERE id = ?";
    let alike = sqlx::query(alike).bind(theirs.to_string());
    alike.execute(pool).await.unwrap();
    let report = check(&rig, json!({})).await;
    assert_eq!(stands(&report), [("App", "follows")]);
    assert_eq!(rows(&report)[0]["second"], json!(theirs));
}

/// 5,000 applications with a version each, 20 principles that apply to all of them, and 20,000
/// assessments: 1,000 of each principle.
async fn large() -> (Rig, RegisterItemId) {
    let rig = Rig::new().await;
    let app = rig.el("application", "App").await;
    let first = principle(&rig, "P", json!({})).await;
    let judged = assess(&rig, first, app, "departs").await;
    let numbers = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < ?2)";
    let id = |group: u8| format!("printf('00000000-0000-7000-800{group}-%012d', i)");
    let (el, pr, asm) = (id(1), id(2), id(3));
    let pool = rig.store.sqlite().unwrap();
    for (sql, from, count) in [
        (format!("INSERT INTO register_items (register_id, id, item_kind, core_type, body, state, version, provenance, updated_at) \
            SELECT register_id, {el}, item_kind, core_type, json_set(body, '$.id', {el}, '$.name', 'App ' || i), state, 1, provenance, updated_at \
            FROM register_items, n WHERE id = ?1"), app, 4_999),
        (format!("INSERT INTO register_versions (register_id, item_id, version, body, recorded_at) \
            SELECT register_id, {el}, 1, body, recorded_at FROM register_versions, n WHERE item_id = ?1"), app, 4_999),
        (format!("INSERT INTO register_planning (register_id, id, record_kind, body, state, version, provenance, updated_at) \
            SELECT register_id, {pr}, record_kind, json_set(body, '$.id', {pr}, '$.name', 'P ' || i), state, 1, provenance, updated_at \
            FROM register_planning, n WHERE id = ?1"), first, 20),
        (format!("INSERT INTO register_planning (register_id, id, record_kind, parent_id, subject_id, body, state, version, provenance, updated_at) \
            SELECT register_id, {asm}, record_kind, p, e, json_set(body, '$.id', {asm}, '$.principle', p, '$.element', e), state, 1, provenance, updated_at \
            FROM (SELECT r.*, n.i, printf('00000000-0000-7000-8002-%012d', (n.i - 1) % 20 + 1) AS p, \
                printf('00000000-0000-7000-8001-%012d', (n.i - 1) / 20 + 1) AS e FROM register_planning r, n WHERE r.id = ?1)"), judged, 20_000),
    ] {
        sqlx::query(sqlx::AssertSqlSafe(format!("{numbers} {sql}")))
            .bind(from.to_string())
            .bind(count)
            .execute(pool)
            .await
            .unwrap();
    }
    rig.service.delete(first).await.unwrap();
    (rig, app)
}

// Scenario: Edge case — a large register
// spec: ordin-desktop/components/RegisterService#RGS-AP-9
#[tokio::test]
async fn a_large_register() {
    let (rig, _) = large().await;
    let report = check(&rig, json!({})).await;
    let summary = figure(&report, "summary").as_array().unwrap();
    assert_eq!(summary.len(), 20);
    for of in summary {
        let counts = (&of["total"], &of["departs"], &of["not_assessed"]);
        assert_eq!(counts, (&json!(5_000), &json!(1_000), &json!(4_000)));
    }
    assert_eq!((rows(&report).len(), report.truncated), (2_000, true));
}

/// Run alone, like the other speed tests.
#[tokio::test]
async fn principle_check_over_the_large_register() {
    let (rig, app) = large().await;
    support::four_more(&rig.store).await;
    for (params, most) in [(json!({}), 1_000), (json!({ "element": app }), 200)] {
        let mut times = Vec::new();
        for _ in 0..20 {
            let started = Instant::now();
            check(&rig, params.clone()).await;
            times.push(started.elapsed().as_millis());
        }
        times.sort_unstable();
        println!("{params}: {times:?} ms");
        assert!(times[18] < most, "{params} p95 {} ms", times[18]);
    }
}
