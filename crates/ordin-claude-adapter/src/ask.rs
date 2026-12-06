//! One question with no tools (RuntimeAdapterInterface.md RA-ASK-1 to RA-ASK-6; ClaudeLocalAdapter
//! RA-ASK-4): `claude -p` at the model the level maps to, with no tools, no MCP server, nothing of
//! the person's own and no session saved, in a new empty folder that is removed afterwards. The
//! question goes on standard input; the answer is standard output's text.
//!
//! The flags were confirmed by plan 30 Phase 4's spike (SA-ASK-01, Claude Code 2.1.316 and 2.1.323):
//! `--tools ""` offers no tool, `--no-session-persistence` saves no session, `--restricted` (C-26)
//! loads nothing of the person's own, `--strict-mcp-config` with no `--mcp-config` starts no MCP
//! server.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Instant;

use ordin_runtime_adapter::{
    AdapterContext, AdapterError, AskAnswer, AskOnce, HarnessModels, ModelLevel,
};
use tokio::io::AsyncWriteExt;

use crate::cli::{check_auth, claude_command, AuthCheck};
use crate::config::SignInMode;
use crate::models::ClaudeModels;

/// AskOnce's bounds, in characters (RA-ASK-1).
const MAX_INSTRUCTIONS: usize = 4_000;
const MAX_INPUT: usize = 24_000;
const MAX_ANSWER: u32 = 2_000;

/// The arguments after the program name.
// spec: ordin-desktop/components/RuntimeAdapterInterface#RA-ASK-4
pub(crate) fn ask_args(model: Option<&str>) -> Vec<String> {
    let mut args: Vec<String> = vec!["-p".into()];
    if let Some(model) = model {
        args.push("--model".into());
        args.push(model.to_owned());
    }
    args.extend(
        [
            "--restricted",
            "--strict-mcp-config",
            "--tools",
            "",
            "--no-session-persistence",
            "--output-format",
            "text",
        ]
        .map(str::to_owned),
    );
    args
}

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

/// What the harness was given and how it ended, before the answer is read.
enum Ended {
    Answered(String),
    Failed,
    TimedOut,
}

async fn run(
    claude: &Path,
    env: &crate::cli::ChildEnv,
    folder: &Path,
    args: &[String],
    question: String,
    ctx: &AdapterContext,
) -> Ended {
    let mut command = claude_command(claude, env);
    command
        .args(args)
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let Ok(mut child) = command.spawn() else {
        return Ended::Failed;
    };
    if let Some(mut stdin) = child.stdin.take() {
        if stdin.write_all(question.as_bytes()).await.is_err() {
            return Ended::Failed;
        }
        // Dropping standard input closes it, so `-p` reads to its end.
    }
    let deadline = tokio::time::Instant::from_std(ctx.deadline);
    // `kill_on_drop` ends the process when the wait is abandoned (RA-ASK-3).
    tokio::select! {
        done = child.wait_with_output() => match done {
            Ok(out) if out.status.success() => {
                Ended::Answered(String::from_utf8_lossy(&out.stdout).into_owned())
            }
            _ => Ended::Failed,
        },
        () = tokio::time::sleep_until(deadline) => Ended::TimedOut,
        () = ctx.cancel.cancelled() => Ended::TimedOut,
    }
}

/// RA-ASK-1 to RA-ASK-4 and RA-ASK-6.
// spec: ordin-desktop/components/RuntimeAdapterInterface#RA-ASK-1
// spec: ordin-desktop/components/RuntimeAdapterInterface#RA-ASK-2
// spec: ordin-desktop/components/RuntimeAdapterInterface#RA-ASK-3
// spec: ordin-desktop/components/RuntimeAdapterInterface#RA-ASK-6
pub(crate) async fn ask_once(
    claude: &Path,
    env: &crate::cli::ChildEnv,
    sign_in: &SignInMode,
    auth_limit: std::time::Duration,
    ctx: &AdapterContext,
    req: AskOnce,
) -> Result<AskAnswer, AdapterError> {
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
    let model = (req.level != ModelLevel::Automatic)
        .then(|| ClaudeModels.default_level_models().get(&req.level).cloned())
        .flatten();
    let folder = EmptyFolder::new().map_err(|_| AdapterError::Unreachable)?;
    let question = format!("{}\n\n{}", req.instructions, req.input);
    let ended = run(
        claude,
        env,
        &folder.0,
        &ask_args(model.as_deref()),
        question,
        ctx,
    )
    .await;
    drop(folder);
    let outcome = match ended {
        Ended::Answered(text) => {
            let text: String = text
                .trim()
                .chars()
                .take(req.max_answer_chars as usize)
                .collect();
            Ok(AskAnswer { text })
        }
        Ended::TimedOut => Err(AdapterError::Unreachable),
        // RA-ASK-4: a failed run of a person's own sign-in that reads as signed out is `SignedOut`.
        Ended::Failed => match sign_in {
            SignInMode::PersonSignIn => match check_auth(claude, env, auth_limit).await {
                AuthCheck::Read(status) if !status.logged_in => Err(AdapterError::SignedOut),
                _ => Err(AdapterError::Unreachable),
            },
            SignInMode::OrganisationKey { .. } => Err(AdapterError::Unreachable),
        },
    };
    tracing::debug!(
        target: "ordin_claude_adapter",
        harness = "claude_code",
        level = ?req.level,
        input_chars,
        answer_chars = outcome.as_ref().map_or(0, |a| a.text.chars().count()),
        ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        "adapter.ask_once"
    );
    outcome
}
