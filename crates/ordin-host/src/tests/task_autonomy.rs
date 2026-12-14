//! OH-DR-6, OH-DR-7, OH-DR-12: a single delegated task's question, decided for the person under
//! the crew's rules or put to them with its options. One test per Gherkin scenario, by its name,
//! and one per Error Table row, over a real SQLite host store, the testkit's scripted supervisor
//! and the host's following of a delegated run (plan 41, Phase 11).

use std::sync::{Arc, Mutex};

use ordin_crew_orchestrator::{AskedPersonReason, OPTIONS_REQUEST};
use ordin_runtime_adapter::{PauseReason, RunEvent};
use ordin_service_api::blocks::Block;
use ordin_service_api::commands::ordin::BlockAnswer;
use ordin_types::{AgentInstanceId, BlockId, RunId, WorkspaceId};
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use super::support::*;

const COMPANY_BLANK: &str = r#"{"options":[{"label":"Company","recommended":true,"justification":"The company template fits the letter."},{"label":"Blank","recommended":false,"justification":"A blank page leaves the layout open."}]}"#;

fn ctx(ws: WorkspaceId, run_id: RunId) -> ordin_mcp_front::ToolCallContext {
    ordin_mcp_front::ToolCallContext {
        run_id,
        workspace_id: ws,
        agent_instance_id: AgentInstanceId::new(),
        caller: ordin_mcp_front::ToolCaller::Ordin,
        scope_id: None,
        coding_task_id: None,
        call_id: ordin_types::ToolRequestId::new(),
        correlation_id: "test".to_owned(),
        deadline: std::time::Instant::now() + std::time::Duration::from_secs(30),
        cancel: CancellationToken::new(),
        progress: ordin_mcp_front::ProgressSink::detached(),
        only_needed_parts: false,
        via: ordin_mcp_front::CallVia::Harness,
    }
}

fn holds(f: &Fixture, principles: &[&str], on: bool) {
    *f.workspaces.principles.lock().unwrap() = Some(ordin_workspaces::WorkspacePrinciples {
        workspace_id: f.ws,
        principles: principles.iter().map(|s| (*s).to_owned()).collect(),
        boundaries: vec![],
        autonomy_on: on,
        changed_at: None,
    });
}

/// Ordin's `decide(kind: options)` over Company and Blank: `flags` per option are
/// `(destructive, widens_scope)`; `principles` and `guidelines` give each verdict's favour, in
/// order; every guideline not named is "not_relevant".
fn judgement(
    flags: [(bool, bool); 2],
    principles: &[Value],
    guideline_votes: &[(usize, Value)],
    matters: bool,
) -> Value {
    let count = crate::decision_guidelines::guidelines().len();
    let guidelines: Vec<Value> = (1..=count)
        .map(|g| {
            let favours = guideline_votes
                .iter()
                .find(|(n, _)| *n == g)
                .map(|(_, v)| v.clone())
                .unwrap_or_else(|| json!("not_relevant"));
            json!({"guideline": g, "favours": favours, "reason": "Read against the letter."})
        })
        .collect();
    let principles: Vec<Value> = principles
        .iter()
        .enumerate()
        .map(
            |(i, favours)| json!({"principle": i + 1, "favours": favours, "reason": "It says so."}),
        )
        .collect();
    json!({
        "kind": "options",
        "options": [
            {"option": 1, "destructive": flags[0].0, "widens_scope": flags[0].1},
            {"option": 2, "destructive": flags[1].0, "widens_scope": flags[1].1}
        ],
        "principles": principles,
        "guidelines": guidelines,
        "matters": matters
    })
}

/// What the scripted runs say: the delegated run answers OH-DR-6's request with `options`; Ordin
/// answers a judging turn with `decide` (or with nothing, for `None`). Every turn sent is kept.
struct Script {
    turns: Arc<Mutex<Vec<(RunId, String)>>>,
}

fn script(f: &Fixture, ordin_run: RunId, options: &'static str, decide: Option<Value>) -> Script {
    let turns: Arc<Mutex<Vec<(RunId, String)>>> = Arc::default();
    let host = Arc::downgrade(&f.host);
    let ws = f.ws;
    let t = turns.clone();
    f.supervisor.respond(Arc::new(move |run_id, turn| {
        let host = host.clone();
        let (t, decide) = (t.clone(), decide.clone());
        Box::pin(async move {
            t.lock().unwrap().push((run_id, turn.clone()));
            if run_id != ordin_run {
                // The delegated run: only the request for options gets a reply.
                return (turn == OPTIONS_REQUEST).then(|| options.to_owned());
            }
            if turn.contains("Judge the options") {
                if let (Some(args), Some(h)) = (decide, host.upgrade()) {
                    let _ = h.tool(&ctx(ws, run_id), "decide", args).await;
                }
            }
            Some("Done.".to_owned())
        })
    }));
    Script { turns }
}

impl Script {
    fn to(&self, run: RunId) -> Vec<String> {
        self.turns
            .lock()
            .unwrap()
            .iter()
            .filter(|(r, _)| *r == run)
            .map(|(_, t)| t.clone())
            .collect()
    }
}

/// The fixture, Ordin's conversation open, and a document task delegated and followed.
async fn delegated() -> (Fixture, RunId, RunId) {
    let mut p = policy();
    p.crew_maxima = limits(30, 480, 8);
    let f = fixture_with(config(), p).await;
    let a = agent("Template writer");
    *f.inspector.agents.lock().unwrap() = vec![a.clone()];
    let ordin_run = f.open().await;
    f.tool(
        "delegate",
        json!({
            "agent": a.agent_instance_id.to_string(),
            "brief": "Draft the supplier letter.\nThe person's words: Write to the new supplier."
        }),
    )
    .await
    .expect("the task starts");
    let task = *f.supervisor.task_runs.lock().unwrap().last().unwrap();
    let host = f.host.clone();
    let ws = f.ws;
    assert!(
        eventually(|| crate::host::lock(&host.state)
            .following
            .get(&ws)
            .is_some_and(|runs| runs.iter().any(|(r, _)| *r == task)))
        .await
    );
    (f, ordin_run, task)
}

fn entries(f: &Fixture, kind: &str) -> Vec<Value> {
    f.journal
        .entries
        .lock()
        .unwrap()
        .iter()
        .filter(|e| e.kind == kind)
        .map(|e| e.data.clone())
        .collect()
}

fn shown_texts(f: &Fixture) -> Vec<String> {
    f.journal
        .events
        .lock()
        .unwrap()
        .iter()
        .filter(|e| e.0 == "block_shown")
        .map(|e| e.1.to_string())
        .collect()
}

async fn waiting_question(f: &Fixture) -> BlockId {
    let host = f.host.clone();
    assert!(eventually(|| host.waiting_blocks().iter().any(|w| w.kind == "question")).await);
    f.host
        .waiting_blocks()
        .into_iter()
        .find(|w| w.kind == "question")
        .unwrap()
        .block_id
}

async fn question_of(f: &Fixture, id: BlockId) -> ordin_service_api::blocks::QuestionBlock {
    let mut c = f.pool.acquire().await.unwrap();
    match crate::store::block(&mut c, id)
        .await
        .unwrap()
        .unwrap()
        .block
    {
        Block::Question(q) => q,
        other => panic!("a question block, not {other:?}"),
    }
}

/// Waits a little for anything the host would have done; used where nothing must happen.
async fn settle() {
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
}

// ---------------------------------------------------------------- Gherkin scenarios

// Scenario: Happy path — a single task's question answered from a principle (OH-DR-6)
// spec: ordin-desktop/components/OrdinHost#OH-DR-6
#[tokio::test]
async fn happy_path_a_single_tasks_question_answered_from_a_principle() {
    let (f, ordin_run, task) = delegated().await;
    holds(&f, &["Use the company template"], true);
    let s = script(
        &f,
        ordin_run,
        COMPANY_BLANK,
        Some(judgement(
            [(false, false), (false, false)],
            &[json!({"option": 1})],
            &[],
            true,
        )),
    );
    f.supervisor.pause(task, "Which template?");
    assert!(eventually(|| !entries(&f, "task_autonomous_choice").is_empty()).await);
    let to_task = s.to(task);
    assert_eq!(to_task[0], OPTIONS_REQUEST);
    assert!(
        to_task.contains(&"Ordin chose for you: Company.".to_owned()),
        "{to_task:?}"
    );
    // No question card.
    assert!(!f.host.waiting_blocks().iter().any(|w| w.kind == "question"));
    let e = &entries(&f, "task_autonomous_choice")[0];
    assert_eq!(e["question"], "Which template?");
    assert_eq!(e["chosen"], 1);
    assert_eq!(e["options"][0]["label"], "Company");
    assert_eq!(e["options"][1]["label"], "Blank");
    assert_eq!(
        e["deciding_principle_text"],
        "Principle 1: Use the company template"
    );
    assert_eq!(e["basis"]["kind"], "principle");
    assert_eq!(e["answer_number"], 1);
    assert_eq!(e["run_id"], json!(task));
    // Ordin's note says what it chose and why.
    assert!(
        eventually(|| shown_texts(&f).iter().any(|b| b.contains(
            "I answered Template writer's question \\\"Which template?\\\": Company. Basis: Principle 1: Use the company template. Tell me if you want it changed."
        )))
        .await,
        "{:?}",
        shown_texts(&f)
    );
    assert_eq!(
        crate::host::lock(&f.host.state).answers.get(&task),
        Some(&1)
    );
}

// Scenario: Happy path — no principles, a guideline is used (OH-DR-3, OH-DR-6)
// spec: ordin-desktop/components/OrdinHost#OH-DR-3
#[tokio::test]
async fn happy_path_no_principles_a_guideline_is_used() {
    let (f, ordin_run, task) = delegated().await;
    holds(&f, &[], true);
    let s = script(
        &f,
        ordin_run,
        r#"{"options":[{"label":"Add beside","recommended":true,"justification":"Keeps the old page."},{"label":"Replace","recommended":false,"justification":"One page only."}]}"#,
        Some(judgement(
            [(false, false), (false, false)],
            &[],
            &[(4, json!({"option": 1}))],
            true,
        )),
    );
    f.supervisor
        .pause(task, "Replace the page or add beside it?");
    assert!(eventually(|| !entries(&f, "task_autonomous_choice").is_empty()).await);
    let e = &entries(&f, "task_autonomous_choice")[0];
    assert_eq!(e["chosen"], 1);
    assert_eq!(e["basis"]["kind"], "guideline");
    assert_eq!(e["basis"]["id"], "ODG-04");
    assert!(e["deciding_principle_text"]
        .as_str()
        .unwrap()
        .starts_with("Guideline ODG-04: "));
    assert!(s
        .to(task)
        .contains(&"Ordin chose for you: Add beside.".to_owned()));
}

// Scenario: Escalation — a destructive option (OH-DR-6)
// spec: ordin-desktop/components/OrdinHost#OH-DR-5
#[tokio::test]
async fn escalation_a_destructive_option() {
    let (f, ordin_run, task) = delegated().await;
    holds(&f, &["Use the company template"], true);
    let s = script(
        &f,
        ordin_run,
        COMPANY_BLANK,
        Some(judgement(
            [(true, false), (false, false)],
            &[json!({"option": 1})],
            &[],
            true,
        )),
    );
    f.supervisor.pause(task, "Which template?");
    let id = waiting_question(&f).await;
    let q = question_of(&f, id).await;
    assert!(
        q.question
            .ends_with(asked_person_sentence(AskedPersonReason::Destructive)),
        "{}",
        q.question
    );
    assert!(q
        .question
        .starts_with("Template writer asks: Which template?"));
    assert_eq!(q.choices, vec!["Company".to_owned(), "Blank".to_owned()]);
    assert_eq!(q.recommended, Some(1));
    assert!(!s.to(task).iter().any(|t| t.starts_with("Ordin chose")));
    assert!(entries(&f, "task_autonomous_choice").is_empty());
    assert_eq!(entries(&f, "task_asked_person")[0]["reason"], "destructive");
    // The person's answer resumes the run as the task screen does.
    f.host
        .answer_block(
            f.ws,
            id,
            BlockAnswer::Choice {
                choice: "Blank".into(),
            },
        )
        .await
        .unwrap();
    assert!(eventually(|| s.to(task).contains(&"Blank".to_owned())).await);
}

// Scenario: Escalation — nothing covers it and it matters (OH-DR-6)
#[tokio::test]
async fn escalation_nothing_covers_it_and_it_matters() {
    let (f, ordin_run, task) = delegated().await;
    holds(&f, &["Write in British English"], true);
    let _s = script(
        &f,
        ordin_run,
        COMPANY_BLANK,
        Some(judgement(
            [(false, false), (false, false)],
            &[json!("not_relevant")],
            &[],
            true,
        )),
    );
    f.supervisor.pause(task, "Which template?");
    let q = question_of(&f, waiting_question(&f).await).await;
    assert_eq!(q.choices, vec!["Company".to_owned(), "Blank".to_owned()]);
    assert!(q.question.ends_with(asked_person_sentence(
        AskedPersonReason::NotCoveredAndMatters
    )));
    assert_eq!(
        entries(&f, "task_asked_person")[0]["reason"],
        "not_covered_and_matters"
    );
}

// Scenario: Off — today's path (OH-DR-3)
// spec: ordin-desktop/components/OrdinHost#OH-DR-3
#[tokio::test]
async fn off_todays_path() {
    let (f, ordin_run, task) = delegated().await;
    holds(&f, &["Use the company template"], false);
    let s = script(&f, ordin_run, COMPANY_BLANK, None);
    f.supervisor.pause(task, "Which template?");
    settle().await;
    assert!(s.to(task).is_empty(), "{:?}", s.to(task));
    assert!(!f.host.waiting_blocks().iter().any(|w| w.kind == "question"));
    assert!(entries(&f, "task_asked_person").is_empty());
    assert!(entries(&f, "task_autonomous_choice").is_empty());
}

// OH-DR-1: the app's switch off is today's path too, whatever the workspace says.
#[tokio::test]
async fn off_the_apps_switch_is_todays_path() {
    let (f, ordin_run, task) = delegated().await;
    f.host.set_autonomy_enabled(false);
    holds(&f, &["Use the company template"], true);
    let s = script(&f, ordin_run, COMPANY_BLANK, None);
    f.supervisor.pause(task, "Which template?");
    settle().await;
    assert!(s.to(task).is_empty());
    assert!(!f.host.waiting_blocks().iter().any(|w| w.kind == "question"));
}

// Scenario: Security — no decision text is logged (OH-DR-12)
// spec: ordin-desktop/components/OrdinHost#OH-DR-12
#[tokio::test]
async fn security_no_decision_text_is_logged() {
    let (f, ordin_run, task) = delegated().await;
    holds(&f, &["Quillfeather principle text"], true);
    let _s = script(
        &f,
        ordin_run,
        r#"{"options":[{"label":"Marrowpane option","recommended":true,"justification":"Brindlecot reason."},{"label":"Tessellink option","recommended":false,"justification":"Vantorel reason."}]}"#,
        Some(judgement(
            [(false, false), (false, false)],
            &[json!({"option": 1})],
            &[],
            true,
        )),
    );
    f.supervisor.pause(task, "Gorsewick question?");
    assert!(eventually(|| !entries(&f, "task_autonomous_choice").is_empty()).await);
    let run = task.to_string();
    assert!(
        eventually(|| !log_lines("ordin_host.task_autonomy")
            .iter()
            .filter(|l| l.contains(&run))
            .collect::<Vec<_>>()
            .is_empty())
        .await
    );
    let line = log_lines("ordin_host.task_autonomy")
        .into_iter()
        .find(|l| l.contains(&run))
        .unwrap();
    assert!(line.contains("chosen:principle"), "{line}");
    let everything = log_lines("");
    for secret in [
        "Quillfeather",
        "Marrowpane",
        "Tessellink",
        "Brindlecot",
        "Vantorel",
        "Gorsewick",
    ] {
        assert!(
            !everything.iter().any(|l| l.contains(secret)),
            "{secret} was logged"
        );
    }
    // ODG text never reaches a log line either.
    let guideline = &crate::decision_guidelines::guidelines()[0].text;
    assert!(!everything.iter().any(|l| l.contains(guideline.as_str())));
}

// ---------------------------------------------------------------- limits and exclusions

// OH-DR-6 step 1: the sixth question is the person's; no options are asked for.
// spec: ordin-desktop/components/OrdinHost#OH-DR-6
#[tokio::test]
async fn limit_the_sixth_question_goes_to_the_person() {
    let (f, ordin_run, task) = delegated().await;
    holds(&f, &["Use the company template"], true);
    crate::host::lock(&f.host.state).answers.insert(task, 5);
    let s = script(&f, ordin_run, COMPANY_BLANK, None);
    f.supervisor.pause(task, "Which template?");
    let q = question_of(&f, waiting_question(&f).await).await;
    assert!(q
        .question
        .ends_with(asked_person_sentence(AskedPersonReason::AnswerLimit)));
    assert!(q.choices.is_empty());
    assert!(!s.to(task).contains(&OPTIONS_REQUEST.to_owned()));
    assert_eq!(
        entries(&f, "task_asked_person")[0]["reason"],
        "answer_limit"
    );
}

// OH-DR-7: an approval pause never takes OH-DR-6's path.
// spec: ordin-desktop/components/OrdinHost#OH-DR-7
#[tokio::test]
async fn exclusion_an_approval_is_never_decided() {
    let (f, ordin_run, task) = delegated().await;
    holds(&f, &["Use the company template"], true);
    let s = script(&f, ordin_run, COMPANY_BLANK, None);
    let tx = f
        .supervisor
        .runs
        .lock()
        .unwrap()
        .get(&task)
        .cloned()
        .unwrap();
    let _ = tx.send(RunEvent::Paused {
        reason: PauseReason::Approval {
            approval_id: ordin_types::ApprovalId::new(),
        },
    });
    settle().await;
    assert!(s.to(task).is_empty());
    assert!(!f.host.waiting_blocks().iter().any(|w| w.kind == "question"));
}

// OH-DR-6: the count is dropped when following stops.
#[tokio::test]
async fn the_count_is_dropped_when_following_stops() {
    let (f, _ordin_run, task) = delegated().await;
    crate::host::lock(&f.host.state).answers.insert(task, 3);
    f.supervisor.end(task);
    let host = f.host.clone();
    assert!(eventually(|| !crate::host::lock(&host.state).answers.contains_key(&task)).await);
}

// ---------------------------------------------------------------- Error Table rows

// Row: a single task's judgement is unusable → the person is asked.
#[tokio::test]
async fn row_a_single_tasks_judgement_is_unusable() {
    let (f, ordin_run, task) = delegated().await;
    holds(&f, &["Use the company template"], true);
    // Ordin answers the judging turn without deciding.
    let s = script(&f, ordin_run, COMPANY_BLANK, None);
    f.supervisor.pause(task, "Which template?");
    let q = question_of(&f, waiting_question(&f).await).await;
    assert!(q
        .question
        .ends_with(asked_person_sentence(AskedPersonReason::JudgementUnusable)));
    assert_eq!(q.choices, vec!["Company".to_owned(), "Blank".to_owned()]);
    assert_eq!(
        entries(&f, "task_asked_person")[0]["reason"],
        "judgement_unusable"
    );
    assert!(!s.to(task).iter().any(|t| t.starts_with("Ordin chose")));
}

// Row: a single task's sixth question → the person is asked (answer_limit); see
// `limit_the_sixth_question_goes_to_the_person`.

// Row: reading principles fails for a single task → today's path, the failure logged.
#[tokio::test]
async fn row_reading_principles_fails_for_a_single_task() {
    let (f, ordin_run, task) = delegated().await;
    f.f.always("workspaces.principles", "WS_DATASTORE_UNAVAILABLE", true);
    let s = script(&f, ordin_run, COMPANY_BLANK, None);
    f.supervisor.pause(task, "Which template?");
    let run = task.to_string();
    assert!(
        eventually(|| log_lines("ordin_host.coordinator")
            .iter()
            .any(|l| l.contains(&run)
                && l.contains("\"decision_sources\"")
                && l.contains("\"unavailable\"")))
        .await
    );
    assert!(s.to(task).is_empty());
    assert!(!f.host.waiting_blocks().iter().any(|w| w.kind == "question"));
}

// CO-AU-3: a reply with fewer than two usable options puts the question to the person, with no
// choices.
#[tokio::test]
async fn edge_case_too_few_options() {
    let (f, ordin_run, task) = delegated().await;
    holds(&f, &["Use the company template"], true);
    let _s = script(&f, ordin_run, "Company, I think.", None);
    f.supervisor.pause(task, "Which template?");
    let q = question_of(&f, waiting_question(&f).await).await;
    assert!(q.choices.is_empty());
    assert!(q
        .question
        .ends_with(asked_person_sentence(AskedPersonReason::TooFewOptions)));
    assert_eq!(
        entries(&f, "task_asked_person")[0]["reason"],
        "too_few_options"
    );
}
