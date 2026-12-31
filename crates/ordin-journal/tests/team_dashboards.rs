//! A dashboard got from the team (JournalAndArtefactStore.md JA-TD-1 to JA-TD-3): the two scenarios
//! of the amendment's Gherkin, one test each named after it, the replace and not-found paths, the
//! `dashboard_changed` event, and migration step 6 on SQLite and on PostgreSQL 18. The PostgreSQL
//! test needs a reachable container runtime (`DOCKER_HOST`).

mod support;

use ordin_journal::{
    ApplyMode, Datastore, Journal, JournalError, MigrationRegistry, ModuleMigrations, NewDashboard,
    TeamReport, MIGRATIONS,
};
use ordin_types::domain::runs::{
    CellValue, ColumnType, DashboardSource, Report, ReportData, ReportSection, ReportSource,
    ReportTableColumn,
};
use ordin_types::{DashboardId, ReportId, RunId, WorkspaceId};
use support::{applied, assert_code, count, exec, open_sqlite, pg, sqlite_journal, ts, TempDir};

fn part() -> ReportSection {
    ReportSection {
        heading: "Spend".to_owned(),
        data: ReportData::Table {
            columns: vec![ReportTableColumn {
                name: "Supplier".to_owned(),
                column_type: ColumnType::Text,
                currency: None,
                decimals: None,
            }],
            rows: vec![vec![CellValue::Text("Acme".into())]],
        },
        sources: vec![ReportSource::EarlierResult {
            run_id: RunId::new(),
        }],
    }
}

fn team_report(as_of: &str, by: &str) -> TeamReport {
    TeamReport {
        title: "Supplier spend".to_owned(),
        as_of: ts(as_of),
        parts: vec![part()],
        refreshed_by: by.to_owned(),
    }
}

/// A dashboard of `ws` kept here from a run whose report is as of `as_of`.
async fn kept_here(j: &Journal, ws: WorkspaceId, name: &str, as_of: &str) -> DashboardId {
    let run = RunId::new();
    j.store_report(Report {
        id: ReportId::new(),
        workspace_id: ws,
        run_id: run,
        title: "Supplier spend".to_owned(),
        as_of: ts(as_of),
        parts: vec![part()],
    })
    .await
    .unwrap();
    j.keep_dashboard(NewDashboard {
        workspace_id: ws,
        name: name.to_owned(),
        made_by: DashboardSource::Conversation,
        inputs: vec![],
        run_id: run,
    })
    .await
    .unwrap()
    .id
}

async fn changed_events(store: &Datastore) -> i64 {
    count(
        store,
        "SELECT COUNT(*) FROM journal_events WHERE kind = 'dashboard_changed'",
    )
    .await
}

// Scenario: Happy path — the team report is newer than this computer's (JA-TD-3)
#[tokio::test]
async fn happy_path_the_team_report_is_newer_than_this_computers() {
    let f = sqlite_journal().await;
    let j = &f.journal;
    let ws = WorkspaceId::new();
    let d = kept_here(j, ws, "Supplier spend", "2026-12-12T14:05:00.000Z").await;
    let here = j.newest_dashboard_report(d).await.unwrap().unwrap();
    assert_eq!(here.as_of, ts("2026-12-12T14:05:00.000Z"));
    assert_eq!(here.refreshed_by, "", "a report made here carries no login");

    j.keep_team_dashboard(
        ws,
        Some(d),
        "Supplier spend".to_owned(),
        DashboardSource::Conversation,
        vec![],
        Some(team_report("2026-12-12T15:20:00.000Z", "alex")),
    )
    .await
    .unwrap();

    let newest = j.newest_dashboard_report(d).await.unwrap().unwrap();
    assert_eq!(newest.as_of, ts("2026-12-12T15:20:00.000Z"));
    assert_eq!(newest.refreshed_by, "alex");
}

// JA-TD-3: an older team report does not hide a newer refresh made here.
#[tokio::test]
async fn edge_case_a_newer_refresh_here_wins_over_an_older_team_report() {
    let f = sqlite_journal().await;
    let j = &f.journal;
    let ws = WorkspaceId::new();
    let d = kept_here(j, ws, "Supplier spend", "2026-12-12T16:00:00.000Z").await;
    j.keep_team_dashboard(
        ws,
        Some(d),
        "Supplier spend".to_owned(),
        DashboardSource::Conversation,
        vec![],
        Some(team_report("2026-12-12T15:20:00.000Z", "alex")),
    )
    .await
    .unwrap();
    let newest = j.newest_dashboard_report(d).await.unwrap().unwrap();
    assert_eq!(newest.as_of, ts("2026-12-12T16:00:00.000Z"));
    assert_eq!(newest.refreshed_by, "");
}

// Scenario: Edge case — a got name already used here (JA-TD-2)
#[tokio::test]
async fn edge_case_a_got_name_already_used_here() {
    let f = sqlite_journal().await;
    let j = &f.journal;
    let ws = WorkspaceId::new();
    kept_here(j, ws, "Supplier spend", "2026-12-12T14:05:00.000Z").await;

    let got = j
        .keep_team_dashboard(
            ws,
            None,
            "Supplier spend".to_owned(),
            DashboardSource::Conversation,
            vec![],
            Some(team_report("2026-12-12T15:20:00.000Z", "alex")),
        )
        .await
        .unwrap();
    assert_eq!(got.name, "Supplier spend (2)");
    assert!(got.refresh_runs.is_empty());
    let third = j
        .keep_team_dashboard(
            ws,
            None,
            "Supplier spend".to_owned(),
            DashboardSource::Conversation,
            vec![],
            None,
        )
        .await
        .unwrap();
    assert_eq!(third.name, "Supplier spend (3)");

    // A name of 80 characters is cut to keep the suffix within 80.
    let long = "x".repeat(80);
    j.keep_team_dashboard(
        ws,
        None,
        long.clone(),
        DashboardSource::Conversation,
        vec![],
        None,
    )
    .await
    .unwrap();
    let cut = j
        .keep_team_dashboard(ws, None, long, DashboardSource::Conversation, vec![], None)
        .await
        .unwrap();
    assert_eq!(cut.name.chars().count(), 80);
    assert!(cut.name.ends_with(" (2)"));
}

// JA-TD-2: `Some(id)` replaces name, source and inputs; `None` for the report deletes the team row;
// every write appends `dashboard_changed` (JA-TD-1); removing the dashboard deletes its team report.
#[tokio::test]
async fn happy_path_keeping_again_replaces_and_appends_dashboard_changed() {
    let f = sqlite_journal().await;
    let j = &f.journal;
    let ws = WorkspaceId::new();
    let got = j
        .keep_team_dashboard(
            ws,
            None,
            "Supplier spend".to_owned(),
            DashboardSource::Conversation,
            vec![],
            Some(team_report("2026-12-12T15:20:00.000Z", "alex")),
        )
        .await
        .unwrap();
    assert_eq!(changed_events(j.datastore()).await, 1);
    // Keeping it again under its own name is not a clash.
    let again = j
        .keep_team_dashboard(
            ws,
            Some(got.id),
            "Supplier spend".to_owned(),
            DashboardSource::Task {
                task_id: ordin_types::TaskId::new(),
            },
            vec![],
            None,
        )
        .await
        .unwrap();
    assert_eq!(again.id, got.id);
    assert_eq!(again.name, "Supplier spend");
    assert!(matches!(again.made_by, DashboardSource::Task { .. }));
    assert_eq!(j.team_dashboard_report(got.id).await.unwrap(), None);
    assert_eq!(changed_events(j.datastore()).await, 2);

    j.keep_team_dashboard(
        ws,
        Some(got.id),
        "Supplier spend".to_owned(),
        DashboardSource::Conversation,
        vec![],
        Some(team_report("2026-12-12T15:20:00.000Z", "alex")),
    )
    .await
    .unwrap();
    j.remove_dashboard(got.id).await.unwrap();
    assert_eq!(
        count(j.datastore(), "SELECT COUNT(*) FROM team_dashboard_reports").await,
        0
    );
}

// JA-TD-2: a missing dashboard is `JRNL_NOT_FOUND`; a login outside 1 to 39 characters is refused.
#[tokio::test]
async fn error_path_missing_dashboard_and_bad_login() {
    let f = sqlite_journal().await;
    let j = &f.journal;
    let ws = WorkspaceId::new();
    let missing = j
        .keep_team_dashboard(
            ws,
            Some(DashboardId(uuid::Uuid::now_v7())),
            "Supplier spend".to_owned(),
            DashboardSource::Conversation,
            vec![],
            None,
        )
        .await
        .unwrap_err();
    assert!(matches!(missing, JournalError::NotFound));
    assert_code(&missing, "JRNL_NOT_FOUND", false);
    assert!(matches!(
        j.newest_dashboard_report(DashboardId(uuid::Uuid::now_v7()))
            .await
            .unwrap_err(),
        JournalError::NotFound
    ));
    let bad = j
        .keep_team_dashboard(
            ws,
            None,
            "Supplier spend".to_owned(),
            DashboardSource::Conversation,
            vec![],
            Some(team_report("2026-12-12T15:20:00.000Z", &"a".repeat(40))),
        )
        .await
        .unwrap_err();
    assert_code(&bad, "JRNL_ENTRY_INVALID", false);
    assert_eq!(changed_events(j.datastore()).await, 0);
}

async fn migrate_to_step_5(store: &Datastore) {
    let mut registry = MigrationRegistry::new();
    registry
        .register(ModuleMigrations {
            module: "journal",
            sqlite: &MIGRATIONS.sqlite[..5],
            postgres: &MIGRATIONS.postgres[..5],
        })
        .unwrap();
    registry
        .apply(store, ApplyMode::ApplyPending)
        .await
        .unwrap();
}

const EARLIER_DASHBOARD: &str = "INSERT INTO dashboards \
     (id, workspace_id, name, made_by, inputs, refresh_runs, kept_at) \
     VALUES ('0192f0e0-0000-7000-8000-000000000001', '0192f0e0-0000-7000-8000-000000000002', \
     'Weekly sales', '{\"kind\":\"conversation\"}', '[]', \
     '[\"0192f0e0-0000-7000-8000-000000000003\"]', '2026-01-10T09:00:00.000Z')";

// Migration step 6 (JA-TD-1): adds `team_dashboard_reports` and keeps every dashboard.
#[tokio::test]
async fn edge_migration_step_6_adds_the_team_report_table() {
    let dir = TempDir::new();
    let store = open_sqlite(&dir).await;
    migrate_to_step_5(&store).await;
    exec(&store, EARLIER_DASHBOARD).await;

    support::migrate(&store).await;

    let versions: Vec<i64> = applied(&store).await.into_iter().map(|(_, v)| v).collect();
    assert_eq!(versions, [1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(
        count(
            &store,
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'team_dashboard_reports'"
        )
        .await,
        1
    );
    assert_eq!(count(&store, "SELECT COUNT(*) FROM dashboards").await, 1);
}

// Migration step 6 on PostgreSQL.
#[tokio::test]
async fn edge_migration_step_6_adds_the_team_report_table_on_postgres() {
    let store = pg::open_url(pg::empty_database().await).await;
    migrate_to_step_5(&store).await;
    exec(&store, EARLIER_DASHBOARD).await;

    support::migrate(&store).await;

    let versions: Vec<i64> = applied(&store).await.into_iter().map(|(_, v)| v).collect();
    assert_eq!(versions, [1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(
        count(
            &store,
            "SELECT COUNT(*) FROM information_schema.tables \
             WHERE table_schema = 'public' AND table_name = 'team_dashboard_reports'"
        )
        .await,
        1
    );
    assert_eq!(count(&store, "SELECT COUNT(*) FROM dashboards").await, 1);
}
