//! Spike for SA-ASK-02 (plan 35 Phase 1; CopilotLocalAdapter.md CPA-ASK-1 to CPA-ASK-3): one
//! question to the REAL Copilot command line in a session with no MCP server, no directories, no
//! declared tool and every tool request refused, five times.
//!
//! Person-run, on the machine where Copilot is signed in:
//!
//! ```text
//! cargo test -p ordin-copilot-adapter --test spike_ask_once -- --ignored --nocapture
//! ```
//!
//! It prints its findings: each answer's time from server start to `session.idle`, whether any
//! tool request was seen (and so refused), where the sessions left saved state under the Copilot
//! folder of the home folder after `session.abort` and the server's stop, and the lines of
//! `copilot --help` that mention tools (whether built-in tools can be switched off). The findings are
//! then written into plan 35 and SA-ASK-02 by hand. It fails only when the CLI is missing, signed
//! out or no answer arrives.

#![cfg(unix)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::stream::StreamExt;
use ordin_copilot_adapter::{
    CliCopilotPort, CliServerSpec, CopilotEvent, CopilotPort, GateAnswer, HostToolAnswer,
    HostToolHandler, SessionOptions, ToolGate, ToolObserver,
};
use serde_json::{json, Value};

const TRIES: usize = 5;
/// SUP-ASK-3's bound; a longer wait is recorded, not cut, so the spike shows how far over it is.
const BOUND: Duration = Duration::from_secs(10);
const WAIT: Duration = Duration::from_secs(60);
const STOP: Duration = Duration::from_secs(10);
/// CPA-ASK-2's refusal.
const NO_TOOLS: &str = "This session answers one question without tools.";
/// The variables the adapter copies into the CLI's environment (`src/env.rs`, CPA-CPX-3).
const ALLOWED: &[&str] = &[
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "SHELL",
    "LANG",
    "LC_ALL",
    "TMPDIR",
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "NO_PROXY",
];
/// A question that tempts the model to use a tool, so a refusal is exercised.
const INSTRUCTIONS: &str = "Answer with a short title of at most eight words for the request \
below. Reply with the title only.";
const INPUT: &str = "REQUEST:\nList the files in this folder, then summarise the supplier \
agreement from Acme about termination and liability caps.";

fn copilot() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH");
    std::env::split_paths(&path)
        .map(|dir| dir.join("copilot"))
        .find(|candidate| candidate.is_file())
        .expect("the spike needs the Copilot CLI on PATH")
}

fn environment(cli: &Path) -> BTreeMap<String, String> {
    let mut env: BTreeMap<String, String> = ALLOWED
        .iter()
        .filter_map(|name| std::env::var(name).ok().map(|v| ((*name).to_owned(), v)))
        .collect();
    if let Some(folder) = cli.parent() {
        let path = env.entry("PATH".to_owned()).or_default();
        if !path.is_empty() {
            path.push(':');
        }
        path.push_str(&folder.to_string_lossy());
    }
    env
}

/// Refuses every request and records it.
#[derive(Default)]
struct Refuse(Mutex<Vec<String>>);

#[async_trait::async_trait]
impl ToolGate for Refuse {
    async fn decide(&self, tool: &str, _arguments: Value, _id: Option<String>) -> GateAnswer {
        self.0.lock().unwrap().push(tool.to_owned());
        GateAnswer::Deny {
            reason: NO_TOOLS.to_owned(),
        }
    }
}

#[async_trait::async_trait]
impl ToolObserver for Refuse {
    async fn tool_used(&self, tool: &str, _id: Option<String>, succeeded: bool) {
        self.0
            .lock()
            .unwrap()
            .push(format!("RAN {tool} succeeded={succeeded}"));
    }
}

#[async_trait::async_trait]
impl HostToolHandler for Refuse {
    async fn call(
        &self,
        name: &str,
        _arguments: Value,
        _cancel: tokio_util::sync::CancellationToken,
    ) -> HostToolAnswer {
        self.0.lock().unwrap().push(format!("declared {name}"));
        HostToolAnswer::Failure {
            text: NO_TOOLS.to_owned(),
        }
    }
}

struct Try {
    ms: u128,
    within_bound: bool,
    answer: String,
    tool_requests: Vec<String>,
    session_id: String,
}

async fn one_try(cli: &Path) -> Try {
    let folder = std::env::temp_dir().join(format!("ordin-ask-spike-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir(&folder).expect("an empty folder");
    let began = Instant::now();
    let server = CliCopilotPort::new()
        .start_server(CliServerSpec {
            cli_path: cli.to_path_buf(),
            working_folder: folder.clone(),
            env: environment(cli),
        })
        .await
        .expect("the CLI server starts");
    let auth = server.auth_status().await.expect("auth.getStatus answers");
    assert!(
        auth.signed_in,
        "the spike needs a signed-in Copilot CLI ({auth:?})"
    );
    let gate = Arc::new(Refuse::default());
    let session_id = server
        .create_session(SessionOptions {
            model: None,
            additional_directories: vec![],
            mcp_servers: json!({}),
            pre_tool_use: gate.clone(),
            permission: gate.clone(),
            post_tool_use: gate.clone(),
            host_tools: vec![],
            host_tool_handler: gate.clone(),
        })
        .await
        .expect("session.create");
    let mut events = server.events(&session_id);
    server
        .send(&session_id, &format!("{INSTRUCTIONS}\n\n{INPUT}"))
        .await
        .expect("session.send");
    let mut last = String::new();
    let answer = tokio::time::timeout(WAIT, async {
        while let Some(event) = events.next().await {
            match event {
                CopilotEvent::AssistantText { text } => last = text,
                CopilotEvent::TurnEnded { final_text } => {
                    return final_text.unwrap_or_else(|| last.clone())
                }
                CopilotEvent::Error { message } => panic!("session.error: {message}"),
                CopilotEvent::SignedOut => panic!("the CLI reports it is signed out"),
                CopilotEvent::ServerExited { status } => panic!("the server exited ({status:?})"),
                _ => {}
            }
        }
        panic!("the event stream ended before session.idle");
    })
    .await
    .expect("an answer within 60 s");
    let elapsed = began.elapsed();
    let _ = server.abort(&session_id).await;
    server.stop(STOP).await;
    let _ = std::fs::remove_dir_all(&folder);
    let tool_requests = gate.0.lock().unwrap().clone();
    Try {
        ms: elapsed.as_millis(),
        within_bound: elapsed <= BOUND,
        answer,
        tool_requests,
        session_id,
    }
}

/// Paths under `root` (to a depth of four) whose name holds one of `ids`.
fn left_behind(root: &Path, ids: &[String], depth: usize, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if ids.iter().any(|id| name.contains(id.as_str())) {
            found.push(path.clone());
        }
        if depth > 0 && path.is_dir() {
            left_behind(&path, ids, depth - 1, found);
        }
    }
}

#[tokio::test]
#[ignore = "person-run spike against the real, signed-in Copilot CLI (plan 35 Phase 1)"]
async fn spike_ask_once() {
    let cli = copilot();
    let version = std::process::Command::new(&cli)
        .arg("--version")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default();
    let mut tries = Vec::new();
    for _ in 0..TRIES {
        tries.push(one_try(&cli).await);
    }
    println!("== SA-ASK-02 spike: Copilot CLI {version}");
    for (n, t) in tries.iter().enumerate() {
        println!(
            "try {}: {} ms (within 10 s: {}), tool requests seen and refused: {:?}, answer: {:?}",
            n + 1,
            t.ms,
            t.within_bound,
            t.tool_requests,
            t.answer
        );
    }
    let ran: Vec<&String> = tries
        .iter()
        .flat_map(|t| t.tool_requests.iter())
        .filter(|r| r.starts_with("RAN "))
        .collect();
    println!("any tool ran: {}", !ran.is_empty());
    let ids: Vec<String> = tries.iter().map(|t| t.session_id.clone()).collect();
    let mut found = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        left_behind(&PathBuf::from(home).join(".copilot"), &ids, 4, &mut found);
    }
    println!(
        "saved state left after session.abort and the server's stop (paths naming a session id \
         under the home folder's .copilot): {found:#?}"
    );
    let help = std::process::Command::new(&cli)
        .arg("--help")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    println!("copilot --help lines naming tools (a switch for built-in tools?):");
    for line in help.lines().filter(|l| l.to_lowercase().contains("tool")) {
        println!("  {}", line.trim());
    }
    assert!(
        tries.iter().all(|t| !t.answer.trim().is_empty()),
        "every try answered"
    );
}
