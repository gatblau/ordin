//! Run markers: a start and an end mark for every sandbox call, handed to whatever the program
//! registers (the desktop's flight recorder). A run that takes the whole process down leaves its
//! start mark without an end mark, so the next start can name it.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use ordin_types::RunId;

/// What is known about a run when it starts: never the code itself, only its size and digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunStarted {
    pub run_id: RunId,
    pub tool: String,
    /// Calls in progress, this one included.
    pub active: usize,
    pub code_bytes: usize,
    pub code_sha256: String,
}

/// Receives the marks. Implementations write synchronously and must not block for long.
pub trait RunMarkers: Send + Sync {
    fn started(&self, run: &RunStarted);
    fn ended(&self, run_id: RunId, active: usize);
}

static MARKERS: OnceLock<Arc<dyn RunMarkers>> = OnceLock::new();
static ACTIVE: AtomicUsize = AtomicUsize::new(0);

/// Registers the receiver; the first registration wins.
pub fn set_run_markers(markers: Arc<dyn RunMarkers>) {
    let _ = MARKERS.set(markers);
}

/// Marks the start and returns the number of calls in progress, this one included.
pub(crate) fn start(run_id: RunId, tool: &str, code: &str, code_sha256: &str) -> usize {
    let active = ACTIVE.fetch_add(1, Ordering::SeqCst) + 1;
    if let Some(m) = MARKERS.get() {
        m.started(&RunStarted {
            run_id,
            tool: tool.to_owned(),
            active,
            code_bytes: code.len(),
            code_sha256: code_sha256.to_owned(),
        });
    }
    active
}

/// Marks the end of a run `start` marked.
pub(crate) fn end(run_id: RunId) {
    let active = ACTIVE.fetch_sub(1, Ordering::SeqCst).saturating_sub(1);
    if let Some(m) = MARKERS.get() {
        m.ended(run_id, active);
    }
}
