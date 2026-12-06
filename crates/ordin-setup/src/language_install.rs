//! A missing language helper installed with the person's own toolchain (SetupAssistant.md
//! amendment 2026-12-06, SET-LSI-1 to SET-LSI-7; ADR-134). Ordin downloads no helper file itself:
//! it runs the command the toolchain documents, as the person would at a terminal.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::Command;

use crate::assistant::{read, SetupAssistant};
use crate::error::SetupError;
use crate::process::{claude_code_folders, is_executable_file, minimal_env, nvm_bin_folders, path_with_folder};
use crate::TARGET;

/// SET-LSI-5: how long a toolchain may run before it is killed.
pub const LANGUAGE_INSTALL_TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// SET-LSI-4: the longest line passed on.
const LINE_MAX_CHARS: usize = 300;

/// SET-LSI-3: the variables of Ordin's own environment passed to the toolchain when set.
const PASSED: [&str; 11] = [
    "GOPATH",
    "GOBIN",
    "GOROOT",
    "GOPROXY",
    "GOFLAGS",
    "CARGO_HOME",
    "RUSTUP_HOME",
    "NPM_CONFIG_PREFIX",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "NO_PROXY",
];

/// One row of SET-LSI-1.
struct Toolchain {
    language: &'static str,
    /// The toolchain's name in the log (SET-LSI-6).
    name: &'static str,
    files: &'static [&'static str],
    args: &'static [&'static str],
}

// spec: ordin-desktop/components/SetupAssistant#SET-LSI-1
const TOOLCHAINS: [Toolchain; 3] = [
    Toolchain {
        language: "go",
        name: "go",
        files: if cfg!(windows) { &["go.exe"] } else { &["go"] },
        args: &["install", "golang.org/x/tools/gopls@latest"],
    },
    Toolchain {
        language: "rust",
        name: "rustup",
        files: if cfg!(windows) {
            &["rustup.exe"]
        } else {
            &["rustup"]
        },
        args: &["component", "add", "rust-analyzer"],
    },
    Toolchain {
        language: "typescript",
        name: "npm",
        files: if cfg!(windows) {
            &["npm.cmd", "npm.exe"]
        } else {
            &["npm"]
        },
        args: &[
            "install",
            "-g",
            "typescript-language-server",
            "typescript",
        ],
    },
];

fn toolchain_of(language: &str) -> Option<&'static Toolchain> {
    TOOLCHAINS.iter().find(|t| t.language == language)
}

/// SET-LSI-2: the folders searched after `PATH` for `language`'s toolchain.
fn toolchain_folders(
    language: &str,
    home: Option<&Path>,
    env: &dyn Fn(&str) -> Option<OsString>,
) -> Vec<PathBuf> {
    let mut folders = claude_code_folders(home);
    match language {
        "go" => match env("GOROOT") {
            Some(root) => folders.push(PathBuf::from(root).join("bin")),
            None if cfg!(windows) => folders.push(PathBuf::from(r"C:\Program Files\Go\bin")),
            None => folders.push(PathBuf::from("/usr/local/go/bin")),
        },
        "rust" => match (env("CARGO_HOME"), home) {
            (Some(cargo), _) => folders.push(PathBuf::from(cargo).join("bin")),
            (None, Some(home)) => folders.push(home.join(".cargo").join("bin")),
            (None, None) => {}
        },
        "typescript" => {
            if cfg!(windows) {
                folders.push(PathBuf::from(r"C:\Program Files\nodejs"));
            } else if let Some(home) = home {
                folders.extend(nvm_bin_folders(&home.join(".nvm").join("versions")));
            }
        }
        _ => {}
    }
    folders
}

/// The person's toolchain for `language` (SET-LSI-1): the first executable file with the
/// toolchain's name in the `PATH` entries, then in the folders of SET-LSI-2. Nothing is cached.
// spec: ordin-desktop/components/SetupAssistant#SET-LSI-2
pub fn find_language_toolchain(
    language: &str,
    path: Option<&OsStr>,
    home: Option<&Path>,
    env: &dyn Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    let toolchain = toolchain_of(language)?;
    let mut folders: Vec<PathBuf> = path
        .map(|p| std::env::split_paths(p).collect())
        .unwrap_or_default();
    folders.extend(toolchain_folders(language, home, env));
    folders
        .into_iter()
        .flat_map(|dir| toolchain.files.iter().map(move |f| dir.join(f)))
        .find(|candidate| is_executable_file(candidate))
}

/// SET-LSI-4: a line cut to 300 characters with its control characters removed.
pub(crate) fn clean_line(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .take(LINE_MAX_CHARS)
        .collect()
}

async fn forward<R: AsyncRead + Unpin>(reader: R, line: &(dyn Fn(String) + Send + Sync)) {
    let mut lines = BufReader::new(reader).lines();
    while let Ok(Some(text)) = lines.next_line().await {
        let cleaned = clean_line(&text);
        if !cleaned.trim().is_empty() {
            line(cleaned);
        }
    }
}

fn finished(language: &str, outcome: &str, started: Instant) {
    tracing::info!(
        target: TARGET,
        language,
        outcome,
        seconds = started.elapsed().as_secs(),
        "setup.language_server.install_finished"
    );
}

impl SetupAssistant {
    /// SET-LSI-3: whether `language`'s toolchain is on this computer.
    pub fn language_toolchain_found(&self, language: &str) -> bool {
        let (path, home, var) = self.language_vars();
        find_language_toolchain(language, path.as_deref(), home.as_deref(), &var).is_some()
    }

    /// Runs `language`'s toolchain to install its helper (SET-LSI-1 to SET-LSI-6). Each line the
    /// toolchain writes goes to `line` as it arrives; none is logged.
    // spec: ordin-desktop/components/SetupAssistant#SET-LSI-3
    // spec: ordin-desktop/components/SetupAssistant#SET-LSI-5
    // spec: ordin-desktop/components/SetupAssistant#SET-LSI-6
    pub async fn install_language_server(
        &self,
        language: &str,
        line: &(dyn Fn(String) + Send + Sync),
    ) -> Result<(), SetupError> {
        let toolchain = toolchain_of(language)
            .ok_or_else(|| SetupError::permanent("SETUP_LANGUAGE_SERVER_NOT_APPROVED"))?;
        let started = Instant::now();
        let (path, home, var) = self.language_vars();
        let Some(program) =
            find_language_toolchain(language, path.as_deref(), home.as_deref(), &var)
        else {
            finished(language, "toolchain_missing", started);
            return Err(SetupError::permanent("SETUP_LANGUAGE_TOOLCHAIN_MISSING"));
        };
        tracing::info!(
            target: TARGET,
            language,
            toolchain = toolchain.name,
            "setup.language_server.install_started"
        );
        let run_path = path_with_folder(path.clone(), program.parent());
        let mut command = Command::new(&program);
        command
            .args(toolchain.args)
            .env_clear()
            .envs(minimal_env(run_path.as_deref()))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        // spec: ordin-desktop/components/SetupAssistant#SET-LSI-3
        for name in PASSED {
            for spelt in [name.to_owned(), name.to_lowercase()] {
                if let Some(value) = var(&spelt) {
                    command.env(&spelt, value);
                }
            }
        }
        if let Some(home) = home.as_ref().filter(|h| h.is_dir()) {
            command.current_dir(home);
        }
        let failed = || SetupError::of("SETUP_LANGUAGE_SERVER_INSTALL_FAILED");
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(_) => {
                finished(language, "failed", started);
                return Err(failed());
            }
        };
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        // spec: ordin-desktop/components/SetupAssistant#SET-LSI-4
        let ran = async {
            let out = async {
                if let Some(r) = stdout {
                    forward(r, line).await;
                }
            };
            let err = async {
                if let Some(r) = stderr {
                    forward(r, line).await;
                }
            };
            tokio::join!(out, err);
            child.wait().await
        };
        match tokio::time::timeout(self.language_install_timeout(), ran).await {
            Ok(Ok(status)) if status.success() => {
                finished(language, "installed", started);
                Ok(())
            }
            Ok(_) => {
                finished(language, "failed", started);
                Err(failed())
            }
            Err(_) => {
                finished(language, "timed_out", started);
                Err(failed())
            }
        }
    }

    /// `PATH`, the home folder and a reader of the other variables: this process's own, or the
    /// tests' stand-in (`use_language_env`).
    fn language_vars(
        &self,
    ) -> (
        Option<OsString>,
        Option<PathBuf>,
        impl Fn(&str) -> Option<OsString>,
    ) {
        let stand_in = read(&self.inner.tuning).language_env.clone();
        let var = move |name: &str| match &stand_in {
            Some(env) => env.vars.get(name).cloned().filter(|v| !v.is_empty()),
            None => std::env::var_os(name).filter(|v| !v.is_empty()),
        };
        let path = var("PATH");
        let home = var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
        (path, home, var)
    }

    fn language_install_timeout(&self) -> Duration {
        read(&self.inner.tuning)
            .language_install_timeout
            .unwrap_or(LANGUAGE_INSTALL_TIMEOUT)
    }

    /// Test support (feature `test-support`): how long a toolchain may run.
    #[cfg(any(test, feature = "test-support"))]
    pub fn use_language_install_timeout(&self, timeout: Duration) {
        crate::assistant::write(&self.inner.tuning).language_install_timeout = Some(timeout);
    }
}
