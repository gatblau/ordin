//! Planning records: their JSON form and the limits of their fields (SharedTypes.md ST-TP-1,
//! RegisterService.md RGS-TP-3).

use ordin_types::domain::register::planning::{
    record, Block, Outcome, PlanningKind, PlanningRecord, PrincipleArea, PrincipleState, Strength,
};
use ordin_types::domain::register::wire::ReportKey;
use ordin_types::domain::register::{CoreType, Provenance};
use ordin_types::RegisterItemId;
use serde_json::{json, Map, Value};

fn id() -> RegisterItemId {
    RegisterItemId::new()
}

fn one_of_each() -> [Value; 10] {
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
        json!({ "kind": "principle", "id": id(), "name": "Buy before build", "statement": "s", "area": "security", "strength": "should",
            "code": "P-04", "rationale": "r", "implications": ["i"], "test": "t",
            "applies_to": { "types": ["application", "interface"], "tags": ["core"] }, "sources": ["s"], "owner_note": "o",
            "review_on": "2027-06-01", "state": "agreed", "agreed_at": "2026-12-27T10:00:00.000Z", "objectives": [id()], "patterns": [id()],
            "initiatives": [id()], "clashes": [{ "principle": id(), "note": "n" }], "provenance": "local" }),
        json!({ "kind": "principle_assessment", "id": id(), "principle": id(), "element": id(), "element_name": "Billing",
            "result": "not_relevant", "note": "n", "made_at": "2026-12-27T10:00:00.000Z", "made_by": "agent", "provenance": "local" }),
        json!({ "kind": "principle_exception", "id": id(), "principle": id(), "element": id(), "element_name": "Billing", "reason": "r",
            "ends_on": "2027-03-31", "initiative": id(), "provenance": "local" }),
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
// spec: ordin-desktop/components/SharedTypes#ST-AP-1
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

// spec: ordin-desktop/components/SharedTypes#ST-AP-1
#[test]
fn a_principle_with_little_said() {
    let little = json!({ "kind": "principle", "id": id(), "name": "N", "statement": "S", "provenance": Provenance::Local });
    let mut as_input = little.clone();
    as_input.as_object_mut().unwrap().remove("provenance");
    for read in [
        serde_json::from_value(little.clone()).expect("a principle"),
        read(&as_input).expect("an input"),
    ] {
        let PlanningRecord::Principle(p) = read else {
            panic!("a principle")
        };
        assert_eq!(
            (p.area, p.strength, p.state),
            (
                PrincipleArea::General,
                Strength::Must,
                PrincipleState::Draft
            )
        );
        assert!(p.applies_to.types.is_empty() && p.applies_to.tags.is_empty());
        assert!(p.implications.is_empty() && p.sources.is_empty() && p.clashes.is_empty());
        assert!(p.objectives.is_empty() && p.patterns.is_empty() && p.initiatives.is_empty());
        assert_eq!(p.agreed_at, None);
    }
    assert!(serde_json::from_value::<PrincipleArea>(json!("integration")).is_err());
}

// spec: ordin-desktop/components/SharedTypes#ST-AP-1
// spec: ordin-desktop/components/SharedTypes#ST-AP-2
#[test]
fn the_types_offered_for_an_area_and_the_name_of_the_check() {
    use CoreType::*;
    for (area, types) in [
        ("general", &[Application, Platform][..]),
        ("business", &[BusinessCapability, Process]),
        ("product", &[Application, Platform]),
        ("application", &[Application, Interface]),
        ("data", &[DataObject, Interface]),
        ("technology", &[ItComponent, TechnicalStack]),
        (
            "security",
            &[Application, Interface, DataObject, ItComponent],
        ),
        ("governance", &[Initiative]),
    ] {
        let read: PrincipleArea = serde_json::from_value(json!(area)).expect(area);
        assert_eq!(read.default_types(), types, "{area}");
    }
    assert_eq!(
        serde_json::to_value(ReportKey::PrincipleCheck).unwrap(),
        json!("principle_check")
    );
}

// spec: ordin-desktop/components/RegisterService#RGS-TP-3
#[test]
fn a_field_outside_its_limits_is_refused_at_its_name() {
    let [target, line, pattern, role, following, exception, link, principle, assessment, accepted] =
        one_of_each();
    let long = |n: usize| json!("é".repeat(n));
    let ids = |n: usize| json!((0..n).map(|_| id()).collect::<Vec<_>>());
    let texts = |n: usize| json!((0..n).map(|i| i.to_string()).collect::<Vec<_>>());
    let twice = id();
    let clash = |n: usize| json!({ "principle": twice, "note": "n".repeat(n) });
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
        (&principle, "name", long(201)),
        (&principle, "statement", Value::Null),
        (&principle, "statement", long(501)),
        (&principle, "area", json!("integration")),
        (&principle, "strength", json!("may")),
        (&principle, "code", long(21)),
        (&principle, "rationale", long(5_001)),
        (&principle, "implications", texts(21)),
        (&principle, "implications", json!([""])),
        (&principle, "test", long(2_001)),
        (&principle, "sources", json!([long(501)])),
        (&principle, "owner_note", long(501)),
        (&principle, "state", json!("approved")),
        (&principle, "patterns", ids(21)),
        (&principle, "clashes", json!([clash(1), clash(2)])),
        (&principle, "clashes", json!([clash(0)])),
        (&principle, "clashes", json!([clash(2_001)])),
        (
            &principle,
            "applies_to",
            json!({ "types": ["process", "process"] }),
        ),
        (
            &principle,
            "applies_to",
            json!({ "types": ["process"], "tags": ["a", "a"] }),
        ),
        (
            &principle,
            "applies_to",
            json!({ "types": ["process"], "tags": texts(31) }),
        ),
        (
            &principle,
            "applies_to",
            json!({ "types": ["process"], "tags": [long(41)] }),
        ),
        (&principle, "applies_to", json!({ "tags": ["a"] })),
        (&assessment, "element", Value::Null),
        (&assessment, "result", json!("met")),
        (&assessment, "note", long(2_001)),
        (&assessment, "made_by", json!("robot")),
        // A blank reason has no rule of its own, as a blank note or rationale has (RGS-AP-2, RGS-AP-5).
        (&accepted, "reason", json!("")),
        (&accepted, "ends_on", Value::Null),
        (&accepted, "initiative", json!("none")),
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
