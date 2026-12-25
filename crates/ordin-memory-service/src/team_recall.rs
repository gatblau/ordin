//! Recall with a team server (MemoryService.md MS-TS-1): the team's shared facts, searched while the
//! local memory answers, with those this computer holds dropped and the rest merged by rank.

use std::collections::HashSet;
use std::time::Duration;

use ordin_types::MemoryFactId;

use crate::error::MemoryError;
use crate::model::{
    FactOrigin, FactView, MemoryCaller, MemoryKind, RecallInput, TeamFact, TeamSearch,
};
use crate::service::Inner;
use crate::store;
use crate::wider::WIDER_FUSION_K;

/// The team server's part of a recall, in time or not at all.
const TEAM_BUDGET: Duration = Duration::from_secs(2);
const TEAM_LIMIT: u32 = 20;
/// The longest `query` of `team_memory.search`.
const QUERY_MAX_CHARS: usize = 200;

/// What the team server added to a recall.
#[derive(Default)]
pub(crate) struct TeamStep {
    /// The team facts in the result; none is a fact of this computer.
    pub(crate) ids: HashSet<MemoryFactId>,
    pub(crate) unavailable: bool,
}

fn kind_of(memory_class: &str) -> MemoryKind {
    match memory_class {
        "episodic" => MemoryKind::Happened,
        "consolidated" => MemoryKind::Summary,
        _ => MemoryKind::Known,
    }
}

fn view_of(fact: TeamFact) -> FactView {
    FactView {
        id: fact.id,
        statement: fact.statement,
        about: fact.about,
        workspace_id: None,
        came_from: FactOrigin::Team,
        written_at: fact.written_at,
        may_be_out_of_date: false,
        page_id: None,
        page_section: None,
        relevance_permille: None,
        shared_by: (!fact.shared_by.is_empty()).then_some(fact.shared_by),
        shared_at: Some(fact.shared_at),
        needs_check: false,
        folder: None,
        folder_description: None,
        set_by_company: false,
        adopted_from: None,
        adoption_mark: None,
        kind: kind_of(&fact.memory_class),
        true_from: fact.valid_from,
        true_until: fact.valid_to,
        replaces: None,
        fading: false,
        not_used_since: None,
        // The things, the triple and the origins are ids of the sharer's computer.
        things: Vec::new(),
        made_from_count: None,
        page_tier: None,
        page_status: None,
        derived_from: Vec::new(),
        derived_origins: Vec::new(),
        triple: None,
        older_note: false,
        passage: false,
        conflicts_with: Vec::new(),
    }
}

// `team_memory.search` answers facts in order with no score, so the rule recall has for lists scored by
// different programs is used: rank fusion, the local fact first at equal rank.
// spec: ordin-desktop/components/MemoryService#MS-TS-2
fn merge(local: Vec<FactView>, team: Vec<FactView>, cap: usize) -> Vec<FactView> {
    let fused = |rank: usize| 1.0 / (WIDER_FUSION_K + rank as f64 + 1.0);
    let mut all: Vec<(f64, bool, FactView)> = Vec::with_capacity(local.len() + team.len());
    all.extend(
        local
            .into_iter()
            .enumerate()
            .map(|(i, f)| (fused(i), false, f)),
    );
    all.extend(
        team.into_iter()
            .enumerate()
            .map(|(i, f)| (fused(i), true, f)),
    );
    all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    all.truncate(cap);
    all.into_iter().map(|(_, _, f)| f).collect()
}

impl Inner {
    /// Asks the team server for a recall in a workspace. A recall restricted to named folders asks only
    /// when the workspace's own is one of them.
    // spec: ordin-desktop/components/MemoryService#MS-TS-1
    pub(crate) async fn team_search(&self, who: &MemoryCaller, input: &RecallInput) -> TeamSearch {
        let workspace_id = match who {
            MemoryCaller::Ordin { workspace_id, .. }
            | MemoryCaller::CrewMember { workspace_id, .. }
            | MemoryCaller::Agent { workspace_id, .. }
            | MemoryCaller::Person { workspace_id } => *workspace_id,
            _ => return TeamSearch::NotCarried,
        };
        let own = input
            .folders
            .as_ref()
            .is_none_or(|names| names.iter().any(|n| n == "own"));
        let (Some(team), true) = (self.team_memory(), own) else {
            return TeamSearch::NotCarried;
        };
        let asked = input
            .query
            .as_deref()
            .or_else(|| input.searches.as_ref()?.first().map(|s| s.query.as_str()))
            .unwrap_or_default();
        let query: String = asked.trim().chars().take(QUERY_MAX_CHARS).collect();
        if query.is_empty() {
            return TeamSearch::NotCarried;
        }
        tokio::time::timeout(TEAM_BUDGET, team.search(workspace_id, &query, TEAM_LIMIT))
            .await
            .unwrap_or(TeamSearch::Unavailable)
    }

    /// Drops the team facts held here (a fact forgotten or replaced here stays so) and merges the rest.
    pub(crate) async fn team_step(
        &self,
        answer: TeamSearch,
        facts: &mut Vec<FactView>,
        cap: usize,
    ) -> Result<TeamStep, MemoryError> {
        let found = match answer {
            TeamSearch::NotCarried => return Ok(TeamStep::default()),
            TeamSearch::Unavailable => {
                return Ok(TeamStep {
                    unavailable: true,
                    ..TeamStep::default()
                })
            }
            TeamSearch::Found(found) => found,
        };
        let ids: Vec<MemoryFactId> = found.iter().map(|f| f.id).collect();
        let mut seen: HashSet<MemoryFactId> = store::refs_by_ids(&self.db, &ids)
            .await?
            .into_iter()
            .map(|row| row.id)
            .collect();
        let team: Vec<FactView> = found
            .into_iter()
            .filter(|f| f.superseded_by.is_none() && seen.insert(f.id))
            .map(view_of)
            .collect();
        let theirs: HashSet<MemoryFactId> = team.iter().map(|f| f.id).collect();
        *facts = merge(std::mem::take(facts), team, cap);
        Ok(TeamStep {
            ids: facts
                .iter()
                .map(|f| f.id)
                .filter(|id| theirs.contains(id))
                .collect(),
            unavailable: false,
        })
    }
}
