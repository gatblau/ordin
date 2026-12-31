//! `GET /v1/events` against a real `serve` over a real Journal (RemoteApi.md Internal Logic 9, the
//! event rows of the *Error Table*, and the Gherkin scenarios of the event stream), read both as raw
//! SSE and through the real desktop `ServerConnector`.

mod support;

use std::time::{Duration, Instant};

use ordin_server_connector::ServerEvent;
use ordin_service_api::commands::ConnectServer;
use ordin_service_api::ServiceEvent;
use ordin_types::WorkspaceId;
use serde_json::{json, Value};
use support::*;
use tokio_util::sync::CancellationToken;

/// One SSE frame: `None` fields are absent lines; `comment` holds a `:` line's text.
#[derive(Debug, Clone, Default)]
struct Frame {
    id: Option<String>,
    event: Option<String>,
    data: Option<String>,
    comment: Option<String>,
}

impl Frame {
    fn seq(&self) -> u64 {
        self.id
            .as_deref()
            .and_then(|s| s.parse().ok())
            .expect("a numeric id")
    }
}

/// An open event stream read frame by frame.
struct Stream {
    response: reqwest::Response,
    buffer: String,
}

impl Stream {
    async fn open(server: &Server, key: &str, last_event_id: Option<u64>) -> Stream {
        Stream::open_with(&client(), server, key, last_event_id).await
    }

    async fn open_with(
        client: &reqwest::Client,
        server: &Server,
        key: &str,
        last_event_id: Option<u64>,
    ) -> Stream {
        let mut request = client
            .get(server.url("/v1/events"))
            .header("authorization", format!("Bearer {key}"))
            .header("accept", "text/event-stream");
        if let Some(id) = last_event_id {
            request = request.header("last-event-id", id.to_string());
        }
        let response = request.send().await.expect("open the stream");
        assert_eq!(response.status().as_u16(), 200);
        assert_eq!(response.headers()["ordin-api-version"], "1.0");
        assert!(response.headers()["content-type"]
            .to_str()
            .unwrap()
            .starts_with("text/event-stream"));
        Stream {
            response,
            buffer: String::new(),
        }
    }

    /// The next frame within `within`; `None` when the stream ended or the time passed.
    async fn next(&mut self, within: Duration) -> Option<Frame> {
        let until = tokio::time::Instant::now() + within;
        loop {
            if let Some(at) = self.buffer.find("\n\n") {
                let block: String = self.buffer.drain(..at + 2).collect();
                let mut frame = Frame::default();
                for line in block.lines() {
                    if let Some(text) = line.strip_prefix(':') {
                        frame.comment = Some(text.trim().to_owned());
                    } else if let Some((name, value)) = line.split_once(':') {
                        let value = value.strip_prefix(' ').unwrap_or(value).to_owned();
                        match name {
                            "id" => frame.id = Some(value),
                            "event" => frame.event = Some(value),
                            "data" => frame.data = Some(value),
                            _ => {}
                        }
                    }
                }
                return Some(frame);
            }
            match tokio::time::timeout_at(until, self.response.chunk()).await {
                Ok(Ok(Some(bytes))) => self.buffer.push_str(&String::from_utf8_lossy(&bytes)),
                _ => return None,
            }
        }
    }

    /// The next frame that is not a comment.
    async fn next_event(&mut self, within: Duration) -> Option<Frame> {
        let until = Instant::now() + within;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            let frame = self.next(left).await?;
            if frame.comment.is_none() {
                return Some(frame);
            }
        }
    }
}

const WAIT: Duration = Duration::from_secs(5);

async fn append(server: &Server) -> u64 {
    server
        .journal
        .append_event(
            "workspace_changed",
            json!({ "workspace_id": WorkspaceId::new() }),
        )
        .await
        .expect("append an event")
        .seq
}

// Scenario: Edge case — a first stream with no Last-Event-ID
#[tokio::test]
async fn a_first_stream_begins_with_reset_and_follows_live() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    append(&server).await;
    let head = server.journal.last_seq();
    let mut stream = Stream::open(&server, &key, None).await;
    let first = stream.next_event(WAIT).await.expect("a first frame");
    assert_eq!(first.event.as_deref(), Some("reset"));
    assert_eq!(first.seq(), head);
    let data: Value = serde_json::from_str(first.data.as_deref().unwrap()).unwrap();
    assert_eq!(data["backend"], json!(server.backend()));
    let seq = append(&server).await;
    let live = stream.next_event(WAIT).await.expect("a live frame");
    assert_eq!(live.seq(), seq);
    assert_eq!(live.event.as_deref(), Some("workspace_changed"));
}

// Scenario: Happy path — resuming the event stream (the frame part)
#[tokio::test]
async fn resuming_sends_what_followed_the_last_event_then_live() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let first = append(&server).await;
    let second = append(&server).await;
    let third = append(&server).await;
    let mut stream = Stream::open(&server, &key, Some(first)).await;
    for expected in [second, third] {
        let frame = stream.next_event(WAIT).await.expect("a catch-up frame");
        assert_eq!(frame.seq(), expected);
        assert_eq!(
            frame.event.as_deref(),
            Some("workspace_changed"),
            "the event line is the kind"
        );
        let data: Value = serde_json::from_str(frame.data.as_deref().unwrap()).unwrap();
        assert_eq!(data["seq"], expected);
        assert_eq!(data["kind"], "workspace_changed");
    }
    let fourth = append(&server).await;
    assert_eq!(stream.next_event(WAIT).await.unwrap().seq(), fourth);
}

#[tokio::test]
async fn desktop_local_kinds_are_never_sent() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let mut stream = Stream::open(&server, &key, None).await;
    stream.next_event(WAIT).await.expect("reset");
    server
        .journal
        .append_event(
            "server_state_changed",
            json!({ "server_connection_id": uuid::Uuid::now_v7(), "state": "connected" }),
        )
        .await
        .expect("append a desktop-local event");
    let after = append(&server).await;
    let frame = stream.next_event(WAIT).await.unwrap();
    assert_eq!(frame.seq(), after, "the desktop-local record was skipped");
}

// Scenario: Edge case — resuming from before the last compaction
#[tokio::test]
async fn a_last_event_id_older_than_the_journal_keeps_gets_reset() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let first = append(&server).await;
    append(&server).await;
    let head = append(&server).await;
    match &server.store {
        Datastore::Sqlite(pool) => {
            sqlx::query("DELETE FROM journal_events WHERE seq < ?1")
                .bind(head as i64)
                .execute(pool)
                .await
                .unwrap();
        }
        Datastore::Postgres(pool) => {
            sqlx::query("DELETE FROM journal_events WHERE seq < $1")
                .bind(head as i64)
                .execute(pool)
                .await
                .unwrap();
        }
    }
    let mut stream = Stream::open(&server, &key, Some(first)).await;
    let frame = stream.next_event(WAIT).await.unwrap();
    assert_eq!(frame.event.as_deref(), Some("reset"));
    assert_eq!(frame.seq(), head, "the id is the head sequence number");
    let live = append(&server).await;
    assert_eq!(
        stream.next_event(WAIT).await.unwrap().seq(),
        live,
        "then live"
    );
}

#[tokio::test]
async fn a_last_event_id_ahead_of_the_journal_gets_reset() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let head = append(&server).await;
    let mut stream = Stream::open(&server, &key, Some(head + 100)).await;
    let frame = stream.next_event(WAIT).await.unwrap();
    assert_eq!(frame.event.as_deref(), Some("reset"));
    assert_eq!(frame.seq(), head);
}

// After a restore the journal counts again over sequences a desktop has seen, so its first stream
// begins with `reset` however good its `Last-Event-ID` looks, and only its first.
#[cfg(feature = "team-profile")]
#[tokio::test]
async fn the_first_stream_after_a_restore_begins_with_reset() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let seen = append(&server).await;
    append(&server).await;
    let mut before = Stream::open(&server, &key, Some(seen)).await;
    let frame = before.next_event(WAIT).await.unwrap();
    assert_eq!(frame.seq(), seen + 1, "resumed, no reset");
    drop(before);

    tokio::time::sleep(Duration::from_millis(5)).await;
    server.api.restored_at(ordin_types::time::Timestamp::now());
    tokio::time::sleep(Duration::from_millis(5)).await;
    let mut first = Stream::open(&server, &key, Some(seen)).await;
    let frame = first.next_event(WAIT).await.unwrap();
    assert_eq!(frame.event.as_deref(), Some("reset"));
    drop(first);
    let mut second = Stream::open(&server, &key, Some(seen)).await;
    let frame = second.next_event(WAIT).await.unwrap();
    assert_eq!(frame.seq(), seen + 1, "told once");
}

// Scenario: Happy path — resuming the event stream (the heartbeat part)
#[tokio::test]
async fn a_heartbeat_follows_twenty_seconds_without_a_frame() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let mut stream = Stream::open(&server, &key, None).await;
    stream.next_event(WAIT).await.expect("reset");
    let started = Instant::now();
    let beat = stream
        .next(Duration::from_secs(25))
        .await
        .expect("a heartbeat within 25 s");
    assert_eq!(beat.comment.as_deref(), Some("heartbeat"));
    assert!(
        started.elapsed() >= Duration::from_secs(19),
        "{:?}",
        started.elapsed()
    );
}

// Scenario: Happy path — ending a pairing closes the stream
#[tokio::test]
async fn ending_a_pairing_closes_its_stream_within_two_seconds() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let mut stream = Stream::open(&server, &key, None).await;
    stream.next_event(WAIT).await.expect("reset");
    let id = server.api.list_pairings().await.unwrap()[0].desktop_pairing_id;
    let started = Instant::now();
    server.api.end_pairing(id).await.unwrap();
    assert!(
        stream.next(Duration::from_secs(3)).await.is_none(),
        "the stream ended"
    );
    assert!(started.elapsed() < Duration::from_secs(2));
    let response = client()
        .get(server.url("/v1/events"))
        .header("authorization", format!("Bearer {key}"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 401);
}

#[tokio::test]
async fn a_new_stream_of_the_same_pairing_ends_the_older_one() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let mut older = Stream::open(&server, &key, None).await;
    older.next_event(WAIT).await.expect("reset");
    let mut newer = Stream::open(&server, &key, None).await;
    newer.next_event(WAIT).await.expect("reset");
    assert!(
        older.next(Duration::from_secs(3)).await.is_none(),
        "the older stream ended"
    );
    let seq = append(&server).await;
    assert_eq!(newer.next_event(WAIT).await.unwrap().seq(), seq);
}

#[tokio::test]
async fn the_last_sequence_sent_and_the_connection_time_are_kept() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    let mut stream = Stream::open(&server, &key, None).await;
    stream.next_event(WAIT).await.expect("reset");
    let seq = append(&server).await;
    stream.next_event(WAIT).await.unwrap();
    drop(stream);
    let until = Instant::now() + Duration::from_secs(8);
    loop {
        let (sent, connected): (i64, Option<String>) = server
            .one_row(
                "SELECT last_sequence_sent, last_connected_at FROM desktop_pairings WHERE state = 'paired'",
                "SELECT last_sequence_sent, last_connected_at::text FROM remote_api.desktop_pairings WHERE state = 'paired'",
            )
            .await;
        if sent == seq as i64 {
            assert!(connected.is_some());
            break;
        }
        assert!(
            Instant::now() < until,
            "last_sequence_sent is {sent}, not {seq}"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test]
async fn a_wrong_key_opens_no_stream() {
    let server = Server::start().await;
    server.paired_key().await;
    let response = client()
        .get(server.url("/v1/events"))
        .header(
            "authorization",
            "Bearer AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE",
        )
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 401);
    let body: Value = response.json().await.unwrap();
    assert_eq!(body["error"]["code"], "SVC_UNAUTHENTICATED");
}

// Internal Logic 9.8: a lagging stream is ended and the desktop catches up on reconnect, losing nothing.
#[tokio::test]
async fn a_lagging_stream_is_ended_and_resumes_without_a_gap() {
    let server = Server::start().await;
    let key = server.paired_key().await;
    // A small HTTP/2 window, so a desktop that stops reading holds back the server quickly.
    let slow = reqwest::Client::builder()
        .danger_accept_invalid_certs(true)
        .http2_initial_stream_window_size(65_535)
        .http2_initial_connection_window_size(65_535)
        .build()
        .unwrap();
    let mut stream = Stream::open_with(&slow, &server, &key, None).await;
    let start = stream.next_event(WAIT).await.expect("reset").seq();
    let mut head = start;
    for _ in 0..4_000 {
        head = append(&server).await;
    }
    let mut seen = start;
    while let Some(frame) = stream.next_event(WAIT).await {
        assert_eq!(frame.seq(), seen + 1, "frames are contiguous");
        seen = frame.seq();
    }
    assert!(
        seen < head,
        "the stream was ended as lagging before the head ({seen} of {head})"
    );
    let mut resumed = Stream::open(&server, &key, Some(seen)).await;
    while seen < head {
        let frame = resumed
            .next_event(WAIT)
            .await
            .expect("the catch-up continues");
        assert_eq!(frame.seq(), seen + 1, "no event lost");
        seen = frame.seq();
    }
}

// Behavioural check: an event appended to the Journal reaches the connected connector in under 1 s.
#[tokio::test]
async fn an_event_reaches_the_connected_connector_within_a_second() {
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
    let (events, mut received) = tokio::sync::mpsc::channel(64);
    let cancel = CancellationToken::new();
    let _stop = cancel.clone().drop_guard();
    desktop
        .connector
        .start(events, cancel.clone())
        .await
        .unwrap();
    let first = tokio::time::timeout(WAIT, received.recv())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(first, ServerEvent::Reset { .. }), "{first:?}");
    let started = Instant::now();
    let seq = append(&server).await;
    let event = tokio::time::timeout(Duration::from_secs(1), received.recv())
        .await
        .expect("within 1 s")
        .unwrap();
    let ServerEvent::Event { backend, envelope } = event else {
        panic!("an event, not {event:?}");
    };
    assert!(started.elapsed() < Duration::from_secs(1));
    assert_eq!(backend, server.backend());
    assert_eq!(envelope.seq, seq);
    assert!(matches!(
        envelope.event,
        ServiceEvent::WorkspaceChanged { .. }
    ));
}
