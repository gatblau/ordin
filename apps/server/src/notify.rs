//! systemd readiness and watchdog signals (OrdinServer.md Internal Logic 5, 7.1 and 11): one datagram
//! to `NOTIFY_SOCKET`, with no library.

use std::ffi::{OsStr, OsString};
use std::os::unix::net::UnixDatagram;
use std::time::Duration;

use ordin_journal::Journal;
use tokio_util::sync::CancellationToken;

use crate::error::SERVER_WATCHDOG_SEND_FAILED;

/// The watchdog signal is sent this often (Internal Logic 7.1).
const WATCHDOG_EVERY: Duration = Duration::from_secs(30);
/// Only when the Journal answers within this.
const WATCHDOG_PING: Duration = Duration::from_secs(5);

/// Sends `state` ("READY=1", "WATCHDOG=1", "STOPPING=1") to the socket systemd named: a path, or a
/// name in Linux's abstract namespace written with a leading `@`.
// spec: ordin-desktop/components/OrdinServer#SERVER_WATCHDOG_SEND_FAILED
pub fn notify(socket: &OsStr, state: &str) -> std::io::Result<()> {
    let sender = UnixDatagram::unbound()?;
    sender.set_nonblocking(true)?;
    #[cfg(target_os = "linux")]
    {
        use std::os::linux::net::SocketAddrExt as _;
        use std::os::unix::ffi::OsStrExt as _;
        if let Some(name) = socket.as_bytes().strip_prefix(b"@") {
            let address = std::os::unix::net::SocketAddr::from_abstract_name(name)?;
            return sender.send_to_addr(state.as_bytes(), &address).map(|_| ());
        }
    }
    sender.send_to(state.as_bytes(), socket).map(|_| ())
}

/// `notify` when systemd named a socket; a failed send is logged and changes nothing else.
pub fn tell(socket: Option<&OsString>, state: &str) {
    let Some(socket) = socket else {
        return;
    };
    if notify(socket, state).is_err() {
        tracing::warn!(
            component = "server",
            code = SERVER_WATCHDOG_SEND_FAILED,
            "notify_failed"
        );
    }
}

/// Every 30 s, `WATCHDOG=1` when the Journal answers within 5 s; otherwise nothing, so systemd
/// restarts a hung server. Until `stop`.
pub async fn watchdog(socket: OsString, journal: Journal, stop: CancellationToken) {
    let ping = || journal.ping(WATCHDOG_PING);
    beat(&socket, WATCHDOG_EVERY, ping, stop).await;
}

async fn beat<P, F>(socket: &OsString, every: Duration, ping: P, stop: CancellationToken)
where
    P: Fn() -> F,
    F: std::future::Future<Output = bool>,
{
    loop {
        tokio::select! {
            _ = stop.cancelled() => return,
            _ = tokio::time::sleep(every) => {}
        }
        if ping().await {
            tell(Some(socket), "WATCHDOG=1");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    fn socket() -> (UnixDatagram, OsString) {
        let id = uuid::Uuid::now_v7().simple().to_string();
        let path = std::env::temp_dir().join(format!("on-{}", &id[20..]));
        let receiver = UnixDatagram::bind(&path).unwrap();
        receiver
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        (receiver, path.into_os_string())
    }

    fn next(receiver: &UnixDatagram) -> std::io::Result<String> {
        let mut buf = [0u8; 64];
        receiver
            .recv(&mut buf)
            .map(|n| String::from_utf8_lossy(&buf[..n]).into_owned())
    }

    #[test]
    fn a_state_is_one_datagram() {
        let (receiver, path) = socket();
        notify(&path, "READY=1").unwrap();
        assert_eq!(next(&receiver).unwrap(), "READY=1");
    }

    #[test]
    fn a_socket_that_is_gone_is_an_error_and_tell_only_logs_it() {
        let gone = OsString::from("/no/such/socket");
        assert!(notify(&gone, "READY=1").is_err());
        tell(Some(&gone), "READY=1");
        tell(None, "READY=1");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn an_abstract_socket_is_reached() {
        use std::os::linux::net::SocketAddrExt as _;
        let name = format!("ordin-{}", uuid::Uuid::now_v7());
        let address = std::os::unix::net::SocketAddr::from_abstract_name(name.as_bytes()).unwrap();
        let receiver = UnixDatagram::bind_addr(&address).unwrap();
        notify(OsStr::new(&format!("@{name}")), "STOPPING=1").unwrap();
        assert_eq!(next(&receiver).unwrap(), "STOPPING=1");
    }

    #[tokio::test]
    async fn the_watchdog_signal_stops_while_the_journal_does_not_answer() {
        let (receiver, path) = socket();
        let answers = std::sync::Arc::new(AtomicBool::new(false));
        let stop = CancellationToken::new();
        let task = tokio::spawn({
            let (answers, stop) = (answers.clone(), stop.clone());
            async move {
                let ping = || async { answers.load(Ordering::SeqCst) };
                beat(&path, Duration::from_millis(20), ping, stop).await;
            }
        });
        tokio::time::sleep(Duration::from_millis(200)).await;
        receiver.set_nonblocking(true).unwrap();
        assert!(next(&receiver).is_err(), "no signal from a hung server");
        answers.store(true, Ordering::SeqCst);
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(next(&receiver).unwrap(), "WATCHDOG=1");
        stop.cancel();
        task.await.unwrap();
    }
}
