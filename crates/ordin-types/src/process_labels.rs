//! The process ids of agent sessions, for the desktop's memory watchdog (OrdinDesktop.md DSK-MW-2).
//! A harness adapter registers its CLI's process when it spawns it; the watchdog reads the labels to
//! say which run a growing process belongs to, and forgets the ids it no longer sees.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use crate::id::RunId;

/// What Ordin knows about one registered process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessLabel {
    pub run_id: RunId,
    /// The agent's name as the adapter knows it (Claude Code: the session's plug-in name).
    pub agent: String,
}

static LABELS: Mutex<Option<HashMap<u32, ProcessLabel>>> = Mutex::new(None);

/// Records that `pid` is the root process of `run_id`'s session.
// spec: ordin-desktop/components/OrdinDesktop#DSK-MW-2
pub fn register(pid: u32, run_id: RunId, agent: &str) {
    let mut labels = LABELS.lock().unwrap_or_else(PoisonError::into_inner);
    labels.get_or_insert_with(HashMap::new).insert(
        pid,
        ProcessLabel {
            run_id,
            agent: agent.chars().take(120).collect(),
        },
    );
}

/// Every registered process.
pub fn labels() -> HashMap<u32, ProcessLabel> {
    LABELS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .unwrap_or_default()
}

/// Forgets every registered process not in `alive`.
pub fn retain(alive: &dyn Fn(u32) -> bool) {
    let mut labels = LABELS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(labels) = labels.as_mut() {
        labels.retain(|pid, _| alive(*pid));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registered_labels_are_read_and_forgotten() {
        let run = RunId::new();
        register(4_000_001, run, "researcher");
        assert_eq!(labels().get(&4_000_001).map(|l| l.run_id), Some(run));
        retain(&|pid| pid != 4_000_001);
        assert!(!labels().contains_key(&4_000_001));
    }
}
