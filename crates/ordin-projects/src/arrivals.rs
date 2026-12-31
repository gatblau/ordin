//! Giving up a Git download from a host that has gone silent.
//!
//! libgit2 waits for a host without end. Its own limits are process-wide and `unsafe`, and its Windows
//! HTTPS transport does not read them, so the wait is bounded from outside. A download that keeps
//! arriving is never cut short, however long it takes.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What a download has received so far, told by its `transfer_progress` callback.
#[derive(Clone, Default)]
pub struct Arrivals(Arc<State>);

#[derive(Default)]
struct State {
    /// Changes whenever something arrives.
    received: AtomicU64,
    /// Everything has arrived: what is left is work on this computer.
    whole: AtomicBool,
    given_up: AtomicBool,
}

impl Arrivals {
    /// To be called in `transfer_progress`; `false`, its answer, ends the download.
    pub fn note(&self, stats: &git2::Progress<'_>) -> bool {
        self.record(
            stats.received_objects() as u64 + stats.received_bytes() as u64,
            stats.total_objects() > 0 && stats.received_objects() >= stats.total_objects(),
        );
        !self.given_up()
    }

    fn record(&self, received: u64, whole: bool) {
        self.0.received.store(received, Ordering::SeqCst);
        self.0.whole.store(whole, Ordering::SeqCst);
    }

    /// Nothing arrived for the limit, and nobody waits for the download any more.
    pub fn given_up(&self) -> bool {
        self.0.given_up.load(Ordering::SeqCst)
    }

    /// Returns once nothing has arrived for `limit`; never, once everything has.
    async fn silence(&self, limit: Duration) {
        let step = (limit / 4).max(Duration::from_millis(10));
        let mut last = self.0.received.load(Ordering::SeqCst);
        let mut since = Instant::now();
        loop {
            tokio::time::sleep(step).await;
            if self.0.whole.load(Ordering::SeqCst) {
                std::future::pending::<()>().await;
            }
            let now = self.0.received.load(Ordering::SeqCst);
            if now != last {
                last = now;
                since = Instant::now();
            } else if since.elapsed() >= limit {
                return;
            }
        }
    }
}

/// Runs `download` on a blocking thread. `None` once nothing has arrived for `limit`: the download is
/// told to stop, and its thread ends when the host answers or the connection does.
pub async fn unless_silent<T, F>(
    limit: Duration,
    arrivals: Arrivals,
    download: F,
) -> Result<Option<T>, tokio::task::JoinError>
where
    T: Send + 'static,
    F: FnOnce(Arrivals) -> T + Send + 'static,
{
    let told = arrivals.clone();
    let mut task = tokio::task::spawn_blocking(move || download(told));
    tokio::select! {
        biased;
        ended = &mut task => ended.map(Some),
        () = arrivals.silence(limit) => {
            arrivals.0.given_up.store(true, Ordering::SeqCst);
            crate::log::git_network_timed_out(limit.as_millis() as u64);
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: Duration = Duration::from_millis(400);

    #[tokio::test]
    async fn a_silent_download_is_given_up() {
        let arrivals = Arrivals::default();
        let started = Instant::now();
        let ended = unless_silent(LIMIT, arrivals.clone(), |_| {
            std::thread::sleep(LIMIT * 5);
        })
        .await
        .unwrap();
        assert!(ended.is_none() && arrivals.given_up());
        assert!(started.elapsed() >= LIMIT && started.elapsed() < LIMIT * 5);
    }

    #[tokio::test]
    async fn a_slow_download_that_keeps_arriving_is_not() {
        let ended = unless_silent(LIMIT, Arrivals::default(), |arrivals| {
            for n in 1..=20 {
                arrivals.record(n, false);
                std::thread::sleep(LIMIT / 8);
            }
            7
        })
        .await
        .unwrap();
        assert_eq!(ended, Some(7));
    }

    #[tokio::test]
    async fn long_work_after_everything_arrived_is_not() {
        let ended = unless_silent(LIMIT, Arrivals::default(), |arrivals| {
            arrivals.record(9, true);
            std::thread::sleep(LIMIT * 3);
            7
        })
        .await
        .unwrap();
        assert_eq!(ended, Some(7));
    }
}
