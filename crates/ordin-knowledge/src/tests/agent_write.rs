//! KnowledgeService.md KS-AW-1 to KS-AW-4: an agent's task session writes knowledge pages, and the
//! Ordin Host reads the pages citing a document. One test per Gherkin scenario and Error Table row.

use ordin_mcp_front::{ProgramProfile, SessionGrant};
use ordin_types::domain::identity::HarnessKind;
use ordin_types::domain::places::{KnowledgeAuthor, KnowledgePageState};
use ordin_types::session::ToolCaller;
use ordin_types::{AgentInstanceId, RunId};
use serde_json::json;

use super::rig::Rig;

fn grant(rig: &Rig, caller: ToolCaller) -> SessionGrant {
    SessionGrant {
        run_id: RunId::new(),
        workspace_id: rig.w,
        agent_instance_id: AgentInstanceId::new(),
        harness: HarnessKind::ClaudeCode,
        profile: ProgramProfile::Desktop,
        caller,
        scope_id: None,
        coding_task_id: None,
        only_servers: None,
    }
}

async fn offered(rig: &Rig, caller: ToolCaller) -> Vec<String> {
    rig.svc
        .tool_provider()
        .offer(&grant(rig, caller))
        .await
        .unwrap()
        .into_iter()
        .map(|k| k.tool)
        .collect()
}

fn args(rig: &Rig, location: &str, title: &str) -> serde_json::Value {
    let _ = rig;
    json!({
        "title": title,
        "body": "How payments are designed.",
        "sources": [{"name": "place", "location": location, "version_read": "1"}],
        "description": "How the payments service is designed."
    })
}

// spec: ordin-desktop/components/KnowledgeService#KS-AW-3
#[tokio::test]
async fn happy_path_the_agent_writes_a_new_page_from_a_document_it_read() {
    let rig = Rig::desktop().await;
    let location = format!("place:{}:docs/design.pdf", rig.place);
    let ctx = rig.ctx(ToolCaller::Agent, AgentInstanceId::new());
    let run = ctx.run_id;
    let out = rig
        .call(
            ctx,
            "knowledge_write_page",
            args(&rig, &location, "Payments design"),
        )
        .await
        .unwrap();
    let id = ordin_types::KnowledgePageId::parse(out["page_id"].as_str().unwrap()).unwrap();
    let row = rig.row(id).await;
    assert_eq!(row.title, "Payments design");
    assert_eq!(row.written_by, KnowledgeAuthor::Ordin);
    let runs: Vec<(String,)> = sqlx::query_as(
        "SELECT run_id FROM journal_entries WHERE kind = 'knowledge_page_written' AND run_id = ?",
    )
    .bind(run.to_string())
    .fetch_all(rig.store.sqlite().unwrap())
    .await
    .unwrap();
    assert_eq!(runs.len(), 1, "the journal row names the agent's run");
}

// spec: ordin-desktop/components/KnowledgeService#KS-AW-2
#[tokio::test]
async fn error_case_a_source_the_agent_cannot_read() {
    let rig = Rig::desktop().await;
    let (_, q) = rig.workspace("HR");
    let location = format!("place:{q}:hr/salaries.xlsx");
    let agent = AgentInstanceId::new();
    rig.f
        .rules
        .refused
        .lock()
        .unwrap()
        .insert((agent, location.clone()));
    let e = rig
        .call(
            rig.ctx(ToolCaller::Agent, agent),
            "knowledge_write_page",
            args(&rig, &location, "Salaries"),
        )
        .await
        .unwrap_err();
    assert_eq!(e.code, "KNOW_SOURCE_INVALID");
    assert_eq!(
        e.message,
        "A source names a place this agent cannot read. Cite only documents you were given or can read."
    );
    assert!(rig
        .svc
        .pages_citing(rig.w, &location, None)
        .await
        .unwrap()
        .is_empty());
}

// spec: ordin-desktop/components/KnowledgeService#KS-AW-3
#[tokio::test]
async fn edge_case_changing_a_page_the_person_edited() {
    let rig = Rig::desktop().await;
    let location = format!("place:{}:rates.xlsx", rig.place);
    let mut req = rig.req(
        "Rates",
        "person's text",
        vec![super::rig::src(&location, "1")],
    );
    req.run_id = None;
    let id = rig
        .svc
        .write_page(KnowledgeAuthor::Person, req)
        .await
        .unwrap();
    // A proposed update needs a page that may be out of date (D-2).
    rig.exec(&format!(
        "UPDATE knowledge_pages SET state = 'may_be_out_of_date' WHERE id = '{id}'"
    ))
    .await;
    let mut a = args(&rig, &location, "Rates");
    a["page_id"] = json!(id);
    a["body"] = json!("agent's text");
    let out = rig
        .svc
        .tool_provider()
        .call(
            rig.ctx(ToolCaller::Agent, AgentInstanceId::new()),
            &Rig::key("knowledge_write_page"),
            a,
        )
        .await
        .unwrap();
    assert_eq!(out.text, "Proposed as an update; the person decides.");
    assert_eq!(rig.row(id).await.body, "person's text");
    let view = rig.svc.view_of(&rig.row(id).await).await.unwrap();
    assert!(view.pending_update);
}

// spec: ordin-desktop/components/KnowledgeService#KS-AW-3
#[tokio::test]
async fn the_agent_rewrites_a_page_ordin_wrote() {
    let rig = Rig::desktop().await;
    let location = format!("place:{}:a.md", rig.place);
    let ctx = rig.ctx(ToolCaller::Agent, AgentInstanceId::new());
    let out = rig
        .call(ctx, "knowledge_write_page", args(&rig, &location, "Notes"))
        .await
        .unwrap();
    let mut a = args(&rig, &location, "Notes");
    a["page_id"] = out["page_id"].clone();
    a["body"] = json!("second version");
    rig.call(
        rig.ctx(ToolCaller::Agent, AgentInstanceId::new()),
        "knowledge_write_page",
        a,
    )
    .await
    .unwrap();
    let id = ordin_types::KnowledgePageId::parse(out["page_id"].as_str().unwrap()).unwrap();
    assert_eq!(rig.row(id).await.body, "second version");
}

// spec: ordin-desktop/components/KnowledgeService#KS-AW-1
#[tokio::test]
async fn edge_case_only_task_sessions_are_offered_the_tool() {
    let rig = Rig::desktop().await;
    assert!(offered(&rig, ToolCaller::Agent)
        .await
        .contains(&"knowledge_write_page".to_owned()));
    let crew = ToolCaller::CrewMember {
        crew_run_id: ordin_types::CrewRunId::new(),
    };
    for caller in [crew, ToolCaller::Ordin] {
        let tools = offered(&rig, caller).await;
        assert!(!tools.contains(&"knowledge_write_page".to_owned()));
        assert!(tools.contains(&"knowledge_read_page".to_owned()));
    }
    // A caller that was not offered it is refused if it calls anyway.
    let e = rig
        .call(
            rig.ctx(ToolCaller::Ordin, AgentInstanceId::new()),
            "knowledge_write_page",
            args(&rig, &format!("place:{}:a.md", rig.place), "X"),
        )
        .await
        .unwrap_err();
    assert_eq!(e.code, "KNOW_PAGE_NOT_FOUND");
}

// spec: ordin-desktop/components/KnowledgeService#KS-AW-4
#[tokio::test]
async fn pages_citing_a_document() {
    let rig = Rig::desktop().await;
    let location = format!("place:{}:docs/design.pdf", rig.place);
    let write = |title: &'static str| {
        let req = rig.req(title, "x", vec![super::rig::src(&location, "1")]);
        let svc = rig.svc.clone();
        async move { svc.write_page(KnowledgeAuthor::Ordin, req).await.unwrap() }
    };
    write("A").await;
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    write("B").await;
    let c = write("C").await;
    rig.svc.remove_page(c).await.unwrap();
    assert_eq!(rig.row(c).await.state, KnowledgePageState::Removed);
    rig.write("Unrelated", "y").await;
    let titles: Vec<String> = rig
        .svc
        .pages_citing(rig.w, &location, None)
        .await
        .unwrap()
        .into_iter()
        .map(|p| p.title)
        .collect();
    assert_eq!(titles, vec!["B", "A"]);
    let later = ordin_types::time::Timestamp::now();
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    assert!(rig
        .svc
        .pages_citing(rig.w, &location, Some(later))
        .await
        .unwrap()
        .is_empty());
}

// Error Table: `page_id` unknown or removed.
#[tokio::test]
async fn error_path_unknown_page_id() {
    let rig = Rig::desktop().await;
    let mut a = args(&rig, &format!("place:{}:a.md", rig.place), "X");
    a["page_id"] = json!(ordin_types::KnowledgePageId::new());
    let e = rig
        .call(
            rig.ctx(ToolCaller::Agent, AgentInstanceId::new()),
            "knowledge_write_page",
            a,
        )
        .await
        .unwrap_err();
    assert_eq!(e.code, "KNOW_PAGE_NOT_FOUND");
}

// Error Table: a title another page already has.
#[tokio::test]
async fn error_path_title_another_page_has() {
    let rig = Rig::desktop().await;
    rig.write("Rates", "x").await;
    let e = rig
        .call(
            rig.ctx(ToolCaller::Agent, AgentInstanceId::new()),
            "knowledge_write_page",
            args(&rig, &format!("place:{}:a.md", rig.place), "Rates"),
        )
        .await
        .unwrap_err();
    assert_eq!(e.code, "KNOW_TITLE_DUPLICATE");
    assert!(e.message.contains("give its page_id to change it"));
}

// Error Table: the rules cannot be asked.
#[tokio::test]
async fn error_path_rules_unavailable() {
    let rig = Rig::desktop().await;
    *rig.f.rules.unavailable.lock().unwrap() = true;
    let e = rig
        .call(
            rig.ctx(ToolCaller::Agent, AgentInstanceId::new()),
            "knowledge_write_page",
            args(&rig, &format!("place:{}:a.md", rig.place), "X"),
        )
        .await
        .unwrap_err();
    assert_eq!(e.code, "KNOW_DB_UNAVAILABLE");
    assert!(e.retryable);
}

// KS-AW-1: the argument check.
#[tokio::test]
async fn error_path_a_page_with_no_source_is_refused() {
    let rig = Rig::desktop().await;
    let provider = rig.svc.tool_provider();
    let mut a = args(&rig, "x", "X");
    a["sources"] = json!([]);
    assert!(provider
        .check_arguments(&Rig::key("knowledge_write_page"), &a)
        .is_err());
    let mut a = args(&rig, "x", "X");
    a["description"] = json!("two\nlines");
    assert!(provider
        .check_arguments(&Rig::key("knowledge_write_page"), &a)
        .is_err());
    assert!(provider
        .check_arguments(&Rig::key("knowledge_write_page"), &args(&rig, "x", "X"))
        .is_ok());
}

// spec: ordin-desktop/components/KnowledgeService#KS-FO-3
#[tokio::test]
async fn the_agent_writes_a_page_into_a_folder() {
    let rig = Rig::desktop().await;
    let location = format!("place:{}:a.md", rig.place);
    let ctx = rig.ctx(ToolCaller::Agent, AgentInstanceId::new());
    let mut a = args(&rig, &location, "Rates");
    a["folder"] = json!("suppliers/rates");
    let out = rig.call(ctx, "knowledge_write_page", a).await.unwrap();
    let id = ordin_types::KnowledgePageId::parse(out["page_id"].as_str().unwrap()).unwrap();
    assert_eq!(
        rig.row(id).await.relative_path,
        "knowledge/suppliers/rates/Rates.md"
    );

    let ctx = rig.ctx(ToolCaller::Agent, AgentInstanceId::new());
    let mut a = args(&rig, &location, "Other");
    a["folder"] = json!("../outside");
    let refusal = rig.call(ctx, "knowledge_write_page", a).await.unwrap_err();
    assert_eq!(refusal.code, "KNOW_FOLDER_INVALID");
    assert!(!refusal.retryable);
    assert!(refusal
        .message
        .starts_with("That folder can't hold knowledge pages."));
}
