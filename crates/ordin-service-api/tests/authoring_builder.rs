//! The agent builder's rows and the return to Ordin (ServiceApi.md SVC-AB-1 to SVC-AB-4), one test per
//! Gherkin scenario the Service API can show on its own. The return itself (Done, and
//! `conversation_held_changed` with no agent name) is the Ordin Host's and the program's: the host's
//! `back_to_ordin_returns_the_conversation` and the desktop's `service_api/builder_tests.rs`.

use ordin_service_api::*;
use serde_json::json;

const WS: &str = "0192a0f1-1111-7222-8333-444455556666";

// Scenario: Edge — switch off
// spec: ordin-desktop/components/ServiceApi#SVC-AB-1
#[cfg(not(feature = "authoring"))]
#[test]
fn edge_switch_off() {
    assert!(command("authoring.builder_run").is_none());
    assert!(command("ordin.return_to_ordin").is_none());
    assert!(command("ordin.held_conversation").is_none());
    let schema = serde_json::to_string(&json_schemas()).unwrap();
    assert!(!schema.contains("\"authoring.builder_run\""));
    assert!(!schema.contains("\"ordin.return_to_ordin\""));
    assert!(!schema.contains("BuilderRunView"));
    assert!(!PERSON_ONLY_COMMANDS.contains(&"ordin.return_to_ordin"));
}

// spec: ordin-desktop/components/ServiceApi#SVC-AB-1
#[cfg(feature = "authoring")]
#[test]
fn contract_the_six_builder_rows_and_the_return() {
    for (name, effect) in [
        ("authoring.descriptions", Effect::Read),
        ("authoring.description", Effect::Read),
        ("authoring.builder_runs", Effect::Read),
        ("authoring.builder_run", Effect::Read),
        ("authoring.waive", Effect::Change),
        ("authoring.accept_proposal", Effect::Change),
        ("ordin.return_to_ordin", Effect::Change),
        ("ordin.held_conversation", Effect::Read),
        ("authoring.save_description", Effect::Change),
    ] {
        assert_eq!(command(name).expect(name).effect, effect, "{name}");
    }
    let schema = serde_json::to_string(&json_schemas()).unwrap();
    assert!(schema.contains("BuilderRunView"));
    assert!(schema.contains("DescriptionView"));
}

// SVC-AB-2: person-only, refused from an agent session as `runs.steer` is.
// spec: ordin-desktop/components/ServiceApi#SVC-AB-2
#[cfg(feature = "authoring")]
#[test]
fn contract_only_the_person_returns_the_conversation() {
    for name in [
        "ordin.return_to_ordin",
        "runs.steer",
        "authoring.waive",
        "authoring.accept_proposal",
    ] {
        assert!(PERSON_ONLY_COMMANDS.contains(&name), "{name}");
    }
}

// SVC-AB-3: the event names the agent on hand-over and none on return; an empty name is refused.
// spec: ordin-desktop/components/ServiceApi#SVC-AB-3
#[test]
fn conversation_held_changed_carries_the_agent_or_none() {
    let handed = ServiceEvent::from_journal(
        "conversation_held_changed",
        json!({"workspace_id": WS, "agent_name": "Agent builder"}),
    )
    .unwrap();
    assert_eq!(handed.kind().as_str(), "conversation_held_changed");
    let back = ServiceEvent::from_journal("conversation_held_changed", json!({"workspace_id": WS}))
        .unwrap();
    assert_eq!(back.to_journal_data(), json!({"workspace_id": WS}));
    let err = ServiceEvent::from_journal(
        "conversation_held_changed",
        json!({"workspace_id": WS, "agent_name": ""}),
    )
    .unwrap_err();
    assert_eq!(err.code, "SVC_EVENT_INVALID");
}

// SVC-AB-5: who holds the conversation, read; no agent name when Ordin holds it; unknown fields refused.
// spec: ordin-desktop/components/ServiceApi#SVC-AB-5
#[cfg(feature = "authoring")]
#[test]
fn contract_the_held_conversation_is_read() {
    use ordin_service_api::commands::builder::{HeldConversationView, OrdinHeldConversationInput};
    assert!(!PERSON_ONLY_COMMANDS.contains(&"ordin.held_conversation"));
    let input: OrdinHeldConversationInput =
        serde_json::from_value(json!({ "workspace_id": WS })).unwrap();
    assert_eq!(input.workspace_id.to_string(), WS);
    assert!(serde_json::from_value::<OrdinHeldConversationInput>(
        json!({ "workspace_id": WS, "agent": "x" })
    )
    .is_err());
    let held = HeldConversationView {
        agent_name: Some("Agent builder".to_owned()),
    };
    assert_eq!(
        serde_json::to_value(&held).unwrap(),
        json!({ "agent_name": "Agent builder" })
    );
    let not_held = HeldConversationView { agent_name: None };
    assert_eq!(serde_json::to_value(&not_held).unwrap(), json!({}));
}

// SVC-AB-7: the interview saved as a file opens the save dialog, so it runs on this computer only
// and waits for the person; it is not one of the person-only rows.
// spec: ordin-desktop/components/ServiceApi#SVC-AB-7
#[cfg(feature = "authoring")]
#[test]
fn contract_saving_an_interview_is_local_and_waits_for_the_person() {
    let meta = command("authoring.save_description").expect("in the catalogue");
    assert_eq!(meta.scope, Scope::Local);
    assert_eq!(meta.budget, Budget::WaitsForPerson);
    assert!(!PERSON_ONLY_COMMANDS.contains(&"authoring.save_description"));
    let schema = serde_json::to_string(&json_schemas()).unwrap();
    assert!(schema.contains("SaveDescriptionInput"));
}

// SVC-AB-8: adding a passed run to My agents is a local change, interactive, and the person's alone.
// spec: ordin-desktop/components/ServiceApi#SVC-AB-8
#[cfg(feature = "authoring")]
#[test]
fn contract_adding_to_my_agents_is_local_interactive_and_person_only() {
    let meta = command("authoring.add_to_my_agents").expect("in the catalogue");
    assert_eq!(meta.scope, Scope::Local);
    assert_eq!(meta.effect, Effect::Change);
    assert_eq!(meta.budget, Budget::Interactive);
    assert!(PERSON_ONLY_COMMANDS.contains(&"authoring.add_to_my_agents"));
    let schema = serde_json::to_string(&json_schemas()).unwrap();
    assert!(schema.contains("AddToMyAgentsInput"));
}

// SVC-AB-10: showing a run's folder is a local, interactive command.
// spec: ordin-desktop/components/ServiceApi#SVC-AB-10
#[cfg(feature = "authoring")]
#[test]
fn contract_showing_a_runs_folder_is_local_and_interactive() {
    let meta = command("authoring.show_run_folder").expect("in the catalogue");
    assert_eq!(meta.scope, Scope::Local);
    assert_eq!(meta.effect, Effect::Change);
    assert_eq!(meta.budget, Budget::Interactive);
    let schema = serde_json::to_string(&json_schemas()).unwrap();
    assert!(schema.contains("ShowRunFolderInput"));
}
