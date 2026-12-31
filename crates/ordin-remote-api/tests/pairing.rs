//! Pairing and keys against a real `serve` on loopback over TLS 1.3 (RemoteApi.md *Error Table* rows
//! of pairing and keys, the Gherkin scenarios of pairing, and RAPI-TS-4), with the real desktop
//! `ServerConnector` as the client where the desktop's side is part of the scenario.

mod support;

use std::time::{Duration, Instant};

use ordin_remote_api::RemoteApiError;
use ordin_service_api::commands::ConnectServer;
use ordin_types::domain::server::PairingState;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use support::*;

fn code_of(body: &Value) -> &str {
    body["error"]["code"].as_str().unwrap_or_default()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

// Scenario: Happy path — pairing a desktop with a code
#[tokio::test]
async fn happy_path_pairing_a_desktop_with_a_code() {
    let server = Server::start().await;
    let code = server.code().await;
    let (status, body) = server.pair_raw(&code, COMPUTER).await;
    assert_eq!(status, 200, "{body}");
    let result = &body["result"];
    let key = result["desktop_key"].as_str().unwrap();
    assert_eq!(key.len(), 43);
    assert_eq!(result["backend"], json!(server.backend()));
    assert_eq!(result["server_name"], SERVER_NAME);

    let key_bytes = base64_decode(key);
    let (state, hash, name): (String, String, String) = server
        .one_row(
            "SELECT state, desktop_key_hash, computer_name FROM desktop_pairings",
            "SELECT state, desktop_key_hash::text, computer_name FROM remote_api.desktop_pairings",
        )
        .await;
    assert_eq!(state, "paired");
    assert_eq!(name, COMPUTER);
    assert_eq!(
        hash,
        hex(&Sha256::digest(&key_bytes)),
        "only the key's SHA-256 is kept"
    );
    let (codes,): (i64,) = server
        .one_row(
            "SELECT count(*) FROM desktop_pairing_codes",
            "SELECT count(*) FROM remote_api.desktop_pairing_codes",
        )
        .await;
    assert_eq!(codes, 0, "the code row is gone");
    let paired = server.entries("remote_api_desktop_paired").await;
    assert_eq!(paired.len(), 1);
    assert!(
        !paired[0].to_string().contains(key),
        "no key in the journal"
    );
}

fn base64_decode(text: &str) -> Vec<u8> {
    ordin_types::encoding::b64url_decode_exact(text, 32, "TEST").unwrap()
}

// Scenario: Error path — an expired code
#[tokio::test]
async fn error_path_an_expired_code() {
    let server = Server::start().await;
    let code = server.code().await;
    server
        .exec(
            "UPDATE desktop_pairings SET code_expires_at = '2026-01-10T10:12:00.000Z'",
            "UPDATE remote_api.desktop_pairings SET code_expires_at = '2026-01-10T10:12:00.000Z'",
        )
        .await;
    let (status, body) = server.pair_raw(&code, COMPUTER).await;
    assert_eq!(status, 403);
    assert_eq!(code_of(&body), "DESK_CODE_EXPIRED");
    assert_eq!(
        body["error"]["message"], "Sentence for DESK_CODE_INVALID.",
        "the same sentence as a wrong code"
    );
}

// Scenario: Error path — five wrong codes stop pairing
#[tokio::test]
async fn error_path_five_wrong_codes_stop_pairing() {
    let server = Server::start().await;
    let right = server.code().await;
    let wrong = if right.starts_with('A') {
        "BBBBBBBB"
    } else {
        "AAAAAAAA"
    };
    for attempt in 1..=5 {
        let (status, body) = server.pair_raw(wrong, COMPUTER).await;
        assert_eq!(status, 403, "attempt {attempt}");
        assert_eq!(code_of(&body), "DESK_CODE_INVALID", "attempt {attempt}");
    }
    let (status, body) = server.pair_raw(&right, COMPUTER).await;
    assert_eq!(status, 403);
    assert_eq!(code_of(&body), "DESK_PAIRING_STOPPED");
    assert_eq!(body["error"]["message"], "Sentence for DESK_CODE_INVALID.");

    // A new start from the setup command lifts the stop.
    let fresh = server.code().await;
    let (status, body) = server.pair_raw(&fresh, COMPUTER).await;
    assert_eq!(status, 200, "{body}");
}

#[tokio::test]
async fn error_path_a_malformed_code_is_a_wrong_code() {
    let server = Server::start().await;
    let (status, body) = server.pair_raw("XX", COMPUTER).await;
    assert_eq!(status, 403);
    assert_eq!(code_of(&body), "DESK_CODE_INVALID");
}

#[tokio::test]
async fn error_path_a_malformed_pairing_body() {
    let server = Server::start().await;
    for body in [
        "not json".to_owned(),
        json!({ "api_version": { "major": 1, "minor": 0 }, "code": "K7QM2XPA" }).to_string(),
        json!({ "api_version": { "major": 1, "minor": 0 }, "code": "K7QM2XPA",
                "computer_name": "x", "extra": 1 })
        .to_string(),
    ] {
        let (status, reply) = post(&server.url("/v1/pairing"), None, body.clone()).await;
        assert_eq!(status, 422, "{body}");
        assert_eq!(code_of(&reply), "SVC_INPUT_INVALID", "{body}");
    }
}

#[tokio::test]
async fn error_path_a_pairing_from_an_unusable_version() {
    let server = Server::start().await;
    let code = server.code().await;
    let body = json!({ "api_version": { "major": 2, "minor": 0 }, "code": code, "computer_name": COMPUTER });
    let (status, reply) = post(&server.url("/v1/pairing"), None, body.to_string()).await;
    assert_eq!(status, 409);
    assert_eq!(code_of(&reply), "SVC_VERSION_UNSUPPORTED");
}

#[tokio::test]
async fn error_path_a_computer_name_empty_or_too_long() {
    let server = Server::start().await;
    let code = server.code().await;
    for name in ["   ".to_owned(), "x".repeat(64)] {
        let (status, body) = server.pair_raw(&code, &name).await;
        assert_eq!(status, 422, "{name:?}");
        assert_eq!(code_of(&body), "DESK_NAME_INVALID");
    }
    // 63 characters after trimming are accepted.
    let (status, body) = server
        .pair_raw(&code, &format!(" {} ", "y".repeat(63)))
        .await;
    assert_eq!(status, 200, "{body}");
}

#[tokio::test]
async fn error_path_too_many_paired_desktops() {
    let server = Server::start_with(None, 1).await;
    server.paired_key().await;
    let code = server.code().await;
    let (status, body) = server.pair_raw(&code, "Second laptop").await;
    assert_eq!(status, 403);
    assert_eq!(code_of(&body), "DESK_TOO_MANY");
}

#[tokio::test]
async fn error_path_a_pairing_body_over_four_kibibytes() {
    let server = Server::start().await;
    let body = json!({ "api_version": { "major": 1, "minor": 0 }, "code": "K7QM2XPA",
                       "computer_name": "x".repeat(5000) });
    let (status, reply) = post(&server.url("/v1/pairing"), None, body.to_string()).await;
    assert_eq!(status, 422);
    assert_eq!(code_of(&reply), "SVC_BODY_TOO_LARGE");
}

// Scenario: Error path — a browser request
#[tokio::test]
async fn error_path_a_browser_request() {
    let server = Server::start().await;
    let response = client()
        .post(server.url("/v1/runs/list"))
        .header("origin", "https://example.invalid")
        .body("{}")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 403);
    assert!(response
        .headers()
        .get("access-control-allow-origin")
        .is_none());
    assert_eq!(response.headers()["ordin-api-version"], "1.0");
    let body: Value = response.json().await.unwrap();
    assert_eq!(code_of(&body), "SRV_REFUSED");
}

#[tokio::test]
async fn error_path_an_unknown_path_and_a_wrong_method() {
    let server = Server::start().await;
    let (status, body) = post(&server.url("/v2/anything"), None, "{}".to_owned()).await;
    assert_eq!(status, 404);
    assert_eq!(code_of(&body), "SRV_NO_ROUTE");
    let response = client()
        .get(server.url("/v1/pairing"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 405);
    assert_eq!(response.headers()["ordin-api-version"], "1.0");
    assert_eq!(response.headers()["cache-control"], "no-store");
    let body: Value = response.json().await.unwrap();
    assert_eq!(code_of(&body), "SRV_METHOD_NOT_ALLOWED");
}

// Scenario: Error path — a wrong key
#[tokio::test]
async fn error_path_a_wrong_key() {
    let server = Server::start().await;
    server.paired_key().await;
    let envelope = envelope("runs.list", server.backend(), json!({}));
    for key in [
        Some("AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE"),
        Some("short"),
        None,
    ] {
        let (status, body) = post(&server.url("/v1/runs/list"), key, envelope.clone()).await;
        assert_eq!(status, 401, "{key:?}");
        assert_eq!(code_of(&body), "SVC_UNAUTHENTICATED");
        assert_eq!(body["request_id"], Value::Null);
    }
}

// Scenario: Error path — ten failed key checks lock the address (RAPI-TS-4: lock-out unchanged)
#[tokio::test]
async fn error_path_ten_failed_key_checks_lock_the_address() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let envelope = envelope("approval.list_pending", server.backend(), json!({}));
    let url = server.url("/v1/approval/list_pending");
    for attempt in 1..=10 {
        let (status, _) = post(
            &url,
            Some("AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE"),
            envelope.clone(),
        )
        .await;
        assert_eq!(status, 401, "attempt {attempt}");
    }
    let (status, body) = post(&url, Some(&key), envelope.clone()).await;
    assert_eq!(status, 429, "refused even with the right key");
    assert_eq!(code_of(&body), "DESK_ADDRESS_LOCKED");
    let locked = server.entries("remote_api_address_locked").await;
    assert_eq!(locked.len(), 1);
    assert_eq!(locked[0]["address"], "127.0.0.1");
    assert!(locked[0]["until"].is_string());
    assert!(!locked[0].to_string().contains(&key));
}

// Scenario: Happy path — a command from a paired desktop (through the real connector)
#[tokio::test]
async fn happy_path_a_command_from_a_paired_desktop() {
    let server = Server::start().await;
    let desktop = Desktop::new().await;
    let offer = server.api.start_pairing().await.unwrap();
    let line = offer
        .pairing_line
        .expect("a pairing line when listening is set");
    assert!(line.contains(&fingerprint()), "{line}");
    let view = desktop
        .connector
        .connect(ConnectServer::PairingLine { line })
        .await
        .expect("the connector pairs");
    assert_eq!(view.display_name, SERVER_NAME);
    assert_eq!(view.backend, Some(server.backend()));

    let meta = ordin_service_api::command("approval.list_pending").unwrap();
    let reply = desktop
        .connector
        .send_command(
            server.backend(),
            meta,
            envelope("approval.list_pending", server.backend(), json!({})).into(),
            Instant::now() + Duration::from_secs(10),
        )
        .await
        .expect("the command answers");
    let reply: Value = serde_json::from_slice(&reply).unwrap();
    assert_eq!(reply["kind"], "ok", "{reply}");
    let calls = server.mock.calls.lock().unwrap().clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, "approval_list_pending");
    assert_eq!(calls[0].computer_name.as_deref(), Some(COMPUTER));
}

// Scenario: Error path — a local-only command
#[tokio::test]
async fn error_path_a_local_only_command() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let body = envelope(
        "servers.connect",
        server.backend(),
        json!({ "pairing_line": { "line": "x" } }),
    );
    let (status, reply) = post(&server.url("/v1/servers/connect"), Some(&key), body).await;
    assert_eq!(status, 404, "{reply}");
    assert_eq!(code_of(&reply), "SVC_COMMAND_LOCAL_ONLY");
}

// Scenario: Happy path — ending a pairing (behavioural check: the next command is refused within 2 s)
#[tokio::test]
async fn ending_a_pairing_refuses_the_desktop_at_once() {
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
    let id = server
        .api
        .list_pairings()
        .await
        .unwrap()
        .into_iter()
        .find(|p| p.state == PairingState::Paired)
        .expect("a paired desktop")
        .desktop_pairing_id;
    server.api.end_pairing(id).await.expect("end the pairing");
    let started = Instant::now();
    let meta = ordin_service_api::command("approval.list_pending").unwrap();
    let refused = desktop
        .connector
        .send_command(
            server.backend(),
            meta,
            envelope("approval.list_pending", server.backend(), json!({})).into(),
            Instant::now() + Duration::from_secs(10),
        )
        .await;
    assert!(
        matches!(
            refused,
            Err(ordin_server_connector::ConnectorError::KeyRefused)
        ),
        "{refused:?}"
    );
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(server.entries("remote_api_desktop_unpaired").await.len(), 1);
    assert_eq!(
        server.api.end_pairing(id).await,
        Err(RemoteApiError::UnknownPairing)
    );
}

#[tokio::test]
async fn a_pairing_ended_by_another_process_is_refused_within_two_seconds() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let url = server.url("/v1/approval/list_pending");
    let body = envelope("approval.list_pending", server.backend(), json!({}));
    assert_eq!(post(&url, Some(&key), body.clone()).await.0, 200);
    server
        .exec(
            "UPDATE desktop_pairings SET state = 'ended'",
            "UPDATE remote_api.desktop_pairings SET state = 'ended'",
        )
        .await;
    tokio::time::sleep(Duration::from_millis(2_500)).await;
    let (status, reply) = post(&url, Some(&key), body).await;
    assert_eq!(status, 401, "{reply}");
}

#[tokio::test]
async fn the_desktop_ends_its_own_pairing() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let (status, body) = post(&server.url("/v1/pairing/end"), Some(&key), "{}".to_owned()).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body, json!({ "kind": "ok", "result": {} }));
    let (status, _) = post(&server.url("/v1/pairing/end"), Some(&key), "{}".to_owned()).await;
    assert_eq!(status, 401);
}

#[tokio::test]
async fn end_pairing_of_an_unknown_id() {
    let server = Server::build(None, 10).await;
    assert_eq!(
        server
            .api
            .end_pairing(ordin_types::DesktopPairingId::new())
            .await,
        Err(RemoteApiError::UnknownPairing)
    );
}
