//! Copying from another register into the one a workspace uses, and a register's name in its file
//! (RegisterService.md RGS-NR-5, RGS-NR-8 and RGS-OR-4).

mod support;

use std::collections::HashSet;

use ordin_register::{Copied, CopyWhat, LeftOut, LeftOutWhat, Need, Register};
use ordin_types::domain::register::{ElementStatus, ExtraFieldDecl, RegisterAt, Tier};
use ordin_types::{RegisterId, RegisterItemId, WorkspaceId};
use serde_json::{json, Value};
use support::{rows_of, Rig, FIRST};

/// The rig's register, and the one of a workspace.
struct Beside {
    rig: Rig,
    workspace: WorkspaceId,
    main: Register,
}

fn first() -> RegisterId {
    RegisterId::parse(FIRST).unwrap()
}

impl Beside {
    async fn new() -> Beside {
        let rig = Rig::new().await;
        let workspace = WorkspaceId::new();
        let made = rig.registers.create("Main".into(), Some(workspace)).await;
        made.unwrap();
        let at = RegisterAt::Main {
            workspace_id: workspace,
        };
        let main = rig.registers.at(at, Need::Change).await.unwrap();
        Beside {
            rig,
            workspace,
            main,
        }
    }

    async fn copy(&self, what: CopyWhat) -> Copied {
        let copied = &self.rig.registers;
        let copied = copied.copy(self.workspace, first(), vec![what]).await;
        copied.unwrap_or_else(|e| panic!("{what:?}: {e}"))
    }

    async fn main_rows(&self) -> Vec<String> {
        rows_of(&self.rig.store, &self.main.id().to_string()).await
    }
}

async fn file_of(register: &Register) -> Value {
    serde_json::from_slice(&register.export_file().await.unwrap().bytes).unwrap()
}

fn field(core_type: &str, key: &str, label: &str, more: Value) -> ExtraFieldDecl {
    let mut decl = json!({ "core_type": core_type, "key": key, "label": label, "kind": "string" });
    for (key, value) in more.as_object().unwrap() {
        decl[key] = value.clone();
    }
    serde_json::from_value(decl).unwrap()
}

fn left(on: &str, what: LeftOutWhat) -> LeftOut {
    LeftOut {
        on: on.into(),
        what,
    }
}

// Scenario: Happy path — a pattern is copied
// spec: ordin-desktop/components/RegisterService#RGS-NR-5
#[tokio::test]
async fn a_pattern_is_copied_with_its_roles_and_connections() {
    let two = Beside::new().await;
    let rig = &two.rig;
    let postgres = rig.el("it_component", "PostgreSQL").await;
    let stack = rig.el("technical_stack", "Databases").await;
    let app = rig.el("application", "Billing").await;
    let pattern = json!({ "kind": "pattern", "name": "Web application", "description": "Three parts",
        "application_place": { "column": 0, "row": 1 } });
    let pattern = rig.planned(pattern).await;
    let mut roles = Vec::new();
    for (name, more) in [
        (
            "Database",
            json!({ "approved": [postgres], "family": stack, "block": "data_store", "place": { "column": 2, "row": 1 } }),
        ),
        ("Sign-in", json!({ "block": "sign_in" })),
        ("Queue", json!({ "block": "queue", "required": false })),
    ] {
        let mut role = json!({ "kind": "pattern_role", "pattern": pattern, "name": name, "required": true, "expects": "it_component" });
        for (key, value) in more.as_object().unwrap() {
            role[key] = value.clone();
        }
        roles.push(rig.planned(role).await);
    }
    for (from, to, kind) in [
        (json!(null), roles[0], "stores_in"),
        (json!(roles[1]), roles[2], "sends_events"),
    ] {
        let link = json!({ "kind": "pattern_link", "pattern": pattern, "from": from, "to": to, "link": kind, "label": "L" });
        rig.planned(link).await;
    }
    let following = json!({ "kind": "pattern_following", "pattern": pattern, "application": app });
    let following = rig.planned(following).await;
    let exception = json!({ "kind": "pattern_exception", "following": following, "role": roles[1], "reason": "Later", "ends_on": "2028-01-01" });
    rig.planned(exception).await;
    let archived = json!({ "kind": "pattern", "id": pattern, "name": "Web application", "description": "Three parts",
        "application_place": { "column": 0, "row": 1 }, "status": "archived" });
    rig.planned(archived).await;
    let before = rows_of(&rig.store, FIRST).await;
    let theirs = file_of(&rig.service).await;

    let copied = two.copy(CopyWhat::Pattern(pattern)).await;
    assert_eq!(copied.items, 6);
    let approved = LeftOutWhat::Approved {
        name: "PostgreSQL".into(),
    };
    let family = LeftOutWhat::Family {
        name: "Databases".into(),
    };
    assert_eq!(
        copied.left_out,
        [left("Database", approved), left("Database", family)]
    );
    assert_eq!(rows_of(&rig.store, FIRST).await, before);

    let ours = file_of(&two.main).await;
    assert_eq!(ours["elements"], json!([]));
    let records = |file: &Value, kind: &str| -> Vec<Value> {
        let all = file["planning"].as_array().unwrap().iter();
        all.filter(|r| r["kind"] == kind).cloned().collect()
    };
    let copy = &records(&ours, "pattern")[0];
    assert_eq!(copy["id"], json!(copied.ids[0]));
    assert_eq!(copy["status"], "active");
    assert_eq!(copy["application_place"], json!({ "column": 0, "row": 1 }));
    // The same roles and connections, by name and place, each with an id of its own.
    let drawn = |file: &Value| {
        let roles = records(file, "pattern_role");
        let name = |id: &Value| {
            let role = roles.iter().find(|r| r["id"] == *id);
            role.map(|r| r["name"].clone())
        };
        let mut lines: Vec<String> = roles
            .iter()
            .map(|r| {
                format!(
                    "{} {} {} {}",
                    r["name"], r["block"], r["place"], r["required"]
                )
            })
            .collect();
        for l in records(file, "pattern_link") {
            let ends = (name(&l["from"]), name(&l["to"]));
            lines.push(format!("{ends:?} {} {}", l["link"], l["label"]));
        }
        lines.sort();
        lines
    };
    assert_eq!(drawn(&ours), drawn(&theirs));
    assert_eq!(drawn(&ours).len(), 5);
    assert!(records(&ours, "pattern_following").is_empty());
    assert!(records(&ours, "pattern_exception").is_empty());
    let ids = |file: &Value| -> HashSet<String> {
        let all = file["planning"].as_array().unwrap().iter();
        all.map(|r| r["id"].as_str().unwrap().to_owned()).collect()
    };
    assert!(ids(&ours).is_disjoint(&ids(&theirs)));
    assert_eq!(two.main.status().await.unwrap().changes, 6);

    // A second copy is a second pattern.
    let again = two.copy(CopyWhat::Pattern(pattern)).await;
    assert_ne!(again.ids, copied.ids);
    assert_eq!(records(&file_of(&two.main).await, "pattern").len(), 2);

    let events: Vec<String> = sqlx::query_scalar(
        "SELECT data FROM journal_events WHERE kind = 'register_copied' ORDER BY seq",
    )
    .fetch_all(rig.store.sqlite().unwrap())
    .await
    .unwrap();
    let event: Value = serde_json::from_str(&events[0]).unwrap();
    let expected = json!({ "items": 6, "left_out": 2, "register_id": two.main.id() });
    assert_eq!((events.len(), event), (2, expected));
}

// Scenario: Edge case — an extra field in both registers
// spec: ordin-desktop/components/RegisterService#RGS-NR-5
#[tokio::test]
async fn an_element_is_copied_with_what_fits() {
    let two = Beside::new().await;
    let rig = &two.rig;
    for (key, label) in [("hosting", "Hosting"), ("cost", "Cost"), ("owner", "Owner")] {
        let decl = field("business_capability", key, label, json!({}));
        rig.service.declare_field(decl).await.unwrap();
    }
    // Here the same key is a choice that lacks the value, and another field was removed again.
    let list = json!({ "kind": "enum", "enum_values": ["Cloud"] });
    let list = field("business_capability", "hosting", "Where it runs", list);
    two.main.declare_field(list).await.unwrap();
    let removed = field("business_capability", "owner", "Old owner", json!({}));
    two.main.declare_field(removed.clone()).await.unwrap();
    two.main
        .remove_field(removed.core_type, removed.key)
        .await
        .unwrap();

    let parent = rig.el("business_capability", "Finance").await;
    let text = |value: &str| json!({ "kind": "string", "value": value });
    let billing = json!({ "core_type": "business_capability", "name": "Billing", "description": "Bills", "tags": ["money"],
        "parent": parent, "criticality": "high", "maturity_current": "L2", "maturity_target": "L4", "status": "active",
        "lifecycle": [{ "phase": "active", "start": "2026-01-01" }],
        "extra": { "hosting": text("Basement"), "cost": text("10"), "owner": text("Ana") } });
    let billing = rig.element(billing).await.unwrap().element.id;
    let app = rig.el("application", "Ledger").await;
    rig.relate("supports", app, billing).await.unwrap();
    let before = rows_of(&rig.store, FIRST).await;

    let copied = two.copy(CopyWhat::Element(billing)).await;
    let finance = LeftOutWhat::Parent {
        name: "Finance".into(),
    };
    let hosting = LeftOutWhat::Field {
        label: "Hosting".into(),
    };
    assert_eq!(
        copied.left_out,
        [left("Billing", finance), left("Billing", hosting)]
    );
    // The element and the two fields declared for it.
    assert_eq!(copied.items, 3);
    assert_eq!(rows_of(&rig.store, FIRST).await, before);

    let theirs = rig.service.get(Tier::Local, billing).await.unwrap();
    let ours = two.main.get(Tier::Local, copied.ids[0]).await.unwrap();
    let mut expected = theirs.element.element;
    expected.id = copied.ids[0];
    expected.parent = None;
    expected.extra.retain(|key, _| key.0 != "hosting");
    assert_ne!(copied.ids, [billing]);
    assert_eq!(expected.status, ElementStatus::Active);
    assert_eq!(ours.element.element, expected);
    assert!(ours.relations.is_empty());
    let mut labels: Vec<_> = two.main.declarations().await.unwrap();
    labels.sort_by(|a, b| a.label.cmp(&b.label));
    let labels: Vec<_> = labels.iter().map(|d| d.label.as_str()).collect();
    assert_eq!(labels, ["Cost", "Owner", "Where it runs"]);

    // The copy can be changed here, and the original does not follow.
    let again = two.copy(CopyWhat::Element(billing)).await;
    assert_eq!(again.items, 1);
    two.main.delete(copied.ids[0]).await.unwrap();
    assert!(two.main.get(Tier::Local, again.ids[0]).await.is_ok());
    assert_eq!(rows_of(&rig.store, FIRST).await, before);
}

// Scenario: Happy path — three items copied together; Edge case — an item of the same name
// spec: ordin-desktop/components/RegisterService#RGS-OR-4
#[tokio::test]
async fn several_items_are_copied_together_and_answered_in_order() {
    let two = Beside::new().await;
    let rig = &two.rig;
    let decl = field("application", "cost", "Cost", json!({}));
    rig.service.declare_field(decl).await.unwrap();
    let app = |name: &str| json!({ "core_type": "application", "name": name, "extra": { "cost": { "kind": "string", "value": "10" } } });
    let billing = rig.element(app("Billing")).await.unwrap().element.id;
    let ledger = rig.element(app("Ledger")).await.unwrap().element.id;
    rig.relate("depends_on", billing, ledger).await.unwrap();
    let pattern = json!({ "kind": "pattern", "name": "Standard web application" });
    let pattern = rig.planned(pattern).await;
    let own = json!({ "core_type": "application", "name": "Billing" });
    let own = ordin_register::ElementInput {
        id: None,
        fields: own.as_object().unwrap().clone(),
    };
    let local = ordin_types::domain::register::Provenance::Local;
    two.main.upsert_element(own, None, local).await.unwrap();
    let before = rows_of(&rig.store, FIRST).await;

    let (element, pattern) = (CopyWhat::Element, CopyWhat::Pattern(pattern));
    let what = vec![element(ledger), pattern, element(billing), element(ledger)];
    let copied = rig.registers.copy(two.workspace, first(), what).await;
    let copied = copied.unwrap();
    // The field the two share is declared once, and the entry named twice is copied once.
    assert_eq!((copied.items, copied.left_out.len()), (4, 0));
    assert_eq!(copied.ids.len(), 4);
    assert_eq!(copied.ids[0], copied.ids[3]);
    let ours = file_of(&two.main).await;
    let mut names: Vec<_> = ours["elements"].as_array().unwrap().iter().collect();
    names.sort_by_key(|e| e["name"].as_str());
    let names: Vec<_> = names.iter().map(|e| e["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Billing", "Billing", "Ledger"]);
    let of = |id: RegisterItemId| two.main.get(Tier::Local, id);
    assert_eq!(
        of(copied.ids[0]).await.unwrap().element.element.name,
        "Ledger"
    );
    assert_eq!(
        of(copied.ids[2]).await.unwrap().element.element.name,
        "Billing"
    );
    assert_eq!(ours["planning"][0]["id"], json!(copied.ids[1]));
    assert_eq!(ours["relations"], json!([]));
    assert_eq!(rows_of(&rig.store, FIRST).await, before);
}

// Scenario: File and copy
// spec: ordin-desktop/components/RegisterService#RGS-AP-12
#[tokio::test]
async fn a_principle_is_copied_as_a_draft_and_joined_to_nothing() {
    let two = Beside::new().await;
    let rig = &two.rig;
    let billing = rig.el("application", "Billing").await;
    let gone = rig.el("application", "Gone").await;
    let objective = rig.el("objective", "Lower cost").await;
    let initiative = rig.el("initiative", "Replace Billing").await;
    let pattern = json!({ "kind": "pattern", "name": "Standard web application" });
    let pattern = rig.planned(pattern).await;
    let other = json!({ "kind": "principle", "name": "Build what sets us apart", "statement": "We build." });
    let other = rig.planned(other).await;
    let text = json!({ "kind": "principle", "name": "Buy before build", "statement": "We buy.", "area": "security",
        "strength": "should", "code": "P-04", "rationale": "Cheaper.", "implications": ["Look first."], "test": "Was one looked for?",
        "applies_to": { "types": ["application"], "tags": ["core"] }, "sources": ["Board"], "owner_note": "Ana",
        "review_on": "2028-01-01" });
    let mut full = text.clone();
    full["state"] = json!("agreed");
    full["objectives"] = json!([objective]);
    full["patterns"] = json!([pattern]);
    full["initiatives"] = json!([initiative]);
    full["clashes"] = json!([{ "principle": other, "note": "Buying wins." }]);
    let principle = rig.planned(full).await;
    let mut under = Vec::new();
    for element in [billing, gone, initiative] {
        let assessment = json!({ "kind": "principle_assessment", "principle": principle, "element": element, "result": "follows" });
        under.push(rig.planned(assessment).await);
    }
    // One that was deleted is not counted.
    rig.service.delete(under[1]).await.unwrap();
    let before = rows_of(&rig.store, FIRST).await;

    let what = vec![
        CopyWhat::Principle(principle),
        CopyWhat::Pattern(pattern),
        CopyWhat::Element(objective),
        CopyWhat::Principle(other),
    ];
    let copied = rig.registers.copy(two.workspace, first(), what).await;
    let copied = copied.unwrap();
    assert_eq!((copied.ids.len(), copied.items), (4, 4));
    let named = |name: &str| name.to_owned();
    let expected = [
        LeftOutWhat::Objective {
            name: named("Lower cost"),
        },
        LeftOutWhat::Pattern {
            name: named("Standard web application"),
        },
        LeftOutWhat::Initiative {
            name: named("Replace Billing"),
        },
        LeftOutWhat::Clash {
            name: named("Build what sets us apart"),
        },
        LeftOutWhat::Assessments { count: 2 },
    ];
    let expected = expected.map(|what| left("Buy before build", what));
    assert_eq!(copied.left_out, expected);

    // The text as it was, and nothing it was joined to, though three of the four were copied beside it.
    let ours = file_of(&two.main).await;
    let records = ours["planning"].as_array().unwrap();
    assert_eq!(records.len(), 3);
    let copy = records.iter().find(|r| r["id"] == json!(copied.ids[0]));
    let mut wanted = text;
    wanted["id"] = json!(copied.ids[0]);
    wanted["state"] = json!("draft");
    for list in ["objectives", "patterns", "initiatives", "clashes"] {
        wanted[list] = json!([]);
    }
    assert_eq!(copy, Some(&wanted));
    assert_ne!(copied.ids[0], principle);
    assert_eq!(rows_of(&rig.store, FIRST).await, before);

    // An exception is counted beside the assessments, and a principle with nothing leaves nothing out.
    let must = json!({ "kind": "principle", "name": "One sign-in", "statement": "One." });
    let must = rig.planned(must).await;
    let exception = json!({ "kind": "principle_exception", "principle": must, "element": billing, "reason": "r", "ends_on": "2028-12-31" });
    rig.planned(exception).await;
    let again = two.copy(CopyWhat::Principle(must)).await;
    let one = LeftOutWhat::Exceptions { count: 1 };
    assert_eq!(again.left_out, [left("One sign-in", one)]);
    let plain = two.copy(CopyWhat::Principle(other)).await;
    assert_eq!((plain.items, plain.left_out.len()), (1, 0));
}

// spec: ordin-desktop/components/RegisterService#RGS-OR-4
#[tokio::test]
async fn a_copy_that_may_not_be_made_writes_nothing() {
    let two = Beside::new().await;
    let rig = &two.rig;
    let app = rig.el("application", "Billing").await;
    let gone = rig.el("application", "Gone").await;
    rig.service.delete(gone).await.unwrap();
    let target = rig.target("Stage", "2028-12-31").await;
    let hidden = rig.registers.create("Hidden".into(), None).await.unwrap();
    let before = two.main_rows().await;
    let element = CopyWhat::Element;
    let main = two.main.id();
    for (from, what, code) in [
        // Any other register may be copied from, so this one is reached and does not hold the item.
        (hidden.id, element(app), "RGS_NOT_FOUND"),
        (RegisterId::new(), element(app), "RGS_REGISTER_UNKNOWN"),
        (main, element(app), "RGS_REGISTER_UNKNOWN"),
        (first(), element(gone), "RGS_NOT_FOUND"),
        (first(), element(RegisterItemId::new()), "RGS_NOT_FOUND"),
        (first(), element(target), "RGS_NOT_FOUND"),
        (first(), CopyWhat::Pattern(target), "RGS_NOT_FOUND"),
        (first(), CopyWhat::Pattern(app), "RGS_NOT_FOUND"),
        (first(), CopyWhat::Principle(target), "RGS_NOT_FOUND"),
        (first(), CopyWhat::Principle(app), "RGS_NOT_FOUND"),
    ] {
        let refused = rig.registers.copy(two.workspace, from, vec![what]).await;
        assert_eq!(refused.unwrap_err().code(), code, "{what:?}");
    }
    let nowhere = WorkspaceId::new();
    let refused = rig
        .registers
        .copy(nowhere, first(), vec![element(app)])
        .await;
    assert_eq!(refused.unwrap_err().code(), "RGS_NO_REGISTER");
    // None, too many, and one of two that is gone: nothing is written.
    for (what, code, at) in [
        (vec![], "RGS_CORE_FIELD_VALUE", Some("/what")),
        (
            vec![element(app); 101],
            "RGS_CORE_FIELD_VALUE",
            Some("/what"),
        ),
        (vec![element(app), element(gone)], "RGS_NOT_FOUND", None),
    ] {
        let refused = rig.registers.copy(two.workspace, first(), what).await;
        let refused = refused.unwrap_err();
        assert_eq!((refused.code(), refused.at()), (code, at));
    }
    assert_eq!(two.main_rows().await, before);
}

// Scenario: Edge case — a file of before
// spec: ordin-desktop/components/RegisterService#RGS-NR-8
#[tokio::test]
async fn a_file_says_which_register_it_was_made_of() {
    let two = Beside::new().await;
    two.rig.el("application", "Billing").await;
    let file = file_of(&two.rig.service).await;
    assert_eq!(
        (&file["name"], &file["version"]),
        (&json!("My architecture"), &json!(1))
    );

    let long = "x".repeat(81);
    for (name, seen) in [
        (Some(json!("My architecture")), Some("My architecture")),
        (None, None),
        (Some(json!(long)), None),
        (Some(json!(7)), None),
    ] {
        let mut file = file.clone();
        match name {
            Some(name) => file["name"] = name,
            None => drop(file.as_object_mut().unwrap().remove("name")),
        }
        let bytes = serde_json::to_vec(&file).unwrap();
        let preview = two.main.read_import(bytes).await.unwrap();
        assert_eq!(preview.register_name.as_deref(), seen);
        assert_eq!((preview.added, preview.refused_total), (1, 0));
        let shown = serde_json::to_value(&preview).unwrap();
        assert_eq!(shown.get("register_name").and_then(Value::as_str), seen);
    }
    // Into the main register, whatever its name says; the main register keeps its own.
    let mut before = file;
    before.as_object_mut().unwrap().remove("name");
    let bytes = serde_json::to_vec(&before).unwrap();
    let preview = two.main.read_import(bytes).await.unwrap();
    let done = two.main.apply_import(preview.import_id, false).await;
    assert_eq!(done.unwrap().added, 1);
    assert_eq!(file_of(&two.main).await["name"], "Main");
}
