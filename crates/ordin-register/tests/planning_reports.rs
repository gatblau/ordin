//! The gap report, the pattern check and the roadmap of a target (RegisterService.md RGS-TP-9 to
//! RGS-TP-12), through the service's public interface.

mod support;

use std::time::Instant;

use ordin_register::{RegisterError, ReportKey};
use ordin_types::RegisterItemId;
use serde_json::{json, Value};
use support::{figure, Rig};

const TODAY: &str = "2027-01-01";

/// An application whose lifecycle phases start on the given dates.
async fn app(rig: &Rig, name: &str, phases: &[(&str, &str)]) -> RegisterItemId {
    rig.element(phased("application", name, phases))
        .await
        .unwrap()
        .element
        .id
}

fn phased(core_type: &str, name: &str, phases: &[(&str, &str)]) -> Value {
    let lifecycle: Vec<Value> = phases
        .iter()
        .map(|(phase, start)| json!({ "phase": phase, "start": start }))
        .collect();
    json!({ "core_type": core_type, "name": name, "lifecycle": lifecycle })
}

async fn initiative(
    rig: &Rig,
    name: &str,
    start: Option<&str>,
    end: Option<&str>,
) -> RegisterItemId {
    let mut fields = json!({ "core_type": "initiative", "name": name });
    if let Some(start) = start {
        fields["start"] = json!(start);
    }
    if let Some(end) = end {
        fields["end"] = json!(end);
    }
    rig.element(fields).await.unwrap().element.id
}

async fn line(rig: &Rig, target: RegisterItemId, fields: Value) -> RegisterItemId {
    let mut line = json!({ "kind": "target_line", "target": target });
    for (key, value) in fields.as_object().unwrap() {
        line[key] = value.clone();
    }
    rig.planned(line).await
}

/// Writes an existing record again with some fields changed.
async fn change(rig: &Rig, id: RegisterItemId, changes: Value) {
    let detail = rig
        .service
        .get_planning(ordin_types::domain::register::Tier::Local, id)
        .await
        .unwrap();
    let mut fields = serde_json::to_value(&detail.record.record).unwrap();
    for (key, value) in changes.as_object().unwrap() {
        fields[key] = value.clone();
    }
    rig.planned(fields).await;
}

async fn gap(rig: &Rig, target: RegisterItemId) -> ordin_register::ReportAnswer {
    rig.report(ReportKey::TargetGap, json!({ "target": target }))
        .await
        .unwrap()
}

async fn row(rig: &Rig, target: RegisterItemId, line: RegisterItemId) -> Value {
    let report = gap(rig, target).await;
    figure(&report, "lines")
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["line"] == json!(line))
        .unwrap()
        .clone()
}

fn problems(report: &ordin_register::ReportAnswer) -> Vec<(String, String)> {
    figure(report, "timing")
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
            (text(&r["problem"]), text(&r["other"]["name"]))
        })
        .collect()
}

fn one(problem: &str, other: &str) -> Vec<(String, String)> {
    vec![(problem.to_owned(), other.to_owned())]
}

// Scenario Outline: When a line is met
// spec: ordin-desktop/components/RegisterService#RGS-TP-9
#[tokio::test]
async fn when_a_line_is_met() {
    let rig = Rig::new().await;
    let target = rig.target("T", "2028-12-31").await;
    let old = ("active", "2026-01-01");
    let ended = [old, ("end_of_life", "2026-12-31")];
    let mut lines: Vec<(&str, RegisterItemId, &str, Value)> = Vec::new();
    for (label, outcome, phases, status, reason) in [
        (
            "active since last year",
            "keep",
            &[old][..],
            "met",
            json!(null),
        ),
        (
            "ended yesterday",
            "keep",
            &ended[..],
            "not_planned",
            json!(null),
        ),
        ("kept without dates", "keep", &[][..], "met", json!(null)),
        (
            "active today",
            "introduce",
            &[("active", TODAY)][..],
            "met",
            json!(null),
        ),
        (
            "active tomorrow",
            "introduce",
            &[("active", "2027-01-02")][..],
            "not_planned",
            json!(null),
        ),
        (
            "no phase",
            "introduce",
            &[][..],
            "not_planned",
            json!("no_dates"),
        ),
        (
            "retired yesterday",
            "retire",
            &ended[..],
            "met",
            json!(null),
        ),
        (
            "still active",
            "retire",
            &[old][..],
            "not_planned",
            json!(null),
        ),
        (
            "no phase to retire",
            "retire",
            &[][..],
            "not_planned",
            json!("no_dates"),
        ),
    ] {
        let item = app(&rig, label, phases).await;
        let id = line(&rig, target, json!({ "outcome": outcome, "item": item })).await;
        lines.push((label, id, status, reason));
    }
    for (label, current, status) in [
        ("at L3", json!("L3"), "met"),
        ("not assessed", json!(null), "not_planned"),
    ] {
        let item = rig
            .element(json!({ "core_type": "business_capability", "name": label, "maturity_current": current }))
            .await
            .unwrap()
            .element
            .id;
        let fields = json!({ "outcome": "change", "item": item, "wanted_maturity": "L3" });
        lines.push((label, line(&rig, target, fields).await, status, json!(null)));
    }
    for (label, done, status) in [
        ("done", json!({ "on": "2026-12-01", "note": "n" }), "met"),
        ("not done", json!(null), "not_planned"),
    ] {
        let item = app(&rig, label, &[]).await;
        let fields = json!({ "outcome": "change", "item": item, "done": done });
        lines.push((label, line(&rig, target, fields).await, status, json!(null)));
    }
    for (label, phases, status) in [
        ("replaced", &[old][..], "met"),
        (
            "replaced next month",
            &[("active", "2027-02-01")][..],
            "not_planned",
        ),
    ] {
        let item = app(&rig, label, &ended).await;
        let new = app(&rig, &format!("New for {label}"), phases).await;
        let fields = json!({ "outcome": "replace", "item": item, "replacement": new });
        lines.push((label, line(&rig, target, fields).await, status, json!(null)));
    }
    let gone = app(&rig, "Deleted", &[old]).await;
    let retired = line(&rig, target, json!({ "outcome": "retire", "item": gone })).await;
    let kept = app(&rig, "Deleted and wanted", &[old]).await;
    let wanted = line(&rig, target, json!({ "outcome": "keep", "item": kept })).await;
    rig.service.delete(gone).await.unwrap();
    rig.service.delete(kept).await.unwrap();
    lines.push(("deleted", retired, "met", json!(null)));
    lines.push(("deleted and wanted", wanted, "not_planned", json!("gone")));
    let coming = json!({ "outcome": "introduce", "proposed": { "core_type": "application", "name": "Coming" } });
    lines.push((
        "proposed",
        line(&rig, target, coming).await,
        "not_planned",
        json!(null),
    ));

    let report = gap(&rig, target).await;
    let rows = figure(&report, "lines").as_array().unwrap();
    for (label, id, status, reason) in &lines {
        let row = rows.iter().find(|r| r["line"] == json!(id)).unwrap();
        assert_eq!(
            (&row["status"], &row["reason"]),
            (&json!(status), reason),
            "{label}"
        );
    }
    let order: Vec<(bool, &str)> = rows
        .iter()
        .map(|r| (r["status"] == "met", r["name"].as_str().unwrap()))
        .collect();
    let mut sorted = order.clone();
    sorted.sort_unstable();
    assert_eq!(order, sorted, "by status, then name");
    let wanted = rows.iter().find(|r| r["line"] == json!(wanted)).unwrap();
    assert_eq!(wanted["item"]["name"], "Deleted and wanted");
    assert_eq!(
        rig.report(ReportKey::TargetGap, json!({ "target": gone }))
            .await
            .unwrap_err(),
        RegisterError::NotFound
    );
    assert_eq!(
        rig.report(ReportKey::TargetGap, json!({}))
            .await
            .unwrap_err()
            .at(),
        Some("target")
    );
}

/// A line on a relation: in force, over, or deleted.
// spec: ordin-desktop/components/RegisterService#RGS-TP-9
#[tokio::test]
async fn a_line_on_a_relation_is_met_by_its_validity() {
    let rig = Rig::new().await;
    let target = rig.target("T", "2028-12-31").await;
    let a = app(&rig, "A", &[]).await;
    let mut made = Vec::new();
    for (outcome, to, status) in [
        ("keep", None, "met"),
        ("keep", Some("2026-12-31"), "not_planned"),
        ("introduce", None, "met"),
        ("retire", Some("2026-12-31"), "met"),
        ("retire", Some(TODAY), "not_planned"),
    ] {
        let b = app(&rig, "B", &[]).await;
        let link = rig.relate("depends_on", a, b).await.unwrap().relation.id;
        if let Some(to) = to {
            let input = serde_json::from_value(
                json!({ "id": link, "kind": "depends_on", "from": a, "to": b, "valid_to": to }),
            )
            .unwrap();
            rig.service
                .upsert_relation(
                    input,
                    None,
                    ordin_types::domain::register::Provenance::Local,
                )
                .await
                .unwrap();
        }
        made.push((
            line(&rig, target, json!({ "outcome": outcome, "item": link })).await,
            status,
        ));
    }
    for (id, status) in made {
        assert_eq!(row(&rig, target, id).await["status"], status);
    }
}

// Scenario: The counts add up
// spec: ordin-desktop/components/RegisterService#RGS-TP-9
#[tokio::test]
async fn the_counts_add_up() {
    let rig = Rig::new().await;
    let target = rig.target("T", "2028-12-31").await;
    let work = initiative(&rig, "I", Some("2027-01-01"), Some("2027-12-31")).await;
    for n in 0..22 {
        let phases: &[(&str, &str)] = if n < 14 {
            &[("active", "2026-01-01")]
        } else {
            &[]
        };
        let item = app(&rig, &format!("A{n:02}"), phases).await;
        let confirmed = if (14..19).contains(&n) {
            json!([work])
        } else {
            json!([])
        };
        line(
            &rig,
            target,
            json!({ "outcome": "introduce", "item": item, "initiatives": confirmed }),
        )
        .await;
    }
    let report = gap(&rig, target).await;
    assert_eq!(
        figure(&report, "summary"),
        &json!({ "met": 14, "planned": 5, "not_planned": 3, "total": 22 })
    );
    let listed = report.figures.iter().find(|f| f.key == "lines").unwrap();
    let found = rig.service.search(listed.drill_down.clone()).await.unwrap();
    assert_eq!(found.items.len(), 22, "the list behind the number");
    // A confirmed initiative that is archived plans nothing.
    rig.edit(
        work,
        json!({ "core_type": "initiative", "name": "I", "status": "archived" }),
    )
    .await
    .unwrap();
    assert_eq!(figure(&gap(&rig, target).await, "summary")["planned"], 0);
}

// Scenario: A suggestion counts only once confirmed
// spec: ordin-desktop/components/RegisterService#RGS-TP-9
#[tokio::test]
async fn a_suggestion_counts_only_once_confirmed() {
    let rig = Rig::new().await;
    let target = rig.target("T", "2028-12-31").await;
    let a = app(&rig, "A", &[("active", "2026-01-01")]).await;
    let i = initiative(&rig, "I", Some("2027-01-01"), Some("2027-12-31")).await;
    rig.relate("changes", i, a).await.unwrap();
    let retire = line(&rig, target, json!({ "outcome": "retire", "item": a })).await;
    let before = row(&rig, target, retire).await;
    assert_eq!(before["status"], "not_planned");
    assert_eq!(before["suggestions"][0]["id"], json!(i));
    change(&rig, retire, json!({ "initiatives": [i] })).await;
    let after = row(&rig, target, retire).await;
    assert_eq!(after["status"], "planned");
    assert_eq!(after["suggestions"], json!([]));
    assert_eq!(after["initiatives"][0]["end"], "2027-12-31");
    for n in 0..11 {
        let more = initiative(&rig, &format!("More {n:02}"), None, None).await;
        rig.relate("changes", more, a).await.unwrap();
    }
    change(&rig, retire, json!({ "initiatives": [] })).await;
    let many = row(&rig, target, retire).await;
    assert_eq!(many["suggestions"].as_array().unwrap().len(), 10);
}

// Scenario Outline: Timing problems
// spec: ordin-desktop/components/RegisterService#RGS-TP-10
#[tokio::test]
async fn timing_names_each_problem_and_nothing_once_it_is_corrected() {
    let rig = Rig::new().await;
    let active = [("active", "2026-01-01")];

    let target = rig.target("Late", "2028-12-31").await;
    let a = app(&rig, "A", &active).await;
    let i = initiative(&rig, "Late one", Some("2028-01-01"), Some("2029-03-31")).await;
    line(
        &rig,
        target,
        json!({ "outcome": "retire", "item": a, "initiatives": [i] }),
    )
    .await;
    assert_eq!(
        problems(&gap(&rig, target).await),
        one("initiative_late", "Late one")
    );
    let dated = |end: Value| json!({ "core_type": "initiative", "name": "Late one", "start": "2028-01-01", "end": end });
    rig.edit(i, dated(json!(null))).await.unwrap();
    assert_eq!(
        problems(&gap(&rig, target).await),
        one("initiative_undated", "Late one")
    );
    rig.edit(i, dated(json!("2028-11-30"))).await.unwrap();
    assert!(problems(&gap(&rig, target).await).is_empty());

    let target = rig.target("Left", "2028-12-31").await;
    let (a, b) = (
        app(&rig, "Goes", &active).await,
        app(&rig, "Stays", &active).await,
    );
    rig.relate("depends_on", b, a).await.unwrap();
    line(&rig, target, json!({ "outcome": "retire", "item": a })).await;
    assert_eq!(
        problems(&gap(&rig, target).await),
        one("dependent_left", "Stays")
    );
    let new = app(&rig, "New", &active).await;
    let moved = line(
        &rig,
        target,
        json!({ "outcome": "replace", "item": b, "replacement": new }),
    )
    .await;
    assert!(problems(&gap(&rig, target).await).is_empty());
    rig.service.delete(moved).await.unwrap();
    let stage = rig
        .planned(
            json!({ "kind": "target", "name": "Stage", "date": "2027-12-31", "leads_to": target }),
        )
        .await;
    line(&rig, stage, json!({ "outcome": "retire", "item": b })).await;
    assert!(
        problems(&gap(&rig, target).await).is_empty(),
        "a line of a stage counts"
    );
    rig.service.delete(stage).await.unwrap();
    let leaves = phased(
        "application",
        "Stays",
        &[("active", "2026-01-01"), ("end_of_life", "2028-12-31")],
    );
    rig.edit(b, leaves).await.unwrap();
    assert!(
        problems(&gap(&rig, target).await).is_empty(),
        "it ends in time"
    );

    let target = rig.target("Gap", "2028-12-31").await;
    let old = app(
        &rig,
        "Old",
        &[("active", "2026-01-01"), ("end_of_life", "2028-06-01")],
    )
    .await;
    let new = app(&rig, "Successor", &[("active", "2028-09-01")]).await;
    line(
        &rig,
        target,
        json!({ "outcome": "replace", "item": old, "replacement": new }),
    )
    .await;
    assert_eq!(
        problems(&gap(&rig, target).await),
        one("replacement_gap", "Successor")
    );
    rig.edit(
        new,
        phased("application", "Successor", &[("active", "2028-05-01")]),
    )
    .await
    .unwrap();
    assert!(problems(&gap(&rig, target).await).is_empty());
    let other = app(&rig, "Other", &[("end_of_life", "2028-06-01")]).await;
    let proposed = json!({ "core_type": "application", "name": "Not here yet" });
    line(
        &rig,
        target,
        json!({ "outcome": "replace", "item": other, "proposed_replacement": proposed }),
    )
    .await;
    assert_eq!(
        problems(&gap(&rig, target).await),
        one("replacement_gap", "Not here yet")
    );
}

// Scenario: Initiatives that serve no agreed target
// spec: ordin-desktop/components/RegisterService#RGS-TP-10
#[tokio::test]
async fn initiatives_that_serve_no_agreed_target() {
    let rig = Rig::new().await;
    let a = app(&rig, "A", &[]).await;
    let mut made = Vec::new();
    for name in ["I1", "I2", "I3"] {
        made.push(initiative(&rig, name, None, None).await);
    }
    let (agreed, draft) = (
        rig.target("Agreed", "2028-12-31").await,
        rig.target("Draft", "2028-12-31").await,
    );
    line(
        &rig,
        agreed,
        json!({ "outcome": "retire", "item": a, "initiatives": [made[0]] }),
    )
    .await;
    line(
        &rig,
        draft,
        json!({ "outcome": "retire", "item": a, "initiatives": [made[1]] }),
    )
    .await;
    change(&rig, agreed, json!({ "state": "agreed" })).await;
    for target in [agreed, draft] {
        let report = gap(&rig, target).await;
        let names: Vec<&Value> = figure(&report, "unassigned")
            .as_array()
            .unwrap()
            .iter()
            .map(|e| &e["name"])
            .collect();
        assert_eq!(names, ["I2", "I3"]);
    }
}

// Scenario: The roadmap of a target
// spec: ordin-desktop/components/RegisterService#RGS-TP-11
#[tokio::test]
async fn the_roadmap_of_a_target() {
    let rig = Rig::new().await;
    let a = app(&rig, "A", &[]).await;
    let wanted = initiative(&rig, "Wanted", Some("2027-02-01"), Some("2027-05-31")).await;
    initiative(&rig, "Other", Some("2027-02-01"), Some("2027-05-31")).await;
    initiative(&rig, "Other without dates", None, None).await;
    let target = rig.target("T", "2028-12-31").await;
    let second = rig
        .planned(
            json!({ "kind": "target", "name": "Second", "date": "2028-06-30", "leads_to": target }),
        )
        .await;
    let first = rig
        .planned(
            json!({ "kind": "target", "name": "First", "date": "2027-06-30", "leads_to": second }),
        )
        .await;
    line(
        &rig,
        first,
        json!({ "outcome": "retire", "item": a, "initiatives": [wanted] }),
    )
    .await;
    let dates = json!({ "from": "2027-01-01", "to": "2028-12-31" });
    let mut of_target = dates.clone();
    of_target["target"] = json!(target);
    let report = rig
        .report(ReportKey::Roadmap, of_target.clone())
        .await
        .unwrap();
    let drawn = &figure(&report, "no_objective")["initiatives"];
    assert_eq!(
        (drawn.as_array().unwrap().len(), &drawn[0]["name"]),
        (1, &json!("Wanted"))
    );
    assert_eq!(figure(&report, "undated"), &json!([]));
    let shown = figure(&report, "target");
    assert_eq!(shown["date"], "2028-12-31");
    assert_eq!(shown["stages"][0]["name"], "First");
    assert_eq!(shown["stages"][1]["date"], "2028-06-30");
    let stages = gap(&rig, target).await;
    assert_eq!(figure(&stages, "stages")[0]["total"], 1);
    assert_eq!(figure(&stages, "stages")[1]["total"], 0);
    let whole = rig.report(ReportKey::Roadmap, dates).await.unwrap();
    assert!(whole.figures.iter().all(|f| f.key != "target"));
    assert_eq!(figure(&whole, "undated").as_array().unwrap().len(), 1);
    of_target["target"] = json!(a);
    assert_eq!(
        rig.report(ReportKey::Roadmap, of_target).await.unwrap_err(),
        RegisterError::NotFound
    );
}

struct Followed {
    pattern: RegisterItemId,
    app: RegisterItemId,
    following: RegisterItemId,
}

async fn followed(rig: &Rig, pattern: &str, app_name: &str) -> Followed {
    let pattern = rig
        .planned(json!({ "kind": "pattern", "name": pattern }))
        .await;
    let app = app(rig, app_name, &[]).await;
    let following = rig
        .planned(json!({ "kind": "pattern_following", "pattern": pattern, "application": app }))
        .await;
    Followed {
        pattern,
        app,
        following,
    }
}

fn results(report: &ordin_register::ReportAnswer) -> Vec<String> {
    figure(report, "rows")
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["result"].as_str().unwrap().to_owned())
        .collect()
}

// Scenario Outline: Pattern check
// spec: ordin-desktop/components/RegisterService#RGS-TP-12
#[tokio::test]
async fn pattern_check_gives_each_role_its_result() {
    let rig = Rig::new().await;
    for (expects, element, family, link) in [
        ("it_component", "it_component", "technical_stack", "uses"),
        ("application", "application", "platform", "depends_on"),
    ] {
        let approved = rig.el(element, "Approved").await;
        let sibling = rig.el(element, "Sibling").await;
        let stranger = rig.el(element, "Stranger").await;
        let group = rig.el(family, "Family").await;
        for member in [approved, sibling] {
            rig.relate("groups", group, member).await.unwrap();
        }
        for (required, linked, result) in [
            (true, Some(approved), "met"),
            (true, Some(sibling), "not_approved"),
            (true, Some(stranger), "missing"),
            (true, None, "missing"),
            (false, None, "not_used"),
        ] {
            let f = followed(&rig, &format!("{expects} {result}"), "App").await;
            rig.planned(json!({ "kind": "pattern_role", "pattern": f.pattern, "name": "Role", "required": required,
                "expects": expects, "approved": [approved], "family": group }))
                .await;
            if let Some(to) = linked {
                rig.relate(link, f.app, to).await.unwrap();
            }
            let report = rig
                .report(
                    ReportKey::PatternCheck,
                    json!({ "pattern": f.pattern, "application": f.app }),
                )
                .await
                .unwrap();
            assert_eq!(results(&report), [result], "{expects} required {required}");
            assert_eq!(figure(&report, "summary")[result], 1);
            if result == "not_approved" {
                assert_eq!(figure(&report, "rows")[0]["elements"][0]["name"], "Sibling");
            }
        }
    }
    let all = rig
        .report(ReportKey::PatternCheck, json!({}))
        .await
        .unwrap();
    assert_eq!(results(&all).len(), 10);
    assert_eq!(
        rig.report(
            ReportKey::PatternCheck,
            json!({ "application": RegisterItemId::new() })
        )
        .await
        .unwrap_err(),
        RegisterError::NotFound
    );
}

// Scenario: An exception ends
// spec: ordin-desktop/components/RegisterService#RGS-TP-12
#[tokio::test]
async fn an_exception_ends_and_an_application_without_a_pattern_has_no_row() {
    let rig = Rig::new().await;
    let f = followed(&rig, "P", "App").await;
    app(&rig, "Follows nothing", &[]).await;
    for expects in ["it_component", "application"] {
        let role = rig
            .planned(json!({ "kind": "pattern_role", "pattern": f.pattern, "name": expects, "required": true, "expects": expects }))
            .await;
        rig.planned(
            json!({ "kind": "pattern_exception", "following": f.following, "role": role,
            "reason": "Being replaced", "ends_on": "2027-03-31" }),
        )
        .await;
    }
    rig.set_today("2027-03-31");
    let report = rig
        .report(ReportKey::PatternCheck, json!({}))
        .await
        .unwrap();
    assert_eq!(results(&report), ["exception", "exception"]);
    assert_eq!(
        figure(&report, "rows")[0]["exception"]["reason"],
        "Being replaced"
    );
    rig.set_today("2027-04-01");
    let report = rig
        .report(ReportKey::PatternCheck, json!({}))
        .await
        .unwrap();
    assert_eq!(results(&report), ["missing", "missing"]);
    assert_eq!(figure(&report, "rows")[0]["exception"], json!(null));
    change(&rig, f.pattern, json!({ "status": "archived" })).await;
    let report = rig
        .report(ReportKey::PatternCheck, json!({}))
        .await
        .unwrap();
    assert!(results(&report).is_empty());
}

/// Run alone: 5,000 elements and 20,000 relations, a target of 500 lines, and 200 followings.
#[tokio::test]
async fn planning_reports_over_the_large_register() {
    let rig = Rig::new().await;
    let pool = rig.store.sqlite().unwrap();
    let mut tx = pool.begin().await.unwrap();
    let ids: Vec<RegisterItemId> = (0..5_000).map(|_| RegisterItemId::new()).collect();
    for (n, id) in ids.iter().enumerate() {
        let core_type = ["application", "it_component"][n % 2];
        let body = json!({ "id": id, "core_type": core_type, "name": format!("E{n}"), "status": "active",
            "lifecycle": [{ "phase": "active", "start": "2026-01-01" }] });
        insert(&mut tx, *id, "element", Some(core_type), None, &body).await;
    }
    for n in 0..20_000usize {
        // Every application uses 8 components.
        let (from, to) = (
            ids[(n % 2_500) * 2],
            ids[((n * 7 + n / 2_500) % 2_500) * 2 + 1],
        );
        let id = RegisterItemId::new();
        let body = json!({ "id": id, "kind": "uses", "from": from, "to": to });
        insert(
            &mut tx,
            id,
            "relation",
            None,
            Some(("uses", from, to)),
            &body,
        )
        .await;
    }
    tx.commit().await.unwrap();
    support::four_more(&rig.store).await;
    let target = rig.target("T", "2028-12-31").await;
    for id in ids.iter().skip(1).step_by(2).take(500) {
        line(&rig, target, json!({ "outcome": "retire", "item": id })).await;
    }
    let pattern = rig.planned(json!({ "kind": "pattern", "name": "P" })).await;
    for n in 0..5 {
        rig.planned(json!({ "kind": "pattern_role", "pattern": pattern, "name": format!("R{n}"), "required": true,
            "expects": "it_component", "approved": [ids[n * 2 + 1]] }))
            .await;
    }
    for id in ids.iter().step_by(2).take(200) {
        rig.planned(json!({ "kind": "pattern_following", "pattern": pattern, "application": id }))
            .await;
    }
    for (key, params, most) in [
        (ReportKey::TargetGap, json!({ "target": target }), 500),
        (ReportKey::PatternCheck, json!({}), 1_000),
    ] {
        let mut times = Vec::new();
        for _ in 0..20 {
            let started = Instant::now();
            rig.report(key, params.clone()).await.unwrap();
            times.push(started.elapsed().as_millis());
        }
        times.sort_unstable();
        println!("{key:?}: {times:?} ms");
        assert!(times[18] < most, "{key:?} p95 {} ms", times[18]);
    }
}

async fn insert(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    id: RegisterItemId,
    item_kind: &str,
    core_type: Option<&str>,
    ends: Option<(&str, RegisterItemId, RegisterItemId)>,
    body: &Value,
) {
    sqlx::query(
        "INSERT INTO register_items (register_id, id, item_kind, core_type, rel_kind, rel_from, rel_to, body, state, version, provenance, updated_at) \
         VALUES (?,?,?,?,?,?,?,?,'new',1,'local','2026-12-01T00:00:00Z')",
    )
    .bind(support::FIRST)
    .bind(id.to_string())
    .bind(item_kind)
    .bind(core_type)
    .bind(ends.map(|e| e.0))
    .bind(ends.map(|e| e.1.to_string()))
    .bind(ends.map(|e| e.2.to_string()))
    .bind(body.to_string())
    .execute(&mut **tx)
    .await
    .unwrap();
}
