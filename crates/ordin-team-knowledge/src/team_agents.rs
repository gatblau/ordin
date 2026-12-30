//! Agent definitions travel in the team folder's `agents/` (TeamKnowledgeService.md TW-SY-15,
//! SA-TEAM-SY-08): the folder's `agents/` is an agent source of the Catalogue Service on every
//! computer of the team; at share each agent's files are written below `agents/<format>/`.

use std::collections::{BTreeMap, HashMap, HashSet};

use ordin_types::wire::workflow_file::AgentRepositoryRef;
use ordin_types::WorkspaceId;

use crate::error::TeamError;
use crate::files::{self, PathKind};
use crate::ports::{TeamAgentError, TeamAgentFind, TeamAgentFolder};
use crate::service::{TeamKnowledgeService, Tip};
use crate::store::{self, Binding};
use crate::sync::Plan;

/// The problem code of TW-SY-15 step 2.
const NOT_SHARED: &str = "TEAM_WS_AGENT_NOT_SHARED";

/// The binding's own folder, as the Catalogue Service's team source names it.
pub(crate) fn agent_folder(b: &Binding) -> TeamAgentFolder {
    TeamAgentFolder {
        host: b.host.clone(),
        repository: b.repository.clone(),
        branch: b.branch.clone(),
        folder: b.folder.clone(),
    }
}

/// The address the Catalogue Service gives a team source (CatalogueService.md CAT-TA-2):
/// `https://<host>/<repository>/tree/<branch>/<folder>/agents`, `<folder>/` left out when empty.
// spec: ordin-desktop/components/CatalogueService#CAT-TA-2
pub(crate) fn team_source_ref(f: &TeamAgentFolder) -> AgentRepositoryRef {
    let address = if f.folder.is_empty() {
        format!(
            "https://{}/{}/tree/{}/agents",
            f.host, f.repository, f.branch
        )
    } else {
        format!(
            "https://{}/{}/tree/{}/{}/agents",
            f.host, f.repository, f.branch, f.folder
        )
    };
    AgentRepositoryRef::Address(address)
}

/// The repository a team names an agent by: an agent of the person's own *My agents* is named by
/// the team folder's `agents/`, where its files travel.
// spec: ordin-desktop/components/TeamKnowledgeService#TW-LA-1
// spec: ordin-desktop/components/TeamKnowledgeService#TW-LA-2
pub(crate) fn team_repository(
    repository: &AgentRepositoryRef,
    folder: &TeamAgentFolder,
) -> AgentRepositoryRef {
    match repository {
        AgentRepositoryRef::Address(a) if a == files::MY_AGENTS_ADDRESS => team_source_ref(folder),
        other => other.clone(),
    }
}

impl TeamKnowledgeService {
    /// TW-SY-15 step 1: the binding's folder's `agents/` registered with the Catalogue Service.
    /// A failure is logged; the next get registers it again (step 3).
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-15
    pub(crate) async fn add_agent_source(&self, ws: WorkspaceId) {
        let Ok(b) = self.bound(ws).await else {
            return;
        };
        if let Err(e) = self.deps.agents.add_team_source(&agent_folder(&b)).await {
            tracing::warn!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = e.code, "team.agent_source_failed");
        }
    }

    /// TW-SY-15 step 1: leaving (TW-H) and `workspaces.deleted()` remove the source.
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-15
    pub(crate) async fn remove_agent_source(&self, b: &Binding) {
        if let Err(e) = self.deps.agents.remove_team_source(&agent_folder(b)).await {
            tracing::warn!(target: "ordin::team_knowledge", workspace_id = b.workspace_id.to_string().as_str(), code = e.code, "team.agent_source_failed");
        }
    }

    /// TW-SY-15 step 3: at get, after the fetch and before TW-D applies the description, the
    /// source is fetched again (and registered when it is not yet).
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-15
    pub(crate) async fn refresh_agent_source(&self, b: &Binding) {
        let folder = agent_folder(b);
        let refreshed = match self.deps.agents.refresh_team_source(&folder).await {
            Err(e) if e.code == "CAT_REPOSITORY_UNKNOWN" => {
                self.deps.agents.add_team_source(&folder).await
            }
            other => other,
        };
        if let Err(e) = refreshed {
            tracing::warn!(target: "ordin::team_knowledge", workspace_id = b.workspace_id.to_string().as_str(), code = e.code, "team.agent_source_failed");
        }
    }

    /// TW-SY-15 step 4: `find_agent`, and when the agent's own repository answers
    /// `NotInYourRepositories`, the team source. Returns the answer and the repository to add
    /// the agent from.
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-15
    pub(crate) async fn find_agent_or_team(
        &self,
        ws: WorkspaceId,
        folder: Option<&TeamAgentFolder>,
        repository: &AgentRepositoryRef,
        id: &str,
        version: &str,
    ) -> Result<(TeamAgentFind, AgentRepositoryRef), TeamAgentError> {
        let named = folder.map(|f| team_repository(repository, f));
        let repository = named.as_ref().unwrap_or(repository);
        let found = self
            .deps
            .agents
            .find_agent(ws, repository, id, version)
            .await?;
        let Some(folder) = folder.filter(|_| found == TeamAgentFind::NotInYourRepositories) else {
            return Ok((found, repository.clone()));
        };
        match self
            .deps
            .agents
            .find_in_team_source(folder, id, version)
            .await
        {
            Ok(TeamAgentFind::Available) => Ok((TeamAgentFind::Available, team_source_ref(folder))),
            Ok(_) | Err(_) => Ok((found, repository.clone())),
        }
    }

    /// TW-SY-15 step 2 (TW-SY-1, step 4 of its list): each agent's files below
    /// `agents/<format>/`, compared through its `team_sync_files` record (kind `agent`).
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-15
    pub(crate) async fn plan_agents(
        &self,
        ws: WorkspaceId,
        tip: &Tip,
        records: &HashMap<String, crate::team_sync::SyncRecord>,
        plan: &mut Plan,
    ) -> Result<(), TeamError> {
        let pool = self.pool()?.clone();
        let agents = match self.deps.agents.agents_in_workspace(ws).await {
            Ok(agents) => agents,
            Err(e) => {
                // Unread agents leave their files as they are: nothing is written or deleted.
                tracing::warn!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = e.code, "team.agents_unread");
                return Ok(());
            }
        };
        // This computer's earlier problems are recorded again below.
        sqlx::query("DELETE FROM team_knowledge_problems WHERE workspace_id = ?1 AND code = ?2 AND blob = ''")
            .bind(ws.to_string())
            .bind(NOT_SHARED)
            .execute(&pool)
            .await?;
        // Key order: the agent's key of the description, else its instance id.
        let keys: HashMap<String, String> = sqlx::query_as::<_, (String, Option<String>)>(
            "SELECT key, agent_instance_id FROM team_workspace_agents WHERE workspace_id = ?1",
        )
        .bind(ws.to_string())
        .fetch_all(&pool)
        .await?
        .into_iter()
        .filter_map(|(key, agent)| agent.map(|a| (a, key)))
        .collect();
        let mut ordered: Vec<(String, _)> = agents
            .into_iter()
            .filter(|a| a.identity.is_some())
            .map(|a| {
                let id = a.agent_instance_id.to_string();
                (keys.get(&id).cloned().unwrap_or(id), a)
            })
            .collect();
        ordered.sort_by(|a, b| a.0.cmp(&b.0));
        let mut written: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        for (key, agent) in &ordered {
            let problem_path = format!("agents/{key}");
            let files = match self
                .deps
                .agents
                .agent_files(ws, agent.agent_instance_id)
                .await
            {
                Ok(files) if matches!(files.format.as_str(), "ordin" | "apm") => files,
                Ok(_) | Err(_) => {
                    store::put_problem(&pool, ws, &problem_path, NOT_SHARED, "").await?;
                    continue;
                }
            };
            let paths: Vec<(String, &Vec<u8>)> = files
                .files
                .iter()
                .map(|(p, b)| (format!("agents/{}/{p}", files.format), b))
                .collect();
            // A path written by an earlier agent with other bytes leaves this agent out.
            if let Some((clash, _)) = paths
                .iter()
                .find(|(p, b)| written.get(p).is_some_and(|w| w != *b))
            {
                store::put_problem(&pool, ws, clash, NOT_SHARED, "").await?;
                continue;
            }
            for (p, b) in paths {
                written.entry(p).or_insert_with(|| b.clone());
            }
        }
        for (path, bytes) in &written {
            if crate::team_sync::should_write(path, bytes, tip, records) {
                plan.changes.insert(path.clone(), Some(bytes.clone()));
                plan.agents += 1;
            }
        }
        // Files no remaining agent writes are deleted, when the team folder still holds what this
        // computer wrote there.
        let kept: HashSet<&String> = written.keys().collect();
        for (path, record) in records {
            if record.kind != "agent" || kept.contains(path) {
                continue;
            }
            if !matches!(files::classify(path), Some(PathKind::Agent { .. })) {
                continue;
            }
            let ours =
                tip.files.get(path).map(|o| o.to_string()).as_deref() == Some(record.blob.as_str());
            if ours {
                plan.changes.insert(path.clone(), None);
                plan.agents += 1;
            }
        }
        Ok(())
    }
}
