//! Making, naming, choosing and deleting registers (RegisterService.md RGS-NR-1, RGS-NR-4 and RGS-OR-2;
//! OrdinDesktop.md DSK-RG-8).

mod support;

use std::time::Instant;

use ordin_register::{Need, RegisterAccess, RegisterContents, RegisterSummary, WorkspaceRegisters};
use ordin_types::domain::register::{RegisterAt, Tier};
use ordin_types::{AgentInstanceId, RegisterId, WorkspaceId};
use serde_json::{json, Value};
use support::{four_more, rows_of, Rig, FIRST, TABLES};

const SECOND: &str = "00000000-0000-7000-8000-000000000002";

fn id(raw: &str) -> RegisterId {
    RegisterId::parse(raw).unwrap()
}

async fn run(rig: &Rig, statements: &[&'static str]) {
    for sql in statements {
        let done = sqlx::query(*sql).execute(rig.store.sqlite().unwrap());
        done.await.unwrap_or_else(|e| panic!("{sql}: {e}"));
    }
}

async fn create(rig: &Rig, name: &str, main_of: Option<WorkspaceId>) -> RegisterSummary {
    let made = rig.registers.create(name.to_owned(), main_of).await;
    made.unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The id of a workspace's register.
fn used(of: &WorkspaceRegisters) -> Option<RegisterId> {
    of.main.as_ref().map(|r| r.id)
}

/// The Journal events of this module that `kind` names, oldest first.
async fn events(rig: &Rig, kind: &str) -> Vec<Value> {
    let rows: Vec<String> =
        sqlx::query_scalar("SELECT data FROM journal_events WHERE kind = ? ORDER BY seq")
            .bind(kind)
            .fetch_all(rig.store.sqlite().unwrap())
            .await
            .unwrap();
    let parsed = rows.iter().map(|row| serde_json::from_str(row).unwrap());
    parsed.collect()
}

// spec: ordin-desktop/components/RegisterService#RGS-NR-1
#[tokio::test]
async fn a_register_is_made_named_and_listed() {
    let rig = Rig::new().await;
    let workspace = WorkspaceId::new();
    let made = create(&rig, "  Zürich  ", Some(workspace)).await;
    let expected = RegisterSummary {
        id: made.id,
        name: "Zürich".into(),
        elements: 0,
        team: None,
        main_of: vec![workspace],
        shared: None,
    };
    assert_eq!(made, expected);

    // The new register can be used at once, and holds its own items only.
    let at = RegisterAt::Main {
        workspace_id: workspace,
    };
    let register = rig.registers.at(at, Need::Change).await.unwrap();
    assert_eq!(register.id(), made.id);
    rig.el("application", "In the first").await;
    assert_eq!(register.status().await.unwrap().changes, 0);

    // One name in two forms is one name: "ü" as one character or as two, and either case.
    for (name, code) in [
        ("zu\u{308}RICH", "RGS_REGISTER_NAME"),
        ("MY architecture ", "RGS_REGISTER_NAME"),
        (" \t", "RGS_CORE_FIELD_VALUE"),
        (&"é".repeat(81), "RGS_CORE_FIELD_VALUE"),
    ] {
        let refused = rig.registers.create(name.to_owned(), Some(workspace)).await;
        let refused = refused.unwrap_err();
        assert_eq!(refused.code(), code, "{name}");
        let at = (code == "RGS_CORE_FIELD_VALUE").then_some("/name");
        assert_eq!(refused.at(), at, "{name}");
        let refused = rig.registers.rename(id(FIRST), name.to_owned()).await;
        if name.starts_with("MY") {
            // A register may take its own name in another form.
            assert_eq!(refused.unwrap().name, "MY architecture");
        } else {
            assert_eq!(refused.unwrap_err().code(), code, "{name}");
        }
    }
    let longest = "é".repeat(80);
    assert_eq!(create(&rig, &longest, None).await.name, longest);

    let renamed = rig.registers.rename(made.id, "Alps".into()).await.unwrap();
    assert_eq!((renamed.id, renamed.name.as_str()), (made.id, "Alps"));
    let unknown = rig.registers.rename(RegisterId::new(), "Any".into()).await;
    assert_eq!(unknown.unwrap_err().code(), "RGS_REGISTER_UNKNOWN");

    let list = rig.registers.list().await.unwrap();
    let seen: Vec<_> = list.iter().map(|r| (r.name.as_str(), r.elements)).collect();
    assert_eq!(
        seen,
        [("Alps", 0), ("MY architecture", 1), (longest.as_str(), 0)]
    );
    assert_eq!(list[0].main_of, [workspace]);

    let made_events = events(&rig, "register_created").await;
    assert_eq!(made_events[0], json!({ "register_id": made.id }));
    assert_eq!(made_events.len(), 2);
    let last = events(&rig, "register_renamed").await.pop().unwrap();
    assert_eq!(last, json!({ "register_id": made.id }));
}

// spec: ordin-desktop/components/RegisterService#RGS-NR-1
#[tokio::test]
async fn a_computer_holds_fifty_registers() {
    let rig = Rig::new().await;
    for n in 2..=50 {
        create(&rig, &format!("Register {n}"), None).await;
    }
    let workspace = WorkspaceId::new();
    let refused = rig.registers.create("One more".into(), Some(workspace));
    assert_eq!(refused.await.unwrap_err().code(), "RGS_REGISTER_LIMIT");
    assert_eq!(rig.registers.list().await.unwrap().len(), 50);
    let none = rig.registers.workspace(workspace).await.unwrap();
    assert_eq!(used(&none), None);
}

// spec: ordin-desktop/components/RegisterService#RGS-OR-2
#[tokio::test]
async fn a_workspace_uses_one_register() {
    let rig = Rig::new().await;
    let first = id(FIRST);
    let second = create(&rig, "R1", None).await.id;
    let (workspace, other) = (WorkspaceId::new(), WorkspaceId::new());
    let set = |workspace_id, main: RegisterId| rig.registers.set_workspace(workspace_id, main);
    let now = |workspace_id| rig.registers.workspace(workspace_id);
    set(other, second).await.unwrap();
    let stored = set(workspace, first).await.unwrap();
    assert_eq!(used(&stored), Some(first));
    assert_eq!(
        events(&rig, "register_workspace_set").await.pop().unwrap(),
        json!({ "register_id": FIRST, "workspace_id": workspace })
    );

    // An unknown one is not stored.
    let refused = set(workspace, RegisterId::new()).await.unwrap_err();
    assert_eq!(refused.code(), "RGS_REGISTER_UNKNOWN");
    assert_eq!(now(workspace).await.unwrap(), stored);

    // The agents' levels stay when the register changes.
    let agent = AgentInstanceId::new();
    let level = RegisterAccess::ReadAndEdit;
    let access = || rig.registers.access(workspace, agent);
    let given = rig.registers.set_access(workspace, agent, Some(level));
    given.await.unwrap();
    set(workspace, second).await.unwrap();
    assert_eq!(access().await.unwrap(), level);
    let new = create(&rig, "New", Some(workspace)).await.id;
    assert_eq!(used(&now(workspace).await.unwrap()), Some(new));

    // A workspace that is gone takes its choice and its levels with it, and nothing else.
    let before = rows_of(&rig.store, FIRST).await;
    rig.registers.workspace_removed(workspace).await.unwrap();
    assert_eq!(used(&now(workspace).await.unwrap()), None);
    assert_eq!(access().await.unwrap(), RegisterAccess::None);
    assert_eq!(used(&now(other).await.unwrap()), Some(second));
    assert_eq!(rows_of(&rig.store, FIRST).await, before);
    assert_eq!(rig.registers.list().await.unwrap().len(), 3);
}

// Scenario: Edge case — a choice stored before
// spec: ordin-desktop/components/RegisterService#RGS-OR-3
#[tokio::test]
async fn the_choices_stored_before_are_gone_after_a_start_and_no_register_is() {
    let rig = Rig::new().await;
    rig.el("application", "Billing").await;
    let second = create(&rig, "Group standards", None).await.id;
    let workspace = rig.workspace().await;
    let shown = "INSERT INTO register_workspaces SELECT workspace_id, (SELECT id FROM register_registers WHERE name = 'Group standards'), 'shown', 1 FROM register_workspaces";
    run(&rig, &[shown]).await;
    let of = |register: String| async { rows_of(&rig.store, &{ register }).await };
    let before = (of(FIRST.into()).await, of(second.to_string()).await);
    let list = rig.registers.list().await.unwrap();
    for _ in 0..2 {
        let stop = tokio_util::sync::CancellationToken::new();
        rig.registers.start(stop.clone()).await.unwrap();
        stop.cancel();
        let left = "SELECT count(*) FROM register_workspaces WHERE role = 'shown'";
        assert_eq!(rig.count(left).await, 0);
        let now = rig.registers.workspace(workspace).await.unwrap();
        assert_eq!(used(&now), Some(id(FIRST)));
        assert_eq!(rig.registers.list().await.unwrap(), list);
        assert_eq!(
            (of(FIRST.into()).await, of(second.to_string()).await),
            before
        );
    }
}

// spec: ordin-desktop/components/RegisterService#RGS-NR-4
#[tokio::test]
async fn a_deleted_register_leaves_no_row_and_no_other_changes() {
    let rig = Rig::new().await;
    let a = rig.el("application", "Alpha").await;
    let b = rig.el("application", "Beta").await;
    rig.relate("depends_on", a, b).await.unwrap();
    let target = rig.target("Stage", "2028-12-31").await;
    rig.planned(json!({ "kind": "target_line", "target": target, "outcome": "retire", "item": a }))
        .await;
    let field =
        json!({ "core_type": "application", "key": "cost", "label": "Cost", "kind": "string" });
    let field = serde_json::from_value(field).unwrap();
    rig.service.declare_field(field).await.unwrap();
    four_more(&rig.store).await;
    // A row in the tables that only a connector, a team or a conflict fills, in every register.
    run(
        &rig,
        &[
            "INSERT INTO register_links (register_id, item_id, connector, scope, external_id, external_revision, exchanged_at) SELECT register_id, id, 'fixture', 's', id, NULL, '2026-12-01T00:00:00.000Z' FROM register_items WHERE item_kind = 'element'",
            "INSERT INTO register_conflicts SELECT register_id, id, '{}', 1, 'shared' FROM register_items WHERE item_kind = 'element'",
            "INSERT INTO register_planning_conflicts SELECT register_id, id, '{}', 1 FROM register_planning",
            "INSERT INTO register_proposed_deletions SELECT register_id || id, register_id, id, 'fixture', 'r', 'proposed', '' FROM register_items WHERE item_kind = 'element'",
            "INSERT INTO register_publish_requests SELECT id, id, 'hash', 'run', 'pending', '' FROM register_registers",
        ],
    )
    .await;
    let (uses, other_one) = (WorkspaceId::new(), WorkspaceId::new());
    let (first, second) = (id(FIRST), id(SECOND));
    for (workspace, main) in [(uses, second), (other_one, first)] {
        let set = rig.registers.set_workspace(workspace, main);
        set.await.unwrap();
    }
    let agent = AgentInstanceId::new();
    let level = RegisterAccess::Read;
    let set = rig.registers.set_access(uses, agent, Some(level));
    set.await.unwrap();

    let contents = rig.registers.contents(second).await.unwrap();
    let expected = RegisterContents {
        elements: 2,
        relations: 1,
        planning: 2,
        fields: 1,
        unpublished: 6,
        main_of: vec![uses],
    };
    assert_eq!(contents, expected);

    // It grew, or another workspace took it, since it was looked at.
    let at = RegisterAt::Main { workspace_id: uses };
    let register = rig.registers.at(at, Need::Change).await.unwrap();
    let new = json!({ "core_type": "application", "name": "New", "status": "active" });
    let new = serde_json::from_value(new).unwrap();
    let local = ordin_types::domain::register::Provenance::Local;
    register.upsert_element(new, None, local).await.unwrap();
    let before = rows_of(&rig.store, SECOND).await;
    let grown = rig.registers.contents(second).await.unwrap();
    let mut taken = grown.clone();
    taken.main_of.clear();
    for stale in [contents, taken] {
        let refused = rig.registers.delete_register(second, stale).await;
        assert_eq!(refused.unwrap_err().code(), "RGS_VERSION_STALE");
        assert_eq!(rows_of(&rig.store, SECOND).await, before);
    }

    // The change above withdrew the card; the deletion finds one that waits.
    let waits = "UPDATE register_publish_requests SET state = 'pending'";
    run(&rig, &[waits]).await;
    let mut others = Vec::new();
    for other in rig.registers.list().await.unwrap() {
        if other.id != second {
            let other = other.id.to_string();
            others.push((other.clone(), rows_of(&rig.store, &other).await));
        }
    }
    assert_eq!(others.len(), 4);
    let delete = |expect| rig.registers.delete_register(second, expect);
    delete(grown.clone()).await.unwrap();
    for table in TABLES.into_iter().chain(["register_workspaces"]) {
        let sql = format!("SELECT count(*) FROM {table} WHERE register_id = '{SECOND}'");
        // The record of a publish outlives its register.
        let left = i64::from(table == "register_publish_requests");
        assert_eq!(rig.count(&sql).await, left, "{table}");
    }
    let card = format!("SELECT count(*) FROM register_publish_requests WHERE register_id = '{SECOND}' AND state = 'withdrawn'");
    assert_eq!(rig.count(&card).await, 1);
    for (other, rows) in &others {
        assert_eq!(&rows_of(&rig.store, other).await, rows);
    }
    // The search finds what the other registers hold.
    let request = serde_json::from_value(json!({ "tier": "local", "text": "alpha" })).unwrap();
    assert_eq!(rig.service.search(request).await.unwrap().items.len(), 1);
    assert_eq!(
        events(&rig, "register_deleted").await,
        [
            json!({ "register_id": SECOND, "elements": 3, "relations": 1, "planning": 2, "fields": 1 })
        ]
    );

    // The workspace has no register now, the other keeps its own, and its agents keep their levels.
    let now = rig.registers.workspace(uses).await.unwrap();
    assert_eq!(used(&now), None);
    let now = rig.registers.workspace(other_one).await.unwrap();
    assert_eq!(used(&now), Some(first));
    let at = RegisterAt::Main { workspace_id: uses };
    let none = rig.registers.at(at, Need::Read).await.err().unwrap();
    assert_eq!(none.code(), "RGS_NO_REGISTER");
    assert_eq!(rig.registers.access(uses, agent).await.unwrap(), level);

    // It is gone for whoever asks again or still holds it.
    assert_eq!(
        delete(grown).await.unwrap_err().code(),
        "RGS_REGISTER_UNKNOWN"
    );
    let contents = rig.registers.contents(second).await;
    assert_eq!(contents.unwrap_err().code(), "RGS_REGISTER_UNKNOWN");
    let late = json!({ "core_type": "application", "name": "Late", "status": "active" });
    let late = serde_json::from_value(late).unwrap();
    let local = ordin_types::domain::register::Provenance::Local;
    assert!(register.upsert_element(late, None, local).await.is_err());
    assert!(register.get(Tier::Local, a).await.is_err());
    let sql = format!("SELECT count(*) FROM register_items WHERE register_id = '{SECOND}'");
    assert_eq!(rig.count(&sql).await, 0);
}

/// Run alone: one of five registers of 5,000 elements and 20,000 relations is deleted in under 5 seconds.
// spec: ordin-desktop/components/RegisterService#RGS-NR-4
#[tokio::test]
async fn deleting_the_large_register() {
    let rig = Rig::new().await;
    run(
        &rig,
        &[
            "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 4999) \
             INSERT INTO register_items (register_id, id, item_kind, core_type, body, state, version, provenance, updated_at) \
             SELECT '00000000-0000-7000-8000-000000000001', 'e' || i, 'element', 'application', json_object('name', 'E' || i, 'description', hex(randomblob(200))), 'new', 1, 'local', '2026-12-01T00:00:00Z' FROM n",
            "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 19999) \
             INSERT INTO register_items (register_id, id, item_kind, rel_kind, rel_from, rel_to, body, state, version, provenance, updated_at) \
             SELECT '00000000-0000-7000-8000-000000000001', 'r' || i, 'relation', 'uses', 'e' || (i % 5000), 'e' || ((i * 7 + 1) % 5000), '{}', 'new', 1, 'local', '2026-12-01T00:00:00Z' FROM n",
            "INSERT INTO register_versions SELECT register_id, id, 1, body, updated_at, NULL FROM register_items",
        ],
    )
    .await;
    four_more(&rig.store).await;
    let expect = rig.registers.contents(id(SECOND)).await.unwrap();
    assert_eq!((expect.elements, expect.relations), (5_000, 20_000));
    let started = Instant::now();
    let deleted = rig.registers.delete_register(id(SECOND), expect).await;
    let took = started.elapsed();
    println!("delete_register: {took:?}");
    deleted.unwrap();
    let left = rig.count("SELECT count(*) FROM register_items").await;
    assert_eq!(left, 100_000);
    assert!(took.as_secs() < 5, "{took:?}");
}
