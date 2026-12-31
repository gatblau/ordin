//! The memory watchdog (OrdinDesktop.md DSK-MW-1 to DSK-MW-8, DSK-MW-3a; ADR-147). Every 10 s it
//! reads the footprint of Ordin's own process and of every process Ordin started, and stays silent
//! while the total is normal. At 3 GiB it logs `memory.high` (again at 4 GiB and every further
//! 2 GiB), at 4 GiB it writes
//! one `memory-<time>.json` snapshot to the logs folder, at the protect level it tells the screens
//! with `memory_alert`, and at the critical level it stops the largest session or program Ordin
//! started — never Ordin itself.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use ordin_types::id::RunId;
use ordin_types::process_labels::{self, ProcessLabel};
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

/// 1 GiB.
pub const GIB: u64 = 1 << 30;
/// The "MB" of logs and screens.
pub const MB: u64 = 1 << 20;

/// The numbers of DSK-MW-1 to DSK-MW-7. [`Default`] holds the spec's values.
#[derive(Debug, Clone)]
pub struct Rules {
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MW-1
    pub sample_every: Duration,
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MW-3
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MW-3a
    pub high_bytes: u64,
    pub step_bytes: u64,
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MW-5
    pub snapshot_bytes: u64,
    pub snapshots_kept: usize,
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MW-6
    pub protect_cap_bytes: u64,
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MW-7
    pub critical_percent: u64,
}

impl Default for Rules {
    fn default() -> Rules {
        Rules {
            sample_every: Duration::from_secs(10),
            high_bytes: 3 * GIB,
            step_bytes: 2 * GIB,
            snapshot_bytes: 4 * GIB,
            snapshots_kept: 5,
            protect_cap_bytes: 6 * GIB,
            critical_percent: 75,
        }
    }
}

/// One process of a reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessReading {
    pub pid: u32,
    pub parent: u32,
    pub name: String,
    pub bytes: u64,
}

/// One reading: Ordin's own process and every descendant (DSK-MW-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    pub own_pid: u32,
    pub physical_bytes: u64,
    pub processes: Vec<ProcessReading>,
}

/// Where readings come from; the system's in the program, a fake in tests (DSK-MW-8).
pub trait Sampler: Send {
    fn read(&mut self) -> Option<Reading>;
}

/// Ordin's own counters (DSK-MW-4).
pub trait Counters: Send + Sync {
    fn gather(&self) -> Value;
}

/// How a unit is stopped at the critical level (DSK-MW-7).
#[async_trait::async_trait]
pub trait Stopper: Send + Sync {
    /// Stops a session through the `runs.stop` path.
    async fn stop_run(&self, run_id: RunId) -> Result<(), String>;
    /// Ends a process Ordin started. Never called with Ordin's own process id.
    fn end_process(&self, pid: u32) -> bool;
    /// Drops the memory models loaded inside Ordin's own process without waiting on a running
    /// call; answers whether any was dropped (DSK-MW-9). Run off the async runtime.
    fn release_models(&self) -> bool;
}

/// Where `memory_alert` goes: its `data` (ServiceApi.md SVC-MW-1).
pub trait AlertSink: Send + Sync {
    fn alert(&self, data: Value);
}

/// The executable's file name only, at most 64 characters (DSK-MW-1): never a folder.
pub fn display_name(raw: &str) -> String {
    let name = raw.rsplit(['/', '\\']).next().unwrap_or(raw).trim();
    let name: String = name.chars().take(64).collect();
    if name.is_empty() {
        "unknown".to_owned()
    } else {
        name
    }
}

/// One stoppable part of Ordin's memory: a session, or another direct descendant, with every
/// process under it (DSK-MW-2).
#[derive(Debug, Clone)]
struct Unit {
    root: u32,
    name: String,
    bytes: u64,
    label: Option<ProcessLabel>,
}

/// The reading grouped: Ordin's own bytes, the units largest first, and the process rows.
struct Grouped {
    own_bytes: u64,
    total: u64,
    units: Vec<Unit>,
    rows: Vec<Value>,
}

fn group(reading: &Reading, labels: &HashMap<u32, ProcessLabel>) -> Grouped {
    let by_pid: HashMap<u32, &ProcessReading> =
        reading.processes.iter().map(|p| (p.pid, p)).collect();
    let mut own_bytes = 0;
    let mut units: HashMap<u32, Unit> = HashMap::new();
    let mut rows: Vec<(u64, Value)> = Vec::new();
    for p in &reading.processes {
        if p.pid == reading.own_pid {
            own_bytes = p.bytes;
            rows.push((p.bytes, json!({ "name": display_name(&p.name), "pid": p.pid, "mb": p.bytes / MB, "ordin": true })));
            continue;
        }
        // Walk up to Ordin: the nearest labelled process is the unit's root, else the direct child.
        let mut at = p.pid;
        let mut labelled: Option<u32> = None;
        let mut top = p.pid;
        for _ in 0..64 {
            if labelled.is_none() && labels.contains_key(&at) {
                labelled = Some(at);
            }
            let Some(here) = by_pid.get(&at) else { break };
            if here.parent == reading.own_pid {
                top = at;
                break;
            }
            top = at;
            at = here.parent;
        }
        let root = labelled.unwrap_or(top);
        let label = labels.get(&root).cloned();
        let root_name = by_pid
            .get(&root)
            .map_or_else(|| p.name.clone(), |r| r.name.clone());
        let unit = units.entry(root).or_insert_with(|| Unit {
            root,
            name: display_name(&root_name),
            bytes: 0,
            label: label.clone(),
        });
        unit.bytes += p.bytes;
        let mut row = json!({ "name": display_name(&p.name), "pid": p.pid, "mb": p.bytes / MB });
        if let Some(label) = &label {
            row["run_id"] = json!(label.run_id.to_string());
            row["agent"] = json!(label.agent);
        }
        rows.push((p.bytes, row));
    }
    let total = reading.processes.iter().map(|p| p.bytes).sum();
    let mut units: Vec<Unit> = units.into_values().collect();
    units.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.root.cmp(&b.root)));
    rows.sort_by_key(|b| std::cmp::Reverse(b.0));
    Grouped {
        own_bytes,
        total,
        units,
        rows: rows.into_iter().take(40).map(|(_, row)| row).collect(),
    }
}

fn unit_value(unit: &Unit) -> Value {
    match &unit.label {
        Some(label) => json!({
            "kind": "agent_session",
            "mb": unit.bytes / MB,
            "run_id": label.run_id.to_string(),
            "agent": label.agent,
        }),
        None => json!({ "kind": "helper", "mb": unit.bytes / MB, "name": unit.name }),
    }
}

/// The watchdog's state over one climb (DSK-MW-3 to DSK-MW-7).
pub struct Watch {
    rules: Rules,
    sampler: Box<dyn Sampler>,
    counters: Arc<dyn Counters>,
    stopper: Arc<dyn Stopper>,
    alerts: Arc<dyn AlertSink>,
    snapshot_dir: Option<PathBuf>,
    next_level: u64,
    last_high: Option<(Instant, u64)>,
    snapshot_done: bool,
    alerted: bool,
    nothing_to_stop_logged: bool,
    models_released: bool,
    stopped: HashSet<u32>,
    unreadable_logged: Option<Instant>,
    /// Whether labels of processes no longer read are forgotten; tests sharing the process-wide
    /// labels in parallel turn it off.
    forget_labels: bool,
}

impl Watch {
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MW-8
    pub fn new(
        rules: Rules,
        sampler: Box<dyn Sampler>,
        counters: Arc<dyn Counters>,
        stopper: Arc<dyn Stopper>,
        alerts: Arc<dyn AlertSink>,
        snapshot_dir: Option<PathBuf>,
    ) -> Watch {
        let next_level = rules.high_bytes;
        Watch {
            rules,
            sampler,
            counters,
            stopper,
            alerts,
            snapshot_dir,
            next_level,
            last_high: None,
            snapshot_done: false,
            alerted: false,
            nothing_to_stop_logged: false,
            models_released: false,
            stopped: HashSet::new(),
            unreadable_logged: None,
            forget_labels: true,
        }
    }

    /// Every `sample_every` until `shutdown` is cancelled.
    pub async fn run(mut self, shutdown: CancellationToken) {
        let mut tick = tokio::time::interval(self.rules.sample_every);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = shutdown.cancelled() => return,
                _ = tick.tick() => self.step().await,
            }
        }
    }

    /// One reading handled (DSK-MW-8).
    pub async fn step(&mut self) {
        // spec: ordin-desktop/components/OrdinDesktop#DSK-MW-1
        let Some(reading) = self.sampler.read().filter(|r| !r.processes.is_empty()) else {
            let due = self
                .unreadable_logged
                .is_none_or(|at| at.elapsed() >= Duration::from_secs(3600));
            if due {
                self.unreadable_logged = Some(Instant::now());
                tracing::warn!(component = "desktop", "memory.unreadable");
            }
            return;
        };
        // spec: ordin-desktop/components/OrdinDesktop#DSK-MW-2
        let alive: HashSet<u32> = reading.processes.iter().map(|p| p.pid).collect();
        if self.forget_labels {
            process_labels::retain(&|pid| alive.contains(&pid));
        }
        let labels = process_labels::labels();
        let grouped = group(&reading, &labels);
        let total = grouped.total;
        let rules = self.rules.clone();
        if total < rules.high_bytes {
            self.rearm(total);
            return;
        }
        // spec: ordin-desktop/components/OrdinDesktop#DSK-MW-3
        if total >= self.next_level {
            // spec: ordin-desktop/components/OrdinDesktop#DSK-MW-3a
            // The first level is HIGH_BYTES; later ones are the multiples of STEP_BYTES.
            let level = ((total / rules.step_bytes) * rules.step_bytes).max(rules.high_bytes);
            let rate = self.last_high.map_or(0, |(at, bytes)| {
                let minutes = at.elapsed().as_secs_f64() / 60.0;
                if minutes > 0.0 {
                    (total.saturating_sub(bytes) as f64 / MB as f64 / minutes) as u64
                } else {
                    0
                }
            });
            self.last_high = Some((Instant::now(), total));
            self.next_level = (total / rules.step_bytes + 1) * rules.step_bytes;
            let processes = Value::Array(grouped.rows.clone()).to_string();
            let counters = self.counters.gather().to_string();
            tracing::warn!(
                component = "desktop",
                total_mb = total / MB,
                level_mb = level / MB,
                rate_mb_per_min = rate,
                processes = processes.as_str(),
                counters = counters.as_str(),
                "memory.high"
            );
        }
        // spec: ordin-desktop/components/OrdinDesktop#DSK-MW-5
        if total >= rules.snapshot_bytes && !self.snapshot_done {
            self.snapshot_done = true;
            self.write_snapshot(&reading, &grouped);
        }
        // spec: ordin-desktop/components/OrdinDesktop#DSK-MW-6
        let protect = protect_level(&rules, reading.physical_bytes);
        if total >= protect && !self.alerted {
            self.alerted = true;
            let unit = match grouped.units.first() {
                Some(unit) if unit.bytes >= grouped.own_bytes => unit_value(unit),
                _ => json!({ "kind": "ordin", "mb": grouped.own_bytes / MB }),
            };
            self.alerts
                .alert(json!({ "level": "high", "total_mb": total / MB, "unit": unit }));
        } else if total < protect && self.alerted {
            self.alerted = false;
            self.alerts
                .alert(json!({ "level": "clear", "total_mb": total / MB }));
        }
        // spec: ordin-desktop/components/OrdinDesktop#DSK-MW-7
        if reading.physical_bytes > 0
            && total >= reading.physical_bytes / 100 * rules.critical_percent
        {
            self.stop_largest(&reading, &grouped).await;
        }
    }

    /// Below the high level: every level, the snapshot and the banner are armed again.
    fn rearm(&mut self, total: u64) {
        if self.alerted {
            self.alerts
                .alert(json!({ "level": "clear", "total_mb": total / MB }));
        }
        self.next_level = self.rules.high_bytes;
        self.last_high = None;
        self.snapshot_done = false;
        self.alerted = false;
        self.nothing_to_stop_logged = false;
        self.models_released = false;
        self.stopped.clear();
    }

    async fn stop_largest(&mut self, reading: &Reading, grouped: &Grouped) {
        self.release_models().await;
        let alive: HashSet<u32> = reading.processes.iter().map(|p| p.pid).collect();
        let candidate = grouped.units.iter().find(|u| {
            u.root != reading.own_pid && alive.contains(&u.root) && !self.stopped.contains(&u.root)
        });
        let Some(unit) = candidate else {
            if !self.nothing_to_stop_logged {
                self.nothing_to_stop_logged = true;
                tracing::warn!(
                    component = "desktop",
                    total_mb = grouped.total / MB,
                    "memory.critical_nothing_to_stop"
                );
            }
            return;
        };
        self.stopped.insert(unit.root);
        let stopped = match &unit.label {
            Some(label) => match self.stopper.stop_run(label.run_id).await {
                Ok(()) => true,
                Err(code) => {
                    tracing::warn!(
                        component = "desktop",
                        run_id = label.run_id.to_string().as_str(),
                        code = code.as_str(),
                        "memory.stop_failed"
                    );
                    false
                }
            },
            None => {
                let ended = self.stopper.end_process(unit.root);
                if !ended {
                    tracing::warn!(component = "desktop", pid = unit.root, "memory.stop_failed");
                }
                ended
            }
        };
        if !stopped {
            return;
        }
        let run_id = unit.label.as_ref().map(|l| l.run_id.to_string());
        let agent = unit.label.as_ref().map(|l| l.agent.clone());
        tracing::warn!(
            component = "desktop",
            pid = unit.root,
            name = unit.name.as_str(),
            mb = unit.bytes / MB,
            run_id = run_id.as_deref(),
            agent = agent.as_deref(),
            "memory.critical_stopped"
        );
        self.alerts.alert(json!({
            "level": "critical_stopped",
            "total_mb": grouped.total / MB,
            "unit": unit_value(unit),
        }));
    }

    /// Once per climb, before any stop, the in-process memory models are dropped (DSK-MW-9). The
    /// release runs on a blocking thread and never waits on a running inference, so the loop goes on.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MW-9
    async fn release_models(&mut self) {
        if self.models_released {
            return;
        }
        self.models_released = true;
        let stopper = self.stopper.clone();
        let released = tokio::task::spawn_blocking(move || stopper.release_models())
            .await
            .unwrap_or(false);
        tracing::warn!(component = "desktop", released, "memory.models_released");
    }

    fn write_snapshot(&self, reading: &Reading, grouped: &Grouped) {
        let Some(dir) = &self.snapshot_dir else {
            tracing::warn!(
                component = "desktop",
                io_kind = "NotFound",
                "memory.snapshot_failed"
            );
            return;
        };
        let now = chrono::Utc::now();
        let body = json!({
            "format": 1,
            "time": now.to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            "total_mb": grouped.total / MB,
            "physical_mb": reading.physical_bytes / MB,
            "allocator": "system",
            "processes": grouped.rows,
            "counters": self.counters.gather(),
        });
        let name = format!(
            "{SNAPSHOT_PREFIX}{}{SNAPSHOT_SUFFIX}",
            now.format("%Y%m%dT%H%M%SZ")
        );
        let bytes = serde_json::to_vec_pretty(&body).unwrap_or_default();
        match std::fs::write(dir.join(&name), bytes) {
            Ok(()) => {
                tracing::warn!(
                    component = "desktop",
                    file = name.as_str(),
                    "memory.snapshot_written"
                );
                prune_snapshots(dir, self.rules.snapshots_kept);
            }
            Err(error) => {
                tracing::warn!(
                    component = "desktop",
                    io_kind = format!("{:?}", error.kind()).as_str(),
                    "memory.snapshot_failed"
                );
            }
        }
    }
}

/// `min(protect cap, physical / 2)`; the cap alone when the physical size is unknown.
fn protect_level(rules: &Rules, physical: u64) -> u64 {
    if physical == 0 {
        rules.protect_cap_bytes
    } else {
        rules.protect_cap_bytes.min(physical / 2)
    }
}

pub const SNAPSHOT_PREFIX: &str = "memory-";
pub const SNAPSHOT_SUFFIX: &str = ".json";

/// The snapshot files in `dir`, oldest first (the name's time orders them).
pub fn snapshot_files(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| n.starts_with(SNAPSHOT_PREFIX) && n.ends_with(SNAPSHOT_SUFFIX))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

fn prune_snapshots(dir: &Path, kept: usize) {
    let names = snapshot_files(dir);
    let over = names.len().saturating_sub(kept);
    for name in &names[..over] {
        let _ = std::fs::remove_file(dir.join(name));
    }
}

/// DSK-MW-5: one support-file record per snapshot file, `memory_snapshot` with the file's JSON, or
/// `memory_snapshot_unreadable` for a file over 1 MB or not JSON.
// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-5
pub fn snapshot_records(dir: &Path) -> Vec<Value> {
    snapshot_files(dir)
        .into_iter()
        .map(|name| {
            let path = dir.join(&name);
            let parsed = std::fs::metadata(&path)
                .ok()
                .filter(|m| m.len() <= 1_000_000)
                .and_then(|_| std::fs::read(&path).ok())
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
            match parsed {
                Some(snapshot) => {
                    json!({ "record": "memory_snapshot", "file": name, "snapshot": snapshot })
                }
                None => json!({ "record": "memory_snapshot_unreadable", "file": name }),
            }
        })
        .collect()
}

// ---- DSK-MW-4: the ring of recent log event names ----

const RING_MAX: usize = 20_000;
const RING_WINDOW: Duration = Duration::from_secs(60);

static RING: Mutex<VecDeque<(Instant, String)>> = Mutex::new(VecDeque::new());

fn note_event(name: String) {
    let mut ring = RING.lock().unwrap_or_else(PoisonError::into_inner);
    let now = Instant::now();
    while ring
        .front()
        .is_some_and(|(at, _)| now.duration_since(*at) > RING_WINDOW)
    {
        ring.pop_front();
    }
    if ring.len() >= RING_MAX {
        ring.pop_front();
    }
    ring.push_back((now, name));
}

/// The log event names of the last 60 s with their counts, most frequent first, at most 50.
// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-4
pub fn recent_events() -> Value {
    let ring = RING.lock().unwrap_or_else(PoisonError::into_inner);
    let now = Instant::now();
    let mut counts: HashMap<&str, u64> = HashMap::new();
    for (at, name) in ring.iter() {
        if now.duration_since(*at) <= RING_WINDOW {
            *counts.entry(name.as_str()).or_default() += 1;
        }
    }
    let mut counts: Vec<(&str, u64)> = counts.into_iter().collect();
    counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let map: serde_json::Map<String, Value> = counts
        .into_iter()
        .take(50)
        .map(|(name, count)| (name.to_owned(), json!(count)))
        .collect();
    Value::Object(map)
}

/// The tracing layer that keeps the ring: the event's name (its message) only, never its fields.
/// It sees the lines the log file keeps: `info` for ordin's crates, `warn` for every other crate.
pub struct EventRing;

impl EventRing {
    /// The layer, put outside the log's own subscriber: it enables no line the log does not.
    pub fn layer() -> EventRing {
        EventRing
    }

    /// The lines the log file keeps: `info` for ordin's crates, `warn` for every other crate.
    fn kept(meta: &tracing::Metadata<'_>) -> bool {
        let root = meta.target().split("::").next().unwrap_or("");
        let ordin = root == "ordin" || root.starts_with("ordin_") || root == "memory";
        let max = if ordin {
            tracing::Level::INFO
        } else {
            tracing::Level::WARN
        };
        *meta.level() <= max
    }
}

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for EventRing {
    fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
        if !EventRing::kept(event.metadata()) {
            return;
        }
        struct Message(Option<String>);
        impl tracing::field::Visit for Message {
            fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
                if field.name() == "message" {
                    self.0 = Some(value.to_owned());
                }
            }
            fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
                if field.name() == "message" {
                    self.0 = Some(format!("{value:?}"));
                }
            }
        }
        let mut message = Message(None);
        event.record(&mut message);
        if let Some(name) = message.0 {
            note_event(name.chars().take(80).collect());
        }
    }
}

// ---- The program's parts ----

/// The counters the program gathers (DSK-MW-4).
pub struct CoreCounters {
    pub supervisor: Option<Arc<ordin_session_supervisor::SessionSupervisor>>,
}

impl Counters for CoreCounters {
    fn gather(&self) -> Value {
        let tasks = tokio::runtime::Handle::try_current()
            .map(|h| h.metrics().num_alive_tasks())
            .ok();
        json!({
            "sessions_running": self.supervisor.as_ref().map_or(0, |s| s.running_local_sessions()),
            "tasks_alive": tasks,
            "log_events_60s": recent_events(),
        })
    }
}

/// Stops through the Session Supervisor, and ends other processes with the system's call.
pub struct CoreStopper {
    pub supervisor: Option<Arc<ordin_session_supervisor::SessionSupervisor>>,
}

#[async_trait::async_trait]
impl Stopper for CoreStopper {
    async fn stop_run(&self, run_id: RunId) -> Result<(), String> {
        let Some(supervisor) = &self.supervisor else {
            return Err("no_supervisor".to_owned());
        };
        supervisor
            .cancel(run_id)
            .await
            .map_err(|e| e.code().to_owned())
    }

    fn end_process(&self, pid: u32) -> bool {
        if pid == std::process::id() || pid == 0 {
            return false;
        }
        platform::end_process(pid)
    }

    fn release_models(&self) -> bool {
        ordin_memory_service::release_models()
    }
}

/// `memory_alert` through `Journal::append_event`, in order, from one task.
pub struct JournalAlerts {
    sender: tokio::sync::mpsc::UnboundedSender<Value>,
}

impl JournalAlerts {
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MW-6
    pub fn new(journal: Arc<ordin_journal::Journal>, shutdown: CancellationToken) -> JournalAlerts {
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel::<Value>();
        tokio::spawn(async move {
            loop {
                let data = tokio::select! {
                    _ = shutdown.cancelled() => return,
                    next = receiver.recv() => match next {
                        Some(data) => data,
                        None => return,
                    },
                };
                if let Err(e) = journal.append_event("memory_alert", data).await {
                    use ordin_types::CodedError as _;
                    tracing::warn!(
                        component = "desktop",
                        code = e.code(),
                        "memory.event_failed"
                    );
                }
            }
        });
        JournalAlerts { sender }
    }
}

impl AlertSink for JournalAlerts {
    fn alert(&self, data: Value) {
        let _ = self.sender.send(data);
    }
}

/// The system's readings (DSK-MW-1).
pub struct SystemSampler;

impl Sampler for SystemSampler {
    fn read(&mut self) -> Option<Reading> {
        let own_pid = std::process::id();
        let processes = platform::tree(own_pid);
        if processes.is_empty() {
            return None;
        }
        Some(Reading {
            own_pid,
            physical_bytes: platform::physical_bytes(),
            processes,
        })
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::ProcessReading;

    fn children(pid: u32) -> Vec<u32> {
        let mut buffer = vec![0 as libc::pid_t; 2048];
        let bytes = (buffer.len() * std::mem::size_of::<libc::pid_t>()) as libc::c_int;
        // SAFETY: the buffer holds `bytes` bytes and outlives the call.
        let n = unsafe {
            libc::proc_listchildpids(pid as libc::pid_t, buffer.as_mut_ptr().cast(), bytes)
        };
        if n <= 0 {
            return Vec::new();
        }
        // Whether the count is of ids or of bytes, the buffer was zeroed: take the non-zero ids.
        buffer
            .into_iter()
            .take((n as usize).min(2048))
            .filter(|p| *p > 0)
            .map(|p| p as u32)
            .collect()
    }

    fn footprint(pid: u32) -> Option<u64> {
        // SAFETY: a plain C struct; zero is a valid value of every field.
        let mut info: libc::rusage_info_v2 = unsafe { std::mem::zeroed() };
        // SAFETY: `info` is the struct the flavour names and lives for the call.
        let done = unsafe {
            libc::proc_pid_rusage(
                pid as libc::c_int,
                libc::RUSAGE_INFO_V2,
                (&mut info as *mut libc::rusage_info_v2).cast::<libc::rusage_info_t>(),
            )
        };
        (done == 0).then_some(info.ri_phys_footprint)
    }

    fn name(pid: u32) -> String {
        let mut buffer = [0u8; 256];
        // SAFETY: the buffer holds 256 bytes and outlives the call.
        let n = unsafe { libc::proc_name(pid as libc::c_int, buffer.as_mut_ptr().cast(), 256) };
        if n <= 0 {
            return String::new();
        }
        String::from_utf8_lossy(&buffer[..(n as usize).min(256)]).into_owned()
    }

    pub fn tree(own: u32) -> Vec<ProcessReading> {
        let mut out = Vec::new();
        let mut queue = vec![(own, 0u32)];
        while let Some((pid, parent)) = queue.pop() {
            if out.len() >= 4096 {
                break;
            }
            if let Some(bytes) = footprint(pid) {
                out.push(ProcessReading {
                    pid,
                    parent,
                    name: name(pid),
                    bytes,
                });
            }
            queue.extend(children(pid).into_iter().map(|c| (c, pid)));
        }
        out
    }

    pub fn physical_bytes() -> u64 {
        let mut size: u64 = 0;
        let mut length = std::mem::size_of::<u64>();
        // SAFETY: `hw.memsize` is a 64-bit value; the name is NUL-terminated.
        let done = unsafe {
            libc::sysctlbyname(
                c"hw.memsize".as_ptr(),
                (&mut size as *mut u64).cast(),
                &mut length,
                std::ptr::null_mut(),
                0,
            )
        };
        if done == 0 {
            size
        } else {
            0
        }
    }

    pub fn end_process(pid: u32) -> bool {
        // SAFETY: a signal to a process id the watchdog read as Ordin's descendant.
        unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) == 0 }
    }
}

#[cfg(windows)]
mod platform {
    use super::ProcessReading;
    use std::collections::HashMap;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    };

    fn all() -> Vec<(u32, u32, String)> {
        let mut out = Vec::new();
        // SAFETY: the snapshot handle is closed below; the entry's size is set before use.
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
                return out;
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut more = Process32FirstW(snapshot, &mut entry) != 0;
            while more {
                let len = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(260);
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                out.push((entry.th32ProcessID, entry.th32ParentProcessID, name));
                more = Process32NextW(snapshot, &mut entry) != 0;
            }
            CloseHandle(snapshot);
        }
        out
    }

    fn private_bytes(pid: u32) -> Option<u64> {
        // SAFETY: the handle is closed below; the counters' size is passed.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return None;
            }
            let mut counters: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
            counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
            let done = GetProcessMemoryInfo(
                handle,
                (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX)
                    .cast::<PROCESS_MEMORY_COUNTERS>(),
                counters.cb,
            );
            CloseHandle(handle);
            (done != 0).then_some(counters.PrivateUsage as u64)
        }
    }

    pub fn tree(own: u32) -> Vec<ProcessReading> {
        let all = all();
        let mut children: HashMap<u32, Vec<(u32, String)>> = HashMap::new();
        let mut own_name = String::new();
        for (pid, parent, name) in all {
            if pid == own {
                own_name = name.clone();
            }
            // A pid is its own parent only for the system's idle process.
            if pid != parent {
                children.entry(parent).or_default().push((pid, name));
            }
        }
        let mut out = Vec::new();
        let mut queue = vec![(own, 0u32, own_name)];
        while let Some((pid, parent, name)) = queue.pop() {
            if out.len() >= 4096 {
                break;
            }
            if let Some(bytes) = private_bytes(pid) {
                out.push(ProcessReading {
                    pid,
                    parent,
                    name,
                    bytes,
                });
            }
            for (child, child_name) in children.remove(&pid).unwrap_or_default() {
                queue.push((child, pid, child_name));
            }
        }
        out
    }

    pub fn physical_bytes() -> u64 {
        // SAFETY: the struct's length is set before the call.
        unsafe {
            let mut status: MEMORYSTATUSEX = std::mem::zeroed();
            status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
            if GlobalMemoryStatusEx(&mut status) != 0 {
                status.ullTotalPhys
            } else {
                0
            }
        }
    }

    pub fn end_process(pid: u32) -> bool {
        // SAFETY: the handle is closed below.
        unsafe {
            let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if handle.is_null() {
                return false;
            }
            let done = TerminateProcess(handle, 1) != 0;
            CloseHandle(handle);
            done
        }
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod platform {
    use super::ProcessReading;
    use std::collections::HashMap;

    fn page_size() -> u64 {
        // SAFETY: no pointer is passed.
        let size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
        if size > 0 {
            size as u64
        } else {
            4096
        }
    }

    fn parent_of(pid: u32) -> Option<u32> {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        // The fields after the name in parentheses: state, then the parent's id.
        let after = &stat[stat.rfind(')')? + 1..];
        after.split_whitespace().nth(1)?.parse().ok()
    }

    pub fn tree(own: u32) -> Vec<ProcessReading> {
        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        if let Ok(entries) = std::fs::read_dir("/proc") {
            for entry in entries.filter_map(Result::ok) {
                let Some(pid) = entry
                    .file_name()
                    .to_str()
                    .and_then(|n| n.parse::<u32>().ok())
                else {
                    continue;
                };
                if let Some(parent) = parent_of(pid) {
                    children.entry(parent).or_default().push(pid);
                }
            }
        }
        let page = page_size();
        let mut out = Vec::new();
        let mut queue = vec![(own, 0u32)];
        while let Some((pid, parent)) = queue.pop() {
            if out.len() >= 4096 {
                break;
            }
            let resident = std::fs::read_to_string(format!("/proc/{pid}/statm"))
                .ok()
                .and_then(|s| {
                    s.split_whitespace()
                        .nth(1)
                        .and_then(|r| r.parse::<u64>().ok())
                });
            if let Some(pages) = resident {
                let name = std::fs::read_to_string(format!("/proc/{pid}/comm"))
                    .map(|n| n.trim().to_owned())
                    .unwrap_or_default();
                out.push(ProcessReading {
                    pid,
                    parent,
                    name,
                    bytes: pages * page,
                });
            }
            for child in children.remove(&pid).unwrap_or_default() {
                queue.push((child, pid));
            }
        }
        out
    }

    pub fn physical_bytes() -> u64 {
        // SAFETY: no pointer is passed.
        let pages = unsafe { libc::sysconf(libc::_SC_PHYS_PAGES) };
        if pages > 0 {
            pages as u64 * page_size()
        } else {
            0
        }
    }

    pub fn end_process(pid: u32) -> bool {
        // SAFETY: a signal to a process id the watchdog read as Ordin's descendant.
        unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) == 0 }
    }
}

#[cfg(test)]
#[path = "memory_watch_tests.rs"]
mod tests;
