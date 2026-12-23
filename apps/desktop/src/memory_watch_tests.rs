//! DSK-MW-1 to DSK-MW-8 over a fake sampler, stopper and event sink.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use super::*;

/// Process ids no test shares, so the process-wide labels do not collide.
static NEXT_PID: AtomicU32 = AtomicU32::new(3_900_000);

fn pid() -> u32 {
    NEXT_PID.fetch_add(10, Ordering::SeqCst)
}

#[derive(Clone, Default)]
struct Feed(Arc<Mutex<VecDeque<Reading>>>);

impl Sampler for Feed {
    fn read(&mut self) -> Option<Reading> {
        self.0.lock().unwrap().pop_front()
    }
}

struct FixedCounters;
impl Counters for FixedCounters {
    fn gather(&self) -> Value {
        json!({ "sessions_running": 2, "tasks_alive": 17, "log_events_60s": recent_events() })
    }
}

#[derive(Default)]
struct FakeStopper {
    runs: Mutex<Vec<RunId>>,
    ended: Mutex<Vec<u32>>,
    releases: AtomicU32,
}

#[async_trait::async_trait]
impl Stopper for FakeStopper {
    async fn stop_run(&self, run_id: RunId) -> Result<(), String> {
        self.runs.lock().unwrap().push(run_id);
        Ok(())
    }
    fn end_process(&self, pid: u32) -> bool {
        self.ended.lock().unwrap().push(pid);
        true
    }
    fn release_models(&self) -> bool {
        self.releases.fetch_add(1, Ordering::SeqCst);
        true
    }
}

#[derive(Default)]
struct Sink(Mutex<Vec<Value>>);
impl AlertSink for Sink {
    fn alert(&self, data: Value) {
        self.0.lock().unwrap().push(data);
    }
}

struct Rig {
    feed: Feed,
    stopper: Arc<FakeStopper>,
    sink: Arc<Sink>,
    watch: Watch,
    own: u32,
    dir: crate::test_support::TempDir,
}

fn rig() -> Rig {
    let feed = Feed::default();
    let stopper = Arc::new(FakeStopper::default());
    let sink = Arc::new(Sink::default());
    let dir = crate::test_support::TempDir::new("memory-watch");
    let mut watch = Watch::new(
        Rules::default(),
        Box::new(feed.clone()),
        Arc::new(FixedCounters),
        stopper.clone(),
        sink.clone(),
        Some(dir.path().to_owned()),
    );
    watch.forget_labels = false;
    Rig {
        feed,
        stopper,
        sink,
        watch,
        own: pid(),
        dir,
    }
}

fn mib(n: u64) -> u64 {
    n * MB
}

impl Rig {
    /// Ordin at `own_mb`, and each `(pid, parent, name, mb)`, on a computer of `physical_gib`.
    async fn read(&mut self, physical_gib: u64, own_mb: u64, others: &[(u32, u32, &str, u64)]) {
        let mut processes = vec![ProcessReading {
            pid: self.own,
            parent: 1,
            name: "Ordin".into(),
            bytes: mib(own_mb),
        }];
        processes.extend(others.iter().map(|(pid, parent, name, mb)| ProcessReading {
            pid: *pid,
            parent: *parent,
            name: (*name).into(),
            bytes: mib(*mb),
        }));
        self.feed.0.lock().unwrap().push_back(Reading {
            own_pid: self.own,
            physical_bytes: physical_gib * GIB,
            processes,
        });
        self.watch.step().await;
    }
}

/// Lines of `name` the test's subscriber captured.
fn lines(log: &Arc<Mutex<Vec<u8>>>, name: &str) -> Vec<Value> {
    String::from_utf8_lossy(&log.lock().unwrap())
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| v["fields"]["message"] == name || v["message"] == name || v["event"] == name)
        .collect()
}

#[derive(Clone)]
struct Capture(Arc<Mutex<Vec<u8>>>);
impl std::io::Write for Capture {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn capture() -> (Arc<Mutex<Vec<u8>>>, tracing::subscriber::DefaultGuard) {
    let log = Arc::new(Mutex::new(Vec::new()));
    let writer = Capture(log.clone());
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_writer(move || writer.clone())
        .with_max_level(tracing::Level::INFO)
        .finish();
    (log, tracing::subscriber::set_default(subscriber))
}

// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-1
#[tokio::test]
async fn quiet_while_normal() {
    let (log, _guard) = capture();
    let mut rig = rig();
    let child = pid();
    rig.read(16, 150, &[(child, rig.own, "node", 150)]).await;
    assert!(log.lock().unwrap().is_empty());
    assert!(rig.sink.0.lock().unwrap().is_empty());
    assert!(snapshot_files(rig.dir.path()).is_empty());
}

// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-3
// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-3a
// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-4
#[tokio::test]
async fn one_warning_at_three_gib_then_per_two_gib_step() {
    let (log, _guard) = capture();
    let mut rig = rig();
    let child = pid();
    // Totals 3.1, 3.5 and 4.2 GiB, with Ordin at 100 MB.
    for mb in [3075, 3484, 4201, 4400] {
        rig.read(64, 100, &[(child, rig.own, "node", mb)]).await;
    }
    let high = lines(&log, "memory.high");
    assert_eq!(high.len(), 2, "{high:?}");
    assert_eq!(high[0]["fields"]["level_mb"], 3072);
    assert_eq!(high[1]["fields"]["level_mb"], 4096);
    let processes: Value =
        serde_json::from_str(high[0]["fields"]["processes"].as_str().unwrap()).unwrap();
    assert_eq!(processes[0]["name"], "node");
    assert_eq!(processes[0]["mb"], 3075);
    let counters: Value =
        serde_json::from_str(high[0]["fields"]["counters"].as_str().unwrap()).unwrap();
    assert_eq!(counters["sessions_running"], 2);
    assert_eq!(counters["tasks_alive"], 17);
    // Below 3 GiB the levels are armed again.
    rig.read(64, 100, &[(child, rig.own, "node", 2460)]).await;
    rig.read(64, 100, &[(child, rig.own, "node", 3177)]).await;
    let high = lines(&log, "memory.high");
    assert_eq!(high.len(), 3);
    assert_eq!(high[2]["fields"]["level_mb"], 3072);
}

// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-3a
#[tokio::test]
async fn meeting_minutes_at_its_normal_peak_logs_nothing() {
    let (log, _guard) = capture();
    let mut rig = rig();
    let child = pid();
    // A total of 2.7 GiB, held.
    for _ in 0..3 {
        rig.read(64, 2536, &[(child, rig.own, "msedgewebview2.exe", 229)])
            .await;
    }
    assert!(lines(&log, "memory.high").is_empty());
}

// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-5
#[tokio::test]
async fn snapshot_written_once_and_in_the_support_file() {
    let mut rig = rig();
    let child = pid();
    rig.read(64, 100, &[(child, rig.own, "node", 4200)]).await;
    rig.read(64, 100, &[(child, rig.own, "node", 4500)]).await;
    rig.read(64, 100, &[(child, rig.own, "node", 6500)]).await;
    let files = snapshot_files(rig.dir.path());
    assert_eq!(files.len(), 1, "{files:?}");
    let body: Value =
        serde_json::from_slice(&std::fs::read(rig.dir.path().join(&files[0])).unwrap()).unwrap();
    assert_eq!(body["format"], 1);
    assert_eq!(body["allocator"], "system");
    assert_eq!(body["processes"][0]["name"], "node");
    assert_eq!(body["counters"]["sessions_running"], 2);
    // The support file carries it after the log lines.
    let (files_handle, _) =
        crate::log_files::LogFiles::open(rig.dir.path(), crate::log_files::Limits::DESKTOP)
            .expect("open");
    let support = files_handle.support_logs(1_000_000);
    let text = String::from_utf8_lossy(&support.bytes);
    let record = text
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .find(|v| v["record"] == "memory_snapshot")
        .expect("memory_snapshot record");
    assert_eq!(record["file"], files[0].as_str());
    assert_eq!(record["snapshot"]["total_mb"], body["total_mb"]);
}

// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-5
#[test]
fn only_the_newest_snapshots_are_kept() {
    let dir = crate::test_support::TempDir::new("memory-prune");
    for n in 0..7 {
        std::fs::write(
            dir.path().join(format!("memory-2026121{n}T000000Z.json")),
            "{}",
        )
        .unwrap();
    }
    std::fs::write(
        dir.path().join("memory-20261219T000000Z.json"),
        vec![b'x'; 10],
    )
    .unwrap();
    prune_snapshots(dir.path(), 5);
    let kept = snapshot_files(dir.path());
    assert_eq!(kept.len(), 5);
    assert_eq!(kept[4], "memory-20261219T000000Z.json");
    let records = snapshot_records(dir.path());
    assert_eq!(records[4]["record"], "memory_snapshot_unreadable");
}

// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-2
// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-6
#[tokio::test]
async fn banner_at_the_protect_level_names_the_session() {
    let mut rig = rig();
    let session = pid();
    let node = session + 1;
    let run = RunId::new();
    process_labels::register(session, run, "researcher");
    // 8 GiB computer: the protect level is 4 GiB.
    let own = rig.own;
    let tree = |mb| [(session, own, "claude", 200), (node, session, "node", mb)];
    let below = tree(3000);
    rig.read(8, 300, &below).await;
    assert!(rig.sink.0.lock().unwrap().is_empty());
    let above = tree(4000);
    rig.read(8, 300, &above).await;
    rig.read(8, 300, &above).await;
    let alerts = rig.sink.0.lock().unwrap().clone();
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert_eq!(alerts[0]["level"], "high");
    assert_eq!(alerts[0]["unit"]["kind"], "agent_session");
    assert_eq!(alerts[0]["unit"]["agent"], "researcher");
    assert_eq!(alerts[0]["unit"]["run_id"], run.to_string());
    assert_eq!(alerts[0]["unit"]["mb"], 4200);
    // Below the protect level the banner goes.
    rig.read(8, 300, &below).await;
    assert_eq!(rig.sink.0.lock().unwrap().last().unwrap()["level"], "clear");
    let event = ordin_service_api::ServiceEvent::from_journal("memory_alert", alerts[0].clone());
    assert!(event.is_ok(), "{event:?}");
}

// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-6
#[tokio::test]
async fn banner_names_ordin_when_ordin_is_largest() {
    let mut rig = rig();
    let child = pid();
    rig.read(8, 4500, &[(child, rig.own, "node", 100)]).await;
    let alerts = rig.sink.0.lock().unwrap().clone();
    assert_eq!(alerts[0]["unit"]["kind"], "ordin");
    assert!(
        ordin_service_api::ServiceEvent::from_journal("memory_alert", alerts[0].clone()).is_ok()
    );
}

// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-7
#[tokio::test]
async fn critical_stops_the_largest_session_never_ordin() {
    let (log, _guard) = capture();
    let mut rig = rig();
    let small = pid();
    let session = pid();
    let run = RunId::new();
    process_labels::register(session, run, "researcher");
    // 8 GiB computer: critical at 6 GiB; Ordin itself at 1 GiB.
    rig.read(
        8,
        1024,
        &[
            (small, rig.own, "helper", 300),
            (session, rig.own, "claude", 5000),
        ],
    )
    .await;
    assert_eq!(*rig.stopper.runs.lock().unwrap(), vec![run]);
    assert!(rig.stopper.ended.lock().unwrap().is_empty());
    let stopped = lines(&log, "memory.critical_stopped");
    assert_eq!(stopped.len(), 1);
    assert_eq!(stopped[0]["fields"]["run_id"], run.to_string());
    let last = rig.sink.0.lock().unwrap().last().cloned().unwrap();
    assert_eq!(last["level"], "critical_stopped");
    assert!(ordin_service_api::ServiceEvent::from_journal("memory_alert", last).is_ok());
    // Still critical: the next largest, a helper, is ended; the session is not stopped twice.
    rig.read(
        8,
        1024,
        &[
            (small, rig.own, "helper", 300),
            (session, rig.own, "claude", 5000),
        ],
    )
    .await;
    assert_eq!(rig.stopper.runs.lock().unwrap().len(), 1);
    assert_eq!(*rig.stopper.ended.lock().unwrap(), vec![small]);
    // Only Ordin left: nothing is stopped, and Ordin never is.
    rig.read(8, 7000, &[]).await;
    rig.read(8, 7000, &[]).await;
    assert!(!rig.stopper.ended.lock().unwrap().contains(&rig.own));
    assert_eq!(lines(&log, "memory.critical_nothing_to_stop").len(), 1);
}

// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-9
#[tokio::test]
async fn critical_releases_the_models_once_per_climb_before_stopping() {
    let (log, _guard) = capture();
    let mut rig = rig();
    let session = pid();
    let run = RunId::new();
    process_labels::register(session, run, "researcher");
    // Below critical: nothing is released.
    rig.read(8, 1024, &[]).await;
    assert_eq!(rig.stopper.releases.load(Ordering::SeqCst), 0);
    // Critical with a session: the models go first, then the session is stopped.
    rig.read(8, 1024, &[(session, rig.own, "claude", 5300)])
        .await;
    assert_eq!(rig.stopper.releases.load(Ordering::SeqCst), 1);
    assert_eq!(*rig.stopper.runs.lock().unwrap(), vec![run]);
    let released = lines(&log, "memory.models_released");
    assert_eq!(released.len(), 1);
    assert_eq!(released[0]["fields"]["released"], true);
    // Still critical, only Ordin left: not released again in the same climb.
    rig.read(8, 7000, &[]).await;
    assert_eq!(rig.stopper.releases.load(Ordering::SeqCst), 1);
    assert_eq!(lines(&log, "memory.critical_nothing_to_stop").len(), 1);
    // Back to normal, then critical again: a new climb releases again.
    rig.read(8, 100, &[]).await;
    rig.read(8, 7000, &[]).await;
    assert_eq!(rig.stopper.releases.load(Ordering::SeqCst), 2);
    assert_eq!(lines(&log, "memory.models_released").len(), 2);
}

// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-9
#[test]
fn the_program_releases_models_without_a_memory_service() {
    let stopper = CoreStopper { supervisor: None };
    assert!(!stopper.release_models());
}

// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-7
#[test]
fn the_program_never_ends_its_own_process() {
    let stopper = CoreStopper { supervisor: None };
    assert!(!stopper.end_process(std::process::id()));
    assert!(!stopper.end_process(0));
}

// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-1
#[tokio::test]
async fn names_carry_no_folders() {
    let mut rig = rig();
    let child = pid();
    rig.read(
        64,
        100,
        &[(child, rig.own, "/Users/ann/secret/claude", 4200)],
    )
    .await;
    let files = snapshot_files(rig.dir.path());
    let text = std::fs::read_to_string(rig.dir.path().join(&files[0])).unwrap();
    assert!(!text.contains("secret"), "{text}");
    assert!(text.contains("\"claude\""));
    assert_eq!(display_name("C:\\Users\\ann\\node.exe"), "node.exe");
    assert_eq!(display_name(""), "unknown");
}

// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-4
#[test]
fn the_ring_counts_event_names_only() {
    use tracing_subscriber::layer::SubscriberExt as _;
    let subscriber = tracing_subscriber::registry().with(EventRing::layer());
    tracing::subscriber::with_default(subscriber, || {
        for _ in 0..3 {
            tracing::info!(target: "ordin_desktop", secret = "do-not-keep", "ring.test_event");
        }
        tracing::debug!(target: "ordin_desktop", "ring.debug_event");
        tracing::info!(target: "sqlx", "ring.library_info");
    });
    let recent = recent_events();
    assert!(recent["ring.test_event"].as_u64().unwrap() >= 3);
    assert!(recent.get("ring.debug_event").is_none());
    assert!(recent.get("ring.library_info").is_none());
    assert!(!recent.to_string().contains("do-not-keep"));
}

// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-1
#[test]
fn the_system_sampler_reads_this_process() {
    let reading = SystemSampler.read().expect("a reading");
    assert_eq!(reading.own_pid, std::process::id());
    assert!(reading
        .processes
        .iter()
        .any(|p| p.pid == std::process::id() && p.bytes > 0));
    assert!(reading.physical_bytes > 0);
}
