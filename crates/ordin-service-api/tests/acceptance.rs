//! X2: one test per Gherkin scenario of ServiceApi.md *Acceptance Criteria* and of each amendment,
//! named after the scenario (its exact title in the comment above it). Scenarios about the screens,
//! the Remote API or the Architecture Test are held here to the part this crate decides.

mod support;

use std::time::Duration;

use ordin_service_api::blocks::*;
use ordin_service_api::commands::{OlderSide, ServerView};
use ordin_service_api::*;
use ordin_types::domain::ServerConnectionState;
use ordin_types::prelude::*;
use ordin_types::wire::ContentRef;
use serde_json::{json, Value};
use support::*;

/// 452 rows (451, then setup.choose_harness, SVC-CHO-1); 472 with the twenty `minutes` rows (SVC-MIN-1,
/// SVC-MIN-3).
// 491 with files.create_folder, files.rename, files.move_folder_to_bin,
// files.restore_folder_from_bin and app.pick_files (SVC-FO-1 to SVC-FO-3, DSK-FO-1).
// 492 with files.save_exports (DSK-EXA-1); 493 with workspaces.file_link (SVC-LF-1).
// 498 with the five group commands (SVC-GR-1 to SVC-GR-5); 504 with the six clone commands (SVC-CL-7).
// +3 −1 after ADR-136 (SVC-FBR-1, SVC-FBR-2): undo_change, merge_run, discard_run added; keep_attempt removed.
// +1 after team_knowledge.start_workspace (SVC-TW-ER-1).
// +5 after the five team workspace sync commands (SVC-TW-SY-1).
// +1 after dashboards.newest_report (SVC-TW-SY-5).
// +3 after workspaces.principles, set_principles and set_autonomy (SVC-AU-1).
// +1 after crews.choose_differently (SVC-AU-2).
// +1 after team_knowledge.open_review (SVC-TW-SY-6), -1 when it was retired (SVC-TW-SY-7).
// Two more with team_knowledge.minutes_shared and share_minutes (SVC-TW-SY-9).
// Eight more with `authoring` (the six builder rows, ordin.return_to_ordin and ordin.held_conversation,
// SVC-AB-1, SVC-AB-2, SVC-AB-5).
// Nine with `authoring`: eight (SVC-AB-1, SVC-AB-2, SVC-AB-5) and authoring.save_description (SVC-AB-7).
// Ten with authoring.add_to_my_agents (SVC-AB-8); eleven with authoring.show_run_folder (SVC-AB-10).
// +1 after app.open_link (OrdinDesktop.md DSK-OL-1).
// +8 with the LeanIX group (SVC-LX-1, SVC-LX-2).
// +2 with knowledge.link_targets and knowledge.page_headings (SVC-KOB-1).
// +2 with workspaces.functions and workspaces.set_function (SVC-FN-1, SVC-FN-2).
const ROWS: usize = (if cfg!(feature = "minutes") { 546 } else { 526 })
    + if cfg!(feature = "authoring") { 11 } else { 0 }
    // The register rows (SVC-RG-1) and the remote team modules' rows (SVC-TS-1).
    + if cfg!(feature = "register") { 38 } else { 0 }
    + if cfg!(feature = "team-workspace") { 24 } else { 0 };

fn approval_press() -> Value {
    json!({"card_ref": "q8Zt3VxN0pLk2mRb7sYw1A", "decision": "approve"})
}

fn approval_outcome() -> Value {
    json!({"approval_id": "0192a1c3-9a8b-7c6d-8e5f-4a3b2c1d0e9f", "state": "approved", "decided_on": "Asha's laptop"})
}

// Scenario: Happy path — an approval press is accepted and dispatched
#[tokio::test]
async fn happy_path_an_approval_press_is_accepted_and_dispatched() {
    let api = Mock::answering(approval_outcome());
    let (reply, json) = handle_local(&api, "approval.decide", approval_press()).await;
    assert_eq!(json["kind"], "ok");
    assert_eq!(json["result"]["state"], "approved");
    assert_eq!(json["request_id"], REQUEST);
    assert_eq!(reply.http_status, 200);
    assert_eq!(api.calls(), ["approval_decide"]);
}

// Scenario: Error path — an unknown input field
#[tokio::test]
async fn error_path_an_unknown_input_field() {
    let api = Mock::answering(approval_outcome());
    let mut input = approval_press();
    input["force"] = json!(true);
    let (reply, json) = handle_local(&api, "approval.decide", input).await;
    assert_eq!(json["kind"], "error");
    assert_eq!(json["error"]["code"], "SVC_INPUT_INVALID");
    assert_eq!(reply.http_status, 422);
    assert!(api.calls().is_empty());
}

// Scenario: Error path — a local-only command over the Remote API
#[tokio::test]
async fn error_path_a_local_only_command_over_the_remote_api() {
    let api = Mock::answering(json!({}));
    let body = envelope(
        "servers.connect",
        json!({"kind": "address_and_code", "address": "10.0.0.1:8443", "code": "K7QM-2XPA"}),
    );
    let (reply, json) = handle_with(&api, &body, "servers.connect", paired(), 10).await;
    assert_eq!(json["error"]["code"], "SVC_COMMAND_LOCAL_ONLY");
    assert_eq!(reply.http_status, 404);
}

fn versioned(major: u16, minor: u16) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "api_version": {"major": major, "minor": minor},
        "request_id": REQUEST,
        "command": "approval.decide",
        "backend": BACKEND,
        "input": approval_press(),
    }))
    .unwrap()
}

// Scenario: Error path — a desktop two minor versions ahead
#[tokio::test]
async fn error_path_a_desktop_two_minor_versions_ahead() {
    let api = Mock::answering(approval_outcome());
    let (reply, json) = handle_with(&api, &versioned(1, 2), "approval.decide", paired(), 10).await;
    assert_eq!(json["error"]["code"], "SVC_VERSION_UNSUPPORTED");
    assert_eq!(reply.http_status, 409);
}

// Scenario: Edge case — a desktop one minor version ahead is accepted
#[tokio::test]
async fn edge_case_a_desktop_one_minor_version_ahead_is_accepted() {
    let api = Mock::answering(approval_outcome());
    let (reply, _) = handle_with(&api, &versioned(1, 1), "approval.decide", paired(), 10).await;
    assert_eq!(reply.code, None);
    assert_eq!(api.calls(), ["approval_decide"]);
}

// Scenario: Error path — the path and the envelope disagree
#[test]
fn error_path_the_path_and_the_envelope_disagree() {
    let refusal = accept_with(
        &envelope("approval.decide", approval_press()),
        "runs.stop",
        paired(),
    )
    .unwrap_err();
    assert_eq!(refusal.code, "SVC_COMMAND_UNKNOWN");
}

// Scenario: Error path — a stuck module
#[tokio::test(start_paused = true)]
async fn error_path_a_stuck_module() {
    let api = Mock::new(|_, _| Box::pin(futures::future::pending()));
    let started = tokio::time::Instant::now();
    let (reply, json) = handle_local(&api, "approval.decide", approval_press()).await;
    assert!(started.elapsed() >= Duration::from_secs(10));
    assert_eq!(json["error"]["code"], "SVC_DEADLINE");
    assert_eq!(json["error"]["action"], "try_again");
    assert_eq!(reply.http_status, 503);
}

// Scenario: Error path — a panicking module
#[tokio::test]
async fn error_path_a_panicking_module() {
    let api = Mock::new(|_, _| Box::pin(async { panic!("a module defect") }));
    let (reply, json) = handle_local(&api, "approval.decide", approval_press()).await;
    assert_eq!(json["error"]["code"], "SVC_INTERNAL");
    assert!(json["error"]["action"].is_null());
    assert_eq!(reply.http_status, 500);
    // The process keeps running: the same handler answers the next call.
    let api = Mock::answering(approval_outcome());
    let (_, json) = handle_local(&api, "approval.decide", approval_press()).await;
    assert_eq!(json["kind"], "ok");
}

fn progress_data() -> Value {
    json!({"run_id":"0192a1c2-3344-7556-8677-8899aabbccdd","progress":{"line":"Read supplier quotes","count":{"done":12,"total":40}}})
}

// Scenario: Happy path — a journal record becomes an event
#[test]
fn happy_path_a_journal_record_becomes_an_event() {
    let at =
        Timestamp(ordin_types::time::parse_rfc3339_ms_utc("2026-01-10T09:41:07.312Z").unwrap());
    let envelope =
        EventEnvelope::new(backend(), 48213, at, "run_progress", progress_data()).unwrap();
    let json: Value = serde_json::to_value(&envelope).unwrap();
    assert_eq!(json["kind"], "run_progress");
    assert_eq!(json["seq"], 48213);
    assert_eq!(
        serde_json::to_string(&envelope).unwrap(),
        r#"{"api_version":{"major":1,"minor":0},"backend":"0192a1b4-5c6d-7e8f-9a0b-1c2d3e4f5a6b","seq":48213,"at":"2026-01-10T09:41:07.312Z","kind":"run_progress","run_id":"0192a1c2-3344-7556-8677-8899aabbccdd","progress":{"line":"Read supplier quotes","count":{"done":12,"total":40}}}"#
    );
}

// Scenario: Error path — a progress count above its total
#[test]
fn error_path_a_progress_count_above_its_total() {
    let mut data = progress_data();
    data["progress"]["count"] = json!({"done": 41, "total": 40});
    let error = ServiceEvent::from_journal("run_progress", data).unwrap_err();
    assert_eq!(error.code, "SVC_EVENT_INVALID");
}

// Scenario: Edge case — a large block is sent as a reference
#[test]
fn edge_case_a_large_block_is_sent_as_a_reference() {
    let workspace_id = WorkspaceId::new();
    let block_id = BlockId::new();
    let text = "x".repeat(300 * 1024);
    let data = json!({
        "workspace_id": workspace_id,
        "block_id": block_id,
        "block": {"kind": "message", "text": text, "attachments": []},
    });
    let envelope = EventEnvelope::new(backend(), 7, Timestamp::now(), "block_shown", data).unwrap();
    let frame = encode_for_transport(&envelope).unwrap();
    assert_eq!(frame.kind, EventKind::BlockAvailable);
    assert_eq!(frame.seq, 7);
    let json: Value = serde_json::from_str(&frame.json).unwrap();
    assert_eq!(json["kind"], "block_available");
    assert_eq!(json["workspace_id"], workspace_id.to_string());
    assert_eq!(json["block_id"], block_id.to_string());
    assert_eq!(json["seq"], 7);
}

/// A resolver that finds everything unless told otherwise.
pub struct Resolver {
    pub found: bool,
    pub agent: Option<String>,
    pub verbs: Vec<String>,
    pub plan: PlanState,
    pub other_workspace_link: Option<SlackLinkId>,
}

impl Default for Resolver {
    fn default() -> Self {
        Resolver {
            found: true,
            agent: Some("Supplier analyst".to_owned()),
            verbs: vec!["Approve".to_owned(), "Send".to_owned()],
            plan: PlanState {
                versions: 1,
                current_len: 3,
            },
            other_workspace_link: None,
        }
    }
}

#[async_trait::async_trait]
impl RefResolver for Resolver {
    async fn content(&self, _: WorkspaceId, _: &ContentRef) -> bool {
        self.found
    }
    async fn email_message(&self, _: WorkspaceId, _: EmailLinkId, _: &str) -> bool {
        self.found
    }
    async fn entity(&self, _: WorkspaceId, entity: EntityRef) -> bool {
        match (entity, self.other_workspace_link) {
            (EntityRef::SlackLink(id), Some(other)) if id == other => false,
            _ => self.found,
        }
    }
    async fn run_agent_name(&self, _: RunId) -> Option<String> {
        self.agent.clone()
    }
    async fn plan_state(&self, _: RunId) -> PlanState {
        self.plan
    }
    fn approval_verbs(&self) -> &[String] {
        &self.verbs
    }
}

fn ctx() -> BlockCheckContext {
    BlockCheckContext {
        workspace_id: WorkspaceId::new(),
        run_id: None,
        now: Timestamp::now(),
    }
}

/// The 2C table example.
fn table_example() -> Value {
    json!({"kind":"table","title":"Q3 rates by supplier","columns":[{"name":"Supplier","type":"text"},{"name":"Rate","type":"money","currency":"GBP"},{"name":"Change","type":"percentage"}],"rows":[["Kestrel",412.5,0.08],["Acme",398.0,-0.02]],"source":{"kind":"documents","documents":[{"item":{"kind":"place_file","place_id":"0192a0f2-2222-7333-8444-555566667777","relative_path":"Q3/rates.xlsx"},"version":"7"}]}})
}

// Scenario: Happy path — a table block passes the check
#[tokio::test]
async fn happy_path_a_table_block_passes_the_check() {
    let raw = table_example();
    let block = check_block(&raw, &ctx(), &Resolver::default())
        .await
        .unwrap();
    assert!(matches!(block, Block::Table(_)));
    assert_eq!(serde_json::to_value(&block).unwrap(), raw);
}

fn pie(series: Value) -> Value {
    json!({"kind":"chart","title":"Spend by supplier","chart":"pie","columns":[{"name":"Supplier","type":"text"},{"name":"Q2","type":"money","currency":"GBP"},{"name":"Q3","type":"money","currency":"GBP"}],"rows":[["Kestrel",382000,412000],["Acme",401000,398000]],"x":"Supplier","series":series,"source":{"kind":"company_system","system":"Finance ledger","read_at":"2026-01-10T15:20:00.000Z"}})
}

// Scenario: Error path — a pie chart with two series
#[tokio::test]
async fn error_path_a_pie_chart_with_two_series() {
    let rejections = check_block(&pie(json!(["Q2", "Q3"])), &ctx(), &Resolver::default())
        .await
        .unwrap_err();
    assert_eq!(rejections.len(), 1, "{rejections:?}");
    assert_eq!(rejections[0].code, "BLOCK_CHART_PIE_INVALID");
    assert_eq!(rejections[0].at, "/series");
    assert!(
        check_block(&pie(json!(["Q2"])), &ctx(), &Resolver::default())
            .await
            .is_ok()
    );
}

// Scenario: Error path — a link given as a URL
#[tokio::test]
async fn error_path_a_link_given_as_a_url() {
    let raw =
        json!({"kind": "message", "text": "Here", "attachments": ["https://example.com/a.pdf"]});
    let rejections = check_block(&raw, &ctx(), &Resolver::default())
        .await
        .unwrap_err();
    assert_eq!(rejections[0].code, "BLOCK_LINK_NOT_ALLOWED");
    assert_eq!(rejections[0].at, "/attachments/0");
}

fn table_part(heading: &str, with_source: bool) -> Value {
    let mut content = table_example();
    if !with_source {
        content.as_object_mut().unwrap().remove("source");
    }
    json!({"heading": heading, "content": content})
}

// Scenario: Edge case — a report keeps its good parts
#[tokio::test]
async fn edge_case_a_report_keeps_its_good_parts() {
    let raw = json!({
        "kind": "report",
        "title": "Q3 supplier rates",
        "as_of": "2026-01-10T15:20:00.000Z",
        "parts": [table_part("One", true), table_part("Two", false), table_part("Three", true)],
    });
    let checked = check_report_tool(&raw, &ctx(), &Resolver::default())
        .await
        .unwrap();
    let ReportToolArgs::Report(report) = checked.block else {
        panic!("a report");
    };
    let headings: Vec<&str> = report.parts.iter().map(|p| p.heading.as_str()).collect();
    assert_eq!(headings, ["One", "Three"]);
    assert_eq!(checked.dropped_parts.len(), 1);
    assert_eq!(checked.dropped_parts[0].code, "BLOCK_SOURCE_MISSING");
    assert_eq!(checked.dropped_parts[0].at, "/parts/1/content/source");
}

// Scenario: Error path — a form that approves
#[tokio::test]
async fn error_path_a_form_that_approves() {
    let raw = json!({"kind":"form","title":"Compare quotes","verb":"Approve","target":{"kind":"agent_instance","agent_instance_id":"0192a0f9-aaaa-7bbb-8ccc-ddddeeeeffff"},"command":"compare-quotes","fields":[{"name":"arguments","label":"Quotes to compare","required":true,"input":"text","value":"Kestrel, Acme and Northwind Q3","placeholder":null,"filled_by_ordin":true}]});
    let rejections = check_block(&raw, &ctx(), &Resolver::default())
        .await
        .unwrap_err();
    assert_eq!(rejections.len(), 1, "{rejections:?}");
    assert_eq!(rejections[0].code, "BLOCK_FORM_INVALID");
    assert_eq!(rejections[0].at, "/verb");
}

// Scenario: Happy path — the merged catalogue
#[test]
fn happy_path_the_merged_catalogue() {
    // Amended for ADR-110 to ADR-114: 400 rows after ADR-114; 417 after plan 05 Phase 9 removed three; 415 after FU-019 removed two more; 416 after ordin.delete_conversation; 422 after ADR-118 and ADR-120 (SVC-TR-3); 423 after runs.start_task (SVC-TF-1); 433 after the ten team workspace commands (SVC-TW-1); 434 after team_knowledge.results_choices (SVC-TW-1, amended January 2026 by the user's decision); 435 after diagnostics.clear_logs (SVC-LOG-1); 436 after app.open_web_page (SVC-WEB-1); 438 after memory.thing_topics and memory.set_thing_topic (SVC-TOP-1); 439 after identity.save_github_token (SVC-GH-PAT-1); 440 after agents.installed_file (SM-NS-11); 442 after app.agent_settings and app.change_agent_setting (SVC-AGM-1); 444 after dashboards.export and dashboards.add_to_presentation (SVC-DBX-1); 448 after app.ssh_keys, app.create_ssh_key, app.choose_ssh_key and app.check_ssh_key (SVC-SSH-1); 449 after knowledge.export (SVC-KEX-1); 451 after confluence.connect_token and confluence.connect_with_jira (SVC-CONF-TOKEN-1); 452 after setup.choose_harness (SVC-CHO-1); 459 after files.move and files.show_in_folder (FileService.md FS-MV, OrdinDesktop.md DSK-SIF-1); 461 after memory.merge_stance and memory.stances_not_alike (SVC-ST-1); 463 after files.run_changes and runs.undo_changes (FileService.md FS-UR-8, OrdinHost.md OH-UR-3); 464 after confluence.replace_token (SVC-CONF-TOKEN-2); one more after files.save_exports (OrdinDesktop.md DSK-EXA-1).
    assert_eq!(CATALOGUE.len(), ROWS);
    let mut names: Vec<&str> = CATALOGUE.iter().map(|m| m.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), ROWS);
    for name in [
        "ordin.send_message",
        "catalogue.search",
        "identity.sign_in",
        "app.quit",
        "app.pick_folder",
        "checker.check_installed",
        "checker.check_library_item",
        "checker.report",
    ] {
        assert!(command(name).is_some(), "{name}");
    }
    let set = command("projects.set_check_commands").unwrap();
    assert_eq!((set.scope, set.effect), (Scope::Any, Effect::Change));
    for gone in ["conversation.send", "signins.list", "agents.library"] {
        assert!(command(gone).is_none(), "{gone}");
    }
}

// Scenario: Edge case — sign_in_changed carries credential_kind
#[test]
fn edge_case_sign_in_changed_carries_credential_kind() {
    let data = json!({"credential_id":"0192a1d0-2222-7333-8444-555566667777","credential_kind":"github","state":"signed_in"});
    let event = ServiceEvent::from_journal("sign_in_changed", data).unwrap();
    let ServiceEvent::SignInChanged {
        credential_kind, ..
    } = &event
    else {
        panic!("sign_in_changed");
    };
    assert_eq!(
        *credential_kind,
        ordin_types::domain::CredentialKind::Github
    );
    let envelope = EventEnvelope {
        api_version: ServiceApiVersion::CURRENT,
        backend: backend(),
        seq: 1,
        at: Timestamp::now(),
        event,
    };
    let json = serde_json::to_string(&envelope).unwrap();
    assert_eq!(json.matches("\"kind\"").count(), 1);
    assert!(json.contains("\"kind\":\"sign_in_changed\""));
}

// Scenario: Error path — a code command over the Remote API
#[tokio::test]
async fn error_path_a_code_command_over_the_remote_api() {
    let api = Mock::answering(json!({}));
    let body = envelope(
        "projects.terminal_open",
        json!({"project_id": "0192a1d0-2222-7333-8444-555566667777", "cols": 80, "rows": 24}),
    );
    let (reply, json) = handle_with(&api, &body, "projects.terminal_open", paired(), 10).await;
    assert_eq!(json["error"]["code"], "SVC_COMMAND_LOCAL_ONLY");
    assert_eq!(reply.http_status, 404);
}

// Scenario: Happy path — app.quit from the screens
#[tokio::test]
async fn happy_path_app_quit_from_the_screens() {
    let api = Mock::answering(json!({"stopping_sessions": 2}));
    let (_, json) = handle_local(&api, "app.quit", json!({})).await;
    assert_eq!(json["kind"], "ok");
    assert_eq!(json["result"], json!({"stopping_sessions": 2}));
}

// Scenario: Edge case — a server refused for its version names the older side
#[test]
fn edge_case_a_server_refused_for_its_version_names_the_older_side() {
    let mut view = ServerView {
        server_connection_id: ServerConnectionId::new(),
        display_name: "Northwind server".to_owned(),
        state: ServerConnectionState::RefusedForVersion,
        as_of: None,
        backend: None,
        older_side: Some(OlderSide::Server),
        address: "10.20.4.17:8443".to_owned(),
    };
    let json = serde_json::to_value(&view).unwrap();
    assert_eq!(json["older_side"], "server");
    // SVC-SRV-1: the address is always carried.
    assert_eq!(json["address"], "10.20.4.17:8443");
    view.state = ServerConnectionState::Connected;
    view.older_side = None;
    let json = serde_json::to_value(&view).unwrap();
    assert!(json.get("older_side").is_none());
}

// Scenario: Happy path — an error reply carries its Diagnostics reference
#[tokio::test]
async fn happy_path_an_error_reply_carries_its_diagnostics_reference() {
    let api = Mock::new(|_, _| {
        Box::pin(async {
            let mut error = module_error("APPR_CARD_ALREADY_DECIDED");
            error.reference = Some(Box::new("r-81".to_owned()));
            Err(error)
        })
    });
    let (_, json) = handle_local(&api, "approval.decide", approval_press()).await;
    assert_eq!(json["error"]["code"], "APPR_CARD_ALREADY_DECIDED");
    assert_eq!(json["error"]["reference"], "r-81");
}

// Scenario: Happy path — a large text save is accepted
#[test]
fn happy_path_a_large_text_save_is_accepted() {
    let input = json!({
        "place_id": "0192a0f2-2222-7333-8444-555566667777",
        "path": "Q3/notes.md",
        "text": "x".repeat(6 * 1024 * 1024),
    });
    let outcome = accept_local("files.save_edit", input);
    assert!(
        !matches!(&outcome, Err(r) if r.code == "SVC_BODY_TOO_LARGE"),
        "{outcome:?}"
    );
}

// Scenario: Happy path — the injected block check equals the free function
#[tokio::test]
async fn happy_path_the_injected_block_check_equals_the_free_function() {
    let raw = table_example();
    let resolver = Resolver::default();
    let context = ctx();
    let injected: &dyn BlockCatalogueCheck = &StandardBlockCheck;
    let a = injected
        .check_block(&raw, &context, &resolver)
        .await
        .unwrap();
    let b = check_block(&raw, &context, &resolver).await.unwrap();
    assert_eq!(
        serde_json::to_value(a).unwrap(),
        serde_json::to_value(b).unwrap()
    );
    let report = json!({"kind": "report", "title": "T", "as_of": "2026-01-10T15:20:00.000Z", "parts": [table_part("One", true)]});
    let a = injected
        .check_report_tool(&report, &context, &resolver)
        .await
        .unwrap();
    let b = check_report_tool(&report, &context, &resolver)
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(a.block).unwrap(),
        serde_json::to_value(b.block).unwrap()
    );
    let plan = json!({"action": "mark", "position": 2, "mark": "now"});
    let run = RunId::new();
    let a = injected
        .check_plan_tool(&plan, run, &resolver)
        .await
        .unwrap();
    let b = check_plan_tool(&plan, run, &resolver).await.unwrap();
    assert_eq!(
        serde_json::to_value(a).unwrap(),
        serde_json::to_value(b).unwrap()
    );
}

// Scenario: Happy path — locale_changed carries the owner's payload
#[test]
fn happy_path_locale_changed_carries_the_owners_payload() {
    let data = json!({"active":{"locale":"fr-FR","source":"person","direction":"ltr","fallback_chain":["fr-FR","en-GB"]}});
    let event = ServiceEvent::from_journal("locale_changed", data.clone()).unwrap();
    let ServiceEvent::LocaleChanged { active } = &event else {
        panic!("locale_changed");
    };
    assert_eq!(active.locale, "fr-FR");
    assert_eq!(event.to_journal_data(), data);
}

fn decide_card_input() -> Value {
    json!({
        "server_or_agent": "0192a1d0-2222-7333-8444-555566667777",
        "approval_id": "0192a1c3-9a8b-7c6d-8e5f-4a3b2c1d0e9f",
        "decision": "approve",
    })
}

// Scenario: Happy path — pressing a hosted agent's approver card (SA-CLOSE-05)
#[tokio::test]
async fn happy_path_pressing_a_hosted_agents_approver_card() {
    let api = Mock::new(|method, input| {
        Box::pin(async move {
            assert_eq!(method, "hosted_decide_card");
            assert_eq!(input["decision"], "approve");
            assert!(input.get("note").is_none_or(Value::is_null));
            Ok(json!({"state": "approved"}))
        })
    });
    let (_, json) = handle_local(&api, "hosted.decide_card", decide_card_input()).await;
    assert_eq!(json["result"], json!({"state": "approved"}));
}

// Scenario: Error path — hosted.decide_card from a paired desktop
#[test]
fn error_path_hosted_decide_card_from_a_paired_desktop() {
    let body = envelope("hosted.decide_card", decide_card_input());
    let refusal = accept_with(&body, "hosted.decide_card", paired()).unwrap_err();
    assert_eq!(refusal.code, "SVC_COMMAND_LOCAL_ONLY");
}

// Scenario: Error path — the card was already decided by another approver
#[tokio::test]
async fn error_path_the_card_was_already_decided_by_another_approver() {
    let api = Mock::new(|_, _| Box::pin(async { Err(module_error("HAA_CARD_DECIDED")) }));
    let (_, json) = handle_local(&api, "hosted.decide_card", decide_card_input()).await;
    assert_eq!(json["error"]["code"], "HAA_CARD_DECIDED");
}

// Scenario: Error path — the generated TypeScript is stale
#[test]
fn error_path_the_generated_typescript_is_stale() {
    let dir = std::env::temp_dir().join(format!("ordin-svc-gen-{}", std::process::id()));
    let bin = env!("CARGO_BIN_EXE_ordin-service-api-gen");
    let status = std::process::Command::new(bin)
        .args(["write"])
        .arg(&dir)
        .status()
        .unwrap();
    assert!(status.success());
    let ok = std::process::Command::new(bin)
        .args(["check"])
        .arg(&dir)
        .output()
        .unwrap();
    assert!(ok.status.success());
    // A field added to RunView without regenerating leaves the committed file behind.
    let types = dir.join("src/lib/service-api/types.gen.ts");
    let text = std::fs::read_to_string(&types).unwrap();
    std::fs::write(
        &types,
        text.replacen(
            "export interface RunView {",
            "export interface RunView {\n  added?: string;",
            1,
        ),
    )
    .unwrap();
    let stale = std::process::Command::new(bin)
        .args(["check"])
        .arg(&dir)
        .output()
        .unwrap();
    assert_eq!(stale.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&stale.stdout),
        "service-api types are stale: types.gen.ts\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// WIRE-TF-1 and WIRE-TF-2: a task form's agent is its target's; a documents field holds files only.
// spec: ordin-desktop/phase-2c-shared-types-wire#WIRE-TF-1
// spec: ordin-desktop/phase-2c-shared-types-wire#WIRE-TF-2
#[tokio::test]
async fn edge_a_task_form_block_is_checked() {
    let agent = "0192a0f9-aaaa-7bbb-8ccc-ddddeeeeffff";
    let other_agent = "0192a0f9-aaaa-7bbb-8ccc-ddddeeee0000";
    let form = |task_agent: &str, docs: Value| json!({"kind":"form","title":"Draft a document","verb":"Draft a document","target":{"kind":"agent_instance","agent_instance_id":agent},"command":"/draft-document","task":{"agent_instance_id":task_agent,"command_id":"urn:ordin:default:commands:documents:draft-document"},"fields":[{"name":"sources","label":"Documents to build on","required":false,"input":"documents","value":docs,"filled_by_ordin":false}]});
    let ok = check_block(&form(agent, json!([])), &ctx(), &Resolver::default()).await;
    assert!(ok.is_ok(), "{ok:?}");
    let mismatch = check_block(&form(other_agent, json!([])), &ctx(), &Resolver::default())
        .await
        .unwrap_err();
    assert!(mismatch
        .iter()
        .any(|r| r.code == "BLOCK_FORM_INVALID" && r.at.ends_with("/task/agent_instance_id")));
    let artefact =
        json!([{ "kind": "artefact", "artefact_id": "0192a0f2-2222-7333-8444-555566667777" }]);
    let not_a_file = check_block(&form(agent, artefact), &ctx(), &Resolver::default())
        .await
        .unwrap_err();
    assert!(not_a_file.iter().any(|r| r.code == "BLOCK_FORM_INVALID"));
}

// Scenario: Error — on a server's backend (clone commands, SVC-CL)
// spec: ordin-desktop/components/ServiceApi#SVC-CL-6
#[tokio::test]
async fn error_on_a_servers_backend_the_clone_commands_are_refused() {
    let id = json!({"clone_id": "0192a1d0-2222-7333-8444-555566667777"});
    let cases = [
        (
            "projects.remote_branches",
            json!({"address": "https://github.com/acme/portal"}),
        ),
        (
            "projects.start_clone",
            json!({"address": "https://github.com/acme/portal", "branch": "main", "parent": null}),
        ),
        ("projects.clone_progress", id.clone()),
        ("projects.cancel_clone", id),
        (
            "projects.clone_removal_facts",
            json!({"source_link_id": "0192a1d0-2222-7333-8444-555566667777"}),
        ),
        (
            "projects.delete_downloaded_copy",
            json!({"path": "/home/sam/ordin/code/portal"}),
        ),
    ];
    for (name, input) in cases {
        let api = Mock::answering(json!({}));
        let body = envelope(name, input);
        let (_, json) = handle_with(&api, &body, name, paired(), 10).await;
        assert_eq!(json["error"]["code"], "SVC_COMMAND_LOCAL_ONLY", "{name}");
        assert!(api.calls().is_empty(), "{name}");
    }
}

// Scenario: Happy path — an older question block reads (SVC-AU-4)
// spec: ordin-desktop/components/ServiceApi#SVC-AU-4
#[test]
fn happy_path_an_older_question_block_reads() {
    let raw = json!({"kind":"question","question":"Which?","choices":[],"allow_other":true});
    let block: Block = serde_json::from_value(raw.clone()).unwrap();
    let Block::Question(q) = &block else {
        panic!("a question block");
    };
    assert_eq!(q.recommended, None);
    assert_eq!(serde_json::to_value(&block).unwrap(), raw);
}

// SVC-AU-4: a question block's `recommended` outside its choices is refused by the block check.
// spec: ordin-desktop/components/ServiceApi#SVC-AU-4
#[tokio::test]
async fn error_path_a_recommended_choice_outside_the_choices() {
    let question = |recommended: u8| {
        json!({"kind":"question","question":"Which tone?","choices":["Formal","Casual"],
            "allow_other":false,"recommended":recommended})
    };
    for bad in [0, 3] {
        let rejections = check_block(&question(bad), &ctx(), &Resolver::default())
            .await
            .unwrap_err();
        assert_eq!(rejections[0].code, "BLOCK_CHOICES_INVALID", "{bad}");
        assert_eq!(rejections[0].at, "/recommended", "{bad}");
    }
    let block = check_block(&question(2), &ctx(), &Resolver::default())
        .await
        .unwrap();
    let Block::Question(q) = block else {
        panic!("a question block");
    };
    assert_eq!(q.recommended, Some(2));
}

fn choice_block() -> ChoiceBlock {
    ChoiceBlock {
        decision_id: DecisionId::new(),
        crew_run_id: CrewRunId::new(),
        member_name: "Writer".into(),
        question: "Which tone should the letter take?".into(),
        chosen: "Formal".into(),
        deciding_principle: Some("Write to suppliers formally.".into()),
        reason: "The letter goes to a supplier.".into(),
        rejected: vec!["Casual".into(), "Friendly".into()],
        rejected_options: vec![2, 3],
        can_change: true,
    }
}

// Scenario: Happy path — a choice block round-trips (SVC-AU-3)
// spec: ordin-desktop/components/ServiceApi#SVC-AU-3
#[test]
fn happy_path_a_choice_block_round_trips() {
    let block = Block::Choice(choice_block());
    let json = serde_json::to_value(&block).unwrap();
    assert_eq!(json["kind"], "choice");
    let back: Block = serde_json::from_value(json).unwrap();
    let (Block::Choice(a), Block::Choice(b)) = (&block, &back) else {
        panic!("a choice block");
    };
    assert_eq!(a, b);
}

// Scenario: Edge case — a choice block stored before the places reads (SVC-AU-CH-1)
// spec: ordin-desktop/components/ServiceApi#SVC-AU-CH-1
#[test]
fn edge_case_an_older_choice_block_reads_with_no_places() {
    let mut json = serde_json::to_value(Block::Choice(choice_block())).unwrap();
    json.as_object_mut().unwrap().remove("rejected_options");
    let back: Block = serde_json::from_value(json).unwrap();
    let Block::Choice(c) = back else {
        panic!("a choice block");
    };
    assert!(c.rejected_options.is_empty());
    assert_eq!(c.rejected, ["Casual", "Friendly"]);
}

// SVC-AU-3: a choice block is made by the Ordin Host only, so a model's `show` of one is refused.
// spec: ordin-desktop/components/ServiceApi#SVC-AU-3
#[tokio::test]
async fn error_path_a_model_cannot_show_a_choice_block() {
    let raw = serde_json::to_value(Block::Choice(choice_block())).unwrap();
    let rejections = check_block(&raw, &ctx(), &Resolver::default())
        .await
        .unwrap_err();
    assert_eq!(rejections[0].code, "BLOCK_KIND_UNKNOWN");
}

// W-AU-1, W-AU-4: a round trip of each new value through JSON gives the same value.
// spec: ordin-desktop/phase-2c-shared-types-wire#W-AU-1
// spec: ordin-desktop/phase-2c-shared-types-wire#W-AU-4
#[test]
fn happy_path_the_autonomy_wire_values_round_trip() {
    use ordin_service_api::commands::crews::{ChangeDelivery, ChangedChoice};
    use ordin_service_api::commands::workspaces::WorkspacePrinciplesView;

    let id = DecisionId::new();
    let text = serde_json::to_value(id).unwrap();
    assert_eq!(serde_json::from_value::<DecisionId>(text).unwrap(), id);

    for (value, json) in [
        (
            ChangedChoice::Option { option: 2 },
            json!({"kind":"option","option":2}),
        ),
        (
            ChangedChoice::Other {
                text: "Use a casual tone".into(),
            },
            json!({"kind":"other","text":"Use a casual tone"}),
        ),
    ] {
        assert_eq!(serde_json::to_value(&value).unwrap(), json);
        assert_eq!(
            serde_json::from_value::<ChangedChoice>(json).unwrap(),
            value
        );
    }
    for (value, word) in [
        (ChangeDelivery::Told, "told"),
        (ChangeDelivery::StepRedone, "step_redone"),
    ] {
        assert_eq!(serde_json::to_value(value).unwrap(), json!(word));
        assert_eq!(
            serde_json::from_value::<ChangeDelivery>(json!(word)).unwrap(),
            value
        );
    }

    let view = WorkspacePrinciplesView {
        workspace_id: WorkspaceId::new(),
        principles: vec!["Write to suppliers formally.".into()],
        boundaries: vec![],
        autonomy_on: true,
    };
    let json = serde_json::to_value(&view).unwrap();
    assert_eq!(
        serde_json::from_value::<WorkspacePrinciplesView>(json).unwrap(),
        view
    );
}
