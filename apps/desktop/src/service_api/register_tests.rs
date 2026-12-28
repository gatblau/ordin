//! The register file, deleting many and the PDF through the desktop's commands, over the real modules
//! and a stand-in window shell (OrdinDesktop.md DSK-RG-3 to DSK-RG-5; ServiceApi.md SVC-RG-5).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ordin_service_api::{command, dispatch};
use serde_json::{json, Value};

use crate::service_api::{ApiModules, DesktopErrorSentences, DesktopServiceApi};
use crate::shell::{PickerUnavailable, QuitTrigger, Shell};
use crate::test_support::TempDir;
use crate::wiring::ModuleRunner;
use crate::wiring_tests::{context, wire_all};

/// A shell whose dialogs answer with one path, or are cancelled.
#[derive(Default)]
struct OnePath {
    path: Mutex<Option<PathBuf>>,
    no_picker: bool,
    asked: Mutex<Vec<String>>,
}

#[async_trait::async_trait]
impl Shell for OnePath {
    async fn pick_folder(&self) -> Result<Option<PathBuf>, PickerUnavailable> {
        Ok(None)
    }
    async fn pick_file(&self, _title: &str) -> Result<Option<PathBuf>, PickerUnavailable> {
        Ok(None)
    }
    async fn pick_files(&self) -> Result<Vec<PathBuf>, PickerUnavailable> {
        Ok(Vec::new())
    }
    async fn pick_file_of(
        &self,
        title: &str,
        _filter_name: &str,
        extensions: &[&str],
    ) -> Result<Option<PathBuf>, PickerUnavailable> {
        if self.no_picker {
            return Err(PickerUnavailable);
        }
        let asked = format!("{title} {extensions:?}");
        self.asked.lock().unwrap().push(asked);
        Ok(self.path.lock().unwrap().clone())
    }
    async fn save_path(&self, file_name: &str) -> Option<PathBuf> {
        self.asked.lock().unwrap().push(file_name.to_owned());
        self.path.lock().unwrap().clone()
    }
    fn quit(&self, _trigger: QuitTrigger) {}
    fn appearance_changed(&self, _appearance: crate::prefs::Appearance) {}
}

fn api(runner: &ModuleRunner, shell: Arc<OnePath>) -> DesktopServiceApi {
    let m = &runner.modules;
    let localisation = m.localisation.clone().expect("localisation");
    DesktopServiceApi::new(
        ApiModules {
            backend: m.backend,
            journal: m.journal.clone(),
            localisation: m.localisation.clone(),
            register: m.register.clone(),
            workspaces: m.workspaces.clone(),
            shell: Some(shell),
            ..ApiModules::default()
        },
        Arc::new(DesktopErrorSentences { localisation }),
    )
}

/// A new workspace with a new main register, as `at` names it.
async fn main_of(api: &DesktopServiceApi, runner: &ModuleRunner, name: &str) -> (Value, Value) {
    let workspaces = runner.modules.workspaces.clone().expect("workspaces");
    let workspace = json!(workspaces.create(name.to_owned()).await.unwrap().id);
    let input = json!({ "name": name, "main_of": workspace });
    let made = call(api, "register.create", input).await.unwrap();
    (
        json!({ "in": "main", "workspace_id": workspace }),
        made["id"].clone(),
    )
}

/// `input` with the register it is for.
fn on(at: &Value, mut input: Value) -> Value {
    input["at"] = at.clone();
    input
}

async fn call(api: &DesktopServiceApi, name: &str, input: Value) -> Result<Value, String> {
    dispatch(api, &context(), command(name).expect("row"), input)
        .await
        .map_err(|e| e.code)
}

// Scenario: Happy path — an export
// spec: ordin-desktop/components/OrdinDesktop#DSK-RG-3
// spec: ordin-desktop/components/OrdinDesktop#DSK-RG-4
#[tokio::test]
async fn a_register_goes_out_and_comes_back() {
    let dir = TempDir::new("register-file");
    let runner = wire_all(&dir).await;
    let path = dir.path().join("mine.ordin-register.json");
    let shell = Arc::new(OnePath::default());
    *shell.path.lock().unwrap() = Some(path.clone());
    let api = api(&runner, shell.clone());
    let (at, _) = main_of(&api, &runner, "Payments").await;
    let field = json!({ "core_type": "application", "key": "hosting", "kind": "string", "label": "Hosting", "enum_values": [] });
    call(
        &api,
        "register.declare_field",
        on(&at, json!({ "field": field })),
    )
    .await
    .unwrap();
    let element = json!({ "element": { "core_type": "application", "name": "Billing" } });
    call(&api, "register.upsert_element", on(&at, element))
        .await
        .unwrap();

    let saved = call(
        &api,
        "register.export",
        on(&at, json!({ "file_name": "Register" })),
    )
    .await;
    assert_eq!(saved.unwrap(), json!({ "saved_path": path, "items": 2 }));
    assert_eq!(
        *shell.asked.lock().unwrap(),
        ["Register.ordin-register.json"]
    );

    let held = call(&api, "register.field_use", on(&at, json!({})))
        .await
        .unwrap();
    assert_eq!(
        (held[0]["elements"].as_u64(), &held[0]["decl"]["key"]),
        (Some(0), &json!("hosting"))
    );
    let key = json!({ "core_type": "application", "key": "hosting" });
    call(&api, "register.remove_field", on(&at, key))
        .await
        .unwrap();
    let all = json!({ "scope": "everything" });
    let count = call(
        &api,
        "register.count_deletion",
        on(&at, json!({ "what": all })),
    )
    .await
    .unwrap();
    assert_eq!(
        count,
        json!({ "elements": 1, "relations": 0, "planning": 0, "fields": 0 })
    );
    let deleted = call(
        &api,
        "register.delete_many",
        on(&at, json!({ "what": all, "expect": count })),
    )
    .await;
    assert_eq!(deleted, Ok(count));

    let preview = call(&api, "register.read_import", on(&at, json!({})))
        .await
        .unwrap();
    assert_eq!(preview["register_name"], "Payments");
    assert_eq!(
        (&preview["added"], &preview["refused"]),
        (&json!(2), &json!([]))
    );
    assert_eq!(
        shell.asked.lock().unwrap()[1],
        "Choose a register file [\"json\"]"
    );
    let apply = on(
        &at,
        json!({ "import_id": preview["import_id"], "update": false }),
    );
    let done = call(&api, "register.apply_import", apply.clone()).await;
    assert_eq!(done, Ok(json!({ "added": 2, "changed": 0 })));
    let again = call(&api, "register.apply_import", apply).await;
    assert_eq!(again, Err("RGS_IMPORT_STALE".to_owned()));
}

// Rows: a cancelled dialog, no file chooser, a file that cannot be written, a file too large or unread.
// spec: ordin-desktop/components/OrdinDesktop#DSK-RG-4
#[tokio::test]
async fn dialogs_that_end_without_a_file() {
    let dir = TempDir::new("register-dialogs");
    let runner = wire_all(&dir).await;
    let refused = |answer: Result<Value, String>| answer.unwrap_err();
    let document = json!({ "title": "T", "as_of": "", "sections": [{ "heading": "H", "parts": [{ "part": "text", "text": "x" }] }] });
    let cancelled = api(&runner, Arc::new(OnePath::default()));
    let (at, _) = main_of(&cancelled, &runner, "Payments").await;
    let export = on(&at, json!({ "file_name": "Register" }));
    let pdf = on(
        &at,
        json!({ "file_name": "Register", "document": document }),
    );
    for (name, input) in [
        ("register.export", export.clone()),
        ("register.read_import", on(&at, json!({}))),
        ("register.save_pdf", pdf.clone()),
    ] {
        assert_eq!(
            refused(call(&cancelled, name, input).await),
            "DSK_DIALOG_CANCELLED",
            "{name}"
        );
    }
    let no_picker = OnePath {
        no_picker: true,
        ..OnePath::default()
    };
    let no_picker = api(&runner, Arc::new(no_picker));
    let answer = call(&no_picker, "register.read_import", on(&at, json!({}))).await;
    assert_eq!(refused(answer), "DSK_PICKER_UNAVAILABLE");

    let shell = Arc::new(OnePath::default());
    let api = api(&runner, shell.clone());
    let to = |path: PathBuf| *shell.path.lock().unwrap() = Some(path);
    to(dir.path().join("no such folder").join("r"));
    for (name, input) in [
        ("register.export", export),
        ("register.save_pdf", pdf.clone()),
    ] {
        assert_eq!(
            refused(call(&api, name, input).await),
            "DSK_SAVE_COPY_FAILED",
            "{name}"
        );
    }
    let unreadable = "RGS_IMPORT_UNREADABLE";
    let answer = call(&api, "register.read_import", on(&at, json!({}))).await;
    assert_eq!(refused(answer), unreadable);
    let large = dir.path().join("large.json");
    let file = std::fs::File::create(&large).unwrap();
    file.set_len(64 * 1024 * 1024 + 1).unwrap();
    to(large);
    let answer = call(&api, "register.read_import", on(&at, json!({}))).await;
    assert_eq!(refused(answer), unreadable);

    let path = dir.path().join("Register.pdf");
    to(path.clone());
    let saved = call(&api, "register.save_pdf", pdf).await.unwrap();
    assert_eq!(saved, json!({ "saved_path": path }));
    assert!(std::fs::read(&path).unwrap().starts_with(b"%PDF-1.4"));
}

// Scenario: every new row, and which register each command reaches
// spec: ordin-desktop/components/ServiceApi#SVC-RG-7
// spec: ordin-desktop/components/ServiceApi#SVC-RG-8
#[tokio::test]
async fn registers_are_made_chosen_copied_from_and_deleted() {
    let dir = TempDir::new("register-named");
    let runner = wire_all(&dir).await;
    let api = api(&runner, Arc::new(OnePath::default()));
    let send = |name: &'static str, input: Value| call(&api, name, input);
    let (payments, main) = main_of(&api, &runner, "Payments").await;
    let (standards, shown) = main_of(&api, &runner, "Standards").await;
    let workspace = payments["workspace_id"].clone();

    // No register, a workspace without one, and an unknown one.
    let answer = send("register.status", json!({})).await;
    assert_eq!(answer.unwrap_err(), "SVC_INPUT_INVALID");
    let fresh = runner.modules.workspaces.clone().unwrap();
    let fresh = fresh.create("Fresh".to_owned()).await.unwrap().id;
    let nowhere = json!({ "in": "main", "workspace_id": fresh });
    let answer = send("register.status", on(&nowhere, json!({}))).await;
    assert_eq!(answer.unwrap_err(), "RGS_NO_REGISTER");
    let used = send("register.workspace", json!({ "workspace_id": fresh })).await;
    assert_eq!(used.unwrap(), json!({ "main": null }));

    // The forms of input that are gone.
    // spec: ordin-desktop/components/ServiceApi#SVC-RG-11
    let beside = json!({ "in": "shown", "workspace_id": workspace, "register": shown });
    let element = json!({ "element": { "core_type": "application", "name": "Billing" } });
    let made = send("register.upsert_element", on(&standards, element.clone())).await;
    let billing = made.unwrap()["element"]["id"].clone();
    let search = json!({ "tier": "local", "limit": 10 });
    let hidden = send("register.search", on(&beside, search.clone())).await;
    assert_eq!(hidden.unwrap_err(), "SVC_INPUT_INVALID");
    let two = json!({ "workspace_id": workspace, "main": main, "shown": [shown] });
    let two = send("register.set_workspace", two).await;
    assert_eq!(two.unwrap_err(), "SVC_INPUT_INVALID");
    let choice = json!({ "workspace_id": workspace, "main": main });
    let used = send("register.set_workspace", choice.clone())
        .await
        .unwrap();
    assert_eq!(used, json!({ "main": { "id": main, "name": "Payments" } }));
    // By name: set up and read, not changed.
    let named = json!({ "in": "named", "register": shown });
    let found = send("register.search", on(&named, search.clone())).await;
    assert_eq!(found.unwrap()["items"].as_array().unwrap().len(), 1);
    let fields = send("register.field_use", on(&named, json!({}))).await;
    assert_eq!(fields.unwrap(), json!([]));
    let answer = send("register.upsert_element", on(&named, element)).await;
    assert_eq!(answer.unwrap_err(), "RGS_OTHER_REGISTER");

    let copy =
        json!({ "workspace_id": workspace, "from": shown, "what": [{ "element": billing }] });
    let copied = send("register.copy", copy.clone()).await.unwrap();
    assert_eq!(
        (&copied["items"], &copied["left_out"]),
        (&json!(1), &json!([]))
    );
    assert_ne!(copied["ids"], json!([billing]));
    let mine = send("register.search", on(&payments, search)).await;
    assert_eq!(mine.unwrap()["items"][0]["element"]["id"], copied["ids"][0]);

    let rename = json!({ "register": shown, "name": "Group standards" });
    let renamed = send("register.rename", rename).await.unwrap();
    assert_eq!(renamed["name"], "Group standards");
    let list = send("register.list", json!({})).await.unwrap();
    assert_eq!(
        (&list[0]["id"], &list[1]["main_of"], &list[1]["elements"]),
        (&shown, &json!([workspace]), &json!(1))
    );

    // A workspace in the bin is not one to work in.
    let workspaces = runner.modules.workspaces.clone().unwrap();
    workspaces.move_to_bin(fresh).await.unwrap();
    let gone = |mut input: Value| {
        input["workspace_id"] = json!(fresh);
        input
    };
    for (name, input) in [
        (
            "register.create",
            json!({ "name": "Other", "main_of": fresh }),
        ),
        ("register.set_workspace", gone(choice)),
        ("register.copy", gone(copy)),
    ] {
        assert_eq!(
            send(name, input).await.unwrap_err(),
            "RGS_REGISTER_UNKNOWN",
            "{name}"
        );
    }

    let which = json!({ "register": shown });
    let mut expect = send("register.contents", which.clone()).await.unwrap();
    assert_eq!(expect["elements"], 1);
    expect["elements"] = json!(2);
    let delete = |expect: &Value| json!({ "register": shown, "expect": expect });
    let answer = send("register.delete_register", delete(&expect)).await;
    assert_eq!(answer.unwrap_err(), "RGS_VERSION_STALE");
    let expect = send("register.contents", which.clone()).await.unwrap();
    let answer = send("register.delete_register", delete(&expect)).await;
    assert_eq!(answer, Ok(json!({})));
    let answer = send("register.contents", which).await;
    assert_eq!(answer.unwrap_err(), "RGS_REGISTER_UNKNOWN");
}

/// Puts the tables of the register back to those of step 3, with one element in them.
async fn back_to_step_3(dir: &TempDir) {
    use ordin_journal::{Datastore, DatastoreConfig};
    let root = dir.path().join("data");
    let store = Datastore::open(DatastoreConfig::Sqlite {
        path: root.join("journal.db"),
        backup_dir: root.join("test-backups"),
    })
    .await
    .unwrap();
    let mut conn = store.sqlite().unwrap().acquire().await.unwrap();
    let run = |sql: String| sqlx::query(sqlx::AssertSqlSafe(sql));
    let off = run("PRAGMA foreign_keys = OFF".to_owned());
    off.execute(&mut *conn).await.unwrap();
    let index = run("DROP TABLE register_fts".to_owned());
    index.execute(&mut *conn).await.unwrap();
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name GLOB 'register_*'",
    )
    .fetch_all(&mut *conn)
    .await
    .unwrap();
    for table in tables {
        let table = run(format!("DROP TABLE {table}"));
        table.execute(&mut *conn).await.unwrap();
    }
    for (_, _, sql) in &ordin_register::RegisterService::migrations().sqlite[..3] {
        let made = sqlx::raw_sql(*sql).execute(&mut *conn).await;
        made.unwrap();
    }
    sqlx::query("DELETE FROM schema_migrations WHERE module = 'register' AND version > 3")
        .execute(&mut *conn)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO register_items (id, item_kind, core_type, body, state, version, provenance, updated_at) VALUES \
         ('00000000-0000-7000-8000-0000000000aa', 'element', 'application', \
          '{\"id\":\"00000000-0000-7000-8000-0000000000aa\",\"core_type\":\"application\",\"name\":\"Billing\"}', \
          'new', 1, 'local', '2026-12-01T00:00:00Z')",
    )
    .execute(&mut *conn)
    .await
    .unwrap();
    drop(conn);
    store.sqlite().unwrap().close().await;
}

// Scenarios: the first start after the change; a workspace made later; a workspace deleted for good
// spec: ordin-desktop/components/OrdinDesktop#DSK-RG-7
// spec: ordin-desktop/components/OrdinDesktop#DSK-RG-8
#[tokio::test]
async fn the_register_of_before_is_every_workspace_s_main_one() {
    use crate::core::{Core, QuitReason};
    let dir = TempDir::new("register-adopted");
    let core = Core::from_runner(wire_all(&dir).await)
        .await
        .expect("start");
    let workspaces = core.modules.workspaces.clone().unwrap();
    let mut ids = Vec::new();
    for name in ["One", "Two", "Binned"] {
        ids.push(workspaces.create(name.to_owned()).await.unwrap().id);
    }
    workspaces.move_to_bin(ids[2]).await.unwrap();
    let _ = core.quit(QuitReason::PersonQuit).await;
    drop((workspaces, core));
    back_to_step_3(&dir).await;

    let core = Core::from_runner(wire_all(&dir).await)
        .await
        .expect("start");
    let registers = core.modules.register.clone().unwrap();
    let listed = registers.list().await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(
        (listed[0].name.as_str(), listed[0].elements),
        ("My architecture", 1)
    );
    for id in &ids {
        let main = registers.workspace(*id).await.unwrap().main;
        assert_eq!(main.map(|m| m.id), Some(listed[0].id));
    }
    let workspaces = core.modules.workspaces.clone().unwrap();
    let later = workspaces.create("Later".to_owned()).await.unwrap().id;
    let _ = core.quit(QuitReason::PersonQuit).await;
    drop((registers, workspaces, core));

    let runner = wire_all(&dir).await;
    let service_api = runner.modules.service_api.clone().unwrap();
    let core = Core::from_runner(runner).await.expect("second start");
    let registers = core.modules.register.clone().unwrap();
    assert_eq!(registers.workspace(later).await.unwrap().main, None);

    // Emptying the bin and deleting one workspace: the register stays, used by the one that is left.
    let send = |name: &'static str, input: Value| {
        let api = service_api.clone();
        async move { dispatch(&*api, &context(), command(name).expect("row"), input).await }
    };
    send("workspaces.empty_bin", json!({})).await.unwrap();
    let list = registers.list().await.unwrap();
    assert_eq!(list[0].main_of.len(), 2);
    for id in &ids[..2] {
        let workspace = json!({ "workspace_id": id });
        send("workspaces.move_to_bin", workspace.clone())
            .await
            .unwrap();
        send("workspaces.delete_from_bin", workspace).await.unwrap();
    }
    let list = registers.list().await.unwrap();
    assert_eq!((list.len(), list[0].elements), (1, 1));
    assert!(list[0].main_of.is_empty());
    let _ = core.quit(QuitReason::PersonQuit).await;
}

// Scenario: Happy path — an assessment by the person
// spec: ordin-desktop/components/ServiceApi#SVC-RG-9
#[tokio::test]
async fn a_person_assesses_an_element_against_a_principle() {
    let dir = TempDir::new("register-principles");
    let runner = wire_all(&dir).await;
    let api = api(&runner, Arc::new(OnePath::default()));
    let (at, _) = main_of(&api, &runner, "Payments").await;
    let send = |name: &'static str, input: Value| call(&api, name, on(&at, input));
    let element = json!({ "element": { "core_type": "application", "name": "Billing" } });
    let made = send("register.upsert_element", element).await.unwrap();
    let billing = made["element"]["id"].clone();
    let save = |record: Value| send("register.upsert_planning", json!({ "record": record }));
    let mut principle = json!({ "kind": "principle", "name": "Buy before build", "statement": "We buy.", "rationale": "r",
        "test": "t", "applies_to": { "types": ["application"] }, "state": "agreed", "agreed_at": "2020-01-01T00:00:00.000Z" });
    let agreed = save(principle.clone()).await.unwrap()["record"].clone();
    assert_ne!(agreed["agreed_at"], principle["agreed_at"]);
    principle["area"] = json!("kitchen");
    let refused = save(principle).await;
    assert_eq!(refused, Err("RGS_CORE_FIELD_VALUE".to_owned()));
    let assessment = json!({ "kind": "principle_assessment", "principle": agreed["id"], "element": billing, "result": "follows",
        "made_by": "agent", "element_name": "Other" });
    let kept = save(assessment).await.unwrap()["record"].clone();
    assert_eq!(
        (&kept["made_by"], &kept["element_name"]),
        (&json!("person"), &json!("Billing"))
    );
    assert!(kept["made_at"].is_string());

    let read = json!({ "tier": "local", "id": kept["id"] });
    let detail = send("register.get_planning", read).await.unwrap();
    assert_eq!(detail["clashed_by"], json!([]));
    let named = detail["names"].as_array().unwrap();
    assert!(named.iter().any(|n| n["planning_kind"] == "principle"));
    let check = json!({ "tier": "local", "key": "principle_check", "params": {} });
    let check = send("register.report", check).await.unwrap();
    assert_eq!(check["figures"][0]["value"][0]["follows"], 1);

    let what = json!({ "scope": "kinds", "types": [], "targets": false, "patterns": false, "principles": true });
    let count = send("register.count_deletion", json!({ "what": what })).await;
    assert_eq!(count.unwrap()["planning"], 2);
}
