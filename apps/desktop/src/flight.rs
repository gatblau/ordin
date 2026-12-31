//! The flight recorder: a small file of start, run, panic, signal and shutdown marks, each
//! written straight to disk rather than through the buffered log writer. A process that dies
//! abruptly loses its last log lines; it cannot lose these. On the next start the previous file is
//! read and, when it has no shutdown mark, a `previous_exit_unclean` line names what was in flight.
//!
//! Marks carry identifiers, counts and digests only, never text being handled (Logging.md L-1).

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use ordin_types::RunId;

/// The file, inside the data folder.
pub const FILE_NAME: &str = "flight.log";

struct Recorder {
    file: Mutex<File>,
}

static RECORDER: OnceLock<Recorder> = OnceLock::new();

/// What the previous process left behind.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Previous {
    /// The previous process wrote a start mark.
    pub started: bool,
    /// It wrote a shutdown mark: it ended through the program's own quit path.
    pub shut_down: bool,
    /// The version it was.
    pub version: String,
    /// Its last mark, whatever it was.
    pub last_line: String,
    /// Runs it started and never ended, in start order: `run_id tool active code_bytes`.
    pub open_runs: Vec<String>,
    /// Fatal signals it recorded, as numbers.
    pub signals: Vec<i32>,
    /// Panic locations it recorded.
    pub panics: Vec<String>,
}

impl Previous {
    /// True when the previous process started and did not reach its own shutdown.
    pub fn unclean(&self) -> bool {
        self.started && !self.shut_down
    }
}

/// Reads a previous file's text.
pub fn analyse(text: &str) -> Previous {
    let mut p = Previous::default();
    let mut open: Vec<(String, String)> = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        p.last_line = line.to_owned();
        let mut words = line.split_whitespace();
        let _time = words.next();
        let kind = words.next().unwrap_or_default();
        let fields: Vec<&str> = words.collect();
        let field = |name: &str| {
            fields
                .iter()
                .find_map(|f| f.strip_prefix(name).and_then(|r| r.strip_prefix('=')))
                .unwrap_or_default()
                .to_owned()
        };
        match kind {
            "start" => {
                p.started = true;
                p.version = field("version");
            }
            "run_start" => {
                let id = field("run");
                let detail = format!(
                    "{id} tool={} active={} code_bytes={}",
                    field("tool"),
                    field("active"),
                    field("code_bytes")
                );
                open.push((id, detail));
            }
            "run_end" => {
                let id = field("run");
                if let Some(i) = open.iter().position(|(r, _)| *r == id) {
                    open.remove(i);
                }
            }
            "panic" => p.panics.push(field("at")),
            "signal" => {
                if let Ok(n) = field("n").parse() {
                    p.signals.push(n);
                }
            }
            "shutdown" => p.shut_down = true,
            _ => {}
        }
    }
    p.open_runs = open.into_iter().map(|(_, d)| d).collect();
    p
}

/// Reads the previous file, starts a fresh one with a start mark, and installs the signal marks.
/// Returns what the previous process left, or `None` when there was no previous file.
pub fn open(data_root: &Path, version: &str) -> Option<Previous> {
    let path = path(data_root);
    let previous = std::fs::read_to_string(&path).ok().map(|t| analyse(&t));
    let file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&path)
        .ok()?;
    let mut file = file;
    write_line(
        &mut file,
        &format!("start pid={} version={}", std::process::id(), version),
    );
    #[cfg(unix)]
    signals::install(&file);
    let _ = RECORDER.set(Recorder {
        file: Mutex::new(file),
    });
    previous
}

/// The file's path.
pub fn path(data_root: &Path) -> PathBuf {
    data_root.join(FILE_NAME)
}

/// Writes one mark and makes it durable. Never blocks on a held lock (a panic can arrive while
/// another mark is being written): the mark is dropped instead.
fn mark(text: &str) {
    let Some(r) = RECORDER.get() else { return };
    let Ok(mut file) = r.file.try_lock() else {
        return;
    };
    write_line(&mut file, text);
}

fn write_line(file: &mut File, text: &str) {
    let line = format!(
        "{} {}\n",
        chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ"),
        text
    );
    if file.write_all(line.as_bytes()).is_ok() {
        let _ = file.sync_data();
    }
}

/// The program reached its own shutdown.
pub fn shutdown(reason: &str) {
    mark(&format!("shutdown reason={reason}"));
}

/// A panic, by location only.
pub fn panic(location: &str) {
    let thread = std::thread::current();
    let name = thread.name().unwrap_or("unnamed").replace(' ', "_");
    let at = if location.is_empty() {
        "unknown"
    } else {
        location
    };
    mark(&format!("panic at={} thread={name}", at.replace(' ', "_")));
}

/// Sandbox run marks.
pub struct SandboxMarks;

impl ordin_sandbox_marks::RunMarkers for SandboxMarks {
    fn started(&self, run: &ordin_sandbox_marks::RunStarted) {
        mark(&format!(
            "run_start run={} tool={} active={} code_bytes={} code_sha256={}",
            run.run_id, run.tool, run.active, run.code_bytes, run.code_sha256
        ));
    }

    fn ended(&self, run_id: RunId, active: usize) {
        mark(&format!("run_end run={run_id} active={active}"));
    }
}

/// Registers the sandbox run marks.
pub fn register_sandbox_marks() {
    ordin_sandbox_marks::set_run_markers(Arc::new(SandboxMarks));
}

#[cfg(feature = "sandbox")]
use ordin_sandbox as ordin_sandbox_marks;

#[cfg(not(feature = "sandbox"))]
// Nothing sends a mark in such a build, so nothing calls these.
#[allow(dead_code)]
mod ordin_sandbox_marks {
    //! Without the sandbox there are no runs to mark; the same names keep one code path.
    use std::sync::Arc;

    use ordin_types::RunId;

    pub struct RunStarted {
        pub run_id: RunId,
        pub tool: String,
        pub active: usize,
        pub code_bytes: usize,
        pub code_sha256: String,
    }

    pub trait RunMarkers: Send + Sync {
        fn started(&self, run: &RunStarted);
        fn ended(&self, run_id: RunId, active: usize);
    }

    pub fn set_run_markers(_markers: Arc<dyn RunMarkers>) {}
}

/// Logs what the previous process left, when it did not shut down through the program.
pub fn report(previous: &Previous) {
    if !previous.unclean() {
        return;
    }
    tracing::warn!(
        component = "desktop",
        version = previous.version.as_str(),
        open_runs = previous.open_runs.join("; ").as_str(),
        signals = previous
            .signals
            .iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(",")
            .as_str(),
        panics = previous.panics.join("; ").as_str(),
        last_line = previous.last_line.as_str(),
        "previous_exit_unclean"
    );
}

#[cfg(unix)]
mod signals {
    //! Fatal signals: the handler writes one prebuilt line with `write(2)` (async-signal-safe), then
    //! hands the signal on to whatever handler was there before, so the process dies, or carries
    //! on, exactly as it would have. SIGKILL cannot be caught; a missing shutdown mark covers it.

    use std::fs::File;
    use std::os::fd::AsRawFd;
    use std::sync::atomic::{AtomicI32, Ordering};

    const SIGNALS: [libc::c_int; 7] = [
        libc::SIGSEGV,
        libc::SIGBUS,
        libc::SIGILL,
        libc::SIGFPE,
        libc::SIGABRT,
        libc::SIGTERM,
        libc::SIGHUP,
    ];
    const SLOTS: usize = 32;

    static FD: AtomicI32 = AtomicI32::new(-1);
    static mut PREVIOUS: [Option<libc::sigaction>; SLOTS] = [None; SLOTS];

    pub(super) fn install(file: &File) {
        // The handler writes through its own descriptor, so it never touches the Mutex.
        let Ok(dup) = file.try_clone() else { return };
        FD.store(dup.as_raw_fd(), Ordering::SeqCst);
        std::mem::forget(dup);
        for &sig in &SIGNALS {
            // SAFETY: sigaction with a zeroed, then filled, struct; the previous action is kept
            // before any signal can reach the new handler for this number.
            unsafe {
                let mut new: libc::sigaction = std::mem::zeroed();
                new.sa_sigaction = handler as *const () as usize;
                new.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
                libc::sigemptyset(&mut new.sa_mask);
                let mut old: libc::sigaction = std::mem::zeroed();
                if libc::sigaction(sig, &new, &mut old) == 0 {
                    (*std::ptr::addr_of_mut!(PREVIOUS))[sig as usize] = Some(old);
                }
            }
        }
    }

    extern "C" fn handler(sig: libc::c_int, info: *mut libc::siginfo_t, ctx: *mut libc::c_void) {
        let fd = FD.load(Ordering::SeqCst);
        if fd >= 0 {
            let mut line = *b"0000-00-00T00:00:00.000Z signal n=00\n";
            let n = sig.clamp(0, 99) as u8;
            let len = line.len();
            line[len - 3] = b'0' + n / 10;
            line[len - 2] = b'0' + n % 10;
            // SAFETY: write(2) and fsync(2) are async-signal-safe; the buffer lives on this stack.
            unsafe {
                libc::write(fd, line.as_ptr().cast(), line.len());
                libc::fsync(fd);
            }
        }
        // SAFETY: PREVIOUS is written only during `install`, before this handler is reachable.
        let previous = unsafe {
            (*std::ptr::addr_of!(PREVIOUS))
                .get(sig as usize)
                .copied()
                .flatten()
        };
        match previous {
            Some(old) if old.sa_sigaction == libc::SIG_IGN => {}
            Some(old) if old.sa_sigaction != libc::SIG_DFL => {
                // SAFETY: calling the handler that was installed before ours, the way it asked to
                // be called.
                unsafe {
                    if old.sa_flags & libc::SA_SIGINFO != 0 {
                        let f: extern "C" fn(libc::c_int, *mut libc::siginfo_t, *mut libc::c_void) =
                            std::mem::transmute(old.sa_sigaction);
                        f(sig, info, ctx);
                    } else {
                        let f: extern "C" fn(libc::c_int) = std::mem::transmute(old.sa_sigaction);
                        f(sig);
                    }
                }
            }
            _ => {
                // The default action: restore it and raise again, so the process ends (and macOS
                // writes its crash report) exactly as it would have without this handler.
                // SAFETY: signal(3) and raise(3) are async-signal-safe.
                unsafe {
                    libc::signal(sig, libc::SIG_DFL);
                    libc::raise(sig);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUN_A: &str = "01a25aa0-c40f-7206-bb8c-2bce8d08c88d";
    const RUN_B: &str = "01a25a9d-1ec7-745d-b14b-0515bb7c16a7";

    fn t(lines: &[&str]) -> Previous {
        analyse(&lines.join("\n"))
    }

    #[test]
    fn clean_shutdown_is_not_unclean() {
        let p = t(&[
            "2026-12-09T11:00:00.000Z start pid=1 version=0.2.1",
            "2026-12-09T11:01:00.000Z shutdown reason=person_quit",
        ]);
        assert!(p.started && p.shut_down && !p.unclean());
        assert_eq!(p.version, "0.2.1");
    }

    #[test]
    fn missing_shutdown_is_unclean_and_names_the_open_run() {
        let p = t(&[
            "2026-12-09T11:00:00.000Z start pid=1 version=0.2.1",
            &format!("2026-12-09T11:00:01.000Z run_start run={RUN_B} tool=python_sandbox active=1 code_bytes=10 code_sha256=ab"),
            &format!("2026-12-09T11:00:02.000Z run_end run={RUN_B} active=0"),
            &format!("2026-12-09T11:00:03.000Z run_start run={RUN_A} tool=python_sandbox active=1 code_bytes=42 code_sha256=cd"),
            &format!("2026-12-09T11:00:03.004Z run_start run={RUN_A} tool=python_sandbox active=2 code_bytes=42 code_sha256=cd"),
        ]);
        assert!(p.unclean());
        assert_eq!(
            p.open_runs,
            vec![
                format!("{RUN_A} tool=python_sandbox active=1 code_bytes=42"),
                format!("{RUN_A} tool=python_sandbox active=2 code_bytes=42"),
            ]
        );
        assert!(p.last_line.contains("active=2"));
    }

    #[test]
    fn signals_and_panics_are_collected() {
        let p = t(&[
            "2026-12-09T11:00:00.000Z start pid=1 version=0.2.1",
            "2026-12-09T11:00:01.000Z panic at=src/x.rs:3 thread=tokio-runtime-worker",
            "0000-00-00T00:00:00.000Z signal n=11",
        ]);
        assert_eq!(p.signals, vec![11]);
        assert_eq!(p.panics, vec!["src/x.rs:3"]);
        assert!(p.unclean());
    }

    #[test]
    fn empty_or_unknown_text_is_not_unclean() {
        assert!(!analyse("").unclean());
        assert!(!analyse("garbage line\n\n").unclean());
    }

    #[test]
    fn open_writes_a_start_mark_and_reads_the_previous_file() {
        let dir = std::env::temp_dir().join(format!("ordin-flight-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            path(&dir),
            "2026-12-09T11:00:00.000Z start pid=9 version=0.1\n",
        )
        .unwrap();
        let previous = open(&dir, "0.2").expect("previous file");
        assert!(previous.unclean());
        // The start mark is written before the recorder is shared, so this holds even when
        // another test in the same process opened a recorder first.
        let now = std::fs::read_to_string(path(&dir)).unwrap();
        assert!(now.contains(" start pid=") && now.contains("version=0.2"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
