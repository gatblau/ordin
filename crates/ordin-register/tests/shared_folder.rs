//! A register shared through a folder of a repository: migration 6 (DatabaseMigrations.md DM-RG-6).

mod support;

use ordin_journal::ModuleMigrations;
use ordin_register::{ListPlanning, RegisterService, RegisterStatus, ReportKey, SearchRequest};
use ordin_types::domain::register::Tier;
use ordin_types::{CodedError, RegisterId};
use serde_json::{json, Value};
use support::{four_more, migrate, rows_of, Rig, FIRST};

const SECOND: &str = "00000000-0000-7000-8000-000000000002";
/// The tables of the step.
const NEW: [&str; 5] = [
    "register_folders",
    "register_shared",
    "register_shared_states",
    "register_left_out",
    "register_sends",
];
const VERSION: &str =
    "SELECT CAST(max(version) AS TEXT) FROM schema_migrations WHERE module = 'register'";
/// The states, by the name of the item that has each.
const STATES: [(&str, Option<i64>); 6] = [
    ("new", None),
    ("clean", Some(3)),
    ("edited", Some(3)),
    ("deleted", Some(3)),
    ("conflicting", Some(3)),
    ("removed", None),
];

async fn lines(rig: &Rig, sql: &str) -> Vec<String> {
    let pool = rig.store.sqlite().unwrap();
    let rows = sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_owned()));
    rows.fetch_all(pool)
        .await
        .unwrap_or_else(|e| panic!("{sql}: {e}"))
}

async fn run(rig: &Rig, sql: &str) {
    let done =
        sqlx::query(sqlx::AssertSqlSafe(sql.to_owned())).execute(rig.store.sqlite().unwrap());
    done.await.unwrap_or_else(|e| panic!("{sql}: {e}"));
}

/// Five registers at step 5 with the same content: an element and a target in each of the six states,
/// each named after its state, an edit that was not published, relations, conflicts and publish cards.
/// The first is connected to a team server, the other four are not.
async fn filled() -> Rig {
    let rig = Rig::at_step(5).await;
    let mut elements = Vec::new();
    for (state, _) in STATES {
        elements.push(rig.el("application", state).await);
        rig.target(state, "2028-12-31").await;
    }
    let database = rig.el("it_component", "PostgreSQL").await;
    for element in &elements[..3] {
        rig.relate("uses", *element, database).await.unwrap();
    }
    let edit =
        json!({ "core_type": "application", "name": "edited", "description": "Not published yet" });
    rig.edit(elements[2], edit).await.unwrap();
    for (state, base) in STATES {
        let base = base.map_or("NULL".to_owned(), |b| b.to_string());
        for table in ["register_items", "register_planning"] {
            run(&rig, &format!(
                "UPDATE {table} SET state = '{state}', base_revision = {base} WHERE json_extract(body, '$.name') = '{state}'"
            ))
            .await;
        }
    }
    four_more(&rig.store).await;
    for sql in [
        "INSERT INTO register_conflicts SELECT register_id, id, json_set(body, '$.name', 'Theirs'), 4, 'shared' FROM register_items WHERE state = 'conflicting'",
        "INSERT INTO register_planning_conflicts SELECT register_id, id, json_set(body, '$.name', 'Theirs'), 4 FROM register_planning WHERE state = 'conflicting'",
        "INSERT INTO register_links SELECT register_id, id, 'fixture', 's', id, NULL, '2026-12-01T00:00:00.000Z' FROM register_items WHERE item_kind = 'element'",
        "INSERT INTO register_publish_requests SELECT 'waits-' || id, id, 'hash', 'run', 'pending', '' FROM register_registers",
        "INSERT INTO register_publish_requests SELECT 'sent-' || id, id, 'hash', 'run', 'sent', '' FROM register_registers",
    ] {
        run(&rig, sql).await;
    }
    run(&rig, &format!(
        "UPDATE register_registers SET backend_id = '{}', team_id = '{}', last_pull_revision = 7, last_pull_at = '2026-12-01T00:00:00.000Z', \
         last_planning_pull_revision = 5 WHERE id = '{FIRST}'",
        ordin_types::BackendId::new(),
        ordin_types::TeamId::new()
    ))
    .await;
    rig
}

/// Every row of every register, one list for each.
async fn kept(rig: &Rig) -> Vec<Vec<String>> {
    let mut all = Vec::new();
    for register in lines(rig, "SELECT id FROM register_registers ORDER BY id").await {
        all.push(rows_of(&rig.store, &register).await);
    }
    all
}

/// Name, state and base of the elements and targets of the first register.
async fn states(rig: &Rig, table: &str) -> Vec<String> {
    let names = STATES.map(|(state, _)| format!("'{state}'")).join(",");
    lines(rig, &format!(
        "SELECT json_extract(body, '$.name') || ' ' || state || ' ' || coalesce(base_revision, '-') FROM {table} \
         WHERE register_id = '{FIRST}' AND json_extract(body, '$.name') IN ({names}) ORDER BY 1"
    ))
    .await
}

/// All that the step may not change in the first register: everything but states, bases and conflicts.
async fn content(rig: &Rig) -> Vec<String> {
    let mut rows = Vec::new();
    for sql in [
        "SELECT json_array(row, id, item_kind, core_type, rel_kind, rel_from, rel_to, body, version, provenance, updated_at) FROM register_items",
        "SELECT json_array(id, record_kind, parent_id, subject_id, body, version, provenance, updated_at) FROM register_planning",
        "SELECT json_array(item_id, version, body, recorded_at, recorded_to) FROM register_versions",
        "SELECT json_array(record_id, version, body, recorded_at, recorded_to) FROM register_planning_versions",
        "SELECT json_array(item_id, connector, scope, external_id) FROM register_links",
    ] {
        rows.extend(lines(rig, &format!("{sql} WHERE register_id = '{FIRST}' ORDER BY 1")).await);
    }
    rows
}

/// What a person sees: the reports, a search and the targets, without the state each item is in. A
/// deletion that was not published is shown until it is, so the deleted element is left out here.
async fn answers(rig: &Rig) -> Vec<Value> {
    let mut seen = Vec::new();
    for (key, params) in [
        (ReportKey::Inventory, json!({})),
        (ReportKey::Completeness, json!({})),
        (ReportKey::Landscape, json!({})),
        (ReportKey::LifecycleHorizon, json!({ "months": 12 })),
        (ReportKey::Radar, json!({})),
        (ReportKey::MaturityGap, json!({})),
        (ReportKey::DependencyImpact, json!({})),
        (ReportKey::Duplication, json!({})),
        (ReportKey::TechnologyOverlap, json!({})),
        (ReportKey::Portfolio, json!({})),
        (
            ReportKey::Matrix,
            json!({ "rows": "application", "columns": "it_component" }),
        ),
    ] {
        let answer = rig.report(key, params).await;
        let answer = answer.unwrap_or_else(|e| panic!("{key:?}: {e:?}"));
        seen.push(serde_json::to_value(answer).unwrap());
    }
    let found = rig.service.search(SearchRequest::all(Tier::Local)).await;
    let mut found = found.unwrap().items;
    found.retain(|item| item.element.name != "deleted");
    assert_eq!(found.len(), 5);
    seen.push(serde_json::to_value(found).unwrap());
    let targets: ListPlanning =
        serde_json::from_value(json!({ "tier": "local", "kind": "target" })).unwrap();
    let targets = rig.service.list_planning(targets).await.unwrap();
    seen.push(serde_json::to_value(targets.items).unwrap());
    seen.iter_mut().for_each(without_states);
    seen
}

fn without_states(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            fields.remove("meta");
            fields.values_mut().for_each(without_states);
        }
        Value::Array(items) => items.iter_mut().for_each(without_states),
        _ => {}
    }
}

async fn is_sound(rig: &Rig) {
    let broken = sqlx::query("PRAGMA foreign_key_check").fetch_all(rig.store.sqlite().unwrap());
    assert!(broken.await.unwrap().is_empty());
    assert_eq!(lines(rig, "PRAGMA integrity_check").await, ["ok"]);
}

// Scenario: Happy path — a register that was never connected
// Scenario: Edge case — a register that was connected to a team server
// spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-6
#[tokio::test]
async fn migration_6_keeps_every_item_and_disconnects_the_connected_register() {
    let rig = filled().await;
    let (rows, whole, seen) = (kept(&rig).await, content(&rig).await, answers(&rig).await);
    assert_eq!(rows.len(), 5);
    let before = states(&rig, "register_items").await;
    assert_eq!(before.len(), 6);
    assert_eq!(states(&rig, "register_planning").await, before);

    migrate(&rig.store, RegisterService::migrations())
        .await
        .unwrap();
    assert_eq!(lines(&rig, VERSION).await, ["6"]);
    is_sound(&rig).await;

    // The four that were not connected are as they were, their conflicts and cards too.
    assert_eq!(kept(&rig).await[1..], rows[1..]);
    for table in NEW {
        assert_eq!(
            rig.count(&format!("SELECT count(*) FROM {table}")).await,
            0,
            "{table}"
        );
    }

    // The connected one has all its content, and nothing in it has a base.
    assert_eq!(content(&rig).await, whole);
    let after = [
        "clean new -",
        "conflicting new -",
        "deleted removed -",
        "edited new -",
        "new new -",
        "removed removed -",
    ];
    for table in ["register_items", "register_planning"] {
        assert_eq!(states(&rig, table).await, after, "{table}");
    }
    for table in ["register_conflicts", "register_planning_conflicts"] {
        let left = format!("SELECT count(*) FROM {table} WHERE register_id = '{FIRST}'");
        assert_eq!(rig.count(&left).await, 0, "{table}");
    }
    let cards = format!("SELECT state FROM register_publish_requests WHERE register_id = '{FIRST}' ORDER BY approval_id");
    assert_eq!(lines(&rig, &cards).await, ["sent", "withdrawn"]);

    // It opens, says it is not connected, and answers as before.
    let stop = tokio_util::sync::CancellationToken::new();
    rig.registers.start(stop.clone()).await.unwrap();
    stop.cancel();
    let status = rig.service.status().await.unwrap();
    assert_eq!((status.team, status.shared), (None, None));
    assert_eq!((status.shared_revision, status.last_pull), (None, None));
    assert_eq!(status.conflicts, 0);
    assert_eq!(answers(&rig).await, seen);
}

// Scenario: Edge case — an empty database
// spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-6
#[tokio::test]
async fn an_empty_database_reaches_step_6() {
    let rig = Rig::new().await;
    assert_eq!(lines(&rig, VERSION).await, ["6"]);
    is_sound(&rig).await;
    rig.el("application", "CRM").await;
    assert_eq!(rig.service.status().await.unwrap().changes, 1);
}

// Scenario: Error path — the step fails at its last statement
// spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-6
#[tokio::test]
async fn migration_6_that_fails_leaves_the_file_as_it_was() {
    let rig = filled().await;
    let schema = "SELECT coalesce(sql, name) FROM sqlite_master ORDER BY name";
    let before = (kept(&rig).await, lines(&rig, schema).await);
    let seen = answers(&rig).await;

    let all = RegisterService::migrations();
    let mut steps = all.sqlite.to_vec();
    let last = "UPDATE register_registers SET backend_id = NULL";
    let (_, tail) = steps[5].2.split_once(last).expect("the last statement");
    assert_eq!(tail.matches(';').count(), 1);
    let broken = steps[5]
        .2
        .replace(last, "UPDATE no_such_table SET backend_id = NULL");
    steps[5].2 = Box::leak(broken.into_boxed_str());
    let failing = ModuleMigrations {
        sqlite: Box::leak(steps.into_boxed_slice()),
        ..all
    };
    let error = migrate(&rig.store, failing).await.unwrap_err();
    assert_eq!(error.code(), "JRNL_MIGRATION_FAILED");
    assert_eq!((kept(&rig).await, lines(&rig, schema).await), before);
    assert_eq!(lines(&rig, VERSION).await, ["5"]);
    assert_eq!(answers(&rig).await, seen);

    // The step as it is runs on that file.
    migrate(&rig.store, all).await.unwrap();
    assert_eq!(lines(&rig, VERSION).await, ["6"]);
}

/// A register has one place, a place has one register, and both go with the register.
// spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-6
// spec: ordin-desktop/components/RegisterService#RGS-NR-4
#[tokio::test]
async fn what_the_new_tables_hold_goes_with_its_register() {
    let rig = Rig::new().await;
    four_more(&rig.store).await;
    let folder = |register: &str, repository: &str| {
        let sql = format!(
            "INSERT INTO register_folders (register_id, host, repository, branch, folder, access, connected_at) \
             VALUES ('{register}', 'github.com', '{repository}', 'main', 'architecture-register', 'read_write', '')"
        );
        let pool = rig.store.sqlite().unwrap();
        async move { sqlx::query(sqlx::AssertSqlSafe(sql)).execute(pool).await }
    };
    folder(FIRST, "acme/architecture").await.unwrap();
    assert!(
        folder(SECOND, "Acme/Architecture").await.is_err(),
        "the same place"
    );
    folder(SECOND, "acme/other").await.unwrap();
    for sql in [
        "INSERT INTO register_shared SELECT id, 'i', 'element', 'elements/21/i.json', 'f', '{}', 1 FROM register_registers",
        "INSERT INTO register_shared_states SELECT id, 1, 'c', '' FROM register_registers",
        "INSERT INTO register_left_out SELECT id, 'elements/21/j.json', 'f', NULL, 'RGS_FILE_NAME' FROM register_registers",
        "INSERT INTO register_sends SELECT id, 'k', 'c', NULL, '[]', '' FROM register_registers",
    ] {
        run(&rig, sql).await;
    }

    let second = RegisterId::parse(SECOND).unwrap();
    let contents = rig.registers.contents(second).await.unwrap();
    rig.registers
        .delete_register(second, contents)
        .await
        .unwrap();
    for table in NEW {
        let of = |id| format!("SELECT count(*) FROM {table} WHERE register_id = '{id}'");
        assert_eq!(rig.count(&of(SECOND)).await, 0, "{table}");
        assert_eq!(rig.count(&of(FIRST)).await, 1, "{table}");
    }
}

// Scenario: Edge case — a status from before
// spec: ordin-desktop/components/SharedTypes#ST-RG-3
#[test]
fn a_status_from_before_reads_as_not_shared() {
    let before = json!({ "changes": 2, "conflicts": 0, "team": null, "shared_revision": null, "last_pull": null });
    let read: RegisterStatus = serde_json::from_value(before.clone()).unwrap();
    assert_eq!(read.shared, None);
    assert_eq!(serde_json::to_value(read).unwrap(), before);
}
