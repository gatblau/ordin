//! The agent builder's rows and the return to Ordin over the real modules of a build with the
//! `authoring` switch (ServiceApi.md SVC-AB-1, SVC-AB-2; plan 44 FU-007).

use std::path::PathBuf;
use std::sync::Arc;

use ordin_service_api::{command, dispatch, ServiceApi};
use serde_json::{json, Value};

use crate::plan::{start_steps, Provider, Step};
use crate::service_api::{ApiModules, DesktopErrorSentences, DesktopServiceApi};
use crate::shell::{PickerUnavailable, QuitTrigger, Shell};
use crate::test_support::TempDir;
use crate::wiring::ModuleRunner;
use crate::wiring_tests::{context, wire_all};

fn api(runner: &ModuleRunner) -> DesktopServiceApi {
    let m = &runner.modules;
    DesktopServiceApi::new(
        ApiModules {
            backend: m.backend,
            journal: m.journal.clone(),
            localisation: m.localisation.clone(),
            workspaces: m.workspaces.clone(),
            ordin_host: m.ordin_host.clone(),
            authoring: m.authoring.clone(),
            ..ApiModules::default()
        },
        Arc::new(DesktopErrorSentences {
            localisation: m.localisation.clone().expect("localisation"),
        }),
    )
}

async fn call(api: &DesktopServiceApi, name: &str, input: Value) -> Result<Value, String> {
    dispatch(api, &context(), command(name).expect("row"), input)
        .await
        .map_err(|e| e.code)
}

// FU-007: row 3.44 is constructed, its provider registered before the MCP Front starts, and the
// bundled builder reviewer is the one the Ordin Host starts.
// spec: ordin-desktop/components/OrdinHost#OH-DC-8
#[tokio::test]
async fn happy_path_a_build_with_authoring_wires_the_agent_builder() {
    let steps = start_steps();
    let provider = steps
        .iter()
        .position(|s| *s == Step::RegisterProvider(Provider::Authoring))
        .expect("the authoring provider is registered");
    let start = steps
        .iter()
        .position(|s| *s == Step::StartMcpFront)
        .expect("the MCP Front starts");
    assert!(provider < start);
    let dir = TempDir::new("authoring-wired");
    let runner = wire_all(&dir).await;
    assert!(runner.modules.authoring.is_some());
    assert!(api(&runner).groups().contains(&"authoring"));
}

// SVC-AB-1: a workspace with no description and no run lists none.
// spec: ordin-desktop/components/ServiceApi#SVC-AB-1
#[tokio::test]
async fn a_new_workspace_has_no_descriptions_and_no_runs() {
    let dir = TempDir::new("authoring-lists");
    let runner = wire_all(&dir).await;
    let workspace = runner
        .modules
        .workspaces
        .clone()
        .unwrap()
        .create("Suppliers".to_owned())
        .await
        .expect("workspace");
    let api = api(&runner);
    let ws = json!(workspace.id.to_string());
    assert_eq!(
        call(&api, "authoring.descriptions", ws.clone()).await,
        Ok(json!([]))
    );
    assert_eq!(
        call(&api, "authoring.builder_runs", ws).await,
        Ok(json!([]))
    );
    // An unknown run is refused with the Authoring Service's own code.
    let unknown = call(
        &api,
        "authoring.builder_run",
        json!("0193a0f1-1111-7222-8333-444455556666"),
    )
    .await
    .expect_err("no such run");
    assert!(unknown.starts_with("AUTHR_"), "{unknown}");
}

// Scenario: Error — nothing held
// spec: ordin-desktop/components/ServiceApi#SVC-AB-2
#[tokio::test]
async fn error_nothing_held() {
    let dir = TempDir::new("authoring-return");
    let runner = wire_all(&dir).await;
    let workspace = runner
        .modules
        .workspaces
        .clone()
        .unwrap()
        .create("Suppliers".to_owned())
        .await
        .expect("workspace");
    let api = api(&runner);
    let refused = call(
        &api,
        "ordin.return_to_ordin",
        json!({ "workspace_id": workspace.id.to_string() }),
    )
    .await
    .expect_err("nothing is held");
    assert_eq!(refused, "OH_CONVERSATION_NOT_HELD");
    let entry = ordin_types::error_registry::lookup(&refused).expect("registered");
    assert!(!entry.retryable, "permanent");
}

// SVC-AB-5: who holds the conversation, read over the real Ordin Host: nothing held gives no name.
// spec: ordin-desktop/components/ServiceApi#SVC-AB-5
#[tokio::test]
async fn the_held_conversation_reads_none_when_ordin_holds_it() {
    let dir = TempDir::new("authoring-held");
    let runner = wire_all(&dir).await;
    let workspace = runner
        .modules
        .workspaces
        .clone()
        .unwrap()
        .create("Suppliers".to_owned())
        .await
        .expect("workspace");
    let api = api(&runner);
    assert_eq!(
        call(
            &api,
            "ordin.held_conversation",
            json!({ "workspace_id": workspace.id.to_string() }),
        )
        .await,
        Ok(json!({}))
    );
}

// Criterion 22 (build switch), the half a build with `authoring` on shows: the builder reviewer is
// bundled, wired as the Ordin Host's reviewer, and the hand-over and its return are answered. The
// agent builder itself is added from the agent library, never bundled (AuthoringService.md AB-23a).
// The half with the switch off is `bundled::tests::the_agent_maker_comes_only_with_the_authoring_switch`,
// `ordin-host`'s `hand_to_agent_is_offered_only_under_the_authoring_switch` and `ordin-service-api`'s
// `edge_switch_off`.
// spec: ordin-desktop/components/AuthoringService#AB-23a
#[tokio::test]
async fn criterion_22_with_authoring_on_the_hand_over_is_answered() {
    use crate::bundled::bundled_agents;
    use ordin_package_catalogue::BundledAgent;
    // DSK-SA-1: the builder reviewer is no longer bundled; it comes with the agent builder.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-SA-1
    assert_eq!(
        bundled_agents(),
        vec![BundledAgent::Ordin, BundledAgent::AgentMaker]
    );
    let dir = TempDir::new("authoring-switch");
    let runner = wire_all(&dir).await;
    let api = api(&runner);
    for name in ["ordin.return_to_ordin", "ordin.held_conversation"] {
        assert!(command(name).is_some(), "{name}");
    }
    assert!(api.groups().contains(&"authoring"));
}

/// A window shell whose save dialog answers `save_to` (`None` is a cancelled dialog) and records the
/// name it proposed.
#[derive(Default)]
struct SaveShell {
    save_to: Option<PathBuf>,
    proposed: std::sync::Mutex<Vec<String>>,
}

#[async_trait::async_trait]
impl Shell for SaveShell {
    async fn pick_folder(&self) -> Result<Option<PathBuf>, PickerUnavailable> {
        Ok(None)
    }
    async fn pick_files(&self) -> Result<Vec<PathBuf>, PickerUnavailable> {
        Ok(Vec::new())
    }
    async fn pick_file(&self, _title: &str) -> Result<Option<PathBuf>, PickerUnavailable> {
        Ok(None)
    }
    async fn pick_file_of(
        &self,
        _title: &str,
        _filter_name: &str,
        _extensions: &[&str],
    ) -> Result<Option<PathBuf>, PickerUnavailable> {
        Ok(None)
    }
    async fn save_path(&self, file_name: &str) -> Option<PathBuf> {
        self.proposed.lock().unwrap().push(file_name.to_owned());
        self.save_to.clone()
    }
    fn quit(&self, _trigger: QuitTrigger) {}
    fn appearance_changed(&self, _appearance: crate::prefs::Appearance) {}
}

fn api_with_shell(runner: &ModuleRunner, shell: Arc<SaveShell>) -> DesktopServiceApi {
    let m = &runner.modules;
    DesktopServiceApi::new(
        ApiModules {
            backend: m.backend,
            journal: m.journal.clone(),
            localisation: m.localisation.clone(),
            workspaces: m.workspaces.clone(),
            ordin_host: m.ordin_host.clone(),
            authoring: m.authoring.clone(),
            shell: Some(shell),
            ..ApiModules::default()
        },
        Arc::new(DesktopErrorSentences {
            localisation: m.localisation.clone().expect("localisation"),
        }),
    )
}

/// A workspace and one interview in it titled "Supplier chaser". `Interviews::start` stores the
/// row first and then writes the Markdown copy into the workspace's results folder, which this
/// fixture never learns (`DesktopResultsFolders` reads it only as workspaces are opened), so the
/// start reports `StoreFailed` after the row is stored. The save command reads the row only, so the
/// fixture takes the stored interview from `descriptions`.
async fn one_interview(runner: &ModuleRunner, name: &str) -> (String, String) {
    let workspace = runner
        .modules
        .workspaces
        .clone()
        .unwrap()
        .create(name.to_owned())
        .await
        .expect("workspace");
    let interviews = runner
        .modules
        .authoring
        .clone()
        .expect("authoring")
        .interviews;
    let _ = interviews
        .start(
            workspace.id,
            ordin_authoring::DescriptionKind::Role,
            "Supplier chaser",
            None,
        )
        .await;
    let stored = interviews
        .descriptions(workspace.id)
        .await
        .expect("descriptions");
    let id = serde_json::to_value(&stored)
        .expect("serialisable")
        .as_array()
        .and_then(|rows| rows.first())
        .and_then(|row| row["id"].as_str().map(str::to_owned))
        .expect("the interview is stored");
    (workspace.id.to_string(), id)
}

// SVC-AB-7: the interview is written as the Authoring Service renders it, under the proposed name.
// spec: ordin-desktop/components/ServiceApi#SVC-AB-7
#[tokio::test]
async fn saving_an_interview_writes_its_markdown() {
    let dir = TempDir::new("authoring-save");
    let runner = wire_all(&dir).await;
    let (ws, id) = one_interview(&runner, "Suppliers").await;
    let target = dir.path().join("saved.md");
    let shell = Arc::new(SaveShell {
        save_to: Some(target.clone()),
        ..SaveShell::default()
    });
    let api = api_with_shell(&runner, shell.clone());
    let out = call(
        &api,
        "authoring.save_description",
        json!({"workspace_id": ws, "description_id": id}),
    )
    .await
    .expect("saved");
    assert_eq!(out["saved_path"], json!(target.to_string_lossy()));
    let text = std::fs::read_to_string(&target).expect("file written");
    assert!(text.starts_with("# Supplier chaser\n"), "{text}");
    assert_eq!(
        shell.proposed.lock().unwrap().as_slice(),
        ["Supplier chaser — interview.md".to_owned()]
    );
}

// SVC-AB-7: a cancelled dialog writes nothing and answers DSK_DIALOG_CANCELLED.
// spec: ordin-desktop/components/ServiceApi#SVC-AB-7
#[tokio::test]
async fn a_cancelled_save_writes_nothing() {
    let dir = TempDir::new("authoring-save-cancel");
    let runner = wire_all(&dir).await;
    let (ws, id) = one_interview(&runner, "Suppliers").await;
    let api = api_with_shell(&runner, Arc::new(SaveShell::default()));
    assert_eq!(
        call(
            &api,
            "authoring.save_description",
            json!({"workspace_id": ws, "description_id": id}),
        )
        .await,
        Err("DSK_DIALOG_CANCELLED".to_owned())
    );
}

// SVC-AB-7: an interview of another workspace is refused as not found, before any dialog opens.
// spec: ordin-desktop/components/ServiceApi#SVC-AB-7
#[tokio::test]
async fn another_workspaces_interview_is_not_found() {
    let dir = TempDir::new("authoring-save-other");
    let runner = wire_all(&dir).await;
    let (_, id) = one_interview(&runner, "Suppliers").await;
    let other = runner
        .modules
        .workspaces
        .clone()
        .unwrap()
        .create("Customers".to_owned())
        .await
        .expect("workspace");
    let shell = Arc::new(SaveShell {
        save_to: Some(dir.path().join("never.md")),
        ..SaveShell::default()
    });
    let api = api_with_shell(&runner, shell.clone());
    assert_eq!(
        call(
            &api,
            "authoring.save_description",
            json!({"workspace_id": other.id.to_string(), "description_id": id}),
        )
        .await,
        Err("AUTHR_DESCRIPTION_NOT_FOUND".to_owned())
    );
    assert!(shell.proposed.lock().unwrap().is_empty());
}

// SVC-AB-8: a run that is not the workspace's passed build or fix adds nothing; the Authoring
// Service's own code comes back.
// spec: ordin-desktop/components/ServiceApi#SVC-AB-8
#[tokio::test]
async fn adding_an_unknown_run_to_my_agents_is_refused() {
    let dir = TempDir::new("authoring-my-agents");
    let runner = wire_all(&dir).await;
    let workspace = runner
        .modules
        .workspaces
        .clone()
        .unwrap()
        .create("Suppliers".to_owned())
        .await
        .expect("workspace");
    let api = api(&runner);
    let refused = call(
        &api,
        "authoring.add_to_my_agents",
        json!({
            "workspace_id": workspace.id.to_string(),
            "run_id": "0193a0f1-1111-7222-8333-444455556666",
        }),
    )
    .await
    .expect_err("no such run");
    assert!(refused.starts_with("AUTHR_"), "{refused}");
    let catalogue = runner.modules.catalogue.clone().expect("catalogue");
    let mine = catalogue
        .list_repositories()
        .await
        .expect("list")
        .into_iter()
        .filter(|r| r.repository.source == ordin_types::domain::agents::RepositorySource::Local)
        .count();
    assert_eq!(mine, 0, "My agents is not made");
}

// SVC-AB-10: the folder of a run the workspace does not have is refused with the Authoring
// Service's code; nothing is shown.
// spec: ordin-desktop/components/ServiceApi#SVC-AB-10
#[tokio::test]
async fn showing_an_unknown_runs_folder_is_refused() {
    let dir = TempDir::new("authoring-show-run-folder");
    let runner = wire_all(&dir).await;
    let workspace = runner
        .modules
        .workspaces
        .clone()
        .unwrap()
        .create("Suppliers".to_owned())
        .await
        .expect("workspace");
    let api = api(&runner);
    let refused = call(
        &api,
        "authoring.show_run_folder",
        json!({
            "workspace_id": workspace.id.to_string(),
            "run_id": "0193a0f1-1111-7222-8333-444455556666",
        }),
    )
    .await
    .expect_err("no such run");
    assert_eq!(refused, "AUTHR_FIELDS_INVALID");
}
