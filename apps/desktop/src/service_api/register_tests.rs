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
            shell: Some(shell),
            ..ApiModules::default()
        },
        Arc::new(DesktopErrorSentences { localisation }),
    )
}

/// The register that migration 4 makes of the one before it.
async fn seed(runner: &ModuleRunner) {
    let journal = runner.modules.journal.clone().expect("the journal");
    sqlx::query(
        "INSERT INTO register_registers (id, name, name_key, adopt, created_at) VALUES \
         ('00000000-0000-7000-8000-000000000001', 'Mine', 'mine', 1, '2026-12-01T00:00:00Z')",
    )
    .execute(journal.datastore().sqlite().expect("sqlite"))
    .await
    .unwrap();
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
    seed(&runner).await;
    let path = dir.path().join("mine.ordin-register.json");
    let shell = Arc::new(OnePath::default());
    *shell.path.lock().unwrap() = Some(path.clone());
    let api = api(&runner, shell.clone());
    let field = json!({ "core_type": "application", "key": "hosting", "kind": "string", "label": "Hosting", "enum_values": [] });
    call(&api, "register.declare_field", field).await.unwrap();
    let element = json!({ "element": { "core_type": "application", "name": "Billing" } });
    call(&api, "register.upsert_element", element)
        .await
        .unwrap();

    let saved = call(&api, "register.export", json!({ "file_name": "Register" })).await;
    assert_eq!(saved.unwrap(), json!({ "saved_path": path, "items": 2 }));
    assert_eq!(
        *shell.asked.lock().unwrap(),
        ["Register.ordin-register.json"]
    );

    let held = call(&api, "register.field_use", json!({})).await.unwrap();
    assert_eq!(
        (held[0]["elements"].as_u64(), &held[0]["decl"]["key"]),
        (Some(0), &json!("hosting"))
    );
    let key = json!({ "core_type": "application", "key": "hosting" });
    call(&api, "register.remove_field", key).await.unwrap();
    let all = json!({ "scope": "everything" });
    let count = call(&api, "register.count_deletion", json!({ "what": all }))
        .await
        .unwrap();
    assert_eq!(
        count,
        json!({ "elements": 1, "relations": 0, "planning": 0, "fields": 0 })
    );
    let deleted = call(
        &api,
        "register.delete_many",
        json!({ "what": all, "expect": count }),
    )
    .await;
    assert_eq!(deleted, Ok(count));

    let preview = call(&api, "register.read_import", json!({})).await.unwrap();
    assert_eq!(
        (&preview["added"], &preview["refused"]),
        (&json!(2), &json!([]))
    );
    assert_eq!(
        shell.asked.lock().unwrap()[1],
        "Choose a register file [\"json\"]"
    );
    let apply = json!({ "import_id": preview["import_id"], "update": false });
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
    seed(&runner).await;
    let refused = |answer: Result<Value, String>| answer.unwrap_err();
    let document = json!({ "title": "T", "as_of": "", "sections": [{ "heading": "H", "parts": [{ "part": "text", "text": "x" }] }] });
    let export = json!({ "file_name": "Register" });
    let pdf = json!({ "file_name": "Register", "document": document });

    let cancelled = api(&runner, Arc::new(OnePath::default()));
    for (name, input) in [
        ("register.export", export.clone()),
        ("register.read_import", json!({})),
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
    let answer = call(&no_picker, "register.read_import", json!({})).await;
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
    let answer = call(&api, "register.read_import", json!({})).await;
    assert_eq!(refused(answer), unreadable);
    let large = dir.path().join("large.json");
    let file = std::fs::File::create(&large).unwrap();
    file.set_len(64 * 1024 * 1024 + 1).unwrap();
    to(large);
    let answer = call(&api, "register.read_import", json!({})).await;
    assert_eq!(refused(answer), unreadable);

    let path = dir.path().join("Register.pdf");
    to(path.clone());
    let saved = call(&api, "register.save_pdf", pdf).await.unwrap();
    assert_eq!(saved, json!({ "saved_path": path }));
    assert!(std::fs::read(&path).unwrap().starts_with(b"%PDF-1.4"));
}
