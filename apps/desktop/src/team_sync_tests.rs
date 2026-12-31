//! The desktop program's part of a team workspace that stays in step by itself (OrdinDesktop.md
//! DSK-TW-SY-1 to DSK-TW-SY-3; HomeAndSearch.md HS-TW-SY-1; OrdinHost.md OH-TW-SY-1), over the real
//! modules.

use std::time::{Duration, Instant};

use ordin_service_api::{command, dispatch, ServiceError};
use ordin_team_knowledge::{
    TeamKnowledgeStatus, TeamSyncState, TeamSyncStatus, TeamWorkflows, TeamWorkspaceState,
    TeamWorkspaceStatus,
};
use ordin_types::time::Timestamp;
use ordin_types::wire::WorkflowFile;
use ordin_types::{SourceLinkId, WorkspaceId};
use serde_json::{json, Value};

use crate::core::{construct, Core, QuitReason, QUIT_SHARE_BOUND};
use crate::hosts_home::team_sign_in_item;
use crate::hosts_team::DesktopTeamWorkflows;
use crate::test_support::TempDir;
use crate::wiring::ModuleRunner;
use crate::wiring_tests::{context, inputs, wire_all};

async fn call(
    api: &std::sync::Arc<crate::service_api::DesktopServiceApi>,
    name: &'static str,
    input: Value,
) -> Result<Value, ServiceError> {
    dispatch(&**api, &context(), command(name).expect("row"), input).await
}

// Behavioural check (plan 42 Phase 7): the five commands of SVC-TW-SY-1 are answered by the Team
// Knowledge Service, and none reaches `INTERNAL` or `SVC_NOT_IN_THIS_VERSION`.
// spec: ordin-desktop/components/OrdinDesktop#DSK-TW-SY-3
#[tokio::test]
async fn the_five_sync_commands_are_answered_by_the_service() {
    let dir = TempDir::new("team-sync-commands");
    let runner = wire_all(&dir).await;
    let api = runner.modules.service_api.clone().expect("row 3.48");
    let workspace = call(&api, "workspaces.create", json!({ "name": "Northwind" }))
        .await
        .expect("created");
    let ws = workspace["id"].clone();
    let link = serde_json::to_value(SourceLinkId::new()).expect("an id");
    for (name, input) in [
        ("team_knowledge.sync_now", json!({ "ws": ws })),
        ("team_knowledge.pause_sync", json!({ "ws": ws })),
        ("team_knowledge.resume_sync", json!({ "ws": ws })),
        ("team_knowledge.keep_in_step", json!({ "ws": ws })),
        (
            "team_knowledge.copy_folder",
            json!({ "ws": ws, "source_link_id": link, "copy": true }),
        ),
    ] {
        // Northwind is not a team workspace: the service refuses with its own code.
        let error = call(&api, name, input).await.expect_err(name);
        assert_ne!(error.code, "INTERNAL", "{name}");
        assert_ne!(error.code, "SVC_NOT_IN_THIS_VERSION", "{name}");
        assert!(error.code.starts_with("TEAM_"), "{name}: {}", error.code);
    }
}

/// A format 3 file as OrdinHost.md step 25 writes it, in JSON (which YAML 1.2 reads as a flow
/// mapping): one agent, one step.
fn clause_check() -> String {
    json!({
        "format": 3,
        "name": "Clause check",
        "purpose": "Check a contract's clauses.",
        "inputs": [],
        "agents": [{
            "key": "analyst",
            "repository": { "address": "https://example.org/agents" },
            "id": "urn:ordin:workspace-profile:analyst",
            "version": "^1.0.0",
            "name": "Analyst",
            "role": "Reads contracts"
        }],
        "steps": [{
            "kind": "agent",
            "position": "1",
            "agent": "analyst",
            "line": "Check the clauses.",
            "uses": [],
            "asks_first": false,
            "ordin_checks": false
        }],
        "limits": {
            "max_rounds": 10,
            "wall_clock_minutes": 30,
            "agents_at_once": 2,
            "failure_repeat_limit": 3,
            "external_action_agents": []
        },
        "origin": "Drafted by Ordin",
        "commit_when_finishes": false
    })
    .to_string()
}

// Gherkin: Happy path — a colleague's workflow becomes a new workflow (DSK-TW-SY-1).
// spec: ordin-desktop/components/OrdinDesktop#DSK-TW-SY-1
// spec: ordin-desktop/components/OrdinHost#OH-TW-SY-1
#[tokio::test]
async fn a_colleagues_workflow_becomes_a_new_workflow_then_a_new_version() {
    let dir = TempDir::new("team-sync-workflows");
    let runner = wire_all(&dir).await;
    let api = runner.modules.service_api.clone().expect("row 3.48");
    let workspace = call(&api, "workspaces.create", json!({ "name": "Northwind" }))
        .await
        .expect("created");
    let ws: WorkspaceId = serde_json::from_value(workspace["id"].clone()).expect("an id");
    let workflows = DesktopTeamWorkflows {
        host: runner.modules.ordin_host.clone().expect("row 3.41"),
    };
    // JSON is YAML 1.2: the restricted reader takes it as a flow mapping.
    let yaml = clause_check();
    // The file is a WorkflowFile as the program reads it.
    serde_json::from_str::<WorkflowFile>(&yaml).expect("a format 3 file");
    let (id, version) = workflows
        .take(ws, None, yaml.clone(), "From your team: ana".to_owned())
        .await
        .expect("taken");
    assert_eq!(version, 1);
    let listed = workflows.list(ws).await.expect("listed");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].workflow_id, id);
    assert_eq!(listed[0].name, "Clause check");
    assert_eq!(listed[0].latest_version, 1);
    let exported = workflows.export(id, 1).await.expect("exported");
    assert!(exported.contains("Clause check"));
    // A colleague's later file goes to `workflows.save` on the latest version (no OH_STALE_VERSION);
    // every check of step 26 applies unchanged (OH-TW-SY-1), so with its agent not in this
    // workspace the Save check refuses it and no version is added.
    let refused = workflows
        .take(ws, Some(id), yaml, "From your team: ana".to_owned())
        .await
        .expect_err("the agent is not here");
    assert_eq!(refused.code, "OH_CHECK_FAILED");
    assert_eq!(
        workflows.list(ws).await.expect("listed")[0].latest_version,
        1
    );
    workflows.remove(id).await.expect("removed");
    assert!(workflows.list(ws).await.expect("listed").is_empty());
}

// DSK-TW-SY-1: a team folder's file is read as step 26.2 reads it; only format 3 is taken.
#[tokio::test]
async fn a_team_file_of_another_format_or_shape_is_refused() {
    let dir = TempDir::new("team-sync-formats");
    let runner = wire_all(&dir).await;
    let workflows = DesktopTeamWorkflows {
        host: runner.modules.ordin_host.clone().expect("row 3.41"),
    };
    let ws = WorkspaceId::new();
    for (yaml, code) in [
        ("format: 4\nname: Later\n", "WFF_FORMAT_NEWER"),
        ("format: 2\nname: Older\n", "WFF_FORMAT_UNSUPPORTED"),
        ("name: No format\n", "WFF_FORMAT_UNSUPPORTED"),
        ("format: 3\nname: [not, a, file]\n", "WFF_FILE_MALFORMED"),
        ("- a list\n", "WFF_FILE_MALFORMED"),
        ("a: &x 1\nb: *x\n", "WFF_FILE_MALFORMED"),
    ] {
        let error = workflows
            .take(ws, None, yaml.to_owned(), "From your team: ana".to_owned())
            .await
            .expect_err(yaml);
        assert_eq!(error.code, code, "{yaml}");
        assert!(!error.retryable);
    }
}

fn team_status(state: TeamSyncState, checked: Option<Timestamp>) -> TeamKnowledgeStatus {
    TeamKnowledgeStatus {
        workspace_id: WorkspaceId::new(),
        binding: None,
        header_line: None,
        available: None,
        to_share: None,
        held_for_check: 0,
        waiting_for_review: None,
        problems: vec![],
        share_unavailable: None,
        last_checked_at: checked,
        folder_large: false,
        busy: None,
        last_get: None,
        last_share: None,
        last_error: None,
        team_workspace: Some(TeamWorkspaceStatus {
            state: TeamWorkspaceState::Team,
            places: vec![],
            agents_not_here: vec![],
            results: "Results".to_owned(),
            results_here_only: false,
            pending_grants: 0,
            unsent_results: 0,
            activity_waiting: 0,
            sync: TeamSyncStatus {
                state,
                last_synced_at: None,
            },
            folders_offered: vec![],
            documents_folders: vec![],
            folders_copied: vec![],
            register: None,
            register_offered: false,
            register_stopped: false,
        }),
    }
}

// Gherkin: Error — an expired sign-in waits once in Needs you (HS-TW-SY-1), and
// Edge case — the row leaves once signed in (HS-TW-SY-1).
// spec: ordin-desktop/components/HomeAndSearch#HS-TW-SY-1
#[tokio::test]
async fn an_expired_sign_in_waits_once_in_needs_you_and_leaves_when_in_step() {
    let dir = TempDir::new("team-sync-needs-you");
    let runner = wire_all(&dir).await;
    let localisation = runner.modules.localisation.clone().expect("localisation");
    let ws = WorkspaceId::new();
    let checked = Timestamp::now();
    let item = team_sign_in_item(
        ws,
        "W".to_owned(),
        &team_status(TeamSyncState::SignInNeeded, Some(checked)),
        &localisation,
    )
    .expect("one row");
    assert_eq!(item.kind, "team_sync_sign_in");
    assert_eq!(item.workspace_id, Some(ws));
    assert_eq!(item.since, checked);
    // Fluent isolates a placeable with U+2068 … U+2069.
    let title: String = item
        .title
        .chars()
        .filter(|c| !matches!(c, '\u{2068}' | '\u{2069}'))
        .collect();
    assert_eq!(title, "Sign in again so W keeps in step with your team");
    assert!(matches!(
        item.opens,
        ordin_home_search::OpenTarget::Workspace { workspace_id } if workspace_id == ws
    ));
    // Every other state, and a workspace that is not a team workspace, has no row.
    for state in [
        TeamSyncState::InStep,
        TeamSyncState::Syncing,
        TeamSyncState::WaitingForNetwork,
        TeamSyncState::Paused,
        TeamSyncState::PushRefused,
        TeamSyncState::ReadOnly,
        TeamSyncState::NeedsApproval,
    ] {
        assert!(
            team_sign_in_item(ws, "W".to_owned(), &team_status(state, None), &localisation)
                .is_none()
        );
    }
    let mut plain = team_status(TeamSyncState::SignInNeeded, None);
    plain.team_workspace = None;
    assert!(team_sign_in_item(ws, "W".to_owned(), &plain, &localisation).is_none());
}

// DSK-TW-SY-2: quitting shares first, bounded; with no change waiting, quitting stays within the
// smoke test's 3 s (Playbook §7.3).
// spec: ordin-desktop/components/OrdinDesktop#DSK-TW-SY-2
#[tokio::test]
async fn quitting_with_nothing_waiting_stays_within_the_smoke_bound() {
    assert_eq!(QUIT_SHARE_BOUND, Duration::from_secs(10));
    let dir = TempDir::new("team-sync-quit");
    let mut runner = ModuleRunner::new(inputs(&dir));
    construct(&mut runner).await.expect("step 3");
    let core = Core::from_runner(runner).await.expect("step 4");
    let started = Instant::now();
    let summary = core.shutdown(QuitReason::PersonQuit).await;
    assert!(summary.journal_shut_down);
    assert!(started.elapsed() < Duration::from_secs(3));
}

// DSK-TW-SY-5: `TeamDashboards` over the Journal — a dashboard got from the team is kept with its
// team report, listed with it as the newest report, replaced, and removed; a missing one is the
// Journal's own code.
// spec: ordin-desktop/components/OrdinDesktop#DSK-TW-SY-5
#[tokio::test]
async fn team_dashboards_keep_list_and_remove_over_the_journal() {
    use ordin_team_knowledge::{TeamDashboardIn, TeamDashboards};
    use ordin_types::domain::runs::{
        CellValue, ColumnType, DashboardSource, ReportData, ReportSection, ReportSource,
        ReportTableColumn,
    };
    let dir = TempDir::new("team-sync-dashboards");
    let runner = wire_all(&dir).await;
    let journal = runner.modules.journal.clone().expect("row 3.1");
    let dashboards = crate::hosts_team::DesktopTeamDashboards { journal };
    let ws = WorkspaceId::new();
    let as_of: Timestamp =
        serde_json::from_value(json!("2026-12-12T14:05:00.000Z")).expect("a timestamp");
    let report = ordin_journal::TeamReport {
        title: "Supplier spend".to_owned(),
        as_of,
        parts: vec![ReportSection {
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
                run_id: ordin_types::RunId::new(),
            }],
        }],
        refreshed_by: "ana".to_owned(),
    };
    let file = |report| TeamDashboardIn {
        name: "Supplier spend".to_owned(),
        made_by: DashboardSource::Conversation,
        inputs: vec![],
        report,
    };
    let id = dashboards
        .keep(ws, None, file(Some(report.clone())))
        .await
        .expect("kept");
    let listed = dashboards.list(ws).await.expect("listed");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].dashboard_id, id);
    assert_eq!(listed[0].newest.as_ref(), Some(&report));
    assert_eq!(
        dashboards
            .keep(ws, Some(id), file(None))
            .await
            .expect("replaced"),
        id
    );
    assert_eq!(dashboards.list(ws).await.expect("listed")[0].newest, None);
    dashboards.remove(id).await.expect("removed");
    assert!(dashboards.list(ws).await.expect("listed").is_empty());
    let missing = dashboards.remove(id).await.expect_err("gone");
    assert_eq!(missing.code, "JRNL_NOT_FOUND");
}

// DSK-TW-SY-6: `dashboards.newest_report` answers the report JA-TD-3 picks — the team report with
// its login, a report made here with none, no report as null, and a missing dashboard as the
// Journal's own code.
// spec: ordin-desktop/components/OrdinDesktop#DSK-TW-SY-6
#[tokio::test]
async fn newest_report_says_who_refreshed_a_team_report() {
    use ordin_journal::NewDashboard;
    use ordin_team_knowledge::{TeamDashboardIn, TeamDashboards};
    use ordin_types::domain::runs::{
        CellValue, ColumnType, DashboardSource, Report, ReportData, ReportSection, ReportSource,
        ReportTableColumn,
    };
    use ordin_types::{DashboardId, ReportId, RunId};
    let dir = TempDir::new("team-sync-newest-report");
    let runner = wire_all(&dir).await;
    let api = runner.modules.service_api.clone().expect("row 3.48");
    let journal = runner.modules.journal.clone().expect("row 3.1");
    let dashboards = crate::hosts_team::DesktopTeamDashboards {
        journal: journal.clone(),
    };
    let ws = WorkspaceId::new();
    let at = |raw: &str| -> Timestamp { serde_json::from_value(json!(raw)).expect("a timestamp") };
    let part = || ReportSection {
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
    };
    let newest = |id: DashboardId| {
        let api = api.clone();
        async move {
            call(
                &api,
                "dashboards.newest_report",
                json!({ "dashboard_id": id }),
            )
            .await
        }
    };

    // A team report.
    let team = ordin_journal::TeamReport {
        title: "Supplier spend".to_owned(),
        as_of: at("2026-12-12T14:05:00.000Z"),
        parts: vec![part()],
        refreshed_by: "asha-patel".to_owned(),
    };
    let got = dashboards
        .keep(
            ws,
            None,
            TeamDashboardIn {
                name: "Supplier spend".to_owned(),
                made_by: DashboardSource::Conversation,
                inputs: vec![],
                report: Some(team),
            },
        )
        .await
        .expect("kept");
    let answer = newest(got).await.expect("answered");
    assert_eq!(answer["report"]["refreshed_by"], "asha-patel");
    assert_eq!(answer["report"]["as_of"], "2026-12-12T14:05:00.000Z");

    // A report made here.
    let run = RunId::new();
    journal
        .store_report(Report {
            id: ReportId::new(),
            workspace_id: ws,
            run_id: run,
            title: "Spend here".to_owned(),
            as_of: at("2026-12-12T15:00:00.000Z"),
            parts: vec![part()],
        })
        .await
        .expect("stored");
    let here = journal
        .keep_dashboard(NewDashboard {
            workspace_id: ws,
            name: "Spend here".to_owned(),
            made_by: DashboardSource::Conversation,
            inputs: vec![],
            run_id: run,
        })
        .await
        .expect("kept")
        .id;
    let answer = newest(here).await.expect("answered");
    assert_eq!(answer["report"]["title"], "Spend here");
    assert_eq!(answer["report"]["refreshed_by"], Value::Null);

    // None yet.
    let empty = dashboards
        .keep(
            ws,
            None,
            TeamDashboardIn {
                name: "Nothing yet".to_owned(),
                made_by: DashboardSource::Conversation,
                inputs: vec![],
                report: None,
            },
        )
        .await
        .expect("kept");
    assert_eq!(
        newest(empty).await.expect("answered"),
        json!({ "report": null })
    );

    // Not found.
    let error = newest(DashboardId::new()).await.expect_err("gone");
    assert_eq!(error.code, "JRNL_NOT_FOUND");
}
