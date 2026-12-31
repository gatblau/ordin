//! The team's shared facts for recall (MemoryService.md MS-TS-1): this service knows which team server
//! carries a workspace, and reads its answers back into facts.

use std::sync::{Arc, Weak};

use ordin_memory_service::{TeamFact, TeamMemory, TeamSearch};
use ordin_types::domain::register::TeamFunction;
use ordin_types::WorkspaceId;

use crate::files::{self, ItemKind, PathKind};
use crate::service::TeamKnowledgeService;
use crate::store;

/// A shared memory item as this service sends it (`server_items::encode`); an item that is not a fact, or
/// does not check, is `None`.
fn fact_of(content: &serde_json::Value) -> Option<TeamFact> {
    let path = content.get("path")?.as_str()?;
    let Some(PathKind::Item {
        kind: ItemKind::Fact,
        stem,
    }) = files::classify(path)
    else {
        return None;
    };
    let raw = serde_json::to_vec(content.get("item")?).ok()?;
    files::parse_fact(&raw, &stem).ok()
}

impl TeamKnowledgeService {
    /// `team_memory.search` for a workspace a team server that shares memory carries.
    // spec: ordin-desktop/components/MemoryService#MS-TS-1
    pub async fn search_team_memory(&self, ws: WorkspaceId, query: &str, limit: u32) -> TeamSearch {
        let Ok(servers) = self.servers() else {
            return TeamSearch::NotCarried;
        };
        let Ok(pool) = self.pool() else {
            return TeamSearch::NotCarried;
        };
        let Some(a) = store::binding(pool, ws)
            .await
            .ok()
            .flatten()
            .and_then(|b| b.server())
        else {
            return TeamSearch::NotCarried;
        };
        let Ok(here) = self.server_here(&a).await else {
            return TeamSearch::Unavailable;
        };
        if !here.functions.contains(&TeamFunction::Memory) {
            return TeamSearch::NotCarried;
        }
        match servers
            .search_memory(a.backend, a.team, a.key, query, limit)
            .await
        {
            Ok(found) => TeamSearch::Found(found.iter().filter_map(fact_of).collect()),
            // The team turned the function off since the greeting.
            Err(e) if e.code == "TSRV_FUNCTION_OFF" => TeamSearch::NotCarried,
            Err(e) => {
                tracing::debug!(target: "ordin::team_knowledge", code = e.code.as_str(), "team_memory.search_failed");
                TeamSearch::Unavailable
            }
        }
    }
}

/// The Memory Service's way to the team's facts; the Team Knowledge Service itself holds the Memory
/// Service, so this holds it weakly.
pub struct SharedTeamMemory(Weak<TeamKnowledgeService>);

impl SharedTeamMemory {
    pub fn new(service: &Arc<TeamKnowledgeService>) -> SharedTeamMemory {
        SharedTeamMemory(Arc::downgrade(service))
    }
}

#[async_trait::async_trait]
impl TeamMemory for SharedTeamMemory {
    async fn search(&self, workspace_id: WorkspaceId, query: &str, limit: u32) -> TeamSearch {
        match self.0.upgrade() {
            Some(service) => service.search_team_memory(workspace_id, query, limit).await,
            None => TeamSearch::NotCarried,
        }
    }
}
