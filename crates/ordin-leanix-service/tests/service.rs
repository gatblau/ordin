//! One test per Gherkin scenario of LeanixService.md (exact title in the comment above each), over
//! the real Journal, Approval Service and Identity on SQLite, a wiremock LeanIX and
//! `FakeSignInWindow`. No request reaches anything but the stub.

mod support;

use ordin_leanix_service::{ChangeState, LeanixAccess, LeanixServiceError};
use ordin_mcp_front::{ProgramProfile, SessionGrant, ToolCaller};
use ordin_types::domain::identity::HarnessKind;
use ordin_types::domain::runs::ExternalActionState;
use ordin_types::wire::approval::PressDecision;
use ordin_types::{AgentInstanceId, ApprovalId, CodedError as _, ExternalActionKey, RunId};
use serde_json::{json, Value};
use support::*;
use wiremock::matchers::{method, path};
use wiremock::{Mock, ResponseTemplate};

fn set_description() -> Value {
    json!({ "id": FS_ID, "changes": [{ "kind": "set_field", "field": "description", "value": "Insight from customer data" }] })
}

fn ids(out: &ordin_mcp_front::ToolOutput) -> (String, ApprovalId) {
    let v = out.structured.clone().unwrap();
    assert_eq!(v["state"], "waiting_for_you");
    (
        v["change_id"].as_str().unwrap().to_owned(),
        v["approval_id"].as_str().unwrap().parse().unwrap(),
    )
}

// LXS-AN-1: an agent the directory does not know is "an agent" on the card.
// spec: ordin-desktop/components/LeanixService#LXS-AN-1
#[tokio::test]
async fn an_agent_not_in_the_directory_is_named_an_agent() {
    let env = Env::connected().await;
    env.names
        .add(env.ws, AgentInstanceId::new(), "Someone else");
    env.agent_with(LeanixAccess::ReadAndChange).await;
    env.fact_sheet_reads(customer_analytics()).await;
    env.check_update_answers(json_reply(fixture("graphql-check-only-update.json")))
        .await;
    let out = env
        .call(
            ToolCaller::Agent,
            "leanix_change_fact_sheet",
            set_description(),
        )
        .await
        .unwrap();
    let (_, approval) = ids(&out);
    assert!(card(&env, approval)
        .await
        .changes
        .ends_with("Drafted by an agent"));
}

async fn card(env: &Env, approval: ApprovalId) -> ordin_types::wire::approval::ApprovalCard {
    env.approvals.get(approval).await.unwrap().card
}

// Scenario: Happy path — a change is checked, approved, then applied once without the check flag
#[tokio::test]
async fn happy_path_a_change_is_checked_approved_then_applied_once() {
    let env = Env::connected().await;
    env.names.add(env.ws, env.agent, "Architect");
    env.agent_with(LeanixAccess::ReadAndChange).await;
    env.fact_sheet_reads(customer_analytics()).await;
    env.check_update_answers(json_reply(fixture("graphql-check-only-update.json")))
        .await;
    env.update_answers(applied_reply()).await;
    let out = env
        .call(
            ToolCaller::Agent,
            "leanix_change_fact_sheet",
            set_description(),
        )
        .await
        .unwrap();
    let (change, approval) = ids(&out);
    let bodies = env.graphql_bodies().await;
    let checks: Vec<&String> = bodies
        .iter()
        .filter(|b| b.contains("updateFactSheet"))
        .collect();
    assert_eq!(checks.len(), 1);
    assert!(checks[0].contains("validateOnly: true"));
    let card = card(&env, approval).await;
    assert_eq!(card.question, "Change Customer Analytics in LeanIX?");
    assert_eq!(card.verb, "Change in LeanIX");
    assert_eq!(card.where_line, "LeanIX · AcmeWs");
    assert!(card
        .changes
        .contains("Sets description to \"Insight from customer data\""));
    assert!(card.changes.ends_with("Drafted by Architect"));
    let state: String = sqlx::query_scalar("SELECT state FROM leanix_changes WHERE id = ?")
        .bind(&change)
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert_eq!(state, "waiting_for_you");

    env.press(approval, PressDecision::Approve).await;
    assert_eq!(env.state_after(&change, "waiting_for_you").await, "applied");
    let bodies = env.graphql_bodies().await;
    let updates: Vec<Value> = bodies
        .iter()
        .filter(|b| b.contains("updateFactSheet"))
        .map(|b| serde_json::from_str(b).unwrap())
        .collect();
    assert_eq!(updates.len(), 2, "one check and exactly one more");
    assert!(!updates[1]["query"]
        .as_str()
        .unwrap()
        .contains("validateOnly"));
    assert_eq!(
        updates[1]["variables"]["patches"],
        updates[0]["variables"]["patches"]
    );
    let key: String = sqlx::query_scalar("SELECT action_key FROM leanix_changes WHERE id = ?")
        .bind(&change)
        .fetch_one(&env.pool)
        .await
        .unwrap();
    let action = env
        .journal
        .external_action(key.parse::<ExternalActionKey>().unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(action.state, ExternalActionState::Confirmed);
    assert!(action
        .destination
        .ends_with(&format!("/fact_sheet/{FS_ID}")));
    let status = env
        .call(
            ToolCaller::Agent,
            "leanix_change_status",
            json!({ "change_id": change }),
        )
        .await
        .unwrap();
    assert_eq!(status.structured.unwrap()["result"]["rev"], 8);
}

// Scenario: Error path — LeanIX refuses the check, so no card is opened
#[tokio::test]
async fn error_path_leanix_refuses_the_check_so_no_card_is_opened() {
    let env = Env::connected().await;
    env.agent_with(LeanixAccess::ReadAndChange).await;
    env.fact_sheet_reads(customer_analytics()).await;
    env.check_update_answers(json_reply(fixture("graphql-refused-update.json")))
        .await;
    let e = env
        .call(
            ToolCaller::Agent,
            "leanix_change_fact_sheet",
            set_description(),
        )
        .await
        .unwrap_err();
    assert_eq!(e.code, "LXS_CHECK_REFUSED");
    assert!(e.message.starts_with("LeanIX refused this change, so nothing was asked: Validation error (UnknownArgument@[updateFactSheet])"));
    assert_eq!(env.count("SELECT COUNT(*) FROM approvals").await, 0);
    assert_eq!(env.count("SELECT COUNT(*) FROM leanix_changes").await, 0);
}

fn bookmark() -> Value {
    json!({ "data": {
        "id": "00000000-0000-4000-8000-0000000000b1", "name": "Radar", "type": "REPORTING",
        "state": { "filters": { "type": "Application" }, "view": "radar" },
        "permittedReadUserIds": ["u1"], "permittedWriteUserIds": ["u2"], "predefined": false
    } })
}

async fn copy_stub(env: &Env) {
    Mock::given(method("GET"))
        .and(path(format!(
            "{BOOKMARKS}/00000000-0000-4000-8000-0000000000b1"
        )))
        .respond_with(json_reply(bookmark().to_string()))
        .mount(&env.mock)
        .await;
    Mock::given(method("POST"))
        .and(path(BOOKMARKS))
        .respond_with(json_reply(
            json!({ "data": { "id": "00000000-0000-4000-8000-0000000000b2", "name": "Radar Q3" } })
                .to_string(),
        ))
        .mount(&env.mock)
        .await;
}

fn copy_args(only_me: bool) -> Value {
    json!({ "template_id": "00000000-0000-4000-8000-0000000000b1", "name": "Radar Q3",
            "state_changes": [{ "pointer": "/filters/type", "value": "ITComponent" }], "only_me": only_me })
}

// Scenario: Edge case — a report copy has no check-only run
#[tokio::test]
async fn edge_case_a_report_copy_has_no_check_only_run() {
    let env = Env::connected().await;
    env.agent_with(LeanixAccess::ReadAndChange).await;
    copy_stub(&env).await;
    let out = env
        .call(ToolCaller::Agent, "leanix_copy_report", copy_args(true))
        .await
        .unwrap();
    let (_, approval) = ids(&out);
    assert!(env.graphql_bodies().await.is_empty());
    assert_eq!(
        card(&env, approval).await.question,
        "Save a copy of Radar as Radar Q3 in LeanIX?"
    );
}

// Scenario: Error path — LeanIX needs sign-in again
#[tokio::test]
async fn error_path_leanix_needs_sign_in_again() {
    let env = Env::connected().await;
    env.agent_with(LeanixAccess::Read).await;
    let credential = env
        .identity
        .leanix_address()
        .await
        .unwrap()
        .unwrap()
        .credential_id;
    env.identity
        .report_refused(credential, "LEANIX_SIGN_IN_NEEDED")
        .await
        .unwrap();
    let e = env
        .call(
            ToolCaller::Agent,
            "leanix_read_fact_sheet",
            json!({ "id": FS_ID }),
        )
        .await
        .unwrap_err();
    assert_eq!(e.code, "LEANIX_SIGN_IN_NEEDED");
    assert!(e.message.contains("sign in again"));
    assert!(env.service.status().await.unwrap().needs_sign_in);
    assert_eq!(env.window.shown().len(), 1, "only the sign-in of connect");
}

// Scenario: Edge case — the card names the phase being removed
#[tokio::test]
async fn edge_case_the_card_names_the_phase_being_removed() {
    let env = Env::connected().await;
    env.fact_sheet_reads(customer_analytics()).await;
    env.check_update_answers(json_reply(fixture("graphql-check-only-update.json")))
        .await;
    let args = json!({ "id": FS_ID, "changes": [{ "kind": "replace_lifecycle", "phases": [
        { "phase": "active", "start_date": "2026-06-01" }, { "phase": "plan", "start_date": "2026-01-01" } ] }] });
    let out = env
        .call(ToolCaller::Ordin, "leanix_change_fact_sheet", args)
        .await
        .unwrap();
    let (change, approval) = ids(&out);
    let changes = card(&env, approval).await.changes;
    assert!(changes
        .contains("Lifecycle after the change: Plan from 1 January 2026, Active from 1 June 2026"));
    assert!(changes.contains("Removes the phase Phase out (from 1 March 2027)"));
    assert!(changes.ends_with("Asked by Ordin"));
    let rev: Option<i64> = sqlx::query_scalar("SELECT rev FROM leanix_changes WHERE id = ?")
        .bind(&change)
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert_eq!(rev, Some(7), "the rev read for the card");
}

// Scenario: Error path — a declined change reaches nothing
#[tokio::test]
async fn error_path_a_declined_change_reaches_nothing() {
    let env = Env::connected().await;
    env.fact_sheet_reads(customer_analytics()).await;
    env.check_update_answers(json_reply(fixture("graphql-check-only-update.json")))
        .await;
    let args = json!({ "id": FS_ID, "changes": [{ "kind": "replace_lifecycle", "phases": [] }] });
    let (change, approval) = ids(&env
        .call(ToolCaller::Ordin, "leanix_change_fact_sheet", args)
        .await
        .unwrap());
    env.press(approval, PressDecision::Reject).await;
    assert_eq!(
        env.state_after(&change, "waiting_for_you").await,
        "rejected"
    );
    let bodies = env.graphql_bodies().await;
    assert!(
        !bodies
            .iter()
            .any(|b| b.contains("mutation UpdateFactSheet")),
        "no mutation reaches the stub"
    );
}

// Scenario: Error path — an unknown outcome is never resent
// A retried report copy asks the same question as the first card (§5 step 3, §7 step 6).
#[tokio::test]
async fn a_retried_report_copy_asks_the_same_question() {
    let env = Env::connected().await;
    env.agent_with(LeanixAccess::ReadAndChange).await;
    copy_stub(&env).await;
    let out = env
        .call(ToolCaller::Agent, "leanix_copy_report", copy_args(true))
        .await
        .unwrap();
    let (change, _) = ids(&out);
    sqlx::query("UPDATE leanix_changes SET state = 'refused' WHERE id = ?")
        .bind(&change)
        .execute(&env.pool)
        .await
        .unwrap();
    let again = env
        .service
        .try_again(env.ws, serde_json::from_value(json!(change)).unwrap())
        .await
        .unwrap();
    assert_eq!(
        card(&env, again).await.question,
        "Save a copy of Radar as Radar Q3 in LeanIX?"
    );
}

// (the stub answers 500, which the adapter reads as an unknown outcome just as a dropped
// connection; the adapter's own tests cover the dropped connection.)
#[tokio::test]
async fn error_path_an_unknown_outcome_is_never_resent() {
    let mut env = Env::connected().await;
    env.fact_sheet_reads(customer_analytics()).await;
    env.check_update_answers(json_reply(fixture("graphql-check-only-update.json")))
        .await;
    env.update_answers(ResponseTemplate::new(500)).await;
    let (change, approval) = ids(&env
        .call(
            ToolCaller::Ordin,
            "leanix_change_fact_sheet",
            set_description(),
        )
        .await
        .unwrap());
    env.press(approval, PressDecision::Approve).await;
    let state = env.state_after(&change, "waiting_for_you").await;
    let state = if state == "applying" {
        env.state_after(&change, "applying").await
    } else {
        state
    };
    assert_eq!(state, "unknown_outcome");
    env.restart().await;
    let mutations = env
        .graphql_bodies()
        .await
        .iter()
        .filter(|b| b.contains("mutation UpdateFactSheet"))
        .count();
    assert_eq!(mutations, 1);
    let e = env
        .service
        .try_again(env.ws, serde_json::from_value(json!(change)).unwrap())
        .await
        .unwrap_err();
    assert_eq!(e.code(), "LXS_CHANGE_NOT_RETRYABLE");
}

// Scenario: Happy path — a report copy drops the id and keeps the state
#[tokio::test]
async fn happy_path_a_report_copy_drops_the_id_and_keeps_the_state() {
    let env = Env::connected().await;
    copy_stub(&env).await;
    let (change, approval) = ids(&env
        .call(ToolCaller::Ordin, "leanix_copy_report", copy_args(true))
        .await
        .unwrap());
    let c = card(&env, approval).await;
    assert!(c.changes.contains("Who can see it: only you"));
    env.press(approval, PressDecision::Approve).await;
    assert_eq!(env.state_after(&change, "waiting_for_you").await, "applied");
    let requests = env.mock.received_requests().await.unwrap();
    let posts: Vec<Value> = requests
        .iter()
        .filter(|r| r.method.as_str() == "POST" && r.url.path() == BOOKMARKS)
        .map(|r| serde_json::from_slice(&r.body).unwrap())
        .collect();
    assert_eq!(posts.len(), 1);
    let body = &posts[0];
    assert!(body.get("id").is_none());
    assert_eq!(body["name"], "Radar Q3");
    assert_eq!(
        body["state"],
        json!({ "filters": { "type": "ITComponent" }, "view": "radar" })
    );
    assert_eq!(body["permittedReadUserIds"], json!([]));
    assert!(
        !requests.iter().any(|r| r.method.as_str() == "PUT"),
        "the template receives no PUT"
    );
}

// Scenario: Edge case — the report keeps its readers when asked
#[tokio::test]
async fn edge_case_the_report_keeps_its_readers_when_asked() {
    let env = Env::connected().await;
    copy_stub(&env).await;
    let (change, approval) = ids(&env
        .call(ToolCaller::Ordin, "leanix_copy_report", copy_args(false))
        .await
        .unwrap());
    assert!(card(&env, approval)
        .await
        .changes
        .contains("Who can see it: the same people as Radar"));
    env.press(approval, PressDecision::Approve).await;
    assert_eq!(env.state_after(&change, "waiting_for_you").await, "applied");
    let post = env
        .mock
        .received_requests()
        .await
        .unwrap()
        .into_iter()
        .find(|r| r.method.as_str() == "POST" && r.url.path() == BOOKMARKS)
        .unwrap();
    let body: Value = serde_json::from_slice(&post.body).unwrap();
    assert_eq!(body["permittedReadUserIds"], json!(["u1"]));
    assert_eq!(body["permittedWriteUserIds"], json!(["u2"]));
}

fn grant(env: &Env, caller: ToolCaller) -> SessionGrant {
    SessionGrant {
        run_id: RunId::new(),
        workspace_id: env.ws,
        agent_instance_id: env.agent,
        harness: HarnessKind::ClaudeCode,
        profile: ProgramProfile::Desktop,
        caller,
        scope_id: None,
        coding_task_id: None,
        only_servers: None,
    }
}

// Scenario: Edge case — nothing is offered without a connection
#[tokio::test]
async fn edge_case_nothing_is_offered_without_a_connection() {
    let env = Env::new().await;
    env.agent_with(LeanixAccess::ReadAndChange).await;
    assert!(env
        .tools
        .offer(&grant(&env, ToolCaller::Ordin))
        .await
        .unwrap()
        .is_empty());
    assert!(env
        .tools
        .offer(&grant(&env, ToolCaller::Agent))
        .await
        .unwrap()
        .is_empty());
    // Once connected: Ordin gets all nine, a reader five, a hosted agent none, another profile none.
    let env = Env::connected().await;
    assert_eq!(
        env.tools
            .offer(&grant(&env, ToolCaller::Ordin))
            .await
            .unwrap()
            .len(),
        9
    );
    env.agent_with(LeanixAccess::Read).await;
    assert_eq!(
        env.tools
            .offer(&grant(&env, ToolCaller::Agent))
            .await
            .unwrap()
            .len(),
        6
    );
    assert!(env
        .tools
        .offer(&grant(&env, ToolCaller::HostedAgent))
        .await
        .unwrap()
        .is_empty());
    let mut server = grant(&env, ToolCaller::Ordin);
    server.profile = ProgramProfile::PersonalServer;
    assert!(env.tools.offer(&server).await.unwrap().is_empty());
}

// Scenario: Error path — an agent without permission is refused
#[tokio::test]
async fn error_path_an_agent_without_permission_is_refused() {
    let env = Env::connected().await;
    env.agent_with(LeanixAccess::Read).await;
    let e = env
        .call(
            ToolCaller::Agent,
            "leanix_change_fact_sheet",
            set_description(),
        )
        .await
        .unwrap_err();
    assert_eq!(e.code, "LXS_NOT_GRANTED");
    env.service
        .set_access(env.ws, env.agent, None)
        .await
        .unwrap();
    let e = env
        .call(
            ToolCaller::Agent,
            "leanix_read_fact_sheet",
            json!({ "id": FS_ID }),
        )
        .await
        .unwrap_err();
    assert_eq!(e.code, "LXS_NOT_GRANTED");
}

// Scenario: Error path — local checks make no network call
#[tokio::test]
async fn error_path_local_checks_make_no_network_call() {
    let env = Env::connected().await;
    let two = json!({ "id": FS_ID, "changes": [
        { "kind": "replace_lifecycle", "phases": [] }, { "kind": "replace_lifecycle", "phases": [] } ] });
    let e = env
        .call(ToolCaller::Ordin, "leanix_change_fact_sheet", two)
        .await
        .unwrap_err();
    assert_eq!(e.code, "LXS_CHANGE_INVALID");
    assert!(env.mock.received_requests().await.unwrap().is_empty());
    let twice = json!({ "id": FS_ID, "changes": [{ "kind": "replace_lifecycle", "phases": [
        { "phase": "plan", "start_date": "2026-01-01" }, { "phase": "plan", "start_date": "2026-02-01" } ] }] });
    assert_eq!(
        env.call(ToolCaller::Ordin, "leanix_change_fact_sheet", twice)
            .await
            .unwrap_err()
            .code,
        "LXS_LIFECYCLE_INVALID"
    );
    let empty = json!({ "id": FS_ID, "changes": [] });
    assert_eq!(
        env.call(ToolCaller::Ordin, "leanix_change_fact_sheet", empty)
            .await
            .unwrap_err()
            .code,
        "LXS_CHANGE_EMPTY"
    );
    let bad_date = json!({ "id": FS_ID, "changes": [{ "kind": "replace_lifecycle", "phases": [
        { "phase": "plan", "start_date": "2026-02-30" } ] }] });
    let p = env
        .tools
        .check_arguments(&Env::key("leanix_change_fact_sheet"), &bad_date)
        .unwrap_err();
    assert_eq!(p.at, "/changes/0/phases/0/start_date");
    let unknown = json!({ "id": FS_ID, "changes": [], "extra": 1 });
    assert!(env
        .tools
        .check_arguments(&Env::key("leanix_change_fact_sheet"), &unknown)
        .is_err());
    assert!(env.mock.received_requests().await.unwrap().is_empty());
}

// Scenario: Error path — a GraphQL refusal is shown with LeanIX's words
#[tokio::test]
async fn error_path_a_graphql_refusal_is_shown_with_leanixs_words() {
    let env = Env::connected().await;
    env.fact_sheet_reads(customer_analytics()).await;
    env.check_update_answers(json_reply(fixture("graphql-check-only-update.json")))
        .await;
    env.update_answers(json_reply(
        json!({ "data": null, "errors": [{ "message": "Invalid value for field 'maturity'" }] })
            .to_string(),
    ))
    .await;
    let (change, approval) = ids(&env
        .call(
            ToolCaller::Ordin,
            "leanix_change_fact_sheet",
            set_description(),
        )
        .await
        .unwrap());
    env.press(approval, PressDecision::Approve).await;
    let state = env.state_after(&change, "waiting_for_you").await;
    let state = if state == "applying" {
        env.state_after(&change, "applying").await
    } else {
        state
    };
    assert_eq!(state, "refused");
    let (code, detail): (String, String) =
        sqlx::query_as("SELECT reason_code, reason_detail FROM leanix_changes WHERE id = ?")
            .bind(&change)
            .fetch_one(&env.pool)
            .await
            .unwrap();
    assert_eq!(
        (code.as_str(), detail.as_str()),
        ("LEANIX_GRAPHQL_ERROR", "Invalid value for field 'maturity'")
    );
    let again = env
        .service
        .try_again(env.ws, serde_json::from_value(json!(change)).unwrap())
        .await
        .unwrap();
    assert_ne!(again, approval, "a new card");
    assert_eq!(env.count("SELECT COUNT(*) FROM leanix_changes").await, 2);
    let page = env.service.changes(env.ws, None).await.unwrap();
    assert_eq!(page.items.len(), 2);
    assert_eq!(page.items[1].state, ChangeState::Refused);
}

// The program check and the API's own errors.
#[tokio::test]
async fn start_refuses_another_program_and_the_api_refuses_unknown_changes() {
    let env = Env::connected().await;
    let refused =
        ordin_leanix_service::LeanixService::start(ordin_leanix_service::LeanixServiceDeps {
            adapter: env.adapter.clone(),
            approvals: env.approvals.clone(),
            journal: env.journal.clone(),
            registry: env.registry.clone(),
            program: ProgramProfile::PersonalServer,
            agent_names: env.names.clone(),
        })
        .await
        .err()
        .unwrap();
    assert_eq!(
        refused,
        LeanixServiceError::Internal {
            code: "LXS_PROGRAM_UNSUPPORTED"
        }
    );
    let none = env
        .service
        .try_again(env.ws, ordin_leanix_service::LeanixChangeId::new())
        .await
        .unwrap_err();
    assert_eq!(none.code(), "LXS_CHANGE_NOT_FOUND");
    assert_eq!(
        env.service
            .changes(env.ws, Some("!!".into()))
            .await
            .unwrap_err()
            .code(),
        "SRV_BAD_CURSOR"
    );
    let bad = env
        .service
        .connect("http://xx-1.leanix.net/AcmeWs/".into())
        .await
        .unwrap_err();
    assert_eq!(bad.code(), "LEANIX_ADDRESS_INVALID");
    assert!(
        *env.registry.changed.lock().unwrap() >= 1,
        "connect announced the tools"
    );
}

// workspace_removed deletes the workspace's grants and changes.
#[tokio::test]
async fn workspace_removed_deletes_grants_and_changes() {
    let env = Env::connected().await;
    env.agent_with(LeanixAccess::ReadAndChange).await;
    copy_stub(&env).await;
    env.call(ToolCaller::Ordin, "leanix_copy_report", copy_args(true))
        .await
        .unwrap();
    env.service.workspace_removed(env.ws).await.unwrap();
    assert_eq!(env.count("SELECT COUNT(*) FROM leanix_changes").await, 0);
    assert!(env.service.access(env.ws).await.unwrap().is_empty());
}
