//! The orderly stop's signals and bounded steps (OrdinServer.md Internal Logic 11).

use std::future::Future;
use std::time::Duration;

use tokio::signal::unix::{signal, SignalKind};

use crate::error::{ServerError, EXIT_INTERRUPTED, EXIT_TERMINATED, SERVER_SHUTDOWN_STEP_TIMEOUT};

/// Every stop step but the Remote API's and the Channel Gateway's is bounded by this.
pub const STEP_BOUND: Duration = Duration::from_secs(2);

/// The signal that began the stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopSignal {
    Term,
    Int,
}

impl StopSignal {
    pub fn name(self) -> &'static str {
        match self {
            StopSignal::Term => "SIGTERM",
            StopSignal::Int => "SIGINT",
        }
    }
}

/// The handlers, installed before the program reports itself ready so no signal is missed.
pub struct Signals {
    term: tokio::signal::unix::Signal,
    int: tokio::signal::unix::Signal,
}

impl Signals {
    pub fn install() -> Result<Signals, ServerError> {
        let failed = |_| ServerError::unexpected("the stop signals cannot be caught");
        Ok(Signals {
            term: signal(SignalKind::terminate()).map_err(failed)?,
            int: signal(SignalKind::interrupt()).map_err(failed)?,
        })
    }

    /// Waits for `SIGTERM` or `SIGINT`; after it, a second signal ends the process at once with
    /// status 130 (`SIGINT`) or 143 (`SIGTERM`) (Internal Logic 11.3).
    pub async fn first(mut self) -> StopSignal {
        let first = tokio::select! {
            _ = self.term.recv() => StopSignal::Term,
            _ = self.int.recv() => StopSignal::Int,
        };
        tokio::spawn(async move {
            let status = tokio::select! {
                _ = self.term.recv() => EXIT_TERMINATED,
                _ = self.int.recv() => EXIT_INTERRUPTED,
            };
            std::process::exit(i32::from(status));
        });
        first
    }
}

/// Runs one stop step within `bound`; an overrun is logged `SERVER_SHUTDOWN_STEP_TIMEOUT` and the
/// next step runs.
pub async fn step(name: &'static str, bound: Duration, work: impl Future<Output = ()>) {
    if tokio::time::timeout(bound, work).await.is_err() {
        tracing::warn!(
            component = "server",
            step = name,
            code = SERVER_SHUTDOWN_STEP_TIMEOUT,
            "shutdown_step_timeout"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_overrunning_step_ends_at_its_bound() {
        let started = std::time::Instant::now();
        step("test", Duration::from_millis(50), std::future::pending()).await;
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[tokio::test]
    async fn a_quick_step_runs_to_its_end() {
        let mut done = false;
        step("test", STEP_BOUND, async { done = true }).await;
        assert!(done);
    }
}
