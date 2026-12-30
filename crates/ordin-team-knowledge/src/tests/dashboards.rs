//! Gherkin "Feature: Team Knowledge Service — dashboards in a team workspace (ADR-141 revision
//! 0.99.2)", its Error Table row and TW-SY-19 (plan 42 Phase 10). The rig's `TeamDashboards` is the
//! program's, over the real Journal (OrdinDesktop.md DSK-TW-SY-5).

use ordin_journal::{Journal, NewDashboard, TeamReport};
use ordin_types::common::InputUsed;
use ordin_types::domain::runs::{
    CellValue, ColumnType, DashboardSource, Report, ReportData, ReportSection, ReportSource,
    ReportTableColumn,
};
use ordin_types::time::Timestamp;
use ordin_types::{DashboardId, ReportId, RunId, WorkspaceId};

use super::support::*;
use super::sync::replaced_rows;
use super::team::{opened_by_priya, shared};
use crate::files;

fn ts(raw: &str) -> Timestamp {
    serde_json::from_value(serde_json::Value::String(raw.to_owned())).expect("timestamp")
}

/// The supplier in a report's one cell (each part carries a fresh source run, so parts are compared
/// by their numbers).
fn supplier(r: &TeamReport) -> String {
    match &r.parts[0].data {
        ReportData::Table { rows, .. } => match &rows[0][0] {
            CellValue::Text(t) => t.clone(),
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }
}

fn part(supplier: &str) -> ReportSection {
    ReportSection {
        heading: "Spend".to_owned(),
        data: ReportData::Table {
            columns: vec![ReportTableColumn {
                name: "Supplier".to_owned(),
                column_type: ColumnType::Text,
                currency: None,
                decimals: None,
            }],
            rows: vec![vec![CellValue::Text(supplier.into())]],
        },
        sources: vec![ReportSource::EarlierResult {
            run_id: RunId::new(),
        }],
    }
}

/// A report of a run made on this computer, as of `as_of`.
async fn report_here(j: &Journal, ws: WorkspaceId, as_of: &str, supplier: &str) -> RunId {
    let run = RunId::new();
    j.store_report(Report {
        id: ReportId::new(),
        workspace_id: ws,
        run_id: run,
        title: "Supplier spend".to_owned(),
        as_of: ts(as_of),
        parts: vec![part(supplier)],
    })
    .await
    .unwrap();
    run
}

async fn keep_here(
    j: &Journal,
    ws: WorkspaceId,
    made_by: DashboardSource,
    inputs: Vec<InputUsed>,
    as_of: &str,
) -> DashboardId {
    let run = report_here(j, ws, as_of, "Acme").await;
    j.keep_dashboard(NewDashboard {
        workspace_id: ws,
        name: "Supplier spend".to_owned(),
        made_by,
        inputs,
        run_id: run,
    })
    .await
    .unwrap()
    .id
}

async fn refresh_here(j: &Journal, ws: WorkspaceId, d: DashboardId, as_of: &str, supplier: &str) {
    let run = report_here(j, ws, as_of, supplier).await;
    j.add_dashboard_refresh(d, run).await.unwrap();
}

/// The one dashboard of `ws` named "Supplier spend" and its newest report.
async fn held(j: &Journal, ws: WorkspaceId) -> (DashboardId, TeamReport) {
    let page = j.list_dashboards(ws, None).await.unwrap();
    let d = page
        .items
        .iter()
        .find(|d| d.name == "Supplier spend")
        .expect("the dashboard is held");
    let newest = j
        .newest_dashboard_report(d.id)
        .await
        .unwrap()
        .expect("a report");
    (d.id, newest)
}

fn dashboard_files(rig: &Rig) -> Vec<String> {
    rig.host
        .files()
        .keys()
        .filter(|k| k.starts_with("dashboards/"))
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

/// Asha's team workspace with its standing approval, and Priya's opened copy with hers approved.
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

// Scenario: Happy path — a colleague's dashboard arrives with its numbers (TW-SY-17)
// Plan 42 Phase 10 behavioural check: B gets A's dashboard with A's numbers and login, without
// pressing anything.
#[tokio::test]
async fn happy_path_a_colleagues_dashboard_arrives_with_its_numbers() {
    let (asha, priya, pws) = two().await;
    asha.workflows.save(asha.ws, "Spend by supplier", "v1");
    let wf = asha.workflows.of(asha.ws, "Spend by supplier").unwrap().id;
    keep_here(
        &asha.journal,
        asha.ws,
        DashboardSource::Workflow {
            workflow_id: wf,
            version: 1,
        },
        vec![],
        "2026-12-12T14:05:00.000Z",
    )
    .await;
    share(&asha, asha.ws).await;
    assert_eq!(dashboard_files(&asha).len(), 1);

    get(&priya, pws).await;

    let (_, newest) = held(&priya.journal, pws).await;
    assert_eq!(newest.as_of, ts("2026-12-12T14:05:00.000Z"));
    assert_eq!(newest.refreshed_by, "asha-patel");
    assert_eq!(supplier(&newest), "Acme");
    let page = priya.journal.list_dashboards(pws, None).await.unwrap();
    let wf_here = priya
        .workflows
        .of(pws, "Spend by supplier")
        .expect("its workflow came first")
        .id;
    assert!(matches!(
        page.items[0].made_by,
        DashboardSource::Workflow { workflow_id, version: 1 } if workflow_id == wf_here
    ));
}

// Scenario: Happy path — a refresh by B reaches A (TW-SY-16)
#[tokio::test]
async fn happy_path_a_refresh_by_b_reaches_a() {
    let (asha, priya, pws) = two().await;
    keep_here(
        &asha.journal,
        asha.ws,
        DashboardSource::Conversation,
        vec![],
        "2026-12-12T14:05:00.000Z",
    )
    .await;
    share(&asha, asha.ws).await;
    get(&priya, pws).await;
    let (d, _) = held(&priya.journal, pws).await;

    refresh_here(
        &priya.journal,
        pws,
        d,
        "2026-12-12T15:20:00.000Z",
        "Brightline",
    )
    .await;
    share(&priya, pws).await;
    get(&asha, asha.ws).await;

    let (_, newest) = held(&asha.journal, asha.ws).await;
    assert_eq!(newest.as_of, ts("2026-12-12T15:20:00.000Z"));
    assert_eq!(newest.refreshed_by, "priya-shah");
    assert_eq!(supplier(&newest), "Brightline");
}

// Scenario: Error — a dashboard over 5 MB (TW-SY-16); Error Table row TEAM_WS_DASHBOARD_NOT_TAKEN.
#[tokio::test]
async fn error_a_dashboard_over_5_mb_stays_here() {
    let (asha, _, _) = shared().await;
    let inputs: Vec<InputUsed> = (0..2_700)
        .map(|n| InputUsed {
            name: format!("Invoice {n}"),
            location: format!("/finance/{}", "x".repeat(2_000)),
            version_read: "1".to_owned(),
        })
        .collect();
    keep_here(
        &asha.journal,
        asha.ws,
        DashboardSource::Conversation,
        inputs,
        "2026-12-12T14:05:00.000Z",
    )
    .await;
    {
        let guard = asha.service.workspace_lock(asha.ws);
        let _held = guard.lock().await;
        let _ = asha.service.sync_share(asha.ws).await;
    }
    assert!(dashboard_files(&asha).is_empty(), "left out of the share");
    assert_eq!(
        problems(&asha, asha.ws, "TEAM_WS_DASHBOARD_NOT_TAKEN")
            .await
            .len(),
        1
    );
    held(&asha.journal, asha.ws).await;
}

// Error Table row: a dashboard whose workflow is not in the team folder is left out of the share.
#[tokio::test]
async fn error_row_a_dashboard_whose_workflow_is_not_in_the_team_folder() {
    let (asha, _, _) = shared().await;
    keep_here(
        &asha.journal,
        asha.ws,
        DashboardSource::Workflow {
            workflow_id: ordin_types::WorkflowId::new(),
            version: 1,
        },
        vec![],
        "2026-12-12T14:05:00.000Z",
    )
    .await;
    {
        let guard = asha.service.workspace_lock(asha.ws);
        let _held = guard.lock().await;
        let _ = asha.service.sync_share(asha.ws).await;
    }
    assert!(dashboard_files(&asha).is_empty());
    assert_eq!(
        problems(&asha, asha.ws, "TEAM_WS_DASHBOARD_NOT_TAKEN")
            .await
            .len(),
        1
    );
}

// Error Table row: a colleague's dashboard in a newer format, or unreadable, changes nothing here.
#[tokio::test]
async fn error_row_a_newer_or_unreadable_dashboard_is_not_taken() {
    let (asha, priya, pws) = two().await;
    let newer = serde_json::json!({
        "format": 2, "name": "Supplier spend", "made_by": {"kind": "request"},
        "inputs": [], "report": null, "changed_by": "asha-patel"
    });
    asha.host.commit(
        &[
            (
                "dashboards/0192b000-0000-7000-8000-000000000001.json",
                Some(&files::render(&newer)),
            ),
            (
                "dashboards/0192b000-0000-7000-8000-000000000002.json",
                Some(b"not json"),
            ),
        ],
        "Asha Patel (asha-patel)",
    );
    get(&priya, pws).await;
    assert!(priya
        .journal
        .list_dashboards(pws, None)
        .await
        .unwrap()
        .items
        .is_empty());
    assert_eq!(
        problems(&priya, pws, "TEAM_WS_DASHBOARD_NOT_TAKEN")
            .await
            .len(),
        2
    );
}

// Scenario: Edge case — both refresh the same dashboard (TW-SY-17, TW-SY-7)
// Scenario: Edge case — both refresh the same dashboard, and the earlier is listed (TW-SY-20)
#[tokio::test]
async fn edge_case_both_refresh_the_same_dashboard() {
    let (asha, priya, pws) = two().await;
    let ad = keep_here(
        &asha.journal,
        asha.ws,
        DashboardSource::Conversation,
        vec![],
        "2026-12-12T14:05:00.000Z",
    )
    .await;
    share(&asha, asha.ws).await;
    get(&priya, pws).await;
    let (pd, _) = held(&priya.journal, pws).await;

    refresh_here(
        &asha.journal,
        asha.ws,
        ad,
        "2026-12-12T15:00:00.000Z",
        "Asha's",
    )
    .await;
    refresh_here(
        &priya.journal,
        pws,
        pd,
        "2026-12-12T15:20:00.000Z",
        "Priya's",
    )
    .await;
    share(&asha, asha.ws).await;
    // Priya changed it here too: her version is kept and her share is the later one.
    get(&priya, pws).await;
    assert_eq!(supplier(&held(&priya.journal, pws).await.1), "Priya's");
    assert_eq!(
        replaced_rows(&priya, pws).await,
        vec![(
            "asha-patel".to_owned(),
            "dashboard_changed".to_owned(),
            "Supplier spend".to_owned(),
            "priya-shah".to_owned()
        )],
        "one replaced entry, by Asha"
    );
    share(&priya, pws).await;
    get(&asha, asha.ws).await;

    let a = held(&asha.journal, asha.ws).await.1;
    let p = held(&priya.journal, pws).await.1;
    assert_eq!(supplier(&a), "Priya's");
    assert_eq!(supplier(&p), "Priya's");
    assert_eq!(a.refreshed_by, "priya-shah");
}

// TW-SY-17 step 4: a dashboard removed from the folder, unchanged here, is removed here.
#[tokio::test]
async fn a_dashboard_removed_by_a_colleague_is_removed_here() {
    let (asha, priya, pws) = two().await;
    let ad = keep_here(
        &asha.journal,
        asha.ws,
        DashboardSource::Conversation,
        vec![],
        "2026-12-12T14:05:00.000Z",
    )
    .await;
    share(&asha, asha.ws).await;
    get(&priya, pws).await;
    held(&priya.journal, pws).await;

    asha.journal.remove_dashboard(ad).await.unwrap();
    share(&asha, asha.ws).await;
    assert!(dashboard_files(&asha).is_empty(), "the file is deleted");
    get(&priya, pws).await;
    assert!(priya
        .journal
        .list_dashboards(pws, None)
        .await
        .unwrap()
        .items
        .is_empty());
}

// Scenario: Edge case — the colleague removed a dashboard changed here (TW-SY-20)
#[tokio::test]
async fn edge_case_the_colleague_removed_a_dashboard_changed_here() {
    let (asha, priya, pws) = two().await;
    let ad = keep_here(
        &asha.journal,
        asha.ws,
        DashboardSource::Conversation,
        vec![],
        "2026-12-12T14:05:00.000Z",
    )
    .await;
    share(&asha, asha.ws).await;
    get(&priya, pws).await;
    let (pd, _) = held(&priya.journal, pws).await;

    asha.journal.remove_dashboard(ad).await.unwrap();
    share(&asha, asha.ws).await;
    refresh_here(
        &priya.journal,
        pws,
        pd,
        "2026-12-12T15:20:00.000Z",
        "Priya's",
    )
    .await;
    get(&priya, pws).await;

    assert_eq!(
        supplier(&held(&priya.journal, pws).await.1),
        "Priya's",
        "B keeps it"
    );
    let rows = replaced_rows(&priya, pws).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].1, "dashboard_removed");
    assert_eq!(rows[0].2, "Supplier spend");
}

// Scenario: Happy path — the card says the numbers are shared (TW-SY-18)
#[tokio::test]
async fn happy_path_the_card_says_the_numbers_are_shared() {
    let (asha, _, _) = shared().await;
    let b = asha.service.bound(asha.ws).await.unwrap();
    let card = crate::text::sync_card("Q3 supplier review", &b, None);
    assert!(card
        .changes
        .contains("The numbers on its dashboards are shared with your team."));
    assert!(card.changes.contains(
        "knowledge, architecture, agents, workflows, dashboards, copied documents and results to the team folder"
    ));
}

// TW-SY-16 step 5: the commit message counts dashboards.
#[tokio::test]
async fn the_commit_message_counts_dashboards() {
    let (asha, _, _) = shared().await;
    keep_here(
        &asha.journal,
        asha.ws,
        DashboardSource::Conversation,
        vec![],
        "2026-12-12T14:05:00.000Z",
    )
    .await;
    {
        let guard = asha.service.workspace_lock(asha.ws);
        let _held = guard.lock().await;
        asha.service.sync_share(asha.ws).await.unwrap();
    }
    let p = asha.push.last();
    let repo = git2::Repository::open_bare(&p.clone_path).unwrap();
    let commit = repo
        .find_commit(git2::Oid::from_str(&p.commit).unwrap())
        .unwrap();
    assert!(commit.message().unwrap().contains("1 dashboard"));
}

// TW-SY-19: leaving deletes the dashboard rows; the dashboards stay here as the person's own.
#[tokio::test]
async fn leaving_deletes_the_dashboard_rows_and_keeps_the_dashboards() {
    let (asha, _, _) = shared().await;
    keep_here(
        &asha.journal,
        asha.ws,
        DashboardSource::Conversation,
        vec![],
        "2026-12-12T14:05:00.000Z",
    )
    .await;
    share(&asha, asha.ws).await;
    asha.service.leave_workspace(asha.ws).await.unwrap();
    let pool = asha.service.pool().unwrap().clone();
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM team_workspace_dashboards WHERE workspace_id = ?1",
    )
    .bind(asha.ws.to_string())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(n, 0);
    held(&asha.journal, asha.ws).await;
}

// SA-TEAM-SY-04 as amended: `dashboard_changed` is a change of its team workspace.
#[test]
fn dashboard_changed_is_a_change_of_its_workspace() {
    let ws = WorkspaceId::new();
    let event = ordin_journal::JournalEvent {
        backend: uuid::Uuid::now_v7(),
        seq: 1,
        kind: "dashboard_changed".to_owned(),
        data: serde_json::json!({ "workspace_id": ws, "dashboard_id": DashboardId(uuid::Uuid::now_v7()) }),
        at: Timestamp::now(),
    };
    assert!(matches!(
        crate::sink::sync_event(&event),
        Some(crate::team_sync::SyncEvent::Dashboard(w)) if w == ws
    ));
}

// The dashboard file names are recognised (TW-SY-16 Shared Context).
#[test]
fn the_dashboard_path_is_recognised() {
    let key = "0192b000-0000-7000-8000-000000000001";
    assert_eq!(
        files::classify(&files::dashboard_path(key)),
        Some(files::PathKind::Dashboard { key: key.into() })
    );
    assert_eq!(files::classify("dashboards/short.json"), None);
}

// TW-SY-16: a Journal failure reading the dashboards leaves them out; the rest of the share goes.
#[tokio::test]
async fn a_journal_failure_leaves_the_dashboards_out_of_the_share() {
    let (asha, _, _) = shared().await;
    keep_here(
        &asha.journal,
        asha.ws,
        DashboardSource::Conversation,
        vec![],
        "2026-12-12T14:05:00.000Z",
    )
    .await;
    asha.workflows.save(asha.ws, "Clause check", "v1");
    *asha.dashboards.fail_list.lock().unwrap() = Some("JRNL_DATASTORE_UNAVAILABLE");
    share(&asha, asha.ws).await;
    assert!(dashboard_files(&asha).is_empty());
    assert!(asha
        .host
        .files()
        .keys()
        .any(|k| k.starts_with("workflows/")));
}
