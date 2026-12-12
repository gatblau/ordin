//! TW-SY-15 (plan 42 Phase 9): agent definitions travel in the team folder's `agents/`. Its
//! Gherkin scenarios and Error Table row `TEAM_WS_AGENT_NOT_SHARED`; the rig's `TeamAgents` stands
//! in for the Catalogue Service's team source (CatalogueService.md CAT-TA-2 to CAT-TA-4).

use ordin_types::WorkspaceId;

use super::support::*;
use super::team::shared;
use crate::files::{self, PathKind};
use crate::{TeamAgentFiles, TeamAgentFound};

const ANALYST: &str = "urn:ordin:acme:workspaces:supplier-analyst";
const ANALYST_FILE: &str =
    "agents/ordin/models/@acme/workspaces/urn:ordin:acme:workspaces:supplier-analyst/workspace-profile.yaml";

fn agent_files(rig: &Rig) -> Vec<String> {
    rig.host
        .files()
        .keys()
        .filter(|k| k.starts_with("agents/"))
        .cloned()
        .collect()
}

async fn problems(rig: &Rig, ws: WorkspaceId, code: &str) -> Vec<String> {
    let pool = rig.service.pool().unwrap().clone();
    sqlx::query_scalar::<_, String>(
        "SELECT path FROM team_knowledge_problems WHERE workspace_id = ?1 AND code = ?2",
    )
    .bind(ws.to_string())
    .bind(code)
    .fetch_all(&pool)
    .await
    .unwrap()
}

async fn share(rig: &Rig, ws: WorkspaceId) {
    {
        let guard = rig.service.workspace_lock(ws);
        let _held = guard.lock().await;
        rig.service.sync_share(ws).await.unwrap();
    }
    rig.approve(&rig.push.last()).await;
}

async fn get(rig: &Rig, ws: WorkspaceId) {
    let guard = rig.service.workspace_lock(ws);
    let _held = guard.lock().await;
    rig.service.sync_get(ws, false).await.unwrap();
}

fn described_agents(rig: &Rig) -> Vec<String> {
    let bytes = rig
        .host
        .file(files::DESCRIPTION_FILE)
        .expect("the description");
    files::parse_description(&bytes)
        .expect("readable")
        .agents
        .into_iter()
        .map(|a| a.id)
        .collect()
}

// spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-15
// Scenario: Happy path — an agent not in a colleague's repositories comes from the team folder
// Plan 42 Phase 9 behavioural check: B, without the agent's repository, finds A's agent in the team
// source, and it is added only when B presses Open.
#[tokio::test]
async fn happy_path_an_agent_not_in_a_colleagues_repositories_comes_from_the_team_folder() {
    let (asha, _, _) = shared().await;
    // Step 1: the folder's agents/ became an agent source when W became a team workspace.
    assert_eq!(asha.agents.sources.lock().unwrap().len(), 1);
    // Step 2: the next share writes the agent's files below agents/ordin/.
    share(&asha, asha.ws).await;
    assert_eq!(agent_files(&asha), vec![ANALYST_FILE.to_owned()]);
    assert!(described_agents(&asha).contains(&ANALYST.to_owned()));

    // Priya does not have the agent's repository; her catalogue reads it from the team source.
    let priya = asha.colleague("priya-shah", "Priya Shah").await;
    priya
        .agents
        .team_library
        .lock()
        .unwrap()
        .insert(ANALYST.into());
    let preview = priya
        .service
        .workspace_open_preview(asha.host.url(), "main".into(), FOLDER.into())
        .await
        .expect("the preview");
    let line = preview
        .agents
        .iter()
        .find(|a| a.name == "Supplier analyst")
        .expect("the agent's line");
    assert_eq!(line.found, Some(TeamAgentFound::InYourLibrary));
    // Nothing is added by the preview, and its source is not kept.
    assert!(priya.agents.added_from_team.lock().unwrap().is_empty());
    assert!(priya.agents.sources.lock().unwrap().is_empty());
    assert_eq!(priya.agents.sources_removed.lock().unwrap().len(), 1);

    let opened = priya
        .service
        .open_workspace(
            asha.host.url(),
            "main".into(),
            FOLDER.into(),
            "Supplier review".into(),
        )
        .await
        .expect("open");
    let pws = opened.workspace_id;
    for _ in 0..400 {
        if priya.service.busy(pws).is_none() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    assert_eq!(priya.agents.sources.lock().unwrap().len(), 1);
    assert_eq!(
        *priya.agents.added_from_team.lock().unwrap(),
        vec![ANALYST.to_owned()]
    );
    assert!(priya.agents.in_workspace(pws, ANALYST).is_some());
}

// spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-15
// Scenario: Error — an agent too large to share; Error Table row TEAM_WS_AGENT_NOT_SHARED.
#[tokio::test]
async fn error_an_agent_too_large_to_share() {
    let (asha, _, _) = shared().await;
    asha.agents
        .files
        .lock()
        .unwrap()
        .insert(ANALYST.into(), Err("CAT_AGENT_TOO_LARGE"));
    share(&asha, asha.ws).await;
    assert!(agent_files(&asha).is_empty());
    let found = problems(&asha, asha.ws, "TEAM_WS_AGENT_NOT_SHARED").await;
    assert_eq!(found.len(), 1);
    assert!(found[0].starts_with("agents/"));
    // The agent still travels by reference in the description.
    assert!(described_agents(&asha).contains(&ANALYST.to_owned()));
}

// spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-15
// Error Table row TEAM_WS_AGENT_NOT_SHARED: a path written by another agent with other bytes.
#[tokio::test]
async fn error_a_path_written_by_another_agent_with_other_bytes() {
    let (asha, _, _) = shared().await;
    let other = "urn:ordin:acme:workspaces:rate-checker";
    asha.agents.put(asha.ws, "Rate checker", other);
    let clash = "models/@acme/system-roles/reviewer.md".to_owned();
    for (id, text) in [(ANALYST, "one"), (other, "two")] {
        asha.agents.files.lock().unwrap().insert(
            id.into(),
            Ok(TeamAgentFiles {
                format: "ordin".into(),
                files: vec![
                    (clash.clone(), text.as_bytes().to_vec()),
                    (format!("models/{id}.yaml"), b"agent".to_vec()),
                ],
            }),
        );
    }
    share(&asha, asha.ws).await;
    let written = agent_files(&asha);
    // One of the two is written whole; the other is left out with the problem at the clashing path.
    assert!(written.contains(&format!("agents/ordin/{clash}")));
    assert_eq!(written.len(), 2);
    assert_eq!(
        problems(&asha, asha.ws, "TEAM_WS_AGENT_NOT_SHARED").await,
        vec![format!("agents/ordin/{clash}")]
    );
}

// spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-15
// Step 2: files of an agent removed from the workspace are deleted when no remaining agent writes them.
#[tokio::test]
async fn a_removed_agents_files_are_deleted_at_the_next_share() {
    let (asha, analyst, _) = shared().await;
    share(&asha, asha.ws).await;
    assert_eq!(agent_files(&asha).len(), 1);
    asha.agents
        .here
        .lock()
        .unwrap()
        .get_mut(&asha.ws)
        .unwrap()
        .retain(|a| a.agent_instance_id != analyst);
    asha.service.mark_change(asha.ws).await;
    share(&asha, asha.ws).await;
    assert!(agent_files(&asha).is_empty());
}

// spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-15
// Step 3: a get fetches the source again; a get never deletes agent files.
#[tokio::test]
async fn a_get_refreshes_the_source_and_keeps_agent_files() {
    let (asha, _, _) = shared().await;
    share(&asha, asha.ws).await;
    let before = *asha.agents.refreshed.lock().unwrap();
    get(&asha, asha.ws).await;
    assert!(*asha.agents.refreshed.lock().unwrap() > before);
    assert_eq!(agent_files(&asha).len(), 1);
}

// spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-15
// Step 1: leaving (TW-H) removes the folder's agent source.
#[tokio::test]
async fn leaving_removes_the_agent_source() {
    let (asha, _, _) = shared().await;
    asha.service.leave_workspace(asha.ws).await.expect("left");
    assert!(asha.agents.sources.lock().unwrap().is_empty());
    assert_eq!(asha.agents.sources_removed.lock().unwrap().len(), 1);
}

#[test]
fn agent_paths_are_classified() {
    assert!(matches!(
        files::classify("agents/ordin/models/a.yaml"),
        Some(PathKind::Agent { format, path }) if format == "ordin" && path == "models/a.yaml"
    ));
    assert!(matches!(
        files::classify("agents/apm/a.md"),
        Some(PathKind::Agent { .. })
    ));
    assert!(files::classify("agents/other/a.md").is_none());
    assert!(files::classify("agents/ordin/").is_none());
}
