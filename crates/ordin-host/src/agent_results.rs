//! OH-AF-1 to OH-AF-3: the files a handed task leaves in its agent's own folder, which neither the
//! person nor another agent can see, are copied to the workspace's results when the task ends.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// OH-AF-2: what the agent's folder held when the task started: relative path to (size, change time).
pub(crate) type Snapshot = HashMap<String, (u64, Option<SystemTime>)>;

/// OH-AF-2: the files the program itself puts in an agent's folder; never copied.
const PROGRAM_FILES: [&str; 5] = [
    "CLAUDE.md",
    "AGENTS.md",
    "instructions.md",
    "ordin.lock",
    "plugin",
];
/// OH-AF-2: at most this many files are copied for one task.
pub(crate) const MAX_FILES: usize = 20;
/// OH-AF-2: a file larger than this is left where it is.
const MAX_BYTES: u64 = 10 * 1024 * 1024;
/// OH-AF-2: how deep below the folder files are looked for.
const MAX_DEPTH: usize = 4;

/// The agent's own folder, `<agents dir>/<agent instance id>/folder` (AgentFolderManager).
pub(crate) fn folder_of(agents_dir: &Path, agent: ordin_types::AgentInstanceId) -> PathBuf {
    agents_dir.join(agent.to_string()).join("folder")
}

fn walk(dir: &Path, prefix: &str, depth: usize, out: &mut Snapshot) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // Hidden entries (the harness's own settings) and the program's files are never copied.
        if name.starts_with('.') || (depth == 0 && PROGRAM_FILES.contains(&name.as_str())) {
            continue;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let rel = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        if kind.is_dir() {
            if depth + 1 < MAX_DEPTH {
                walk(&entry.path(), &rel, depth + 1, out);
            }
        } else if kind.is_file() {
            if let Ok(meta) = entry.metadata() {
                out.insert(rel, (meta.len(), meta.modified().ok()));
            }
        }
    }
}

/// OH-AF-2: the folder's files now; empty when the folder cannot be read.
pub(crate) fn snapshot(folder: &Path) -> Snapshot {
    let mut out = Snapshot::new();
    walk(folder, "", 0, &mut out);
    out
}

/// OH-AF-2: the files added or changed since `before`, at most `MAX_FILES` and each at most
/// `MAX_BYTES`, by path; and how many were left out.
// spec: ordin-desktop/components/OrdinHost#OH-AF-2
pub(crate) fn left_by_task(folder: &Path, before: &Snapshot) -> (Vec<String>, usize) {
    let mut changed: Vec<String> = snapshot(folder)
        .into_iter()
        .filter(|(path, now)| before.get(path) != Some(now))
        .filter(|(_, (size, _))| *size <= MAX_BYTES)
        .map(|(path, _)| path)
        .collect();
    changed.sort();
    let over = changed.len().saturating_sub(MAX_FILES);
    changed.truncate(MAX_FILES);
    (changed, over)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_tasks_own_files_are_found() {
        let dir = crate::tests::support::TempDir::new();
        let root = dir.0.as_path();
        std::fs::write(root.join("CLAUDE.md"), "x").unwrap();
        std::fs::write(root.join("instructions.md"), "x").unwrap();
        std::fs::create_dir_all(root.join(".claude")).unwrap();
        std::fs::create_dir_all(root.join("plugin")).unwrap();
        std::fs::write(root.join("plugin/p.md"), "x").unwrap();
        std::fs::write(root.join("old.md"), "kept").unwrap();
        let before = snapshot(root);
        assert_eq!(before.keys().collect::<Vec<_>>(), vec!["old.md"]);
        std::fs::write(root.join(".claude/settings.json"), "{}").unwrap();
        std::fs::write(root.join("ordin.lock"), "y").unwrap();
        std::fs::write(root.join("report.md"), "new").unwrap();
        std::fs::create_dir_all(root.join("notes")).unwrap();
        std::fs::write(root.join("notes/a.md"), "new").unwrap();
        let (found, over) = left_by_task(root, &before);
        assert_eq!(found, vec!["notes/a.md", "report.md"]);
        assert_eq!(over, 0);
    }

    #[test]
    fn at_most_twenty_files_are_found() {
        let dir = crate::tests::support::TempDir::new();
        for n in 0..25 {
            std::fs::write(dir.0.as_path().join(format!("f{n:02}.md")), "x").unwrap();
        }
        let (found, over) = left_by_task(dir.0.as_path(), &Snapshot::new());
        assert_eq!(found.len(), MAX_FILES);
        assert_eq!(over, 5);
    }
}
