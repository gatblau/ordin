//! X2 for the amendments at the end of ServiceApi.md (ADR-102 to ADR-114): one test per added
//! scenario, named after it (its exact title in the comment above it). A count a scenario states
//! before a later amendment is asserted at today's figure, 400 rows (ADR-114).

mod support;

use ordin_service_api::blocks::*;
use ordin_service_api::*;
use ordin_types::prelude::*;
use ordin_types::wire::ContentRef;
use serde_json::{json, Value};
use support::*;

/// 452 rows (451, then setup.choose_harness, SVC-CHO-1); 472 with the twenty `minutes` rows (SVC-MIN-1,
/// SVC-MIN-3); one fewer each without ordin.prepare_start_fresh (SVC-NKP-1); 459 and 479 with files.move
/// and files.show_in_folder (FileService.md FS-MV, OrdinDesktop.md DSK-SIF-1).
// 491 with files.create_folder, files.rename, files.move_folder_to_bin,
// files.restore_folder_from_bin and app.pick_files (SVC-FO-1 to SVC-FO-3, DSK-FO-1).
// 492 with files.save_exports (DSK-EXA-1); 493 with workspaces.file_link (SVC-LF-1).
// 498 with the five group commands (SVC-GR-1 to SVC-GR-5).
// +3 −1 after ADR-136 (SVC-FBR-1, SVC-FBR-2).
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
    + if cfg!(feature = "register") { 51 } else { 0 }
    + if cfg!(feature = "team-workspace") { 24 } else { 0 };

const WS: &str = "0192a0f1-1111-7222-8333-444455556666";
const OTHER: &str = "0192a0f1-2222-7333-8444-555566667777";

fn assert_in_catalogue(names: &[&str]) {
    for name in names {
        assert!(command(name).is_some(), "{name} in the catalogue");
    }
    assert_eq!(CATALOGUE.len(), ROWS);
}

fn refused(command_name: &str, input: Value) -> Refusal {
    accept_local(command_name, input).expect_err("refused")
}

// ---- ADR-102 ----

// Scenario: Happy path — the Slack group is in the catalogue
#[test]
fn happy_path_the_slack_group_is_in_the_catalogue() {
    assert_in_catalogue(&[
        "slack.status",
        "slack.link",
        "slack.add_rule",
        "handover.open_link",
        "workspaces.set_slack_grant",
    ]);
}

struct OneLinkElsewhere(SlackLinkId);

#[async_trait::async_trait]
impl RefResolver for OneLinkElsewhere {
    async fn content(&self, _: WorkspaceId, _: &ContentRef) -> bool {
        true
    }
    async fn email_message(&self, _: WorkspaceId, _: EmailLinkId, _: &str) -> bool {
        true
    }
    async fn entity(&self, _: WorkspaceId, entity: EntityRef) -> bool {
        entity != EntityRef::SlackLink(self.0)
    }
    async fn run_agent_name(&self, _: RunId) -> Option<String> {
        None
    }
    async fn plan_state(&self, _: RunId) -> PlanState {
        PlanState::default()
    }
    fn approval_verbs(&self) -> &[String] {
        &[]
    }
}

// Scenario: Edge case — a Slack list block for another workspace's link
#[tokio::test]
async fn edge_case_a_slack_list_block_for_another_workspaces_link() {
    let hr_link = SlackLinkId::new();
    let ctx = BlockCheckContext {
        workspace_id: WorkspaceId::new(),
        run_id: None,
        now: Timestamp::now(),
    };
    let raw = json!({"kind": "slack_list", "slack_link_id": hr_link});
    let rejections = check_block(&raw, &ctx, &OneLinkElsewhere(hr_link))
        .await
        .unwrap_err();
    assert_eq!(rejections[0].code, "BLOCK_REF_UNRESOLVED");
    assert_eq!(rejections[0].at, "/slack_link_id");
}

fn slack_rule() -> Value {
    json!({"rule": {"kind": "ordin_answers", "scope": {"kind": "link", "slack_link_id": SlackLinkId::new()}, "channel_id": "C0123456789", "channel_name": "q3-suppliers", "daily_cap": 20}})
}

// Scenario: Error path — an unknown field in slack.add_rule
#[test]
fn error_path_an_unknown_field_in_slack_add_rule() {
    assert!(accept_local("slack.add_rule", slack_rule()).is_ok());
    let mut input = slack_rule();
    input["post_now"] = json!(true);
    assert_eq!(refused("slack.add_rule", input).code, "SVC_INPUT_INVALID");
}

// ---- ADR-103 ----

// Scenario: Happy path — the team knowledge group is in the catalogue
#[test]
fn happy_path_the_team_knowledge_group_is_in_the_catalogue() {
    assert_in_catalogue(&[
        "team_knowledge.status",
        "team_knowledge.turn_on",
        "team_knowledge.get",
        "team_knowledge.share",
        "memory.keep_checked",
    ]);
}

// Scenario: Error path — an unknown choice kind in team_knowledge.turn_on
#[test]
fn error_path_an_unknown_choice_kind_in_team_knowledge_turn_on() {
    let input = json!({"ws": WS, "choice": {"kind": "local_folder", "path": "/tmp/x"}});
    assert_eq!(
        refused("team_knowledge.turn_on", input).code,
        "SVC_INPUT_INVALID"
    );
}

// Scenario: Edge case — team knowledge over the Remote API
#[test]
fn edge_case_team_knowledge_over_the_remote_api() {
    let meta = command("team_knowledge.status").unwrap();
    assert_eq!(meta.rest_path, "/v1/team_knowledge/status");
    let accepted = accept_with(
        &envelope("team_knowledge.status", json!({"ws": WS})),
        "team_knowledge.status",
        paired(),
    )
    .unwrap();
    assert_eq!(accepted.meta.name, "team_knowledge.status");
}

// ---- ADR-104 ----

// Scenario: Happy path — the suggestion commands are in the catalogue
#[test]
fn happy_path_the_suggestion_commands_are_in_the_catalogue() {
    assert_in_catalogue(&[
        "knowledge.accept_suggestion",
        "knowledge.dismiss_suggestion",
    ]);
}

fn page_edit() -> Value {
    json!({"page_id": KnowledgePageId::new(), "title": "Supplier rates", "body_markdown": "Q3 rates."})
}

// Scenario: Edge case — save_edit without the new fields
#[test]
fn edge_case_save_edit_without_the_new_fields() {
    let accepted = accept_local("knowledge.save_edit", page_edit()).unwrap();
    assert!(accepted.input.get("tags").is_none_or(Value::is_null));
    assert!(accepted.input.get("aliases").is_none_or(Value::is_null));
}

// Scenario: Error path — a suggestion id that is not a UUID
#[test]
fn error_path_a_suggestion_id_that_is_not_a_uuid() {
    let input = json!({"page_id": KnowledgePageId::new(), "suggestion_id": "abc"});
    assert_eq!(
        refused("knowledge.accept_suggestion", input).code,
        "SVC_INPUT_INVALID"
    );
}

// ---- ADR-106 ----

// Scenario: Happy path — the Jira group is in the catalogue
#[test]
fn happy_path_the_jira_group_is_in_the_catalogue() {
    assert_in_catalogue(&["jira.connect_token", "jira.find_issues"]);
    assert!(command("jira.find_assignable").is_none());
}

// Scenario: Error path — a Jira command over the Remote API
#[test]
fn error_path_a_jira_command_over_the_remote_api() {
    let body = envelope("jira.find_issues", json!({"text": "rates", "limit": 10}));
    assert_eq!(
        accept_with(&body, "jira.find_issues", paired())
            .unwrap_err()
            .code,
        "SVC_COMMAND_LOCAL_ONLY"
    );
}

// Scenario: Edge case — the token is not echoed
#[tokio::test]
async fn edge_case_the_token_is_not_echoed() {
    let token = "ATATT3xFfGF0-secret-token-value";
    let api = Mock::answering(json!({}));
    let input = json!({"site": "acme.atlassian.net", "email": "x", "token": token});
    let (reply, json) = handle_local(&api, "jira.connect_token", input).await;
    assert_eq!(json["error"]["code"], "SVC_INPUT_INVALID");
    assert!(!reply.json.contains("secret"));
    assert!(api.calls().is_empty());
}

// Scenario: Error path — an unknown issue selection kind
#[test]
fn error_path_an_unknown_issue_selection_kind() {
    let input = json!({"draft": "0192a0f1-1111-7222-8333-444455556666", "jira_issue": {"kind": "pick_any"}});
    assert_eq!(
        refused("handover.update_draft", input).code,
        "SVC_INPUT_INVALID"
    );
}

// ---- ADR-148, ADR-149 (SVC-LX-1, SVC-LX-2) ----

// The LeanIX group: eight Local commands; connect and sign_in_again wait for the person.
// spec: ordin-desktop/components/ServiceApi#SVC-LX-1
#[test]
fn happy_path_the_leanix_group_is_in_the_catalogue() {
    let names = [
        "leanix.status",
        "leanix.connect",
        "leanix.sign_in_again",
        "leanix.disconnect",
        "leanix.set_access",
        "leanix.access",
        "leanix.changes",
        "leanix.try_again",
    ];
    assert_in_catalogue(&names);
    let rows: Vec<_> = CATALOGUE.iter().filter(|m| m.module == "leanix").collect();
    assert_eq!(rows.len(), names.len());
    for meta in rows {
        assert_eq!(meta.scope, Scope::Local, "{}", meta.name);
    }
    for waits in ["leanix.connect", "leanix.sign_in_again"] {
        assert_eq!(
            command(waits).unwrap().budget,
            Budget::WaitsForPerson,
            "{waits}"
        );
    }
}

// Scenario: Error path — an old token-shaped input is refused
// spec: ordin-desktop/components/ServiceApi#SVC-LX-2
#[tokio::test]
async fn error_path_an_old_token_shaped_leanix_input_is_refused() {
    let api = Mock::answering(json!({}));
    let input = json!({"region_host": "a", "tenant_host": "b", "token": "c"});
    let (reply, json) = handle_local(&api, "leanix.connect", input).await;
    assert_eq!(json["error"]["code"], "SVC_INPUT_INVALID");
    assert!(!reply.json.contains("\"c\""));
    assert!(api.calls().is_empty(), "no window opens");
}

// Scenario: Edge case — sign in again needs no input
#[test]
fn edge_case_leanix_sign_in_again_takes_only_an_empty_input() {
    assert_eq!(
        refused("leanix.sign_in_again", json!({"address": "x"})).code,
        "SVC_INPUT_INVALID"
    );
}

#[test]
fn error_path_a_leanix_command_over_the_remote_api() {
    let body = envelope("leanix.status", json!({}));
    assert_eq!(
        accept_with(&body, "leanix.status", paired())
            .unwrap_err()
            .code,
        "SVC_COMMAND_LOCAL_ONLY"
    );
}

// ---- ADR-109 ----

// Scenario: Happy path — the language commands are in the catalogue
#[test]
fn happy_path_the_language_commands_are_in_the_catalogue() {
    assert_in_catalogue(&[
        "localisation.list_languages",
        "localisation.edit_message",
        "localisation.import_language",
        "ordin.draft_language",
    ]);
}

// Scenario: Happy path — language_changed carries the owner's payload
#[test]
fn happy_path_language_changed_carries_the_owners_payload() {
    let event = ServiceEvent::from_journal(
        "language_changed",
        json!({"locale": "ja-JP", "change": "draft_progress"}),
    )
    .unwrap();
    let ServiceEvent::LanguageChanged { locale, change } = event else {
        panic!("language_changed");
    };
    assert_eq!(locale, "ja-JP");
    assert_eq!(serde_json::to_value(change).unwrap(), "draft_progress");
}

// Scenario: Error path — an import larger than the limit
#[tokio::test]
async fn error_path_an_import_larger_than_the_limit() {
    // The 9 MiB body admits the file; Localisation refuses it with its own code, unchanged.
    let api = Mock::new(|_, _| Box::pin(async { Err(module_error("LOC_FILE_TOO_LARGE")) }));
    let input = json!({"file_name": "fr.ftl", "ftl": "a".repeat(2_097_153), "replace": false});
    let (_, json) = handle_local(&api, "localisation.import_language", input).await;
    assert_eq!(json["error"]["code"], "LOC_FILE_TOO_LARGE");
    assert_eq!(api.calls(), ["localisation_import_language"]);
}

// Scenario: Error path — an unknown filter value
#[test]
fn error_path_an_unknown_filter_value() {
    let input = json!({"locale": "fr-FR", "only": "everything"});
    assert_eq!(
        refused("localisation.list_messages", input).code,
        "SVC_INPUT_INVALID"
    );
}

// Scenario: Edge case — the existing replies keep their shape
#[test]
fn edge_case_the_existing_replies_keep_their_shape() {
    let schema = json_schemas();
    let result = schema["$defs"]["LocalisationGetSettingsResult"]["properties"]
        .as_object()
        .unwrap();
    let keys: Vec<&str> = result.keys().map(String::as_str).collect();
    assert_eq!(keys, ["active", "following_operating_system", "offered"]);
}

// ---- ADR-110 ----

// Scenario: Happy path — the new commands are in the catalogue
#[test]
fn happy_path_the_new_commands_are_in_the_catalogue() {
    assert_in_catalogue(&[
        "team_knowledge.add_read_folder",
        "team_knowledge.stop_reading",
        "team_knowledge.adopt",
        "team_knowledge.adopt_again",
        "team_knowledge.keep_as_is",
        "team_knowledge.set_description",
        "team_knowledge.check_recall",
        "knowledge.list_read_pages",
    ]);
}

// Scenario: Edge case — an old get input is still valid
#[test]
fn edge_case_an_old_get_input_is_still_valid() {
    let accepted = accept_local("team_knowledge.get", json!({"ws": WS})).unwrap();
    assert!(accepted.input.get("folder_id").is_none_or(Value::is_null));
}

// Scenario: Error path — an unknown adopt item kind
#[test]
fn error_path_an_unknown_adopt_item_kind() {
    let input = json!({"ws": WS, "item": {"kind": "relationship", "id": "0192a2d0-1c3e-7a10-8b2f-5d6e7f809a1b"}});
    let refusal = refused("team_knowledge.adopt", input);
    assert_eq!(
        (refusal.code, refusal.at.as_deref()),
        ("SVC_INPUT_INVALID", Some("/input/item"))
    );
}

/// Every name a run can reach in this crate: the block catalogue and the tool arguments, as schemas.
fn agent_reachable_text() -> String {
    let schema = json_schemas();
    let defs = &schema["$defs"];
    ["Block", "PlanToolArgs", "ReportToolArgs"]
        .iter()
        .map(|name| defs[*name].to_string())
        .collect()
}

fn assert_person_only(names: &[&str]) {
    let reachable = agent_reachable_text();
    for name in names {
        assert!(PERSON_ONLY_COMMANDS.contains(name), "{name} person-only");
        assert!(!reachable.contains(name), "{name} named by a block or tool");
        let ipc = name.replace('.', "_");
        assert!(!reachable.contains(&ipc), "{ipc} named by a block or tool");
    }
}

// Scenario: Edge case — adopting is the person's alone
#[test]
fn edge_case_adopting_is_the_persons_alone() {
    assert_person_only(&[
        "team_knowledge.adopt",
        "team_knowledge.adopt_again",
        "team_knowledge.keep_as_is",
    ]);
}

// Scenario: Edge case — adopting over the Remote API
#[test]
fn edge_case_adopting_over_the_remote_api() {
    let input = json!({"ws": WS, "item": {"kind": "fact", "id": MemoryFactId::new()}});
    let accepted = accept_with(
        &envelope("team_knowledge.adopt", input),
        "team_knowledge.adopt",
        paired(),
    )
    .unwrap();
    assert_eq!(accepted.meta.rest_path, "/v1/team_knowledge/adopt");
}

// ---- ADR-111 ----

// Scenario: Happy path — the new memory commands are in the catalogue
#[test]
fn happy_path_the_new_memory_commands_are_in_the_catalogue() {
    assert_in_catalogue(&[
        "memory.things",
        "memory.thing",
        "memory.fact_history",
        "memory.fact_origins",
        "memory.keep",
        "memory.used",
        "memory.remembered_in_run",
        "memory.correct_link",
        "memory.forget_link",
        "memory.thing_count",
        "memory.forget_thing",
        "memory.same_as",
        "memory.forget_count",
    ]);
}

// Scenario: Error path — both a workspace and a scope
#[test]
fn error_path_both_a_workspace_and_a_scope() {
    let refusal = refused(
        "memory.things",
        json!({"workspace_id": WS, "scope_id": OTHER}),
    );
    assert_eq!(
        (refusal.code, refusal.at.as_deref()),
        ("SVC_INPUT_INVALID", Some("/input"))
    );
}

// Scenario: Error path — a malformed thing id
#[test]
fn error_path_a_malformed_thing_id() {
    let refusal = refused(
        "memory.thing",
        json!({"workspace_id": WS, "id": "Borealis"}),
    );
    assert_eq!(
        (refusal.code, refusal.at.as_deref()),
        ("SVC_INPUT_INVALID", Some("/input/id"))
    );
}

// Scenario: Edge case — changing memory is the person's alone
#[test]
fn edge_case_changing_memory_is_the_persons_alone() {
    assert_person_only(&[
        "memory.keep",
        "memory.correct_link",
        "memory.forget_link",
        "memory.forget_thing",
        "memory.same_as",
    ]);
}

// Scenario: Edge case — an answer names the recalls it used
#[test]
fn edge_case_an_answer_names_the_recalls_it_used() {
    let (r1, r2) = (MemoryRecallId::new(), MemoryRecallId::new());
    let block = MessageBlock {
        text: "Answer".into(),
        attachments: vec![],
        memory_used: vec![r1, r2],
    };
    let json = serde_json::to_value(&block).unwrap();
    assert_eq!(json["memory_used"], json!([r1, r2]));
    let empty = MessageBlock {
        text: "Answer".into(),
        attachments: vec![],
        memory_used: vec![],
    };
    assert!(serde_json::to_value(&empty)
        .unwrap()
        .get("memory_used")
        .is_none());
}

// ---- ADR-112, ADR-113 ----

// Scenario: Happy path — the knowledge agents commands are in the catalogue
#[test]
fn happy_path_the_knowledge_agents_commands_are_in_the_catalogue() {
    assert_in_catalogue(&[
        "knowledge_agents.list",
        "knowledge_agents.add",
        "knowledge_agents.remove",
        "knowledge_agents.details",
        "memory.more_found",
    ]);
}

// Scenario: Error path — a front door address that is not https
#[tokio::test]
async fn error_path_a_front_door_address_that_is_not_https() {
    let api = Mock::answering(json!({}));
    let input = json!({"workspace_id": WS, "url": "http://knowledge.example.org"});
    let refusal = refused("knowledge_agents.add", input.clone());
    assert_eq!(
        (refusal.code, refusal.at.as_deref()),
        ("SVC_INPUT_INVALID", Some("/input/url"))
    );
    let _ = handle_local(&api, "knowledge_agents.add", input).await;
    assert!(api.calls().is_empty());
}

// Scenario: Edge case — connecting a front door is the person's alone
#[test]
fn edge_case_connecting_a_front_door_is_the_persons_alone() {
    assert_person_only(&["knowledge_agents.add", "knowledge_agents.remove"]);
}

// Scenario: Edge case — an old page edit is still valid
#[test]
fn edge_case_an_old_page_edit_is_still_valid() {
    let accepted = accept_local("knowledge.save_edit", page_edit()).unwrap();
    assert!(accepted.input.get("type").is_none_or(Value::is_null));
    assert!(accepted.input.get("description").is_none_or(Value::is_null));
}

// Scenario: Happy path — late results are announced without their content
#[test]
fn happy_path_late_results_are_announced_without_their_content() {
    let recall = MemoryRecallId::new();
    let data = json!({"workspace_id": WS, "recall_id": recall, "added": 3, "unanswered": []});
    let event = ServiceEvent::from_journal("more_found", data).unwrap();
    assert_eq!(event.kind(), EventKind::MoreFound);
    let ServiceEvent::MoreFound {
        workspace_id,
        recall_id,
        added,
        ..
    } = &event
    else {
        panic!("more_found");
    };
    assert_eq!(workspace_id.to_string(), WS);
    assert_eq!(*recall_id, recall);
    assert_eq!(*added, 3);
    // The data holds the ids, the count and the unanswered list: no query text and no statement.
    let mut keys: Vec<String> = event
        .to_journal_data()
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    keys.sort();
    assert_eq!(keys, ["added", "recall_id", "unanswered", "workspace_id"]);
}

// Event table data limits: `added` 1–50, `unanswered` 0–8 entries with `agent` 1–200 characters.
#[test]
fn error_path_more_found_outside_its_data_limits() {
    let base = |added: u16, unanswered: Value| json!({"workspace_id": WS, "recall_id": MemoryRecallId::new(), "added": added, "unanswered": unanswered});
    for data in [
        base(0, json!([])),
        base(51, json!([])),
        base(
            1,
            json!(vec![json!({"agent": "a", "reason": "refused"}); 9]),
        ),
        base(1, json!([{"agent": "", "reason": "not_in_time"}])),
    ] {
        assert_eq!(
            ServiceEvent::from_journal("more_found", data)
                .unwrap_err()
                .code,
            "SVC_EVENT_INVALID"
        );
    }
}

// The front doors of a workspace changed: the screens re-read `knowledge_agents.list`.
#[test]
fn happy_path_knowledge_agents_changed_names_the_workspace() {
    let event = ServiceEvent::from_journal("knowledge_agents_changed", json!({"workspace_id": WS}))
        .unwrap();
    assert_eq!(event.kind(), EventKind::KnowledgeAgentsChanged);
    assert_eq!(event.to_journal_data(), json!({"workspace_id": WS}));
}

// ---- ADR-114 ----

// Scenario: Happy path — the update commands are in the catalogue
#[test]
fn happy_path_the_update_commands_are_in_the_catalogue() {
    assert_in_catalogue(&[
        "setup.check_update",
        "setup.whats_new",
        "setup.whats_new_seen",
        "setup.server_update",
        "setup.update_server",
    ]);
    // "39 groups" counts the catalogue's sections; the `CommandMeta.module` names are 48, and 49
    // with the `minutes` rows (SVC-MIN-3); one more with `leanix` (SVC-LX-1), one with `register` (SVC-RG-1) and four with
    // `team-workspace` (SVC-TS-1).
    let switched = usize::from(cfg!(feature = "minutes"))
        + usize::from(cfg!(feature = "register"))
        + if cfg!(feature = "team-workspace") {
            4
        } else {
            0
        };
    assert_eq!(every_group().len(), 49 + switched);
}

fn no_switch_desktop(answer: Value) -> Mock {
    let mut api = Mock::answering(answer);
    api.groups = ALWAYS_ANSWERED_GROUPS_SORTED.get_or_init(sorted_always);
    api
}

static ALWAYS_ANSWERED_GROUPS_SORTED: std::sync::OnceLock<&'static [&'static str]> =
    std::sync::OnceLock::new();

fn sorted_always() -> &'static [&'static str] {
    let mut groups = ALWAYS_ANSWERED_GROUPS.to_vec();
    groups.sort_unstable();
    Box::leak(groups.into_boxed_slice())
}

// Scenario: Happy path — the greeting names the groups this build answers
#[tokio::test]
async fn happy_path_the_greeting_names_the_groups_this_build_answers() {
    let groups = sorted_always();
    let hello = json!({"api_version": {"major": 1, "minor": 0}, "backend": BACKEND, "backend_name": "This computer", "profile": "desktop", "last_seq": 0, "groups": groups});
    let api = no_switch_desktop(hello);
    let (_, json) = handle_local(&api, "service.hello", json!({})).await;
    let listed: Vec<&str> = json["result"]["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g.as_str().unwrap())
        .collect();
    assert!(listed.contains(&"ordin") && listed.contains(&"setup"));
    for absent in ["mail", "dictation", "knowledge_agents"] {
        assert!(!listed.contains(&absent), "{absent}");
    }
    assert!(listed.windows(2).all(|w| w[0] < w[1]), "sorted, no repeats");
    // SVC-RL-5: the groups are module names of the catalogue, and service.hello returns them unchanged.
    assert_eq!(listed, api.groups);
    for group in api.groups {
        assert!(CATALOGUE.iter().any(|m| m.module == *group), "{group}");
    }
}

// Scenario: Error path — a command whose group the build lacks
#[tokio::test]
async fn error_path_a_command_whose_group_the_build_lacks() {
    let api = no_switch_desktop(json!({}));
    let (reply, json) = handle_local(&api, "mail.list_messages", json!({})).await;
    assert_eq!(json["error"]["code"], "SVC_NOT_IN_THIS_VERSION");
    assert_eq!(reply.http_status, 404);
    assert!(api.calls().is_empty());
}

// Scenario: Edge case — an absent group is refused before the local-only rule
#[tokio::test]
async fn edge_case_an_absent_group_is_refused_before_the_local_only_rule() {
    let api = no_switch_desktop(json!({}));
    let body = envelope("dictation.start", json!({"field": "message"}));
    let (_, json) = handle_with(&api, &body, "dictation.start", paired(), 10).await;
    assert_eq!(json["error"]["code"], "SVC_NOT_IN_THIS_VERSION");
}

// Scenario: Edge case — an unknown command is still unknown
#[tokio::test]
async fn edge_case_an_unknown_command_is_still_unknown() {
    let api = no_switch_desktop(json!({}));
    let (_, json) = handle_local(&api, "mail.no_such_verb", json!({})).await;
    assert_eq!(json["error"]["code"], "SVC_COMMAND_UNKNOWN");
}

// Scenario: Edge case — starting an update is the person's alone
#[test]
fn edge_case_starting_an_update_is_the_persons_alone() {
    assert_person_only(&["setup.update_server", "setup.install_update"]);
}

// Scenario: Edge case — an older desktop reads a newer greeting
#[test]
fn edge_case_an_older_desktop_reads_a_newer_greeting() {
    let files = ordin_service_api::typescript::generate();
    let types = &files.iter().find(|(n, _)| *n == "types.gen.ts").unwrap().1;
    let hello = &types[types.find("export interface ServiceHello {").unwrap()..];
    let hello = &hello[..hello.find("\n}").unwrap()];
    assert!(hello.contains("  groups: string[];"), "{hello}");
}

// ---- Commands the screens wait on (SVC-SCR-1 to SVC-SCR-6) ----

// Scenario: Contract — the catalogue count
#[test]
fn contract_the_catalogue_count_with_the_screens_commands() {
    assert_in_catalogue(&[
        "files.read_version",
        "memory.held_writes",
        "memory.keep_held",
        "memory.discard_held",
        "memory.citations_to_confirm",
        "memory.confirm_citation",
        "artefacts.get",
        "projects.get",
        "workspaces.working_copy_items",
        "workspaces.read_item",
    ]);
}

// Scenario: Contract — crews.charter is in the catalogue (SVC-SCR-9)
#[test]
fn contract_crews_charter_is_a_read_command_of_scope_any() {
    assert_in_catalogue(&["crews.charter"]);
    let meta = command("crews.charter").expect("in the catalogue");
    assert_eq!(meta.module, "crews");
    assert_eq!(meta.effect, Effect::Read);
    assert!(!PERSON_ONLY_COMMANDS.contains(&"crews.charter"));
    let accepted = accept_local("crews.charter", json!({ "crew_charter_id": OTHER }));
    assert!(accepted.is_ok());
    let unknown = accept_local(
        "crews.charter",
        json!({ "crew_charter_id": OTHER, "force": true }),
    );
    assert!(unknown.is_err(), "unknown fields are refused");
}

// Scenario: Security — only the person keeps, discards or confirms (SVC-SCR-2)
#[test]
fn security_only_the_person_keeps_discards_or_confirms() {
    for name in [
        "memory.keep_held",
        "memory.discard_held",
        "memory.confirm_citation",
    ] {
        assert!(PERSON_ONLY_COMMANDS.contains(&name), "{name}");
    }
    for name in ["memory.held_writes", "memory.citations_to_confirm"] {
        assert!(!PERSON_ONLY_COMMANDS.contains(&name), "{name}");
    }
}

// Scenario: Error path — a held write kept with a malformed hash (SVC-SCR-2)
#[test]
fn error_path_a_held_write_kept_with_a_malformed_hash() {
    let refusal = refused(
        "memory.keep_held",
        json!({"workspace_id": WS, "id": "h1", "content_hash": "ABC"}),
    );
    assert_eq!(refusal.code, "SVC_INPUT_INVALID");
    assert_eq!(refusal.at.as_deref(), Some("/input/content_hash"));
    assert!(accept_local(
        "memory.keep_held",
        json!({"workspace_id": WS, "id": "h1", "content_hash": "a".repeat(64)}),
    )
    .is_ok());
}

// Scenario: Error path — an origin path with a control character (SVC-SCR-5)
#[test]
fn error_path_an_origin_path_with_a_control_character() {
    let link = SourceLinkId::new();
    assert!(accept_local(
        "workspaces.read_item",
        json!({"source_link_id": link, "origin_path": "PROJ-12/spec.docx"}),
    )
    .is_ok());
    for bad in ["", "a\u{1}b"] {
        let refusal = refused(
            "workspaces.read_item",
            json!({"source_link_id": link, "origin_path": bad}),
        );
        assert_eq!(refusal.at.as_deref(), Some("/input/origin_path"), "{bad:?}");
    }
}

// Scenario: Contract — the generated update state carries the whole-computer case (SVC-SCR-6)
#[test]
fn contract_the_update_state_carries_the_whole_computer_case() {
    let state = serde_json::to_value(commands::setup::UpdateState::AdministratorNeeded).unwrap();
    assert_eq!(state, json!("administrator_needed"));
    let account = commands::knowledge_agents::ConnectionAccount {
        system: ordin_types::wire::knowledge_query::SourceSystem::Github,
        state: commands::knowledge_agents::AccountLinkState::NotSignedIn,
    };
    assert_eq!(
        serde_json::to_value(account).unwrap(),
        json!({"system": "github", "state": "not_signed_in"})
    );
}

// Scenario: Edge case — an artefact id no row has (SVC-SCR-3)
#[test]
fn edge_case_an_artefact_id_no_row_has() {
    let none = commands::artefacts::ArtefactsGetResult { artefact: None };
    assert_eq!(serde_json::to_value(none).unwrap(), json!({}));
}

struct NoConfluenceLink(ConfluenceLinkId);

#[async_trait::async_trait]
impl RefResolver for NoConfluenceLink {
    async fn content(&self, _: WorkspaceId, _: &ContentRef) -> bool {
        true
    }
    async fn email_message(&self, _: WorkspaceId, _: EmailLinkId, _: &str) -> bool {
        true
    }
    async fn entity(&self, _: WorkspaceId, entity: EntityRef) -> bool {
        entity != EntityRef::ConfluenceLink(self.0)
    }
    async fn run_agent_name(&self, _: RunId) -> Option<String> {
        None
    }
    async fn plan_state(&self, _: RunId) -> PlanState {
        PlanState::default()
    }
    fn approval_verbs(&self) -> &[String] {
        &[]
    }
}

// Scenario: A checklist names a linked folder of its workspace (2C wire §13)
#[tokio::test]
async fn a_checklist_names_a_linked_folder_of_its_workspace() {
    let ctx = BlockCheckContext {
        workspace_id: WorkspaceId::new(),
        run_id: None,
        now: Timestamp::now(),
    };
    let plain =
        json!({"kind": "result", "of": "checklist", "title": "Ready to publish", "items": []});
    assert!(
        check_block(&plain, &ctx, &NoConfluenceLink(ConfluenceLinkId::new()))
            .await
            .is_ok()
    );
    let gone = ConfluenceLinkId::new();
    let raw = json!({"kind": "result", "of": "checklist", "title": "Ready to publish", "items": [], "confluence_link_id": gone});
    let rejections = check_block(&raw, &ctx, &NoConfluenceLink(gone))
        .await
        .unwrap_err();
    assert_eq!(rejections[0].code, "BLOCK_REF_UNRESOLVED");
    assert_eq!(rejections[0].at, "/confluence_link_id");
}

// ---- 2026-01-28: the memory models download (SVC-MD-1 to SVC-MD-3) ----

const MODELS_COMMANDS: [&str; 4] = [
    "app.memory_models",
    "app.download_memory_models",
    "app.stop_memory_models_download",
    "app.decline_memory_models",
];

// Scenario: Happy path — the catalogue carries the four rows
// spec: ordin-desktop/components/ServiceApi#SVC-MD-1
#[test]
fn happy_path_the_catalogue_carries_the_four_memory_models_rows() {
    assert_in_catalogue(&MODELS_COMMANDS);
    for name in MODELS_COMMANDS {
        let meta = command(name).expect("the row");
        assert_eq!(meta.scope, Scope::Local, "{name}");
    }
    assert_eq!(
        command("app.memory_models").expect("row").effect,
        Effect::Read
    );
    assert_eq!(
        command("app.download_memory_models").expect("row").effect,
        Effect::Change
    );
}

// Scenario: Happy path — the status answers the view (the view's wire form)
// spec: ordin-desktop/components/ServiceApi#SVC-MD-1
#[test]
fn happy_path_the_memory_models_view_has_its_wire_form() {
    let missing = commands::MemoryModelsView {
        state: commands::MemoryModelsState::Missing,
        size_bytes: 173_982_577,
        host: "github.com".to_owned(),
        received_bytes: 0,
        failure: None,
        ask: true,
    };
    assert_eq!(
        serde_json::to_value(&missing).unwrap(),
        json!({"state": "missing", "size_bytes": 173982577, "host": "github.com", "received_bytes": 0, "ask": true})
    );
    let failed = commands::MemoryModelsView {
        state: commands::MemoryModelsState::Failed,
        failure: Some("DSK_MODELS_OFFLINE".to_owned()),
        ..missing
    };
    assert_eq!(
        serde_json::to_value(&failed).unwrap()["failure"],
        "DSK_MODELS_OFFLINE"
    );
    assert_eq!(
        serde_json::to_value(commands::MemoryModelsState::NotInBuild).unwrap(),
        "not_in_build"
    );
}

// SVC-MD-3: an input other than {} is refused.
#[test]
fn error_path_a_memory_models_command_with_an_input_is_refused() {
    for name in MODELS_COMMANDS {
        assert!(accept_local(name, json!({})).is_ok(), "{name}");
        assert_eq!(
            refused(name, json!({"force": true})).code,
            "SVC_INPUT_INVALID",
            "{name}"
        );
    }
}

// Scenario: Edge case — a paired desktop cannot start the download
// spec: ordin-desktop/components/ServiceApi#SVC-MD-1
#[test]
fn edge_case_a_paired_desktop_cannot_start_the_download() {
    let body = envelope("app.download_memory_models", json!({}));
    assert_eq!(
        accept_with(&body, "app.download_memory_models", paired())
            .unwrap_err()
            .code,
        "SVC_COMMAND_LOCAL_ONLY"
    );
}

// Scenario: Happy path — progress reaches the screens as events (validation received ≤ size)
// spec: ordin-desktop/components/ServiceApi#SVC-MD-2
#[test]
fn happy_path_memory_models_changed_is_checked_and_decoded() {
    let view = json!({"state": "downloading", "size_bytes": 100, "host": "github.com", "received_bytes": 40, "ask": false});
    let event = ServiceEvent::from_journal("memory_models_changed", json!({ "models": view }))
        .expect("decoded");
    assert_eq!(event.kind(), EventKind::MemoryModelsChanged);
    let over = json!({"state": "downloading", "size_bytes": 100, "host": "github.com", "received_bytes": 101, "ask": false});
    assert_eq!(
        ServiceEvent::from_journal("memory_models_changed", json!({ "models": over }))
            .unwrap_err()
            .code,
        "SVC_EVENT_INVALID"
    );
}

// Scenario: Happy path — the working state reaches the screens (SVC-WK-1)
// spec: ordin-desktop/components/ServiceApi#SVC-WK-1
#[test]
fn happy_path_ordin_turn_changed_is_checked_and_decoded() {
    let w = "0192a1c5-0000-7000-8000-000000000001";
    let at = "2026-01-31T12:00:00.000Z";
    let event = ServiceEvent::from_journal(
        "ordin_turn_changed",
        json!({ "workspace_id": w, "state": "working", "doing": "searching the library", "since": at }),
    )
    .expect("decoded");
    assert_eq!(event.kind(), EventKind::OrdinTurnChanged);
    let ServiceEvent::OrdinTurnChanged { state, doing, .. } = &event else {
        panic!("ordin_turn_changed");
    };
    assert_eq!(*state, ordin_service_api::OrdinTurnState::Working);
    assert_eq!(doing.as_deref(), Some("searching the library"));
    // Without `doing`, and idle.
    let idle = ServiceEvent::from_journal(
        "ordin_turn_changed",
        json!({ "workspace_id": w, "state": "idle", "since": at }),
    )
    .expect("decoded");
    assert!(!idle
        .to_journal_data()
        .as_object()
        .unwrap()
        .contains_key("doing"));
    // `doing` is 1–80 characters.
    for doing in [String::new(), "x".repeat(81)] {
        assert_eq!(
            ServiceEvent::from_journal(
                "ordin_turn_changed",
                json!({ "workspace_id": w, "state": "working", "doing": doing, "since": at }),
            )
            .unwrap_err()
            .code,
            "SVC_EVENT_INVALID"
        );
    }
}

// Scenario: Happy path — a working event says what Ordin's run waits for (SVC-WK-4)
// spec: ordin-desktop/components/ServiceApi#SVC-WK-4
#[test]
fn happy_path_a_working_event_says_what_it_waits_for() {
    let w = "0192a1c5-0000-7000-8000-000000000001";
    let at = "2026-12-13T12:00:00.000Z";
    let event = ServiceEvent::from_journal(
        "ordin_turn_changed",
        json!({ "workspace_id": w, "state": "working", "since": at, "waiting": "sign_in", "harness": "claude_code" }),
    )
    .expect("decoded");
    let ServiceEvent::OrdinTurnChanged { waiting, .. } = &event else {
        panic!("ordin_turn_changed");
    };
    assert_eq!(*waiting, Some(ordin_service_api::OrdinTurnWaiting::SignIn));
    assert_eq!(event.to_journal_data()["harness"], json!("claude_code"));
    for word in ["approval", "decision_elsewhere"] {
        let event = ServiceEvent::from_journal(
            "ordin_turn_changed",
            json!({ "workspace_id": w, "state": "working", "since": at, "waiting": word }),
        )
        .expect("decoded");
        assert_eq!(event.to_journal_data()["waiting"], json!(word));
    }
    // Refused: a wait on an idle turn, a harness without a sign-in wait, an unknown word.
    for data in [
        json!({ "workspace_id": w, "state": "idle", "since": at, "waiting": "approval" }),
        json!({ "workspace_id": w, "state": "working", "since": at, "waiting": "approval", "harness": "claude_code" }),
        json!({ "workspace_id": w, "state": "working", "since": at, "harness": "claude_code" }),
        json!({ "workspace_id": w, "state": "working", "since": at, "waiting": "coffee" }),
    ] {
        assert_eq!(
            ServiceEvent::from_journal("ordin_turn_changed", data)
                .unwrap_err()
                .code,
            "SVC_EVENT_INVALID"
        );
    }
}

// Scenario: Happy path — an idle event with a failure is checked and decoded (SVC-WK-2)
// spec: ordin-desktop/components/ServiceApi#SVC-WK-2
#[test]
fn happy_path_idle_event_with_a_failure_is_checked_and_decoded() {
    let w = "0192a1c5-0000-7000-8000-000000000001";
    let at = "2026-02-10T12:00:00.000Z";
    let event = ServiceEvent::from_journal(
        "ordin_turn_changed",
        json!({ "workspace_id": w, "state": "idle", "since": at, "failure": "timeout" }),
    )
    .expect("decoded");
    let ServiceEvent::OrdinTurnChanged { failure, .. } = &event else {
        panic!("ordin_turn_changed");
    };
    assert_eq!(*failure, Some(ordin_service_api::OrdinTurnFailure::Timeout));
    assert_eq!(event.to_journal_data()["failure"], json!("timeout"));
    // Every word of the closed set decodes and round-trips.
    for word in ["timeout", "not_sent", "lost", "empty_reply", "run_ended"] {
        let event = ServiceEvent::from_journal(
            "ordin_turn_changed",
            json!({ "workspace_id": w, "state": "idle", "since": at, "failure": word }),
        )
        .expect("decoded");
        assert_eq!(event.to_journal_data()["failure"], json!(word));
    }
}

// Scenario: Error path — an unknown failure word is refused (SVC-WK-2)
// spec: ordin-desktop/components/ServiceApi#SVC-WK-2
#[test]
fn error_path_unknown_failure_word_is_refused() {
    let err = ServiceEvent::from_journal(
        "ordin_turn_changed",
        json!({ "workspace_id": "0192a1c5-0000-7000-8000-000000000001", "state": "idle",
                "since": "2026-02-10T12:00:00.000Z", "failure": "whatever" }),
    )
    .unwrap_err();
    assert_eq!(err.code, "SVC_EVENT_INVALID");
}

// Scenario: Edge case — failure on a working event is refused (SVC-WK-2)
// spec: ordin-desktop/components/ServiceApi#SVC-WK-2
#[test]
fn edge_case_failure_on_a_working_event_is_refused() {
    let err = ServiceEvent::from_journal(
        "ordin_turn_changed",
        json!({ "workspace_id": "0192a1c5-0000-7000-8000-000000000001", "state": "working",
                "since": "2026-02-10T12:00:00.000Z", "failure": "lost" }),
    )
    .unwrap_err();
    assert_eq!(err.code, "SVC_EVENT_INVALID");
}

// Scenario: Contract — runs.try_again starts a stopped run's task again (SVC-TA-1)
// spec: ordin-desktop/components/ServiceApi#SVC-TA-1
#[test]
fn contract_runs_try_again_is_a_change_command_of_scope_any() {
    assert_in_catalogue(&["runs.try_again"]);
    let meta = command("runs.try_again").expect("in the catalogue");
    assert_eq!(meta.module, "runs");
    assert_eq!(meta.effect, Effect::Change);
    assert_eq!(meta.budget, Budget::Interactive);
    let run = "0192a0f1-3333-7444-8555-666677778888";
    let accepted = accept_local(
        "runs.try_again",
        json!({ "workspace_id": WS, "run_id": run }),
    );
    assert!(accepted.is_ok());
    let unknown = accept_local(
        "runs.try_again",
        json!({ "workspace_id": WS, "run_id": run, "task": "again" }),
    );
    assert!(unknown.is_err(), "unknown fields are refused");
}

// ---- ADR-118, ADR-120 ----

// spec: ordin-desktop/components/ServiceApi#SVC-TR-1
// spec: ordin-desktop/components/ServiceApi#SVC-TR-3
// Scenario: Happy path — the diagram command is a read
#[test]
fn happy_path_the_diagram_command_is_a_read() {
    let names = [
        "memory.vocabulary",
        "memory.rename_term",
        "memory.merge_term",
        "memory.keep_conflict_side",
        "memory.passages",
        "memory.diagram",
    ];
    assert_in_catalogue(&names);
    for name in ["memory.vocabulary", "memory.passages", "memory.diagram"] {
        let meta = command(name).expect("the row");
        assert_eq!(meta.effect, Effect::Read, "{name}");
        assert!(!PERSON_ONLY_COMMANDS.contains(&name), "{name}");
    }
    assert!(accept_local("memory.diagram", json!({ "workspace_id": WS })).is_ok());
}

// Scenario: Error — a person-only command from an agent's caller
#[test]
fn error_a_person_only_command_from_an_agents_caller() {
    for name in [
        "memory.rename_term",
        "memory.merge_term",
        "memory.keep_conflict_side",
    ] {
        assert!(PERSON_ONLY_COMMANDS.contains(&name), "{name}");
        assert_eq!(
            command(name).expect("the row").effect,
            Effect::Change,
            "{name}"
        );
    }
}

// spec: ordin-desktop/components/ServiceApi#SVC-TOP-1
// Scenario: Happy path — the topic commands are in the catalogue, the set is the person's alone
#[test]
fn happy_path_the_topic_commands_and_the_persons_set() {
    assert_in_catalogue(&["memory.thing_topics", "memory.set_thing_topic"]);
    let read = command("memory.thing_topics").expect("the row");
    assert_eq!(read.effect, Effect::Read);
    assert!(!PERSON_ONLY_COMMANDS.contains(&"memory.thing_topics"));
    let set = command("memory.set_thing_topic").expect("the row");
    assert_eq!(set.effect, Effect::Change);
    assert!(PERSON_ONLY_COMMANDS.contains(&"memory.set_thing_topic"));
    assert!(accept_local("memory.thing_topics", json!({ "workspace_id": WS })).is_ok());
    let thing = "entity:0192a0f1-3333-7444-8555-666677778888";
    assert!(accept_local(
        "memory.set_thing_topic",
        json!({ "workspace_id": WS, "id": thing, "topic": "Funding" })
    )
    .is_ok());
    assert!(accept_local(
        "memory.set_thing_topic",
        json!({ "workspace_id": WS, "id": thing, "topic": null })
    )
    .is_ok());
    // Error — a topic longer than 40 characters is refused at the boundary.
    assert!(accept_local(
        "memory.set_thing_topic",
        json!({ "workspace_id": WS, "id": thing, "topic": "t".repeat(41) })
    )
    .is_err());
    assert!(accept_local(
        "memory.set_thing_topic",
        json!({ "workspace_id": WS, "id": thing, "topic": "   " })
    )
    .is_err());
}

// spec: ordin-desktop/components/ServiceApi#SVC-TR-2
#[test]
fn memory_correct_takes_the_object_and_refuses_a_statement() {
    assert!(accept_local(
        "memory.correct",
        json!({ "id": OTHER, "object": { "thing": { "name": "Ana Silva" } } }),
    )
    .is_ok());
    let refusal = refused(
        "memory.correct",
        json!({ "id": OTHER, "statement": "Kestrel moved." }),
    );
    assert_eq!(refusal.code, "SVC_INPUT_INVALID");
}

// ---- ADR-119 ----

const AGENT: &str = "0192a0f9-aaaa-7bbb-8ccc-ddddeeeeffff";
const SUMMARISE: &str = "urn:ordin:default:commands:documents:summarise-document";

// Scenario: Contract — runs.start_task is in the catalogue (SVC-TF-1)
// spec: ordin-desktop/components/ServiceApi#SVC-TF-1
#[test]
fn contract_runs_start_task_is_in_the_catalogue() {
    assert_in_catalogue(&["runs.start_task"]);
    let meta = command("runs.start_task").expect("in the catalogue");
    assert_eq!(meta.module, "runs");
    assert_eq!(meta.effect, Effect::Change);
    assert_eq!(meta.budget, Budget::Interactive);
    let base = json!({ "workspace_id": WS, "agent_instance_id": AGENT, "command_id": SUMMARISE, "values": [] });
    assert!(accept_local("runs.start_task", base.clone()).is_ok());
    let mut with_block = base.clone();
    with_block["block_id"] = json!("0192a0f1-3333-7444-8555-666677778888");
    assert!(accept_local("runs.start_task", with_block).is_ok());
    let mut unknown = base;
    unknown["text"] = json!("summarise it");
    assert_eq!(
        refused("runs.start_task", unknown).code,
        "SVC_INPUT_INVALID"
    );
}

// Scenario: Happy path — the document agent summarises a document (SVC-TF-1)
#[test]
fn happy_path_the_document_agent_summarises_a_document() {
    let input = json!({
        "workspace_id": WS,
        "agent_instance_id": AGENT,
        "command_id": SUMMARISE,
        "values": [
            { "name": "document", "kind": "document",
              "document": { "kind": "place_file", "place_id": OTHER, "relative_path": "plans/strategy.pdf" } },
            { "name": "length", "kind": "choice", "choice": "One page" }
        ]
    });
    assert!(accept_local("runs.start_task", input).is_ok());
    let started: commands::runs::RunsStartTaskResult =
        serde_json::from_value(json!({ "kind": "started", "run_id": OTHER })).unwrap();
    assert!(matches!(
        started,
        commands::runs::RunsStartTaskResult::Started { .. }
    ));
}

// Scenario: Error — a required field left empty (SVC-TF-1)
#[test]
fn error_a_required_field_left_empty_is_the_owners_refused() {
    let refused = commands::runs::RunsStartTaskResult::Refused {
        problems: vec![commands::runs::TaskInputProblem {
            name: "document".into(),
            problem: commands::runs::TaskProblem::RequiredEmpty,
            document: None,
        }],
    };
    assert_eq!(
        serde_json::to_value(&refused).unwrap(),
        json!({ "kind": "refused", "problems": [{ "name": "document", "problem": "required_empty" }] })
    );
}

// Scenario: Error — a ContentRef that is not a workspace file (SVC-TF-1)
#[test]
fn error_a_content_ref_that_is_not_a_workspace_file() {
    let input = json!({
        "workspace_id": WS,
        "agent_instance_id": AGENT,
        "command_id": SUMMARISE,
        "values": [
            { "name": "document", "kind": "document",
              "document": { "kind": "artefact", "artefact_id": OTHER } }
        ]
    });
    assert_eq!(refused("runs.start_task", input).code, "SVC_INPUT_INVALID");
}

// The field rules the Service API checks before the owner runs (SVC-TF-1).
#[test]
fn edge_runs_start_task_field_rules() {
    let with = |values: Value| json!({ "workspace_id": WS, "agent_instance_id": AGENT, "command_id": SUMMARISE, "values": values });
    let text = |name: &str, text: &str| json!({ "name": name, "kind": "text", "text": text });
    // Two values with one name.
    assert!(
        refused(
            "runs.start_task",
            with(json!([text("a", "x"), text("a", "y")]))
        )
        .code
            == "SVC_INPUT_INVALID"
    );
    // Nine values.
    let nine: Vec<Value> = (0..9).map(|i| text(&format!("v{i}"), "x")).collect();
    assert!(accept_local("runs.start_task", with(json!(nine))).is_err());
    // A name that is no input name.
    assert!(accept_local("runs.start_task", with(json!([text("Plan", "x")]))).is_err());
    // Text over 4,000 characters; a choice over 60.
    assert!(accept_local(
        "runs.start_task",
        with(json!([text("a", &"x".repeat(4001))]))
    )
    .is_err());
    assert!(accept_local(
        "runs.start_task",
        with(json!([text("a", &"x".repeat(4000))]))
    )
    .is_ok());
    assert!(accept_local(
        "runs.start_task",
        with(json!([{ "name": "c", "kind": "choice", "choice": "x".repeat(61) }]))
    )
    .is_err());
    // More than 20 documents.
    let doc = json!({ "kind": "place_file", "place_id": OTHER, "relative_path": "a.md" });
    let docs: Vec<Value> = (0..21).map(|_| doc.clone()).collect();
    assert!(accept_local(
        "runs.start_task",
        with(json!([{ "name": "d", "kind": "documents", "documents": docs }]))
    )
    .is_err());
    // An empty command id.
    let mut empty = with(json!([]));
    empty["command_id"] = json!("");
    assert!(accept_local("runs.start_task", empty).is_err());
}

// Scenario: Security — starting a task from a form is the person's alone (SVC-TF-1)
#[test]
fn security_starting_a_task_from_a_form_is_the_persons_alone() {
    assert_person_only(&["runs.start_task"]);
}

// Scenario: Contract — agents.list carries task forms (SVC-TF-2)
// spec: ordin-desktop/components/ServiceApi#SVC-TF-2
#[test]
fn contract_agents_list_carries_task_forms() {
    let form: commands::agents::TaskForm = serde_json::from_value(json!({
        "command_id": SUMMARISE,
        "title": "Summarise a document",
        "description": "Summarises one document.",
        "inputs": [
            { "name": "document", "label": "Document to summarise", "kind": "document", "required": true,
              "hint": null, "choices": [], "max": null, "default": null },
            { "name": "length", "label": "Length", "kind": "choice", "required": true, "hint": null,
              "choices": ["A few lines", "One page"], "max": null, "default": "One page" }
        ],
        "argument_label": null,
        "startable": true
    }))
    .unwrap();
    assert_eq!(form.inputs.as_ref().unwrap().len(), 2);
    let schema = json_schemas();
    let kinds = schema.to_string();
    for kind in [
        "short_text",
        "long_text",
        "document",
        "documents",
        "choice",
        "number",
        "date",
    ] {
        assert!(kinds.contains(&format!("\"{kind}\"")), "{kind}");
    }
    let bad: Result<commands::agents::TaskInputKind, _> = serde_json::from_value(json!("file"));
    assert!(bad.is_err());
}

// WIRE-TF-1: a task form's agent must be its target's.
// spec: ordin-desktop/phase-2c-shared-types-wire#WIRE-TF-1
#[test]
fn wire_a_task_form_block_parses_and_carries_its_task() {
    let block: Block = serde_json::from_value(json!({"kind":"form","title":"Apply a plan phase","verb":"Apply a plan phase","target":{"kind":"agent_instance","agent_instance_id":AGENT},"command":"/apply","task":{"agent_instance_id":AGENT,"command_id":"urn:ordin:default:commands:lifecycle:apply"},"fields":[{"name":"plan","label":"Plan","required":true,"input":"document","value":{"kind":"place_file","place_id":OTHER,"relative_path":"plans/03-key-rotation.md"},"filled_by_ordin":true},{"name":"sources","label":"Sources","required":false,"input":"documents","value":[],"filled_by_ordin":false},{"name":"phase","label":"Phase number","required":true,"input":"text","value":"2","placeholder":null,"filled_by_ordin":true}]})).unwrap();
    let Block::Form(form) = block else {
        panic!("a form")
    };
    assert_eq!(
        form.task.as_ref().map(|t| t.command_id.as_str()),
        Some("urn:ordin:default:commands:lifecycle:apply")
    );
    assert!(matches!(form.fields[1].input, FormInput::Documents { .. }));
}

// ---- ADR-121 ----

/// The commands of SVC-TW-1, with the effect its table states (eleven since the amendment of
/// January 2026, the user's decision, added `results_choices`).
const TEAM_WORKSPACE_COMMANDS: [(&str, Effect); 11] = [
    ("team_knowledge.workspace_share_preview", Effect::Read),
    ("team_knowledge.share_workspace", Effect::Change),
    ("team_knowledge.workspace_open_preview", Effect::Read),
    ("team_knowledge.open_workspace", Effect::Change),
    ("team_knowledge.pending_grants", Effect::Read),
    ("team_knowledge.allow_grant", Effect::Change),
    ("team_knowledge.decline_grant", Effect::Change),
    ("team_knowledge.activity", Effect::Read),
    ("team_knowledge.results_choices", Effect::Read),
    ("team_knowledge.set_results_place", Effect::Change),
    ("team_knowledge.leave_workspace", Effect::Change),
];

const TEAM_URL: &str = "https://github.com/acme/supplier-team";

// Scenario: Contract — the ten commands are in the catalogue (SVC-TW-1)
// spec: ordin-desktop/components/ServiceApi#SVC-TW-1
#[test]
fn contract_the_ten_commands_are_in_the_catalogue() {
    let names: Vec<&str> = TEAM_WORKSPACE_COMMANDS.iter().map(|(n, _)| *n).collect();
    assert_in_catalogue(&names);
    for (name, effect) in TEAM_WORKSPACE_COMMANDS {
        let meta = command(name).expect("the row");
        assert_eq!(meta.module, "team_knowledge", "{name}");
        assert_eq!(meta.scope, Scope::Local, "{name}");
        assert_eq!(meta.budget, Budget::Interactive, "{name}");
        assert_eq!(meta.effect, effect, "{name}");
    }
    // None duplicates share or get: both keep their one row each.
    for kept in ["team_knowledge.share", "team_knowledge.get"] {
        assert!(!names.contains(&kept), "{kept}");
        assert_eq!(
            CATALOGUE.iter().filter(|m| m.name == kept).count(),
            1,
            "{kept}"
        );
    }
}

// Scenario: Security — allowing a colleague's agent is the person's alone (SVC-TW-2)
// spec: ordin-desktop/components/ServiceApi#SVC-TW-2
#[test]
fn security_allowing_a_colleagues_agent_is_the_persons_alone() {
    assert_person_only(&[
        "team_knowledge.allow_grant",
        "team_knowledge.decline_grant",
        "team_knowledge.open_workspace",
    ]);
    // The other seven are not person-only.
    for (name, _) in TEAM_WORKSPACE_COMMANDS {
        let person_only = matches!(
            name,
            "team_knowledge.allow_grant"
                | "team_knowledge.decline_grant"
                | "team_knowledge.open_workspace"
        );
        assert_eq!(PERSON_ONLY_COMMANDS.contains(&name), person_only, "{name}");
    }
}

// Scenario: Error — an unknown field (SVC-TW-1)
#[tokio::test]
async fn error_an_unknown_field_in_open_workspace() {
    let api = Mock::answering(json!({}));
    let input =
        json!({"url": TEAM_URL, "branch": "main", "path": "knowledge", "name": "Q3", "token": "x"});
    let (_, json) = handle_local(&api, "team_knowledge.open_workspace", input).await;
    assert_eq!(json["error"]["code"], "SVC_INPUT_INVALID");
    assert!(api.calls().is_empty());
}

// SVC-TW-1: the length checks run here, before the owner.
#[tokio::test]
async fn error_a_name_of_spaces_only_never_reaches_the_owner() {
    let api = Mock::answering(json!({}));
    let input = json!({"url": TEAM_URL, "branch": "main", "path": "knowledge", "name": "   "});
    let (_, json) = handle_local(&api, "team_knowledge.open_workspace", input).await;
    assert_eq!(json["error"]["code"], "SVC_INPUT_INVALID");
    assert!(api.calls().is_empty());
    let refusal = refused(
        "team_knowledge.workspace_open_preview",
        json!({"url": TEAM_URL, "branch": "main", "path": "knowledge/../other"}),
    );
    assert_eq!(
        (refusal.code, refusal.at.as_deref()),
        ("SVC_INPUT_INVALID", Some("/input/path"))
    );
}

// Scenario: Edge — not offered over the Remote API (SVC-TW-1)
#[tokio::test]
async fn edge_not_offered_over_the_remote_api() {
    let api = Mock::answering(json!({}));
    let input = json!({"ws": WS, "choice": {"kind": "link", "source_link_id": OTHER}, "results": {"kind": "team_folder"}});
    let body = envelope("team_knowledge.share_workspace", input);
    let (_, json) = handle_with(&api, &body, "team_knowledge.share_workspace", paired(), 10).await;
    assert_eq!(json["error"]["code"], "SVC_COMMAND_LOCAL_ONLY");
    assert!(api.calls().is_empty());
    // Every one of the ten, whatever its input.
    for (name, _) in TEAM_WORKSPACE_COMMANDS {
        let refusal =
            accept_with(&envelope(name, json!({"ws": WS})), name, paired()).expect_err("refused");
        assert_eq!(refusal.code, "SVC_COMMAND_LOCAL_ONLY", "{name}");
    }
    // The status stays offered, so a personal server answers it (without `team_workspace`).
    assert!(accept_with(
        &envelope("team_knowledge.status", json!({"ws": WS})),
        "team_knowledge.status",
        paired()
    )
    .is_ok());
}

// Scenario: Edge — a build without the switch (SVC-TW-1)
#[tokio::test]
async fn edge_a_build_without_the_team_knowledge_switch() {
    let api = no_switch_desktop(json!({}));
    let input = json!({"url": TEAM_URL, "branch": "main", "path": "knowledge"});
    let (_, json) = handle_local(&api, "team_knowledge.workspace_open_preview", input).await;
    assert_eq!(json["error"]["code"], "SVC_NOT_IN_THIS_VERSION");
    assert!(api.calls().is_empty());
}

// SVC-TW-1: a checked input reaches the owner's method and its answer comes back unchanged.
#[tokio::test]
async fn happy_path_opening_a_team_workspace_reaches_the_owner() {
    let status = json!({
        "workspace_id": OTHER, "binding": null, "header_line": null, "available": null, "to_share": null,
        "held_for_check": 0, "waiting_for_review": null, "problems": [], "share_unavailable": null,
        "last_checked_at": null, "folder_large": false, "busy": "opening", "last_get": null,
        "last_share": null, "last_error": null, "own_folder_id": null, "folders": [],
        "workspace_facts": 0, "workspace_large": false, "last_recall_check": null, "descriptions": [],
        "team_workspace": null
    });
    let api = Mock::answering(json!({"workspace_id": OTHER, "status": status}));
    let input = json!({"url": TEAM_URL, "branch": "main", "path": "knowledge", "name": "  Q3 supplier review "});
    let (_, json) = handle_local(&api, "team_knowledge.open_workspace", input).await;
    assert_eq!(json["result"]["status"]["busy"], "opening", "{json}");
    assert_eq!(api.calls(), ["team_knowledge_open_workspace"]);
    let page = accept_local(
        "team_knowledge.activity",
        json!({"ws": WS, "cursor": "x".repeat(1025)}),
    )
    .expect_err("a cursor over 1,024 characters");
    assert_eq!(page.code, "SRV_BAD_CURSOR");
}

// Scenario: Contract — diagnostics.clear_logs is a local change only the person can send (SVC-LOG-1)
// spec: ordin-desktop/components/ServiceApi#SVC-LOG-1
#[test]
fn contract_diagnostics_clear_logs_is_a_local_person_only_change() {
    assert_in_catalogue(&["diagnostics.clear_logs"]);
    let meta = command("diagnostics.clear_logs").expect("in the catalogue");
    assert_eq!(meta.module, "diagnostics");
    assert_eq!(meta.scope, Scope::Local);
    assert_eq!(meta.effect, Effect::Change);
    assert_eq!(meta.budget, Budget::Interactive);
    assert!(PERSON_ONLY_COMMANDS.contains(&"diagnostics.clear_logs"));
    assert!(accept_local("diagnostics.clear_logs", json!({})).is_ok());
    let cleared: commands::LogsCleared =
        serde_json::from_value(json!({ "deleted_files": 3 })).expect("the result's wire form");
    assert_eq!(cleared.deleted_files, 3);
}

// Scenario: Contract — app.open_web_page takes a named page, never an address (SVC-WEB-1)
// spec: ordin-desktop/components/ServiceApi#SVC-WEB-1
#[test]
fn contract_app_open_web_page_takes_a_named_page_never_an_address() {
    assert_in_catalogue(&["app.open_web_page"]);
    let meta = command("app.open_web_page").expect("in the catalogue");
    assert_eq!(meta.module, "app");
    assert_eq!(meta.scope, Scope::Local);
    assert_eq!(meta.effect, Effect::Change);
    assert_eq!(meta.budget, Budget::Interactive);
    assert!(PERSON_ONLY_COMMANDS.contains(&"app.open_web_page"));
    for page in [
        "telegram_botfather",
        "atlassian_api_tokens",
        "claude_code_install",
        "github_tokens",
    ] {
        assert!(
            accept_local("app.open_web_page", json!({ "page": page })).is_ok(),
            "{page}"
        );
    }
    for bad in [
        json!({ "page": "https://example.com" }),
        json!({ "page": "telegram_botfather", "url": "https://example.com" }),
        json!({}),
    ] {
        let refused = accept_local("app.open_web_page", bad.clone()).expect_err("refused");
        assert_eq!(refused.code, "SVC_INPUT_INVALID", "{bad}");
    }
}

// Scenario: Contract — Settings › Agents and models reads and changes the person's own choices (SVC-AGM-1)
// spec: ordin-desktop/components/ServiceApi#SVC-AGM-1
#[test]
fn contract_agents_and_models_reads_and_changes_the_persons_choices() {
    assert_in_catalogue(&["app.agent_settings", "app.change_agent_setting"]);
    let read = command("app.agent_settings").expect("in the catalogue");
    assert_eq!(
        (read.module, read.scope, read.effect, read.budget),
        ("app", Scope::Local, Effect::Read, Budget::Interactive)
    );
    let change = command("app.change_agent_setting").expect("in the catalogue");
    assert_eq!(
        (change.module, change.scope, change.effect, change.budget),
        ("app", Scope::Local, Effect::Change, Budget::Interactive)
    );
    assert!(accept_local("app.agent_settings", json!({})).is_ok());
    for good in [
        json!({ "change": "harness", "harness": "copilot" }),
        json!({ "change": "harness", "harness": null }),
        json!({ "change": "model", "harness": "claude_code", "level": "standard", "model": "claude-sonnet-4.5" }),
        json!({ "change": "model", "harness": "copilot", "level": "smaller", "model": null }),
        json!({ "change": "effort", "harness": "claude_code", "kind": "code", "effort": "high" }),
        json!({ "change": "effort", "harness": "claude_code", "kind": "talking", "effort": null }),
    ] {
        assert!(
            accept_local("app.change_agent_setting", good.clone()).is_ok(),
            "{good}"
        );
    }
    for bad in [
        json!({ "change": "harness", "harness": "other" }),
        json!({ "change": "model", "harness": "claude_code", "level": "automatic", "model": "opus" }),
        json!({ "change": "model", "harness": "claude_code", "level": "standard", "model": "two words" }),
        json!({ "change": "model", "harness": "claude_code", "level": "standard", "model": "" }),
        json!({ "change": "model", "harness": "claude_code", "level": "standard", "model": "a".repeat(101) }),
        json!({ "change": "effort", "harness": "claude_code", "kind": "chatting", "effort": "high" }),
        json!({ "change": "effort", "harness": "claude_code", "kind": "code", "effort": "a".repeat(17) }),
        json!({ "change": "other" }),
    ] {
        let refused = accept_local("app.change_agent_setting", bad.clone()).expect_err("refused");
        assert_eq!(refused.code, "SVC_INPUT_INVALID", "{bad}");
    }
    let view: commands::AgentSettingsView = serde_json::from_value(json!({
        "organisation_harness": "claude_code",
        "harness_in_use": "claude_code",
        "harnesses": [{
            "harness": "claude_code",
            "readiness": "ready",
            "models": [{ "level": "standard", "default_model": "sonnet" }],
            "effort_levels": ["low", "high"],
            "effort": [{ "kind": "code", "chosen": "high" }]
        }]
    }))
    .expect("the result's wire form");
    assert_eq!(view.chosen_harness, None);
    assert_eq!(view.harnesses[0].effort[0].chosen.as_deref(), Some("high"));
}

// Scenario: Edge case — a person who takes time in the save dialog is not cut off (SVC-R1-10)
// spec: ordin-desktop/components/ServiceApi#SVC-R1-10
#[test]
fn edge_case_the_save_dialog_commands_wait_for_the_person() {
    for name in ["diagnostics.support_export", "files.save_copy"] {
        assert_eq!(
            command(name).expect("in the catalogue").budget,
            Budget::WaitsForPerson,
            "{name}"
        );
    }
}

// Scenario: Contract — a dashboard is saved as a file, or added to a presentation, on this computer (SVC-DBX-1)
// spec: ordin-desktop/components/ServiceApi#SVC-DBX-1
#[test]
fn contract_a_dashboard_is_exported_on_this_computer() {
    assert_in_catalogue(&["dashboards.export", "dashboards.add_to_presentation"]);
    for name in ["dashboards.export", "dashboards.add_to_presentation"] {
        let meta = command(name).expect("in the catalogue");
        assert_eq!(meta.scope, Scope::Local, "{name}");
        assert_eq!(meta.effect, Effect::Change, "{name}");
        assert_eq!(meta.budget, Budget::WaitsForPerson, "{name}");
    }
    for format in ["pdf", "pptx", "xlsx", "docx"] {
        assert!(
            accept_local(
                "dashboards.export",
                json!({ "dashboard_id": OTHER, "format": format })
            )
            .is_ok(),
            "{format}"
        );
    }
    for bad in [
        json!({ "dashboard_id": OTHER, "format": "odt" }),
        json!({ "dashboard_id": OTHER }),
        json!({ "dashboard_id": OTHER, "format": "pdf", "path": "/tmp/x.pdf" }),
    ] {
        let refused = accept_local("dashboards.export", bad.clone()).expect_err("refused");
        assert_eq!(refused.code, "SVC_INPUT_INVALID", "{bad}");
    }
    let refused = accept_local(
        "dashboards.add_to_presentation",
        json!({ "dashboard_id": OTHER, "path": "/tmp/deck.pptx" }),
    )
    .expect_err("refused");
    assert_eq!(refused.code, "SVC_INPUT_INVALID");
}

// Scenario: Contract — a knowledge page is saved as a PDF or Word document on this computer (SVC-KEX-1;
// amended January 2026; user decision; Approved by the user January 2026)
// spec: ordin-desktop/components/ServiceApi#SVC-KEX-1
#[test]
fn contract_a_knowledge_page_is_exported_on_this_computer() {
    assert_in_catalogue(&["knowledge.export"]);
    let meta = command("knowledge.export").expect("in the catalogue");
    assert_eq!(meta.scope, Scope::Local);
    assert_eq!(meta.effect, Effect::Change);
    assert_eq!(meta.budget, Budget::WaitsForPerson);
    for format in ["pdf", "docx"] {
        assert!(
            accept_local(
                "knowledge.export",
                json!({ "page_id": OTHER, "format": format })
            )
            .is_ok(),
            "{format}"
        );
    }
    // The program reads the page itself: no content, title or path crosses, and only the two formats.
    for bad in [
        json!({ "page_id": OTHER, "format": "pptx" }),
        json!({ "page_id": OTHER }),
        json!({ "page_id": OTHER, "format": "pdf", "path": "/tmp/x.pdf" }),
        json!({ "page_id": OTHER, "format": "docx", "body_markdown": "# Hi" }),
    ] {
        let refused = accept_local("knowledge.export", bad.clone()).expect_err("refused");
        assert_eq!(refused.code, "SVC_INPUT_INVALID", "{bad}");
    }
}

// Scenario: Contract — GitHub with an SSH key: the keys listed, made, chosen and checked on this
// computer only (SVC-SSH-1; amended January 2026; user decision; Approved by the user January 2026)
// spec: ordin-desktop/components/ServiceApi#SVC-SSH-1
#[test]
fn contract_the_ssh_key_commands_are_local_and_person_only() {
    let names = [
        "app.ssh_keys",
        "app.create_ssh_key",
        "app.choose_ssh_key",
        "app.check_ssh_key",
    ];
    assert_in_catalogue(&names);
    for name in names {
        let meta = command(name).expect("in the catalogue");
        assert_eq!(meta.scope, Scope::Local, "{name}");
        assert_eq!(meta.budget, Budget::Interactive, "{name}");
    }
    for name in ["app.create_ssh_key", "app.choose_ssh_key"] {
        assert_eq!(command(name).unwrap().effect, Effect::Change, "{name}");
        assert!(PERSON_ONLY_COMMANDS.contains(&name), "{name}");
    }
    for good in [
        json!({ "path": "/home/sam/.ssh/id_ed25519" }),
        json!({ "path": null }),
    ] {
        assert!(
            accept_local("app.choose_ssh_key", good.clone()).is_ok(),
            "{good}"
        );
    }
    for bad in [
        json!({ "path": "" }),
        json!({ "path": "x".repeat(4097) }),
        json!({ "path": "/k", "key": "PRIVATE" }),
    ] {
        let refused = accept_local("app.choose_ssh_key", bad.clone()).expect_err("refused");
        assert_eq!(refused.code, "SVC_INPUT_INVALID");
    }
}

// Scenario: Contract — Confluence connected with an API token: two local commands only the person can send,
// and the token is never echoed (SVC-CONF-TOKEN-1; amended January 2026; user decision; Approved by the
// user January 2026)
// spec: ordin-desktop/components/ServiceApi#SVC-CONF-TOKEN-1
#[tokio::test]
async fn contract_confluence_connects_with_an_api_token() {
    let names = [
        "confluence.connect_token",
        "confluence.connect_with_jira",
        "confluence.replace_token",
    ];
    assert_in_catalogue(&names);
    for name in names {
        let meta = command(name).expect("in the catalogue");
        assert_eq!(meta.module, "confluence", "{name}");
        assert_eq!(meta.scope, Scope::Local, "{name}");
        assert_eq!(meta.effect, Effect::Change, "{name}");
        assert_eq!(meta.budget, Budget::Interactive, "{name}");
        assert!(PERSON_ONLY_COMMANDS.contains(&name), "{name}");
    }
    assert!(accept_local(
        "confluence.connect_token",
        json!({ "site": "acme.atlassian.net", "email": "sam@acme.com", "token": "t" })
    )
    .is_ok());
    assert!(accept_local("confluence.connect_with_jira", json!({})).is_ok());
    for bad in [
        json!({ "site": "bad host", "email": "sam@acme.com", "token": "t" }),
        json!({ "site": "acme.atlassian.net", "email": "sam", "token": "t" }),
        json!({ "site": "acme.atlassian.net", "email": "sam@acme.com", "token": "" }),
        json!({ "site": "acme.atlassian.net", "email": "sam@acme.com" }),
        json!({ "site": "acme.atlassian.net", "email": "sam@acme.com", "token": "t", "password": "p" }),
    ] {
        let refused = accept_local("confluence.connect_token", bad.clone()).expect_err("refused");
        assert_eq!(refused.code, "SVC_INPUT_INVALID", "{bad}");
    }
    // SVC-CONF-TOKEN-2: only the token, 1–1,024 characters.
    assert!(accept_local("confluence.replace_token", json!({ "token": "t" })).is_ok());
    for bad in [
        json!({}),
        json!({ "token": "" }),
        json!({ "token": "t", "site": "acme.atlassian.net" }),
    ] {
        let refused = accept_local("confluence.replace_token", bad.clone()).expect_err("refused");
        assert_eq!(refused.code, "SVC_INPUT_INVALID", "{bad}");
    }
    assert_eq!(
        accept_local("confluence.connect_with_jira", json!({ "token": "t" }))
            .expect_err("refused")
            .code,
        "SVC_INPUT_INVALID"
    );
    // A refused input never echoes the token.
    let token = "ATATT3xFfGF0-secret-confluence-token";
    let api = Mock::answering(json!({}));
    let input = json!({ "site": "acme.atlassian.net", "email": "x", "token": token });
    let (reply, json) = handle_local(&api, "confluence.connect_token", input).await;
    assert_eq!(json["error"]["code"], "SVC_INPUT_INVALID");
    assert!(!reply.json.contains("secret"));
    assert!(api.calls().is_empty());
    let user: commands::confluence::ConfluenceUser = serde_json::from_value(
        json!({ "account_id": "5b10a2844c20165700ede21g", "display_name": "Sam Lee" }),
    )
    .expect("the result's wire form");
    assert_eq!(user.display_name, "Sam Lee");
}

// ---- SVC-CHO-1: choosing the assistant at first start ----

// Scenario: Contract — the command is in the catalogue as written
// spec: ordin-desktop/components/ServiceApi#SVC-CHO-1
#[test]
fn svc_cho_contract_the_command_is_in_the_catalogue_as_written() {
    assert_in_catalogue(&["setup.choose_harness"]);
    let meta = command("setup.choose_harness").expect("row");
    assert_eq!(meta.scope, Scope::Local);
    assert_eq!(meta.effect, Effect::Change);
    assert_eq!(meta.budget, Budget::Interactive);
    assert!(PERSON_ONLY_COMMANDS.contains(&"setup.choose_harness"));
    for harness in ["claude_code", "copilot_cli"] {
        assert!(
            accept_local("setup.choose_harness", json!({ "harness": harness })).is_ok(),
            "{harness}"
        );
    }
    let result: commands::setup::ChooseHarnessResult =
        serde_json::from_value(json!({ "restarting": true })).expect("the result's wire form");
    assert!(result.restarting);
}

// Scenario: Error path — an unknown harness is refused at the boundary
// spec: ordin-desktop/components/ServiceApi#SVC-CHO-1
#[test]
fn svc_cho_error_path_an_unknown_harness_is_refused_at_the_boundary() {
    let refusal = refused("setup.choose_harness", json!({ "harness": "gemini" }));
    assert_eq!(
        (refusal.code, refusal.at.as_deref()),
        ("SVC_INPUT_INVALID", Some("/input/harness"))
    );
    let extra = refused(
        "setup.choose_harness",
        json!({ "harness": "copilot_cli", "restart": false }),
    );
    assert_eq!(extra.code, "SVC_INPUT_INVALID");
}

// ---- SVC-NKP-1 (amendment 2026-02-12) ----

// Scenario: Edge case — the removed command is unknown
// spec: ordin-desktop/components/ServiceApi#SVC-NKP-1
#[test]
fn svc_nkp_edge_case_the_removed_command_is_unknown() {
    assert!(command("ordin.prepare_start_fresh").is_none());
    let refusal = refused("ordin.prepare_start_fresh", json!({ "workspace_id": WS }));
    assert_eq!(refusal.code, "SVC_COMMAND_UNKNOWN");
    assert_eq!(CATALOGUE.len(), ROWS);
    let mut names: Vec<_> = CATALOGUE.iter().map(|m| m.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), ROWS, "names are unique");
}

// ---- plan 10 Phase 9: the pages of a workspace changed ----

// Scenario: The event names the workspace
// spec: ordin-desktop/components/ServiceApi#SVC-PC-1
#[test]
fn happy_path_knowledge_pages_changed_names_the_workspace() {
    let event =
        ServiceEvent::from_journal("knowledge_pages_changed", json!({"workspace_id": WS})).unwrap();
    assert_eq!(event.kind(), EventKind::KnowledgePagesChanged);
    assert_eq!(event.kind().as_str(), "knowledge_pages_changed");
    assert_eq!(event.to_journal_data(), json!({"workspace_id": WS}));
}

// Scenario: Edge case — a missing workspace is refused
// spec: ordin-desktop/components/ServiceApi#SVC-PC-1
#[test]
fn edge_case_knowledge_pages_changed_without_a_workspace_is_refused() {
    let err = ServiceEvent::from_journal("knowledge_pages_changed", json!({})).unwrap_err();
    assert_eq!(err.code, "SVC_EVENT_INVALID");
}

// ---- plan 12 Phase 5: the person sends their own edit back ----

// spec: ordin-desktop/components/ServiceApi#SVC-SB-1
// Scenario: The catalogue grows by two
#[test]
fn svc_sb_1_the_send_back_rows_are_in_the_catalogue() {
    assert_in_catalogue(&["workspaces.working_copy_item_at", "push.send_back"]);
    let read = command("workspaces.working_copy_item_at").expect("the row");
    assert_eq!(read.effect, Effect::Read);
    let send = command("push.send_back").expect("the row");
    assert_eq!(send.effect, Effect::Change);
    assert_eq!(send.budget, Budget::Interactive);
}

// spec: ordin-desktop/components/ServiceApi#SVC-SB-1
#[test]
fn svc_sb_1_send_back_inputs_are_checked() {
    let ok = json!({"place_id": WS, "path": "Rates.confluence.xhtml", "summary": "Rates for 2026"});
    assert!(accept_local("push.send_back", ok.clone()).is_ok());
    for path in ["", "/Rates.confluence.xhtml", "../Rates.confluence.xhtml"] {
        let mut input = ok.clone();
        input["path"] = json!(path);
        assert_eq!(
            refused("push.send_back", input).code,
            "SVC_INPUT_INVALID",
            "{path:?}"
        );
    }
    let mut extra = ok;
    extra["run_id"] = json!(WS);
    assert_eq!(refused("push.send_back", extra).code, "SVC_INPUT_INVALID");
    assert!(accept_local(
        "workspaces.working_copy_item_at",
        json!({"place_id": WS, "path": "Rates.confluence.xhtml"})
    )
    .is_ok());
    assert_eq!(
        refused(
            "workspaces.working_copy_item_at",
            json!({"place_id": WS, "path": ""})
        )
        .code,
        "SVC_INPUT_INVALID"
    );
}

// Added 2026-02-28 (user decision): Run on the workflow's screen starts at once; its facts come first.
// spec: ordin-desktop/components/ServiceApi#workflows.start
#[test]
fn contract_workflows_start_and_run_facts() {
    assert_in_catalogue(&["workflows.start", "workflows.run_facts"]);
    let wf = "0192a0f1-3333-7444-8555-666677778888";
    assert!(accept_local(
        "workflows.run_facts",
        json!({ "workflow_id": wf, "version": 1 })
    )
    .is_ok());
    let ok = json!({
        "workflow_id": wf, "version": 2,
        "inputs": [
            { "label": "Topic", "value": { "kind": "text", "text": "Q3" } },
            { "label": "Items", "value": { "kind": "list", "items": ["a", "b"] } }
        ],
        "limits": { "max_rounds": 10, "wall_clock_minutes": 60, "failure_repeat_limit": 2 }
    });
    assert!(accept_local("workflows.start", ok).is_ok());
    for bad in [
        json!({ "workflow_id": wf, "version": 2, "inputs": [{ "label": "T", "value": { "kind": "text", "text": "" } }], "limits": null }),
        json!({ "workflow_id": wf, "version": 2, "inputs": [{ "label": "L", "value": { "kind": "list", "items": [] } }], "limits": null }),
        json!({ "workflow_id": wf, "version": 2, "inputs": [], "limits": { "max_rounds": 0, "wall_clock_minutes": 60, "failure_repeat_limit": 2 } }),
    ] {
        let refused = accept_local("workflows.start", bad.clone()).expect_err("refused");
        assert_eq!(refused.code, "SVC_INPUT_INVALID", "{bad}");
    }
}

// ---- plan 23 Phase 6: folders (SVC-FO-1 to SVC-FO-7, W-FO-1 to W-FO-4) ----

const PLACE: &str = "0192a1d0-1111-7222-8333-444455556666";

// Scenario: one event for many changes, and more than 50 folders
// spec: ordin-desktop/components/ServiceApi#SVC-FO-7
#[test]
fn place_changed_carries_the_folders_or_a_star() {
    let event = ServiceEvent::from_journal(
        "place_changed",
        json!({"place_id": PLACE, "folders": ["", "inbox/"]}),
    )
    .unwrap();
    assert_eq!(event.kind(), EventKind::PlaceChanged);
    assert_eq!(event.kind().as_str(), "place_changed");
    assert_eq!(
        EventKind::parse("place_changed"),
        Some(EventKind::PlaceChanged)
    );
    assert_eq!(
        event.to_journal_data(),
        json!({"place_id": PLACE, "folders": ["", "inbox/"]})
    );
    assert!(ServiceEvent::from_journal(
        "place_changed",
        json!({"place_id": PLACE, "folders": ["*"]})
    )
    .is_ok());
    let fifty_one: Vec<String> = (0..51).map(|n| format!("f{n}/")).collect();
    for folders in [json!([]), json!(fifty_one), json!(["*", "a/"])] {
        let err = ServiceEvent::from_journal(
            "place_changed",
            json!({"place_id": PLACE, "folders": folders}),
        )
        .unwrap_err();
        assert_eq!(err.code, "SVC_EVENT_INVALID");
    }
}

// spec: ordin-desktop/phase-2c-shared-types-wire#W-FO-1
#[test]
fn the_folder_wire_types_round_trip() {
    use ordin_service_api::commands::files::{FilesRestoreFolderFromBinInput, FolderBinTicket};
    let ticket: FolderBinTicket = serde_json::from_value(json!({
        "place_id": PLACE,
        "path": "old/",
        "files": [{"place_id": PLACE, "path": "old/a.md", "file_version_id": "0192a1d0-1111-7222-8333-444455557777"}],
        "folders": ["old/", "old/empty/"]
    }))
    .unwrap();
    let again: FolderBinTicket =
        serde_json::from_value(serde_json::to_value(&ticket).unwrap()).unwrap();
    assert_eq!(again, ticket);
    let mut input = FilesRestoreFolderFromBinInput {
        ticket,
        workspace_id: None,
    };
    assert!(input.check().is_ok());
    input.ticket.folders.push("../escape/".to_owned());
    assert!(input.check().is_err());
}

// spec: ordin-desktop/components/ServiceApi#SVC-FO-5
#[test]
fn knowledge_write_takes_an_optional_folder() {
    use ordin_service_api::commands::knowledge::KnowledgeWriteInput;
    let with: KnowledgeWriteInput = serde_json::from_value(json!({
        "workspace_id": WS, "title": "Rates", "body_markdown": "Body.", "folder": "suppliers"
    }))
    .unwrap();
    assert_eq!(with.folder.as_deref(), Some("suppliers"));
    let without: KnowledgeWriteInput = serde_json::from_value(json!({
        "workspace_id": WS, "title": "Rates", "body_markdown": "Body."
    }))
    .unwrap();
    assert_eq!(without.folder, None);
    assert!(serde_json::to_value(&without)
        .unwrap()
        .get("folder")
        .is_none());
}

// ServiceApi.md SVC-LF-2 and SVC-LF-4, 2C W-LF-1 to W-LF-3: the filing fields are optional on the
// wire, absent when not set, and an older reader of a link ignores `filed_in`.
// spec: ordin-desktop/phase-2c-shared-types-wire#W-LF-2
// spec: ordin-desktop/phase-2c-shared-types-wire#W-LF-3
// spec: ordin-desktop/components/ServiceApi#SVC-LF-2
#[test]
fn the_filing_wire_types_round_trip() {
    use ordin_service_api::commands::files::FilesRestoreFolderFromBinInput;
    use ordin_service_api::commands::workspaces::{
        SourceLink, WorkspacesAddLinkInput, WorkspacesFileLinkInput,
    };
    let add: WorkspacesAddLinkInput = serde_json::from_value(json!({
        "workspace_id": WS, "location": {"kind": "local_folder", "path": "/tmp/x"}, "display_name": null
    }))
    .unwrap();
    assert_eq!(add.folder, None);
    assert!(serde_json::to_value(&add).unwrap().get("folder").is_none());
    let mut add: WorkspacesAddLinkInput = serde_json::from_value(json!({
        "workspace_id": WS, "location": {"kind": "local_folder", "path": "/tmp/x"},
        "display_name": null, "folder": "designs"
    }))
    .unwrap();
    assert_eq!(add.folder.as_deref(), Some("designs"));
    assert!(add.check().is_ok());
    add.folder = Some("x".repeat(2049));
    assert!(add.check().is_err());

    let mut file: WorkspacesFileLinkInput = serde_json::from_value(json!({
        "source_link_id": "0192a1d0-1111-7222-8333-444455556666", "folder": ""
    }))
    .unwrap();
    assert!(file.check().is_ok());
    let again: WorkspacesFileLinkInput =
        serde_json::from_value(serde_json::to_value(&file).unwrap()).unwrap();
    assert_eq!(again.folder, file.folder);

    let restore: FilesRestoreFolderFromBinInput = serde_json::from_value(json!({
        "ticket": {"place_id": PLACE, "path": "old/", "files": [], "folders": ["old/"]},
        "workspace_id": WS
    }))
    .unwrap();
    assert!(restore.workspace_id.is_some());

    // An older reader: a link with `filed_in` reads; one without it reads `filed_in` "".
    let link = json!({
        "id": "0192a1d0-1111-7222-8333-444455556666", "workspace_id": WS, "kind": "local_folder",
        "origin_location": "/tmp/x", "display_name": "X", "state": "active",
        "added_at": "2026-02-28T10:00:00.000Z"
    });
    let without: SourceLink = serde_json::from_value(link.clone()).unwrap();
    assert_eq!(without.filed_in, "");
    let mut with = link;
    with["filed_in"] = json!("designs");
    let read: SourceLink = serde_json::from_value(with).unwrap();
    assert_eq!(read.filed_in, "designs");
}

// 2C W-GR-1 to W-GR-3, ServiceApi.md SVC-GR-1 to SVC-GR-5 and SVC-GR-7: the group types round trip,
// `folder_ticket` is absent when the group had no folder, and the inputs are bounded.
// spec: ordin-desktop/phase-2c-shared-types-wire#W-GR-1
// spec: ordin-desktop/phase-2c-shared-types-wire#W-GR-2
// spec: ordin-desktop/phase-2c-shared-types-wire#W-GR-3
// spec: ordin-desktop/components/ServiceApi#SVC-GR-7
#[test]
fn the_group_wire_types_round_trip() {
    use ordin_service_api::commands::workspaces::{
        GroupBinTicket, GroupEntry, WorkspacesBinGroupInput, WorkspacesCreateGroupInput,
        WorkspacesGroupsInput, WorkspacesRenameGroupInput, WorkspacesRestoreGroupInput,
    };
    let entry = GroupEntry {
        path: "designs/confluence".to_owned(),
        name: "confluence".to_owned(),
        has_folder: false,
    };
    let value = serde_json::to_value(&entry).unwrap();
    assert_eq!(
        value,
        json!({"path": "designs/confluence", "name": "confluence", "has_folder": false})
    );
    assert_eq!(serde_json::from_value::<GroupEntry>(value).unwrap(), entry);

    // A group with no folder on disk: no `folder_ticket` on the wire.
    let bare: GroupBinTicket =
        serde_json::from_value(json!({"workspace_id": WS, "path": "confluence"})).unwrap();
    assert_eq!(bare.folder_ticket, None);
    assert!(serde_json::to_value(&bare)
        .unwrap()
        .get("folder_ticket")
        .is_none());
    // A group with a folder: the folder's ticket goes with it.
    let with: GroupBinTicket = serde_json::from_value(json!({
        "workspace_id": WS, "path": "designs",
        "folder_ticket": {"place_id": PLACE, "path": "designs/", "files": [], "folders": ["designs/"]}
    }))
    .unwrap();
    let again: GroupBinTicket =
        serde_json::from_value(serde_json::to_value(&with).unwrap()).unwrap();
    assert_eq!(again, with);

    let mut restore: WorkspacesRestoreGroupInput =
        serde_json::from_value(json!({"ticket": {"workspace_id": WS, "path": "confluence"}}))
            .unwrap();
    assert!(restore.check().is_ok());
    restore.ticket.path = "x".repeat(2049);
    assert!(restore.check().is_err());

    let mut create: WorkspacesCreateGroupInput =
        serde_json::from_value(json!({"workspace_id": WS, "parent": "", "name": "confluence"}))
            .unwrap();
    assert!(create.check().is_ok());
    create.name = "x".repeat(1025);
    assert!(create.check().is_err());
    create.name = "confluence".to_owned();
    create.parent = "x".repeat(2049);
    assert!(create.check().is_err());

    let mut groups: WorkspacesGroupsInput =
        serde_json::from_value(json!({"workspace_id": WS, "parent": ""})).unwrap();
    assert!(groups.check().is_ok());

    let mut rename: WorkspacesRenameGroupInput = serde_json::from_value(
        json!({"workspace_id": WS, "path": "confluence", "new_name": "wiki"}),
    )
    .unwrap();
    assert!(rename.check().is_ok());
    rename.new_name = "x".repeat(1025);
    assert!(rename.check().is_err());

    let mut bin: WorkspacesBinGroupInput =
        serde_json::from_value(json!({"workspace_id": WS, "path": "confluence"})).unwrap();
    assert!(bin.check().is_ok());
    assert!(serde_json::from_value::<WorkspacesBinGroupInput>(
        json!({"workspace_id": WS, "path": "confluence", "extra": 1})
    )
    .is_err());

    // The screens' requests pass the boundary (SVC-GR-1 to SVC-GR-5).
    assert!(accept_local(
        "workspaces.create_group",
        json!({"workspace_id": WS, "parent": "", "name": "confluence"})
    )
    .is_ok());
    assert!(accept_local(
        "workspaces.groups",
        json!({"workspace_id": WS, "parent": ""})
    )
    .is_ok());
}

// ---- SVC-CG-1 (amendment 2026-12-06): the command the language-server amendment needs ----

// Scenario: Catalogue (SVC-CG-1), the row plan 29 Phase 3 builds; the other rows come with the
// phases that build their owners' methods.
// spec: ordin-desktop/components/ServiceApi#SVC-CG-1
#[test]
fn svc_cg_catalogue_lists_projects_set_language_server_path_with_scope_any() {
    let set = command("projects.set_language_server_path").expect("listed");
    assert_eq!((set.scope, set.effect), (Scope::Any, Effect::Change));
    let empty = refused(
        "projects.set_language_server_path",
        json!({ "language": "", "path": "/opt/tools/gopls" }),
    );
    assert_eq!(empty.code, "SVC_INPUT_INVALID");
}

// SVC-LH-1: a language helper's check (a local read) and install (a local change only the person
// sends); SVC-LH-2: the three toolchain pages.
// spec: ordin-desktop/components/ServiceApi#SVC-LH-1
// spec: ordin-desktop/components/ServiceApi#SVC-LH-2
#[test]
fn svc_lh_language_helper_check_and_install() {
    let check = command("projects.check_language_helper").expect("listed");
    assert_eq!((check.scope, check.effect), (Scope::Local, Effect::Read));
    let install = command("projects.install_language_helper").expect("listed");
    assert_eq!(
        (install.scope, install.effect),
        (Scope::Local, Effect::Change)
    );
    assert_person_only(&["projects.install_language_helper"]);
    for name in [
        "projects.check_language_helper",
        "projects.install_language_helper",
    ] {
        let empty = refused(name, json!({ "language": "" }));
        assert_eq!(empty.code, "SVC_INPUT_INVALID");
        let long = refused(name, json!({ "language": "x".repeat(41) }));
        assert_eq!(long.code, "SVC_INPUT_INVALID");
    }
    for page in ["go_download", "rustup_install", "node_download"] {
        let parsed: ordin_service_api::commands::WebPage =
            serde_json::from_value(json!(page)).expect("a named page");
        assert_eq!(serde_json::to_value(parsed).unwrap(), json!(page));
    }
}

// Scenario: Catalogue (SVC-CG-1), the row plan 29 Phase 5 builds for the Code group (PRJ-CG-1).
// spec: ordin-desktop/components/ServiceApi#SVC-CG-1
#[test]
fn svc_cg_catalogue_lists_projects_for_place_as_a_local_read() {
    let row = command("projects.for_place").expect("listed");
    assert_eq!((row.scope, row.effect), (Scope::Local, Effect::Read));
    let bad = refused("projects.for_place", json!({ "place_id": "not-an-id" }));
    assert_eq!(bad.code, "SVC_INPUT_INVALID");
}

// Scenario: Catalogue (SVC-CG-5): a run's coding task, read by the run screen (SM-CG-7.1).
// spec: ordin-desktop/components/ServiceApi#SVC-CG-5
#[test]
fn svc_cg_catalogue_lists_projects_coding_task_as_a_local_read() {
    let row = command("projects.coding_task").expect("listed");
    assert_eq!((row.scope, row.effect), (Scope::Local, Effect::Read));
    let bad = refused("projects.coding_task", json!({ "task_id": "not-an-id" }));
    assert_eq!(bad.code, "SVC_INPUT_INVALID");
}

// Scenario: Catalogue (SVC-CG-3) and Security — person-only (SVC-CG-4), for the workspace's switch.
// spec: ordin-desktop/components/ServiceApi#SVC-CG-3
// spec: ordin-desktop/components/ServiceApi#SVC-CG-4
#[test]
fn svc_cg_catalogue_lists_the_workspace_code_settings() {
    let read = command("workspaces.code_settings").expect("listed");
    assert_eq!((read.scope, read.effect), (Scope::Local, Effect::Read));
    let change = command("workspaces.set_workflow_commit").expect("listed");
    assert_eq!(
        (change.scope, change.effect),
        (Scope::Local, Effect::Change)
    );
    assert!(ordin_service_api::PERSON_ONLY_COMMANDS.contains(&"workspaces.set_workflow_commit"));
}

// Scenario: Catalogue (SVC-CG-2) and Security — person-only (SVC-CG-4), for steering one run.
// spec: ordin-desktop/components/ServiceApi#SVC-CG-2
#[test]
fn svc_cg_catalogue_lists_runs_steer() {
    let row = command("runs.steer").expect("listed");
    assert_eq!(row.module, "runs");
    assert_eq!((row.scope, row.effect), (Scope::Local, Effect::Change));
    assert!(ordin_service_api::PERSON_ONLY_COMMANDS.contains(&"runs.steer"));
    let told = serde_json::to_value(ordin_service_api::commands::runs::SteerOutcome::Told).unwrap();
    assert_eq!(told, json!("told"));
}

// ---- a team workspace stays in step by itself (SVC-TW-SY-1 to SVC-TW-SY-4, ADR-141) ----

const TEAM_SYNC_COMMANDS: [&str; 5] = [
    "team_knowledge.sync_now",
    "team_knowledge.pause_sync",
    "team_knowledge.resume_sync",
    "team_knowledge.keep_in_step",
    "team_knowledge.copy_folder",
];

// Scenario: Contract — the five commands are in the catalogue (SVC-TW-SY-1)
// spec: ordin-desktop/components/ServiceApi#SVC-TW-SY-1
#[test]
fn contract_the_five_sync_commands_are_in_the_catalogue() {
    assert_in_catalogue(&TEAM_SYNC_COMMANDS);
    for name in TEAM_SYNC_COMMANDS {
        let meta = command(name).expect("the row");
        assert_eq!(meta.module, "team_knowledge", "{name}");
        assert_eq!(meta.scope, Scope::Local, "{name}");
        assert_eq!(meta.budget, Budget::Interactive, "{name}");
        assert_eq!(meta.effect, Effect::Change, "{name}");
    }
}

// Scenario: Security — copying a folder is the person's alone (SVC-TW-SY-3)
// spec: ordin-desktop/components/ServiceApi#SVC-TW-SY-3
#[test]
fn security_copying_a_folder_is_the_persons_alone() {
    assert_person_only(&[
        "team_knowledge.resume_sync",
        "team_knowledge.keep_in_step",
        "team_knowledge.copy_folder",
    ]);
    // sync_now sends only under the standing approval; pause_sync sends nothing.
    for name in ["team_knowledge.sync_now", "team_knowledge.pause_sync"] {
        assert!(!PERSON_ONLY_COMMANDS.contains(&name), "{name}");
    }
}

// Scenario: Edge — not offered over the Remote API (SVC-TW-SY-1)
// spec: ordin-desktop/components/ServiceApi#SVC-TW-SY-1
#[tokio::test]
async fn edge_sync_now_is_not_offered_over_the_remote_api() {
    let api = Mock::answering(json!({}));
    let body = envelope("team_knowledge.sync_now", json!({"ws": WS}));
    let (_, json) = handle_with(&api, &body, "team_knowledge.sync_now", paired(), 10).await;
    assert_eq!(json["error"]["code"], "SVC_COMMAND_LOCAL_ONLY");
    assert!(api.calls().is_empty());
    for name in TEAM_SYNC_COMMANDS {
        let input = json!({"ws": WS, "source_link_id": OTHER, "copy": true});
        let refusal = accept_with(&envelope(name, input), name, paired()).expect_err("refused");
        assert_eq!(refusal.code, "SVC_COMMAND_LOCAL_ONLY", "{name}");
    }
}

// Scenario: Error — an unknown field (SVC-TW-SY-2)
// spec: ordin-desktop/phase-2c-shared-types-wire#W-SY-1
#[tokio::test]
async fn error_an_unknown_field_in_copy_folder() {
    let api = Mock::answering(json!({}));
    let input = json!({"ws": WS, "source_link_id": OTHER, "copy": true, "force": true});
    let (_, json) = handle_local(&api, "team_knowledge.copy_folder", input).await;
    assert_eq!(json["error"]["code"], "SVC_INPUT_INVALID");
    assert!(api.calls().is_empty());
}

// SVC-TW-SY-2: `copy_folders` defaults to empty and holds at most 100 ids.
// spec: ordin-desktop/components/ServiceApi#SVC-TW-SY-2
#[test]
fn share_workspace_copy_folders_default_and_bound() {
    let base = json!({"ws": WS, "choice": {"kind": "link", "source_link_id": OTHER},
        "results": {"kind": "team_folder"}});
    assert!(accept_local("team_knowledge.share_workspace", base.clone()).is_ok());
    let mut hundred = base.clone();
    hundred["copy_folders"] = json!(vec![OTHER; 100]);
    assert!(accept_local("team_knowledge.share_workspace", hundred).is_ok());
    let mut over = base;
    over["copy_folders"] = json!(vec![OTHER; 101]);
    let refusal = accept_local("team_knowledge.share_workspace", over).expect_err("refused");
    assert_eq!(
        (refusal.code, refusal.at.as_deref()),
        ("SVC_INPUT_INVALID", Some("/input/copy_folders"))
    );
}

// ---- a dashboard's newest report (SVC-TW-SY-5, W-SY-3, ADR-141 revision 0.99.2) ----

const DASHBOARD: &str = "0192a0f1-3333-7444-8555-666677778888";

// Scenario: Contract — the command is in the catalogue (SVC-TW-SY-5)
// spec: ordin-desktop/components/ServiceApi#SVC-TW-SY-5
#[test]
fn contract_newest_report_is_in_the_catalogue() {
    assert_in_catalogue(&["dashboards.newest_report"]);
    let meta = command("dashboards.newest_report").expect("the row");
    assert_eq!(meta.module, "dashboards");
    assert_eq!(meta.scope, Scope::Any);
    assert_eq!(meta.effect, Effect::Read);
    assert_eq!(meta.budget, Budget::Interactive);
    assert!(!PERSON_ONLY_COMMANDS.contains(&"dashboards.newest_report"));
}

// Scenario: Happy path — a got dashboard says who refreshed it (SVC-TW-SY-5)
// spec: ordin-desktop/phase-2c-shared-types-wire#W-SY-3
#[tokio::test]
async fn happy_path_a_got_dashboard_says_who_refreshed_it() {
    let answer = json!({"report": {"title": "Supplier spend", "as_of": "2026-12-12T14:05:00.000Z",
        "parts": [], "refreshed_by": "asha-patel"}});
    let api = Mock::answering(answer.clone());
    let (_, json) = handle_local(
        &api,
        "dashboards.newest_report",
        json!({"dashboard_id": DASHBOARD}),
    )
    .await;
    assert_eq!(json["result"], answer);
    let typed: ordin_service_api::commands::dashboards::DashboardNewestReport =
        serde_json::from_value(answer).unwrap();
    assert_eq!(
        typed.report.unwrap().refreshed_by.as_deref(),
        Some("asha-patel")
    );
}

// Scenario: Happy path — a report made here has no refreshed_by (SVC-TW-SY-5)
// spec: ordin-desktop/phase-2c-shared-types-wire#W-SY-3
#[test]
fn happy_path_a_report_made_here_has_no_refreshed_by() {
    let here: ordin_service_api::commands::dashboards::DashboardNewestReport =
        serde_json::from_value(json!({"report": {"title": "Supplier spend",
            "as_of": "2026-12-12T14:05:00.000Z", "parts": [], "refreshed_by": null}}))
        .unwrap();
    assert!(here.report.unwrap().refreshed_by.is_none());
    let none: ordin_service_api::commands::dashboards::DashboardNewestReport =
        serde_json::from_value(json!({"report": null})).unwrap();
    assert!(none.report.is_none());
}

// Scenario: Error — an unknown dashboard (SVC-TW-SY-5); and an unknown input field is invalid input.
// spec: ordin-desktop/components/ServiceApi#SVC-TW-SY-5
#[tokio::test]
async fn error_an_unknown_field_in_newest_report() {
    let api = Mock::answering(json!({}));
    let input = json!({"dashboard_id": DASHBOARD, "workspace_id": WS});
    let (_, json) = handle_local(&api, "dashboards.newest_report", input).await;
    assert_eq!(json["error"]["code"], "SVC_INPUT_INVALID");
    assert!(api.calls().is_empty());
}

// Scenario: Error case — 21 principles (SVC-AU-1)
// spec: ordin-desktop/components/ServiceApi#SVC-AU-1
#[test]
fn error_case_21_principles() {
    let too_many: Vec<String> = (0..21).map(|i| format!("Principle {i}")).collect();
    let refusal = refused(
        "workspaces.set_principles",
        json!({"workspace_id": WS, "principles": too_many, "boundaries": []}),
    );
    assert_eq!(refusal.code, "SVC_INPUT_INVALID");
    assert_eq!(refusal.at.as_deref(), Some("/input/principles"));
    // A text over 300 characters, or empty after trimming, is refused at its place.
    let refusal = refused(
        "workspaces.set_principles",
        json!({"workspace_id": WS, "principles": ["ok"], "boundaries": ["   "]}),
    );
    assert_eq!(refusal.at.as_deref(), Some("/input/boundaries/0"));
    let refusal = refused(
        "workspaces.set_principles",
        json!({"workspace_id": WS, "principles": ["x".repeat(301)], "boundaries": []}),
    );
    assert_eq!(refusal.at.as_deref(), Some("/input/principles/0"));
    // Twenty of each, 300 characters each, are accepted.
    let twenty: Vec<String> = (0..20).map(|_| "y".repeat(300)).collect();
    assert!(accept_local(
        "workspaces.set_principles",
        json!({"workspace_id": WS, "principles": twenty, "boundaries": twenty}),
    )
    .is_ok());
    assert_in_catalogue(&[
        "workspaces.principles",
        "workspaces.set_principles",
        "workspaces.set_autonomy",
    ]);
}

// ---- principles and the autonomy switch are the person's alone (SVC-AU-PO-1) ----

// Scenario: Security — an agent cannot change the principles or the switch
// spec: ordin-desktop/components/ServiceApi#SVC-AU-PO-1
#[test]
fn security_an_agent_cannot_change_the_principles_or_the_switch() {
    assert_person_only(&["workspaces.set_principles", "workspaces.set_autonomy"]);
}

// Scenario: Edge — reading the principles stays open
// spec: ordin-desktop/components/ServiceApi#SVC-AU-PO-1
#[test]
fn edge_reading_the_principles_stays_open() {
    assert!(!PERSON_ONLY_COMMANDS.contains(&"workspaces.principles"));
}

// SVC-MW-1: `memory_alert` decodes with its unit; `high` without a unit and a run id on a helper are
// refused; `clear` carries none.
// spec: ordin-desktop/components/ServiceApi#SVC-MW-1
#[test]
fn memory_alert_is_checked_and_decoded() {
    use ordin_service_api::{MemoryAlertLevel, MemoryUnitKind};
    let run = "0192a1c5-0000-7000-8000-000000000001";
    let event = ServiceEvent::from_journal(
        "memory_alert",
        json!({"level": "high", "total_mb": 6200,
               "unit": {"kind": "agent_session", "mb": 5100, "run_id": run, "agent": "researcher"}}),
    )
    .expect("decodes");
    assert_eq!(event.kind().as_str(), "memory_alert");
    match event {
        ServiceEvent::MemoryAlert { level, unit, .. } => {
            assert_eq!(level, MemoryAlertLevel::High);
            let unit = unit.expect("unit");
            assert_eq!(unit.kind, MemoryUnitKind::AgentSession);
            assert_eq!(unit.run_id.map(|r| r.to_string()).as_deref(), Some(run));
        }
        other => panic!("{other:?}"),
    }
    let no_unit =
        ServiceEvent::from_journal("memory_alert", json!({"level": "high", "total_mb": 1}))
            .unwrap_err();
    assert_eq!(no_unit.code, "SVC_EVENT_INVALID");
    let helper_run = ServiceEvent::from_journal(
        "memory_alert",
        json!({"level": "high", "total_mb": 1, "unit": {"kind": "helper", "mb": 1, "run_id": run}}),
    )
    .unwrap_err();
    assert_eq!(helper_run.code, "SVC_EVENT_INVALID");
    assert!(
        ServiceEvent::from_journal("memory_alert", json!({"level": "clear", "total_mb": 900}))
            .is_ok()
    );
}

// Scenario: Error path — an agent cannot give itself LeanIX permission (SVC-LX-3)
// spec: ordin-desktop/components/ServiceApi#SVC-LX-3
#[test]
fn svc_lx_3_the_leanix_commands_that_change_are_person_only() {
    for name in [
        "leanix.connect",
        "leanix.sign_in_again",
        "leanix.disconnect",
        "leanix.set_access",
        "leanix.try_again",
    ] {
        assert!(PERSON_ONLY_COMMANDS.contains(&name), "{name}");
    }
    // Scenario: Edge case — reading LeanIX state is open to callers other than the person
    for name in ["leanix.status", "leanix.access", "leanix.changes"] {
        assert!(!PERSON_ONLY_COMMANDS.contains(&name), "{name}");
    }
}

// ---- ADR-152: link targets and a page's headings (SVC-KOB-1) ----

// Scenario: Happy path — both commands are listed
// spec: ordin-desktop/components/ServiceApi#SVC-KOB-1
#[test]
fn happy_path_link_targets_and_page_headings_are_listed() {
    assert_in_catalogue(&["knowledge.link_targets", "knowledge.page_headings"]);
    for name in ["knowledge.link_targets", "knowledge.page_headings"] {
        let meta = command(name).expect("in the catalogue");
        assert_eq!(meta.module, "knowledge", "{name}");
        assert_eq!(meta.scope, Scope::Any, "{name}");
        assert_eq!(meta.effect, Effect::Read, "{name}");
        assert_eq!(meta.budget, Budget::Interactive, "{name}");
        assert!(!PERSON_ONLY_COMMANDS.contains(&name), "{name}");
    }
    assert!(accept_local(
        "knowledge.link_targets",
        json!({ "workspace_id": WS, "query": "", "limit": 20 })
    )
    .is_ok());
    assert!(accept_local("knowledge.page_headings", json!({ "page_id": OTHER })).is_ok());
}

// Scenario: Error — a query over 200 characters
// spec: ordin-desktop/components/ServiceApi#SVC-KOB-1
#[test]
fn error_a_link_query_over_200_characters_is_refused_before_the_owner() {
    // `accept_local` is the schema step that runs before dispatch: a refusal here means the
    // Knowledge Service is never called.
    let long = "é".repeat(201);
    let at_limit = "é".repeat(200);
    assert_eq!(
        refused(
            "knowledge.link_targets",
            json!({ "workspace_id": WS, "query": long })
        )
        .code,
        "SVC_INPUT_INVALID"
    );
    assert!(accept_local(
        "knowledge.link_targets",
        json!({ "workspace_id": WS, "query": at_limit })
    )
    .is_ok());
    for limit in [0, 21] {
        assert_eq!(
            refused(
                "knowledge.link_targets",
                json!({ "workspace_id": WS, "query": "sup", "limit": limit })
            )
            .code,
            "SVC_INPUT_INVALID",
            "limit {limit}"
        );
    }
}

// Scenario: Edge — an older client
// spec: ordin-desktop/components/ServiceApi#SVC-KOB-1
#[test]
fn edge_embeds_are_additive_fields_of_the_page_view() {
    use ordin_service_api::commands::knowledge::{PageLinkView, PageView};
    // An answer without the new fields still reads, and the new fields are not required.
    let link: PageLinkView = serde_json::from_value(json!({ "name": "Supplier rates" })).unwrap();
    assert!(!link.embed);
    let schema = serde_json::to_value(schemars::schema_for!(PageView)).unwrap();
    let required = schema["required"].as_array().cloned().unwrap_or_default();
    assert!(!required.contains(&json!("embeds")), "embeds is optional");
    assert!(schema["properties"]["embeds"].is_object());
}

// ---- Architecture principles ----

// Scenario: Edge case — a build without the switch
// spec: ordin-desktop/components/ServiceApi#SVC-RG-9
#[tokio::test]
async fn edge_case_a_principle_check_in_a_build_without_the_register() {
    let api = no_switch_desktop(json!({}));
    let input = json!({ "at": { "in": "main", "workspace_id": WS }, "tier": "local", "key": "principle_check" });
    let (_, json) = handle_local(&api, "register.report", input).await;
    assert_eq!(json["error"]["code"], "SVC_NOT_IN_THIS_VERSION");
    assert!(api.calls().is_empty());
}

// Scenario: Error path — an incomplete deletion
// spec: ordin-desktop/components/ServiceApi#SVC-RG-9
#[cfg(feature = "register")]
#[test]
fn error_path_an_incomplete_deletion() {
    let input = |what: Value| json!({ "at": { "in": "main", "workspace_id": WS }, "what": what });
    let mut what = json!({ "scope": "kinds", "types": [], "targets": false, "patterns": false });
    let incomplete = refused("register.count_deletion", input(what.clone()));
    assert_eq!(incomplete.code, "SVC_INPUT_INVALID");
    what["principles"] = json!(true);
    assert!(accept_local("register.count_deletion", input(what)).is_ok());
}

// The screens take the types offered for each area from here.
// spec: ordin-desktop/components/ServiceApi#SVC-RG-9
#[cfg(feature = "register")]
#[test]
fn the_types_of_each_area_are_generated() {
    let files = ordin_service_api::typescript::generate();
    let (_, text) = files.iter().find(|(n, _)| *n == "register.gen.ts").unwrap();
    for line in [
        "  \"general\": [\"application\", \"platform\"],\n",
        "  \"governance\": [\"initiative\"],\n",
        "export interface PrincipleAssessment ",
        "export interface ClashedBy ",
        "\"principle_check\"",
    ] {
        assert!(text.contains(line), "{line}");
    }
}

// ---- The import from LeanIX ----

// Scenario: Error path — a list that is too long, or an empty `these`
// spec: ordin-desktop/components/ServiceApi#SVC-CI-1
#[cfg(feature = "register")]
#[test]
fn the_lists_of_the_import_from_leanix_have_limits() {
    let at = json!({ "in": "main", "workspace_id": WS });
    let read = |n: usize| json!({ "at": at, "types": vec!["application"; n] });
    assert!(accept_local("register.leanix_read", read(12)).is_ok());
    let long = refused("register.leanix_read", read(13));
    assert_eq!(long.code, "SVC_INPUT_INVALID");

    let apply = |list: &str, these: Value| {
        let mut picks =
            json!({ "take_theirs": "none", "delete_gone": "all", "bring_back": "none" });
        picks[list] = json!({ "these": these });
        json!({ "at": at, "import_id": OTHER, "picks": picks })
    };
    for list in ["take_theirs", "delete_gone", "bring_back"] {
        let one = match list {
            "take_theirs" => json!([WS, "name"]),
            _ => json!(WS),
        };
        let name = "register.leanix_apply";
        assert!(
            accept_local(name, apply(list, json!(vec![&one; 500]))).is_ok(),
            "{list}"
        );
        for wrong in [json!([]), json!(vec![&one; 501])] {
            let refusal = refused(name, apply(list, wrong));
            assert_eq!(refusal.code, "SVC_INPUT_INVALID", "{list}");
        }
    }
}

// Scenario: Edge case — an agent asks
// Scenario: Error path — a build without leanix
// spec: ordin-desktop/components/ServiceApi#SVC-CI-1
#[tokio::test]
async fn only_the_person_imports_from_leanix() {
    for name in [
        "register.leanix_choices",
        "register.leanix_read",
        "register.leanix_progress",
        "register.leanix_stop",
        "register.leanix_apply",
    ] {
        let there = cfg!(feature = "register");
        assert_eq!(PERSON_ONLY_COMMANDS.contains(&name), there, "{name}");
        let api = no_switch_desktop(json!({}));
        let (_, json) = handle_local(&api, name, json!({})).await;
        assert_eq!(json["error"]["code"], "SVC_NOT_IN_THIS_VERSION", "{name}");
        assert!(api.calls().is_empty());
    }
}
