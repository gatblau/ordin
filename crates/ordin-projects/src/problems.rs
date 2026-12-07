//! New problems (ADR-054, SA-LSP-03; Internal Logic 6).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};

use crate::editor::language_of;
use crate::error::ProjectError;
use crate::git;
use crate::lsp::{uri_of, Instance, InstanceKey};
use crate::service::{lock, ProjectService};
use crate::store::{self, TaskRow};
use crate::types::Problem;

/// One diagnostic, read from a server's message.
#[derive(Debug, Clone)]
pub(crate) struct Diagnostic {
    pub line: u32,
    pub character: u32,
    pub severity: String,
    pub code: Option<String>,
    pub message: String,
}

fn severity_word(value: &Value) -> &'static str {
    match value.as_u64() {
        Some(1) => "error",
        Some(2) => "warning",
        Some(3) => "information",
        Some(4) => "hint",
        _ => "error",
    }
}

fn diagnostic_of(value: &Value) -> Diagnostic {
    Diagnostic {
        line: value["range"]["start"]["line"].as_u64().unwrap_or(0) as u32,
        character: value["range"]["start"]["character"].as_u64().unwrap_or(0) as u32,
        severity: severity_word(&value["severity"]).to_owned(),
        code: match &value["code"] {
            Value::String(code) => Some(code.clone()),
            Value::Number(code) => Some(code.to_string()),
            _ => None,
        },
        message: value["message"].as_str().unwrap_or_default().to_owned(),
    }
}

fn contains(range: &Value, line: u32, character: u32) -> bool {
    let at = |point: &Value| {
        (
            point["line"].as_u64().unwrap_or(0),
            point["character"].as_u64().unwrap_or(0),
        )
    };
    let here = (u64::from(line), u64::from(character));
    at(&range["start"]) <= here && here <= at(&range["end"])
}

/// The innermost symbol containing the point: the names from the outermost down, joined.
pub(crate) fn enclosing_symbol(symbols: &Value, line: u32, character: u32) -> String {
    fn walk(symbols: &[Value], line: u32, character: u32, path: &mut Vec<String>) {
        for symbol in symbols {
            // A `DocumentSymbol` has `range`; a `SymbolInformation` has `location.range`.
            let range = if symbol["range"].is_object() {
                &symbol["range"]
            } else {
                &symbol["location"]["range"]
            };
            if contains(range, line, character) {
                path.push(symbol["name"].as_str().unwrap_or_default().to_owned());
                if let Some(children) = symbol["children"].as_array() {
                    walk(children, line, character, path);
                }
                return;
            }
        }
    }
    let mut path = Vec::new();
    if let Some(list) = symbols.as_array() {
        walk(list, line, character, &mut path);
    }
    path.join("/")
}

/// What identifies a diagnostic across the task and the base: code (message when no code),
/// severity and enclosing symbol, for one file.
fn identity(diagnostic: &Diagnostic, symbols: &Value) -> (String, String, String) {
    (
        diagnostic
            .code
            .clone()
            .unwrap_or_else(|| diagnostic.message.clone()),
        diagnostic.severity.clone(),
        enclosing_symbol(symbols, diagnostic.line, diagnostic.character),
    )
}

/// Each file's diagnostics with its symbols, read after the server settles.
async fn read_back(
    instance: &Arc<Instance>,
    uris: &[(String, String)],
    request: Duration,
) -> Result<BTreeMap<String, (Vec<Diagnostic>, Value)>, ProjectError> {
    let mut out = BTreeMap::new();
    for (file, uri) in uris {
        let diagnostics: Vec<Diagnostic> = instance
            .diagnostics_of(uri)
            .iter()
            .map(diagnostic_of)
            .collect();
        let symbols = instance
            .request(
                "textDocument/documentSymbol",
                json!({"textDocument": {"uri": uri}}),
                request,
            )
            .await?;
        out.insert(file.clone(), (diagnostics, symbols));
    }
    Ok(out)
}

/// PRJ-FBR-13: in the one instance on the project folder, each changed file is opened with its text
/// at the base commit, read back, then changed to its text now and read back again. A file new
/// on the branch has no base reading; a file the branch deleted has nothing to read now.
// spec: ordin-desktop/components/ProjectService#PRJ-FBR-13
async fn collect_both(
    instance: &Arc<Instance>,
    language: &str,
    files: &[(String, Option<String>)],
    timing: (Duration, Duration, Duration),
) -> Result<
    (
        BTreeMap<String, (Vec<Diagnostic>, Value)>,
        BTreeMap<String, (Vec<Diagnostic>, Value)>,
    ),
    ProjectError,
> {
    let (settle, limit, request) = timing;
    let mut at_base = Vec::new();
    let mut now = Vec::new();
    for (file, base_text) in files {
        let path = instance.root.join(file);
        let uri = uri_of(&path);
        let current = tokio::fs::read_to_string(&path).await.ok();
        let first = base_text.as_deref().or(current.as_deref());
        let Some(first) = first else {
            continue;
        };
        instance.open_document(&uri, language, first)?;
        if base_text.is_some() {
            at_base.push((file.clone(), uri.clone()));
        }
        if current.is_some() {
            now.push((file.clone(), uri, current));
        }
    }
    instance.settled(settle, limit).await;
    let in_base = read_back(instance, &at_base, request).await?;
    let mut uris = Vec::new();
    for (file, uri, text) in now {
        if let Some(text) = text {
            instance.notify(
                "textDocument/didChange",
                json!({
                    "textDocument": {"uri": uri, "version": 2},
                    "contentChanges": [{"text": text}],
                }),
            )?;
        }
        uris.push((file, uri));
    }
    instance.settled(settle, limit).await;
    let in_task = read_back(instance, &uris, request).await?;
    Ok((in_task, in_base))
}

impl ProjectService {
    /// The new problems of one language: the files now against the same files at the base.
    async fn language_problems(
        &self,
        row: &TaskRow,
        language: &str,
        files: &[String],
        folder: &Path,
    ) -> Result<Vec<Problem>, ProjectError> {
        let timing = {
            let tunables = lock(&self.tunables);
            (
                tunables.diagnostics_settle,
                tunables.lsp_start_timeout,
                tunables.lsp_request_timeout,
            )
        };
        let mut pairs = Vec::new();
        for file in files {
            let (path, commit, name) = (
                folder.to_path_buf(),
                row.task.base_commit.clone(),
                file.clone(),
            );
            let base = git::blocking(move || git::optional_file_at(&path, &commit, &name)).await?;
            pairs.push((
                file.clone(),
                base.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()),
            ));
        }
        let key = InstanceKey::Task(row.task.id, language.to_owned());
        let instance = self.instance(key, folder, language).await?;
        let (in_task, in_base) = collect_both(&instance, language, &pairs, timing).await?;
        let mut problems = Vec::new();
        for (file, (diagnostics, symbols)) in in_task {
            let known: Vec<_> = in_base
                .get(&file)
                .map(|(list, base_symbols)| {
                    list.iter().map(|d| identity(d, base_symbols)).collect()
                })
                .unwrap_or_default();
            for diagnostic in diagnostics {
                if !known.contains(&identity(&diagnostic, &symbols)) {
                    problems.push(Problem {
                        file: file.clone(),
                        line: diagnostic.line,
                        severity: diagnostic.severity,
                        code: diagnostic.code,
                        message: diagnostic.message,
                    });
                }
            }
        }
        Ok(problems)
    }

    /// Internal Logic 6.1 and 6.2. A language not confirmed for worktrees (C-33), or whose server
    /// fails or may not run, adds no line and marks the task unchecked. Returns the count stored.
    // spec: ordin-desktop/components/ProjectService#C-33
    // spec: ordin-desktop/components/ProjectService#SA-LSP-03
    // spec: ordin-desktop/components/ProjectService#ADR-054
    pub(crate) async fn find_new_problems(&self, row: &TaskRow, files: &[String]) -> u32 {
        let confirmed = lock(&self.tunables).worktree_confirmed.clone();
        let mut by_language: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        let mut unchecked = false;
        for file in files {
            match language_of(file) {
                Some(language) if confirmed.contains(language) => {
                    by_language.entry(language).or_default().push(file.clone());
                }
                Some(_) => unchecked = true,
                None => {}
            }
        }
        let count = if by_language.is_empty() {
            0
        } else {
            let (count, failed) = self.stored_problems(row, &by_language).await;
            unchecked |= failed;
            count
        };
        if let Err(error) = store::set_problems_unchecked(&self.pool, row.task.id, unchecked).await
        {
            crate::log::background_failed("new_problems", error.code());
        }
        count
    }

    /// The count stored, and whether some language could not be read.
    async fn stored_problems(
        &self,
        row: &TaskRow,
        by_language: &BTreeMap<&str, Vec<String>>,
    ) -> (u32, bool) {
        match self.problems_with_base(row, by_language).await {
            Ok((problems, failed)) => {
                let count = problems.len();
                if let Err(error) =
                    store::set_new_problems(&self.pool, row.task.id, &problems).await
                {
                    crate::log::background_failed("new_problems", error.code());
                }
                (u32::try_from(count).unwrap_or(u32::MAX), failed)
            }
            Err(error) => {
                crate::log::background_failed("new_problems", error.code());
                (0, true)
            }
        }
    }

    async fn problems_with_base(
        &self,
        row: &TaskRow,
        by_language: &BTreeMap<&str, Vec<String>>,
    ) -> Result<(Vec<Problem>, bool), ProjectError> {
        let folder = self.task_folder(row).await?;
        let mut problems = Vec::new();
        let mut failed = false;
        for (language, files) in by_language {
            match self.language_problems(row, language, files, &folder).await {
                Ok(found) => problems.extend(found),
                Err(error) => {
                    failed = true;
                    crate::log::background_failed("language_problems", error.code());
                }
            }
        }
        Ok((problems, failed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn symbol(name: &str, from: u64, to: u64, children: Value) -> Value {
        json!({
            "name": name,
            "range": {"start": {"line": from, "character": 0}, "end": {"line": to, "character": 0}},
            "children": children,
        })
    }

    #[test]
    fn the_innermost_symbol_names_the_place() {
        let symbols = json!([
            symbol("Rates", 0, 10, json!([symbol("fetch", 2, 5, json!([]))])),
            symbol("other", 11, 12, json!([])),
        ]);
        assert_eq!(enclosing_symbol(&symbols, 3, 0), "Rates/fetch");
        assert_eq!(enclosing_symbol(&symbols, 8, 0), "Rates");
        assert_eq!(enclosing_symbol(&symbols, 20, 0), "");
        let information = json!([{
            "name": "fetch",
            "location": {"range": {"start": {"line": 1, "character": 0}, "end": {"line": 4, "character": 0}}},
        }]);
        assert_eq!(enclosing_symbol(&information, 2, 0), "fetch");
    }

    #[test]
    fn a_diagnostic_keeps_its_code_as_text() {
        let read = diagnostic_of(&json!({
            "range": {"start": {"line": 4, "character": 2}},
            "severity": 2, "code": 1002, "message": "m",
        }));
        assert_eq!(read.code.as_deref(), Some("1002"));
        assert_eq!(read.severity, "warning");
        assert_eq!(read.line, 4);
        assert_eq!(severity_word(&json!(3)), "information");
        assert_eq!(severity_word(&json!(4)), "hint");
        assert_eq!(severity_word(&Value::Null), "error");
    }
}
