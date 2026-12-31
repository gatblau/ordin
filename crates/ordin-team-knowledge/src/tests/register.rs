//! Gherkin of TW-RG-3 to TW-RG-5: a team workspace names the register its team uses. The copies of the
//! repositories a register is in are tested in `repos.rs`.

use ordin_types::domain::register::FolderPlace;
use ordin_types::WorkspaceId;

use super::support::*;
use super::team::{opened_by_priya, shared};
use crate::files::{self, REGISTER_FILE};
use crate::model::{TeamActivityKind, TeamRegister, TeamWorkspaceStatus};

fn place(folder: &str) -> FolderPlace {
    FolderPlace {
        host: "github.com".to_owned(),
        repository: "acme/architecture".to_owned(),
        branch: "main".to_owned(),
        folder: format!("{folder}architecture-register"),
    }
}

async fn names(rig: &Rig, ws: WorkspaceId, folder: &str, name: &str) {
    let register = Some((place(folder), name.to_owned()));
    rig.service.set_team_register(ws, register).await.unwrap();
}

async fn status(rig: &Rig, ws: WorkspaceId) -> TeamWorkspaceStatus {
    rig.service
        .status(ws)
        .await
        .unwrap()
        .team_workspace
        .unwrap()
}

/// The name and the folder of the register the workspace names, and whether it is offered.
async fn named(rig: &Rig, ws: WorkspaceId) -> (Option<(String, String)>, bool) {
    let s = status(rig, ws).await;
    (
        s.register.map(|r| (r.name, r.place.folder)),
        s.register_offered,
    )
}

fn is(folder: &str, name: &str) -> Option<(String, String)> {
    Some((name.to_owned(), place(folder).folder))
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

async fn two() -> (Rig, Rig, WorkspaceId) {
    let (asha, _, _) = shared().await;
    let (priya, pws) = opened_by_priya(&asha).await;
    get(&priya, pws).await;
    priya
        .service
        .sync_decided(pws, ordin_types::ApprovalId::new(), true)
        .await;
    (asha, priya, pws)
}

// Scenario: Happy path — the address travels
// spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-3
// spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-5
#[tokio::test]
async fn the_address_travels_with_the_workspace() {
    let (asha, _, _) = shared().await;
    assert_eq!(named(&asha, asha.ws).await, (None, false));
    names(&asha, asha.ws, "", "Payments programme").await;
    share(&asha, asha.ws).await;

    let raw = asha.host.file(REGISTER_FILE).expect("sent");
    let file: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    let members: Vec<&String> = file.as_object().unwrap().keys().collect();
    assert_eq!(
        members,
        [
            "branch",
            "changed_at",
            "changed_by",
            "folder",
            "format",
            "host",
            "name",
            "repository"
        ]
    );
    assert_eq!(
        (&file["format"], &file["changed_by"]),
        (&1.into(), &"asha-patel".into())
    );

    let (priya, pws) = opened_by_priya(&asha).await;
    get(&priya, pws).await;
    let there = status(&priya, pws).await;
    assert!(there.register_offered);
    let there = there.register.unwrap();
    assert_eq!(there.place, place(""));
    assert_eq!(
        (there.name.as_str(), there.changed_by.as_str()),
        ("Payments programme", "asha-patel")
    );
    // Taking it away goes the same way.
    asha.service.set_team_register(asha.ws, None).await.unwrap();
    share(&asha, asha.ws).await;
    assert!(asha.host.file(REGISTER_FILE).is_none());
    get(&priya, pws).await;
    assert_eq!(named(&priya, pws).await, (None, false));
}

// Scenario: Edge case — declined
// spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-5
#[tokio::test]
async fn a_declined_register_is_offered_again_only_at_another_place() {
    let (asha, priya, pws) = two().await;
    names(&asha, asha.ws, "", "Payments").await;
    share(&asha, asha.ws).await;
    get(&priya, pws).await;
    let after = priya.service.decline_register(pws).await.unwrap();
    assert!(!after.team_workspace.unwrap().register_offered);
    // The same place under another name is still declined.
    names(&asha, asha.ws, "", "Payments programme").await;
    share(&asha, asha.ws).await;
    get(&priya, pws).await;
    assert_eq!(
        named(&priya, pws).await,
        (is("", "Payments programme"), false)
    );
    names(&asha, asha.ws, "other/", "Payments programme").await;
    share(&asha, asha.ws).await;
    get(&priya, pws).await;
    assert_eq!(
        named(&priya, pws).await,
        (is("other/", "Payments programme"), true)
    );
}

// TW-RG-3 item 3: both sides changed.
// spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-3
#[tokio::test]
async fn when_both_named_a_register_the_later_share_wins_and_says_so() {
    let (asha, priya, pws) = two().await;
    names(&asha, asha.ws, "a/", "Of Asha").await;
    names(&priya, pws, "p/", "Of Priya").await;
    share(&asha, asha.ws).await;
    share(&priya, pws).await;
    assert_eq!(named(&priya, pws).await.0, is("p/", "Of Priya"));
    get(&asha, asha.ws).await;
    assert_eq!(named(&asha, asha.ws).await.0, is("p/", "Of Priya"));
    let entries = priya.service.activity(pws, None).await.unwrap().items;
    let replaced: Vec<_> = entries
        .into_iter()
        .filter(|i| i.kind == TeamActivityKind::Replaced)
        .map(|i| (i.change, i.subject))
        .collect();
    assert_eq!(
        replaced,
        [(
            Some("register_changed".to_owned()),
            Some("architecture register".to_owned())
        )]
    );
}

// Scenario: Error path — a file that cannot be read
// spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-3
#[tokio::test]
async fn a_file_that_cannot_be_read_names_nothing_and_stops_nothing() {
    let (asha, _, _) = shared().await;
    let by = "Priya Shah (priya-shah)";
    asha.host.commit(&[(REGISTER_FILE, Some(b"not JSON"))], by);
    let (priya, pws) = opened_by_priya(&asha).await;
    get(&priya, pws).await;
    assert_eq!(named(&priya, pws).await, (None, false));
    let problems = priya.service.status(pws).await.unwrap().problems;
    assert!(problems.iter().all(|p| p.path != REGISTER_FILE));
    // A file of a newer Ordin is left as it is; one that nobody can read is replaced.
    let newer = br#"{"format":2,"where":"elsewhere"}"#;
    asha.host.commit(&[(REGISTER_FILE, Some(newer))], by);
    names(&asha, asha.ws, "", "Payments").await;
    get(&asha, asha.ws).await;
    let sent = asha.push.count();
    let guard = asha.service.workspace_lock(asha.ws);
    {
        let _held = guard.lock().await;
        let _ = asha.service.sync_share(asha.ws).await;
    }
    if asha.push.count() > sent {
        asha.approve(&asha.push.last()).await;
    }
    assert_eq!(asha.host.file(REGISTER_FILE).unwrap(), newer);
    asha.host.commit(&[(REGISTER_FILE, Some(b"not JSON"))], by);
    share(&asha, asha.ws).await;
    assert_eq!(named(&asha, asha.ws).await.0, is("", "Payments"));
    assert!(files::parse_register(&asha.host.file(REGISTER_FILE).unwrap()).is_ok());
}

// TW-RG-3 items 1 and 3: the limits of the file, and who may name a register.
// spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-3
#[tokio::test]
async fn the_file_keeps_its_limits_and_a_reader_names_nothing() {
    let register = TeamRegister {
        place: place(""),
        name: "Payments".to_owned(),
        changed_by: "asha".to_owned(),
        changed_at: ts("2026-12-28T14:05:00.000Z"),
    };
    let good = files::render_register(&register);
    assert_eq!(files::parse_register(&good), Ok(register));
    let text = String::from_utf8(good).unwrap();
    for (from, to, answer) in [
        ("\"format\": 1", "\"format\": 2", Err(Some(2))),
        ("\"format\": 1", "\"format\": 1,\n  \"more\": 1", Err(None)),
        ("\"Payments\"", "\"\"", Err(None)),
        ("\"architecture-register\"", "\"../elsewhere\"", Err(None)),
        ("\"acme/architecture\"", "\"acme\"", Err(None)),
    ] {
        let changed = text.replace(from, to);
        assert_ne!(changed, text, "{from}");
        assert_eq!(files::parse_register(changed.as_bytes()), answer, "{to}");
    }
    let long = format!("{text}{}", " ".repeat(files::REGISTER_FILE_MAX_BYTES));
    assert_eq!(files::parse_register(long.as_bytes()), Err(None));

    let (asha, _, _) = shared().await;
    let named = || Some((place(""), "Payments".to_owned()));
    let other = asha.workspaces.workspace("Not shared");
    let refused = asha.service.set_team_register(other, named()).await;
    assert_eq!(refused.unwrap_err().code, "TEAM_WS_NOT_TEAM");
    let refused = asha.service.decline_register(other).await;
    assert_eq!(refused.unwrap_err().code, "TEAM_WS_NOT_TEAM");
    sqlx::query("UPDATE team_knowledge_bindings SET access = 'read_only'")
        .execute(asha.journal.datastore().sqlite().unwrap())
        .await
        .unwrap();
    let refused = asha.service.set_team_register(asha.ws, named()).await;
    assert_eq!(refused.unwrap_err().code, "TEAM_READ_ONLY");
}

// Step 8 keeps every row of a database at step 7.
// spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-3
#[tokio::test]
async fn migration_v8_adds_its_table_and_keeps_every_row() {
    use ordin_journal::{
        ApplyMode, Datastore, DatastoreConfig, MigrationRegistry, ModuleMigrations, MIGRATIONS,
    };
    let dir = TempDir::new();
    let config = || DatastoreConfig::Sqlite {
        path: dir.path().join("journal.db"),
        backup_dir: dir.path().join("backups"),
    };
    let all = crate::TeamKnowledgeService::migrations();
    let before = ModuleMigrations {
        module: all.module,
        sqlite: &all.sqlite[..7],
        postgres: &[],
    };
    let ws = WorkspaceId::new().to_string();
    let mut rows = Vec::new();
    for steps in [before, all] {
        let store = Datastore::open(config()).await.unwrap();
        let mut registry = MigrationRegistry::new();
        registry.register(MIGRATIONS).unwrap();
        registry.register(steps).unwrap();
        registry
            .apply(&store, ApplyMode::ApplyPending)
            .await
            .unwrap();
        let pool = store.sqlite().unwrap().clone();
        if rows.is_empty() {
            for sql in [
                "INSERT INTO team_workspaces (workspace_id, state, workspace_key, turned_on_here, synced_description, results_kind, results_place_key, created_at) VALUES (?1, 'team', ?1, 1, NULL, 'team_folder', NULL, '2026-12-01T00:00:00.000Z')",
                "INSERT INTO team_carriers (workspace_id, carrier, updated_at) VALUES (?1, '{}', '2026-12-01T00:00:00.000Z')",
            ] {
                sqlx::query(sql).bind(&ws).execute(&pool).await.unwrap();
            }
        }
        let now: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT w.workspace_id, w.state, c.carrier FROM team_workspaces w JOIN team_carriers c USING (workspace_id)",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(now.len(), 1);
        rows.push(now);
    }
    assert_eq!(rows[0], rows[1]);
}
