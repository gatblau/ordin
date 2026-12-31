//! Pattern connections, the target picture, the order of initiatives, the register file, deleting many
//! and extra fields on the local tier (RegisterService.md RGS-TP-15 to RGS-TP-18, RGS-IO-1 to RGS-IO-6).

mod support;

use std::time::Instant;

use ordin_register::{
    DeleteCount, DeleteWhat, ImportChange, ImportDone, ImportPreview, PlanningActor, RegisterError,
    ReportKey,
};
use ordin_types::domain::register::planning::{PlanningKind, PlanningRecord};
use ordin_types::domain::register::{CoreType, ExtraFieldDecl, FieldKey, Tier};
use ordin_types::RegisterItemId;
use serde_json::{json, Value};
use support::{figure, Rig};

fn code<T: std::fmt::Debug>(got: Result<T, RegisterError>) -> &'static str {
    got.expect_err("a refusal").code()
}

struct Pattern {
    id: RegisterItemId,
    service: RegisterItemId,
    database: RegisterItemId,
}

async fn role(rig: &Rig, pattern: RegisterItemId, name: &str, more: Value) -> RegisterItemId {
    let mut fields = json!({ "kind": "pattern_role", "pattern": pattern, "name": name, "required": true, "expects": "it_component" });
    for (key, value) in more.as_object().unwrap() {
        fields[key] = value.clone();
    }
    rig.planned(fields).await
}

async fn pattern(rig: &Rig) -> Pattern {
    let id = rig
        .planned(json!({ "kind": "pattern", "name": "Web application", "application_place": { "column": 0, "row": 1 } }))
        .await;
    Pattern {
        id,
        service: role(rig, id, "Service", json!({ "expects": "application" })).await,
        database: role(
            rig,
            id,
            "Database",
            json!({ "block": "data_store", "place": { "column": 23, "row": 0 } }),
        )
        .await,
    }
}

fn link(
    pattern: RegisterItemId,
    from: Option<RegisterItemId>,
    to: Option<RegisterItemId>,
    kind: &str,
) -> Value {
    json!({ "kind": "pattern_link", "pattern": pattern, "from": from, "to": to, "link": kind })
}

// Scenario: Happy path — a pattern with connections
// spec: ordin-desktop/components/RegisterService#RGS-TP-15
#[tokio::test]
async fn a_pattern_with_connections() {
    let rig = Rig::new().await;
    let p = pattern(&rig).await;
    let check = || async {
        let answer = rig
            .report(ReportKey::PatternCheck, json!({ "pattern": p.id }))
            .await;
        answer
            .unwrap()
            .figures
            .iter()
            .map(|f| f.value.clone())
            .collect::<Vec<_>>()
    };
    let before = check().await;
    let calls = rig
        .planned(link(p.id, None, Some(p.service), "calls"))
        .await;
    // An agent draws connections as it writes roles.
    let mut stores = link(p.id, Some(p.service), Some(p.database), "stores_in");
    stores["label"] = json!("SQL");
    let stores = rig
        .plan_as(PlanningActor::Agent, stores)
        .await
        .unwrap()
        .record
        .id();
    let detail = rig.service.get_planning(Tier::Local, p.id).await.unwrap();
    let links: Vec<_> = detail
        .children
        .iter()
        .filter_map(|c| match &c.record {
            PlanningRecord::PatternLink(l) => Some((l.id, l.from, l.to)),
            _ => None,
        })
        .collect();
    assert_eq!(
        links,
        [
            (calls, None, Some(p.service)),
            (stores, Some(p.service), Some(p.database))
        ]
    );
    assert_eq!(check().await, before);
    // The same ends and kind once; another kind, or the other way round, is another connection.
    rig.planned(link(p.id, Some(p.service), Some(p.database), "calls"))
        .await;
    rig.planned(link(p.id, Some(p.database), Some(p.service), "stores_in"))
        .await;
}

// Scenario Outline: Error path — a connection that is refused
// spec: ordin-desktop/components/RegisterService#RGS-TP-15
#[tokio::test]
async fn a_connection_that_is_refused() {
    let rig = Rig::new().await;
    let (p, other) = (pattern(&rig).await, pattern(&rig).await);
    rig.planned(link(p.id, None, Some(p.service), "calls"))
        .await;
    let total = || rig.count("SELECT count(*) FROM register_planning");
    let before = total().await;
    let value = "RGS_CORE_FIELD_VALUE";
    for (ends, want, at) in [
        ((None, None), value, "to"),
        ((Some(p.service), Some(p.service)), value, "to"),
        (
            (Some(p.service), Some(other.service)),
            "RGS_PLANNING_REFERENCE",
            "to",
        ),
        (
            (Some(p.id), Some(p.service)),
            "RGS_PLANNING_REFERENCE",
            "from",
        ),
        ((None, Some(p.service)), "RGS_PLANNING_DUPLICATE", ""),
    ] {
        let error = rig
            .plan(link(p.id, ends.0, ends.1, "calls"))
            .await
            .unwrap_err();
        assert_eq!(
            (error.code(), error.at().unwrap_or("")),
            (want, at),
            "{ends:?}"
        );
    }
    for (kind, field) in [("pattern", "application_place"), ("pattern_role", "place")] {
        let mut fields = json!({ "kind": kind, "name": "N", field: { "column": 24, "row": 0 } });
        if kind == "pattern_role" {
            fields["pattern"] = json!(p.id);
            fields["required"] = json!(true);
            fields["expects"] = json!("application");
        }
        let error = rig.plan(fields).await.unwrap_err();
        assert_eq!((error.code(), error.at()), (value, Some(field)));
    }
    assert_eq!(total().await, before);
}

// Scenario: Edge case — a role takes its connections with it
// spec: ordin-desktop/components/RegisterService#RGS-TP-15
#[tokio::test]
async fn a_role_and_a_pattern_take_their_connections_along() {
    let rig = Rig::new().await;
    let p = pattern(&rig).await;
    rig.planned(link(p.id, None, Some(p.service), "calls"))
        .await;
    rig.planned(link(p.id, Some(p.service), Some(p.database), "stores_in"))
        .await;
    let kept = rig
        .planned(link(p.id, None, Some(p.database), "runs_on"))
        .await;
    rig.service.delete(p.service).await.unwrap();
    let live = "SELECT count(*) FROM register_planning WHERE record_kind = 'pattern_link' AND state = 'new'";
    assert_eq!(rig.count(live).await, 1);
    assert!(rig.service.get_planning(Tier::Local, kept).await.is_ok());
    rig.service.delete(p.id).await.unwrap();
    assert_eq!(
        rig.count("SELECT count(*) FROM register_planning WHERE state != 'removed'")
            .await,
        0
    );
}

// spec: ordin-desktop/components/RegisterService#RGS-TP-15
#[tokio::test]
async fn a_pattern_holds_200_connections() {
    let rig = Rig::new().await;
    let id = rig.planned(json!({ "kind": "pattern", "name": "P" })).await;
    let mut roles = Vec::new();
    for n in 0..15 {
        roles.push(role(&rig, id, &format!("R{n}"), json!({})).await);
    }
    let pairs = roles
        .iter()
        .flat_map(|a| roles.iter().filter(move |b| *b != a).map(move |b| (*a, *b)));
    let mut pairs = pairs.collect::<Vec<_>>().into_iter();
    for (a, b) in pairs.by_ref().take(200) {
        rig.planned(link(id, Some(a), Some(b), "calls")).await;
    }
    let (a, b) = pairs.next().unwrap();
    assert_eq!(
        code(rig.plan(link(id, Some(a), Some(b), "calls")).await),
        "RGS_PLANNING_LIMIT"
    );
}

async fn initiative(
    rig: &Rig,
    name: &str,
    start: Option<&str>,
    end: Option<&str>,
) -> RegisterItemId {
    let fields = json!({ "core_type": "initiative", "name": name, "start": start, "end": end });
    rig.element(fields).await.unwrap().element.id
}

// Scenario Outline: Order on the roadmap
// spec: ordin-desktop/components/RegisterService#RGS-TP-16
#[tokio::test]
async fn order_on_the_roadmap() {
    for (end, clash) in [
        (Some("2027-03-31"), json!(null)),
        (Some("2027-04-01"), json!(null)),
        (Some("2027-06-30"), json!("starts_early")),
        (None, json!("undated")),
    ] {
        let rig = Rig::new().await;
        let a = initiative(&rig, "A", Some("2027-01-01"), end).await;
        let b = initiative(&rig, "B", Some("2027-04-01"), Some("2027-12-31")).await;
        let relation = rig.relate("waits_for", b, a).await.unwrap().relation.id;
        let range = json!({ "from": "2027-01-01", "to": "2027-12-31" });
        let report = rig.report(ReportKey::Roadmap, range).await.unwrap();
        let drawn = figure(&report, "no_objective")["initiatives"]
            .as_array()
            .unwrap()
            .clone();
        let of = |id: RegisterItemId| drawn.iter().find(|i| i["id"] == json!(id));
        let entry = json!([{ "relation": relation, "id": a, "name": "A", "start": "2027-01-01", "end": end,
            "drawn": end.is_some(), "clash": clash }]);
        assert_eq!(of(b).unwrap()["waits_for"], entry, "{end:?}");
        assert!(of(a).is_none_or(|a| a["waits_for"] == json!([])));
        // Outside the asked range the other one is named, not drawn.
        let later = json!({ "from": "2027-08-01", "to": "2027-12-31" });
        let report = rig.report(ReportKey::Roadmap, later).await.unwrap();
        let entry = &figure(&report, "no_objective")["initiatives"][0]["waits_for"][0];
        assert_eq!((&entry["drawn"], &entry["clash"]), (&json!(false), &clash));
    }
}

// Scenario: Error path — a circle of initiatives
// spec: ordin-desktop/components/RegisterService#RGS-TP-16
// spec: ordin-desktop/components/RegisterService#RGS_WAITS_LOOP
#[tokio::test]
async fn a_circle_of_initiatives() {
    let rig = Rig::new().await;
    let mut ids = Vec::new();
    for name in ["A", "B", "C"] {
        ids.push(initiative(&rig, name, None, None).await);
    }
    let [a, b, c] = ids[..] else { panic!() };
    rig.relate("waits_for", c, b).await.unwrap();
    let ba = rig.relate("waits_for", b, a).await.unwrap().relation.id;
    let total = || rig.count("SELECT count(*) + sum(version) FROM register_items");
    let before = total().await;
    assert_eq!(code(rig.relate("waits_for", a, c).await), "RGS_WAITS_LOOP");
    assert_eq!(
        code(rig.relate("waits_for", a, a).await),
        "RGS_RELATION_NOT_ALLOWED"
    );
    assert_eq!(total().await, before);
    rig.service.delete(ba).await.unwrap();
    rig.relate("waits_for", a, c).await.unwrap();
}

async fn view(rig: &Rig, target: RegisterItemId, context: bool) -> (Vec<Value>, Vec<Value>, bool) {
    let params = json!({ "target": target, "context": context });
    let answer = rig.report(ReportKey::TargetView, params).await.unwrap();
    let list = |key| figure(&answer, key).as_array().unwrap().clone();
    (list("nodes"), list("links"), answer.truncated)
}

/// The named nodes as (name, today, target, context).
fn shown(nodes: &[Value]) -> Vec<(String, bool, bool, bool)> {
    let is = |n: &Value, field: &str| n[field].as_bool().unwrap();
    let mut rows: Vec<_> = nodes
        .iter()
        .map(|n| {
            (
                n["name"].as_str().unwrap().to_owned(),
                is(n, "today"),
                is(n, "target"),
                is(n, "context"),
            )
        })
        .collect();
    rows.sort();
    rows
}

fn row(name: &str, today: bool, target: bool, context: bool) -> (String, bool, bool, bool) {
    (name.to_owned(), today, target, context)
}

// Scenario: Happy path — today and target
// spec: ordin-desktop/components/RegisterService#RGS-TP-17
#[tokio::test]
async fn today_and_target() {
    let rig = Rig::new().await;
    let (billing, ledger) = (
        rig.el("application", "Billing").await,
        rig.el("application", "Ledger").await,
    );
    let (postgres, stats) = (
        rig.el("it_component", "PostgreSQL").await,
        rig.el("application", "Stats").await,
    );
    let uses = rig
        .relate("uses", billing, postgres)
        .await
        .unwrap()
        .relation
        .id;
    let between = rig
        .relate("depends_on", billing, ledger)
        .await
        .unwrap()
        .relation
        .id;
    let dropped = rig
        .relate("depends_on", ledger, stats)
        .await
        .unwrap()
        .relation
        .id;
    // A link that is not drawn brings nothing along.
    let owner = rig.el("organisation", "Finance").await;
    rig.relate("owns", owner, billing).await.unwrap();
    let target = rig.target("T", "2028-12-31").await;
    let line = |mut fields: Value| {
        fields["kind"] = json!("target_line");
        fields["target"] = json!(target);
        fields
    };
    let hub = |name: &str| json!({ "core_type": "application", "name": name });
    let one = rig
        .planned(line(json!({ "outcome": "replace", "item": billing, "proposed_replacement": hub("Billing hub") })))
        .await;
    let two = rig
        .planned(line(json!({ "outcome": "replace", "item": ledger, "proposed_replacement": hub("Ledger hub") })))
        .await;
    rig.planned(line(json!({ "outcome": "retire", "item": dropped })))
        .await;
    let three = rig
        .planned(line(
            json!({ "outcome": "introduce", "proposed": hub("Portal") }),
        ))
        .await;

    let (nodes, links, truncated) = view(&rig, target, true).await;
    assert_eq!(
        shown(&nodes),
        [
            row("Billing", true, false, false),
            row("Billing hub", false, true, false),
            row("Ledger", true, false, false),
            row("Ledger hub", false, true, false),
            row("Portal", false, true, false),
            row("PostgreSQL", true, true, true),
            row("Stats", true, true, true),
        ]
    );
    let keys: Vec<&str> = nodes
        .iter()
        .filter(|n| n["id"].is_null())
        .map(|n| n["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        keys,
        [
            format!("line:{one}:with"),
            format!("line:{two}:with"),
            format!("line:{three}")
        ]
    );
    let (one, two) = (format!("line:{one}:with"), format!("line:{two}:with"));
    let assumed = |from: &str, to: &str, kind: &str| json!({ "from": from, "to": to, "kind": kind, "relation": null, "today": false, "target": true, "assumed": true });
    let stored = |relation: RegisterItemId,
                  from: RegisterItemId,
                  to: RegisterItemId,
                  kind: &str| {
        json!({ "from": from, "to": to, "kind": kind, "relation": relation, "today": true, "target": false, "assumed": false })
    };
    let expected = [
        stored(uses, billing, postgres, "uses"),
        stored(between, billing, ledger, "depends_on"),
        stored(dropped, ledger, stats, "depends_on"),
        assumed(&one, &postgres.to_string(), "uses"),
        assumed(&one, &two, "depends_on"),
        assumed(&two, &stats.to_string(), "depends_on"),
    ];
    for link in &expected {
        assert!(links.contains(link), "{link}\n{links:#?}");
    }
    assert_eq!((links.len(), truncated), (expected.len(), false));

    // Without the surroundings: the lines' items and the ends of the relation a line names.
    let (nodes, _, _) = view(&rig, target, false).await;
    assert!(shown(&nodes).iter().all(|n| n.0 != "PostgreSQL"));
    assert!(shown(&nodes).contains(&row("Stats", true, true, true)));
    for (params, at) in [
        (json!({}), "target"),
        (json!({ "target": target, "context": 1 }), "context"),
    ] {
        let error = rig.report(ReportKey::TargetView, params).await.unwrap_err();
        assert_eq!((error.code(), error.at()), ("RGS_REPORT_PARAM", Some(at)));
    }
    let nowhere = json!({ "target": RegisterItemId::new() });
    assert_eq!(
        code(rig.report(ReportKey::TargetView, nowhere).await),
        "RGS_NOT_FOUND"
    );
}

// spec: ordin-desktop/components/RegisterService#RGS-TP-17
#[tokio::test]
async fn a_replacement_that_is_here_keeps_its_own_links_and_line() {
    let rig = Rig::new().await;
    let (old, new) = (
        rig.el("application", "Old").await,
        rig.el("application", "New").await,
    );
    let (db, cache) = (
        rig.el("it_component", "DB").await,
        rig.el("it_component", "Cache").await,
    );
    for (from, to) in [(old, db), (old, cache), (new, db)] {
        rig.relate("uses", from, to).await.unwrap();
    }
    let target = rig.target("T", "2028-12-31").await;
    let replace = json!({ "kind": "target_line", "target": target, "outcome": "replace", "item": old, "replacement": new });
    rig.planned(replace).await;
    let keep = json!({ "kind": "target_line", "target": target, "outcome": "keep", "item": new });
    let keep = rig.planned(keep).await;
    let (nodes, links, _) = view(&rig, target, true).await;
    let node = nodes.iter().find(|n| n["name"] == "New").unwrap();
    assert_eq!(
        (&node["line"], &node["outcome"]),
        (&json!(keep), &json!("keep"))
    );
    let assumed: Vec<_> = links
        .iter()
        .filter(|l| l["assumed"] == true)
        .map(|l| l["to"].clone())
        .collect();
    assert_eq!(assumed, [json!(cache)]);
}

// Scenario: Edge case — a picture past its limit
// spec: ordin-desktop/components/RegisterService#RGS-TP-17
#[tokio::test]
async fn a_picture_past_its_limit() {
    let rig = Rig::new().await;
    let target = rig.target("T", "2028-12-31").await;
    let first = rig.el("application", "Z first").await;
    rig.planned(
        json!({ "kind": "target_line", "target": target, "outcome": "keep", "item": first }),
    )
    .await;
    for n in 0..199 {
        let used = rig.el("it_component", &format!("C{n:03}")).await;
        rig.relate("uses", first, used).await.unwrap();
    }
    let (nodes, links, truncated) = view(&rig, target, true).await;
    assert_eq!((nodes.len(), links.len(), truncated), (150, 149, true));
    assert_eq!(nodes[0]["name"], "Z first");
}

fn decl(kind: &str, label: &str, values: Value) -> ExtraFieldDecl {
    let decl = json!({ "core_type": "application", "key": "hosting", "kind": kind, "label": label, "enum_values": values });
    serde_json::from_value(decl).unwrap()
}

fn hosted(name: &str, on: &str) -> Value {
    json!({ "core_type": "application", "name": name, "extra": { "hosting": { "kind": "enum", "value": on } } })
}

/// A register with an item of every kind.
async fn everything(rig: &Rig) -> RegisterItemId {
    rig.service
        .declare_field(decl("enum", "Hosting", json!(["cloud", "own"])))
        .await
        .unwrap();
    let app = rig
        .element(hosted("CRM", "cloud"))
        .await
        .unwrap()
        .element
        .id;
    let db = rig.el("it_component", "PostgreSQL").await;
    let above = rig.el("business_capability", "Sales").await;
    let below = json!({ "core_type": "business_capability", "name": "Leads", "parent": above, "maturity_current": "L2" });
    rig.element(below).await.unwrap();
    let uses = rig.relate("uses", app, db).await.unwrap().relation.id;
    let (a, b) = (
        initiative(rig, "A", None, None).await,
        initiative(rig, "B", None, None).await,
    );
    rig.relate("waits_for", b, a).await.unwrap();
    let p = pattern(rig).await;
    rig.planned(link(p.id, None, Some(p.database), "stores_in"))
        .await;
    let following = json!({ "kind": "pattern_following", "pattern": p.id, "application": app });
    let following = rig.planned(following).await;
    rig.planned(json!({ "kind": "pattern_exception", "following": following, "role": p.service, "reason": "r", "ends_on": "2027-12-31" }))
        .await;
    let late = rig.target("Late", "2029-12-31").await;
    let target =
        json!({ "kind": "target", "name": "Stage", "date": "2028-12-31", "leads_to": late });
    let target = rig.planned(target).await;
    for (outcome, item) in [("keep", uses), ("retire", app)] {
        rig.planned(
            json!({ "kind": "target_line", "target": target, "outcome": outcome, "item": item }),
        )
        .await;
    }
    let agreed = json!({ "kind": "target", "id": target, "name": "Stage", "date": "2028-12-31", "leads_to": late, "state": "agreed" });
    rig.planned(agreed).await;
    let [principle, ..] = rig.principle(app).await;
    // Agreed and with every link, so that a file is seen to hold them.
    // spec: ordin-desktop/components/RegisterService#RGS-AP-12
    let objective = rig.el("objective", "Lower cost").await;
    let other = json!({ "kind": "principle", "name": "Build what sets us apart", "statement": "We build." });
    let other = rig.planned(other).await;
    let mut written = json!({ "kind": "principle", "id": principle, "name": "Buy before build", "statement": "We buy.",
        "rationale": "Cheaper.", "test": "Was one looked for?", "applies_to": { "types": ["application"] },
        "objectives": [objective], "patterns": [p.id], "initiatives": [a], "clashes": [{ "principle": other, "note": "n" }] });
    // The words first, then the agreement: one write may not do both.
    rig.planned(written.clone()).await;
    written["state"] = json!("agreed");
    rig.planned(written).await;
    app
}

async fn export(rig: &Rig) -> Value {
    serde_json::from_slice(&rig.service.export_file().await.unwrap().bytes).unwrap()
}

/// The file without the moment it was made.
fn content(mut file: Value) -> Value {
    file.as_object_mut().unwrap().remove("made_at");
    file
}

async fn read(rig: &Rig, file: &Value) -> Result<ImportPreview, RegisterError> {
    rig.service
        .read_import(serde_json::to_vec(file).unwrap())
        .await
}

async fn empty(rig: &Rig) -> DeleteCount {
    let count = rig
        .service
        .count_deletion(DeleteWhat::Everything)
        .await
        .unwrap();
    rig.service
        .delete_many(DeleteWhat::Everything, count)
        .await
        .unwrap()
}

// Scenario: Happy path — a file brings a register back
// spec: ordin-desktop/components/RegisterService#RGS-IO-1
// spec: ordin-desktop/components/RegisterService#RGS-IO-3
#[tokio::test]
async fn a_file_brings_a_register_back() {
    let rig = Rig::new().await;
    everything(&rig).await;
    let file = rig.service.export_file().await.unwrap();
    let before: Value = serde_json::from_slice(&file.bytes).unwrap();
    assert_eq!(
        (&before["format"], &before["version"]),
        (&json!("ordin-register"), &json!(1))
    );
    assert!(!before.to_string().contains("provenance"), "{before}");
    let kinds: std::collections::BTreeSet<&str> = before["planning"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds.len(), PlanningKind::ALL.len());
    assert_eq!(content(export(&rig).await), content(before.clone()));

    // Nothing differs from the register it came from.
    let same = read(&rig, &before).await.unwrap();
    assert_eq!((same.added, same.changed, same.same), (0, 0, file.items));
    assert_eq!((same.rows.len(), same.refused_total), (0, 0));

    // Into the register it was deleted from, and into one that never had it.
    let gone = empty(&rig).await;
    assert_eq!(
        gone.elements + gone.relations + gone.planning + gone.fields,
        file.items
    );
    assert_eq!(empty(&rig).await, DeleteCount::default());
    let fresh = Rig::new().await;
    for rig in [&rig, &fresh] {
        let preview = read(rig, &before).await.unwrap();
        assert_eq!(
            (preview.added, preview.changed),
            (file.items, 0),
            "{preview:#?}"
        );
        assert_eq!(preview.refused, []);
        assert_eq!(preview.rows[0].item_kind, "field_decl");
        let done = rig
            .service
            .apply_import(preview.import_id, false)
            .await
            .unwrap();
        assert_eq!(
            done,
            ImportDone {
                added: file.items,
                changed: 0
            }
        );
        assert_eq!(content(export(rig).await), content(before.clone()));
        assert_eq!(rig.service.status().await.unwrap().changes, file.items);
        // The preview is used once.
        assert_eq!(
            code(rig.service.apply_import(preview.import_id, false).await),
            "RGS_IMPORT_STALE"
        );
    }
}

// Scenario: Happy path — only what is new
// spec: ordin-desktop/components/RegisterService#RGS-IO-3
#[tokio::test]
async fn only_what_is_new() {
    let rig = Rig::new().await;
    let names = ["One", "Two", "Three", "Four", "Five"];
    let mut ids = Vec::new();
    for name in names {
        ids.push(rig.el("application", name).await);
    }
    let file = export(&rig).await;
    for id in &ids[..3] {
        rig.service.delete(*id).await.unwrap();
    }
    for id in &ids[3..] {
        rig.edit(*id, json!({ "core_type": "application", "name": "Mine" }))
            .await
            .unwrap();
    }
    let preview = read(&rig, &file).await.unwrap();
    assert_eq!((preview.added, preview.changed), (3, 2));
    let listed: Vec<_> = preview
        .rows
        .iter()
        .map(|r| (r.name.as_str(), r.change))
        .collect();
    let (added, changed) = (ImportChange::Added, ImportChange::Changed);
    assert_eq!(
        listed,
        [
            ("Five", changed),
            ("Four", changed),
            ("One", added),
            ("Three", added),
            ("Two", added)
        ]
    );
    let done = rig
        .service
        .apply_import(preview.import_id, false)
        .await
        .unwrap();
    assert_eq!(
        done,
        ImportDone {
            added: 3,
            changed: 0
        }
    );
    let mine = "SELECT count(*) FROM register_items WHERE json_extract(body, '$.name') = 'Mine'";
    assert_eq!(rig.count(mine).await, 2);
    let again = read(&rig, &file).await.unwrap();
    let done = rig
        .service
        .apply_import(again.import_id, true)
        .await
        .unwrap();
    assert_eq!(
        done,
        ImportDone {
            added: 0,
            changed: 2
        }
    );
    assert_eq!(content(export(&rig).await), content(file));
}

// spec: ordin-desktop/components/RegisterService#RGS-IO-3
#[tokio::test]
async fn an_added_item_that_needs_a_change_left_out_is_left_out_too() {
    let rig = Rig::new().await;
    let (a, b, c) = (
        rig.el("application", "A").await,
        rig.el("interface", "I").await,
        rig.el("application", "C").await,
    );
    let provided = rig.relate("provided_by", b, a).await.unwrap().relation.id;
    let mut file = export(&rig).await;
    // The file moves the one provider aside and names another by a new relation.
    file["relations"][0]["kind"] = json!("consumed_by");
    let new = json!({ "id": RegisterItemId::new(), "kind": "provided_by", "from": b, "to": c });
    file["relations"].as_array_mut().unwrap().push(new);
    let preview = read(&rig, &file).await.unwrap();
    assert_eq!(
        (preview.added, preview.changed, preview.refused_total),
        (1, 1, 0)
    );
    let done = rig
        .service
        .apply_import(preview.import_id, false)
        .await
        .unwrap();
    assert_eq!(
        done,
        ImportDone {
            added: 0,
            changed: 0
        }
    );
    let preview = read(&rig, &file).await.unwrap();
    let done = rig
        .service
        .apply_import(preview.import_id, true)
        .await
        .unwrap();
    assert_eq!(
        done,
        ImportDone {
            added: 1,
            changed: 1
        }
    );
    let relations = rig.service.get(Tier::Local, b).await.unwrap().relations;
    assert_eq!(relations.len(), 2);
    assert!(relations
        .iter()
        .any(|r| r.relation.id == provided && r.relation.kind.0 == "consumed_by"));
}

// Scenario: Edge case — a file with a broken item
// spec: ordin-desktop/components/RegisterService#RGS-IO-2
#[tokio::test]
async fn broken_items_are_refused_by_their_rule_and_the_rest_stays() {
    let rig = Rig::new().await;
    let app = everything(&rig).await;
    let file = export(&rig).await;
    let id = RegisterItemId::new;
    let element = |id: RegisterItemId, name: &str| json!({ "id": id, "core_type": "application", "name": name, "status": "active" });
    let (x, lost, loop_a, loop_b) = (id(), id(), id(), id());
    let capability = |id, name: &str, parent| json!({ "id": id, "core_type": "business_capability", "name": name, "status": "active", "parent": parent });
    let target = file["planning"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "Stage")
        .unwrap()["id"]
        .clone();
    let pattern = file["planning"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == "pattern")
        .unwrap()["id"]
        .clone();
    for (list, items, reasons) in [
        (
            "relations",
            vec![json!({ "id": id(), "kind": "uses", "from": app, "to": lost })],
            vec!["RGS_NOT_FOUND"],
        ),
        // What needs a refused item is refused too, and what does not is not.
        (
            "elements",
            vec![element(x, &"x".repeat(201)), element(id(), "Fine")],
            vec!["RGS_CORE_FIELD_VALUE"],
        ),
        (
            "elements",
            vec![
                json!({ "id": id(), "core_type": "application", "name": "N", "status": "active", "extra": { "other": { "kind": "number", "value": 1.0 } } }),
            ],
            vec!["RGS_UNKNOWN_FIELD"],
        ),
        (
            "elements",
            vec![
                capability(loop_a, "a", loop_b),
                capability(loop_b, "b", loop_a),
            ],
            vec!["RGS_PARENT_LOOP", "RGS_PARENT_NOT_ALLOWED"],
        ),
        (
            "planning",
            vec![
                json!({ "kind": "target_line", "id": id(), "target": lost, "outcome": "retire", "item": app }),
            ],
            vec!["RGS_PLANNING_REFERENCE"],
        ),
        (
            "planning",
            vec![
                json!({ "kind": "target_line", "id": id(), "target": target, "outcome": "introduce", "proposed": { "core_type": "application", "name": "Late" } }),
            ],
            vec!["RGS_TARGET_AGREED"],
        ),
        (
            "planning",
            vec![
                json!({ "kind": "pattern_link", "id": id(), "pattern": pattern, "from": null, "to": lost, "link": "calls" }),
            ],
            vec!["RGS_PLANNING_REFERENCE"],
        ),
        (
            "planning",
            vec![
                json!({ "kind": "target", "id": app, "name": "Not a target", "date": "2028-01-01", "status": "active" }),
            ],
            vec!["RGS_NOT_FOUND"],
        ),
    ] {
        let mut broken = file.clone();
        if list == "planning" && reasons == ["RGS_NOT_FOUND"] {
            broken["elements"]
                .as_array_mut()
                .unwrap()
                .retain(|e| e["id"] != json!(app));
        }
        let fine = items.len() - reasons.len();
        broken[list].as_array_mut().unwrap().extend(items);
        let preview = read(&rig, &broken).await.unwrap();
        let mut got: Vec<&str> = preview.refused.iter().map(|r| r.reason.as_str()).collect();
        got.sort_unstable();
        assert_eq!(got, reasons, "{list} {:#?}", preview.refused);
        assert_eq!((preview.added as usize, preview.changed), (fine, 0));
    }
    // A refused element takes along the relation that needs it.
    let mut broken = file.clone();
    broken["elements"]
        .as_array_mut()
        .unwrap()
        .push(element(x, &"x".repeat(201)));
    let needs = json!({ "id": id(), "kind": "depends_on", "from": app, "to": x });
    broken["relations"].as_array_mut().unwrap().push(needs);
    assert_eq!(read(&rig, &broken).await.unwrap().refused_total, 2);
    assert_eq!(content(export(&rig).await), content(file));
}

// Scenario: Error path — the register changed after the preview
// spec: ordin-desktop/components/RegisterService#RGS_IMPORT_STALE
#[tokio::test]
async fn the_register_changed_after_the_preview() {
    let rig = Rig::new().await;
    let id = rig.el("application", "A").await;
    let file = export(&rig).await;
    rig.service.delete(id).await.unwrap();
    let other = rig.el("application", "B").await;
    let old = read(&rig, &file).await.unwrap();
    let preview = read(&rig, &file).await.unwrap();
    // A newer preview replaces the older one.
    assert_eq!(
        code(rig.service.apply_import(old.import_id, true).await),
        "RGS_IMPORT_STALE"
    );
    rig.edit(other, json!({ "core_type": "application", "name": "C" }))
        .await
        .unwrap();
    assert_eq!(
        code(rig.service.apply_import(preview.import_id, true).await),
        "RGS_IMPORT_STALE"
    );
    assert!(rig.service.get(Tier::Local, id).await.is_err());
    let preview = read(&rig, &file).await.unwrap();
    rig.set_today("2027-01-02");
    assert_eq!(
        code(rig.service.apply_import(preview.import_id, true).await),
        "RGS_IMPORT_STALE"
    );
}

// Scenario: Error path — files that cannot be read
// spec: ordin-desktop/components/RegisterService#RGS_IMPORT_UNREADABLE
// spec: ordin-desktop/components/RegisterService#RGS_IMPORT_TOO_NEW
#[tokio::test]
async fn files_that_cannot_be_read() {
    let rig = Rig::new().await;
    rig.el("application", "A").await;
    let file = export(&rig).await;
    let with = |field: &str, value: Value| {
        let mut file = file.clone();
        file[field] = value;
        serde_json::to_vec(&file).unwrap()
    };
    let bytes = serde_json::to_vec(&file).unwrap();
    let mut without = file.clone();
    without.as_object_mut().unwrap().remove("planning");
    let one = file["elements"][0].clone();
    let unreadable = "RGS_IMPORT_UNREADABLE";
    for (bytes, want) in [
        (with("version", json!(2)), "RGS_IMPORT_TOO_NEW"),
        (with("version", json!(0)), unreadable),
        (bytes[..bytes.len() / 2].to_vec(), unreadable),
        (b"\xff\xfe".to_vec(), unreadable),
        (b"[]".to_vec(), unreadable),
        (with("format", json!("other")), unreadable),
        (with("made_at", json!("yesterday")), unreadable),
        (serde_json::to_vec(&without).unwrap(), unreadable),
        (with("elements", json!([{ "id": "x" }])), unreadable),
        (with("elements", json!([one, one])), unreadable),
        (with("elements", json!(vec![1; 100_001])), unreadable),
        (vec![b' '; 64 * 1024 * 1024 + 1], unreadable),
    ] {
        assert_eq!(code(rig.service.read_import(bytes).await), want);
    }
}

// Scenario: Edge case — the count changed
// spec: ordin-desktop/components/RegisterService#RGS-IO-4
#[tokio::test]
async fn deleting_many() {
    let rig = Rig::new().await;
    let app = everything(&rig).await;
    let count = |what: DeleteWhat| rig.service.count_deletion(what);
    let kinds = |types: Vec<CoreType>, targets, patterns| DeleteWhat::Kinds {
        types,
        targets,
        patterns,
        principles: false,
    };
    let of = |elements, relations, planning, fields| DeleteCount {
        elements,
        relations,
        planning,
        fields,
    };
    assert_eq!(
        count(kinds(vec![CoreType::Application], false, false))
            .await
            .unwrap(),
        of(1, 1, 0, 0)
    );
    assert_eq!(
        count(kinds(vec![], true, false)).await.unwrap(),
        of(0, 0, 4, 0)
    );
    assert_eq!(
        count(kinds(vec![], false, true)).await.unwrap(),
        of(0, 0, 6, 0)
    );
    assert_eq!(
        count(kinds(vec![], false, false)).await.unwrap(),
        DeleteCount::default()
    );
    // A principle goes with what is under it.
    // spec: ordin-desktop/components/RegisterService#RGS-AP-12
    let principles = DeleteWhat::Kinds {
        types: vec![],
        targets: false,
        patterns: false,
        principles: true,
    };
    assert_eq!(count(principles.clone()).await.unwrap(), of(0, 0, 4, 0));
    let gone = Rig::new().await;
    everything(&gone).await;
    let expect = of(0, 0, 4, 0);
    let deleted = gone.service.delete_many(principles, expect).await;
    assert_eq!(deleted.unwrap(), expect);
    let left = export(&gone).await["planning"].to_string();
    assert!(!left.contains("principle"), "{left}");
    let ids = |ids| DeleteWhat::Items { ids };
    assert_eq!(count(ids(vec![app])).await.unwrap(), of(1, 1, 0, 0));
    assert_eq!(code(count(ids(vec![])).await), "RGS_CORE_FIELD_VALUE");
    assert_eq!(
        code(count(ids(vec![app; 2_001])).await),
        "RGS_CORE_FIELD_VALUE"
    );
    assert_eq!(
        code(count(ids(vec![RegisterItemId::new()])).await),
        "RGS_NOT_FOUND"
    );
    // One line of an agreed target, and a field that is in use.
    let line = rig
        .count("SELECT count(*) FROM register_planning WHERE record_kind = 'target_line'")
        .await;
    assert_eq!(line, 2);
    let pool = rig.store.sqlite().unwrap();
    for (sql, want) in [
        (
            "SELECT id FROM register_planning WHERE record_kind = 'target_line' LIMIT 1",
            "RGS_TARGET_AGREED",
        ),
        (
            "SELECT id FROM register_items WHERE item_kind = 'field_decl'",
            "RGS_FIELD_IN_USE",
        ),
    ] {
        let id: String = sqlx::query_scalar(sql).fetch_one(pool).await.unwrap();
        assert_eq!(
            code(count(ids(vec![RegisterItemId::parse(&id).unwrap()])).await),
            want
        );
    }

    let what = DeleteWhat::Everything;
    let expect = count(what.clone()).await.unwrap();
    rig.el("application", "One more").await;
    let state = export(&rig).await;
    assert_eq!(
        code(rig.service.delete_many(what.clone(), expect).await),
        "RGS_VERSION_STALE"
    );
    assert_eq!(content(export(&rig).await), content(state));
    empty(&rig).await;
    assert_eq!(rig.service.status().await.unwrap().changes, 0);
    assert_eq!(rig.service.declarations().await.unwrap(), []);
}

// Scenario: Error path — a field in use
// spec: ordin-desktop/components/RegisterService#RGS-IO-6
// spec: ordin-desktop/components/RegisterService#RGS_FIELD_IN_USE
#[tokio::test]
async fn a_field_in_use() {
    let rig = Rig::new().await;
    let key = || FieldKey("hosting".into());
    let app = CoreType::Application;
    assert_eq!(
        code(rig.service.remove_field(app, key()).await),
        "RGS_NOT_FOUND"
    );
    rig.service
        .declare_field(decl("enum", "Hosting", json!(["cloud", "own"])))
        .await
        .unwrap();
    let mut ids = Vec::new();
    for name in ["A", "B", "C"] {
        ids.push(rig.element(hosted(name, "cloud")).await.unwrap().element.id);
    }
    let held = rig.service.field_use().await.unwrap();
    assert_eq!(
        (held.len(), held[0].elements, held[0].decl.label.as_str()),
        (1, 3, "Hosting")
    );
    let in_use = "RGS_FIELD_IN_USE";
    assert_eq!(code(rig.service.remove_field(app, key()).await), in_use);
    for narrowed in [
        decl("string", "Hosting", json!([])),
        decl("enum", "Hosting", json!(["own"])),
    ] {
        assert_eq!(code(rig.service.declare_field(narrowed).await), in_use);
    }
    // A label, a new value and a value nobody holds may change.
    let changed = decl("enum", "Where it runs", json!(["cloud", "partner"]));
    rig.service.declare_field(changed.clone()).await.unwrap();
    assert_eq!(rig.service.declarations().await.unwrap(), [changed]);
    for id in ids {
        rig.edit(id, json!({ "core_type": "application", "name": "N" }))
            .await
            .unwrap();
    }
    rig.service.remove_field(app, key()).await.unwrap();
    assert_eq!(rig.service.field_use().await.unwrap(), []);
    assert_eq!(
        code(rig.element(hosted("D", "cloud")).await),
        "RGS_UNKNOWN_FIELD"
    );
}

/// Run alone: 5,000 elements and 20,000 relations.
// spec: ordin-desktop/components/RegisterService#RGS-IO-2
#[tokio::test]
async fn files_and_pictures_of_the_large_register() {
    let rig = Rig::new().await;
    let ids: Vec<RegisterItemId> = (0..5_000).map(|_| RegisterItemId::new()).collect();
    let elements: Vec<Value> = ids
        .iter()
        .enumerate()
        .map(|(n, id)| {
            let core_type = ["application", "it_component"][n % 2];
            json!({ "id": id, "core_type": core_type, "name": format!("E{n}"), "status": "active" })
        })
        .collect();
    let relations: Vec<Value> = (0..20_000usize)
        .map(|n| {
            let (from, to) = (
                ids[(n % 2_500) * 2],
                ids[((n * 7 + n / 2_500) % 2_500) * 2 + 1],
            );
            json!({ "id": RegisterItemId::new(), "kind": "uses", "from": from, "to": to })
        })
        .collect();
    let target = RegisterItemId::new();
    let mut planning = vec![
        json!({ "kind": "target", "id": target, "name": "T", "date": "2028-12-31", "status": "active" }),
    ];
    planning.extend(ids.iter().take(500).map(|id| {
        json!({ "kind": "target_line", "id": RegisterItemId::new(), "target": target, "outcome": "retire", "item": id })
    }));
    let file = json!({ "format": "ordin-register", "version": 1, "made_at": "2026-12-26T09:00:00.000Z",
        "app_version": "0", "fields": [], "elements": elements, "relations": relations, "planning": planning });

    // Four other registers hold the same, and this one is empty again.
    let preview = read(&rig, &file).await.unwrap();
    let import = preview.import_id;
    rig.service.apply_import(import, true).await.unwrap();
    support::four_more(&rig.store).await;
    for table in support::TABLES {
        // Relations go before the elements they join.
        let all = format!("DELETE FROM {table} WHERE register_id = ?");
        let first = match table {
            "register_items" => format!("{all} AND item_kind = 'relation'"),
            _ => all.clone(),
        };
        for sql in [first, all] {
            sqlx::query(sqlx::AssertSqlSafe(sql))
                .bind(support::FIRST)
                .execute(rig.store.sqlite().unwrap())
                .await
                .unwrap();
        }
    }

    let mut took = Vec::new();
    let started = Instant::now();
    let preview = read(&rig, &file).await.unwrap();
    took.push(("read_import", started.elapsed().as_millis(), 10_000));
    assert_eq!((preview.added, preview.refused_total), (25_501, 0));
    let started = Instant::now();
    rig.service
        .apply_import(preview.import_id, true)
        .await
        .unwrap();
    took.push(("apply_import", started.elapsed().as_millis(), 10_000));
    let started = Instant::now();
    rig.service.export_file().await.unwrap();
    took.push(("export_file", started.elapsed().as_millis(), 3_000));
    let mut times = Vec::new();
    for _ in 0..20 {
        let started = Instant::now();
        view(&rig, target, true).await;
        times.push(started.elapsed().as_millis());
    }
    times.sort_unstable();
    took.push(("target_view p95", times[18], 500));
    let started = Instant::now();
    empty(&rig).await;
    took.push(("delete_many", started.elapsed().as_millis(), 5_000));
    println!("{took:?}");
    for (what, ms, most) in took {
        assert!(ms < most, "{what} took {ms} ms");
    }
}
