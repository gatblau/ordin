//! A team server set up with the program's own setup commands and run as a process, and real desktop
//! Server Connectors paired with it over HTTPS. The including test binary declares the Remote API's
//! test support as `mod remote`.
// Each suite uses part of it.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Child, Output};
use std::time::{Duration, Instant};

use nix::sys::signal::{kill, Signal};
use nix::unistd::Pid;
use ordin_server_connector::ServerEvent;
use ordin_service_api::commands::ConnectServer;
use ordin_service_api::ServiceEvent;
use ordin_types::{BackendId, TeamId, WorkspaceId};
use serde_json::{json, Value};
use sqlx::Connection as _;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::remote;
use crate::support;

/// A data root and an empty database for a team server.
pub struct Site {
    pub data: PathBuf,
    pub url: String,
    vars: Vec<(&'static str, String)>,
    child: Option<Child>,
}

impl Drop for Site {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

pub fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

impl Site {
    pub async fn new() -> Site {
        let data = support::data_root();
        let (url, url_file) = support::pg_url_file(&data).await;
        let key = support::secrets_key_file(&data);
        let vars = vec![
            (
                "ORDIN_TEAM_DATABASE_URL_FILE",
                url_file.display().to_string(),
            ),
            ("ORDIN_SECRETS_KEY_FILE", key.display().to_string()),
            ("PATH", "/usr/bin:/bin".to_owned()),
        ];
        Site {
            data,
            url,
            vars,
            child: None,
        }
    }

    pub fn vars(&self) -> Vec<(&str, &str)> {
        self.vars.iter().map(|(k, v)| (*k, v.as_str())).collect()
    }

    pub fn run(&self, args: &[&str]) -> Output {
        support::run(&self.data, args, &self.vars())
    }

    /// `ordin-server setup …`; its printed lines.
    pub fn setup(&self, args: &[&str]) -> Vec<String> {
        let out = self.run(&[&["setup"], args].concat());
        assert_eq!(
            out.status.code(),
            Some(0),
            "{args:?}: {}",
            support::stderr(&out)
        );
        stdout(&out).lines().map(str::to_owned).collect()
    }

    /// `ordin-server setup …`, refused; the one line on standard error.
    pub fn refused(&self, args: &[&str]) -> String {
        let out = self.run(&[&["setup"], args].concat());
        assert_ne!(out.status.code(), Some(0), "{args:?}: {}", stdout(&out));
        assert_eq!(stdout(&out), "", "{args:?}");
        support::stderr(&out).trim().to_owned()
    }

    /// `setup listen` on a free loopback port with the committed certificate.
    pub fn listen(&self) -> u16 {
        let (certificate, key) = self.pem_files();
        let port = remote::free_port();
        self.setup(&[
            "listen",
            "--address",
            "127.0.0.1",
            "--port",
            &port.to_string(),
            "--certificate",
            certificate.to_str().unwrap(),
            "--key",
            key.to_str().unwrap(),
        ]);
        port
    }

    pub fn pem_files(&self) -> (PathBuf, PathBuf) {
        let (certificate, key) = (
            self.data.with_extension("crt.pem"),
            self.data.with_extension("key.pem"),
        );
        std::fs::write(&certificate, remote::chain_pem()).unwrap();
        std::fs::write(&key, remote::key_pem()).unwrap();
        (certificate, key)
    }

    /// `setup team invite`; the pairing line.
    pub fn invite(&self, team: &str, role: &str) -> String {
        let lines = self.setup(&["team", "invite", team, "--role", role]);
        assert_eq!(lines.len(), 2, "{lines:?}");
        lines[1].clone()
    }

    /// Set up for teams, listening, with `teams` created and the program running.
    pub async fn started(teams: &[&str]) -> Site {
        let mut site = Site::new().await;
        site.setup(&["profile", "team"]);
        site.listen();
        for team in teams {
            site.setup(&["team", "create", team]);
        }
        site.start();
        site
    }

    pub fn start(&mut self) {
        self.child = Some(support::start_and_wait(&self.data, &self.vars()));
    }

    /// SIGTERM, and the orderly end.
    pub fn stop(&mut self) {
        let mut child = self.child.take().expect("a running server");
        kill(Pid::from_raw(child.id() as i32), Signal::SIGTERM).unwrap();
        let status = support::wait_exit(&mut child, Duration::from_secs(20));
        assert_eq!(status.code(), Some(0));
    }

    pub async fn team_id(&self, name: &str) -> TeamId {
        let mut conn = sqlx::PgConnection::connect(&self.url).await.unwrap();
        let id = sqlx::query_scalar("SELECT team_id FROM team_core.teams WHERE name = $1")
            .bind(name)
            .fetch_one(&mut conn)
            .await
            .unwrap();
        conn.close().await.unwrap();
        TeamId(id)
    }
}

/// Every file under `dir` whose name ends with `suffix`.
pub fn files_ending(dir: &Path, suffix: &str) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_str().unwrap().ends_with(suffix))
        .collect()
}

/// A paired desktop: the real connector, and what its stream delivers.
pub struct Member {
    pub desktop: remote::Desktop,
    pub backend: BackendId,
    pub events: mpsc::Receiver<ServerEvent>,
    cancel: CancellationToken,
    /// Nothing was read from the open stream yet: only there may a reset stand, the start of a stream
    /// with no journal sequence to resume from (RemoteApi.md Internal Logic 9.3).
    fresh: bool,
}

impl Member {
    pub async fn paired(line: &str) -> Member {
        let desktop = remote::Desktop::new().await;
        let (events, cancel) = listen(&desktop).await;
        let view = desktop
            .connector
            .connect(ConnectServer::PairingLine {
                line: line.to_owned(),
            })
            .await
            .expect("pair");
        let member = Member {
            backend: view.backend.expect("a backend"),
            desktop,
            events,
            cancel,
            fresh: true,
        };
        member.connected().await;
        member
    }

    /// Waits until the event stream is open.
    pub async fn connected(&self) {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let views = self.desktop.connector.list().await.unwrap();
            if serde_json::to_value(views[0].state).unwrap() == json!("connected") {
                return;
            }
            assert!(Instant::now() < deadline, "not connected: {views:?}");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// The desktop program closes; its connector is gone until `reopen`.
    pub fn close(&mut self) {
        self.cancel.cancel();
    }

    pub async fn reopen(&mut self) {
        self.desktop.restart();
        (self.events, self.cancel) = listen(&self.desktop).await;
        self.fresh = true;
        self.connected().await;
    }

    /// One command through the connector; the reply's `result`, or the error's code.
    pub async fn call(&self, command: &str, input: Value) -> Result<Value, String> {
        self.ask(command, input, Duration::from_secs(20))
            .await
            .map_err(|error| error["code"].as_str().unwrap().to_owned())
    }

    /// `call` with a deadline of its own; a refusal is the whole error object.
    pub async fn ask(&self, command: &str, input: Value, within: Duration) -> Result<Value, Value> {
        let meta = ordin_service_api::command(command).expect("a catalogue row");
        let body = remote::envelope(command, self.backend, input);
        let reply = self
            .desktop
            .connector
            .send_command(self.backend, meta, body.into(), Instant::now() + within)
            .await
            .expect("a reply");
        let mut reply: Value = serde_json::from_slice(&reply).unwrap();
        match reply.get_mut("error").filter(|e| !e.is_null()) {
            Some(error) => Err(error.take()),
            None => Ok(reply["result"].take()),
        }
    }

    /// Publishes one page; the team's new revision.
    pub async fn publish(&self, team: TeamId, title: &str) -> i64 {
        let published = self.call("team_sync.publish", publish(team, title)).await;
        published.expect("published")["revision"].as_i64().unwrap()
    }

    /// The next `team_revision` within 5 s: its team and revision.
    pub async fn team_revision(&mut self) -> (TeamId, i64) {
        let until = tokio::time::Instant::now() + Duration::from_secs(5);
        loop {
            let event = tokio::time::timeout_at(until, self.events.recv())
                .await
                .expect("no team_revision within 5 s")
                .expect("the stream ended");
            let first = std::mem::take(&mut self.fresh);
            match event {
                ServerEvent::Event { envelope, .. } => {
                    if let ServiceEvent::TeamRevision {
                        team_id, revision, ..
                    } = &envelope.event
                    {
                        return (*team_id, revision.0);
                    }
                }
                ServerEvent::Reset { .. } if first => {}
                ServerEvent::Reset { .. } => panic!("the stream reported a gap"),
            }
        }
    }
}

async fn listen(desktop: &remote::Desktop) -> (mpsc::Receiver<ServerEvent>, CancellationToken) {
    let (tx, rx) = mpsc::channel(256);
    let cancel = CancellationToken::new();
    desktop.connector.start(tx, cancel.clone()).await.unwrap();
    (rx, cancel)
}

pub fn publish(team: TeamId, title: &str) -> Value {
    json!({
        "team_id": team,
        "change_set": {
            "id": ordin_types::TeamChangeSetId::new(),
            "function": "workspace",
            "workspace_id": WorkspaceId::new(),
            "author": "Ana (ANA-MBP)",
            "changes": [{
                "item_id": ordin_types::TeamItemId::new(),
                "item_kind": "knowledge_page",
                "content": { "title": title, "body": "text" },
            }],
        },
    })
}
