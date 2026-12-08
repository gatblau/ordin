//! One question with no tools on the Copilot command line (CopilotLocalAdapter.md CPA-ASK-1 to
//! CPA-ASK-4; RuntimeAdapterInterface.md RA-ASK-1 to RA-ASK-6): a Copilot server started in a new
//! empty folder, one session with no MCP server, no directories and no declared tool, every tool
//! request refused, the question sent once and the last assistant message read at `session.idle`.
//!
//! Offered only while [`crate::SA_ASK_02_CONFIRMED`] is true; otherwise the adapter keeps RA-ASK-1's
//! `VerbNotOffered { verb: Ask }`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use futures::StreamExt;
use ordin_runtime_adapter::{
    AdapterContext, AdapterError, AdapterVerb, AskAnswer, AskOnce, HarnessModels,
};
use serde_json::json;

use crate::adapter::Inner;
use crate::env::server_environment;
use crate::models::CopilotModels;
use crate::port::{
    CliServerSpec, CopilotEvent, CopilotServer, GateAnswer, HostToolAnswer, HostToolHandler,
    SessionOptions, ToolGate, ToolObserver,
};

/// AskOnce's bounds, in characters (RA-ASK-1).
const MAX_INSTRUCTIONS: usize = 4_000;
const MAX_INPUT: usize = 24_000;
const MAX_ANSWER: u32 = 2_000;

/// Copilot's own selection, given to the session as no model (2D-2).
const AUTOMATIC: &str = "automatic";

/// CPA-ASK-2: the reason every tool request of the session is refused with.
pub(crate) const NO_TOOLS: &str = "This session answers one question without tools.";

fn within(text: &str, max: usize) -> bool {
    (1..=max).contains(&text.chars().count())
}

/// A new empty folder under the system's temporary folder, removed when dropped (RA-ASK-2).
struct EmptyFolder(PathBuf);

impl EmptyFolder {
    fn new() -> std::io::Result<EmptyFolder> {
        let path = std::env::temp_dir().join(format!("ordin-ask-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir(&path)?;
        Ok(EmptyFolder(path))
    }
}

impl Drop for EmptyFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// CPA-ASK-2: refuses every permission request and every pre-tool hook; nothing reaches the Rules
/// Engine, the hook relay, the journal or a card.
// spec: ordin-desktop/components/CopilotLocalAdapter#CPA-ASK-2
pub(crate) struct NoTools;

#[async_trait::async_trait]
impl ToolGate for NoTools {
    async fn decide(
        &self,
        _tool: &str,
        _arguments: serde_json::Value,
        _tool_use_id: Option<String>,
    ) -> GateAnswer {
        GateAnswer::Deny {
            reason: NO_TOOLS.to_owned(),
        }
    }
}

#[async_trait::async_trait]
impl ToolObserver for NoTools {
    async fn tool_used(&self, _tool: &str, _tool_use_id: Option<String>, _succeeded: bool) {}
}

#[async_trait::async_trait]
impl HostToolHandler for NoTools {
    async fn call(
        &self,
        _name: &str,
        _arguments: serde_json::Value,
        _cancel: tokio_util::sync::CancellationToken,
    ) -> HostToolAnswer {
        HostToolAnswer::Failure {
            text: NO_TOOLS.to_owned(),
        }
    }
}

/// CPA-ASK-1: the session's options — no MCP server, no directories, no declared tool, every tool
/// request refused, and the model the level maps to (`automatic` is Copilot's own selection).
// spec: ordin-desktop/components/CopilotLocalAdapter#CPA-ASK-1
pub(crate) fn session_options(req: &AskOnce) -> SessionOptions {
    let model = CopilotModels
        .default_level_models()
        .get(&req.level)
        .filter(|name| name.as_str() != AUTOMATIC)
        .cloned();
    let gate = Arc::new(NoTools);
    SessionOptions {
        model,
        additional_directories: vec![],
        mcp_servers: json!({}),
        pre_tool_use: gate.clone(),
        permission: gate.clone(),
        post_tool_use: gate.clone(),
        host_tools: vec![],
        host_tool_handler: gate,
    }
}

/// CPA-ASK-3: the prompt is the instructions, one blank line, then the input.
// spec: ordin-desktop/components/CopilotLocalAdapter#CPA-ASK-3
pub(crate) fn prompt(req: &AskOnce) -> String {
    format!("{}\n\n{}", req.instructions, req.input)
}

/// How the session ended, before the answer is cut.
enum Ended {
    Answered(String),
    SignedOut,
    Failed,
    TimedOut,
}

/// Signs-in check, session, question and answer on a started server (CPA-ASK-1, CPA-ASK-3).
/// Also returns the id of the session this ask created, if it created one.
async fn ask_on(
    server: &dyn CopilotServer,
    req: &AskOnce,
    ctx: &AdapterContext,
) -> (Ended, Option<String>) {
    match server.auth_status().await {
        Ok(status) if status.signed_in => {}
        Ok(_) => return (Ended::SignedOut, None),
        Err(_) => return (Ended::Failed, None),
    }
    let Ok(session_id) = server.create_session(session_options(req)).await else {
        return (Ended::Failed, None);
    };
    let mut events = server.events(&session_id);
    if server.send(&session_id, &prompt(req)).await.is_err() {
        let _ = server.abort(&session_id).await;
        return (Ended::Failed, Some(session_id));
    }
    let deadline = tokio::time::Instant::from_std(ctx.deadline);
    let mut last_text: Option<String> = None;
    let ended = loop {
        tokio::select! {
            event = events.next() => match event {
                Some(CopilotEvent::AssistantText { text }) => last_text = Some(text),
                Some(CopilotEvent::TurnEnded { final_text }) => {
                    break match final_text.or(last_text.take()) {
                        Some(text) => Ended::Answered(text),
                        None => Ended::Failed,
                    };
                }
                Some(CopilotEvent::SignedOut) => break Ended::SignedOut,
                Some(
                    CopilotEvent::Error { .. }
                    | CopilotEvent::ServerExited { .. }
                    | CopilotEvent::AllowanceExhausted { .. },
                )
                | None => break Ended::Failed,
                Some(_) => {}
            },
            () = tokio::time::sleep_until(deadline) => break Ended::TimedOut,
            () = ctx.cancel.cancelled() => break Ended::TimedOut,
        }
    };
    // CPA-ASK-3: the session is ended; its saved state is removed once the server has stopped
    // (CPA-ASK-3), since the CLI offers no method that removes it.
    let _ = server.abort(&session_id).await;
    (ended, Some(session_id))
}

/// The folder holding the Copilot CLI's saved sessions, under the home the server was started with
/// (`HOME`, or `USERPROFILE` on Windows).
fn session_state_folder(env: &std::collections::BTreeMap<String, String>) -> Option<PathBuf> {
    env.get("HOME")
        .or_else(|| env.get("USERPROFILE"))
        .filter(|home| !home.is_empty())
        .map(|home| Path::new(home).join(".copilot").join("session-state"))
}

/// CPA-ASK-3: removes exactly the saved state the Copilot CLI leaves for `session_id` — the folder
/// `<state>/<session id>/` and the lock `<state>/.session-operation-locks/<session id>.lock` — and
/// nothing else. An id that is not a single plain path component is left alone; a path already
/// gone is fine; a failed removal is logged at debug and never fails the answer.
// spec: ordin-desktop/components/CopilotLocalAdapter#CPA-ASK-3
pub(crate) fn remove_session_leftovers(state: &Path, session_id: &str) {
    let plain = !session_id.is_empty()
        && session_id != "."
        && session_id != ".."
        && !session_id.contains(['/', '\\', ':', '\0']);
    if !plain {
        tracing::debug!(target: "ordin_copilot_adapter", "adapter.ask_once.leftovers_skipped");
        return;
    }
    let folder = state.join(session_id);
    let lock = state
        .join(".session-operation-locks")
        .join(format!("{session_id}.lock"));
    for (path, removed) in [
        (&folder, std::fs::remove_dir_all(&folder)),
        (&lock, std::fs::remove_file(&lock)),
    ] {
        if let Err(error) = removed {
            if error.kind() != std::io::ErrorKind::NotFound {
                tracing::debug!(
                    target: "ordin_copilot_adapter",
                    path = %path.display(),
                    error = %error,
                    "adapter.ask_once.leftovers_not_removed"
                );
            }
        }
    }
}

/// RA-ASK-1 to RA-ASK-3 and RA-ASK-6 on the Copilot command line (CPA-ASK-1 to CPA-ASK-4).
// spec: ordin-desktop/components/CopilotLocalAdapter#CPA-ASK-1
// spec: ordin-desktop/components/CopilotLocalAdapter#CPA-ASK-3
// spec: ordin-desktop/components/CopilotLocalAdapter#CPA-ASK-4
pub(crate) async fn ask_once(
    inner: &Inner,
    ctx: &AdapterContext,
    req: AskOnce,
) -> Result<AskAnswer, AdapterError> {
    if !inner.ask_offered() {
        return Err(AdapterError::VerbNotOffered {
            verb: AdapterVerb::Ask,
        });
    }
    if !within(&req.instructions, MAX_INSTRUCTIONS)
        || !within(&req.input, MAX_INPUT)
        || !(1..=MAX_ANSWER).contains(&req.max_answer_chars)
    {
        return Err(AdapterError::InvalidRequest {
            code: "RA_INPUT_TOO_LARGE".to_owned(),
        });
    }
    let started = Instant::now();
    let input_chars = req.input.chars().count();
    let outcome = ask_started(inner, ctx, &req).await;
    tracing::debug!(
        target: "ordin_copilot_adapter",
        harness = "copilot_cli",
        level = ?req.level,
        input_chars,
        answer_chars = outcome.as_ref().map_or(0, |a| a.text.chars().count()),
        ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        "adapter.ask_once"
    );
    outcome
}

async fn ask_started(
    inner: &Inner,
    ctx: &AdapterContext,
    req: &AskOnce,
) -> Result<AskAnswer, AdapterError> {
    let Some(cli) = inner
        .cli
        .current()
        .await
        .filter(|found| found.path.is_absolute())
    else {
        return Err(AdapterError::Unreachable);
    };
    let tested = &inner.config.tested_versions;
    if !tested.is_empty() && !tested.contains(&cli.version) {
        return Err(AdapterError::HarnessUntested { found: cli.version });
    }
    let folder = EmptyFolder::new().map_err(|_| AdapterError::Unreachable)?;
    let env = server_environment(&inner.host.parent_env, &cli.path);
    let state = session_state_folder(&env);
    let spec = CliServerSpec {
        cli_path: cli.path.clone(),
        working_folder: folder.0.clone(),
        env,
    };
    let deadline = tokio::time::Instant::from_std(ctx.deadline);
    let server = match tokio::time::timeout_at(deadline, inner.port.start_server(spec)).await {
        Ok(Ok(server)) => server,
        _ => return Err(AdapterError::Unreachable),
    };
    let (ended, session_id) = ask_on(server.as_ref(), req, ctx).await;
    // The server is stopped, then the folder and the session's saved state removed after it,
    // without holding the answer back (CPA-ASK-3).
    let stop_deadline = inner.config.stop_deadline;
    tokio::spawn(async move {
        server.stop(stop_deadline).await;
        drop(folder);
        if let (Some(state), Some(session_id)) = (state, session_id) {
            remove_session_leftovers(&state, &session_id);
        }
    });
    match ended {
        Ended::Answered(text) => Ok(AskAnswer {
            text: text
                .trim()
                .chars()
                .take(req.max_answer_chars as usize)
                .collect(),
        }),
        Ended::SignedOut => Err(AdapterError::SignedOut),
        Ended::Failed | Ended::TimedOut => Err(AdapterError::Unreachable),
    }
}
