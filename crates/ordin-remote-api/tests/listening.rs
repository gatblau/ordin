//! `serve`, `configure_listening` and `listening` (RemoteApi.md *Error Table* rows of start-up and
//! listening, and their Gherkin scenarios), with a real Journal and a signed organisation profile
//! served on loopback.

mod support;

use std::net::IpAddr;
use std::time::Duration;

use ordin_journal::{PruneParticipant, PruneRequest};
use ordin_remote_api::{RemoteApiError, Serving};
use ordin_types::time::Timestamp;
use serde_json::json;
use support::*;

fn public() -> IpAddr {
    "203.0.113.7".parse().unwrap()
}

// Scenario: Edge case — the profile forbids listening
#[tokio::test]
async fn edge_case_the_profile_forbids_listening() {
    let server = Server::build(Some(json!({ "listening_allowed": false })), 10).await;
    server
        .listening_row("127.0.0.1", server.port, "2026-12-23T10:00:00.000Z")
        .await;
    let outcome = server.api.serve(server.cancel.clone()).await;
    assert_eq!(outcome, Ok(Serving::Off));
    assert!(
        !accepts(server.port, Duration::from_millis(300)).await,
        "no port is opened"
    );
}

// Scenario: Error path — setup listen while the profile forbids it
#[tokio::test]
async fn error_path_setup_listen_while_the_profile_forbids_it() {
    let server = Server::build(Some(json!({ "listening_allowed": false })), 10).await;
    let refused = server
        .api
        .configure_listening(Some(settings(loopback(), server.port)))
        .await;
    assert_eq!(refused, Err(RemoteApiError::ListeningForbidden));
    assert_eq!(server.api.listening().await, Ok(None));
}

// Scenario: Error path — a public listen address
#[tokio::test]
async fn error_path_a_public_listen_address_at_start() {
    let server = Server::build(None, 10).await;
    *server.secrets.key.lock().unwrap() = Some(key_pem());
    server
        .listening_row("203.0.113.7", 8443, "2026-12-23T10:00:00.000Z")
        .await;
    assert_eq!(
        server.api.serve(server.cancel.clone()).await,
        Err(RemoteApiError::AddressNotPrivate)
    );
}

// Scenario: Error path — setup listen with a public address
#[tokio::test]
async fn error_path_setup_listen_with_a_public_address() {
    let server = Server::build(None, 10).await;
    assert_eq!(
        server
            .api
            .configure_listening(Some(settings(public(), 8443)))
            .await,
        Err(RemoteApiError::AddressNotPrivate)
    );
    assert_eq!(server.api.listening().await, Ok(None));
    assert!(
        server.secrets.key.lock().unwrap().is_none(),
        "nothing is stored"
    );
}

#[tokio::test]
async fn error_path_setup_listen_with_a_port_below_1025() {
    let server = Server::build(None, 10).await;
    assert_eq!(
        server
            .api
            .configure_listening(Some(settings(loopback(), 1024)))
            .await,
        Err(RemoteApiError::PortInvalid)
    );
}

#[tokio::test]
async fn error_path_unreadable_certificate_or_key() {
    let server = Server::build(None, 10).await;
    let mut bad = settings(loopback(), server.port);
    bad.certificate_chain_pem = "not a certificate".to_owned();
    assert_eq!(
        server.api.configure_listening(Some(bad)).await,
        Err(RemoteApiError::TlsMaterialInvalid)
    );
    let mut bad = settings(loopback(), server.port);
    bad.key_pem = zeroize::Zeroizing::new("not a key".to_owned());
    assert_eq!(
        server.api.configure_listening(Some(bad)).await,
        Err(RemoteApiError::TlsMaterialInvalid)
    );
}

#[tokio::test]
async fn error_path_a_key_missing_from_the_secret_store_at_start() {
    let server = Server::build(None, 10).await;
    server
        .api
        .configure_listening(Some(settings(loopback(), server.port)))
        .await
        .unwrap();
    *server.secrets.key.lock().unwrap() = None;
    assert_eq!(
        server.api.serve(server.cancel.clone()).await,
        Err(RemoteApiError::TlsMaterialInvalid)
    );
}

#[tokio::test]
async fn error_path_client_certificates_required_with_no_authority_in_the_chain() {
    let server = Server::build(
        Some(json!({ "client_certificate_required": true, "client_certificate_name": "ordin" })),
        10,
    )
    .await;
    assert_eq!(
        server
            .api
            .configure_listening(Some(settings(loopback(), server.port)))
            .await,
        Err(RemoteApiError::TlsMaterialInvalid)
    );
}

#[tokio::test]
async fn error_path_the_secret_store_cannot_store_the_key() {
    let server = Server::build(None, 10).await;
    *server.secrets.fail.lock().unwrap() = true;
    assert_eq!(
        server
            .api
            .configure_listening(Some(settings(loopback(), server.port)))
            .await,
        Err(RemoteApiError::SecretStore)
    );
    assert_eq!(
        server.api.listening().await,
        Ok(None),
        "no row names a key that is not there"
    );
}

#[tokio::test]
async fn error_path_the_port_is_already_in_use() {
    let server = Server::build(None, 10).await;
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port();
    server
        .api
        .configure_listening(Some(settings(loopback(), port)))
        .await
        .unwrap();
    let outcome = server.api.serve(server.cancel.clone()).await;
    assert_eq!(outcome, Err(RemoteApiError::BindFailed));
    assert!(ordin_types::CodedError::retryable(
        &RemoteApiError::BindFailed
    ));
}

#[tokio::test]
async fn with_no_settings_serve_opens_no_port_and_stops_on_cancel() {
    let mut server = Server::build(None, 10).await;
    server.serve();
    assert!(!accepts(server.port, Duration::from_millis(300)).await);
    server.cancel.cancel();
    let outcome = server.serving.take().unwrap().await.unwrap();
    assert_eq!(outcome, Ok(Serving::Stopped));
}

// Scenario: Happy path — setup listen re-binds a running server
#[tokio::test]
async fn happy_path_setup_listen_re_binds_a_running_server() {
    let server = Server::start().await;
    let old = server.port;
    let new = free_port();
    server
        .api
        .configure_listening(Some(settings(loopback(), new)))
        .await
        .expect("re-bind");
    assert!(
        accepts(new, Duration::from_secs(1)).await,
        "the new port accepts within 1 s"
    );
    assert!(
        !accepts(old, Duration::from_millis(300)).await,
        "the old port no longer accepts"
    );
    assert_eq!(
        server.secrets.key.lock().unwrap().as_deref(),
        Some(key_pem().as_str())
    );
    let summary = server.api.listening().await.unwrap().expect("settings");
    assert_eq!(summary.port, new);
    assert_eq!(summary.fingerprint.0, fingerprint());
    let changed = server.entries("remote_api_listening_changed").await;
    assert_eq!(changed.len(), 2);
    assert_eq!(changed[1]["port"], new);
    assert!(
        !changed[1].to_string().contains("PRIVATE KEY"),
        "no key material"
    );
}

// Scenario: Edge case — switching listening off
#[tokio::test]
async fn edge_case_switching_listening_off() {
    let server = Server::start().await;
    server.api.configure_listening(None).await.expect("off");
    assert!(
        !accepts(server.port, Duration::from_millis(300)).await,
        "no port is open"
    );
    assert_eq!(server.api.listening().await, Ok(None));
    assert!(
        server.secrets.key.lock().unwrap().is_none(),
        "the key is removed"
    );
    let changed = server.entries("remote_api_listening_changed").await;
    assert_eq!(changed.last().unwrap(), &json!({ "off": true }));
}

#[tokio::test]
async fn a_pairing_line_is_offered_only_when_listening_is_set() {
    let server = Server::build(None, 10).await;
    let offer = server.api.start_pairing().await.unwrap();
    assert!(offer.pairing_line.is_none());
    assert_eq!(offer.code.len(), 9, "ABCD-EFGH");
    server
        .api
        .configure_listening(Some(settings(loopback(), server.port)))
        .await
        .unwrap();
    let offer = server.api.start_pairing().await.unwrap();
    let line = offer.pairing_line.unwrap();
    assert_eq!(
        line,
        format!(
            "ordin-pair:1:127.0.0.1:{}:{}:{}",
            server.port,
            fingerprint(),
            offer.code.replace('-', "")
        )
    );
}

// Scenario: Edge case — history pruning removes old ended pairings only
#[tokio::test]
async fn edge_case_history_pruning_removes_old_ended_pairings_only() {
    let server = Server::build(None, 10).await;
    let ended = ordin_types::DesktopPairingId::new().to_string();
    let paired = ordin_types::DesktopPairingId::new().to_string();
    let zeros = "0".repeat(64);
    match &server.store {
        Datastore::Sqlite(pool) => {
            sqlx::query(
                "INSERT INTO desktop_pairings (id, computer_name, desktop_key_hash, code_expires_at, paired_at, last_connected_at, state) \
                 VALUES (?1, 'Old laptop', ?3, '2026-08-01T00:00:00.000Z', '2026-08-01T00:00:00.000Z', '2026-08-25T00:00:00.000Z', 'ended'), \
                        (?2, 'Asha''s laptop', ?3, '2026-06-06T00:00:00.000Z', '2026-06-06T00:00:00.000Z', NULL, 'paired')",
            )
            .bind(&ended)
            .bind(&paired)
            .bind(&zeros)
            .execute(pool)
            .await
            .unwrap();
        }
        Datastore::Postgres(pool) => {
            sqlx::query(
                "INSERT INTO remote_api.desktop_pairings (id, computer_name, desktop_key_hash, code_expires_at, paired_at, last_connected_at, state) \
                 VALUES ($1::uuid, 'Old laptop', $3, '2026-08-01T00:00:00.000Z', '2026-08-01T00:00:00.000Z', '2026-08-25T00:00:00.000Z', 'ended'), \
                        ($2::uuid, 'Asha''s laptop', $3, '2026-06-06T00:00:00.000Z', '2026-06-06T00:00:00.000Z', NULL, 'paired')",
            )
            .bind(&ended)
            .bind(&paired)
            .bind(&zeros)
            .execute(pool)
            .await
            .unwrap();
        }
    }
    let cutoff = ordin_types::time::parse_rfc3339_ms_utc("2026-09-24T00:00:00.000Z").unwrap();
    let removed = server
        .api
        .prune(
            server.journal.datastore(),
            &PruneRequest {
                cutoff: Timestamp(cutoff),
                runs_in_progress: vec![],
            },
        )
        .await
        .expect("prune");
    assert_eq!(removed, 1);
    let left: Vec<(String,)> = match &server.store {
        Datastore::Sqlite(pool) => sqlx::query_as("SELECT id FROM desktop_pairings")
            .fetch_all(pool)
            .await
            .unwrap(),
        Datastore::Postgres(pool) => {
            sqlx::query_as("SELECT id::text FROM remote_api.desktop_pairings")
                .fetch_all(pool)
                .await
                .unwrap()
        }
    };
    assert_eq!(left, vec![(paired,)]);
    assert_eq!(PruneParticipant::module(&server.api), "remote_api");
}
