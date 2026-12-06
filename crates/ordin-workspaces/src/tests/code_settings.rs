//! The amendment "Workflows may commit to their own branch" of WorkspaceService.md (WS-CC-1 to
//! WS-CC-6): one test per Gherkin scenario and Error Table row, and the round trip of 2C W-CG-6.

use ordin_types::{PlaceId, WorkspaceId};
use ordin_workspaces::{LinkLocation, RepositoryCodeSetting};

use super::support::*;
use crate::WorkspaceError;

fn code<T: std::fmt::Debug>(result: Result<T, WorkspaceError>) -> &'static str {
    result.expect_err("an error").code()
}

/// A workspace linking one git repository folder: its id, the link and the repository's place.
async fn with_repository(env: &Env) -> (WorkspaceId, ordin_types::SourceLinkId, PlaceId) {
    let ws = env.create_workspace("Code").await;
    let folder = env.git_folder("supplier-portal", "main", "", Some("c0ffee"));
    let link = env
        .service
        .add_link(
            ws.id,
            LinkLocation::GitRepositoryFolder {
                path: folder.to_string_lossy().into_owned(),
            },
            None,
        )
        .await
        .unwrap();
    (ws.id, link.id, link.place_id.unwrap())
}

// Scenario: Edge case — off by default after upgrading (WS-CC-2, WS-CC-3)
#[tokio::test]
async fn edge_off_by_default() {
    let env = Env::new().await;
    let (ws, _, place) = with_repository(&env).await;
    let settings = env.service.code_settings(ws).await.unwrap();
    assert_eq!(settings.len(), 1);
    assert_eq!(settings[0].place_id, place);
    assert!(!settings[0].workflows_may_commit);
    assert!(!env
        .service
        .workflow_commit_allowed(ws, place)
        .await
        .unwrap());
}

// Scenario: Happy path — turned on with confirmation (WS-CC-4)
#[tokio::test]
async fn happy_turned_on_with_confirmation() {
    let env = Env::new().await;
    let (ws, _, place) = with_repository(&env).await;
    let setting = env
        .service
        .set_workflow_commit(ws, place, true, true)
        .await
        .unwrap();
    assert!(setting.workflows_may_commit);
    assert!(setting.changed_at.is_some());
    assert!(env
        .service
        .workflow_commit_allowed(ws, place)
        .await
        .unwrap());
    assert!(env.service.code_settings(ws).await.unwrap()[0].workflows_may_commit);
}

// Scenario: Error case — turning it on needs confirmation (WS-CC-4)
// Row: Turning the switch on without confirmation
#[tokio::test]
async fn error_turning_it_on_needs_confirmation() {
    let env = Env::new().await;
    let (ws, _, place) = with_repository(&env).await;
    assert_eq!(
        code(
            env.service
                .set_workflow_commit(ws, place, true, false)
                .await
        ),
        "WS_COMMIT_NOT_CONFIRMED"
    );
    assert!(!env
        .service
        .workflow_commit_allowed(ws, place)
        .await
        .unwrap());
}

// Scenario: Happy path — turning it off needs no confirmation (WS-CC-4)
#[tokio::test]
async fn happy_turning_it_off_needs_no_confirmation() {
    let env = Env::new().await;
    let (ws, _, place) = with_repository(&env).await;
    env.service
        .set_workflow_commit(ws, place, true, true)
        .await
        .unwrap();
    env.service
        .set_workflow_commit(ws, place, false, false)
        .await
        .unwrap();
    assert!(!env
        .service
        .workflow_commit_allowed(ws, place)
        .await
        .unwrap());
}

// Scenario: Error case — a folder that is not a repository (WS-CC-4)
// Row: The link is not a code repository
#[tokio::test]
async fn error_a_folder_that_is_not_a_repository() {
    let env = Env::new().await;
    let (ws, _, _) = with_repository(&env).await;
    let dir = env.folder("notes");
    let link = env
        .service
        .add_link(
            ws,
            LinkLocation::LocalFolder {
                path: dir.to_string_lossy().into_owned(),
            },
            None,
        )
        .await
        .unwrap();
    assert_eq!(
        code(
            env.service
                .set_workflow_commit(ws, link.place_id.unwrap(), true, true)
                .await
        ),
        "WS_NOT_A_REPOSITORY"
    );
}

// Row: The place is not a link of the workspace
#[tokio::test]
async fn error_the_place_is_not_a_link() {
    let env = Env::new().await;
    let (ws, _, _) = with_repository(&env).await;
    assert_eq!(
        code(
            env.service
                .set_workflow_commit(ws, PlaceId::new(), true, true)
                .await
        ),
        "WS_LINK_NOT_FOUND"
    );
}

// Row: The workspace does not exist
#[tokio::test]
async fn error_unknown_workspace() {
    let env = Env::new().await;
    assert_eq!(
        code(env.service.code_settings(WorkspaceId::new()).await),
        "WS_NOT_FOUND"
    );
    assert_eq!(
        code(
            env.service
                .set_workflow_commit(WorkspaceId::new(), PlaceId::new(), false, false)
                .await
        ),
        "WS_NOT_FOUND"
    );
    assert!(!env
        .service
        .workflow_commit_allowed(WorkspaceId::new(), PlaceId::new())
        .await
        .unwrap());
}

// Row: The workspace is archived or in the Bin
#[tokio::test]
async fn error_workspace_not_active() {
    let env = Env::new().await;
    let (ws, _, place) = with_repository(&env).await;
    env.service
        .set_workflow_commit(ws, place, true, true)
        .await
        .unwrap();
    env.service.archive(ws).await.unwrap();
    assert_eq!(
        code(
            env.service
                .set_workflow_commit(ws, place, false, false)
                .await
        ),
        "WS_NOT_ACTIVE"
    );
    assert!(!env
        .service
        .workflow_commit_allowed(ws, place)
        .await
        .unwrap());
}

// Scenario: Edge case — removing the link clears the switch (WS-CC-5)
#[tokio::test]
async fn edge_removing_the_link_clears_the_switch() {
    let env = Env::new().await;
    let (ws, link, place) = with_repository(&env).await;
    env.service
        .set_workflow_commit(ws, place, true, true)
        .await
        .unwrap();
    env.service.remove_link(link).await.unwrap();
    let stored: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM workspace_code_settings")
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert_eq!(stored, 0);
    assert!(!env
        .service
        .workflow_commit_allowed(ws, place)
        .await
        .unwrap());
}

// W-CG-6: round trip.
#[test]
fn round_trip_repository_code_setting() {
    let setting = RepositoryCodeSetting {
        workspace_id: WorkspaceId::new(),
        place_id: PlaceId::new(),
        workflows_may_commit: true,
        changed_at: None,
    };
    let text = serde_json::to_string(&setting).unwrap();
    assert!(!text.contains("changed_at"));
    assert_eq!(
        serde_json::from_str::<RepositoryCodeSetting>(&text).unwrap(),
        setting
    );
}

// Scenario: Happy path — a link is read by its id (WS-LINK-1)
// spec: ordin-desktop/components/WorkspaceService#WS-LINK-1
#[tokio::test]
async fn happy_a_link_is_read_by_its_id() {
    let env = Env::new().await;
    let (ws, link, place) = with_repository(&env).await;
    let read = env.service.source_link(link).await.unwrap();
    assert_eq!(read.id, link);
    assert_eq!(read.workspace_id, ws);
    assert_eq!(read.place_id, Some(place));
}

// Scenario: Error path — an unknown link (WS-LINK-1)
// spec: ordin-desktop/components/WorkspaceService#WS-LINK-1
#[tokio::test]
async fn error_an_unknown_link() {
    let env = Env::new().await;
    assert_eq!(
        code(
            env.service
                .source_link(ordin_types::SourceLinkId::new())
                .await
        ),
        "WS_LINK_NOT_FOUND"
    );
}
