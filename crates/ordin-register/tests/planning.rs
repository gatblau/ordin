//! Target architectures and reference patterns on the local tier, through the service's public
//! interface (RegisterService.md RGS-TP-1 to RGS-TP-14).

mod support;

use ordin_journal::{
    ApplyMode, Datastore, DatastoreConfig, MigrationRegistry, ModuleMigrations, MIGRATIONS,
};
use ordin_register::{
    ListPlanning, PlanningActor, PlanningInput, RegisterError, RegisterService, ReportKey,
    SearchRequest,
};
use ordin_types::domain::register::planning::{PlanningKind, PlanningRecord, TargetState};
use ordin_types::domain::register::{DraftState, ElementStatus, Tier};
use ordin_types::RegisterItemId;
use serde_json::{json, Value};
use support::{Rig, TempDir};

/// The code, and the field when the error names one.
fn refused<T: std::fmt::Debug>(got: Result<T, RegisterError>) -> (&'static str, String) {
    let error = got.expect_err("a refusal");
    (error.code(), error.at().unwrap_or_default().to_owned())
}

/// The record as the fields to send again, with `changes` written over them.
async fn edited(rig: &Rig, id: RegisterItemId, changes: Value) -> Value {
    let detail = rig.service.get_planning(Tier::Local, id).await.unwrap();
    let mut fields = serde_json::to_value(&detail.record.record).unwrap();
    for (key, value) in changes.as_object().unwrap() {
        fields[key] = value.clone();
    }
    fields
}

async fn edit(rig: &Rig, id: RegisterItemId, changes: Value) -> Result<(), RegisterError> {
    rig.plan(edited(rig, id, changes).await).await.map(|_| ())
}

fn list(kind: PlanningKind) -> ListPlanning {
    ListPlanning {
        tier: Tier::Local,
        kind,
        parent: None,
        status: None,
        states: Vec::new(),
        cursor: None,
        limit: 0,
    }
}

async fn total(rig: &Rig) -> i64 {
    rig.count("SELECT count(*) + coalesce(sum(version), 0) FROM register_planning")
        .await
}

// Scenario: Happy path — a target with a line of each outcome
// spec: ordin-desktop/components/RegisterService#RGS-TP-3
#[tokio::test]
async fn a_target_with_a_line_of_each_outcome() {
    let rig = Rig::new().await;
    let (crm, old, new) = (
        rig.el("application", "CRM").await,
        rig.el("application", "Old CRM").await,
        rig.el("application", "New CRM").await,
    );
    let sales = rig.el("business_capability", "Sales").await;
    let goal = rig.el("objective", "One view of the customer").await;
    let work = rig.el("initiative", "Move the customers").await;
    let link = rig
        .relate("supports", crm, sales)
        .await
        .unwrap()
        .relation
        .id;
    let target = rig
        .planned(json!({ "kind": "target", "name": "One customer platform", "date": "2028-12-31",
            "scope": "Sales and service", "objectives": [goal], "owner_note": "Ana", "review_on": "2027-06-30" }))
        .await;
    let line = |fields: Value| {
        let mut line = json!({ "kind": "target_line", "target": target });
        for (key, value) in fields.as_object().unwrap() {
            line[key] = value.clone();
        }
        line
    };
    let keep = rig
        .planned(line(json!({ "outcome": "keep", "item": link })))
        .await;
    rig.planned(line(json!({ "outcome": "introduce",
        "proposed": { "core_type": "interface", "name": "Customer events" } })))
        .await;
    rig.planned(line(
        json!({ "outcome": "change", "item": sales, "wanted_maturity": "L3" }),
    ))
    .await;
    rig.planned(line(
        json!({ "outcome": "replace", "item": old, "replacement": new, "initiatives": [work] }),
    ))
    .await;
    let retire = rig
        .planned(line(json!({ "outcome": "retire", "item": crm })))
        .await;
    edit(&rig, retire, json!({ "note": "First" }))
        .await
        .unwrap();
    edit(&rig, retire, json!({ "note": "Second" }))
        .await
        .unwrap();

    let detail = rig.service.get_planning(Tier::Local, target).await.unwrap();
    let PlanningRecord::Target(t) = &detail.record.record else {
        panic!("a target")
    };
    assert_eq!(
        (t.name.as_str(), t.state),
        ("One customer platform", TargetState::Draft)
    );
    assert_eq!(t.objectives, [goal]);
    assert_eq!(detail.record.meta.unwrap().state, DraftState::New);
    assert_eq!(detail.children.len(), 5);
    let line_of = |id: RegisterItemId| {
        detail
            .children
            .iter()
            .find_map(|c| match &c.record {
                PlanningRecord::TargetLine(l) if l.id == id => Some(l.clone()),
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(line_of(keep).item_name, "CRM supports Sales");
    assert_eq!(line_of(retire).note.as_deref(), Some("Second"));
    assert_eq!(detail.names.len(), 7, "{:?}", detail.names);
    assert!(detail.names.iter().all(|n| !n.gone && !n.name.is_empty()));
    let history = rig
        .service
        .history(Tier::Local, retire, None, None)
        .await
        .unwrap();
    assert_eq!(history.versions.len(), 3);
    assert_eq!(rig.service.status().await.unwrap().changes, 13);
    let page = rig
        .service
        .list_planning(ListPlanning {
            parent: Some(target),
            limit: 2,
            ..list(PlanningKind::TargetLine)
        })
        .await
        .unwrap();
    assert_eq!(page.items.len(), 2);
    let next = serde_json::to_value(page.next_cursor).unwrap();
    let rest = rig
        .service
        .list_planning(ListPlanning {
            cursor: next.as_str().map(str::to_owned),
            ..list(PlanningKind::TargetLine)
        })
        .await
        .unwrap();
    assert_eq!((rest.items.len(), rest.next_cursor), (3, None));
}

// spec: ordin-desktop/components/RegisterService#RGS-TP-3
#[tokio::test]
async fn what_a_record_names_must_be_there_and_of_its_type() {
    let rig = Rig::new().await;
    let (app, component, platform) = (
        rig.el("application", "A").await,
        rig.el("it_component", "C").await,
        rig.el("platform", "P").await,
    );
    let target = rig.target("T", "2028-12-31").await;
    let pattern = rig
        .planned(json!({ "kind": "pattern", "name": "Web application" }))
        .await;
    let other = rig
        .planned(json!({ "kind": "pattern", "name": "Batch" }))
        .await;
    let role = |fields: Value| {
        let mut role = json!({ "kind": "pattern_role", "pattern": pattern, "name": "Database", "required": true,
            "expects": "it_component" });
        for (key, value) in fields.as_object().unwrap() {
            role[key] = value.clone();
        }
        role
    };
    let nothing = RegisterItemId::new();
    for (fields, at) in [
        (
            json!({ "kind": "target", "name": "X", "date": "2028-01-01", "objectives": [app] }),
            "objectives",
        ),
        (
            json!({ "kind": "target", "name": "X", "date": "2028-01-01", "leads_to": pattern }),
            "leads_to",
        ),
        (
            json!({ "kind": "target_line", "target": pattern, "outcome": "keep", "item": app }),
            "target",
        ),
        (
            json!({ "kind": "target_line", "target": target, "outcome": "keep", "item": nothing }),
            "item",
        ),
        (
            json!({ "kind": "target_line", "target": target, "outcome": "keep", "item": app, "initiatives": [app] }),
            "initiatives",
        ),
        (role(json!({ "approved": [app] })), "approved"),
        (role(json!({ "family": platform })), "family"),
        (
            role(json!({ "expects": "application", "approved": [component] })),
            "approved",
        ),
        (
            json!({ "kind": "pattern_following", "pattern": pattern, "application": component }),
            "application",
        ),
    ] {
        assert_eq!(
            refused(rig.plan(fields.clone()).await),
            ("RGS_PLANNING_REFERENCE", at.to_owned()),
            "{fields}"
        );
    }
    let good = rig
        .planned(role(
            json!({ "expects": "application", "approved": [app], "family": platform }),
        ))
        .await;
    let following = rig
        .planned(json!({ "kind": "pattern_following", "pattern": other, "application": app }))
        .await;
    let exception = json!({ "kind": "pattern_exception", "following": following, "role": good, "reason": "r",
        "ends_on": "2027-12-31" });
    assert_eq!(
        refused(rig.plan(exception).await),
        ("RGS_PLANNING_REFERENCE", "role".to_owned()),
        "a role of another pattern"
    );
    edit(&rig, pattern, json!({ "status": "archived" }))
        .await
        .unwrap();
    let late = json!({ "kind": "pattern_following", "pattern": pattern, "application": app });
    assert_eq!(refused(rig.plan(late).await).0, "RGS_PLANNING_REFERENCE");
    assert_eq!(
        refused(
            rig.plan(json!({ "kind": "target", "id": app, "name": "X", "date": "2028-01-01" }))
                .await
        )
        .0,
        "RGS_NOT_FOUND",
        "an element's id"
    );
}

// spec: ordin-desktop/components/RegisterService#RGS-TP-4
#[tokio::test]
async fn a_line_fits_its_outcome() {
    let rig = Rig::new().await;
    let (app, other, component, process, capability) = (
        rig.el("application", "A").await,
        rig.el("application", "B").await,
        rig.el("it_component", "C").await,
        rig.el("process", "P").await,
        rig.el("business_capability", "S").await,
    );
    let link = rig
        .relate("supports", app, capability)
        .await
        .unwrap()
        .relation
        .id;
    let target = rig.target("T", "2028-12-31").await;
    let proposed = json!({ "core_type": "application", "name": "N" });
    let done = json!({ "on": "2027-01-01", "note": "Done" });
    let cases = [
        (json!({ "outcome": "keep" }), "item"),
        (
            json!({ "outcome": "keep", "proposed": proposed }),
            "proposed",
        ),
        (
            json!({ "outcome": "introduce", "item": app, "proposed": proposed }),
            "proposed",
        ),
        (json!({ "outcome": "change", "item": link }), "outcome"),
        (
            json!({ "outcome": "replace", "item": link, "replacement": app }),
            "outcome",
        ),
        (json!({ "outcome": "replace", "item": app }), "replacement"),
        (
            json!({ "outcome": "replace", "item": app, "replacement": other, "proposed_replacement": proposed }),
            "replacement",
        ),
        (
            json!({ "outcome": "replace", "item": app, "replacement": app }),
            "replacement",
        ),
        (
            json!({ "outcome": "replace", "item": app, "replacement": component }),
            "replacement",
        ),
        (
            json!({ "outcome": "replace", "item": process, "replacement": app }),
            "item",
        ),
        (
            json!({ "outcome": "keep", "item": app, "replacement": other }),
            "replacement",
        ),
        (
            json!({ "outcome": "keep", "item": app, "proposed_replacement": proposed }),
            "proposed_replacement",
        ),
        (
            json!({ "outcome": "keep", "item": capability, "wanted_maturity": "L3" }),
            "wanted_maturity",
        ),
        (
            json!({ "outcome": "change", "item": app, "wanted_maturity": "L3" }),
            "wanted_maturity",
        ),
        (
            json!({ "outcome": "keep", "item": app, "done": done }),
            "done",
        ),
        (
            json!({ "outcome": "change", "item": capability, "wanted_maturity": "L3", "done": done }),
            "done",
        ),
    ];
    let before = total(&rig).await;
    for (mut fields, at) in cases {
        fields["kind"] = json!("target_line");
        fields["target"] = json!(target);
        assert_eq!(
            refused(rig.plan(fields.clone()).await),
            ("RGS_PLANNING_OUTCOME", at.to_owned()),
            "{fields}"
        );
    }
    let keep = json!({ "kind": "target_line", "target": target, "outcome": "keep", "item": app });
    rig.planned(keep.clone()).await;
    assert_eq!(refused(rig.plan(keep).await).0, "RGS_PLANNING_DUPLICATE");
    assert_eq!(total(&rig).await, before + 2);
}

// Scenario: Error path — stages out of order
// spec: ordin-desktop/components/RegisterService#RGS-TP-5
#[tokio::test]
async fn stages_come_before_the_target_they_lead_to() {
    let rig = Rig::new().await;
    let target = rig.target("T", "2028-12-31").await;
    let stage =
        |date: &str| json!({ "kind": "target", "name": "S", "date": date, "leads_to": target });
    let before = total(&rig).await;
    assert_eq!(
        refused(rig.plan(stage("2028-12-31")).await).0,
        "RGS_STAGE_DATE"
    );
    let first = rig.planned(stage("2027-12-31")).await;
    assert_eq!(
        refused(edit(&rig, target, json!({ "leads_to": first })).await).0,
        "RGS_STAGE_LOOP"
    );
    assert_eq!(
        refused(edit(&rig, target, json!({ "leads_to": target })).await).0,
        "RGS_STAGE_LOOP"
    );
    assert_eq!(
        refused(edit(&rig, target, json!({ "date": "2027-06-30" })).await).0,
        "RGS_STAGE_DATE",
        "the target moves before its stage"
    );
    assert_eq!(total(&rig).await, before + 2);
    // A stage whose target is deleted leads nowhere, and is still editable.
    rig.service.delete(target).await.unwrap();
    edit(&rig, first, json!({ "date": "2029-12-31" }))
        .await
        .unwrap();
}

// Scenario: Error path — an agreed target is fixed, and its progress is not
// spec: ordin-desktop/components/RegisterService#RGS-TP-7
#[tokio::test]
async fn an_agreed_target_is_fixed_and_its_progress_is_not() {
    let rig = Rig::new().await;
    let (app, other) = (
        rig.el("application", "A").await,
        rig.el("application", "B").await,
    );
    let work = rig.el("initiative", "I").await;
    let target = rig.target("T", "2028-12-31").await;
    let line = |fields: Value| {
        let mut line = json!({ "kind": "target_line", "target": target });
        for (key, value) in fields.as_object().unwrap() {
            line[key] = value.clone();
        }
        line
    };
    let change = rig
        .planned(line(json!({ "outcome": "change", "item": app })))
        .await;
    let coming = rig
        .planned(line(json!({ "outcome": "introduce",
            "proposed": { "core_type": "application", "name": "New" } })))
        .await;
    assert_eq!(
        refused(edit(&rig, target, json!({ "state": "agreed", "scope": "More" })).await).0,
        "RGS_TARGET_AGREED",
        "agreed and changed in one write"
    );
    edit(&rig, target, json!({ "state": "agreed" }))
        .await
        .unwrap();
    let before = total(&rig).await;
    let fixed = [
        rig.plan(line(json!({ "outcome": "keep", "item": other })))
            .await
            .map(|_| ()),
        rig.service.delete(change).await,
        edit(&rig, change, json!({ "outcome": "retire" })).await,
        edit(&rig, change, json!({ "item": other })).await,
        edit(
            &rig,
            coming,
            json!({ "proposed": { "core_type": "application", "name": "Else" } }),
        )
        .await,
        edit(&rig, target, json!({ "date": "2029-12-31" })).await,
        edit(&rig, target, json!({ "scope": "More" })).await,
    ];
    for (n, got) in fixed.into_iter().enumerate() {
        assert_eq!(refused(got).0, "RGS_TARGET_AGREED", "{n}");
    }
    assert_eq!(total(&rig).await, before);
    edit(&rig, change, json!({ "done": { "on": "2027-01-01", "note": "Live" }, "initiatives": [work], "note": "n" }))
        .await
        .unwrap();
    edit(&rig, target, json!({ "description": "Why" }))
        .await
        .unwrap();
    let interface = rig.el("interface", "Wrong").await;
    assert_eq!(
        refused(edit(&rig, coming, json!({ "proposed": null, "item": interface })).await).0,
        "RGS_TARGET_AGREED",
        "another type takes no proposal's place"
    );
    edit(&rig, coming, json!({ "proposed": null, "item": other }))
        .await
        .unwrap();
    edit(&rig, target, json!({ "state": "draft" }))
        .await
        .unwrap();
    edit(&rig, target, json!({ "date": "2029-12-31" }))
        .await
        .unwrap();
}

// Scenario Outline: Error path — what an agent may not do
// spec: ordin-desktop/components/RegisterService#RGS-TP-6
// spec: ordin-desktop/components/RegisterService#RGS_PERSON_ONLY
#[tokio::test]
async fn an_agent_drafts_and_only_a_person_decides() {
    let rig = Rig::new().await;
    let agent = PlanningActor::Agent;
    let app = rig.el("application", "A").await;
    let work = rig.el("initiative", "I").await;
    let new = json!({ "kind": "target", "name": "T", "date": "2028-12-31" });
    let target = rig.plan_as(agent, new.clone()).await.unwrap().record.id();
    let line = json!({ "kind": "target_line", "target": target, "outcome": "change", "item": app });
    let drafted = rig.plan_as(agent, line.clone()).await.unwrap().record.id();
    let pattern = rig.planned(json!({ "kind": "pattern", "name": "P" })).await;
    let role = rig
        .planned(json!({ "kind": "pattern_role", "pattern": pattern, "name": "R", "required": true, "expects": "it_component" }))
        .await;
    let following = rig
        .planned(json!({ "kind": "pattern_following", "pattern": pattern, "application": app }))
        .await;
    let exception = json!({ "kind": "pattern_exception", "following": following, "role": role, "reason": "r",
        "ends_on": "2027-12-31" });
    rig.planned(exception.clone()).await;
    let before = total(&rig).await;
    let mut agreed = new;
    agreed["state"] = json!("agreed");
    for fields in [
        agreed,
        edited(&rig, target, json!({ "state": "superseded" })).await,
        edited(&rig, drafted, json!({ "initiatives": [work] })).await,
        edited(
            &rig,
            drafted,
            json!({ "done": { "on": "2027-01-01", "note": "n" } }),
        )
        .await,
        {
            let mut again = exception;
            again["following"] = json!(following);
            again["reason"] = json!("another");
            again["id"] = json!(rig
                .service
                .list_planning(list(PlanningKind::PatternException))
                .await
                .unwrap()
                .items[0]
                .record
                .id());
            again
        },
    ] {
        assert_eq!(
            refused(rig.plan_as(agent, fields.clone()).await).0,
            "RGS_PERSON_ONLY",
            "{fields}"
        );
    }
    assert_eq!(total(&rig).await, before);
    rig.plan_as(
        agent,
        edited(&rig, drafted, json!({ "note": "Drafted" })).await,
    )
    .await
    .unwrap();
}

// Scenario: Edge case — an element behind a line is deleted
// spec: ordin-desktop/components/RegisterService#RGS-TP-8
#[tokio::test]
async fn deleting_an_item_leaves_its_line_and_deleting_a_parent_takes_its_children() {
    let rig = Rig::new().await;
    let app = rig.el("application", "Billing").await;
    let target = rig.target("T", "2028-12-31").await;
    let line = rig
        .planned(json!({ "kind": "target_line", "target": target, "outcome": "keep", "item": app }))
        .await;
    rig.service.delete(app).await.unwrap();
    edit(&rig, line, json!({ "note": "Still here" }))
        .await
        .unwrap();
    let detail = rig.service.get_planning(Tier::Local, target).await.unwrap();
    assert_eq!(detail.names.len(), 1);
    assert!(detail.names[0].gone);
    assert_eq!(detail.names[0].name, "Billing");

    let app = rig.el("application", "Shop").await;
    let pattern = rig.planned(json!({ "kind": "pattern", "name": "P" })).await;
    let mut made = Vec::new();
    for name in ["Database", "Queue"] {
        made.push(rig
            .planned(json!({ "kind": "pattern_role", "pattern": pattern, "name": name, "required": true, "expects": "it_component" }))
            .await);
    }
    let following = rig
        .planned(json!({ "kind": "pattern_following", "pattern": pattern, "application": app }))
        .await;
    for role in &made {
        rig.planned(json!({ "kind": "pattern_exception", "following": following, "role": role, "reason": "r",
            "ends_on": "2027-12-31" }))
            .await;
    }
    let live = "SELECT count(*) FROM register_planning WHERE state != 'removed'";
    assert_eq!(rig.count(live).await, 8);
    assert_eq!(
        rig.service
            .get_planning(Tier::Local, pattern)
            .await
            .unwrap()
            .children
            .len(),
        5
    );
    rig.service.delete(made[0]).await.unwrap();
    assert_eq!(rig.count(live).await, 6, "a role takes its exception");
    rig.service.delete(pattern).await.unwrap();
    assert_eq!(rig.count(live).await, 2);
    rig.service.delete(target).await.unwrap();
    assert_eq!(rig.count(live).await, 0);
    assert_eq!(
        refused(rig.service.get_planning(Tier::Local, target).await).0,
        "RGS_NOT_FOUND"
    );
    assert_eq!(refused(rig.service.delete(target).await).0, "RGS_NOT_FOUND");
}

// spec: ordin-desktop/components/RegisterService#RGS-TP-13
#[tokio::test]
async fn limits_duplicates_and_a_stale_version() {
    let rig = Rig::new().await;
    let app = rig.el("application", "A").await;
    let pattern = rig.planned(json!({ "kind": "pattern", "name": "P" })).await;
    let role = json!({ "kind": "pattern_role", "pattern": pattern, "name": "R", "required": false, "expects": "it_component" });
    let first = rig.planned(role.clone()).await;
    for _ in 1..50 {
        rig.planned(role.clone()).await;
    }
    assert_eq!(
        refused(rig.plan(role.clone()).await).0,
        "RGS_PLANNING_LIMIT"
    );
    edit(&rig, first, json!({ "name": "Renamed" }))
        .await
        .unwrap();
    rig.service.delete(first).await.unwrap();
    let again = rig.planned(role).await;
    let following = json!({ "kind": "pattern_following", "pattern": pattern, "application": app });
    let followed = rig.planned(following.clone()).await;
    assert_eq!(
        refused(rig.plan(following).await).0,
        "RGS_PLANNING_DUPLICATE"
    );
    let exception = json!({ "kind": "pattern_exception", "following": followed, "role": again, "reason": "r",
        "ends_on": "2027-12-31" });
    rig.planned(exception.clone()).await;
    assert_eq!(
        refused(rig.plan(exception).await).0,
        "RGS_PLANNING_DUPLICATE"
    );
    let stale: PlanningInput =
        serde_json::from_value(json!({ "id": pattern, "kind": "pattern", "name": "Q" })).unwrap();
    assert_eq!(
        refused(
            rig.service
                .upsert_planning(stale, Some(7), PlanningActor::Person)
                .await
        )
        .0,
        "RGS_VERSION_STALE"
    );
    let archived = ListPlanning {
        status: Some(ElementStatus::Archived),
        ..list(PlanningKind::Pattern)
    };
    assert!(rig
        .service
        .list_planning(archived.clone())
        .await
        .unwrap()
        .items
        .is_empty());
    let misplaced = ListPlanning {
        kind: PlanningKind::PatternRole,
        ..archived
    };
    assert_eq!(
        refused(rig.service.list_planning(misplaced).await).0,
        "RGS_FILTER_FIELD_UNKNOWN"
    );
}

// Scenario: Existing reads do not see planning records
// spec: ordin-desktop/components/RegisterService#RGS-TP-2
#[tokio::test]
async fn existing_reads_do_not_see_planning_records() {
    let rig = Rig::new().await;
    let app = rig.el("application", "A").await;
    let component = rig.el("it_component", "C").await;
    let objective = rig.el("objective", "O").await;
    rig.relate("uses", app, component).await.unwrap();
    let reports = [
        (ReportKey::Inventory, json!({})),
        (ReportKey::Completeness, json!({})),
        (ReportKey::Landscape, json!({})),
        (ReportKey::LifecycleHorizon, json!({ "months": 12 })),
        (ReportKey::Radar, json!({})),
        (
            ReportKey::Roadmap,
            json!({ "from": "2027-01-01", "to": "2027-12-31" }),
        ),
        (ReportKey::MaturityGap, json!({})),
        (ReportKey::DependencyImpact, json!({})),
        (ReportKey::Duplication, json!({})),
        (ReportKey::TechnologyOverlap, json!({})),
        (ReportKey::Portfolio, json!({})),
        (
            ReportKey::Matrix,
            json!({ "rows": "application", "columns": "it_component" }),
        ),
    ];
    let read = || async {
        let mut answers = vec![serde_json::to_value(
            rig.service
                .search(SearchRequest::all(Tier::Local))
                .await
                .unwrap(),
        )
        .unwrap()];
        for (key, params) in &reports {
            answers.push(
                serde_json::to_value(rig.report(*key, params.clone()).await.unwrap()).unwrap(),
            );
        }
        answers
    };
    let before = read().await;
    let target = rig
        .planned(json!({ "kind": "target", "name": "A target", "date": "2027-12-31", "objectives": [objective] }))
        .await;
    rig.planned(
        json!({ "kind": "target_line", "target": target, "outcome": "introduce",
        "proposed": { "core_type": "application", "name": "A new one" } }),
    )
    .await;
    let pattern = rig
        .planned(json!({ "kind": "pattern", "name": "A pattern" }))
        .await;
    rig.planned(json!({ "kind": "pattern_following", "pattern": pattern, "application": app }))
        .await;
    assert_eq!(read().await, before);
    assert_eq!(
        refused(rig.service.get(Tier::Local, target).await).0,
        "RGS_NOT_FOUND"
    );
}

// Scenario: Migration 3 keeps everything
// spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-2
#[tokio::test]
async fn migration_3_keeps_everything() {
    let dir = TempDir::new();
    let store = Datastore::open(DatastoreConfig::Sqlite {
        path: dir.0.join("journal.db"),
        backup_dir: dir.0.join("backups"),
    })
    .await
    .unwrap();
    let pool = store.sqlite().unwrap().clone();
    let all = RegisterService::migrations();
    let apply = |steps: usize| {
        let store = store.clone();
        let register = ModuleMigrations {
            module: all.module,
            sqlite: &all.sqlite[..steps],
            postgres: all.postgres,
        };
        async move {
            let mut registry = MigrationRegistry::new();
            registry.register(MIGRATIONS).unwrap();
            registry.register(register).unwrap();
            registry
                .apply(&store, ApplyMode::ApplyPending)
                .await
                .unwrap();
        }
    };
    apply(2).await;
    for sql in [
        "INSERT INTO register_items (id, item_kind, core_type, body, state, version, provenance, updated_at) VALUES \
         ('a', 'element', 'application', '{\"name\":\"Alpha\"}', 'clean', 1, 'shared', '2026-12-01T00:00:00Z'), \
         ('b', 'element', 'process', '{\"name\":\"Beta\"}', 'conflicting', 2, 'local', '2026-12-01T00:00:00Z'), \
         ('f', 'field_decl', NULL, '{\"key\":\"k\"}', 'new', 1, 'local', '2026-12-01T00:00:00Z')",
        "INSERT INTO register_items (id, item_kind, rel_kind, rel_from, rel_to, body, state, version, provenance, updated_at) \
         VALUES ('r', 'relation', 'supports', 'a', 'b', '{}', 'new', 1, 'local', '2026-12-01T00:00:00Z')",
        "INSERT INTO register_versions VALUES ('a', 1, '{\"name\":\"Alpha\"}', '2026-12-01T00:00:00Z', NULL)",
        "INSERT INTO register_links VALUES ('a', 'fixture', 's', 'x', NULL, '2026-12-01T00:00:00Z')",
        "INSERT INTO register_conflicts VALUES ('b', '{\"name\":\"B\"}', 4, 'pull')",
        "INSERT INTO register_settings (id, backend_id, team_id, last_pull_revision) VALUES (1, 'b', 't', 7)",
    ] {
        sqlx::query(sql).execute(&pool).await.unwrap();
    }
    let read = || async {
        let mut rows: Vec<String> = Vec::new();
        for sql in [
            "SELECT json_array(id, item_kind, core_type, rel_from, rel_to, body, state, version, provenance, updated_at) FROM register_items ORDER BY id",
            "SELECT json_array(item_id, version, body, recorded_at, recorded_to) FROM register_versions",
            "SELECT json_array(item_id, connector, scope, external_id) FROM register_links",
            "SELECT json_array(item_id, theirs, theirs_revision, source) FROM register_conflicts",
            "SELECT json_array(backend_id, team_id, last_pull_revision) FROM register_settings",
            "SELECT json_array(rowid) FROM register_fts WHERE register_fts MATCH 'alpha'",
            "SELECT json_array(version, checksum) FROM schema_migrations WHERE module = 'register' AND version < 3 ORDER BY version",
        ] {
            rows.extend(sqlx::query_scalar::<_, String>(sql).fetch_all(&pool).await.unwrap());
        }
        rows
    };
    let before = read().await;
    assert_eq!(before.len(), 11);
    apply(3).await;
    assert_eq!(read().await, before);
    let pulled: i64 =
        sqlx::query_scalar("SELECT last_planning_pull_revision FROM register_settings")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(pulled, 0);
}
