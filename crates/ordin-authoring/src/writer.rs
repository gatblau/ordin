//! §W: parts are written to disk by fixed code, through the target format's plug-in (ADR-085).
//! The model's output never reaches a file except through this writer.

use std::collections::BTreeMap;
use std::path::{Component, Path};
use std::sync::Arc;

use ordin_format_plugins::{
    AgentFormat, FormatError, FormatId, FormatPlugins, LossReport, ModelPart, SourceTree,
    WriteRequest,
};

use crate::error::AuthoringError;

/// What a write left in the folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenParts {
    /// Repository-relative paths written, `files` then `starting_files`, each once, sorted.
    pub paths: Vec<String>,
    /// What the target format could not hold, kept for the checks (§E).
    pub loss_report: LossReport,
}

/// Writes parts into a folder (a draft worktree or a builder run's draft folder).
pub struct PartWriter {
    formats: Arc<FormatPlugins>,
}

impl PartWriter {
    pub fn new(formats: Arc<FormatPlugins>) -> Self {
        Self { formats }
    }

    /// `plugin.write` over the folder as it is now; every `files` and `starting_files` entry is
    /// written by this service (mode `0600`, paths validated as repository-relative).
    // spec: ordin-desktop/components/AuthoringService#AB-16
    pub fn write(
        &self,
        folder: &Path,
        format: AgentFormat,
        parts: Vec<ModelPart>,
        bodies: BTreeMap<String, String>,
        starting_vocabulary: Vec<ModelPart>,
    ) -> Result<WrittenParts, AuthoringError> {
        let existing = read_folder(folder)?;
        let plugin = self.formats.get(FormatId::from(format));
        let outcome = plugin
            .write(&WriteRequest {
                parts,
                borrowed: Vec::new(),
                bodies,
                package: None,
                existing,
                starting_vocabulary,
            })
            .map_err(format_error)?;
        let mut all = outcome.files;
        for (path, bytes) in outcome.starting_files {
            all.entry(path).or_insert(bytes);
        }
        write_files(folder, &all)?;
        Ok(WrittenParts {
            paths: all.into_keys().collect(),
            loss_report: outcome.loss_report,
        })
    }
}

pub(crate) fn format_error(error: FormatError) -> AuthoringError {
    match error {
        FormatError::WriteUnsupported { .. } => AuthoringError::FormatNotWritable,
        // A part the format cannot write is the builder's to correct, so it is named (AB-PF-2).
        // spec: ordin-desktop/components/AuthoringService#AB-PF-3
        FormatError::PartInvalid { identifier, code } => {
            let reason = if code == "starting_vocabulary_missing" {
                "it cites a category, class, audience role, loop strategy or memory content class \
                 this workspace has no vocabulary for; leave those fields empty or use the built-in \
                 terms"
                    .to_owned()
            } else {
                format!("the format cannot write it ({code})")
            };
            AuthoringError::FieldsInvalidAt {
                at: format!("part {identifier}"),
                reason,
            }
        }
        other => {
            tracing::error!(
                component = "authoring",
                code = other.code(),
                "authoring.write_failed"
            );
            AuthoringError::StoreFailed
        }
    }
}

/// A path the format returned is written only when it is relative, has no `..`, `.` or empty
/// segment, uses `/` only, and names no `.git` entry.
pub(crate) fn safe_relative(path: &str) -> bool {
    if path.is_empty() || path.contains('\\') || path.starts_with('/') {
        return false;
    }
    let p = Path::new(path);
    p.components().all(|c| match c {
        Component::Normal(s) => s != ".git" && !s.is_empty(),
        _ => false,
    }) && path
        .split('/')
        .all(|s| !s.is_empty() && s != "." && s != "..")
}

pub(crate) fn write_files(
    folder: &Path,
    files: &BTreeMap<String, Vec<u8>>,
) -> Result<(), AuthoringError> {
    if let Some(bad) = files.keys().find(|p| !safe_relative(p)) {
        tracing::error!(
            component = "authoring",
            path_len = bad.len(),
            "authoring.write_path_refused"
        );
        return Err(AuthoringError::StoreFailed);
    }
    for (path, bytes) in files {
        let target = folder.join(path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(io_error)?;
        }
        write_private(&target, bytes)?;
    }
    Ok(())
}

#[cfg(unix)]
fn write_private(target: &Path, bytes: &[u8]) -> Result<(), AuthoringError> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(target)
        .map_err(io_error)?;
    file.write_all(bytes).map_err(io_error)?;
    // A file that existed before keeps its old mode through `open`; set it again.
    std::fs::set_permissions(target, std::fs::Permissions::from_mode(0o600)).map_err(io_error)
}

#[cfg(not(unix))]
fn write_private(target: &Path, bytes: &[u8]) -> Result<(), AuthoringError> {
    std::fs::write(target, bytes).map_err(io_error)
}

fn io_error(error: std::io::Error) -> AuthoringError {
    tracing::error!(component = "authoring", kind = ?error.kind(), "authoring.write_failed");
    AuthoringError::StoreFailed
}

/// The folder as a `SourceTree`; `.git` is skipped; a missing folder is an empty tree.
pub(crate) fn read_folder(root: &Path) -> Result<SourceTree, AuthoringError> {
    let mut tree = BTreeMap::new();
    if root.exists() {
        walk(root, root, &mut tree)?;
    }
    Ok(SourceTree(tree))
}

fn walk(
    root: &Path,
    dir: &Path,
    tree: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), AuthoringError> {
    for entry in std::fs::read_dir(dir).map_err(io_error)? {
        let entry = entry.map_err(io_error)?;
        let path = entry.path();
        let kind = entry.file_type().map_err(io_error)?;
        if entry.file_name() == ".git" || kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            walk(root, &path, tree)?;
        } else if kind.is_file() {
            let relative = path
                .strip_prefix(root)
                .map_err(|_| AuthoringError::StoreFailed)?
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            tree.insert(relative, std::fs::read(&path).map_err(io_error)?);
        }
    }
    Ok(())
}
