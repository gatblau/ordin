//! ProjectService.md PRJ-LHC-9 (amended 2026-12-06, smoke-test fix): the TypeScript helper is given
//! the TypeScript installed beside it when the folder has none of its own.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::lsp::{initialization_options, tsserver_choice, TsServer};

/// A folder of its own under the system temp folder, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let path =
            std::env::temp_dir().join(format!("ordin-tsserver-{}", uuid::Uuid::now_v7().simple()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn touch(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "").unwrap();
}

/// `<prefix>/bin/typescript-language-server`, with or without a global TypeScript.
fn npm_prefix(with_typescript: bool) -> (TempDir, PathBuf) {
    let prefix = TempDir::new();
    let helper = prefix.path().join("bin/typescript-language-server");
    touch(&helper);
    if with_typescript {
        touch(
            &prefix
                .path()
                .join("lib/node_modules/typescript/lib/tsserver.js"),
        );
    }
    (prefix, helper)
}

// spec: ordin-desktop/components/ProjectService#PRJ-LHC-9
#[test]
fn the_folders_own_typescript_wins() {
    let (_prefix, helper) = npm_prefix(true);
    let folder = TempDir::new();
    touch(
        &folder
            .path()
            .join("node_modules/typescript/lib/tsserver.js"),
    );
    assert_eq!(tsserver_choice(folder.path(), &helper), TsServer::Workspace);
    let options = initialization_options(&json!({}), "typescript", folder.path(), &helper);
    assert_eq!(options, json!({}), "the helper finds the folder's own");
}

// spec: ordin-desktop/components/ProjectService#PRJ-LHC-9
#[test]
fn the_global_typescript_beside_the_helper_is_given() {
    let (prefix, helper) = npm_prefix(true);
    let folder = TempDir::new();
    let expected = prefix
        .path()
        .join("lib/node_modules/typescript/lib/tsserver.js");
    assert_eq!(
        tsserver_choice(folder.path(), &helper),
        TsServer::Global(expected.clone())
    );
    let options = initialization_options(
        &json!({ "preferences": { "quoteStyle": "single" } }),
        "typescript",
        folder.path(),
        &helper,
    );
    assert_eq!(
        options["tsserver"]["path"],
        json!(expected.to_string_lossy())
    );
    assert_eq!(
        options["preferences"]["quoteStyle"],
        json!("single"),
        "settings kept"
    );
}

// spec: ordin-desktop/components/ProjectService#PRJ-LHC-9
#[test]
fn a_tsserver_path_in_the_settings_is_kept() {
    let (_prefix, helper) = npm_prefix(true);
    let folder = TempDir::new();
    let given = json!({ "tsserver": { "path": "/own/tsserver.js" } });
    let options = initialization_options(&given, "typescript", folder.path(), &helper);
    assert_eq!(options["tsserver"]["path"], json!("/own/tsserver.js"));
}

// spec: ordin-desktop/components/ProjectService#PRJ-LHC-9
#[test]
fn the_windows_npm_folder_layout_is_found() {
    let folder_npm = TempDir::new();
    let helper = folder_npm.path().join("typescript-language-server.cmd");
    touch(&helper);
    let tsserver = folder_npm
        .path()
        .join("node_modules/typescript/lib/tsserver.js");
    touch(&tsserver);
    let folder = TempDir::new();
    assert_eq!(
        tsserver_choice(folder.path(), &helper),
        TsServer::Global(tsserver)
    );
}

// spec: ordin-desktop/components/ProjectService#PRJ-LHC-9
#[test]
fn neither_is_missing_and_other_languages_are_untouched() {
    let (_prefix, helper) = npm_prefix(false);
    let folder = TempDir::new();
    assert_eq!(tsserver_choice(folder.path(), &helper), TsServer::Missing);
    let settings = json!({ "a": 1 });
    assert_eq!(
        initialization_options(&settings, "typescript", folder.path(), &helper),
        settings
    );
    assert_eq!(
        initialization_options(&settings, "go", folder.path(), &helper),
        settings
    );
}

fn on_path(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|dir| dir.join(name))
            .find(|p| p.is_file())
    })
}

/// The real helper, started on an empty folder as the health check does, answers `initialize`
/// once given the global TypeScript (the Mac smoke test's failure). Skipped where the helper is not
/// installed; the server's test image has it.
// spec: ordin-desktop/components/ProjectService#PRJ-LHC-9
#[tokio::test]
async fn the_real_helper_answers_from_an_empty_folder() {
    let Some(helper) = on_path("typescript-language-server") else {
        eprintln!("typescript-language-server is not installed here; skipped");
        return;
    };
    let helper = std::fs::canonicalize(&helper).unwrap_or(helper);
    // npm links `<prefix>/bin/typescript-language-server` into the package; the prefix is the
    // link's folder's parent, so resolve the link's folder rather than the target's.
    let link = on_path("typescript-language-server").unwrap();
    let folder = TempDir::new();
    let choice = tsserver_choice(folder.path(), &link);
    assert!(
        matches!(choice, TsServer::Global(_)),
        "{choice:?} beside {}",
        link.display()
    );
    let options = initialization_options(&Value::Null, "typescript", folder.path(), &link);
    let message = json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {
            "processId": std::process::id(),
            "rootUri": format!("file://{}", folder.path().display()),
            "capabilities": {},
            "initializationOptions": options,
        }
    })
    .to_string();
    let mut child = tokio::process::Command::new(&helper)
        .arg("--stdio")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin
        .write_all(format!("Content-Length: {}\r\n\r\n{message}", message.len()).as_bytes())
        .await
        .unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let mut seen = String::new();
    let read = tokio::time::timeout(Duration::from_secs(20), async {
        let mut buf = [0u8; 4096];
        while !seen.contains("\"id\":1") {
            let n = stdout.read(&mut buf).await.unwrap();
            if n == 0 {
                break;
            }
            seen.push_str(&String::from_utf8_lossy(&buf[..n]));
        }
    })
    .await;
    assert!(read.is_ok(), "no answer in 20 s: {seen}");
    assert!(seen.contains("\"result\""), "initialize refused: {seen}");
    assert!(!seen.contains("\"error\""), "initialize refused: {seen}");
}
