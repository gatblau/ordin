//! `GET /v1/events` and the journal fan-out (RemoteApi.md Internal Logic 9): one stream per pairing,
//! catch-up from `Last-Event-ID`, `reset` when the journal no longer keeps that point, a heartbeat
//! every 20 s without a frame, and a bounded queue per stream that ends a lagging stream.

use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::response::sse::Event;
use ordin_journal::{EventSink, JournalError, JournalEvent};
use ordin_service_api::{encode_for_transport, EventEnvelope, ServiceApiVersion, ServiceEvent};
use ordin_types::time::Timestamp;
use ordin_types::{BackendId, DesktopPairingId, TeamId};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::{lock, Inner};

/// A frame is sent at least this often; otherwise a `: heartbeat` comment (2D-4).
pub(crate) const HEARTBEAT: Duration = Duration::from_secs(20);
/// Live frames queued per stream before it is ended as lagging (Internal Logic 9.8).
const QUEUE_FRAMES: usize = 1_024;
/// Events read per catch-up page (Internal Logic 9.3).
const PAGE: u32 = 1_000;
/// `last_sequence_sent` is written this often while it changes (Internal Logic 9.7).
const PERSIST_EVERY: Duration = Duration::from_secs(5);
/// Kinds that belong to a desktop's own screens and are never sent (Internal Logic 9.4).
const DESKTOP_LOCAL: &[&str] = &[
    "server_state_changed",
    "brand_changed",
    "setup_progress",
    "sign_in_changed",
];

/// One encoded event: a journal record (`id:` = its sequence) or, on a team-profile server, a
/// team revision (`id:` = `<team_id>:<revision>`, RAPI-TS-2).
#[derive(Debug, Clone)]
pub(crate) struct Frame {
    seq: u64,
    kind: String,
    json: String,
    team: Option<(TeamId, i64)>,
}

impl Frame {
    /// A `team_revision` frame; it moves no journal sequence.
    #[cfg_attr(not(feature = "team-profile"), allow(dead_code))]
    pub(crate) fn team(team: TeamId, revision: i64, json: String) -> Frame {
        Frame {
            seq: 0,
            kind: "team_revision".to_owned(),
            json,
            team: Some((team, revision)),
        }
    }

    pub(crate) fn id(&self) -> String {
        match self.team {
            Some((team, revision)) => format!("{team}:{revision}"),
            None => self.seq.to_string(),
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn json(&self) -> &str {
        &self.json
    }

    fn event(&self) -> Event {
        Event::default()
            .id(self.id())
            .event(&self.kind)
            .data(&self.json)
    }
}

/// An open stream as the fan-out sees it.
struct Open {
    id: u64,
    queue: mpsc::Sender<Frame>,
    end: CancellationToken,
}

/// The open streams, one per pairing.
#[derive(Default)]
pub(crate) struct Streams {
    open: Mutex<HashMap<DesktopPairingId, Open>>,
    next: AtomicU64,
}

impl Streams {
    /// Registers a stream for `pairing`, ending its older one first (ADR-096 item 3).
    fn register(
        &self,
        pairing: DesktopPairingId,
    ) -> (u64, mpsc::Receiver<Frame>, CancellationToken) {
        let (queue, frames) = mpsc::channel(QUEUE_FRAMES);
        let end = CancellationToken::new();
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let older = lock(&self.open).insert(
            pairing,
            Open {
                id,
                queue,
                end: end.clone(),
            },
        );
        if let Some(older) = older {
            older.end.cancel();
        }
        (id, frames, end)
    }

    /// Removes the stream `id` of `pairing` when it is still the registered one.
    fn remove(&self, pairing: DesktopPairingId, id: u64) {
        let mut open = lock(&self.open);
        if open.get(&pairing).is_some_and(|o| o.id == id) {
            open.remove(&pairing);
        }
    }

    /// Ends the stream of every pairing `keep` refuses (Internal Logic 9.6).
    pub(crate) fn end_unless(&self, keep: impl Fn(&DesktopPairingId) -> bool) {
        lock(&self.open).retain(|pairing, open| {
            let kept = keep(pairing);
            if !kept {
                open.end.cancel();
            }
            kept
        });
    }

    /// Ends every open stream: stop, a re-bind, or a lagging subscription.
    pub(crate) fn end_all(&self) {
        self.end_unless(|_| false);
    }

    /// Pushes a frame to every open stream; a full queue ends that stream (Internal Logic 9.8).
    fn push(&self, frame: &Frame) {
        self.push_where(frame, |_| true);
    }

    /// Pushes a frame to the open streams of the pairings `to` accepts; a full queue ends that stream.
    pub(crate) fn push_where(&self, frame: &Frame, to: impl Fn(&DesktopPairingId) -> bool) {
        lock(&self.open).retain(|pairing, open| {
            if !to(pairing) {
                return true;
            }
            match open.queue.try_send(frame.clone()) {
            Ok(()) => true,
            Err(mpsc::error::TrySendError::Full(_)) => {
                tracing::info!(target: "ordin::remote_api", desktop_pairing_id = %pairing, "rapi.stream_lagging");
                open.end.cancel();
                false
            }
            Err(mpsc::error::TrySendError::Closed(_)) => false,
            }
        });
    }
}

/// Encodes a journal record as its SSE frame; `None` for a desktop-local kind or a record that cannot
/// be sent (logged `rapi.event_dropped`).
fn encode(backend: BackendId, event: &JournalEvent) -> Option<Frame> {
    if DESKTOP_LOCAL.contains(&event.kind.as_str()) {
        return None;
    }
    let encoded = EventEnvelope::new(
        backend,
        event.seq,
        event.at,
        &event.kind,
        event.data.clone(),
    )
    .and_then(|envelope| encode_for_transport(&envelope));
    match encoded {
        Ok(transport) => Some(Frame {
            seq: transport.seq,
            kind: transport.kind.as_str().to_owned(),
            json: transport.json,
            team: None,
        }),
        Err(error) => {
            tracing::warn!(target: "ordin::remote_api", seq = event.seq, kind = %event.kind, code = error.code, "rapi.event_dropped");
            None
        }
    }
}

/// The `reset` frame with `id:` = `seq`.
fn reset(backend: BackendId, seq: u64) -> Option<Frame> {
    let envelope = EventEnvelope {
        api_version: ServiceApiVersion::CURRENT,
        backend,
        seq,
        at: Timestamp::now(),
        event: ServiceEvent::Reset,
    };
    encode_for_transport(&envelope).ok().map(|t| Frame {
        seq,
        kind: t.kind.as_str().to_owned(),
        json: t.json,
        team: None,
    })
}

/// The Remote API's one subscription to the Journal (Internal Logic 9.8).
pub(crate) struct FanOut {
    pub(crate) backend: BackendId,
    pub(crate) streams: Arc<Streams>,
}

#[async_trait::async_trait]
impl EventSink for FanOut {
    fn name(&self) -> &'static str {
        crate::MODULE
    }

    async fn deliver(&self, event: &JournalEvent) {
        if let Some(frame) = encode(self.backend, event) {
            self.streams.push(&frame);
        }
    }

    async fn lagged(&self, _next_seq: u64) {
        // Every stream can catch up by reconnecting with its `Last-Event-ID`.
        tracing::info!(target: "ordin::remote_api", "rapi.stream_lagging");
        self.streams.end_all();
    }
}

/// `Last-Event-ID`: an integer ≥ 1, otherwise absent (Internal Logic 9.2).
pub(crate) fn last_event_id(header: Option<&str>) -> Option<u64> {
    header
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|seq| *seq >= 1)
}

/// Where a stream starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Resume {
    /// No usable `Last-Event-ID`: `reset` first.
    Fresh,
    /// A journal sequence.
    Seq(u64),
    /// A team revision `<team_id>:<revision>` (RAPI-TS-2), team-profile builds only.
    #[cfg_attr(not(feature = "team-profile"), allow(dead_code))]
    Team(TeamId, i64),
}

/// `Last-Event-ID` read as a journal sequence or, with the `team-profile` switch, a team revision.
pub(crate) fn resume_point(header: Option<&str>) -> Resume {
    if let Some(seq) = last_event_id(header) {
        return Resume::Seq(seq);
    }
    #[cfg(feature = "team-profile")]
    if let Some((team, revision)) = header.and_then(crate::teams::team_point) {
        return Resume::Team(team, revision);
    }
    Resume::Fresh
}

/// What one stream needs to run.
struct Run {
    inner: Arc<Inner>,
    pairing: DesktopPairingId,
    out: mpsc::Sender<Result<Event, Infallible>>,
    sent: u64,
    /// The last team revision written per team (RAPI-TS-2).
    team_sent: HashMap<TeamId, i64>,
    frames: u64,
    persisted: u64,
}

impl Run {
    /// Writes a frame; `false` when the desktop has gone.
    async fn write(&mut self, frame: &Frame) -> bool {
        if self.out.send(Ok(frame.event())).await.is_err() {
            return false;
        }
        match frame.team {
            Some((team, revision)) => {
                self.team_sent.insert(team, revision);
            }
            None => self.sent = frame.seq,
        }
        self.frames += 1;
        true
    }

    /// Already written: a journal frame at or below `sent`, a team frame at or below its team's mark.
    fn already_sent(&self, frame: &Frame) -> bool {
        match frame.team {
            Some((team, revision)) => self.team_sent.get(&team).is_some_and(|r| *r >= revision),
            None => frame.seq <= self.sent,
        }
    }

    async fn persist(&mut self) {
        if self.sent != self.persisted {
            self.inner
                .store_sequence_sent(self.pairing, self.sent)
                .await;
            self.persisted = self.sent;
        }
    }
}

impl Inner {
    /// Opens the stream of a checked pairing (Internal Logic 9.1–9.3); the returned receiver feeds the
    /// response body.
    // spec: ordin-desktop/components/RemoteApi#SVC_RESUME_TOO_OLD
    pub(crate) fn open_stream(
        self: &Arc<Inner>,
        pairing: DesktopPairingId,
        resume: Resume,
    ) -> mpsc::Receiver<Result<Event, Infallible>> {
        let (out, body) = mpsc::channel(16);
        let (id, frames, end) = self.streams.register(pairing);
        let inner = Arc::clone(self);
        tokio::spawn(async move {
            let mut run = Run {
                inner: Arc::clone(&inner),
                pairing,
                out,
                sent: 0,
                team_sent: HashMap::new(),
                frames: 0,
                persisted: 0,
            };
            #[cfg(feature = "team-profile")]
            let resume = if inner.first_since_restore(pairing).await {
                Resume::Fresh
            } else {
                resume
            };
            run.inner.connected(pairing).await;
            // A `<team_id>:<revision>` point carries no journal sequence: the journal part starts at
            // its head without a `reset`, and only the named team is caught up (other teams by
            // `team_sync.pull`).
            // spec: ordin-desktop/components/RemoteApi#RAPI-WR-2
            let (after, first, team) = match resume {
                Resume::Fresh => (inner.journal.last_seq(), true, None),
                Resume::Seq(seq) => (seq, false, None),
                Resume::Team(team, revision) => {
                    (inner.journal.last_seq(), false, Some((team, revision)))
                }
            };
            let reset_sent = inner
                .stream(&mut run, frames, &end, after, first, team)
                .await;
            run.persist().await;
            inner.streams.remove(pairing, id);
            tracing::info!(
                target: "ordin::remote_api",
                desktop_pairing_id = %pairing,
                after,
                reset = reset_sent,
                frames = run.frames,
                "rapi.stream"
            );
        });
        body
    }

    /// Catch-up, then live frames and heartbeats until the stream ends. Returns whether a `reset` was
    /// sent.
    async fn stream(
        &self,
        run: &mut Run,
        mut frames: mpsc::Receiver<Frame>,
        end: &CancellationToken,
        after: u64,
        first: bool,
        team: Option<(TeamId, i64)>,
    ) -> bool {
        tracing::info!(target: "ordin::remote_api", desktop_pairing_id = %run.pairing, after, reset = first, frames = 0u64, "rapi.stream");
        let mut reset_sent = false;
        if first {
            let Some(frame) = reset(self.backend, after) else {
                return false;
            };
            if !run.write(&frame).await {
                return true;
            }
            reset_sent = true;
        } else {
            match self.catch_up(run, after).await {
                CatchUp::Done => {}
                CatchUp::Gone => return false,
                CatchUp::Reset => reset_sent = true,
                CatchUp::Lost => return false,
            }
        }
        #[cfg(feature = "team-profile")]
        if let Some((team, revision)) = team {
            for frame in self.team_catch_up(run.pairing, team, revision).await {
                if !run.write(&frame).await {
                    return reset_sent;
                }
            }
        }
        #[cfg(not(feature = "team-profile"))]
        let _ = team;
        let mut persist = tokio::time::interval(PERSIST_EVERY);
        persist.tick().await;
        let heartbeat = tokio::time::sleep(HEARTBEAT);
        tokio::pin!(heartbeat);
        loop {
            tokio::select! {
                () = end.cancelled() => return reset_sent,
                () = run.out.closed() => return reset_sent,
                _ = persist.tick() => run.persist().await,
                () = &mut heartbeat => {
                    if run.out.send(Ok(Event::default().comment("heartbeat"))).await.is_err() {
                        return reset_sent;
                    }
                    heartbeat.as_mut().reset(tokio::time::Instant::now() + HEARTBEAT);
                }
                frame = frames.recv() => {
                    let Some(frame) = frame else { return reset_sent };
                    // Already written during catch-up.
                    if run.already_sent(&frame) {
                        continue;
                    }
                    if !run.write(&frame).await {
                        return reset_sent;
                    }
                    heartbeat.as_mut().reset(tokio::time::Instant::now() + HEARTBEAT);
                }
            }
        }
    }

    /// Internal Logic 9.3: pages of `events_since` until the journal's head; live frames wait in the
    /// stream's queue meanwhile.
    async fn catch_up(&self, run: &mut Run, after: u64) -> CatchUp {
        let mut from = after;
        loop {
            let page = match self.journal.events_since(from, PAGE).await {
                Ok(page) => page,
                Err(JournalError::ResumeTooOld { .. } | JournalError::SeqAhead { .. }) => {
                    tracing::info!(target: "ordin::remote_api", desktop_pairing_id = %run.pairing, code = "SVC_RESUME_TOO_OLD", "rapi.stream");
                    let head = self.journal.last_seq();
                    let Some(frame) = reset(self.backend, head) else {
                        return CatchUp::Lost;
                    };
                    return if run.write(&frame).await {
                        CatchUp::Reset
                    } else {
                        CatchUp::Gone
                    };
                }
                Err(_) => {
                    tracing::warn!(target: "ordin::remote_api", desktop_pairing_id = %run.pairing, "rapi.stream_lost");
                    return CatchUp::Lost;
                }
            };
            let Some(last) = page.last().map(|e| e.seq) else {
                return CatchUp::Done;
            };
            for event in &page {
                if let Some(frame) = encode(self.backend, event) {
                    if !run.write(&frame).await {
                        return CatchUp::Gone;
                    }
                }
            }
            // A desktop-local record still moves the point the next page starts from.
            run.sent = run.sent.max(last);
            from = last;
        }
    }

    /// `last_connected_at = now` (Internal Logic 9.7).
    async fn connected(&self, pairing: DesktopPairingId) {
        let _ = self
            .store
            .set_last_connected(pairing, Timestamp::now())
            .await;
    }

    /// `last_sequence_sent` (Internal Logic 9.7); a failure is logged and the stream goes on.
    async fn store_sequence_sent(&self, pairing: DesktopPairingId, seq: u64) {
        let seq = i64::try_from(seq).unwrap_or(i64::MAX);
        if self
            .store
            .set_last_sequence_sent(pairing, seq)
            .await
            .is_err()
        {
            tracing::warn!(target: "ordin::remote_api", desktop_pairing_id = %pairing, code = "RAPI_DATASTORE", "rapi.stream");
        }
    }
}

enum CatchUp {
    Done,
    Reset,
    /// The desktop closed the connection.
    Gone,
    /// The journal failed.
    Lost,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_event_id_is_an_integer_of_at_least_one() {
        assert_eq!(last_event_id(Some("48212")), Some(48212));
        assert_eq!(last_event_id(Some(" 7 ")), Some(7));
        for bad in [None, Some("0"), Some("-3"), Some("T1:3"), Some("")] {
            assert_eq!(last_event_id(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_new_stream_ends_the_older_one_of_the_same_pairing() {
        let streams = Streams::default();
        let pairing = DesktopPairingId::new();
        let (first, _a, first_end) = streams.register(pairing);
        let (second, _b, second_end) = streams.register(pairing);
        assert!(first_end.is_cancelled());
        assert!(!second_end.is_cancelled());
        streams.remove(pairing, first);
        assert!(
            lock(&streams.open).contains_key(&pairing),
            "the newer stays"
        );
        streams.remove(pairing, second);
        assert!(lock(&streams.open).is_empty());
    }

    #[test]
    fn a_full_queue_ends_its_stream_only() {
        let streams = Streams::default();
        let slow = DesktopPairingId::new();
        let fast = DesktopPairingId::new();
        let (_, _slow_frames, slow_end) = streams.register(slow);
        let (_, mut fast_frames, fast_end) = streams.register(fast);
        for seq in 1..=QUEUE_FRAMES as u64 + 1 {
            let frame = Frame {
                seq,
                kind: "k".into(),
                json: "{}".into(),
                team: None,
            };
            streams.push(&frame);
            while fast_frames.try_recv().is_ok() {}
        }
        assert!(slow_end.is_cancelled());
        assert!(!fast_end.is_cancelled());
    }
}
