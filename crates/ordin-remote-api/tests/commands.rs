//! Commands from a paired desktop against a real `serve` over a real Journal and Approval Service
//! (RemoteApi.md Internal Logic 8, the command and approval rows of the *Error Table*, and the
//! Gherkin scenarios of commands, approvals, the resent change command and the ADR-111 amendment).

mod support;

use std::time::{Duration, Instant};

use ordin_approval::{ApprovalRequest, PressOrigin};
use ordin_service_api::commands::ConnectServer;
use ordin_types::wire::approval::{
    AffectedItem, ApprovalAsker, ApprovalCard, CardRef, RejectStyle,
};
use ordin_types::wire::rules::ActionProposal;
use ordin_types::{RunId, WorkspaceId};
use serde_json::{json, Value};
use support::*;

fn code_of(body: &Value) -> &str {
    body["error"]["code"].as_str().unwrap_or_default()
}

fn request() -> ApprovalRequest {
    let affects = vec![AffectedItem::Record {
        label: "3 commits on main".to_owned(),
    }];
    ApprovalRequest {
        workspace_id: WorkspaceId::new(),
        asked_by: ApprovalAsker::Run {
            run_id: RunId::new(),
        },
        question: "Push 3 commits to acme/supplier-portal?".to_owned(),
        verb: "Push".to_owned(),
        where_line: "acme/supplier-portal, branch main".to_owned(),
        affects: affects.clone(),
        changes: "The three commits become visible to everyone who can open the repository."
            .to_owned(),
        content: None,
        reject_style: RejectStyle::Reject,
        show_details: false,
        proposal: ActionProposal {
            action: "Push to GitHub".to_owned(),
            destination: "acme/supplier-portal, branch main".to_owned(),
            affects,
            consequence:
                "The three commits become visible to everyone who can open the repository."
                    .to_owned(),
        },
        asker: None,
        leaves_company: false,
        for_task: false,
    }
}

async fn open_card(server: &Server) -> ApprovalCard {
    server
        .approvals
        .request(request())
        .await
        .expect("an open card")
}

fn decide_envelope(server: &Server, card_ref: &CardRef, request_id: &str) -> String {
    json!({
        "api_version": { "major": 1, "minor": 0 },
        "request_id": request_id,
        "command": "approval.decide",
        "backend": server.backend(),
        "input": { "card_ref": card_ref, "decision": "approve" },
    })
    .to_string()
}

fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

// Scenario: Happy path — a command from a paired desktop
#[tokio::test]
async fn a_command_round_trip_carries_the_version_header() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let response = client()
        .post(server.url("/v1/runs/stop"))
        .header("authorization", format!("Bearer {key}"))
        .body(envelope(
            "runs.stop",
            server.backend(),
            json!({ "run_id": RunId::new() }),
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(response.headers()["ordin-api-version"], "1.0");
    let status = response.status().as_u16();
    let body: Value = response.json().await.unwrap();
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["kind"], "ok");
    let calls = server.mock.calls.lock().unwrap().clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, "runs_stop");
    assert_eq!(calls[0].computer_name.as_deref(), Some(COMPUTER));
}

// Scenario: Happy path — an approval press is checked by the Approval Service
#[tokio::test]
async fn an_approval_press_is_checked_by_the_approval_service() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let card = open_card(&server).await;
    let (status, body) = post(
        &server.url("/v1/approval/decide"),
        Some(&key),
        decide_envelope(&server, &card.buttons.approve, &new_id()),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["kind"], "ok", "{body}");
    assert_eq!(body["result"]["state"], "approved");
    assert_eq!(body["result"]["decided_on"], COMPUTER);
    assert!(
        server.mock.calls.lock().unwrap().is_empty(),
        "the ServiceApi's approval_decide is not used"
    );
}

// Scenario: Error path — the card was decided in Telegram first (approval.decide is single use)
#[tokio::test]
async fn a_card_decided_elsewhere_first_is_refused_as_a_domain_refusal() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let card = open_card(&server).await;
    server
        .approvals
        .decide(
            ordin_service_api::commands::approval::ApprovalPress {
                card_ref: card.buttons.approve.clone(),
                decision: ordin_types::wire::approval::PressDecision::Approve,
            },
            PressOrigin::PairedChat {
                channel: ordin_approval::ChatChannel::Telegram,
            },
        )
        .await
        .expect("decided in Telegram");
    let (status, body) = post(
        &server.url("/v1/approval/decide"),
        Some(&key),
        decide_envelope(&server, &card.buttons.approve, &new_id()),
    )
    .await;
    assert_eq!(status, 200, "a domain refusal: {body}");
    assert_eq!(body["kind"], "error");
    assert_eq!(code_of(&body), "APPR_CARD_ALREADY_DECIDED");
}

#[tokio::test]
async fn a_second_press_with_a_new_request_id_is_refused() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let card = open_card(&server).await;
    let url = server.url("/v1/approval/decide");
    let (_, first) = post(
        &url,
        Some(&key),
        decide_envelope(&server, &card.buttons.approve, &new_id()),
    )
    .await;
    assert_eq!(first["kind"], "ok", "{first}");
    let (status, second) = post(
        &url,
        Some(&key),
        decide_envelope(&server, &card.buttons.approve, &new_id()),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(code_of(&second), "APPR_CARD_ALREADY_DECIDED");
}

// Scenario: Edge case — a resent change command
#[tokio::test]
async fn a_resent_change_command_is_answered_from_the_cache() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let card = open_card(&server).await;
    let url = server.url("/v1/approval/decide");
    let id = new_id();
    let body = decide_envelope(&server, &card.buttons.approve, &id);
    let (status, first) = post(&url, Some(&key), body.clone()).await;
    assert_eq!(
        (status, first["kind"].as_str()),
        (200, Some("ok")),
        "{first}"
    );
    let (status, again) = post(&url, Some(&key), body).await;
    assert_eq!(status, 200);
    assert_eq!(
        again, first,
        "the stored reply, not APPR_CARD_ALREADY_DECIDED"
    );
}

#[tokio::test]
async fn concurrent_resends_dispatch_once() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let url = server.url("/v1/runs/stop");
    let id = new_id();
    let body = json!({
        "api_version": { "major": 1, "minor": 0 },
        "request_id": id,
        "command": "runs.stop",
        "backend": server.backend(),
        "input": { "run_id": RunId::new() },
    })
    .to_string();
    let replies =
        futures::future::join_all((0..5).map(|_| post(&url, Some(&key), body.clone()))).await;
    for (status, reply) in &replies {
        assert_eq!(*status, 200, "{reply}");
        assert_eq!(reply["request_id"], id.as_str());
    }
    assert_eq!(
        server.mock.calls.lock().unwrap().len(),
        1,
        "dispatched once"
    );
}

#[tokio::test]
async fn a_read_command_is_not_replayed() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let url = server.url("/v1/approval/list_pending");
    let body = envelope("approval.list_pending", server.backend(), json!({}));
    assert_eq!(post(&url, Some(&key), body.clone()).await.0, 200);
    assert_eq!(post(&url, Some(&key), body).await.0, 200);
    assert_eq!(server.mock.calls.lock().unwrap().len(), 2);
}

// Error Table: command rate above the pairing's bucket
#[tokio::test]
async fn a_command_rate_above_the_bucket_is_refused() {
    let server = Server::start_rate(2).await;
    let key = server.paired_key().await;
    let url = server.url("/v1/approval/list_pending");
    let body = envelope("approval.list_pending", server.backend(), json!({}));
    for i in 0..4 {
        let (status, reply) = post(&url, Some(&key), body.clone()).await;
        assert_eq!(
            status, 200,
            "within the burst of twice the rate, {i}: {reply}"
        );
    }
    let (status, reply) = post(&url, Some(&key), body.clone()).await;
    assert_eq!(status, 429, "{reply}");
    assert_eq!(code_of(&reply), "SVC_RATE_LIMITED");
    assert_eq!(reply["request_id"], Value::Null);
    assert_eq!(reply["error"]["action"], json!("try_again"));
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(
        post(&url, Some(&key), body).await.0,
        200,
        "the bucket refills"
    );
}

// Scenario (ADR-111): A new memory command passes through the command handler
#[tokio::test]
async fn a_memory_command_passes_through_the_handler() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let Some(meta) = ordin_service_api::command("memory.things") else {
        panic!("memory.things is in the catalogue");
    };
    assert_eq!(meta.rest_path, "/v1/memory/things");
    let (status, reply) = post(
        &server.url("/v1/memory/things"),
        Some(&key),
        envelope(
            "memory.things",
            server.backend(),
            json!({ "workspace_id": WorkspaceId::new() }),
        ),
    )
    .await;
    assert_eq!(status, 200, "{reply}");
    assert_eq!(reply["kind"], "ok", "the handler's result: {reply}");
    let calls = server.mock.calls.lock().unwrap().clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, "memory_things");
}

// Scenario: Error — a scope id on the personal profile: the module's own error object, unchanged.
// spec: ordin-desktop/components/RemoteApi#RAPI-WR-8
#[tokio::test]
async fn a_modules_refusal_passes_through_unchanged() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    server.mock.refuse.set("MEM_NOT_SUPPORTED").unwrap();
    let (status, reply) = post(
        &server.url("/v1/memory/things"),
        Some(&key),
        envelope(
            "memory.things",
            server.backend(),
            json!({ "scope_id": ordin_types::ScopeId::new() }),
        ),
    )
    .await;
    assert_eq!(status, 200, "{reply}");
    assert_eq!(
        reply["error"],
        json!({ "code": "MEM_NOT_SUPPORTED", "message": "The module's sentence." })
    );
}

// Scenarios: a command of a group this build does not answer, and of one it does.
#[tokio::test]
async fn only_the_groups_of_this_build_are_answered() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    server.mock.only_groups.set(&["approval"]).unwrap();
    let ask = |command: &'static str, path: &'static str, input| {
        let (url, body) = (server.url(path), envelope(command, server.backend(), input));
        let key = &key;
        async move { post(&url, Some(key), body).await }
    };
    let (status, reply) = ask("workspaces.list", "/v1/workspaces/list", json!({})).await;
    assert_eq!(status, 404, "{reply}");
    assert_eq!(code_of(&reply), "SVC_NOT_IN_THIS_VERSION");
    assert!(server.mock.calls.lock().unwrap().is_empty());
    let (status, reply) = ask(
        "approval.list_pending",
        "/v1/approval/list_pending",
        json!({}),
    )
    .await;
    assert_eq!(status, 200, "{reply}");
    assert_eq!(reply["result"]["items"], json!([]));
    assert_eq!(
        server.mock.calls.lock().unwrap()[0].method,
        "approval_list_pending"
    );
}

#[tokio::test]
async fn an_envelope_for_another_path_is_refused_by_the_service_api() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let (status, reply) = post(
        &server.url("/v1/runs/stop"),
        Some(&key),
        envelope("approval.list_pending", server.backend(), json!({})),
    )
    .await;
    assert_eq!(status, 404, "{reply}");
    assert_eq!(code_of(&reply), "SVC_COMMAND_UNKNOWN");
    assert!(
        server.mock.calls.lock().unwrap().is_empty(),
        "no module is called"
    );
}

// Behavioural: the real connector sends a change command and a resend returns the same reply.
#[tokio::test]
async fn the_connector_sends_a_change_command() {
    let server = Server::start().await;
    let desktop = Desktop::new().await;
    let offer = server.api.start_pairing().await.unwrap();
    desktop
        .connector
        .connect(ConnectServer::PairingLine {
            line: offer.pairing_line.unwrap(),
        })
        .await
        .unwrap();
    let card = open_card(&server).await;
    let meta = ordin_service_api::command("approval.decide").unwrap();
    let body = decide_envelope(&server, &card.buttons.approve, &new_id());
    let reply = desktop
        .connector
        .send_command(
            server.backend(),
            meta,
            body.into(),
            Instant::now() + Duration::from_secs(10),
        )
        .await
        .expect("the command answers");
    let reply: Value = serde_json::from_slice(&reply).unwrap();
    assert_eq!(reply["result"]["decided_on"], COMPUTER, "{reply}");
}
