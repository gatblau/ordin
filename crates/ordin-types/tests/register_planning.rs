//! Planning records: their JSON form and the limits of their fields (SharedTypes.md ST-TP-1,
//! RegisterService.md RGS-TP-3).

use ordin_types::domain::register::planning::{
    record, Block, Outcome, PlanningKind, PlanningRecord,
};
use ordin_types::domain::register::Provenance;
use ordin_types::RegisterItemId;
use serde_json::{json, Map, Value};

fn id() -> RegisterItemId {
    RegisterItemId::new()
}

fn one_of_each() -> [Value; 7] {
    [
        json!({ "kind": "target", "id": id(), "name": "One platform", "description": "d", "scope": "s",
            "date": "2028-12-31", "state": "agreed", "status": "active", "objectives": [id()], "leads_to": id(),
            "owner_note": "o", "review_on": "2027-06-01", "provenance": "local" }),
        json!({ "kind": "target_line", "id": id(), "target": id(), "outcome": "change", "item": id(),
            "item_name": "CRM", "wanted_maturity": null, "done": { "on": "2027-01-01", "note": "n" },
            "initiatives": [id()], "note": "n", "provenance": "local" }),
        json!({ "kind": "pattern", "id": id(), "name": "Web application", "description": "d", "status": "archived",
            "owner_note": "o", "review_on": "2027-06-01", "application_place": { "column": 0, "row": 23 }, "provenance": "shared" }),
        json!({ "kind": "pattern_role", "id": id(), "pattern": id(), "name": "Database", "description": "d",
            "required": true, "expects": "it_component", "approved": [id()], "family": id(), "block": "sign_in", "place": { "column": 1, "row": 2 },
            "provenance": "local" }),
        json!({ "kind": "pattern_following", "id": id(), "pattern": id(), "application": id(), "provenance": "local" }),
        json!({ "kind": "pattern_exception", "id": id(), "following": id(), "role": id(), "reason": "r",
            "ends_on": "2027-03-31", "provenance": "local" }),
        json!({ "kind": "pattern_link", "id": id(), "pattern": id(), "from": id(), "to": null, "link": "sends_events",
            "label": "Orders", "provenance": "local" }),
    ]
}

fn read(value: &Value) -> Result<PlanningRecord, String> {
    let fields: Map<String, Value> = value.as_object().expect("an object").clone();
    let id = serde_json::from_value(value["id"].clone()).expect("an id");
    record(id, &fields, Provenance::Local).map_err(|e| format!("{} {e:?}", e.code()))
}

fn with(mut value: Value, field: &str, to: Value) -> Value {
    value[field] = to;
    value
}

// spec: ordin-desktop/components/SharedTypes#ST-TP-1
// spec: ordin-desktop/components/SharedTypes#ST-TP-3
#[test]
fn each_kind_round_trips_under_its_name() {
    for (value, kind) in one_of_each().iter().zip(PlanningKind::ALL) {
        let mut value = value.clone();
        value["provenance"] = serde_json::to_value(Provenance::Local).expect("provenance");
        let read: PlanningRecord = serde_json::from_value(value.clone()).expect("a record");
        assert_eq!(read.kind(), kind);
        assert_eq!(value["kind"], kind.as_str());
        let written = serde_json::to_value(&read).expect("JSON");
        assert_eq!(
            serde_json::from_value::<PlanningRecord>(written.clone()).expect("again"),
            read
        );
        for (field, was) in value.as_object().expect("fields") {
            if !was.is_null() {
                assert_eq!(&written[field], was, "{field} of {}", kind.as_str());
            }
        }
    }
    // A role written before there were pictures.
    let old = json!({ "kind": "pattern_role", "id": id(), "pattern": id(), "name": "Cache", "required": true, "expects": "it_component" });
    let PlanningRecord::PatternRole(old) = serde_json::from_value(old).expect("an older role")
    else {
        panic!("a role")
    };
    assert_eq!((old.block, old.place), (Block::Service, None));
    assert!(serde_json::from_value::<Outcome>(json!("upgrade")).is_err());
}

// spec: ordin-desktop/components/RegisterService#RGS-TP-3
#[test]
fn a_field_outside_its_limits_is_refused_at_its_name() {
    let [target, line, pattern, role, following, exception, link] = one_of_each();
    let long = |n: usize| json!("é".repeat(n));
    let ids = |n: usize| json!((0..n).map(|_| id()).collect::<Vec<_>>());
    let twice = id();
    let refused = [
        (&target, "name", json!("")),
        (&target, "name", long(201)),
        (&target, "description", long(20_001)),
        (&target, "scope", long(2_001)),
        (&target, "date", json!("31/12/2028")),
        (&target, "date", Value::Null),
        (&target, "state", json!("approved")),
        (&target, "objectives", ids(21)),
        (&target, "objectives", json!([twice, twice])),
        (&target, "owner_note", long(501)),
        (&line, "outcome", json!("upgrade")),
        (&line, "done", json!({ "on": "2027-01-01", "note": "" })),
        (
            &line,
            "proposed",
            json!({ "core_type": "application", "name": "" }),
        ),
        (&line, "wanted_maturity", json!("L9")),
        (&line, "initiatives", ids(21)),
        (&line, "note", long(2_001)),
        (&pattern, "name", long(201)),
        (&role, "name", long(121)),
        (&role, "required", json!("yes")),
        (&role, "expects", json!("platform")),
        (&role, "approved", ids(51)),
        (&following, "application", Value::Null),
        (&exception, "reason", json!("")),
        (&exception, "ends_on", Value::Null),
        (
            &pattern,
            "application_place",
            json!({ "column": 0, "row": 24 }),
        ),
        (&role, "place", json!({ "column": 24, "row": 0 })),
        (&role, "block", json!("cloud")),
        (&link, "label", json!("")),
        (&link, "label", long(81)),
        (&link, "link", json!("likes")),
        (&link, "link", Value::Null),
    ];
    for (from, field, to) in refused {
        let got = read(&with(from.clone(), field, to)).expect_err(field);
        assert!(got.starts_with("RGS_CORE_FIELD_VALUE"), "{field}: {got}");
        assert!(got.contains(field), "{field}: {got}");
    }
    for value in one_of_each() {
        let unknown = read(&with(value.clone(), "colour", json!("red"))).expect_err("unknown");
        assert!(unknown.starts_with("RGS_UNKNOWN_FIELD") && unknown.contains("colour"));
        assert!(read(&value).is_ok(), "{value}");
    }
    assert!(read(&with(target, "name", long(200))).is_ok());
}
