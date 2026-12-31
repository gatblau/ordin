//! Team Carrier, Git carrier only (TeamCarrier.md; TW-TC-1). The existing team workspace journeys in
//! `sync.rs` and `team.rs` run through the Git carrier unchanged; these tests cover the carrier's own
//! table and its routing.

use ordin_journal::{ApplyMode, Datastore, DatastoreConfig, MigrationRegistry, MIGRATIONS};
use ordin_types::{BackendId, TeamId, WorkspaceId};

use super::support::*;
use crate::carrier::{CarrierRef, CarrierRevision};
use crate::service::TeamKnowledgeService;

// Data Model: the backfill gives one GitFolder row per team workspace with a team folder, and none
// to a proposed one.
// spec: ordin-desktop/components/TeamCarrier#team_carriers
#[tokio::test]
async fn migration_v7_backfills_git_folder_rows() {
    let dir = TempDir::new();
    let open = || async {
        Datastore::open(DatastoreConfig::Sqlite {
            path: dir.path().join("journal.db"),
            backup_dir: dir.path().join("backups"),
        })
        .await
        .expect("datastore")
    };
    let all = TeamKnowledgeService::migrations();
    let store = open().await;
    let mut registry = MigrationRegistry::new();
    registry.register(MIGRATIONS).unwrap();
    registry
        .register(ordin_journal::ModuleMigrations {
            module: all.module,
            sqlite: &all.sqlite[..6],
            postgres: &[],
        })
        .unwrap();
    registry
        .apply(&store, ApplyMode::ApplyPending)
        .await
        .unwrap();
    let pool = store.sqlite().unwrap().clone();
    let team = WorkspaceId::new().to_string();
    let proposed = WorkspaceId::new().to_string();
    for (ws, state) in [(&team, "team"), (&proposed, "proposed")] {
        sqlx::query("INSERT INTO team_workspaces (workspace_id, state, workspace_key, turned_on_here, synced_description, results_kind, results_place_key, created_at) VALUES (?1, ?2, ?1, 1, NULL, 'team_folder', NULL, '2026-12-01T00:00:00.000Z')")
            .bind(ws)
            .bind(state)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO team_knowledge_bindings (workspace_id, source_link_id, host, repository, branch, folder, access, enabled_at) VALUES (?1, ?2, 'github.com', 'acme/a', 'main', 'k', 'read_write', '2026-12-01T00:00:00.000Z')")
            .bind(ws)
            .bind(ordin_types::SourceLinkId::new().to_string())
            .execute(&pool)
            .await
            .unwrap();
    }
    let before: Vec<(String, String)> = sqlx::query_as(
        "SELECT workspace_id, folder FROM team_knowledge_bindings ORDER BY workspace_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    drop(pool);
    drop(store);

    let store = open().await;
    let mut registry = MigrationRegistry::new();
    registry.register(MIGRATIONS).unwrap();
    registry
        .register(TeamKnowledgeService::migrations())
        .unwrap();
    registry
        .apply(&store, ApplyMode::ApplyPending)
        .await
        .unwrap();
    let pool = store.sqlite().unwrap().clone();
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT workspace_id, carrier FROM team_carriers")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].0, team);
    let carrier: CarrierRef = serde_json::from_str(&rows[0].1).unwrap();
    assert_eq!(
        carrier,
        CarrierRef::GitFolder {
            repository: "https://github.com/acme/a.git".into(),
            folder: "k".into(),
        }
    );
    // The backfill changes none of the settings it reads.
    let after: Vec<(String, String)> = sqlx::query_as(
        "SELECT workspace_id, folder FROM team_knowledge_bindings ORDER BY workspace_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(before, after);
}

// Public Interface: the wire shapes are snake_case and tagged by `kind`.
#[test]
fn carrier_ref_and_revision_wire_shapes() {
    let git = CarrierRef::GitFolder {
        repository: "https://github.com/acme/a.git".into(),
        folder: "".into(),
    };
    let json = serde_json::to_value(&git).unwrap();
    assert_eq!(json["kind"], "git_folder");
    assert_eq!(git.label(), "git_folder");
    let server = CarrierRef::TeamServer {
        backend: BackendId::new(),
        team_id: TeamId::new(),
        server_name: "Team".into(),
    };
    assert_eq!(
        serde_json::to_value(&server).unwrap()["kind"],
        "team_server"
    );
    assert_eq!(server.label(), "team_server");
    let rev = serde_json::to_value(CarrierRevision::Commit("abc".into())).unwrap();
    assert_eq!(rev, serde_json::json!({"commit": "abc"}));
}

// Internal Logic 8 and Error Table row "Team server carrier asked with team-workspace off": this
// build has the Git carrier only.
#[tokio::test]
async fn team_server_carrier_is_not_in_this_version() {
    let rig = Rig::new().await;
    let ws = WorkspaceId::new();
    let server = CarrierRef::TeamServer {
        backend: BackendId::new(),
        team_id: TeamId::new(),
        server_name: "Team".into(),
    };
    let err = rig.service.carriers().set(ws, server).await.unwrap_err();
    assert_eq!(err.code, "SVC_NOT_IN_THIS_VERSION");
    // A workspace with no stored row is carried by its team folder.
    let carrier = rig.service.carriers().for_workspace(ws).unwrap();
    assert_eq!(carrier.carrier_ref().label(), "git_folder");
}

// Internal Logic 1: a GitFolder chosen for a workspace is stored and read back after a restart.
#[tokio::test]
async fn git_folder_carrier_is_stored() {
    let rig = Rig::new().await;
    let ws = WorkspaceId::new();
    let git = CarrierRef::GitFolder {
        repository: "https://github.com/acme/a.git".into(),
        folder: "k".into(),
    };
    rig.service.carriers().set(ws, git.clone()).await.unwrap();
    let pool = rig.service.pool().unwrap();
    let stored: String =
        sqlx::query_scalar("SELECT carrier FROM team_carriers WHERE workspace_id = ?1")
            .bind(ws.to_string())
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(serde_json::from_str::<CarrierRef>(&stored).unwrap(), git);
    let fresh = crate::carrier::Carriers::new(std::sync::Weak::new());
    fresh.load(pool).await.unwrap();
    assert!(fresh.for_workspace(ws).is_ok());
}
