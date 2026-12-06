//! Spike C-33 (phase-5-playbook.md §7.8): the language servers a person installs give diagnostics
//! and completion inside a coding-task worktree, for Go (`gopls`), Rust (`rust-analyzer`) and
//! TypeScript (`typescript-language-server` with `typescript`).
//!
//! Ignored: it needs the real servers on the PATH. Run on the server with
//! `cargo test -p ordin-projects --test spike_c33 -- --ignored --nocapture`.
//!
//! What it drives: the crate's public editor path (`open_project`, `answer_language_servers`,
//! `editor_open`, `lsp_send`) with the real `ProjectService`, its real `start_locked` and LSP relay.
//! The worktree is made with `git2` beside the repository, not through `start_coding_task`: the
//! task's own language-server path (`InstanceKey::Task`) is crate-private and refuses every language
//! while `WORKTREE_CONFIRMED_LANGUAGES` is empty, and the task worktree lies under the app data
//! folder, which the File Service refuses as a place. The server is started with the worktree as
//! its root, which is what the task path does too.

mod support;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ordin_projects::{ApprovedServers, StreamId};
use serde_json::{json, Value};
use support::{fixture, pin, Fixture};

/// rust-analyzer indexes the standard library first; the others answer well within this.
const WAIT: Duration = Duration::from_secs(240);

struct Language {
    /// The language key of `ProjectSettings::language_servers`.
    key: &'static str,
    /// The fixture folder under `tests/fixtures`.
    fixture: &'static str,
    server: &'static str,
    args: &'static [&'static str],
    /// The file opened, relative to the worktree.
    file: &'static str,
    language_id: &'static str,
    /// The file's text with a deliberate error, and the 0-based line and character of a completion
    /// request in that text.
    broken: &'static str,
    completion_at: (u32, u32),
}

const GO: Language = Language {
    key: "go",
    fixture: "go",
    server: "gopls",
    args: &[],
    file: "main.go",
    language_id: "go",
    broken: "package main\n\nimport \"fmt\"\n\nfunc Greeting(name string) string {\n\tvar count int = \"three\"\n\t_ = count\n\treturn fmt.Sprintf(\"hello, %s\", name)\n}\n\nfunc main() {\n\tfmt.\n}\n",
    completion_at: (11, 5),
};

const RUST: Language = Language {
    key: "rust",
    fixture: "rust",
    server: "rust-analyzer",
    args: &[],
    file: "src/lib.rs",
    language_id: "rust",
    broken: "pub fn greeting(name: &str) -> String {\n    let count: i32 = \"three\";\n    let _ = count;\n    format!(\"hello, {name}\")\n}\n\npub fn other() {\n    let text = String::new();\n    text.\n}\n",
    completion_at: (8, 9),
};

const TYPESCRIPT: Language = Language {
    key: "typescript",
    fixture: "ts",
    server: "typescript-language-server",
    args: &["--stdio"],
    file: "src/index.ts",
    language_id: "typescript",
    broken: "export function greeting(name: string): string {\n  const count: number = \"three\";\n  return `hello, ${name} ${count}`;\n}\n\nexport function other(): void {\n  const text = \"abc\";\n  text.\n}\n",
    completion_at: (7, 7),
};

/// The program on the PATH, with the Windows launcher suffixes.
fn on_path(name: &str) -> Option<PathBuf> {
    let suffixes: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd", ".bat", ""]
    } else {
        &[""]
    };
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).find_map(|folder| {
        suffixes
            .iter()
            .map(|suffix| folder.join(format!("{name}{suffix}")))
            .find(|candidate| candidate.is_file())
    })
}

fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_folder(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// The `file://` URI of a path, as the crate's `uri_of` writes it for these plain temporary paths.
fn uri_of(path: &Path) -> String {
    let text = path
        .to_string_lossy()
        .replace('\\', "/")
        .replace(' ', "%20");
    if text.starts_with('/') {
        format!("file://{text}")
    } else {
        format!("file:///{text}")
    }
}

/// Whether two `file://` URIs name one file. Servers on Windows write the drive letter in lower
/// case and its colon as `%3A`, so the URI sent back differs in form from the one opened.
fn same_uri(a: &str, b: &str) -> bool {
    let plain = |uri: &str| uri.replace("%3A", ":").replace("%3a", ":").to_lowercase();
    plain(a) == plain(b)
}

/// Waits for a message on the session's stream that `wanted` accepts.
async fn wait_for(
    fx: &Fixture,
    stream: StreamId,
    what: &str,
    wanted: impl Fn(&Value) -> bool,
) -> Value {
    let started = Instant::now();
    loop {
        if let Some(found) = fx.streams.lsp_messages(stream).into_iter().find(&wanted) {
            return found;
        }
        if started.elapsed() >= WAIT {
            let seen: Vec<String> = fx
                .streams
                .lsp_messages(stream)
                .iter()
                .map(|m| format!("{} {}", m["method"], m["params"]["uri"]))
                .collect();
            panic!("no {what} within {WAIT:?}; seen: {seen:?}");
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

fn completion_items(result: &Value) -> usize {
    match result {
        Value::Array(items) => items.len(),
        Value::Object(list) => list
            .get("items")
            .and_then(Value::as_array)
            .map_or(0, Vec::len),
        _ => 0,
    }
}

async fn spike(language: Language) {
    let program = on_path(language.server)
        .unwrap_or_else(|| panic!("{} is not on the PATH", language.server));
    eprintln!("{}: {}", language.server, program.display());

    let fx = fixture().await;
    *fx.installer.program.lock().unwrap() = Some(program);
    *fx.installer.args.lock().unwrap() = language.args.iter().map(|a| (*a).to_owned()).collect();

    // The organisation profile's pin for the language (the base settings carry Go and Rust only).
    let mut settings = support::settings();
    settings.language_servers.insert(
        language.key.to_owned(),
        ApprovedServers {
            approved: vec![pin(language.server, "installed")],
            default: language.server.to_owned(),
        },
    );
    fx.settings.send(settings).unwrap();
    // The fixture leaves the service unstarted; `start` reconciles the settings just sent.
    fx.service.start().await.unwrap();
    let started = Instant::now();
    while !fx
        .service
        .language_plugins()
        .await
        .unwrap()
        .iter()
        .any(|plugin| plugin.language == language.key)
    {
        assert!(started.elapsed() < Duration::from_secs(10), "plug-in row");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    // The repository from the fixture, and a worktree of it on its own branch.
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(language.fixture);
    let repository_folder = fx.dir.0.join(format!("{}-repository", language.fixture));
    copy_folder(&source, &repository_folder);
    let repo = support::repository(&repository_folder, &[]);
    let worktree = fx.dir.0.join(format!("{}-worktree", language.fixture));
    repo.worktree("spike-task", &worktree, None)
        .expect("add the worktree");

    let place = fx.place(&worktree).await;
    let project = fx
        .service
        .open_project(place, fx.workspace)
        .await
        .expect("open the worktree as a project");
    fx.scanned(place).await;
    fx.service
        .answer_language_servers(project.id, true)
        .await
        .expect("allow language servers");

    support::write(&worktree, language.file, language.broken);
    let session = fx
        .service
        .editor_open(project.id, language.file)
        .await
        .expect("open the editor");
    eprintln!("server line: {}", session.server_line);
    assert!(
        session.server_line.ends_with("Running"),
        "the server did not start: {}",
        session.server_line
    );

    let uri = uri_of(&worktree.join(language.file));
    fx.service
        .lsp_send(
            session.stream,
            json!({
                "jsonrpc": "2.0",
                "method": "textDocument/didOpen",
                "params": {"textDocument": {
                    "uri": uri, "languageId": language.language_id, "version": 1,
                    "text": language.broken,
                }},
            }),
        )
        .await
        .expect("didOpen");

    let diagnostics = wait_for(&fx, session.stream, "diagnostics", |message| {
        message["method"] == "textDocument/publishDiagnostics"
            && message["params"]["uri"]
                .as_str()
                .is_some_and(|sent| same_uri(sent, &uri))
            && message["params"]["diagnostics"]
                .as_array()
                .is_some_and(|list| !list.is_empty())
    })
    .await;
    eprintln!("diagnostics: {}", diagnostics["params"]["diagnostics"]);

    // Completion: asked again until the server has indexed enough to answer with an item.
    let (line, character) = language.completion_at;
    let started = Instant::now();
    let mut id = 1000;
    loop {
        id += 1;
        fx.service
            .lsp_send(
                session.stream,
                json!({
                    "jsonrpc": "2.0", "id": id,
                    "method": "textDocument/completion",
                    "params": {
                        "textDocument": {"uri": uri},
                        "position": {"line": line, "character": character},
                    },
                }),
            )
            .await
            .expect("completion");
        let answer = wait_for(&fx, session.stream, "completion answer", |message| {
            message["id"] == id && message.get("method").is_none()
        })
        .await;
        let count = completion_items(&answer["result"]);
        if count > 0 {
            eprintln!("completion: {count} items");
            break;
        }
        assert!(
            started.elapsed() < WAIT,
            "no completion item within {WAIT:?}: {answer}"
        );
        tokio::time::sleep(Duration::from_secs(2)).await;
    }

    fx.service.editor_close(session.stream).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "spike C-33: needs gopls and Go on the PATH"]
async fn go_server_works_in_a_worktree() {
    spike(GO).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "spike C-33: needs rust-analyzer and cargo on the PATH"]
async fn rust_server_works_in_a_worktree() {
    spike(RUST).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "spike C-33: needs typescript-language-server and typescript on the PATH"]
async fn typescript_server_works_in_a_worktree() {
    spike(TYPESCRIPT).await;
}
