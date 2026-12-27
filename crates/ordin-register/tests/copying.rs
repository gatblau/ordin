//! Copying from a register a workspace shows into its main one, and a register's name in its file
//! (RegisterService.md RGS-NR-5 and RGS-NR-8).

mod support;

use std::collections::HashSet;

use ordin_register::{Copied, CopyWhat, LeftOut, LeftOutWhat, Need, Register, RegisterChoice};
use ordin_types::domain::register::{ElementStatus, ExtraFieldDecl, RegisterAt, Tier};
use ordin_types::{RegisterId, RegisterItemId, WorkspaceId};
use serde_json::{json, Value};
use support::{rows_of, Rig, FIRST};

/// The rig's register, shown beside the main register of a workspace.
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
        let choice = RegisterChoice {
            main: made.unwrap().id,
            shown: vec![first()],
        };
        let set = rig.registers.set_workspace(workspace, choice).await;
        set.unwrap();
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
        let copied = self.rig.registers.copy(self.workspace, first(), what).await;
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
    assert_eq!(copy["id"], json!(copied.id));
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
    assert_ne!(again.id, copied.id);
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
    let ours = two.main.get(Tier::Local, copied.id).await.unwrap();
    let mut expected = theirs.element.element;
    expected.id = copied.id;
    expected.parent = None;
    expected.extra.retain(|key, _| key.0 != "hosting");
    assert_ne!(copied.id, billing);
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
    two.main.delete(copied.id).await.unwrap();
    assert!(two.main.get(Tier::Local, again.id).await.is_ok());
    assert_eq!(rows_of(&rig.store, FIRST).await, before);
}

// spec: ordin-desktop/components/RegisterService#RGS-NR-5
// spec: ordin-desktop/components/RegisterService#RGS-NR-2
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
        (hidden.id, element(app), "RGS_REGISTER_UNKNOWN"),
        (RegisterId::new(), element(app), "RGS_REGISTER_UNKNOWN"),
        (main, element(app), "RGS_REGISTER_UNKNOWN"),
        (first(), element(gone), "RGS_NOT_FOUND"),
        (first(), element(RegisterItemId::new()), "RGS_NOT_FOUND"),
        (first(), element(target), "RGS_NOT_FOUND"),
        (first(), CopyWhat::Pattern(target), "RGS_NOT_FOUND"),
        (first(), CopyWhat::Pattern(app), "RGS_NOT_FOUND"),
    ] {
        let refused = rig.registers.copy(two.workspace, from, what).await;
        assert_eq!(refused.unwrap_err().code(), code, "{what:?}");
    }
    let nowhere = WorkspaceId::new();
    let refused = rig.registers.copy(nowhere, first(), element(app)).await;
    assert_eq!(refused.unwrap_err().code(), "RGS_NO_REGISTER");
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
