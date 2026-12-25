//! `end_pairing_in` inside a member-removal transaction on PostgreSQL (RemoteApi.md RAPI-PG-4 and the
//! RAPI-PG Gherkin "Error path — the removal transaction fails halfway"; TeamServer.md TS-PG-2).
//!
//! The member side is the Team Server's own migrations 1 and 2 (TS-PG-1), read from its source files:
//! `team_core.memberships` refers to `remote_api.desktop_pairings` with `ON DELETE RESTRICT`. The
//! Team Server crate is a later build phase, so this suite reads the files instead of depending on it.

mod support;

use std::time::{Duration, Instant};

use ordin_remote_api::RemoteApiError;
use ordin_types::domain::server::PairingState;
use ordin_types::DesktopPairingId;
use serde_json::json;
use support::*;

const TEAM_SERVER_V1: &str = include_str!("../../ordin-team-server/src/sql/postgres_v1.sql");
const TEAM_SERVER_V2: &str = include_str!("../../ordin-team-server/src/sql/postgres_v2.sql");

/// A paired desktop P1 that is a member of team T1 only.
async fn member_of_one_team(server: &Server) -> (String, DesktopPairingId, uuid::Uuid) {
    let pool = server.postgres().expect("the PostgreSQL run");
    sqlx::raw_sql(TEAM_SERVER_V1).execute(pool).await.unwrap();
    sqlx::raw_sql(TEAM_SERVER_V2).execute(pool).await.unwrap();
    let key = server.paired_key().await;
    let pairing = server.api.list_pairings().await.unwrap()[0].desktop_pairing_id;
    let team = uuid::Uuid::now_v7();
    sqlx::query("INSERT INTO team_core.teams (team_id, name, created_at) VALUES ($1, 'T1', now())")
        .bind(team)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO team_core.memberships (team_id, desktop_pairing_id, role, joined_at) \
         VALUES ($1, $2, 'member', now())",
    )
    .bind(team)
    .bind(pairing.0)
    .execute(pool)
    .await
    .unwrap();
    (key, pairing, team)
}

async fn command_status(server: &Server, key: &str) -> u16 {
    let url = server.url("/v1/approval/list_pending");
    let body = envelope("approval.list_pending", server.backend(), json!({}));
    post(&url, Some(key), body).await.0
}

/// The removal steps of TS-PG-2 (2) to (4) inside `tx`.
async fn remove_in(
    server: &Server,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    team: uuid::Uuid,
    pairing: DesktopPairingId,
) {
    let deleted = sqlx::query(
        "DELETE FROM team_core.memberships WHERE team_id = $1 AND desktop_pairing_id = $2",
    )
    .bind(team)
    .bind(pairing.0)
    .execute(&mut **tx)
    .await
    .unwrap()
    .rows_affected();
    assert_eq!(deleted, 1);
    let (left,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM team_core.memberships WHERE desktop_pairing_id = $1")
            .bind(pairing.0)
            .fetch_one(&mut **tx)
            .await
            .unwrap();
    assert_eq!(left, 0);
    server.api.end_pairing_in(tx, pairing).await.unwrap();
}

async fn state_of(server: &Server, pairing: DesktopPairingId) -> PairingState {
    server
        .api
        .list_pairings()
        .await
        .unwrap()
        .into_iter()
        .find(|p| p.desktop_pairing_id == pairing)
        .unwrap()
        .state
}

// Scenario: Error path — the removal transaction fails halfway
#[tokio::test]
async fn error_path_a_removal_that_fails_before_commit_keeps_the_member_and_the_pairing() {
    let server = Server::start().await;
    let (key, pairing, team) = member_of_one_team(&server).await;
    let pool = server.postgres().unwrap();
    let mut tx = pool.begin().await.unwrap();
    remove_in(&server, &mut tx, team, pairing).await;
    // The failure before commit: the transaction is dropped, so it rolls back.
    drop(tx);

    let (members,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM team_core.memberships WHERE team_id = $1 AND desktop_pairing_id = $2",
    )
    .bind(team)
    .bind(pairing.0)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(members, 1, "the membership of T1 is still there");
    assert_eq!(state_of(&server, pairing).await, PairingState::Paired);
    // Past one key-cache reload, the desktop is still answered.
    tokio::time::sleep(Duration::from_millis(2_500)).await;
    assert_eq!(command_status(&server, &key).await, 200);
}

// Scenario (TS-PG): Happy path — removing a member's only membership ends the pairing
#[tokio::test]
async fn happy_path_a_committed_removal_ends_the_pairing_and_refuses_the_key_within_two_seconds() {
    let server = Server::start().await;
    let (key, pairing, team) = member_of_one_team(&server).await;
    assert_eq!(command_status(&server, &key).await, 200);
    let pool = server.postgres().unwrap();
    let mut tx = pool.begin().await.unwrap();
    remove_in(&server, &mut tx, team, pairing).await;
    tx.commit().await.unwrap();

    assert_eq!(state_of(&server, pairing).await, PairingState::Ended);
    let deadline = Instant::now() + Duration::from_millis(2_500);
    loop {
        if command_status(&server, &key).await == 401 {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the key was still accepted 2 s after the removal"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test]
async fn a_pending_pairing_ended_in_a_transaction_loses_its_code() {
    let server = Server::start().await;
    let code = server.code().await;
    let pairing = server.api.list_pairings().await.unwrap()[0].desktop_pairing_id;
    let pool = server.postgres().expect("the PostgreSQL run");
    let mut tx = pool.begin().await.unwrap();
    server.api.end_pairing_in(&mut tx, pairing).await.unwrap();
    tx.commit().await.unwrap();
    let (codes,): (i64,) = sqlx::query_as("SELECT count(*) FROM remote_api.desktop_pairing_codes")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(codes, 0);
    let (status, _) = server.pair_raw(&code, COMPUTER).await;
    assert_eq!(status, 403, "the code no longer pairs");
}

#[tokio::test]
async fn an_ended_pairing_is_left_as_it_is_and_an_unknown_one_is_desk_unknown() {
    let server = Server::start().await;
    server.paired_key().await;
    let pairing = server.api.list_pairings().await.unwrap()[0].desktop_pairing_id;
    server.api.end_pairing(pairing).await.unwrap();
    let pool = server.postgres().expect("the PostgreSQL run");

    let mut tx = pool.begin().await.unwrap();
    server.api.end_pairing_in(&mut tx, pairing).await.unwrap();
    let unknown = server
        .api
        .end_pairing_in(&mut tx, DesktopPairingId::new())
        .await
        .unwrap_err();
    assert!(matches!(unknown, RemoteApiError::UnknownPairing));
    assert_eq!(ordin_types::CodedError::code(&unknown), "DESK_UNKNOWN");
    tx.commit().await.unwrap();
    assert_eq!(state_of(&server, pairing).await, PairingState::Ended);
}

/// TS-PG-1: pruning never deletes a pairing a membership refers to; if it meets one, the prune
/// transaction fails with `RAPI_DATASTORE` and keeps every row.
#[tokio::test]
async fn pruning_an_ended_pairing_a_membership_still_refers_to_keeps_every_row() {
    use ordin_journal::{PruneParticipant as _, PruneRequest};
    let server = Server::start().await;
    let (_key, pairing, _team) = member_of_one_team(&server).await;
    // A defect only could end a pairing that is still a member; written directly here.
    let pool = server.postgres().unwrap();
    sqlx::query(
        "UPDATE remote_api.desktop_pairings SET state = 'ended', \
         last_connected_at = '2026-01-01T00:00:00Z' WHERE id = $1",
    )
    .bind(pairing.0)
    .execute(pool)
    .await
    .unwrap();
    let cutoff = ordin_types::time::parse_rfc3339_ms_utc("2026-09-24T00:00:00.000Z").unwrap();
    let refused = server
        .api
        .prune(
            server.journal.datastore(),
            &PruneRequest {
                cutoff: ordin_types::time::Timestamp(cutoff),
                runs_in_progress: vec![],
            },
        )
        .await
        .unwrap_err();
    assert_eq!(refused.code, "RAPI_DATASTORE");
    assert_eq!(server.api.list_pairings().await.unwrap().len(), 1);
}
