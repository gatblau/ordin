//! `ensure_language_server` (SetupAssistant.md amendment 2026-12-06, SET-LSF-1 to SET-LSF-9): the
//! person's own language server, found and its version checked. Ordin installs nothing (ADR-131).

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use crate::assistant::{read, SetupAssistant};
use crate::error::SetupError;
use crate::process::{
    claude_code_folders, is_executable_file, nvm_bin_folders, path_with_folder, run, version_token,
    Ran, COMMAND_TIMEOUT,
};
use crate::types::LanguageServerLaunch;
use crate::TARGET;

/// One row of SET-LSF-3.
struct Server {
    language: &'static str,
    name: &'static str,
    /// File names looked for, in order.
    files: &'static [&'static str],
    version_args: &'static [&'static str],
    start_args: &'static [&'static str],
}

// spec: ordin-desktop/components/SetupAssistant#SET-LSF-3
const SERVERS: [Server; 3] = [
    Server {
        language: "go",
        name: "gopls",
        files: if cfg!(windows) {
            &["gopls.exe"]
        } else {
            &["gopls"]
        },
        version_args: &["version"],
        start_args: &[],
    },
    Server {
        language: "rust",
        name: "rust-analyzer",
        files: if cfg!(windows) {
            &["rust-analyzer.exe"]
        } else {
            &["rust-analyzer"]
        },
        version_args: &["--version"],
        start_args: &[],
    },
    Server {
        language: "typescript",
        name: "typescript-language-server",
        files: if cfg!(windows) {
            &[
                "typescript-language-server.cmd",
                "typescript-language-server.exe",
            ]
        } else {
            &["typescript-language-server"]
        },
        version_args: &["--version"],
        start_args: &["--stdio"],
    },
];

fn server_of(language: &str) -> Option<&'static Server> {
    SERVERS.iter().find(|s| s.language == language)
}

/// Where a server was found (SET-LSF-8's `source`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    SetPath,
    Path,
    OwnFolder,
}

impl Source {
    fn as_str(self) -> &'static str {
        match self {
            Source::SetPath => "set_path",
            Source::Path => "path",
            Source::OwnFolder => "own_folder",
        }
    }
}

/// The environment the search reads: this process's own, or the tests' stand-in.
#[derive(Debug, Clone, Default)]
pub(crate) struct LanguageEnv {
    pub vars: BTreeMap<String, OsString>,
}

impl LanguageEnv {
    fn get(&self, name: &str) -> Option<OsString> {
        self.vars.get(name).cloned().filter(|v| !v.is_empty())
    }
}

fn process_var(name: &str) -> Option<OsString> {
    std::env::var_os(name).filter(|v| !v.is_empty())
}

/// SET-LSF-4 steps 2 to 5: the folders searched after `PATH`, in order, for `language`.
fn own_folders(
    language: &str,
    home: Option<&Path>,
    env: &dyn Fn(&str) -> Option<OsString>,
) -> Vec<PathBuf> {
    // Step 2: the folders of SET-R1-7.
    let mut folders = claude_code_folders(home);
    match language {
        // Step 3: where `go install` writes.
        "go" => {
            if let Some(gobin) = env("GOBIN") {
                folders.push(PathBuf::from(gobin));
            } else if let Some(first) = env("GOPATH")
                .and_then(|gopath| std::env::split_paths(&gopath).next())
                .filter(|p| !p.as_os_str().is_empty())
            {
                folders.push(first.join("bin"));
            } else if let Some(home) = home {
                folders.push(home.join("go").join("bin"));
            }
        }
        // Step 4: where rustup places its proxy.
        "rust" => {
            if let Some(cargo_home) = env("CARGO_HOME") {
                folders.push(PathBuf::from(cargo_home).join("bin"));
            } else if let Some(home) = home {
                folders.push(home.join(".cargo").join("bin"));
            }
        }
        // Step 5: the Node version manager's folders, or npm's global folder on Windows.
        "typescript" => {
            if cfg!(windows) {
                folders.extend(env("APPDATA").map(|d| PathBuf::from(d).join("npm")));
            } else if let Some(home) = home {
                folders.extend(nvm_bin_folders(&home.join(".nvm").join("versions")));
            }
        }
        _ => {}
    }
    folders
}

fn first_in(folders: impl IntoIterator<Item = PathBuf>, files: &[&str]) -> Option<PathBuf> {
    folders
        .into_iter()
        .flat_map(|dir| files.iter().map(move |f| dir.join(f)).collect::<Vec<_>>())
        .find(|candidate| is_executable_file(candidate))
}

fn find_with_source(
    language: &str,
    path: Option<&OsStr>,
    home: Option<&Path>,
    env: &dyn Fn(&str) -> Option<OsString>,
) -> Option<(PathBuf, Source)> {
    let server = server_of(language)?;
    let on_path = path
        .map(|p| std::env::split_paths(p).collect::<Vec<_>>())
        .unwrap_or_default();
    if let Some(found) = first_in(on_path, server.files) {
        return Some((found, Source::Path));
    }
    first_in(own_folders(language, home, env), server.files).map(|found| (found, Source::OwnFolder))
}

/// The person's own language server for `language` (SET-LSF-3): the first executable file with
/// the server's name in the `PATH` entries, then in the folders its installer uses (SET-LSF-4).
/// `env` reads `GOBIN`, `GOPATH`, `CARGO_HOME` and `APPDATA`. Nothing is cached between calls.
// spec: ordin-desktop/components/SetupAssistant#SET-LSF-4
pub fn find_language_server(
    language: &str,
    path: Option<&OsStr>,
    home: Option<&Path>,
    env: &dyn Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    find_with_source(language, path, home, env).map(|(found, _)| found)
}

/// SET-LSF-4: the person's set path is an absolute path to an executable regular file.
fn set_path_ok(path: &Path) -> bool {
    path.is_absolute() && std::fs::symlink_metadata(path).is_ok() && is_executable_file(path)
}

/// SET-LSF-5: the version without a leading `v` and without punctuation after the number.
fn version_of(stdout: &str) -> Option<String> {
    let candidates = stdout
        .split_whitespace()
        .map(|t| t.strip_prefix('v').unwrap_or(t));
    candidates
        .filter_map(version_token)
        .map(|token| {
            let mut dots = 0;
            token
                .chars()
                .take_while(|c| {
                    if *c == '.' {
                        dots += 1;
                        dots <= 2
                    } else {
                        c.is_ascii_digit()
                    }
                })
                .collect::<String>()
        })
        .next()
}

fn without_v(text: &str) -> &str {
    text.strip_prefix('v').unwrap_or(text)
}

fn not_found(language: &'static str) -> SetupError {
    tracing::info!(target: TARGET, language, "setup.language_server.not_found");
    SetupError::permanent("SETUP_LANGUAGE_SERVER_NOT_FOUND")
}

impl SetupAssistant {
    /// Finds the person's own language server for `language` and checks its version (SET-LSF-3 to
    /// SET-LSF-6). Installs nothing. `set_path` is the program file the person named in Settings ›
    /// Code, when there is one. The program implements the Project Service's `ServerInstaller` over
    /// this call.
    // spec: ordin-desktop/components/SetupAssistant#SET-LSF-1
    // spec: ordin-desktop/components/SetupAssistant#SET-LSF-2
    // spec: ordin-desktop/components/SetupAssistant#SET-LSF-9
    pub async fn ensure_language_server(
        &self,
        language: &str,
        server_name: &str,
        version: &str,
        set_path: Option<&Path>,
    ) -> Result<LanguageServerLaunch, SetupError> {
        let server = server_of(language)
            .filter(|s| s.name == server_name)
            .ok_or_else(|| SetupError::permanent("SETUP_LANGUAGE_SERVER_NOT_APPROVED"))?;
        let stand_in = read(&self.inner.tuning).language_env.clone();
        let var = |name: &str| match &stand_in {
            Some(env) => env.get(name),
            None => process_var(name),
        };
        let path = var("PATH");
        let home = var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
        // spec: ordin-desktop/components/SetupAssistant#SET-LSF-4
        let (program, source) = match set_path {
            Some(given) => {
                if !set_path_ok(given) {
                    return Err(SetupError::permanent("SETUP_LANGUAGE_SERVER_PATH_INVALID"));
                }
                (given.to_path_buf(), Source::SetPath)
            }
            None => find_with_source(language, path.as_deref(), home.as_deref(), &var)
                .ok_or_else(|| not_found(server.language))?,
        };
        let folder = program.parent().map(Path::to_path_buf);
        let run_path = path_with_folder(path.clone(), folder.as_deref());
        // spec: ordin-desktop/components/SetupAssistant#SET-LSF-5
        let args: Vec<String> = server
            .version_args
            .iter()
            .map(|a| (*a).to_owned())
            .collect();
        let read_version = match run(&program, &args, run_path.as_deref(), COMMAND_TIMEOUT).await {
            Ran::Exited {
                code: Some(0),
                stdout,
                ..
            } => version_of(&stdout),
            _ => None,
        }
        .ok_or_else(|| SetupError::of("SETUP_LANGUAGE_SERVER_CHECK_FAILED"))?;
        // spec: ordin-desktop/components/SetupAssistant#SET-LSF-6
        if !version.is_empty() && without_v(version) != read_version {
            return Err(SetupError::permanent("SETUP_LANGUAGE_SERVER_UNTESTED"));
        }
        // spec: ordin-desktop/components/SetupAssistant#SET-LSF-8
        let env_path = run_path
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        tracing::info!(
            target: TARGET,
            language,
            server = server.name,
            version = read_version.as_str(),
            source = source.as_str(),
            "setup.language_server.found"
        );
        Ok(LanguageServerLaunch {
            program,
            args: server.start_args.iter().map(|a| (*a).to_owned()).collect(),
            env: vec![("PATH".to_owned(), env_path)],
            version: read_version,
            source: source.as_str().to_owned(),
        })
    }
}

impl SetupAssistant {
    /// Test support (feature `test-support`, off in every shipped build): `ensure_language_server`
    /// searches these variables (`PATH`, `HOME`, `GOBIN` and the others of SET-LSF-4) instead of this
    /// process's environment, so a program's test can place a stand-in server on a temporary `PATH`.
    #[cfg(feature = "test-support")]
    pub fn use_language_env(&self, vars: Vec<(String, OsString)>) {
        crate::assistant::write(&self.inner.tuning).language_env = Some(LanguageEnv {
            vars: vars.into_iter().collect(),
        });
    }
}

#[cfg(test)]
pub(crate) fn version_of_for_tests(stdout: &str) -> Option<String> {
    version_of(stdout)
}
