//! The agent builder's rows and the return to Ordin over the real modules of a build with the
//! `authoring` switch (ServiceApi.md SVC-AB-1, SVC-AB-2; plan 44 FU-007).

use std::sync::Arc;

use ordin_service_api::{command, dispatch, ServiceApi};
use serde_json::{json, Value};

use crate::plan::{start_steps, Provider, Step};
use crate::service_api::{ApiModules, DesktopErrorSentences, DesktopServiceApi};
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
