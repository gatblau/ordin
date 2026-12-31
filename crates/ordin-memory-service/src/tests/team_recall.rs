//! The scenarios of MS-TS-1 (recall with a team server), each a test of the same name.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ordin_types::time::Timestamp;
use ordin_types::{MemoryFactId, WorkspaceId};
use serde_json::json;

use super::support::*;
use crate::model::*;

/// A team server that answers one thing, and records what it was asked.
struct FakeTeam {
    answer: TeamSearch,
    slow: Duration,
    asked: Mutex<Vec<(WorkspaceId, String, u32)>>,
}

#[async_trait::async_trait]
impl TeamMemory for FakeTeam {
    async fn search(&self, workspace_id: WorkspaceId, query: &str, limit: u32) -> TeamSearch {
        self.asked
            .lock()
            .unwrap()
            .push((workspace_id, query.to_owned(), limit));
        tokio::time::sleep(self.slow).await;
        self.answer.clone()
    }
}

fn install(rig: &Rig, answer: TeamSearch, slow: Duration) -> Arc<FakeTeam> {
    let team = Arc::new(FakeTeam {
        answer,
        slow,
        asked: Mutex::default(),
    });
    rig.svc.set_team_memory(team.clone());
    team
}

fn shared(id: MemoryFactId, statement: &str) -> TeamFact {
    let at = Timestamp::now();
    serde_json::from_value(json!({
        "format": 1,
        "id": id,
        "memory_fact_id": format!("fact:{}", uuid::Uuid::new_v4()),
        "statement": statement,
        "memory_class": "semantic",
        "origin_kind": "person",
        "entities": [format!("entity:{}", uuid::Uuid::new_v4())],
        "valid_from": at,
        "confidence_permille": 900,
        "written_at": at,
        "shared_by": "Priya",
        "shared_at": at,
    }))
    .expect("a team fact")
}

#[tokio::test]
async fn happy_path_local_and_team_facts_ranked_together() {
    let rig = Rig::desktop().await;
    let here = rig.fact(rig.w1, "The release window is on Tuesday.").await;
    let theirs = MemoryFactId::new();
    let team = install(
        &rig,
        TeamSearch::Found(vec![shared(theirs, "The release window closes at noon.")]),
        Duration::ZERO,
    );
    let result = rig.recall_text(rig.w1, "release window").await;
    let ids: Vec<_> = result.facts.iter().map(|f| f.id).collect();
    assert!(ids.contains(&here) && ids.contains(&theirs), "{ids:?}");
    assert_eq!(ids[0], here, "the local fact comes first at equal rank");
    let fact = result.facts.iter().find(|f| f.id == theirs).unwrap();
    assert_eq!(fact.shared_by.as_deref(), Some("Priya"));
    assert!(fact.shared_at.is_some());
    assert!(matches!(fact.came_from, FactOrigin::Team));
    assert!(!result.team_unavailable && !result.abstained);
    assert_eq!(
        *team.asked.lock().unwrap(),
        [(rig.w1, "release window".to_owned(), 20)]
    );
    // The recall's log names this computer's facts only.
    assert!(rig.row(here).await.memory_fact_id.starts_with("fact:"));
}

#[tokio::test]
async fn edge_case_the_same_fact_held_locally() {
    let rig = Rig::desktop().await;
    let here = rig.fact(rig.w1, "The release window is on Tuesday.").await;
    install(
        &rig,
        TeamSearch::Found(vec![shared(here, "The release window is on Tuesday.")]),
        Duration::ZERO,
    );
    let result = rig.recall_text(rig.w1, "release window").await;
    assert_eq!(result.facts.iter().filter(|f| f.id == here).count(), 1);
    // A fact forgotten here does not come back from the team.
    rig.svc.forget_fact(here).await.expect("forget");
    let result = rig.recall_text(rig.w1, "release window").await;
    assert!(result.facts.iter().all(|f| f.id != here));
}

#[tokio::test]
async fn error_path_the_team_server_is_unreachable() {
    let rig = Rig::desktop().await;
    let here = rig.fact(rig.w1, "The release window is on Tuesday.").await;
    install(&rig, TeamSearch::Unavailable, Duration::ZERO);
    let result = rig.recall_text(rig.w1, "release window").await;
    assert!(result.team_unavailable);
    assert!(result.facts.iter().any(|f| f.id == here));
    let wire = serde_json::to_value(&result).unwrap();
    assert_eq!(wire["team_unavailable"], json!(true));

    // A late answer counts as none: recall waits two seconds at most.
    let late = shared(MemoryFactId::new(), "The release window closes at noon.");
    install(&rig, TeamSearch::Found(vec![late]), Duration::from_secs(30));
    let asked = Instant::now();
    let result = rig.recall_text(rig.w1, "release window").await;
    assert!(
        asked.elapsed() < Duration::from_secs(6),
        "{:?}",
        asked.elapsed()
    );
    assert!(result.team_unavailable && result.facts.iter().any(|f| f.id == here));
}

#[tokio::test]
async fn a_workspace_no_team_server_carries_is_as_before() {
    let rig = Rig::desktop().await;
    rig.fact(rig.w1, "The release window is on Tuesday.").await;
    install(&rig, TeamSearch::NotCarried, Duration::ZERO);
    let result = rig.recall_text(rig.w1, "release window").await;
    assert!(!result.team_unavailable && !result.facts.is_empty());
    let wire = serde_json::to_value(&result).unwrap();
    assert!(wire.get("team_unavailable").is_none());
}
