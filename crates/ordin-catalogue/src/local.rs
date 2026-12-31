//! The person's own *My agents* repository (CatalogueService.md CAT-MY-1 to CAT-MY-4): a git
//! repository in the app's data folder with no remote, read like any other repository. The agent
//! builder's passed runs are committed to it and ingested from it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ordin_agent_model::{PartKind, VocabularySet};
use ordin_format_plugins::{FormatId, ReadRequest, SourceTree, UnmappedReason};
use ordin_types::domain::agents::{AgentRepository, RepositorySource};
use ordin_types::{AgentRepositoryId, PartId};
use sqlx::Row;

use crate::db::{now_text, read_repos, RepoRow};
use crate::error::CatalogueError;
use crate::git;
use crate::service::CatalogueService;
use crate::types::FetchResult;

/// CAT-MY-1: the one `Local` row's fixed values.
const LOCAL_NAME: &str = "My agents";
pub(crate) const LOCAL_HOST: &str = "local";
pub(crate) const LOCAL_REPOSITORY: &str = "my-agents";
const LOCAL_BRANCH: &str = "main";
/// CAT-MY-1: the `AgentRepositoryRef` address of *My agents*.
pub(crate) const LOCAL_ADDRESS: &str = "local:my-agents";
/// CAT-MY-3: the most files and bytes one added agent may hold.
const MAX_LOCAL_FILES: usize = 500;
const MAX_LOCAL_BYTES: u64 = 20 * 1024 * 1024;

fn invalid(detail: impl Into<String>) -> CatalogueError {
    CatalogueError::permanent("CAT_LOCAL_AGENT_INVALID", detail)
}

fn write_failed(detail: impl Into<String>) -> CatalogueError {
    CatalogueError::retryable("CAT_LOCAL_WRITE_FAILED", detail)
}

/// A repository-relative path: '/'-separated names, none empty, `.`, `..` or `.git` (CAT-MY-3).
fn valid_relative(path: &str) -> bool {
    !path.is_empty()
        && path.split('/').all(|name| {
            !name.is_empty()
                && name != "."
                && name != ".."
                && !name.eq_ignore_ascii_case(".git")
                && !name.contains('\\')
                && !name.chars().any(char::is_control)
        })
}

/// Every file under `folder/models/`, keyed by its path relative to `folder` (so `models/...`),
/// with the limits and path checks of CAT-MY-3.
fn read_models(folder: &Path) -> Result<BTreeMap<String, Vec<u8>>, CatalogueError> {
    let models = folder.join("models");
    if !models.is_dir() {
        return Err(invalid("the folder holds no models/ tree"));
    }
    let found = git::read_folder(&models).map_err(|e| write_failed(e.to_string()))?;
    let mut files = BTreeMap::new();
    let mut total: u64 = 0;
    for (relative, bytes) in found {
        let path = format!("models/{relative}");
        if !valid_relative(&path) {
            return Err(invalid(format!("{path}: not a repository path")));
        }
        total += bytes.len() as u64;
        files.insert(path, bytes);
        if files.len() > MAX_LOCAL_FILES || total > MAX_LOCAL_BYTES {
            return Err(CatalogueError::permanent(
                "CAT_AGENT_TOO_LARGE",
                "the agent's files exceed 500 files or 20 MiB",
            ));
        }
    }
    Ok(files)
}

/// CAT-MY-8: `bytes` with its manifest's `status: draft` stated as `status: approved`, or None
/// when the file states no draft status. Only the `metadata:` block of a YAML file, or of a
/// Markdown file's front matter, is read; a body is never changed.
fn approved_copy(path: &str, bytes: &[u8]) -> Option<Vec<u8>> {
    let markdown = path.ends_with(".md");
    if !(markdown || path.ends_with(".yaml") || path.ends_with(".yml")) {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?;
    let mut out = String::with_capacity(text.len());
    let mut changed = false;
    let mut in_header = !markdown;
    let mut fences = 0;
    let mut in_metadata = false;
    let mut child: Option<usize> = None;
    for line in text.split_inclusive('\n') {
        let bare = line.trim_end_matches(['\n', '\r']);
        if markdown && fences < 2 && bare == "---" {
            fences += 1;
            in_header = fences == 1;
            in_metadata = false;
            out.push_str(line);
            continue;
        }
        if in_header {
            if !bare.starts_with([' ', '\t']) && !bare.is_empty() {
                in_metadata = bare.trim_end() == "metadata:";
                child = None;
            } else if in_metadata && !changed && !bare.trim().is_empty() {
                let indent = bare.len() - bare.trim_start().len();
                // Only a key of `metadata:` itself, not one nested deeper.
                if *child.get_or_insert(indent) != indent {
                    out.push_str(line);
                    continue;
                }
                let value = bare.trim_start().strip_prefix("status:").map(str::trim);
                if matches!(value, Some("draft" | "\"draft\"" | "'draft'")) {
                    out.push_str(&bare[..indent]);
                    out.push_str("status: approved");
                    out.push_str(&line[bare.len()..]);
                    changed = true;
                    continue;
                }
            }
        }
        out.push_str(line);
    }
    changed.then(|| out.into_bytes())
}

impl CatalogueService {
    /// The clone of *My agents* (CAT-MY-1).
    pub(crate) fn local_clone_path(&self) -> PathBuf {
        self.clone_path(LOCAL_HOST, LOCAL_REPOSITORY)
    }

    /// The read `Local` row, if any.
    async fn local_row(&self) -> Result<Option<RepoRow>, CatalogueError> {
        Ok(read_repos(self.pool()?)
            .await?
            .into_iter()
            .find(|r| r.source == RepositorySource::Local && r.is_read()))
    }

    /// CAT-MY-2: *My agents*, made the first time it is asked for. Idempotent.
    // spec: ordin-desktop/components/CatalogueService#CAT-MY-2
    pub async fn my_agents(&self) -> Result<AgentRepository, CatalogueError> {
        let clone = self.local_clone_path();
        let clone_text = clone.to_string_lossy().into_owned();
        let source_lock = self.clone_lock(&clone_text);
        let _held = source_lock.lock().await;
        let made = {
            let clone = clone.clone();
            tokio::task::spawn_blocking(move || git::init_local(&clone, LOCAL_BRANCH))
                .await
                .map_err(|e| write_failed(e.to_string()))?
        };
        made.map_err(write_failed)?;
        if let Some(row) = self.local_row().await? {
            return Ok(row.public());
        }
        let id = AgentRepositoryId::new();
        // spec: ordin-desktop/components/CatalogueService#CAT-MY-1
        sqlx::query(
            "INSERT INTO agent_repositories (id, display_name, host, repository, protected_branch, format, \
             format_version, source, signed_merges_required, person_can_publish, person_can_curate, \
             last_fetched_commit, profile_key, clone_path, state, added_at) \
             VALUES (?1,?2,?3,?4,?5,'ordin','unknown','local',NULL,0,0,NULL,NULL,?6,'cloned',?7)",
        )
        .bind(id.to_string())
        .bind(LOCAL_NAME)
        .bind(LOCAL_HOST)
        .bind(LOCAL_REPOSITORY)
        .bind(LOCAL_BRANCH)
        .bind(&clone_text)
        .bind(now_text())
        .execute(self.pool()?)
        .await?;
        tracing::info!(
            component = "catalogue",
            repository_id = id.to_string().as_str(),
            source = "local",
            "catalogue.repository_added"
        );
        Ok(self.repo(id).await?.public())
    }

    /// CAT-MY-3: commits the agent in `folder/models/` to *My agents*, reads it, and returns its
    /// WorkspaceProfile's part.
    // spec: ordin-desktop/components/CatalogueService#CAT-MY-3
    pub async fn add_local_agent(&self, folder: &Path) -> Result<PartId, CatalogueError> {
        self.add_folder(folder, false).await
    }

    /// CAT-MY-8: as `add_local_agent`, for the folder of a passed builder run the person chose to
    /// add: the committed copy states every `draft` part as `approved`. The folder is not changed.
    /// Only the Authoring Service's Add to my agents calls it, after AB-MY-5 found the run passed.
    // spec: ordin-desktop/components/CatalogueService#CAT-MY-8
    pub async fn add_built_agent(&self, folder: &Path) -> Result<PartId, CatalogueError> {
        self.add_folder(folder, true).await
    }

    async fn add_folder(&self, folder: &Path, approve: bool) -> Result<PartId, CatalogueError> {
        let mut files = {
            let folder = folder.to_path_buf();
            tokio::task::spawn_blocking(move || read_models(&folder))
                .await
                .map_err(|e| write_failed(e.to_string()))??
        };
        if approve {
            for (path, bytes) in files.iter_mut() {
                if let Some(changed) = approved_copy(path, bytes) {
                    *bytes = changed;
                }
            }
        }
        let (identifier, version, name, in_folder) = self.one_profile(&files)?;
        let repository = self.my_agents().await?;
        let lock = self.lock_for(repository.id);
        let _held = lock.lock().await;
        let clone = self.local_clone_path();
        let before = {
            let clone = clone.clone();
            tokio::task::spawn_blocking(move || git::local_head(&clone, LOCAL_BRANCH))
                .await
                .map_err(|e| write_failed(e.to_string()))?
                .map_err(write_failed)?
        };
        let committed = {
            let clone = clone.clone();
            let message = format!("Add {name}");
            tokio::task::spawn_blocking(move || {
                git::commit_files(&clone, LOCAL_BRANCH, &files, &message)
            })
            .await
            .map_err(|e| write_failed(e.to_string()))?
            .map_err(write_failed)?
        };
        let row = self.repo(repository.id).await?;
        let run = self.fetch_and_ingest(&row).await;
        let refused = match &run.result {
            FetchResult::Ingested { .. } | FetchResult::Unchanged => None,
            FetchResult::CommitRefused { reason_code } => Some(reason_code.clone()),
            other => Some(format!("{other:?}")),
        };
        if let Some(reason) = refused {
            // The commit the catalogue refused is taken back, so *My agents* keeps reading.
            let back = tokio::task::spawn_blocking(move || {
                git::reset_branch(&clone, LOCAL_BRANCH, &before)
            })
            .await
            .map_err(|e| write_failed(e.to_string()))?;
            back.map_err(write_failed)?;
            return Err(invalid(format!("commit {committed} was refused: {reason}")));
        }
        // CAT-MY-5: an agent the read withholds is not added; the refusal names the parts that
        // withheld it and the Checker's reason, and *My agents* goes back to what it held.
        // spec: ordin-desktop/components/CatalogueService#CAT-MY-5
        if let Some(reason) = self.withheld_reason(repository.id, &identifier, &in_folder) {
            let back = {
                let clone = clone.clone();
                tokio::task::spawn_blocking(move || {
                    git::reset_branch(&clone, LOCAL_BRANCH, &before)
                })
                .await
                .map_err(|e| write_failed(e.to_string()))?
            };
            back.map_err(write_failed)?;
            let row = self.repo(repository.id).await?;
            let _ = self.fetch_and_ingest(&row).await;
            return Err(invalid(reason));
        }
        let found = sqlx::query(
            "SELECT id FROM parts WHERE agent_repository_id = ?1 AND kind = 'WorkspaceProfile' \
             AND identifier = ?2 AND version = ?3 AND \"commit\" = ?4",
        )
        .bind(repository.id.to_string())
        .bind(&identifier)
        .bind(&version)
        .bind(&committed)
        .fetch_optional(self.pool()?)
        .await?;
        let Some(found) = found else {
            return Err(invalid("the profile is not read from the commit"));
        };
        let id: String = found.try_get("id")?;
        let id = id
            .parse::<uuid::Uuid>()
            .map(PartId)
            .map_err(|_| CatalogueError::store("part id"))?;
        tracing::info!(
            component = "catalogue",
            repository_id = repository.id.to_string().as_str(),
            commit = committed.as_str(),
            "catalogue.local_agent_added"
        );
        Ok(id)
    }

    /// CAT-MY-5: when the last read of *My agents* withheld the WorkspaceProfile `profile`, the
    /// parts of the added folder the Checker withheld, each as "<name>: <reason>" (at most three,
    /// joined by "; "), else the profile's own reason.
    fn withheld_reason(
        &self,
        repository: AgentRepositoryId,
        profile: &str,
        in_folder: &[String],
    ) -> Option<String> {
        let withheld = self
            .inner
            .withheld
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&repository)
            .cloned()
            .unwrap_or_default();
        let root = withheld
            .iter()
            .find(|w| w.kind == PartKind::WorkspaceProfile && w.identifier == profile)?;
        let named = |name: &str, identifier: &str| {
            if name.trim().is_empty() {
                identifier.to_owned()
            } else {
                name.to_owned()
            }
        };
        let causes: Vec<String> = withheld
            .iter()
            .filter(|w| in_folder.contains(&w.identifier))
            .filter_map(|w| {
                w.detail
                    .as_ref()
                    .map(|d| format!("{}: {d}", named(&w.name, &w.identifier)))
            })
            .take(3)
            .collect();
        Some(if causes.is_empty() {
            format!(
                "{}: {}",
                named(&root.name, &root.identifier),
                root.detail.as_deref().unwrap_or(&root.reason)
            )
        } else {
            causes.join("; ")
        })
    }

    /// CAT-MY-3: the files hold exactly one WorkspaceProfile and no part the format refuses.
    /// Returns its identifier, version and name, and the identifier of every part read.
    fn one_profile(
        &self,
        files: &BTreeMap<String, Vec<u8>>,
    ) -> Result<(String, String, String, Vec<String>), CatalogueError> {
        let tree = SourceTree(files.clone());
        let plugin = self.inner.deps.formats.get(FormatId::Ordin);
        let request = |vocabulary| ReadRequest {
            publisher: LOCAL_REPOSITORY.to_owned(),
            vocabulary,
            source_label: LOCAL_NAME.to_owned(),
        };
        let first = plugin
            .read(&tree, &request(VocabularySet::default()))
            .map_err(|e| invalid(e.code()))?;
        let vocabulary_parts: Vec<_> = first
            .parts
            .iter()
            .filter(|p| p.kind == PartKind::Vocabulary)
            .collect();
        let vocabulary = VocabularySet::from_parts(&vocabulary_parts)
            .map_err(|_| invalid("a vocabulary does not read"))?;
        let outcome = plugin
            .read(&tree, &request(vocabulary))
            .map_err(|e| invalid(e.code()))?;
        if let Some(item) = outcome
            .mapping_report
            .items
            .iter()
            .find(|i| i.reason == UnmappedReason::Unreadable)
        {
            return Err(invalid(format!("{}: {}", item.source_path, item.construct)));
        }
        let profiles: Vec<_> = outcome
            .parts
            .iter()
            .filter(|p| p.kind == PartKind::WorkspaceProfile)
            .collect();
        let [profile] = profiles.as_slice() else {
            return Err(invalid(format!(
                "{} agents in the folder, not one",
                profiles.len()
            )));
        };
        let metadata = &profile.manifest.metadata;
        let name = if metadata.name.trim().is_empty() {
            metadata.id.clone()
        } else {
            metadata.name.clone()
        };
        let in_folder = outcome
            .parts
            .iter()
            .map(|p| p.manifest.metadata.id.clone())
            .collect();
        Ok((
            metadata.id.clone(),
            metadata.version.clone(),
            name,
            in_folder,
        ))
    }
}

/// True for the `Local` row (CAT-MY-1).
pub(crate) fn is_local(row: &RepoRow) -> bool {
    row.source == RepositorySource::Local
}

#[cfg(test)]
mod tests {
    use super::approved_copy;

    // spec: ordin-desktop/components/CatalogueService#CAT-MY-8
    #[test]
    fn only_the_manifest_status_is_approved() {
        let md = "---\nkind: rule\nmetadata:\n  id: x\n  audience:\n    status: draft\n  status: draft\n---\nstatus: draft\n";
        let out =
            String::from_utf8(approved_copy("a.md", md.as_bytes()).expect("changed")).unwrap();
        assert_eq!(
            out,
            "---\nkind: rule\nmetadata:\n  id: x\n  audience:\n    status: draft\n  status: approved\n---\nstatus: draft\n"
        );
        let yaml = "kind: tool\nmetadata:\n  status: \"draft\"\nspec:\n  status: draft\n";
        let out =
            String::from_utf8(approved_copy("t.yaml", yaml.as_bytes()).expect("changed")).unwrap();
        assert_eq!(
            out,
            "kind: tool\nmetadata:\n  status: approved\nspec:\n  status: draft\n"
        );
        assert!(approved_copy("t.yaml", b"metadata:\n  status: approved\n").is_none());
        assert!(approved_copy("x.txt", b"metadata:\n  status: draft\n").is_none());
    }
}
