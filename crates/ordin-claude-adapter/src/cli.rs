//! The two short CLI checks: `claude --version` and `claude auth status --json`.

use std::ffi::OsString;
use std::path::Path;
use std::process::{Output, Stdio};
use std::time::Duration;

use tokio::process::Command;

/// `claude --version` prints `2.1.316 (Claude Code)`.
const VERSION_SUFFIX: &str = " (Claude Code)";

/// The child's environment, as `child_environment` built it.
pub(crate) type ChildEnv = [(String, OsString)];

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum VersionCheck {
    Found(String),
    NotFound,
    /// Timeout or unparsable output.
    Failed,
}

/// What `claude auth status --json` printed. `email` is never read (Security).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AuthStatus {
    pub logged_in: bool,
    pub exit_ok: bool,
    pub auth_method: Option<String>,
    pub api_provider: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum AuthCheck {
    Read(AuthStatus),
    /// Timeout, no executable, or output that holds no `loggedIn`.
    Unreadable,
}

/// A `claude` child with no standard input and only the given environment.
pub(crate) fn claude_command(claude: &Path, env: &ChildEnv) -> Command {
    let mut command = Command::new(claude);
    command
        .env_clear()
        .envs(env.iter().map(|(name, value)| (name, value)))
        .stdin(Stdio::null())
        .kill_on_drop(true);
    command
}

async fn output(
    claude: &Path,
    env: &ChildEnv,
    args: &[&str],
    limit: Duration,
) -> Option<std::io::Result<Output>> {
    let mut command = claude_command(claude, env);
    command
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    tokio::time::timeout(limit, command.output()).await.ok()
}

fn parse_version(stdout: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(stdout).ok()?.trim();
    let token = text.strip_suffix(VERSION_SUFFIX)?;
    (!token.is_empty() && !token.contains(char::is_whitespace)).then(|| token.to_owned())
}

// spec: ordin-desktop/components/ClaudeLocalAdapter#CLA_VERSION_CHECK_FAILED
pub(crate) async fn check_version(claude: &Path, env: &ChildEnv, limit: Duration) -> VersionCheck {
    match output(claude, env, &["--version"], limit).await {
        None => version_failed("timed_out"),
        Some(Err(error)) if error.kind() == std::io::ErrorKind::NotFound => VersionCheck::NotFound,
        Some(Err(error)) => version_failed(&format!("{:?}", error.kind())),
        Some(Ok(done)) => match parse_version(&done.stdout) {
            Some(found) => VersionCheck::Found(found),
            None => version_failed("unparsed"),
        },
    }
}

/// Logs why `claude --version` gave no version (a kind word, never the output) and reads it as failed.
fn version_failed(reason: &str) -> VersionCheck {
    tracing::warn!(
        target: "ordin_claude_adapter",
        code = "CLA_VERSION_CHECK_FAILED",
        reason,
        "claude.cli.version_check_failed"
    );
    VersionCheck::Failed
}

fn parse_auth(done: &Output) -> Option<AuthStatus> {
    let value: serde_json::Value = serde_json::from_slice(&done.stdout).ok()?;
    let text = |key: &str| value.get(key).and_then(|v| v.as_str()).map(str::to_owned);
    Some(AuthStatus {
        logged_in: value.get("loggedIn")?.as_bool()?,
        exit_ok: done.status.success(),
        auth_method: text("authMethod"),
        api_provider: text("apiProvider"),
    })
}

/// How many `auth status` commands one sign-in check runs at most, and the pause before the second
/// (CLA-AUTH-2).
const AUTH_TRIES: u32 = 2;
const AUTH_PAUSE: Duration = Duration::from_secs(1);

pub(crate) async fn check_auth(claude: &Path, env: &ChildEnv, limit: Duration) -> AuthCheck {
    match output(claude, env, &["auth", "status", "--json"], limit).await {
        Some(Ok(done)) => parse_auth(&done).map_or(AuthCheck::Unreadable, AuthCheck::Read),
        _ => AuthCheck::Unreadable,
    }
}

/// Step 4's sign-in check: as [`check_auth`], tried once more after an unreadable end that was not a
/// time-out, each unreadable end logged (CLA-AUTH-1, CLA-AUTH-2).
// spec: ordin-desktop/components/ClaudeLocalAdapter#CLA-AUTH-2
pub(crate) async fn check_auth_at_start(
    run_id: &str,
    claude: &Path,
    env: &ChildEnv,
    limit: Duration,
) -> AuthCheck {
    let mut attempt = 1;
    loop {
        let ended = output(claude, env, &["auth", "status", "--json"], limit).await;
        if let Some(Ok(done)) = &ended {
            if let Some(status) = parse_auth(done) {
                return AuthCheck::Read(status);
            }
        }
        log_auth_end(run_id, attempt, &ended);
        // A time-out already waited the whole limit: it is not run again.
        if ended.is_none() || attempt >= AUTH_TRIES {
            return AuthCheck::Unreadable;
        }
        attempt += 1;
        tokio::time::sleep(AUTH_PAUSE).await;
    }
}

/// CLA-AUTH-1: how an `auth status` command with no readable `loggedIn` ended; never its output.
// spec: ordin-desktop/components/ClaudeLocalAdapter#CLA-AUTH-1
fn log_auth_end(run_id: &str, attempt: u32, ended: &Option<std::io::Result<Output>>) {
    let number = |n: Option<i32>| n.map_or_else(|| "none".to_owned(), |n| n.to_string());
    match ended {
        None => tracing::info!(
            target: "ordin_claude_adapter",
            run_id,
            attempt,
            ended = "timed_out",
            "claude.cli.auth_status_ended"
        ),
        Some(Err(error)) => tracing::info!(
            target: "ordin_claude_adapter",
            run_id,
            attempt,
            ended = "not_started",
            os_error = number(error.raw_os_error()).as_str(),
            "claude.cli.auth_status_ended"
        ),
        Some(Ok(done)) => tracing::info!(
            target: "ordin_claude_adapter",
            run_id,
            attempt,
            ended = "exited",
            exit_code = number(done.status.code()).as_str(),
            stdout_empty = done.stdout.is_empty(),
            "claude.cli.auth_status_ended"
        ),
    }
}

#[cfg(test)]
mod discard_log_tests {
    use super::*;

    #[derive(Clone, Default)]
    struct Lines(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
    impl std::io::Write for Lines {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().expect("lines").extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// The text ordin's own log format writes while `f` runs.
    fn logged(f: impl FnOnce()) -> String {
        let lines = Lines::default();
        let writer = lines.clone();
        let subscriber = ordin_types::log::subscriber(move || writer.clone(), tracing::Level::INFO);
        tracing::subscriber::with_default(subscriber, f);
        let text = String::from_utf8(lines.0.lock().expect("lines").clone()).expect("utf-8");
        text
    }

    fn assert_readable(text: &str, event: &str, fields: &[&str]) {
        assert!(text.contains(&format!(r#""event":"{event}""#)), "{text}");
        for field in fields {
            assert!(text.contains(field), "{field} missing: {text}");
        }
        assert!(!text.contains("<debug>"), "{text}");
        assert!(!text.contains("invalid_event_name"), "{text}");
    }

    #[test]
    fn each_failed_version_check_is_logged_with_its_reason() {
        for reason in ["timed_out", "PermissionDenied", "unparsed"] {
            let mut found = None;
            let text = logged(|| found = Some(version_failed(reason)));
            assert!(matches!(found, Some(VersionCheck::Failed)));
            assert_readable(
                &text,
                "claude.cli.version_check_failed",
                &[
                    &format!(r#""reason":"{reason}""#),
                    r#""code":"CLA_VERSION_CHECK_FAILED""#,
                ],
            );
        }
    }
}
