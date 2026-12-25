//! A team folder's agents as an agent source (CatalogueService.md CAT-TA-1 to CAT-TA-7): adding
//! and removing a team source, and the files of an agent for a team folder.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use ordin_agent_model::PartFiles;
use ordin_types::domain::agents::{
    AgentFormat, AgentRepository, AgentRepositoryState, RepositorySource,
};
use ordin_types::{AgentRepositoryId, PartId};

use crate::db::{enum_text, now_text, part_by_id, read_repos, RepoRow};
use crate::error::CatalogueError;
use crate::git;
use crate::repos::{valid_host, valid_repository};
use crate::service::CatalogueService;
use crate::types::{AgentFiles, TeamAgentSource};

/// The most files `agent_files` returns (CAT-TA-4).
const MAX_AGENT_FILES: usize = 500;
/// The most bytes `agent_files` returns in all (CAT-TA-4): 20 MiB.
const MAX_AGENT_BYTES: u64 = 20 * 1024 * 1024;
/// The formats a team source reads, one row each, in this order (CAT-TA-6).
const TEAM_FORMATS: [AgentFormat; 2] = [AgentFormat::Ordin, AgentFormat::Apm];

/// A folder inside a repository: `''`, or `/`-separated names with no `.`, `..` or empty name.
fn valid_folder(folder: &str) -> bool {
    folder.is_empty()
        || (folder.len() <= 512
            && folder.split('/').all(|name| {
                !name.is_empty()
                    && name != "."
                    && name != ".."
                    && !name.contains('\\')
                    && !name.chars().any(char::is_control)
            }))
}

fn display_name_of(source: &TeamAgentSource) -> String {
    // A team server's address holds ids, which say nothing to a person.
    let name = if source.host.ends_with(".team-server") {
        "Team agents — team server".to_owned()
    } else if source.folder.is_empty() {
        format!("Team agents — {}", source.repository)
    } else {
        format!("Team agents — {} › {}", source.repository, source.folder)
    };
    name.chars().take(120).collect()
}

fn same_source(row: &RepoRow, source: &TeamAgentSource) -> bool {
    row.source == RepositorySource::Team
        && row.host.eq_ignore_ascii_case(&source.host)
        && row.repository.eq_ignore_ascii_case(&source.repository)
        && row.protected_branch == source.branch
        && row.team_folder.as_deref() == Some(source.folder.as_str())
}

impl CatalogueService {
    /// The read rows of one team source, the `ordin` row first (CAT-TA-6).
    pub(crate) async fn team_rows(
        &self,
        source: &TeamAgentSource,
    ) -> Result<Vec<RepoRow>, CatalogueError> {
        let mut rows: Vec<RepoRow> = read_repos(self.pool()?)
            .await?
            .into_iter()
            .filter(|r| same_source(r, source))
            .collect();
        rows.sort_by_key(|r| (r.format != AgentFormat::Ordin) as u8);
        Ok(rows)
    }

    /// The ids of the rows a lookup on `row` reads: the read rows of its team source, or `row`
    /// alone for any other row (CAT-TA-6: one source, one row per format).
    pub(crate) async fn source_rows(&self, row: &RepoRow) -> Result<Vec<RepoRow>, CatalogueError> {
        match row.team_source() {
            Some(source) => {
                let rows = self.team_rows(&source).await?;
                if rows.is_empty() {
                    Ok(vec![row.clone()])
                } else {
                    Ok(rows)
                }
            }
            None => Ok(vec![row.clone()]),
        }
    }

    /// CAT-TA-2: registers one folder's `agents/` of a team's repository as an agent source, one
    /// row per format folder (CAT-TA-6), fetched and read as any repository. Idempotent per
    /// (host, repository, branch, folder).
    // spec: ordin-desktop/components/CatalogueService#CAT-TA-2
    // spec: ordin-desktop/components/CatalogueService#CAT-TA-6
    pub async fn add_team_source(
        &self,
        source: TeamAgentSource,
    ) -> Result<AgentRepository, CatalogueError> {
        if !valid_host(&source.host) {
            return Err(CatalogueError::permanent(
                "AREPO_HOST_UNSUPPORTED",
                "the host is not a host name",
            ));
        }
        if !valid_repository(&source.repository) {
            return Err(CatalogueError::name_invalid("not owner/name"));
        }
        if !git::valid_branch(&source.branch) {
            return Err(CatalogueError::permanent(
                "AREPO_BRANCH_INVALID",
                "the branch name is not valid",
            ));
        }
        if !valid_folder(&source.folder) {
            return Err(CatalogueError::name_invalid(
                "the folder is not a folder path",
            ));
        }
        let clone = self.team_clone_path(&source);
        let clone_text = clone.to_string_lossy().into_owned();
        // One source at a time: the check for its rows and their insert do not interleave.
        let source_lock = self.clone_lock(&clone_text);
        let held = source_lock.lock().await;
        let existing = self.team_rows(&source).await?;
        let mut added: Vec<AgentRepositoryId> = Vec::new();
        for format in TEAM_FORMATS {
            if existing.iter().any(|r| r.format == format) {
                continue;
            }
            let id = AgentRepositoryId::new();
            sqlx::query(
                "INSERT INTO agent_repositories (id, display_name, host, repository, protected_branch, format, \
                 format_version, source, signed_merges_required, person_can_publish, person_can_curate, \
                 last_fetched_commit, profile_key, clone_path, state, added_at, team_folder) \
                 VALUES (?1,?2,?3,?4,?5,?6,'','team',NULL,0,0,NULL,NULL,?7,'named',?8,?9)",
            )
            .bind(id.to_string())
            .bind(display_name_of(&source))
            .bind(&source.host)
            .bind(&source.repository)
            .bind(&source.branch)
            .bind(enum_text(&format))
            .bind(&clone_text)
            .bind(now_text())
            .bind(&source.folder)
            .execute(self.pool()?)
            .await?;
            added.push(id);
        }
        drop(held);
        if !added.is_empty() {
            tracing::info!(
                component = "catalogue",
                rows = added.len() as u64,
                source = "team",
                "catalogue.repository_added"
            );
            for row in self.team_rows(&source).await? {
                if !added.contains(&row.id) {
                    continue;
                }
                let lock = self.lock_for(row.id);
                let _held = lock.lock().await;
                let row = self.repo(row.id).await?;
                let run = self.fetch_and_ingest(&row).await;
                if let Some(code) = run.code {
                    tracing::warn!(
                        component = "catalogue",
                        repository_id = row.id.to_string().as_str(),
                        code,
                        "catalogue.add_ingest_incomplete"
                    );
                }
            }
        }
        let rows = self.team_rows(&source).await?;
        rows.into_iter()
            .next()
            .map(|r| r.public())
            .ok_or_else(CatalogueError::repository_unknown)
    }

    /// CAT-TA-3: the source's rows go to `removed` and its clone is deleted; agents added from it
    /// keep running from their installed copy. A source with no read row is already removed.
    // spec: ordin-desktop/components/CatalogueService#CAT-TA-3
    pub async fn remove_team_source(&self, source: TeamAgentSource) -> Result<(), CatalogueError> {
        for row in self.team_rows(&source).await? {
            let lock = self.lock_for(row.id);
            let _held = lock.lock().await;
            let Some(row) = crate::db::repo_by_id(self.pool()?, row.id).await? else {
                continue;
            };
            if !row.is_read() {
                continue;
            }
            self.drop_repository(&row, AgentRepositoryState::Removed)
                .await?;
            tracing::info!(
                component = "catalogue",
                repository_id = row.id.to_string().as_str(),
                source = "team",
                "catalogue.repository_removed"
            );
        }
        Ok(())
    }

    /// CAT-TA-4: the files of an agent part and of every part it uses, transitively, each once,
    /// read from each part's repository clone at the part's commit. Paths are relative to the
    /// repository's format root.
    // spec: ordin-desktop/components/CatalogueService#CAT-TA-4
    pub async fn agent_files(&self, agent: PartId) -> Result<AgentFiles, CatalogueError> {
        let pool = self.pool()?.clone();
        let first = part_by_id(&pool, agent)
            .await?
            .ok_or_else(CatalogueError::part_unknown)?;
        let format = self.repo(first.part.agent_repository_id).await?.format;
        let mut seen: BTreeSet<PartId> = BTreeSet::new();
        let mut queue: VecDeque<PartId> = VecDeque::from([agent]);
        let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        let mut total: u64 = 0;
        while let Some(id) = queue.pop_front() {
            if !seen.insert(id) {
                continue;
            }
            let record = part_by_id(&pool, id)
                .await?
                .ok_or_else(|| unreadable("a used part is not indexed"))?;
            let row = self.repo(record.part.agent_repository_id).await?;
            if !row.is_bundled() && row.state != AgentRepositoryState::Cloned {
                return Err(unreadable("the part's repository is not cloned"));
            }
            for path in &record.files {
                if files.contains_key(path) {
                    continue;
                }
                let bytes = self
                    .read_file(&row, &record.part.commit, path)
                    .await
                    .map_err(unreadable)?
                    .ok_or_else(|| unreadable("a part's file is missing at its commit"))?;
                total += bytes.len() as u64;
                files.insert(path.clone(), bytes);
                if files.len() > MAX_AGENT_FILES || total > MAX_AGENT_BYTES {
                    return Err(CatalogueError::permanent(
                        "CAT_AGENT_TOO_LARGE",
                        "the agent's files exceed 500 files or 20 MiB",
                    ));
                }
            }
            for used in &record.part.uses {
                if !seen.contains(used) {
                    queue.push_back(*used);
                }
            }
        }
        Ok(AgentFiles {
            format,
            files: PartFiles(files),
        })
    }
}

fn unreadable(detail: impl Into<String>) -> CatalogueError {
    CatalogueError::permanent("CAT_PART_UNREADABLE", detail)
}
