//! Several registers side by side: migration 4, the gate, and that no request reaches another register's
//! rows (RegisterService.md RGS-NR-2 and RGS-NR-9; DatabaseMigrations.md DM-RG-4).

mod support;

use std::path::Path;
use std::time::Instant;

use ordin_journal::{
    ApplyMode, Datastore, DatastoreConfig, JournalError, MigrationRegistry, ModuleMigrations,
    MIGRATIONS,
};
use ordin_register::{
    Choice, DeleteWhat, Direction, ElementInput, FieldChoice, ImportBatch, ListPlanning, Need,
    NeighboursRequest, PlanningActor, PlanningInput, Register, RegisterError, RegisterService,
    RelationInput, ReportKey, ReportRequest, SearchRequest,
};
use ordin_types::domain::register::{
    ConnectorName, CoreType, ExternalLink, ExtraFieldDecl, FieldKey, Provenance, RegisterAt, Tier,
};
use ordin_types::{CodedError, RegisterId, RegisterItemId, WorkspaceId};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use sqlx::SqlitePool;
use support::{four_more, rows_of, seed, Rig, TempDir, FIRST, TABLES};

const SECOND: &str = "00000000-0000-7000-8000-000000000002";

fn from<T: DeserializeOwned>(value: Value) -> T {
    let shown = value.to_string();
    serde_json::from_value(value).unwrap_or_else(|e| panic!("{shown}: {e}"))
}

fn id(raw: &str) -> RegisterId {
    RegisterId::parse(raw).unwrap()
}

// ---- migration 4 ----

async fn open(dir: &Path) -> Datastore {
    Datastore::open(DatastoreConfig::Sqlite {
        path: dir.join("journal.db"),
        backup_dir: dir.join("backups"),
    })
    .await
    .unwrap()
}

async fn apply(store: &Datastore, steps: usize) {
    let all = RegisterService::migrations();
    let register = ModuleMigrations {
        sqlite: &all.sqlite[..steps],
        ..all
    };
    migrate(store, register).await.unwrap();
}

async fn migrate(store: &Datastore, register: ModuleMigrations) -> Result<(), JournalError> {
    let mut registry = MigrationRegistry::new();
    registry.register(MIGRATIONS)?;
    registry.register(register)?;
    registry
        .apply(store, ApplyMode::ApplyPending)
        .await
        .map(drop)
}

async fn run(pool: &SqlitePool, statements: &[&'static str]) {
    for sql in statements {
        sqlx::query(*sql).execute(pool).await.unwrap();
    }
}

async fn lines(pool: &SqlitePool, sql: &'static str) -> Vec<String> {
    sqlx::query_scalar(sql).fetch_all(pool).await.unwrap()
}

/// A row in each of the eleven tables of step 3.
const ROWS: [&str; 12] = [
    "INSERT INTO register_items (id, item_kind, core_type, body, state, base_revision, version, provenance, updated_at, criticality, \
     radar_ring, radar_quadrant, maturity_current, maturity_target, maturity_assessed_on, start_date, end_date, business_fit, technical_fit) VALUES \
     ('a', 'element', 'application', '{\"name\":\"Alpha\",\"tags\":[\"red\"]}', 'edited', 3, 2, 'shared', '2026-12-01T00:00:00Z', 'high', \
      'adopt', 'tools', 1, 2, '2026-01-01', '2026-01-02', '2026-01-03', 'poor', 'excellent'), \
     ('b', 'element', 'process', '{\"name\":\"Beta\"}', 'conflicting', 1, 2, 'local', '2026-12-02T00:00:00Z', NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL), \
     ('f', 'field_decl', NULL, '{\"key\":\"k\"}', 'new', NULL, 1, 'local', '2026-12-03T00:00:00Z', NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL)",
    "INSERT INTO register_items (id, item_kind, rel_kind, rel_from, rel_to, body, state, version, provenance, updated_at) \
     VALUES ('r', 'relation', 'supports', 'a', 'b', '{}', 'new', 1, 'local', '2026-12-01T00:00:00Z')",
    "INSERT INTO register_versions VALUES ('a', 1, '{\"name\":\"Old\"}', '2026-11-01T00:00:00Z', '2026-12-01T00:00:00Z'), \
     ('a', 2, '{\"name\":\"Alpha\"}', '2026-12-01T00:00:00Z', NULL)",
    "INSERT INTO register_links VALUES ('a', 'fixture', 's', 'x', 'r1', '2026-12-01T00:00:00Z')",
    "INSERT INTO register_conflicts VALUES ('b', '{\"name\":\"B\"}', 4, 'pull')",
    "INSERT INTO register_access VALUES ('w', 'agent', 'read')",
    "INSERT INTO register_publish_requests VALUES ('card', 'hash', 'run', 'pending', '2026-12-01T00:00:00Z')",
    "INSERT INTO register_proposed_deletions VALUES ('p', 'a', 'fixture', 'gone', 'proposed', '2026-12-01T00:00:00Z')",
    "INSERT INTO register_settings (id, backend_id, team_id, last_pull_revision, last_pull_at, last_planning_pull_revision) \
     VALUES (1, 'server', 'team', 7, '2026-12-01T00:00:00Z', 5)",
    "INSERT INTO register_planning VALUES ('t', 'target', NULL, NULL, '{\"name\":\"T\"}', 'conflicting', 2, 3, 'shared', '2026-12-01T00:00:00Z'), \
     ('l', 'target_line', 't', 'a', '{}', 'new', NULL, 1, 'local', '2026-12-01T00:00:00Z')",
    "INSERT INTO register_planning_versions VALUES ('t', 3, '{\"name\":\"T\"}', '2026-12-01T00:00:00Z', NULL)",
    "INSERT INTO register_planning_conflicts VALUES ('t', '{\"name\":\"T2\"}', 4)",
];

/// The rows of every table, read the same way before and after the step.
async fn kept(pool: &SqlitePool) -> Vec<String> {
    let mut rows = Vec::new();
    for sql in [
        "SELECT json_array(id, item_kind, core_type, rel_kind, rel_from, rel_to, body, state, base_revision, version, provenance, updated_at, \
         criticality, radar_ring, radar_quadrant, maturity_current, maturity_target, maturity_assessed_on, start_date, end_date, business_fit, technical_fit) \
         FROM register_items ORDER BY id",
        "SELECT json_array(item_id, version, body, recorded_at, recorded_to) FROM register_versions ORDER BY item_id, version",
        "SELECT json_array(item_id, connector, scope, external_id, external_revision, exchanged_at) FROM register_links",
        "SELECT json_array(item_id, theirs, theirs_revision, source) FROM register_conflicts",
        "SELECT json_array(workspace_id, agent_instance_id, level) FROM register_access",
        "SELECT json_array(approval_id, change_set_hash, run_id, state, created_at) FROM register_publish_requests",
        "SELECT json_array(id, item_id, connector, reason, state, created_at) FROM register_proposed_deletions",
        "SELECT json_array(id, record_kind, parent_id, subject_id, body, state, base_revision, version, provenance, updated_at) FROM register_planning ORDER BY id",
        "SELECT json_array(record_id, version, body, recorded_at, recorded_to) FROM register_planning_versions",
        "SELECT json_array(record_id, theirs, theirs_revision) FROM register_planning_conflicts",
    ] {
        rows.extend(lines(pool, sql).await);
    }
    rows
}

/// The names of the elements a search for `word` finds, through the search index.
async fn found(pool: &SqlitePool, key: &str, word: &str) -> Vec<String> {
    let sql = format!(
        "SELECT json_extract(body, '$.name') FROM register_items WHERE {key} IN (SELECT rowid FROM register_fts WHERE register_fts MATCH ?)"
    );
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(word)
        .fetch_all(pool)
        .await
        .unwrap()
}

// Scenario: Happy path — every row is kept
// spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-4
#[tokio::test]
async fn migration_4_keeps_every_row() {
    let dir = TempDir::new();
    let store = open(&dir.0).await;
    let pool = store.sqlite().unwrap().clone();
    apply(&store, 3).await;
    run(&pool, &ROWS).await;
    let before = kept(&pool).await;
    assert_eq!(before.len(), 15);
    assert_eq!(found(&pool, "rowid", "alpha").await, ["Alpha"]);
    apply(&store, 4).await;

    assert_eq!(kept(&pool).await, before);
    for word in ["alpha", "red"] {
        assert_eq!(found(&pool, "row", word).await, ["Alpha"]);
    }
    assert_eq!(found(&pool, "row", "beta").await, ["Beta"]);
    let register = lines(
        &pool,
        "SELECT json_array(id, name, name_key, backend_id, team_id, last_pull_revision, last_pull_at, last_planning_pull_revision, adopt) FROM register_registers",
    )
    .await;
    let expected = json!([
        FIRST,
        "My architecture",
        "my architecture",
        "server",
        "team",
        7,
        "2026-12-01T00:00:00Z",
        5,
        1
    ]);
    assert_eq!(register, [expected.to_string()]);
    for table in TABLES {
        let sql = format!("SELECT count(*) FROM {table} WHERE register_id != '{FIRST}'");
        let strays: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(strays, 0, "{table}");
    }
    let broken = sqlx::query("PRAGMA foreign_key_check").fetch_all(&pool);
    assert!(broken.await.unwrap().is_empty());
    assert_eq!(lines(&pool, "PRAGMA integrity_check").await, ["ok"]);
    let left = lines(
        &pool,
        "SELECT name FROM sqlite_master WHERE name LIKE 'old_register%' OR name = 'register_settings' OR sql LIKE '%old_register%'",
    )
    .await;
    assert!(left.is_empty(), "{left:?}");

    // The index follows the rows as before.
    run(
        &pool,
        &["UPDATE register_items SET body = '{\"name\":\"Gamma\"}' WHERE id = 'a'"],
    )
    .await;
    assert!(found(&pool, "row", "alpha").await.is_empty());
    assert_eq!(found(&pool, "row", "gamma").await, ["Gamma"]);
}

// Scenario: Edge case — an empty register
// spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-4
#[tokio::test]
async fn migration_4_makes_a_register_only_when_there_is_something_to_keep() {
    let count = "SELECT CAST(count(*) AS TEXT) FROM register_registers";
    for (rows, registers) in [
        (vec![], "0"),
        // Settings of a register that never had a team or an item hold nothing.
        (vec!["INSERT INTO register_settings (id) VALUES (1)"], "0"),
        (vec![ROWS[5]], "1"),
        (vec![ROWS[8]], "1"),
        (vec![ROWS[9]], "1"),
    ] {
        let dir = TempDir::new();
        let store = open(&dir.0).await;
        let pool = store.sqlite().unwrap().clone();
        apply(&store, 3).await;
        run(&pool, &rows).await;
        apply(&store, 4).await;
        assert_eq!(lines(&pool, count).await, [registers], "{rows:?}");
    }
}

// Scenario: Error path — the step fails half way
// spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-4
#[tokio::test]
async fn migration_4_that_fails_leaves_the_file_as_it_was() {
    let dir = TempDir::new();
    let store = open(&dir.0).await;
    let pool = store.sqlite().unwrap().clone();
    apply(&store, 3).await;
    run(&pool, &ROWS).await;
    let schema = "SELECT coalesce(sql, name) FROM sqlite_master ORDER BY name";
    let before = (kept(&pool).await, lines(&pool, schema).await);

    let all = RegisterService::migrations();
    let mut steps = all.sqlite.to_vec();
    let broken = format!("{}\nINSERT INTO no_such_table VALUES (1);\n", steps[3].2);
    steps[3].2 = Box::leak(broken.into_boxed_str());
    let failing = ModuleMigrations {
        sqlite: Box::leak(steps.into_boxed_slice()),
        ..all
    };
    let error = migrate(&store, failing).await.unwrap_err();
    assert_eq!(error.code(), "JRNL_MIGRATION_FAILED");
    assert_eq!((kept(&pool).await, lines(&pool, schema).await), before);
    assert_eq!(found(&pool, "rowid", "alpha").await, ["Alpha"]);

    // The step as it is runs on that file.
    apply(&store, 4).await;
    assert_eq!(kept(&pool).await, before.0);
}

/// Run alone: 5,000 elements and 20,000 relations are moved in under 10 seconds.
// spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-4
#[tokio::test]
async fn migration_4_of_the_large_register() {
    let dir = TempDir::new();
    let store = open(&dir.0).await;
    let pool = store.sqlite().unwrap().clone();
    apply(&store, 3).await;
    run(
        &pool,
        &[
            "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 4999) \
             INSERT INTO register_items (id, item_kind, core_type, body, state, version, provenance, updated_at) \
             SELECT 'e' || i, 'element', 'application', json_object('name', 'E' || i, 'description', hex(randomblob(200))), 'new', 1, 'local', '2026-12-01T00:00:00Z' FROM n",
            "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 19999) \
             INSERT INTO register_items (id, item_kind, rel_kind, rel_from, rel_to, body, state, version, provenance, updated_at) \
             SELECT 'r' || i, 'relation', 'uses', 'e' || (i % 5000), 'e' || ((i * 7 + 1) % 5000), '{}', 'new', 1, 'local', '2026-12-01T00:00:00Z' FROM n",
            "INSERT INTO register_versions SELECT id, 1, body, updated_at, NULL FROM register_items",
        ],
    )
    .await;
    let started = Instant::now();
    apply(&store, 4).await;
    let took = started.elapsed();
    println!("migration 4: {took:?}");
    let count = "SELECT CAST(count(*) AS TEXT) FROM register_items";
    assert_eq!(lines(&pool, count).await, ["25000"]);
    assert_eq!(found(&pool, "row", "E4999").await, ["E4999"]);
    assert!(took.as_secs() < 10, "{took:?}");
}

// ---- the gate ----

/// The rig's register and a second one, each the main one of a workspace; a third workspace has none.
struct Two {
    rig: Rig,
    first: WorkspaceId,
    second: WorkspaceId,
    none: WorkspaceId,
}

async fn choose(rig: &Rig, workspace: WorkspaceId, register: &str, role: &str) {
    sqlx::query("INSERT INTO register_workspaces (workspace_id, register_id, role) VALUES (?,?,?)")
        .bind(workspace.to_string())
        .bind(register)
        .bind(role)
        .execute(rig.store.sqlite().unwrap())
        .await
        .unwrap();
}

impl Two {
    async fn new() -> Two {
        let rig = Rig::new().await;
        sqlx::query(
            "INSERT INTO register_registers (id, name, name_key, created_at) VALUES (?, 'Second', 'second', '2026-12-01T00:00:00Z')",
        )
        .bind(SECOND)
        .execute(rig.store.sqlite().unwrap())
        .await
        .unwrap();
        let two = Two {
            rig,
            first: WorkspaceId::new(),
            second: WorkspaceId::new(),
            none: WorkspaceId::new(),
        };
        choose(&two.rig, two.first, FIRST, "main").await;
        choose(&two.rig, two.second, SECOND, "main").await;
        two
    }

    async fn main(&self, workspace_id: WorkspaceId) -> Register {
        let at = RegisterAt::Main { workspace_id };
        self.rig.registers.at(at, Need::Change).await.unwrap()
    }
}

// spec: ordin-desktop/components/RegisterService#RGS-NR-2
#[tokio::test]
async fn the_gate_table() {
    let two = Two::new().await;
    let unknown = RegisterId::new();
    // The first workspace shows the second register.
    choose(&two.rig, two.first, SECOND, "shown").await;
    let main = |workspace_id| RegisterAt::Main { workspace_id };
    let shown = |workspace_id, register| RegisterAt::Shown {
        workspace_id,
        register,
    };
    let named = |register| RegisterAt::Named { register };
    let (own, other) = (Ok(FIRST), Ok(SECOND));
    let refused = Err("RGS_OTHER_REGISTER");
    let not_known = Err("RGS_REGISTER_UNKNOWN");
    for (at, read, change, set_up) in [
        (main(two.first), own, own, own),
        (main(two.second), other, other, other),
        (
            main(two.none),
            Err("RGS_NO_REGISTER"),
            Err("RGS_NO_REGISTER"),
            Err("RGS_NO_REGISTER"),
        ),
        (shown(two.first, id(SECOND)), other, refused, refused),
        // The main register named as a shown one is the main register.
        (shown(two.first, id(FIRST)), own, own, own),
        (
            shown(two.second, id(FIRST)),
            not_known,
            not_known,
            not_known,
        ),
        (shown(two.first, unknown), not_known, not_known, not_known),
        (named(id(SECOND)), other, refused, other),
        (named(unknown), not_known, not_known, not_known),
    ] {
        for (need, expected) in [
            (Need::Read, read),
            (Need::Change, change),
            (Need::SetUp, set_up),
        ] {
            let got = two.rig.registers.at(at, need).await;
            let got = got.map(|r| r.id().to_string()).map_err(|e| e.code());
            assert_eq!(got.as_deref().map_err(|e| *e), expected, "{at:?} {need:?}");
        }
    }
}

// spec: ordin-desktop/components/RegisterService#RGS-NR-2
// spec: ordin-desktop/components/RegisterService#RGS_OTHER_REGISTER
#[tokio::test]
async fn a_change_that_names_a_shown_item_is_refused_at_its_field() {
    let two = Two::new().await;
    let (mine, other) = (two.main(two.first).await, two.main(two.second).await);
    let app = |name: &str| ElementInput {
        id: None,
        fields: from(json!({ "core_type": "application", "name": name })),
    };
    let write = |r: Register, input: ElementInput| async move {
        let out = r.upsert_element(input, None, Provenance::Local).await;
        out.map(|out| out.element.id)
    };
    let own = write(mine.clone(), app("Own")).await.unwrap();
    let theirs = write(other.clone(), app("Theirs")).await.unwrap();
    let target: PlanningInput =
        from(json!({ "kind": "target", "name": "T", "date": "2028-12-31" }));
    let target = mine
        .upsert_planning(target, None, PlanningActor::Person)
        .await
        .unwrap()
        .record
        .id();
    let refusals = || {
        let mine = mine.clone();
        async move {
            let relation = |fields| RelationInput {
                id: None,
                fields: from(fields),
            };
            let to = relation(json!({ "kind": "depends_on", "from": own, "to": theirs }));
            let child = ElementInput {
                id: None,
                fields: from(json!({ "core_type": "application", "name": "C", "parent": theirs })),
            };
            let line: PlanningInput = from(
                json!({ "kind": "target_line", "target": target, "outcome": "keep", "item": theirs }),
            );
            let many = DeleteWhat::Items {
                ids: vec![own, theirs],
            };
            let local = Provenance::Local;
            let errors: Vec<RegisterError> = vec![
                mine.upsert_relation(to, None, local.clone())
                    .await
                    .unwrap_err(),
                mine.upsert_element(child, None, local).await.unwrap_err(),
                mine.upsert_planning(line, None, PlanningActor::Person)
                    .await
                    .unwrap_err(),
                mine.delete(theirs).await.unwrap_err(),
                mine.delete_many(many, Default::default())
                    .await
                    .unwrap_err(),
            ];
            errors
                .iter()
                .map(|e| (e.code(), e.at().unwrap_or_default().to_owned()))
                .collect::<Vec<_>>()
        }
    };
    // Shown nowhere, the item is not there at all.
    let before = refusals().await;
    assert!(
        before.iter().all(|(code, _)| *code != "RGS_OTHER_REGISTER"),
        "{before:?}"
    );
    choose(&two.rig, two.first, SECOND, "shown").await;
    let rows = rows_of(&two.rig.store, FIRST).await;
    let changed = ElementInput {
        id: Some(theirs),
        ..app("Changed")
    };
    let changed = write(mine.clone(), changed).await.unwrap_err();
    assert_eq!(
        (changed.code(), changed.at()),
        ("RGS_OTHER_REGISTER", Some("id"))
    );
    let shown = refusals().await;
    let at = ["to", "parent", "item", "id", "ids"];
    let expected: Vec<_> = at.map(|at| ("RGS_OTHER_REGISTER", at.to_owned())).into();
    assert_eq!(shown, expected);
    assert_eq!(rows_of(&two.rig.store, FIRST).await, rows);
    // An item both hold is this register's own.
    let file = other.export_file().await.unwrap().bytes;
    let preview = mine.read_import(file).await.unwrap();
    mine.apply_import(preview.import_id, true).await.unwrap();
    mine.delete(theirs).await.unwrap();
    assert!(other.get(Tier::Local, theirs).await.is_ok());
}

// ---- the same ids in two registers ----

/// Ids that both registers hold.
struct Ids {
    a: RegisterItemId,
    b: RegisterItemId,
    relation: RegisterItemId,
    target: RegisterItemId,
    line: RegisterItemId,
}

fn connector() -> ConnectorName {
    ConnectorName("fixture".into())
}

fn decl(core_type: &str, key: &str) -> ExtraFieldDecl {
    from(json!({ "core_type": core_type, "key": key, "label": key, "kind": "string" }))
}

async fn fill(rig: &Rig) -> Ids {
    for key in ["cost", "unused"] {
        let field = decl("application", key);
        rig.service.declare_field(field).await.unwrap();
    }
    let a = rig
        .element(json!({ "core_type": "application", "name": "Alpha",
            "extra": { "cost": { "kind": "string", "value": "10" } } }))
        .await
        .unwrap()
        .element
        .id;
    let b = rig.el("application", "Beta").await;
    let relation = rig.relate("depends_on", a, b).await.unwrap().relation.id;
    let target = rig.target("Stage", "2028-12-31").await;
    let line = json!({ "kind": "target_line", "target": target, "outcome": "retire", "item": a });
    let line = rig.planned(line).await;
    Ids {
        a,
        b,
        relation,
        target,
        line,
    }
}

/// Every method that writes nothing, as text.
async fn read_all(r: &Register, ids: &Ids) -> Vec<String> {
    let local = Tier::Local;
    let search: SearchRequest = from(json!({ "tier": "local" }));
    let named: SearchRequest = from(json!({ "tier": "local", "text": "Alpha",
        "states": ["new", "edited", "clean", "conflicting"] }));
    let around = NeighboursRequest {
        tier: local,
        id: ids.b,
        direction: Direction::Both,
        kinds: Vec::new(),
        depth: 2,
    };
    let list: ListPlanning = from(json!({ "tier": "local", "kind": "target_line" }));
    let mut out = vec![
        format!("{:?}", r.search(search).await),
        format!("{:?}", r.search(named).await),
        format!("{:?}", r.get(local, ids.a).await),
        format!("{:?}", r.get(local, ids.b).await),
        format!("{:?}", r.history(local, ids.a, None, None).await),
        format!("{:?}", r.history(local, ids.target, None, None).await),
        format!("{:?}", r.neighbours(around).await),
        format!("{:?}", r.status().await),
        format!("{:?}", r.declarations().await),
        format!("{:?}", r.field_use().await),
        format!("{:?}", r.list_planning(list).await),
        format!("{:?}", r.get_planning(local, ids.target).await),
        format!("{:?}", r.get_planning(local, ids.line).await),
        format!("{:?}", r.count_deletion(DeleteWhat::Everything).await),
        format!("{:?}", r.export_selection(connector(), vec![ids.b]).await),
    ];
    for (key, params) in [
        (ReportKey::Inventory, json!({})),
        (ReportKey::TargetGap, json!({ "target": ids.target })),
        (ReportKey::TargetView, json!({ "target": ids.target })),
    ] {
        let request = ReportRequest {
            tier: local,
            key,
            params: from(params),
        };
        out.push(format!("{:?}", r.report(request).await));
    }
    let file = r.export_file().await.unwrap().bytes;
    let mut file: Value = serde_json::from_slice(&file).unwrap();
    file.as_object_mut().unwrap().remove("made_at");
    out.push(file.to_string());
    out
}

/// Every method that writes and needs no team server.
async fn change_all(rig: &Rig, r: &Register, ids: &Ids, tag: &str) {
    let local = Provenance::Local;
    // The external name is the same in both registers.
    let import = |name: String| -> ImportBatch {
        from(json!({ "rows": [
            { "scope": "s", "external_id": "x", "external_revision": "1",
              "item": { "item": "element", "fields": { "core_type": "application", "name": name } } },
            { "scope": "s", "external_id": "y",
              "item": { "item": "element", "fields": { "core_type": "application", "name": "Y" } } },
            { "scope": "s", "external_id": "z",
              "item": { "item": "relation", "kind": "depends_on", "from_external_id": "x", "to_external_id": "y" } },
        ] }))
    };
    let first = r
        .import_change_set(connector(), import(format!("X {tag}")))
        .await
        .unwrap();
    assert_eq!((first.created, first.rejected.len()), (3, 0), "{first:?}");
    let named: SearchRequest = from(json!({ "tier": "local", "text": format!("X {tag}") }));
    let x = r.search(named).await.unwrap().items[0].element.id;

    let edited = ElementInput {
        id: Some(ids.a),
        fields: from(
            json!({ "core_type": "application", "name": format!("Alpha {tag}"), "tags": [tag] }),
        ),
    };
    r.upsert_element(edited, None, local.clone()).await.unwrap();
    let relation = RelationInput {
        id: None,
        fields: from(json!({ "kind": "depends_on", "from": ids.b, "to": x })),
    };
    r.upsert_relation(relation, None, local.clone())
        .await
        .unwrap();
    r.declare_field(decl("process", tag)).await.unwrap();
    r.remove_field(CoreType::Application, FieldKey("unused".into()))
        .await
        .unwrap();
    let target: PlanningInput = from(
        json!({ "id": ids.target, "kind": "target", "name": format!("Stage {tag}"), "date": "2028-12-31" }),
    );
    r.upsert_planning(target, None, PlanningActor::Person)
        .await
        .unwrap();

    let link: ExternalLink = from(
        json!({ "connector": "fixture", "scope": "t", "external_id": "b",
        "external_revision": null, "exchanged_at": "2027-01-01T00:00:00.000Z" }),
    );
    r.record_exchange(ids.b, link).await.unwrap();
    for confirm in [false, true] {
        let reason = "gone".to_owned();
        let proposal = r
            .propose_deletion(connector(), ids.relation, reason)
            .await
            .unwrap();
        r.confirm_deletion(proposal, confirm).await.unwrap();
    }

    // An edited item that arrives again is in conflict; so is a record a pull met.
    let pool = rig.store.sqlite().unwrap();
    let register = r.id().to_string();
    for sql in [
        "UPDATE register_items SET state = 'edited', base_revision = 1 WHERE register_id = ? AND id = ?",
        "UPDATE register_planning SET state = 'conflicting', base_revision = 1 WHERE register_id = ? AND id = ?",
        "INSERT INTO register_planning_conflicts (register_id, record_id, theirs, theirs_revision) \
         SELECT register_id, id, json_set(body, '$.name', 'Theirs'), 2 FROM register_planning WHERE register_id = ? AND id = ?",
    ] {
        let id = if sql.contains("items") { x } else { ids.target };
        let done = sqlx::query(sql).bind(&register).bind(id.to_string());
        assert_eq!(done.execute(pool).await.unwrap().rows_affected(), 1);
    }
    let again = r
        .import_change_set(connector(), import("X theirs".into()))
        .await
        .unwrap();
    assert_eq!(again.conflicts, [x]);
    let take = || {
        vec![FieldChoice {
            field: "name".into(),
            choice: Choice::TakeTheirs,
        }]
    };
    r.resolve(x, take()).await.unwrap();
    let resolved = r.resolve_planning(ids.target, take()).await.unwrap();
    let name = serde_json::to_value(&resolved.record).unwrap()["name"].clone();
    assert_eq!(name, "Theirs");

    let file = r.export_file().await.unwrap().bytes;
    let mut file: Value = serde_json::from_slice(&file).unwrap();
    file["elements"].as_array_mut().unwrap().push(
        json!({ "id": RegisterItemId::new(), "core_type": "process", "name": tag, "status": "active" }),
    );
    let preview = r
        .read_import(serde_json::to_vec(&file).unwrap())
        .await
        .unwrap();
    assert_eq!((preview.added, preview.refused_total), (1, 0));
    r.apply_import(preview.import_id, true).await.unwrap();

    r.delete(ids.line).await.unwrap();
    let what = DeleteWhat::Items { ids: vec![ids.b] };
    let count = r.count_deletion(what.clone()).await.unwrap();
    r.delete_many(what, count).await.unwrap();
}

// spec: ordin-desktop/components/RegisterService#RGS-NR-2
#[tokio::test]
async fn no_method_reaches_the_same_ids_in_another_register() {
    let two = Two::new().await;
    let ids = fill(&two.rig).await;
    let (first, second) = (two.main(two.first).await, two.main(two.second).await);
    assert!(second
        .get(Tier::Local, ids.a)
        .await
        .is_err_and(|e| e.code() == "RGS_NOT_FOUND"));
    let file = first.export_file().await.unwrap().bytes;
    let preview = second.read_import(file).await.unwrap();
    // The file was read for the second register, so it is not the first one's to apply.
    let stale = first.apply_import(preview.import_id, true).await;
    assert_eq!(stale.unwrap_err().code(), "RGS_IMPORT_STALE");
    second.apply_import(preview.import_id, true).await.unwrap();

    let store = &two.rig.store;
    for (changed, other, tag) in [(&second, &first, "two"), (&first, &second, "one")] {
        let own = read_all(changed, &ids).await;
        let read = read_all(other, &ids).await;
        // By the second round the other register has lost what the first round deleted in it.
        let refused = read.iter().any(|answer| answer.starts_with("Err"));
        assert_eq!(refused, tag == "one", "{read:?}");
        let rows = rows_of(store, &other.id().to_string()).await;
        change_all(&two.rig, changed, &ids, tag).await;
        assert_eq!(rows_of(store, &other.id().to_string()).await, rows, "{tag}");
        assert_eq!(read_all(other, &ids).await, read, "{tag}");
        let now = read_all(changed, &ids).await;
        for (n, (before, after)) in own.iter().zip(&now).enumerate() {
            assert_ne!(before, after, "answer {n} of {tag}");
        }
    }
}

// ---- start and upkeep ----

// spec: ordin-desktop/components/RegisterService#RGS-NR-9
#[tokio::test]
async fn the_register_of_before_is_named_and_given_to_the_workspaces_once() {
    let two = Two::new().await;
    let registers = &two.rig.registers;
    let (shows, fresh) = (WorkspaceId::new(), WorkspaceId::new());
    choose(&two.rig, shows, FIRST, "shown").await;
    let adopt = |name: &str, list: Vec<WorkspaceId>| registers.adopt(name.to_owned(), list);
    for (name, code) in [
        ("  ", "RGS_CORE_FIELD_VALUE"),
        (" SECOND ", "RGS_REGISTER_NAME"),
    ] {
        let refused = adopt(name, vec![fresh]).await.unwrap_err();
        assert_eq!(refused.code(), code);
    }
    adopt(" Mi arquitectura ", vec![two.second, shows, fresh])
        .await
        .unwrap();
    let choices = || async {
        let sql = "SELECT json_array(register_id, role) FROM register_workspaces ORDER BY workspace_id = ?1 DESC, workspace_id = ?2 DESC, workspace_id = ?3 DESC LIMIT 3";
        let rows = sqlx::query_scalar::<_, String>(sql)
            .bind(two.second.to_string())
            .bind(shows.to_string())
            .bind(fresh.to_string());
        rows.fetch_all(two.rig.store.sqlite().unwrap())
            .await
            .unwrap()
    };
    let main = |register: &str| json!([register, "main"]).to_string();
    let expected = [main(SECOND), main(FIRST), main(FIRST)];
    assert_eq!(choices().await, expected);
    let name = "SELECT count(*) FROM register_registers WHERE name = 'Mi arquitectura' AND name_key = 'mi arquitectura' AND adopt = 0";
    assert_eq!(two.rig.count(name).await, 1);
    // Nothing is marked any more, so the next start changes nothing.
    adopt("Another", vec![two.none]).await.unwrap();
    assert_eq!(two.rig.count(name).await, 1);
    assert_eq!(choices().await, expected);
}

// spec: ordin-desktop/components/RegisterService#RGS-NR-9
#[tokio::test]
async fn upkeep_covers_every_register() {
    let two = Two::new().await;
    let gone = two.rig.el("application", "Gone").await;
    let kept = two.rig.el("application", "Kept").await;
    let line = two.rig.target("T", "2028-12-31").await;
    let file = two.rig.service.export_file().await.unwrap().bytes;
    let second = two.main(two.second).await;
    let preview = second.read_import(file).await.unwrap();
    second.apply_import(preview.import_id, true).await.unwrap();
    for register in [&two.rig.service, &second] {
        register.delete(gone).await.unwrap();
        register.delete(line).await.unwrap();
    }
    two.rig.set_today("2032-01-01");
    two.rig.registers.prune().await.unwrap();
    for table in [
        "register_items",
        "register_versions",
        "register_planning",
        "register_planning_versions",
    ] {
        let sql = format!("SELECT count(*) FROM {table}");
        let expected = if table.contains("planning") { 0 } else { 2 };
        assert_eq!(two.rig.count(&sql).await, expected, "{table}");
    }
    assert!(second.get(Tier::Local, kept).await.is_ok());
}

// ---- the source ----

/// The text of every SQL statement in the module's source.
fn statements(source: &str) -> Vec<String> {
    // Tests inside a source file are not part of the program.
    let source = source.split("#[cfg(test)]").next().unwrap();
    let mut found = Vec::new();
    let mut rest = source;
    while let Some(start) = rest.find('"') {
        let mut end = start + 1;
        let bytes = rest.as_bytes();
        while bytes[end] != b'"' {
            end += if bytes[end] == b'\\' { 2 } else { 1 };
        }
        found.push(rest[start + 1..end].to_owned());
        rest = &rest[end + 1..];
    }
    let sql = ["SELECT ", "INSERT ", "UPDATE ", "DELETE ", "WITH "];
    found.retain(|text| sql.iter().any(|word| text.starts_with(word)));
    found
}

// spec: ordin-desktop/components/RegisterService#RGS-NR-2
#[test]
fn every_statement_names_its_register() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut seen = 0;
    for file in std::fs::read_dir(dir).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        for sql in statements(&source) {
            let tables = TABLES.iter().any(|table| sql.contains(table)) || sql.contains("{table}");
            if !tables {
                continue;
            }
            seen += 1;
            assert!(sql.contains("register_id"), "{}: {sql}", path.display());
        }
    }
    assert!(seen > 60, "{seen} statements were found");
}

#[tokio::test]
async fn a_store_can_be_given_the_register_of_before() {
    let dir = TempDir::new();
    let store = open(&dir.0).await;
    apply(&store, 4).await;
    seed(&store).await;
    four_more(&store).await;
    let count = "SELECT CAST(count(*) AS TEXT) FROM register_registers";
    assert_eq!(lines(store.sqlite().unwrap(), count).await, ["5"]);
}
