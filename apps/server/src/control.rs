//! The control socket and the `health` command (OrdinServer.md *Control socket*, Internal Logic 8).
//!
//! This build answers `health` and the team profile's setup steps (Internal Logic 9).

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
#[cfg(feature = "team-profile")]
use std::sync::Arc;
use std::time::Duration;

use ordin_journal::Journal;
use ordin_types::domain::ServerProfileKind;
use ordin_types::time::Timestamp;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio_util::sync::CancellationToken;

use crate::error::{
    ServerError, SERVER_CONTROL_REFUSED, SERVER_HEALTH_TIMEOUT, SERVER_NOT_RUNNING,
};
#[cfg(feature = "team-profile")]
use crate::setup::{SetupStep, Steps};

/// Read limit of one request line.
const MAX_REQUEST_BYTES: u64 = 64 * 1024;
/// `health` waits this long for the socket and the answer.
const HEALTH_WAIT: Duration = Duration::from_secs(5);
/// A setup step may wait for the Remote API to listen again.
#[cfg(feature = "team-profile")]
const SETUP_WAIT: Duration = Duration::from_secs(30);
/// The server answers `Healthy` when the Journal answers within this.
const JOURNAL_PING: Duration = Duration::from_secs(2);

// spec: ordin-desktop/components/OrdinServer#ControlRequest
// No `Debug`: a listening step carries a private key.
#[derive(Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum ControlRequest {
    Health,
    #[cfg(feature = "team-profile")]
    Setup {
        step: SetupStep,
    },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum ControlReply {
    /// Text the setup command prints, one line each.
    #[cfg(feature = "team-profile")]
    Ok {
        lines: Vec<String>,
    },
    Healthy {
        profile: ServerProfileKind,
        started_at: Timestamp,
    },
    Error {
        code: String,
        message: String,
    },
}

/// What the running server answers with.
#[derive(Clone)]
pub struct ControlState {
    pub journal: Journal,
    pub profile: ServerProfileKind,
    pub started_at: Timestamp,
    /// The user id a peer must have: the server's own.
    pub owner_uid: u32,
    #[cfg(feature = "team-profile")]
    pub setup: Option<Arc<Steps>>,
}

/// Binds `<data dir>/run/control.sock` (mode `0600`); a socket file left by an earlier run is
/// replaced (the data-root lock is held, so no other server uses it).
pub fn bind(path: &Path) -> std::io::Result<UnixListener> {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let listener = UnixListener::bind(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    Ok(listener)
}

/// Accepts connections until `stop`; one request per connection.
pub async fn serve(listener: UnixListener, state: ControlState, stop: CancellationToken) {
    loop {
        let stream = tokio::select! {
            _ = stop.cancelled() => return,
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => stream,
                Err(_) => continue,
            },
        };
        let state = state.clone();
        tokio::spawn(async move {
            answer(stream, &state).await;
        });
    }
}

async fn answer(mut stream: UnixStream, state: &ControlState) {
    // spec: ordin-desktop/components/OrdinServer#SERVER_CONTROL_REFUSED
    let peer = stream.peer_cred().map(|c| c.uid()).ok();
    if peer != Some(state.owner_uid) {
        tracing::warn!(
            component = "server",
            code = SERVER_CONTROL_REFUSED,
            "control_refused"
        );
        let _ = write_reply(&mut stream, &refused()).await;
        return;
    }
    let (read, mut write) = stream.split();
    // Wiped after use: a listening step carries a private key.
    #[cfg(feature = "team-profile")]
    let mut line = zeroize::Zeroizing::new(Vec::with_capacity(MAX_REQUEST_BYTES as usize + 1));
    #[cfg(not(feature = "team-profile"))]
    let mut line = Vec::new();
    let mut reader = BufReader::new(read.take(MAX_REQUEST_BYTES + 1));
    let asked = tokio::time::timeout(HEALTH_WAIT, reader.read_until(b'\n', &mut line)).await;
    if !matches!(asked, Ok(Ok(_))) || line.len() as u64 > MAX_REQUEST_BYTES {
        return;
    }
    // A request that is not one `ControlRequest` line is refused as another user's would be.
    // spec: ordin-desktop/components/OrdinServer#SRV-WR-4
    let reply = match serde_json::from_slice::<ControlRequest>(&line) {
        Ok(ControlRequest::Health) => {
            if state.journal.ping(JOURNAL_PING).await {
                ControlReply::Healthy {
                    profile: state.profile,
                    started_at: state.started_at,
                }
            } else {
                // The Journal not answering in time reads as the health timeout (SRV-WR-4).
                health_timeout_reply()
            }
        }
        #[cfg(feature = "team-profile")]
        Ok(ControlRequest::Setup { step }) => match &state.setup {
            Some(steps) => match steps.run(step).await {
                Ok(lines) => ControlReply::Ok { lines },
                Err(e) => ControlReply::Error {
                    code: e.code.to_owned(),
                    message: e.message,
                },
            },
            None => refused(),
        },
        Err(_) => refused(),
    };
    let mut text = serde_json::to_vec(&reply).unwrap_or_default();
    text.push(b'\n');
    let _ = write.write_all(&text).await;
}

fn refused() -> ControlReply {
    ControlReply::Error {
        code: SERVER_CONTROL_REFUSED.to_owned(),
        message: "Refused.".to_owned(),
    }
}

fn health_timeout_reply() -> ControlReply {
    ControlReply::Error {
        code: SERVER_HEALTH_TIMEOUT.to_owned(),
        message: health_timeout().message,
    }
}

async fn write_reply(stream: &mut UnixStream, reply: &ControlReply) -> std::io::Result<()> {
    let mut text = serde_json::to_vec(reply).map_err(std::io::Error::other)?;
    text.push(b'\n');
    stream.write_all(&text).await
}

fn not_running() -> ServerError {
    ServerError::named(
        SERVER_NOT_RUNNING,
        "No ordin server answers on this data directory.",
    )
}

fn health_timeout() -> ServerError {
    ServerError::named(
        SERVER_HEALTH_TIMEOUT,
        "The ordin server did not answer within 5 seconds.",
    )
}

/// `ordin-server health`: `Ok` when the running server answers `Healthy`.
// spec: ordin-desktop/components/OrdinServer#SERVER_HEALTH_TIMEOUT
pub async fn health(socket: &Path) -> Result<(), ServerError> {
    let asked = async {
        let mut stream = UnixStream::connect(socket)
            .await
            .map_err(|_| not_running())?;
        stream
            .write_all(b"{\"op\":\"health\"}\n")
            .await
            .map_err(|_| not_running())?;
        let mut line = Vec::new();
        let mut reader = BufReader::new((&mut stream).take(MAX_REQUEST_BYTES));
        reader
            .read_until(b'\n', &mut line)
            .await
            .map_err(|_| not_running())?;
        if line.is_empty() {
            return Err(not_running());
        }
        match serde_json::from_slice::<ControlReply>(&line) {
            Ok(ControlReply::Healthy { .. }) => Ok(()),
            Ok(ControlReply::Error { code, .. }) if code == SERVER_HEALTH_TIMEOUT => {
                Err(health_timeout())
            }
            _ => Err(not_running()),
        }
    };
    match tokio::time::timeout(HEALTH_WAIT, asked).await {
        Ok(outcome) => outcome,
        Err(_) => Err(health_timeout()),
    }
}

/// Sends a setup step to the running server and returns the lines to print.
#[cfg(feature = "team-profile")]
pub async fn setup(socket: &Path, step: SetupStep) -> Result<Vec<String>, ServerError> {
    let unanswered = || ServerError::unexpected("The ordin server did not finish that. Try again.");
    // The lock is held and nothing listens: the server is starting or stopping, or another setup
    // command runs.
    let mut stream = UnixStream::connect(socket)
        .await
        .map_err(|_| not_running())?;
    let asked = async {
        let mut request = zeroize::Zeroizing::new(
            serde_json::to_vec(&ControlRequest::Setup { step }).map_err(|_| unanswered())?,
        );
        request.push(b'\n');
        stream.write_all(&request).await.map_err(|_| unanswered())?;
        let mut line = Vec::new();
        BufReader::new(&mut stream)
            .read_until(b'\n', &mut line)
            .await
            .map_err(|_| unanswered())?;
        match serde_json::from_slice::<ControlReply>(&line) {
            Ok(ControlReply::Ok { lines }) => Ok(lines),
            Ok(ControlReply::Error { code, message }) => {
                Err(match ordin_types::error_registry::lookup(&code) {
                    Some(entry) => ServerError::named(entry.code, message),
                    None => ServerError::unexpected(message),
                })
            }
            _ => Err(unanswered()),
        }
    };
    tokio::time::timeout(SETUP_WAIT, asked)
        .await
        .unwrap_or_else(|_| Err(unanswered()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Arc;

    use ordin_journal::{
        ApplyMode, Datastore, DatastoreConfig, JournalOptions, MigrationRegistry, SystemClock,
        MIGRATIONS,
    };

    fn temp() -> PathBuf {
        // Short: a socket path is limited to about 100 bytes.
        let dir = std::env::temp_dir().join(format!(
            "oc-{}",
            &ordin_types::id::ServerProfileId::new().to_string()[24..]
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    async fn journal(dir: &Path) -> Journal {
        let store = Datastore::open(DatastoreConfig::Sqlite {
            path: dir.join("ordin.db"),
            backup_dir: dir.join("backups"),
        })
        .await
        .unwrap();
        let mut registry = MigrationRegistry::new();
        registry.register(MIGRATIONS).unwrap();
        registry
            .apply(&store, ApplyMode::ApplyPending)
            .await
            .unwrap();
        Journal::start(
            store,
            JournalOptions {
                automatic_pruning: false,
                prune_interval: Duration::from_secs(24 * 3600),
                clock: Arc::new(SystemClock),
            },
        )
        .await
        .unwrap()
    }

    async fn running(owner_uid: u32) -> (PathBuf, PathBuf, CancellationToken) {
        let dir = temp();
        let socket = dir.join("c.sock");
        let listener = bind(&socket).unwrap();
        let state = ControlState {
            journal: journal(&dir).await,
            profile: ServerProfileKind::Team,
            started_at: Timestamp::now(),
            owner_uid,
            #[cfg(feature = "team-profile")]
            setup: None,
        };
        let stop = CancellationToken::new();
        tokio::spawn(serve(listener, state, stop.clone()));
        (dir, socket, stop)
    }

    #[tokio::test]
    async fn health_answers_healthy_from_the_owner() {
        let (dir, socket, stop) = running(nix::unistd::geteuid().as_raw()).await;
        let mode = std::fs::metadata(&socket).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let started = std::time::Instant::now();
        health(&socket).await.unwrap();
        assert!(started.elapsed() < HEALTH_WAIT);
        stop.cancel();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn another_user_is_refused() {
        // The server's own id is made to differ from this process's, so the real peer check runs.
        let other = nix::unistd::geteuid().as_raw().wrapping_add(1);
        let (dir, socket, stop) = running(other).await;
        // The peer is refused on connection, before it sends anything.
        let mut stream = UnixStream::connect(&socket).await.unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).await.unwrap();
        assert_eq!(
            reply,
            "{\"result\":\"error\",\"code\":\"SERVER_CONTROL_REFUSED\",\"message\":\"Refused.\"}\n"
        );
        assert_eq!(health(&socket).await.unwrap_err().code, SERVER_NOT_RUNNING);
        stop.cancel();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn an_unknown_request_is_refused() {
        let (dir, socket, stop) = running(nix::unistd::geteuid().as_raw()).await;
        let mut stream = UnixStream::connect(&socket).await.unwrap();
        stream.write_all(b"{\"op\":\"restart\"}\n").await.unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).await.unwrap();
        assert!(reply.contains("SERVER_CONTROL_REFUSED"));
        stop.cancel();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn no_socket_is_not_running() {
        let dir = temp();
        let e = health(&dir.join("none.sock")).await.unwrap_err();
        assert_eq!(
            e.line(),
            "error[SERVER_NOT_RUNNING]: No ordin server answers on this data directory."
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn a_silent_server_is_a_health_timeout() {
        let dir = temp();
        let socket = dir.join("s.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        let _held = tokio::spawn(async move {
            let (_stream, _) = listener.accept().await.unwrap();
            std::future::pending::<()>().await;
        });
        let started = std::time::Instant::now();
        let e = health(&socket).await.unwrap_err();
        assert_eq!(
            e.line(),
            "error[SERVER_HEALTH_TIMEOUT]: The ordin server did not answer within 5 seconds."
        );
        assert!(started.elapsed() >= HEALTH_WAIT);
        let _ = std::fs::remove_dir_all(dir);
    }
}
