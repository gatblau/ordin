//! OrdinHost.md amendment January 2026 — a task started from its form (OH-TF-1 to OH-TF-4; ADR-119):
//! one test per Gherkin scenario, named after it, and one per Error Table row.

use ordin_package_inspector::{TaskInput, TaskInputKind};
use ordin_service_api::blocks::{Block, FormBlock, FormField, FormInput, TaskFormRef};
use ordin_service_api::commands::ordin::{BlockAnswer, MessageAuthor};
use ordin_service_api::commands::runs::{
    RunsStartTaskInput, TaskInputValue, TaskProblem, TaskValue,
};
use ordin_types::domain::places::FolderAccess;
use ordin_types::wire::ContentRef;
use ordin_types::{AgentInstanceId, BlockId, PlaceId};
use ordin_usage_planner::WorkKind;
use serde_json::json;

use super::support::*;
use crate::{OhError, StartTaskOutcome};

const SUMMARISE: &str = "urn:ordin:default:commands:documents:summarise-document";
const COMPARE: &str = "urn:ordin:default:commands:documents:compare-documents";
const DRAFT: &str = "urn:ordin:default:commands:documents:draft-document";
const APPLY: &str = "urn:ordin:default:commands:lifecycle:apply";

fn input(name: &str, label: &str, kind: TaskInputKind) -> TaskInput {
    TaskInput {
        name: name.to_owned(),
        label: label.to_owned(),
        kind,
        required: true,
        hint: None,
        choices: Vec::new(),
        max: None,
        default: None,
        whole: false,
    }
}

fn optional(mut i: TaskInput) -> TaskInput {
    i.required = false;
    i
}

fn summarise_command() -> DirectoryCommand {
    let mut length = input("length", "Length", TaskInputKind::Choice);
    length.choices = vec![
        "A few lines".into(),
        "One page".into(),
        "Two to three pages".into(),
    ];
    length.default = Some("One page".into());
    DirectoryCommand {
        name: "/summarise-document".into(),
        command_id: SUMMARISE.into(),
        title: Some("Summarise a document".into()),
        inputs: Some(vec![
            input("document", "Document to summarise", TaskInputKind::Document),
            optional(input("reader", "Who it is for", TaskInputKind::ShortText)),
            length,
            optional(input(
                "focus",
                "Anything to bring out",
                TaskInputKind::LongText,
            )),
        ]),
        ..Default::default()
    }
}

fn compare_command() -> DirectoryCommand {
    DirectoryCommand {
        name: "/compare-documents".into(),
        command_id: COMPARE.into(),
        title: Some("Compare documents".into()),
        inputs: Some(vec![
            input(
                "reference",
                "Earlier or reference document",
                TaskInputKind::Document,
            ),
            input(
                "other",
                "Document to compare with it",
                TaskInputKind::Document,
            ),
            optional(input("focus", "What matters most", TaskInputKind::LongText)),
        ]),
        ..Default::default()
    }
}

fn draft_command() -> DirectoryCommand {
    let mut sources = optional(input(
        "sources",
        "Documents to build on",
        TaskInputKind::Documents,
    ));
    sources.max = Some(10);
    DirectoryCommand {
        name: "/draft-document".into(),
        command_id: DRAFT.into(),
        title: Some("Draft a document".into()),
        inputs: Some(vec![
            input(
                "request",
                "What the document should be",
                TaskInputKind::LongText,
            ),
            sources,
            optional(input(
                "example",
                "Template or example to follow",
                TaskInputKind::Document,
            )),
        ]),
        ..Default::default()
    }
}

fn apply_command() -> DirectoryCommand {
    DirectoryCommand {
        name: "/apply".into(),
        command_id: APPLY.into(),
        title: Some("Apply a plan phase".into()),
        inputs: Some(vec![
            input("plan", "Plan", TaskInputKind::Document),
            TaskInput {
                whole: true,
                ..input("phase", "Phase number", TaskInputKind::Number)
            },
        ]),
        ..Default::default()
    }
}

struct World {
    f: Fixture,
    agent: DirectoryAgent,
    docs: PlaceId,
}

/// The document agent in W with the four commands, the linked folder "Docs" on which it holds no grant.
async fn world(profile: &str, authority: &str, commands: Vec<DirectoryCommand>) -> World {
    world_on(fixture().await, profile, authority, commands).await
}

async fn world_on(
    f: Fixture,
    profile: &str,
    authority: &str,
    commands: Vec<DirectoryCommand>,
) -> World {
    let mut agent = agent("Document agent");
    agent.commands = commands;
    agent.authority = authority.to_owned();
    *f.inspector.agents.lock().unwrap() = vec![agent.clone()];
    let docs = PlaceId::new();
    *f.workspaces.folders.lock().unwrap() = vec![AgentFolder {
        place_id: docs,
        name: "Docs".into(),
        read_only: false,
        granted: false,
    }];
    f.catalogue.identities.lock().unwrap().insert(
        agent.agent_instance_id,
        (
            ordin_types::wire::workflow_file::AgentRepositoryRef::ProfileKey("bundled".to_owned()),
            profile.to_owned(),
            "0.2.0".to_owned(),
            "Document agent".to_owned(),
        ),
    );
    World { f, agent, docs }
}

async fn documents_world() -> World {
    world(
        "urn:ordin:default:workspaces:document-agent",
        "document_only",
        vec![summarise_command(), compare_command(), draft_command()],
    )
    .await
}

fn doc(place_id: PlaceId, path: &str) -> ContentRef {
    ContentRef::PlaceFile {
        place_id,
        relative_path: path.to_owned(),
    }
}

fn value(name: &str, value: TaskValue) -> TaskInputValue {
    TaskInputValue {
        name: name.to_owned(),
        value,
    }
}

fn text(name: &str, text: &str) -> TaskInputValue {
    value(name, TaskValue::Text { text: text.into() })
}

fn choice(name: &str, choice: &str) -> TaskInputValue {
    value(
        name,
        TaskValue::Choice {
            choice: choice.into(),
        },
    )
}

fn document(name: &str, place_id: PlaceId, path: &str) -> TaskInputValue {
    value(
        name,
        TaskValue::Document {
            document: doc(place_id, path),
        },
    )
}

impl World {
    fn request(&self, command_id: &str, values: Vec<TaskInputValue>) -> RunsStartTaskInput {
        RunsStartTaskInput {
            workspace_id: self.f.ws,
            agent_instance_id: self.agent.agent_instance_id,
            command_id: command_id.to_owned(),
            values,
            block_id: None,
        }
    }

    async fn start(&self, request: RunsStartTaskInput) -> Result<StartTaskOutcome, OhError> {
        self.f.host.start_task_from_form(request).await
    }

    fn tasks(&self) -> Vec<SubmittedTask> {
        self.f.supervisor.tasks.lock().unwrap().clone()
    }

    fn grants(&self) -> Vec<(AgentInstanceId, PlaceId, Option<FolderAccess>)> {
        self.f.workspaces.grants_set.lock().unwrap().clone()
    }

    fn holds_grant(&self) -> bool {
        self.f
            .workspaces
            .folders
            .lock()
            .unwrap()
            .iter()
            .any(|f| f.place_id == self.docs && f.granted)
    }

    fn problems(outcome: &StartTaskOutcome) -> Vec<(String, TaskProblem, Option<String>)> {
        match outcome {
            StartTaskOutcome::Refused { problems } => problems
                .iter()
                .map(|p| (p.name.clone(), p.problem, p.document.clone()))
                .collect(),
            other => panic!("refused, not {other:?}"),
        }
    }

    /// A waiting task form Ordin opened for `command`, as OH-TF-3 step 4 shows it.
    async fn ordin_form(&self, command: &DirectoryCommand, fields: Vec<FormField>) -> BlockId {
        self.f.open().await;
        let block = Block::Form(FormBlock {
            title: command.title.clone().unwrap_or_default(),
            verb: command.title.clone().unwrap_or_default(),
            target: ordin_types::wire::run::RunTarget::AgentInstance {
                agent_instance_id: self.agent.agent_instance_id,
            },
            command: Some(command.name.clone()),
            fields,
            task: Some(TaskFormRef {
                agent_instance_id: self.agent.agent_instance_id,
                command_id: command.command_id.clone(),
            }),
        });
        self.f
            .host
            .show_block(self.f.ws, MessageAuthor::Ordin, block, true)
            .await
            .expect("the form is shown")
    }
}

/// The task's arguments, less OH-PLF-1's `plan_first`, which its own tests check.
fn argument_pairs(task: &SubmittedTask) -> Vec<(String, String)> {
    task.0
        .arguments
        .iter()
        .filter(|a| a.name != "plan_first")
        .map(|a| (a.name.clone(), a.value.clone()))
        .collect()
}

// Scenario: Happy path — the document agent summarises a chosen document (OH-TF-1)
// spec: ordin-desktop/components/OrdinHost#OH-TF-1
#[tokio::test]
async fn happy_path_the_document_agent_summarises_a_chosen_document() {
    let w = documents_world().await;
    let outcome = w
        .start(w.request(
            SUMMARISE,
            vec![
                document("document", w.docs, "plans/strategy.pdf"),
                choice("length", "One page"),
            ],
        ))
        .await
        .unwrap();
    let StartTaskOutcome::Started { run_id } = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(
        w.grants(),
        vec![(w.agent.agent_instance_id, w.docs, Some(FolderAccess::Read))]
    );
    assert!(w.holds_grant());
    let tasks = w.tasks();
    assert_eq!(tasks.len(), 1);
    // OH-DLG-3: the run's command is the bare stem the Runtime Adapter accepts.
    assert_eq!(tasks[0].0.command.as_deref(), Some("summarise-document"));
    assert_eq!(
        argument_pairs(&tasks[0]),
        vec![
            (
                "document".to_owned(),
                "strategy.pdf (in Docs: plans/strategy.pdf)".to_owned()
            ),
            ("length".to_owned(), "One page".to_owned()),
        ]
    );
    assert_eq!(tasks[0].0.attached_artefacts.len(), 1);
    assert!(tasks[0].2, "started by the person");
    let recorded = w.f.journal.artefacts.lock().unwrap().clone();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].path, "plans/strategy.pdf");
    assert_eq!(recorded[0].producing_run_id, None);
    assert_eq!(w.f.supervisor.task_runs.lock().unwrap()[0], run_id);
    // Nothing is written to the conversation and nothing is sent to Ordin.
    assert_eq!(w.f.count("SELECT count(*) FROM ordin_messages").await, 0);
    assert!(w.f.supervisor.turns.lock().unwrap().is_empty());
}

// Scenario: Edge — the default fills an empty choice (OH-TF-1)
#[tokio::test]
async fn edge_the_default_fills_an_empty_choice() {
    let w = documents_world().await;
    w.start(w.request(
        SUMMARISE,
        vec![document("document", w.docs, "plans/strategy.pdf")],
    ))
    .await
    .unwrap();
    let pairs = argument_pairs(&w.tasks()[0]);
    assert!(pairs.contains(&("length".to_owned(), "One page".to_owned())));
    assert!(
        !pairs.iter().any(|(n, _)| n == "reader"),
        "an empty input is not listed"
    );
}

// Scenario: Error — a document that left the workspace (OH-TF-1)
#[tokio::test]
async fn error_a_document_that_left_the_workspace() {
    let w = documents_world().await;
    w.f.files
        .missing
        .lock()
        .unwrap()
        .push("plans/strategy.pdf".into());
    let outcome = w
        .start(w.request(
            SUMMARISE,
            vec![document("document", w.docs, "plans/strategy.pdf")],
        ))
        .await
        .unwrap();
    assert_eq!(
        World::problems(&outcome),
        vec![(
            "document".to_owned(),
            TaskProblem::DocumentGone,
            Some("strategy.pdf".to_owned())
        )]
    );
    assert!(w.grants().is_empty(), "no grant is made");
    assert!(w.tasks().is_empty(), "no task starts");
}

// A document in a place that is not the workspace's is gone too (OH-TF-1 step 3).
#[tokio::test]
async fn error_a_document_in_another_place_is_gone() {
    let w = documents_world().await;
    let outcome = w
        .start(w.request(
            SUMMARISE,
            vec![document("document", PlaceId::new(), "x/q2.pdf")],
        ))
        .await
        .unwrap();
    assert_eq!(
        World::problems(&outcome),
        vec![(
            "document".to_owned(),
            TaskProblem::DocumentGone,
            Some("q2.pdf".to_owned())
        )]
    );
}

// Scenario Outline: Error — values that break the inputs (OH-TF-1)
#[tokio::test]
async fn error_values_that_break_the_inputs() {
    let w = world(
        "urn:ordin:default:workspaces:document-agent",
        "document_only",
        vec![apply_command()],
    )
    .await;
    let plan = || document("plan", w.docs, "plans/03-key-rotation.md");
    let cases: Vec<(Vec<TaskInputValue>, TaskProblem, &str)> = vec![
        (vec![text("phase", "2")], TaskProblem::RequiredEmpty, "plan"),
        (
            vec![plan(), text("phase", "two")],
            TaskProblem::NotANumber,
            "phase",
        ),
        // A whole-number input refuses a fraction (AgentModel.md AM-TF-2, amended January 2026).
        (
            vec![plan(), text("phase", "2.5")],
            TaskProblem::NotANumber,
            "phase",
        ),
        (
            vec![plan(), text("phase", "2"), text("step", "1")],
            TaskProblem::UnknownInput,
            "step",
        ),
    ];
    for (values, expected, name) in cases {
        let outcome = w.start(w.request(APPLY, values)).await.unwrap();
        let problems = World::problems(&outcome);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert_eq!(problems[0].0, name);
        assert_eq!(problems[0].1, expected);
    }
    assert!(w.tasks().is_empty());
}

// The rest of step 3's rules: too long, a date, a choice and a value of the wrong kind.
#[tokio::test]
async fn error_the_other_value_rules() {
    let mut due = input("due", "Due", TaskInputKind::Date);
    due.required = false;
    let mut tone = optional(input("tone", "Tone", TaskInputKind::Choice));
    tone.choices = vec!["Everyday".into(), "Formal".into()];
    let command = DirectoryCommand {
        name: "/note".into(),
        command_id: "urn:ordin:default:commands:documents:note".into(),
        title: Some("Write a note".into()),
        inputs: Some(vec![
            optional(input("subject", "Subject", TaskInputKind::ShortText)),
            due,
            tone,
            optional(input("source", "Source", TaskInputKind::Document)),
        ]),
        ..Default::default()
    };
    let w = world(
        "urn:ordin:default:workspaces:document-agent",
        "document_only",
        vec![command],
    )
    .await;
    let id = "urn:ordin:default:commands:documents:note";
    let outcome = w
        .start(w.request(
            id,
            vec![
                text("subject", &"s".repeat(201)),
                text("due", "2026-02-30"),
                choice("tone", "Casual"),
                text("source", "notes.md"),
            ],
        ))
        .await
        .unwrap();
    let problems: Vec<TaskProblem> = World::problems(&outcome).iter().map(|p| p.1).collect();
    assert_eq!(
        problems,
        vec![
            TaskProblem::TooLong,
            TaskProblem::NotADate,
            TaskProblem::NotAChoice,
            TaskProblem::WrongKind
        ]
    );
    let outcome = w
        .start(w.request(id, vec![text("subject", "one\ntwo")]))
        .await
        .unwrap();
    assert_eq!(World::problems(&outcome)[0].1, TaskProblem::TooLong);
}

// Scenario: Error — a documents field with one document (OH-TF-1)
#[tokio::test]
async fn error_a_documents_field_with_one_document() {
    let w = documents_world().await;
    let outcome = w
        .start(w.request(
            DRAFT,
            vec![
                text("request", "A one-page brief for the board."),
                value(
                    "sources",
                    TaskValue::Documents {
                        documents: vec![doc(w.docs, "a.md")],
                    },
                ),
            ],
        ))
        .await
        .unwrap();
    assert_eq!(
        World::problems(&outcome),
        vec![("sources".to_owned(), TaskProblem::TooFewDocuments, None)]
    );
    let many: Vec<ContentRef> = (0..11).map(|i| doc(w.docs, &format!("{i}.md"))).collect();
    let outcome = w
        .start(w.request(
            DRAFT,
            vec![
                text("request", "A brief."),
                value("sources", TaskValue::Documents { documents: many }),
            ],
        ))
        .await
        .unwrap();
    assert_eq!(
        World::problems(&outcome)[0].1,
        TaskProblem::TooManyDocuments
    );
}

// Scenario: Edge — the form Ordin opened is sent (OH-TF-1, OH-TF-3)
#[tokio::test]
async fn edge_the_form_ordin_opened_is_sent() {
    let w = documents_world().await;
    let block_id = w
        .ordin_form(
            &compare_command(),
            vec![FormField {
                name: "reference".into(),
                label: "Earlier or reference document".into(),
                required: true,
                input: FormInput::Document {
                    value: Some(doc(w.docs, "q2.pdf")),
                },
                filled_by_ordin: true,
            }],
        )
        .await;
    let turns_before = w.f.supervisor.turns.lock().unwrap().len();
    let mut request = w.request(
        COMPARE,
        vec![
            document("reference", w.docs, "q2.pdf"),
            document("other", w.docs, "q3.pdf"),
        ],
    );
    request.block_id = Some(block_id);
    let outcome = w.start(request).await.unwrap();
    assert!(
        matches!(outcome, StartTaskOutcome::Started { .. }),
        "{outcome:?}"
    );
    assert!(
        waiting_of(&w.f, "form").is_empty(),
        "the form's card stops waiting"
    );
    assert_eq!(
        w.f.count("SELECT count(*) FROM ordin_messages WHERE text = 'Form sent'")
            .await,
        1
    );
    assert_eq!(
        w.f.supervisor.turns.lock().unwrap().len(),
        turns_before,
        "no turn is sent to Ordin"
    );
    // A second press finds the form answered.
    let mut again = w.request(
        COMPARE,
        vec![
            document("reference", w.docs, "q2.pdf"),
            document("other", w.docs, "q3.pdf"),
        ],
    );
    again.block_id = Some(block_id);
    assert_eq!(
        w.start(again).await.unwrap_err().code(),
        "OH_BLOCK_ANSWERED"
    );
}

fn waiting_of(f: &Fixture, kind: &str) -> Vec<crate::types::WaitingBlock> {
    f.host
        .waiting_blocks()
        .into_iter()
        .filter(|b| b.workspace_id == f.ws && b.kind == kind)
        .collect()
}

// Scenario: Happy path — Ordin starts a complete request without a form (OH-TF-3)
// spec: ordin-desktop/components/OrdinHost#OH-TF-3
#[tokio::test]
async fn happy_path_ordin_starts_a_complete_request_without_a_form() {
    let w = documents_world().await;
    w.f.workspaces.folders.lock().unwrap()[0].granted = true;
    w.f.open().await;
    // OH-TF-5: the person names the task, so its inputs are honoured.
    w.f.say(
        "Run Summarise a document on strategy.pdf, a few lines",
        vec![],
    )
    .await;
    let out =
        w.f.tool(
            "delegate",
            json!({
                "agent": w.agent.agent_instance_id.to_string(),
                "brief": "Summarise the strategy",
                "command": "/summarise-document",
                "inputs": { "document": "Docs: plans/strategy.pdf", "length": "A few lines" }
            }),
        )
        .await
        .unwrap();
    assert_eq!(out.text, "Started: Document agent is working on it.");
    assert!(w.grants().is_empty(), "Ordin never grants access by itself");
    let tasks = w.tasks();
    assert_eq!(tasks.len(), 1);
    assert!(!tasks[0].2, "Ordin started it");
    assert!(argument_pairs(&tasks[0]).contains(&("length".to_owned(), "A few lines".to_owned())));
}

// OH-TF-3 step 4: a request that is not complete opens the task's form, filled with what Ordin gave.
#[tokio::test]
async fn edge_an_incomplete_request_opens_the_form() {
    let w = documents_world().await;
    w.f.open().await;
    w.f.say("Please run Compare documents on the Q2 quote", vec![])
        .await;
    let out =
        w.f.tool(
            "delegate",
            json!({
                "agent": w.agent.agent_instance_id.to_string(),
                "brief": "Compare the quotes",
                "command": "/compare-documents",
                "inputs": { "reference": "Docs: q2.pdf", "colour": "red" }
            }),
        )
        .await
        .unwrap();
    assert_eq!(
        out.text,
        "I opened the form for Compare documents beside the conversation; the person checks it and starts it."
    );
    assert!(w.tasks().is_empty());
    let forms = waiting_of(&w.f, "form");
    assert_eq!(forms.len(), 1);
    let row = {
        let mut c = w.f.pool.acquire().await.unwrap();
        crate::store::block(&mut c, forms[0].block_id)
            .await
            .unwrap()
            .unwrap()
    };
    let Block::Form(form) = row.block else {
        panic!("a form")
    };
    assert_eq!(form.verb, "Compare documents");
    assert_eq!(
        form.task.as_ref().map(|t| t.command_id.as_str()),
        Some(COMPARE)
    );
    assert_eq!(form.fields.len(), 3);
    assert!(form.fields[0].filled_by_ordin);
    assert!(!form.fields[1].filled_by_ordin);
}

// Error-table row: `delegate` with `arguments` for a task with inputs (OH-TF-3).
#[tokio::test]
async fn error_delegate_with_arguments_for_a_task_with_inputs() {
    let w = documents_world().await;
    w.f.open().await;
    w.f.say("/summarise-document strategy.pdf", vec![]).await;
    let e =
        w.f.tool(
            "delegate",
            json!({
                "agent": w.agent.agent_instance_id.to_string(),
                "brief": "Summarise it",
                "command": "/summarise-document",
                "arguments": "strategy.pdf"
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(e.code, "OH_INPUT_INVALID");
    assert_eq!(
        e.message,
        "Summarise a document takes named inputs; pass them as inputs, not arguments."
    );
}

// Scenario: Error — a task form answered as a chat answer (OH-TF-2)
// spec: ordin-desktop/components/OrdinHost#OH-TF-2
#[tokio::test]
async fn error_a_task_form_answered_as_a_chat_answer() {
    let w = documents_world().await;
    let block_id = w.ordin_form(&compare_command(), vec![]).await;
    let turns_before = w.f.supervisor.turns.lock().unwrap().len();
    let e =
        w.f.host
            .answer_block(
                w.f.ws,
                block_id,
                BlockAnswer::Form {
                    fields: Default::default(),
                },
            )
            .await
            .unwrap_err();
    assert_eq!(e.code(), "OH_INPUT_INVALID");
    assert_eq!(w.f.supervisor.turns.lock().unwrap().len(), turns_before);
    assert_eq!(waiting_of(&w.f, "form").len(), 1, "the form still waits");
}

/// A pack question for the document agent.
fn pack(agent: AgentInstanceId) -> ordin_package_catalogue::PendingChoice {
    ordin_package_catalogue::PendingChoice {
        agent_instance_id: agent,
        rule_index: 0,
        at_least: 1,
        class_label: "style".to_owned(),
        choices: vec![ordin_package_catalogue::PendingChoiceOption {
            pack: "urn:pack:plain".to_owned(),
            label: "Plain".to_owned(),
        }],
    }
}

// Scenario: Edge — a question before the start grants nothing (OH-TF-1)
#[tokio::test]
async fn edge_a_question_before_the_start_grants_nothing() {
    let w = documents_world().await;
    w.f.open().await;
    *w.f.catalogue.pending.lock().unwrap() = vec![pack(w.agent.agent_instance_id)];
    let outcome = w
        .start(w.request(
            SUMMARISE,
            vec![document("document", w.docs, "plans/strategy.pdf")],
        ))
        .await
        .unwrap();
    assert!(
        matches!(outcome, StartTaskOutcome::Waiting { .. }),
        "{outcome:?}"
    );
    assert!(!w.holds_grant());
    assert!(w.tasks().is_empty());
    let asked = waiting_of(&w.f, "question");
    assert_eq!(asked.len(), 1);
    w.f.catalogue.pending.lock().unwrap().clear();
    w.f.host
        .answer_block(
            w.f.ws,
            asked[0].block_id,
            BlockAnswer::Choice {
                choice: "Use Plain".to_owned(),
            },
        )
        .await
        .unwrap();
    assert!(w.holds_grant(), "the grant is made at the start");
    assert_eq!(w.tasks().len(), 1);
}

// Scenario: Edge — a refused start removes the grant it made (OH-TF-1)
#[tokio::test]
async fn edge_a_refused_start_removes_the_grant_it_made() {
    let w = documents_world().await;
    w.f.f
        .always("supervisor.submit_task", "SUP_QUEUE_FULL", true);
    let e = w
        .start(w.request(
            SUMMARISE,
            vec![document("document", w.docs, "plans/strategy.pdf")],
        ))
        .await
        .unwrap_err();
    assert!(
        matches!(&e, OhError::DependencyFailed { code, .. } if code == "SUP_QUEUE_FULL"),
        "{e:?}"
    );
    assert_eq!(
        w.grants(),
        vec![
            (w.agent.agent_instance_id, w.docs, Some(FolderAccess::Read)),
            (w.agent.agent_instance_id, w.docs, None)
        ]
    );
    assert!(!w.holds_grant());
}

// Error-table row: a grant, a document read or an artefact record fails; grants made are removed.
#[tokio::test]
async fn error_a_failed_record_removes_the_grant_and_is_a_dependency_failure() {
    let w = documents_world().await;
    w.f.f
        .always("journal.record_artefact", "JRN_STORE_FAILED", true);
    let e = w
        .start(w.request(
            SUMMARISE,
            vec![document("document", w.docs, "plans/strategy.pdf")],
        ))
        .await
        .unwrap_err();
    assert_eq!(e.code(), "OH_DEPENDENCY_FAILED");
    assert!(e.retryable());
    assert!(!w.holds_grant());
    assert!(w.tasks().is_empty());
    // A read that fails for another reason than a missing file.
    let w = documents_world().await;
    w.f.f.always("files.read_file", "FILE_IO", true);
    let e = w
        .start(w.request(
            SUMMARISE,
            vec![document("document", w.docs, "plans/strategy.pdf")],
        ))
        .await
        .unwrap_err();
    assert_eq!(e.code(), "OH_DEPENDENCY_FAILED");
}

fn repo(name: &str, place_id: PlaceId) -> LinkedRepo {
    LinkedRepo {
        host: ordin_types::domain::ShareHost::Github,
        repository: name.to_owned(),
        host_name: "github.com".to_owned(),
        place_id,
    }
}

async fn engineering_world() -> World {
    world(
        "urn:ordin:default:workspaces:cspa-431",
        "system_changing",
        vec![apply_command()],
    )
    .await
}

// Scenario: Happy path — a software-engineering task runs on its own branch in the repository (OH-TF-1)
#[tokio::test]
async fn happy_path_a_software_engineering_task_runs_on_its_own_branch() {
    let w = engineering_world().await;
    *w.f.workspaces.repos.lock().unwrap() = vec![repo("acme/payments", w.docs)];
    w.f.projects
        .projects
        .lock()
        .unwrap()
        .insert(w.docs, (ordin_types::ProjectId::new(), true));
    let outcome = w
        .start(w.request(
            APPLY,
            vec![
                document("plan", w.docs, "plans/03-key-rotation.md"),
                text("phase", "2"),
            ],
        ))
        .await
        .unwrap();
    assert!(
        matches!(outcome, StartTaskOutcome::Started { .. }),
        "{outcome:?}"
    );
    {
        let coding = w.f.projects.coding.lock().unwrap();
        assert_eq!(coding.len(), 1);
        assert_eq!(coding[0].request, "Apply a plan phase");
        // OH-DLG-3: the coding task runs the command under its bare stem too.
        assert_eq!(coding[0].task_name, "apply");
    }
    let tasks = w.tasks();
    assert_eq!(tasks[0].1, WorkKind::Code);
    assert!(tasks[0].3.is_some(), "a coding task");
}

// Scenario: Happy path — a software-engineering task on files in a plain folder runs as documents
// work (OH-TF-7)
// spec: ordin-desktop/components/OrdinHost#OH-TF-7
#[tokio::test]
async fn happy_path_a_software_engineering_task_on_a_plain_folder_runs_as_documents_work() {
    let w = engineering_world().await;
    let outcome = w
        .start(w.request(
            APPLY,
            vec![document("plan", w.docs, "notes/03.md"), text("phase", "2")],
        ))
        .await
        .unwrap();
    assert!(
        matches!(outcome, StartTaskOutcome::Started { .. }),
        "{outcome:?}"
    );
    assert!(
        w.f.projects.coding.lock().unwrap().is_empty(),
        "not code work"
    );
    let tasks = w.tasks();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].1, WorkKind::Documents);
    assert!(tasks[0].3.is_none(), "no coding task");
    assert!(w.holds_grant(), "read access to the chosen folder");
}

// Scenario: Error — documents in a linked repository not open as a project are refused before any
// question (OH-TF-7)
// spec: ordin-desktop/components/OrdinHost#OH-TF-7
#[tokio::test]
async fn error_documents_in_a_closed_repository_are_refused_before_any_question() {
    let w = engineering_world().await;
    w.f.open().await;
    *w.f.workspaces.repos.lock().unwrap() = vec![repo("acme/payments", w.docs)];
    *w.f.catalogue.pending.lock().unwrap() = vec![pack(w.agent.agent_instance_id)];
    let outcome = w
        .start(w.request(
            APPLY,
            vec![document("plan", w.docs, "plans/03.md"), text("phase", "2")],
        ))
        .await
        .unwrap();
    let want = "The chosen documents are in acme/payments; open it as a project first.";
    assert_eq!(
        outcome,
        StartTaskOutcome::Waiting {
            text: want.to_owned()
        }
    );
    assert!(waiting_of(&w.f, "question").is_empty(), "no pack question");
    assert!(!w.holds_grant(), "nothing granted");
    assert!(w.tasks().is_empty(), "nothing started");
    assert_eq!(
        w.f.count(
            "SELECT count(*) FROM ordin_messages \
             WHERE text = 'The chosen documents are in acme/payments; open it as a project first.'"
        )
        .await,
        1,
        "the sentence is shown in the conversation"
    );
}

// Scenario: Error — a refusal after the last pack answer reaches Ordin with its sentence (OH-TF-7)
// spec: ordin-desktop/components/OrdinHost#OH-TF-7
#[tokio::test]
async fn error_a_refusal_after_the_last_answer_reaches_ordin_with_its_sentence() {
    let w = engineering_world().await;
    w.f.open().await;
    *w.f.workspaces.repos.lock().unwrap() = vec![repo("acme/payments", w.docs)];
    w.f.projects
        .projects
        .lock()
        .unwrap()
        .insert(w.docs, (ordin_types::ProjectId::new(), true));
    *w.f.catalogue.pending.lock().unwrap() = vec![pack(w.agent.agent_instance_id)];
    let outcome = w
        .start(w.request(
            APPLY,
            vec![document("plan", w.docs, "plans/03.md"), text("phase", "2")],
        ))
        .await
        .unwrap();
    assert!(
        matches!(outcome, StartTaskOutcome::Waiting { .. }),
        "{outcome:?}"
    );
    // The project is closed while the pack question waits.
    w.f.projects.projects.lock().unwrap().clear();
    w.f.catalogue.pending.lock().unwrap().clear();
    let asked = waiting_of(&w.f, "question");
    assert_eq!(asked.len(), 1);
    w.f.host
        .answer_block(
            w.f.ws,
            asked[0].block_id,
            BlockAnswer::Choice {
                choice: "Use Plain".to_owned(),
            },
        )
        .await
        .unwrap();
    assert!(w.tasks().is_empty(), "nothing started");
    let told = "The task could not start: The chosen documents are in acme/payments; open it as a project first. (OH_INPUT_INVALID).";
    assert!(eventually(|| turns_with(&w, told) == 1).await);
}

// Error-table rows: more than four repositories and no chosen document in one; two to four ask
// which one.
#[tokio::test]
async fn error_a_software_engineering_task_needs_its_repository() {
    // Two repositories, the plan in neither: the conversation asks which.
    let w = engineering_world().await;
    w.f.open().await;
    let (a, b) = (PlaceId::new(), PlaceId::new());
    *w.f.workspaces.repos.lock().unwrap() = vec![repo("acme/payments", a), repo("acme/ledger", b)];
    for place in [a, b] {
        w.f.projects
            .projects
            .lock()
            .unwrap()
            .insert(place, (ordin_types::ProjectId::new(), true));
    }
    let outcome = w
        .start(w.request(
            APPLY,
            vec![document("plan", w.docs, "plans/03.md"), text("phase", "2")],
        ))
        .await
        .unwrap();
    assert!(
        matches!(outcome, StartTaskOutcome::Waiting { .. }),
        "{outcome:?}"
    );
    assert!(!w.holds_grant(), "nothing granted");
    assert!(w.tasks().is_empty(), "nothing started");
    let asked = waiting_of(&w.f, "question");
    assert_eq!(asked.len(), 1);
    assert_eq!(
        asked[0].title,
        "Which repository should Document agent work in?"
    );
    w.f.host
        .answer_block(
            w.f.ws,
            asked[0].block_id,
            BlockAnswer::Choice {
                choice: "acme/ledger".to_owned(),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        w.f.projects.coding.lock().unwrap().len(),
        1,
        "the start continues from (c)"
    );
    assert_eq!(w.tasks().len(), 1);
    // Five repositories and no chosen document in one.
    let w = engineering_world().await;
    let five: Vec<LinkedRepo> = (0..5)
        .map(|i| repo(&format!("acme/r{i}"), PlaceId::new()))
        .collect();
    for r in &five {
        w.f.projects
            .projects
            .lock()
            .unwrap()
            .insert(r.place_id, (ordin_types::ProjectId::new(), true));
    }
    *w.f.workspaces.repos.lock().unwrap() = five;
    let outcome = w
        .start(w.request(
            APPLY,
            vec![document("plan", w.docs, "plans/03.md"), text("phase", "2")],
        ))
        .await
        .unwrap();
    // OH-TF-7: refused before any question, with the step's sentence.
    assert_eq!(
        outcome,
        StartTaskOutcome::Waiting {
            text: "Choose a document in the repository this task should work in.".to_owned()
        }
    );
    assert!(w.tasks().is_empty(), "nothing started");
}

// Scenario: Error — a task whose inputs do not read (OH-TF-1)
#[tokio::test]
async fn error_a_task_whose_inputs_do_not_read() {
    let command = DirectoryCommand {
        name: "/compare-quotes".into(),
        command_id: "urn:ordin:acme:commands:compare-quotes".into(),
        form_unreadable: true,
        ..Default::default()
    };
    let w = world(
        "urn:ordin:acme:workspaces:analyst",
        "document_only",
        vec![command],
    )
    .await;
    let e = w
        .start(w.request("urn:ordin:acme:commands:compare-quotes", vec![]))
        .await
        .unwrap_err();
    assert!(matches!(e, OhError::TaskUnreadable));
    assert_eq!(e.code(), "OH_TASK_UNREADABLE");
    assert!(w.tasks().is_empty());
}

// Error-table rows: an agent not in the directory, a task it does not offer, a block that is no task
// form of this task, and a workspace that is not here.
#[tokio::test]
async fn error_an_unknown_agent_task_block_or_workspace() {
    let w = documents_world().await;
    let mut request = w.request(SUMMARISE, vec![]);
    request.agent_instance_id = AgentInstanceId::new();
    let e = w.start(request).await.unwrap_err();
    assert_eq!(e.code(), "OH_AGENT_UNKNOWN");
    assert_eq!(e.message(), "That agent isn't in this workspace any more.");
    let e = w
        .start(w.request("urn:ordin:default:commands:documents:gone", vec![]))
        .await
        .unwrap_err();
    assert_eq!(e.code(), "OH_COMMAND_UNKNOWN");
    assert_eq!(e.message(), "This agent no longer offers that task.");
    let block_id = w.ordin_form(&compare_command(), vec![]).await;
    let mut request = w.request(
        SUMMARISE,
        vec![document("document", w.docs, "plans/strategy.pdf")],
    );
    request.block_id = Some(block_id);
    assert_eq!(
        w.start(request).await.unwrap_err().code(),
        "OH_BLOCK_UNKNOWN"
    );
    w.f.f
        .always("workspaces.ensure_active", "WS_NOT_FOUND", false);
    assert_eq!(
        w.start(w.request(SUMMARISE, vec![]))
            .await
            .unwrap_err()
            .code(),
        "OH_WORKSPACE_UNKNOWN"
    );
}

// A task without inputs takes its one value `arguments`, filled into `$ARGUMENTS` (OH-TF-1 step 6).
#[tokio::test]
async fn edge_a_task_without_inputs_takes_its_one_value() {
    let command = DirectoryCommand {
        name: "/rca".into(),
        command_id: "urn:ordin:default:commands:intent:rca".into(),
        argument_hint: Some("<error>".into()),
        ..Default::default()
    };
    let w = world(
        "urn:ordin:acme:workspaces:analyst",
        "document_only",
        vec![command],
    )
    .await;
    w.f.workspaces.folders.lock().unwrap()[0].granted = true;
    w.start(w.request(
        "urn:ordin:default:commands:intent:rca",
        vec![text("arguments", "panic: boom\r\nexit 2")],
    ))
    .await
    .unwrap();
    assert_eq!(
        argument_pairs(&w.tasks()[0]),
        vec![("arguments".to_owned(), "panic: boom\nexit 2".to_owned())]
    );
}

// OH-TF-4: the directory names each task's title and inputs.
// spec: ordin-desktop/components/OrdinHost#OH-TF-4
#[test]
fn edge_the_directory_names_each_tasks_title_and_inputs() {
    let line = crate::seed::task_line(&summarise_command());
    assert_eq!(
        line,
        " — \"Summarise a document\"; inputs: document (document), reader (short-text, optional), length (choice) [A few lines, One page, Two to three pages], focus (long-text, optional)"
    );
    assert_eq!(crate::seed::task_line(&DirectoryCommand::default()), "");
}

// ---------------------------------------------------------------- OH-TW-1, OH-TW-2: the results folder

/// The results folder's path in team workspace W, as the scenario names it.
fn results_path(w: &World) -> String {
    format!(
        "/Users/asha/Documents/ordin/Linked copies/results-{}",
        w.f.ws
    )
}

fn results_sentence(w: &World) -> String {
    format!("Save the files this task makes in {}.", results_path(w))
}

fn agent_grant(
    w: &World,
    agent: AgentInstanceId,
    place: PlaceId,
    access: FolderAccess,
) -> ordin_types::domain::places::FolderGrant {
    ordin_types::domain::places::FolderGrant {
        id: ordin_types::FolderGrantId::new(),
        workspace_id: w.f.ws,
        grantee: ordin_types::domain::places::Grantee::AgentInstance {
            agent_instance_id: agent,
        },
        place_id: place,
        access,
        granted_at: ordin_types::time::Timestamp::now(),
    }
}

/// W is a team workspace with a results folder; the document agent holds `access` on it (None: no
/// grant). Returns the folder's place.
fn team(w: &World, access: Option<FolderAccess>) -> PlaceId {
    let place = PlaceId::new();
    *w.f.workspaces.results_folder.lock().unwrap() = Some(place);
    w.f.files
        .places
        .lock()
        .unwrap()
        .insert(place, results_path(w));
    if let Some(access) = access {
        let grant = agent_grant(w, w.agent.agent_instance_id, place, access);
        w.f.workspaces.grants.lock().unwrap().push(grant);
    }
    place
}

fn compare_values(w: &World) -> Vec<TaskInputValue> {
    vec![
        document("reference", w.docs, "quotes/acme.pdf"),
        document("other", w.docs, "quotes/kestrel.pdf"),
    ]
}

fn results_arguments(task: &SubmittedTask) -> Vec<String> {
    task.0
        .arguments
        .iter()
        .filter(|a| a.name == "results_folder")
        .map(|a| a.value.clone())
        .collect()
}

// Scenario: Happy path — a task in a team workspace names the results folder (OH-TW-1)
// spec: ordin-desktop/components/OrdinHost#OH-TW-1
#[tokio::test]
async fn happy_path_a_task_in_a_team_workspace_names_the_results_folder() {
    let w = documents_world().await;
    team(&w, Some(FolderAccess::ReadAndChange));
    let outcome = w
        .start(w.request(COMPARE, compare_values(&w)))
        .await
        .unwrap();
    assert!(
        matches!(outcome, StartTaskOutcome::Started { .. }),
        "{outcome:?}"
    );
    let tasks = w.tasks();
    assert_eq!(tasks.len(), 1);
    // OH-PLF-1: `plan_first` comes last, straight after the folder sentence.
    let args = &tasks[0].0.arguments;
    assert_eq!(args.last().expect("arguments").name, "plan_first");
    let last = &args[args.len() - 2];
    assert_eq!(last.name, "results_folder");
    assert_eq!(
        last.value,
        format!(
            "Save the files this task makes in /Users/asha/Documents/ordin/Linked copies/results-{}.",
            w.f.ws
        )
    );
    // The inputs come first, in input order.
    assert_eq!(tasks[0].0.arguments[0].name, "reference");
    // No grant is made here (OH-TW-1 item 3): only the form's own read grant on Docs.
    assert_eq!(
        w.grants(),
        vec![(w.agent.agent_instance_id, w.docs, Some(FolderAccess::Read))]
    );
}

// Scenario: Edge — an agent without access to the results folder is told nothing (OH-TW-1)
#[tokio::test]
async fn edge_an_agent_without_access_to_the_results_folder_is_told_nothing() {
    let w = documents_world().await;
    team(&w, None);
    w.start(w.request(COMPARE, compare_values(&w)))
        .await
        .unwrap();
    assert!(results_arguments(&w.tasks()[0]).is_empty());
    assert_eq!(w.f.f.count("files.place"), 0, "the path is not even read");
}

// OH-TW-1: read alone is not enough; nor is another agent's grant.
#[tokio::test]
async fn edge_read_alone_or_another_agents_grant_names_nothing() {
    let w = documents_world().await;
    let place = team(&w, Some(FolderAccess::Read));
    let other = agent_grant(
        &w,
        AgentInstanceId::new(),
        place,
        FolderAccess::ReadAndChange,
    );
    w.f.workspaces.grants.lock().unwrap().push(other);
    w.start(w.request(COMPARE, compare_values(&w)))
        .await
        .unwrap();
    assert!(results_arguments(&w.tasks()[0]).is_empty());
}

// OH-TW-1: a workspace without a results folder (an own workspace) names nothing.
#[tokio::test]
async fn edge_a_workspace_without_a_results_folder_names_nothing() {
    let w = documents_world().await;
    w.start(w.request(COMPARE, compare_values(&w)))
        .await
        .unwrap();
    assert!(results_arguments(&w.tasks()[0]).is_empty());
    assert_eq!(w.f.f.count("workspaces.grants"), 0);
}

// OH-TW-1 item 1: a command delegated without inputs gains the argument after its other arguments.
#[tokio::test]
async fn edge_a_delegated_command_gains_the_argument_after_its_own() {
    let w = documents_world().await;
    team(&w, Some(FolderAccess::ReadAndChange));
    // The agent may use Docs, so no access card holds the task back (OH-ACC-1).
    w.f.workspaces.folders.lock().unwrap()[0].granted = true;
    w.f.inspector.agents.lock().unwrap()[0]
        .commands
        .push(DirectoryCommand {
            name: "compare-quotes".into(),
            ..Default::default()
        });
    w.f.open().await;
    w.f.tool(
        "delegate",
        json!({
            "agent": w.agent.agent_instance_id.to_string(),
            "brief": "Compare the quotes",
            "command": "compare-quotes",
            "arguments": "Kestrel and Acme"
        }),
    )
    .await
    .unwrap();
    assert_eq!(
        argument_pairs(&w.tasks()[0]),
        vec![
            ("arguments".to_owned(), "Kestrel and Acme".to_owned()),
            ("results_folder".to_owned(), results_sentence(&w)),
        ]
    );
}

// OH-TW-1 item 1: inputs that already name `results_folder` get no second one.
#[tokio::test]
async fn edge_inputs_that_already_name_results_folder_get_no_second_one() {
    let command = DirectoryCommand {
        name: "/file-results".into(),
        command_id: "urn:ordin:acme:commands:file-results".into(),
        title: Some("File the results".into()),
        inputs: Some(vec![input(
            "results_folder",
            "Where to file them",
            TaskInputKind::ShortText,
        )]),
        ..Default::default()
    };
    let w = world(
        "urn:ordin:acme:workspaces:analyst",
        "document_only",
        vec![command],
    )
    .await;
    team(&w, Some(FolderAccess::ReadAndChange));
    // The agent may use Docs, so no access card holds the task back (OH-ACC-1).
    w.f.workspaces.folders.lock().unwrap()[0].granted = true;
    w.start(w.request(
        "urn:ordin:acme:commands:file-results",
        vec![text("results_folder", "Archive")],
    ))
    .await
    .unwrap();
    assert_eq!(
        argument_pairs(&w.tasks()[0]),
        vec![("results_folder".to_owned(), "Archive".to_owned())]
    );
}

fn numbered_arguments(n: usize) -> Vec<ordin_types::domain::runs::TaskArgument> {
    (0..n)
        .map(|i| ordin_types::domain::runs::TaskArgument {
            name: format!("a{i}"),
            value: "x".into(),
        })
        .collect()
}

// OH-TW-1 item 1: a task that already holds 50 arguments gets no such argument.
#[tokio::test]
async fn edge_a_task_with_fifty_arguments_gets_no_results_folder() {
    let w = documents_world().await;
    team(&w, Some(FolderAccess::ReadAndChange));
    let mut full = numbered_arguments(50);
    let mut no_text = None;
    w.f.host
        .name_results_folder(w.f.ws, w.agent.agent_instance_id, &mut full, &mut no_text)
        .await;
    assert_eq!(full, numbered_arguments(50), "nothing is added");
    let mut room = numbered_arguments(49);
    w.f.host
        .name_results_folder(w.f.ws, w.agent.agent_instance_id, &mut room, &mut no_text)
        .await;
    assert_eq!(room.len(), 50);
    assert_eq!(room[49].name, "results_folder");
    assert_eq!(room[49].value, results_sentence(&w));
}

// OH-TW-1 item 1: a coding task gets no such argument; its files reach the team through the
// repository.
#[tokio::test]
async fn edge_a_coding_task_gets_no_results_folder() {
    let w = engineering_world().await;
    team(&w, Some(FolderAccess::ReadAndChange));
    *w.f.workspaces.repos.lock().unwrap() = vec![repo("acme/payments", w.docs)];
    w.f.projects
        .projects
        .lock()
        .unwrap()
        .insert(w.docs, (ordin_types::ProjectId::new(), true));
    w.start(w.request(
        APPLY,
        vec![
            document("plan", w.docs, "plans/03-key-rotation.md"),
            text("phase", "2"),
        ],
    ))
    .await
    .unwrap();
    let tasks = w.tasks();
    assert_eq!(tasks[0].1, WorkKind::Code);
    assert!(results_arguments(&tasks[0]).is_empty());
    assert_eq!(w.f.f.count("workspaces.results_folder"), 0);
}

// OH-TW-1 item 2: a free-text task gains the sentence after its text and one blank line.
#[tokio::test]
async fn edge_a_free_text_task_gains_the_sentence_after_a_blank_line() {
    let w = documents_world().await;
    team(&w, Some(FolderAccess::ReadAndChange));
    // The agent may use Docs, so no access card holds the task back (OH-ACC-1).
    w.f.workspaces.folders.lock().unwrap()[0].granted = true;
    w.f.open().await;
    w.f.tool(
        "delegate",
        json!({ "agent": w.agent.agent_instance_id.to_string(), "brief": "Compare the quotes" }),
    )
    .await
    .unwrap();
    let tasks = w.tasks();
    let expected = format!(
        "Compare the quotes\n\n{}\n\n{PLAN_FIRST}",
        results_sentence(&w)
    );
    assert_eq!(tasks[0].0.free_text.as_deref(), Some(expected.as_str()));
    assert!(tasks[0].0.arguments.is_empty());
}

// OH-TW-1 item 2: the text stays within 8,000 characters, or nothing is added.
#[tokio::test]
async fn edge_a_free_text_over_eight_thousand_characters_gains_nothing() {
    let w = documents_world().await;
    team(&w, Some(FolderAccess::ReadAndChange));
    // The agent may use Docs, so no access card holds the task back (OH-ACC-1).
    w.f.workspaces.folders.lock().unwrap()[0].granted = true;
    let added = 2 + results_sentence(&w).chars().count();
    let mut no_arguments = Vec::new();
    // Exactly 8,000 characters with the sentence: added.
    let mut fits = Some("é".repeat(8_000 - added));
    w.f.host
        .name_results_folder(
            w.f.ws,
            w.agent.agent_instance_id,
            &mut no_arguments,
            &mut fits,
        )
        .await;
    let fits = fits.expect("text");
    assert_eq!(fits.chars().count(), 8_000);
    assert!(fits.ends_with(&results_sentence(&w)));
    // One character more: nothing is added.
    let long = "é".repeat(8_001 - added);
    let mut over = Some(long.clone());
    w.f.host
        .name_results_folder(
            w.f.ws,
            w.agent.agent_instance_id,
            &mut no_arguments,
            &mut over,
        )
        .await;
    assert_eq!(over, Some(long));
    assert!(no_arguments.is_empty());
    // Through `delegate`: a brief of 8,000 characters starts unchanged.
    w.f.open().await;
    let brief = "b".repeat(8_000);
    w.f.tool(
        "delegate",
        json!({ "agent": w.agent.agent_instance_id.to_string(), "brief": brief }),
    )
    .await
    .unwrap();
    assert_eq!(w.tasks()[0].0.free_text.as_deref(), Some(brief.as_str()));
}

// OH-TW-2: a WorkspaceError or FileError leaves the argument out, and the task starts as before.
// spec: ordin-desktop/components/OrdinHost#OH-TW-2
#[tokio::test]
async fn error_an_unread_results_folder_leaves_the_argument_out_and_the_task_starts() {
    for (call, code, retryable) in [
        (
            "workspaces.results_folder",
            "WS_DATASTORE_UNAVAILABLE",
            true,
        ),
        ("workspaces.grants", "WS_NOT_FOUND", false),
        ("files.place", "FILE_PLACE_NOT_FOUND", false),
    ] {
        let w = documents_world().await;
        team(&w, Some(FolderAccess::ReadAndChange));
        w.f.f.always(call, code, retryable);
        let outcome = w
            .start(w.request(COMPARE, compare_values(&w)))
            .await
            .unwrap();
        assert!(
            matches!(outcome, StartTaskOutcome::Started { .. }),
            "{call}: {outcome:?}"
        );
        let tasks = w.tasks();
        assert_eq!(tasks.len(), 1, "{call}: the task starts");
        assert!(results_arguments(&tasks[0]).is_empty(), "{call}");
        assert_eq!(
            argument_pairs(&tasks[0]).len(),
            2,
            "{call}: the inputs as before"
        );
        // OH-PLF-1: the plan sentence does not depend on the folder.
        assert_eq!(plan_first_values(&tasks[0]).len(), 1, "{call}");
    }
}

// ---------------------------------------------------------------- OH-TF-5, OH-ACC-2, OH-DLG-3

/// The person's question about a file in "Docs", as the scenario words it.
async fn ask_about_cv(w: &World) {
    w.f.open().await;
    w.f.say(
        "Tell me more about \u{201c}CV.pdf\u{201d}.",
        vec![doc(w.docs, "CVs/CV.pdf")],
    )
    .await;
}

fn plain_brief(w: &World) -> serde_json::Value {
    json!({
        "agent": w.agent.agent_instance_id.to_string(),
        "brief": "Read CV.pdf (in Docs: CVs/CV.pdf) and say what is in it."
    })
}

async fn question_of(w: &World) -> (BlockId, ordin_service_api::blocks::QuestionBlock) {
    let asked = waiting_of(&w.f, "question");
    assert_eq!(asked.len(), 1, "one folder question waits");
    let row = {
        let mut c = w.f.pool.acquire().await.unwrap();
        crate::store::block(&mut c, asked[0].block_id)
            .await
            .unwrap()
            .unwrap()
    };
    let Block::Question(q) = row.block else {
        panic!("a question")
    };
    (asked[0].block_id, q)
}

async fn answer(w: &World, block_id: BlockId, choice: &str) {
    w.f.host
        .answer_block(
            w.f.ws,
            block_id,
            BlockAnswer::Choice {
                choice: choice.to_owned(),
            },
        )
        .await
        .unwrap();
}

fn turns_with(w: &World, part: &str) -> usize {
    w.f.supervisor
        .turn_texts()
        .iter()
        .filter(|t| t.contains(part))
        .count()
}

// Scenario: A command Ordin chose, with every input filled, starts without a form (OH-CMD-1)
// spec: ordin-desktop/components/OrdinHost#OH-CMD-1
#[tokio::test]
async fn happy_path_a_command_ordin_chose_starts_without_a_form() {
    let w = documents_world().await;
    w.f.workspaces.folders.lock().unwrap()[0].granted = true;
    ask_about_cv(&w).await;
    let out =
        w.f.tool(
            "delegate",
            json!({
                "agent": w.agent.agent_instance_id.to_string(),
                "brief": "Summarise CV.pdf",
                "command": "/summarise-document",
                "inputs": { "document": "Docs: CVs/CV.pdf", "length": "One page" }
            }),
        )
        .await
        .unwrap();
    assert_eq!(out.text, "Started: Document agent is working on it.");
    assert!(waiting_of(&w.f, "form").is_empty(), "no form opens");
    let tasks = w.tasks();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].0.command.as_deref(), Some("summarise-document"));
    assert!(w.grants().is_empty(), "nothing is granted");
}

// Scenario: Edge — a command Ordin chose, in a folder the agent cannot read, asks with one card (OH-CMD-1)
// spec: ordin-desktop/components/OrdinHost#OH-CMD-1
#[tokio::test]
async fn edge_a_command_ordin_chose_asks_for_the_folder_with_one_card() {
    let w = documents_world().await;
    ask_about_cv(&w).await;
    let out =
        w.f.tool(
            "delegate",
            json!({
                "agent": w.agent.agent_instance_id.to_string(),
                "brief": "Summarise CV.pdf",
                "command": "/summarise-document",
                "inputs": { "document": "Docs: CVs/CV.pdf", "length": "One page" }
            }),
        )
        .await
        .unwrap();
    assert!(
        out.text.starts_with("Nothing has started yet."),
        "{}",
        out.text
    );
    assert!(waiting_of(&w.f, "form").is_empty(), "no form opens");
    let (block_id, q) = question_of(&w).await;
    assert_eq!(q.question, "Document agent needs to read Docs to answer.");
    assert!(w.tasks().is_empty());
    answer(&w, block_id, "Allow").await;
    assert_eq!(w.tasks().len(), 1, "Allow starts the chosen task");
}

// Scenario: Edge — a task named in other letters still counts as named (OH-TF-5)
#[tokio::test]
async fn edge_a_task_named_by_title_in_any_case_opens_its_form() {
    let w = documents_world().await;
    w.f.open().await;
    w.f.say(
        "run summarise a document on CV.pdf",
        vec![doc(w.docs, "CVs/CV.pdf")],
    )
    .await;
    let out =
        w.f.tool(
            "delegate",
            json!({
                "agent": w.agent.agent_instance_id.to_string(),
                "brief": "Summarise CV.pdf",
                "command": "/summarise-document",
                "inputs": { "document": "Docs: CVs/CV.pdf" }
            }),
        )
        .await
        .unwrap();
    assert_eq!(
        out.text,
        "I opened the form for Summarise a document beside the conversation; the person checks it and starts it."
    );
    assert_eq!(waiting_of(&w.f, "form").len(), 1);
    assert!(
        waiting_of(&w.f, "question").is_empty(),
        "no folder question for a named task"
    );
}

// Error-table row: a command Ordin chose with a required input missing (OH-CMD-1 step 4).
// spec: ordin-desktop/components/OrdinHost#OH-CMD-1
#[tokio::test]
async fn error_a_chosen_command_missing_an_input_asks_ordin_to_ask_the_person() {
    let w = documents_world().await;
    w.f.open().await;
    let e =
        w.f.tool(
            "delegate",
            json!({
                "agent": w.agent.agent_instance_id.to_string(),
                "brief": "Summarise it",
                "command": "/summarise-document",
                "inputs": { "length": "One page" }
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(e.code, "OH_INPUT_INVALID");
    assert_eq!(
        e.message,
        "Summarise a document needs Document to summarise. If the agent can make it, delegate again without this command and ask in the brief for it to be made first; otherwise ask the person for it in one question, then delegate again."
    );
    assert!(waiting_of(&w.f, "form").is_empty());
    assert!(w.tasks().is_empty());
}

// Scenario: Happy path — the agent cannot read the folder, so one card asks (OH-ACC-2)
// spec: ordin-desktop/components/OrdinHost#OH-ACC-2
#[tokio::test]
async fn happy_path_no_grant_shows_the_folder_question() {
    let w = documents_world().await;
    ask_about_cv(&w).await;
    let out = w.f.tool("delegate", plain_brief(&w)).await.unwrap();
    assert_eq!(
        out.text,
        "Nothing has started yet. I asked the person to let Document agent read Docs; the task starts when they press Allow. Tell them in one sentence what Document agent will do."
    );
    let (_, q) = question_of(&w).await;
    assert_eq!(q.question, "Document agent needs to read Docs to answer.");
    assert_eq!(q.choices, vec!["Allow".to_owned(), "Not now".to_owned()]);
    assert!(!q.allow_other);
    assert!(w.tasks().is_empty(), "nothing starts");
    assert!(w.grants().is_empty(), "nothing is granted");
    assert!(waiting_of(&w.f, "access").is_empty(), "no tick-box card");
}

// Scenario: Happy path — Allow grants that folder, starts the task, and its answer comes back (OH-ACC-2)
#[tokio::test]
async fn happy_path_allow_grants_the_folder_starts_the_task_and_the_answer_comes_back() {
    let w = documents_world().await;
    ask_about_cv(&w).await;
    w.f.tool("delegate", plain_brief(&w)).await.unwrap();
    let (block_id, _) = question_of(&w).await;
    answer(&w, block_id, "Allow").await;
    assert_eq!(
        w.grants(),
        vec![(w.agent.agent_instance_id, w.docs, Some(FolderAccess::Read))],
        "read access to that folder only"
    );
    let tasks = w.tasks();
    assert_eq!(tasks.len(), 1, "the task starts");
    assert_eq!(tasks[0].0.command, None);
    let f = &w.f;
    assert!(
        eventually(|| turns_with(&w, "Started: Document agent is working on it.") == 1).await,
        "Ordin is told the task started"
    );
    let run = *f.supervisor.task_runs.lock().unwrap().last().unwrap();
    f.supervisor.end_with(
        run,
        ordin_runtime_adapter::RunEnd {
            reason: ordin_runtime_adapter::RunEndReason::Completed,
            final_message: Some("The CV is Ana Silva's: ten years in logistics.".to_owned()),
            artefacts: vec![],
        },
    );
    let mut produced = None;
    for _ in 0..200 {
        let bodies: Vec<(String, String)> =
            sqlx::query_as("SELECT body, author FROM ordin_blocks ORDER BY shown_at")
                .fetch_all(&f.pool)
                .await
                .unwrap();
        produced = bodies.into_iter().find(|(b, _)| b.contains("\"produced\""));
        if produced.is_some() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let (body, author) = produced.expect("the answer comes back into the conversation");
    assert!(body.contains("The CV is Ana Silva's: ten years in logistics."));
    assert_eq!(author, "ordin");
}

// Scenario: Edge — Not now grants nothing and starts nothing (OH-ACC-2)
#[tokio::test]
async fn edge_not_now_grants_nothing() {
    let w = documents_world().await;
    ask_about_cv(&w).await;
    w.f.tool("delegate", plain_brief(&w)).await.unwrap();
    let (block_id, _) = question_of(&w).await;
    answer(&w, block_id, "Not now").await;
    assert!(w.grants().is_empty());
    assert!(!w.holds_grant());
    assert!(w.tasks().is_empty());
    assert!(
        eventually(|| turns_with(
            &w,
            "The person chose Not now: Document agent may not read Docs, so nothing started."
        ) == 1)
        .await
    );
}

// Scenario: Edge — asked once for each message of the person (OH-ACC-2)
#[tokio::test]
async fn edge_the_folder_is_asked_about_once_per_message() {
    let w = documents_world().await;
    ask_about_cv(&w).await;
    w.f.tool("delegate", plain_brief(&w)).await.unwrap();
    let (block_id, _) = question_of(&w).await;
    answer(&w, block_id, "Not now").await;
    // The same message: not asked again.
    w.f.tool("delegate", plain_brief(&w)).await.unwrap();
    assert!(waiting_of(&w.f, "question").is_empty());
    // A new message with the file: asked again.
    w.f.say("Try CV.pdf again", vec![doc(w.docs, "CVs/CV.pdf")])
        .await;
    let out = w.f.tool("delegate", plain_brief(&w)).await.unwrap();
    assert!(
        out.text.starts_with("Nothing has started yet."),
        "{}",
        out.text
    );
    assert_eq!(waiting_of(&w.f, "question").len(), 1);
}

// Edge: a granted folder, or a message with no file, asks nothing (OH-ACC-2).
#[tokio::test]
async fn edge_a_granted_folder_or_no_file_asks_nothing() {
    let w = documents_world().await;
    w.f.workspaces.folders.lock().unwrap()[0].granted = true;
    ask_about_cv(&w).await;
    w.f.tool("delegate", plain_brief(&w)).await.unwrap();
    assert!(waiting_of(&w.f, "question").is_empty());
    assert_eq!(w.tasks().len(), 1);
}

// Error-table row: the folders cannot be read, so nothing is asked (OH-ACC-2).
#[tokio::test]
async fn error_the_folders_cannot_be_read_and_nothing_is_asked() {
    let w = documents_world().await;
    ask_about_cv(&w).await;
    w.f.f
        .always("workspaces.agent_folders", "WS_DATASTORE_UNAVAILABLE", true);
    let out = w.f.tool("delegate", plain_brief(&w)).await.unwrap();
    assert_eq!(out.text, "Started: Document agent is working on it.");
    assert!(waiting_of(&w.f, "question").is_empty());
}

// Error-table row: the second grant fails on Allow; the first is taken back, nothing starts and
// Ordin is told (OH-ACC-2).
#[tokio::test]
async fn error_a_grant_that_fails_on_allow_takes_back_the_others_and_starts_nothing() {
    let w = documents_world().await;
    let sources = PlaceId::new();
    w.f.workspaces.folders.lock().unwrap().push(AgentFolder {
        place_id: sources,
        name: "Sources".into(),
        read_only: true,
        granted: false,
    });
    w.f.open().await;
    w.f.say(
        "Compare these two",
        vec![doc(w.docs, "a.pdf"), doc(sources, "b.pdf")],
    )
    .await;
    w.f.tool("delegate", plain_brief(&w)).await.unwrap();
    let (block_id, q) = question_of(&w).await;
    assert_eq!(
        q.question,
        "Document agent needs to read Docs and Sources to answer."
    );
    // The first grant (Docs) is made; the second (Sources) fails; the removal of Docs works.
    w.f.f
        .fail_nth("workspaces.set_grant", 2, "WS_DATASTORE_UNAVAILABLE", true);
    answer(&w, block_id, "Allow").await;
    assert_eq!(
        w.grants(),
        vec![
            (w.agent.agent_instance_id, w.docs, Some(FolderAccess::Read)),
            (w.agent.agent_instance_id, w.docs, None),
        ],
        "Docs is granted, then taken back"
    );
    assert!(w
        .f
        .workspaces
        .folders
        .lock()
        .unwrap()
        .iter()
        .all(|f| !f.granted));
    assert!(w.tasks().is_empty(), "nothing starts");
    assert!(
        eventually(|| turns_with(
            &w,
            "Document agent could not be given access to Docs and Sources (WS_DATASTORE_UNAVAILABLE), so nothing started."
        ) == 1)
        .await
    );
}

// Scenario: Happy path — a listed "/x" command starts under its bare name, by delegation and from
// its form (OH-DLG-3)
// spec: ordin-desktop/components/OrdinHost#OH-DLG-3
#[tokio::test]
async fn happy_path_a_listed_slash_command_starts_under_its_bare_name() {
    let w = documents_world().await;
    w.f.workspaces.folders.lock().unwrap()[0].granted = true;
    w.f.inspector.agents.lock().unwrap()[0]
        .commands
        .push(DirectoryCommand {
            name: "/compare-quotes".into(),
            ..Default::default()
        });
    w.f.open().await;
    for named in ["/compare-quotes", "compare-quotes"] {
        w.f.tool(
            "delegate",
            json!({
                "agent": w.agent.agent_instance_id.to_string(),
                "brief": "Compare the quotes",
                "command": named,
                "arguments": "Kestrel and Acme"
            }),
        )
        .await
        .unwrap();
    }
    let outcome = w
        .start(w.request(SUMMARISE, vec![document("document", w.docs, "a.pdf")]))
        .await
        .unwrap();
    assert!(
        matches!(outcome, StartTaskOutcome::Started { .. }),
        "{outcome:?}"
    );
    let commands: Vec<Option<String>> = w.tasks().iter().map(|t| t.0.command.clone()).collect();
    assert_eq!(
        commands,
        vec![
            Some("compare-quotes".to_owned()),
            Some("compare-quotes".to_owned()),
            Some("summarise-document".to_owned()),
        ]
    );
}

// OH-DLG-3: an install that records a session name runs the stem after its plugin prefix.
#[test]
fn edge_the_run_name_is_the_session_name_without_its_plugin() {
    let mut c = summarise_command();
    assert_eq!(crate::task_form::run_command_name(&c), "summarise-document");
    c.session_name = Some("document-agent:summarise-document".into());
    assert_eq!(crate::task_form::run_command_name(&c), "summarise-document");
}

// Scenario: The directory tells Ordin to fill a task's inputs itself (OH-CMD-2)
// spec: ordin-desktop/components/OrdinHost#OH-CMD-2
#[test]
fn edge_the_directory_tells_ordin_to_fill_a_tasks_inputs() {
    let mut a = agent("Document agent");
    a.commands = vec![summarise_command()];
    let text = crate::seed::directory_text(&[a.clone()], false);
    assert!(
        text.contains("  Tasks with inputs: pass the command and fill its inputs from the request; the form opens only when the person named the task.\n"),
        "{text}"
    );
    a.commands = vec![DirectoryCommand {
        name: "compare-quotes".into(),
        ..Default::default()
    }];
    let text = crate::seed::directory_text(&[a], false);
    assert!(!text.contains(crate::seed::NAMED_TASKS_LINE));
}

// Scenario: Happy path — description and use cases reach Ordin (PI-DIR-2)
// spec: ordin-desktop/components/PackageInspector#PI-DIR-2
#[test]
fn seed_directory_prints_use_cases_and_is_byte_stable() {
    let mut a = agent("Quote agent");
    a.use_cases = vec![
        ordin_package_inspector::DirectoryUseCase {
            title: "Compare quotes".into(),
            summary: "Puts supplier quotes side by side.".into(),
        },
        ordin_package_inspector::DirectoryUseCase {
            title: "Chase suppliers".into(),
            summary: "Writes the reminder emails.".into(),
        },
    ];
    let text = crate::seed::directory_text(&[a.clone()], false);
    assert!(
        text.contains("  Use cases: Compare quotes — Puts supplier quotes side by side.; Chase suppliers — Writes the reminder emails.\n"),
        "{text}"
    );
    assert_eq!(text, crate::seed::directory_text(&[a], false));
}

// Scenario: Edge case — no use cases (PI-DIR-2)
// spec: ordin-desktop/components/PackageInspector#PI-DIR-2
#[test]
fn seed_directory_prints_no_use_cases_line_without_use_cases() {
    let text = crate::seed::directory_text(&[agent("Plain agent")], false);
    assert!(!text.contains("Use cases:"), "{text}");
}

// Scenario: Edge — the fixed instructions version (OH-TF-6)
// spec: ordin-desktop/components/OrdinHost#OH-TF-6
// Advanced to 1.4.0 by OH-TOP-2 (amended January 2026 (user decision; Approved by the user January 2026)).
// spec: ordin-desktop/components/OrdinHost#OH-TOP-2
// Advanced to 1.6.0 by OH-CMD-3, then to 1.7.0 by ADR-138 (find_files and save_in), then to
// 1.8.0 by OH-TALK-6 (task_progress and tell_task), then to 2.0.0 by OH-DR-10 (the rewrite).
// spec: ordin-desktop/components/OrdinHost#OH-CMD-3
// spec: ordin-desktop/components/OrdinHost#OH-TALK-6
// spec: ordin-desktop/components/OrdinHost#OH-DR-10
#[test]
fn edge_the_fixed_instructions_version_is_2_0_0() {
    assert_eq!(crate::FIXED_INSTRUCTIONS_VERSION, "2.5.0");
}

// Scenario: Happy path — Dismiss on a task's form starts nothing and Ordin is told (OH-DIS-2)
// spec: ordin-desktop/components/OrdinHost#OH-DIS-2
#[tokio::test]
async fn happy_path_dismiss_on_a_task_form_starts_nothing_and_ordin_is_told() {
    let w = documents_world().await;
    let block_id = w.ordin_form(&compare_command(), vec![]).await;
    w.f.host
        .answer_block(w.f.ws, block_id, BlockAnswer::Dismissed)
        .await
        .unwrap();
    assert!(waiting_of(&w.f, "form").is_empty(), "it leaves Needs you");
    assert!(w.tasks().is_empty(), "nothing starts");
    assert!(w.grants().is_empty(), "nothing is granted");
    assert!(
        eventually(|| turns_with(
            &w,
            "The person dismissed Compare documents: nothing was sent and nothing started."
        ) == 1)
        .await,
        "{:?}",
        w.f.supervisor.turn_texts()
    );
    // Its Start button now finds the form answered.
    let mut request = w.request(
        COMPARE,
        vec![
            document("reference", w.docs, "q2.pdf"),
            document("other", w.docs, "q3.pdf"),
        ],
    );
    request.block_id = Some(block_id);
    assert_eq!(
        w.start(request).await.unwrap_err().code(),
        "OH_BLOCK_ANSWERED"
    );
    assert!(w.tasks().is_empty());
}

// Scenario: Edge — Skip on the folder question is its Not now: nothing granted (OH-DIS-3, OH-ACC-2)
// spec: ordin-desktop/components/OrdinHost#OH-DIS-3
#[tokio::test]
async fn edge_skip_on_the_folder_question_grants_nothing() {
    let w = documents_world().await;
    ask_about_cv(&w).await;
    w.f.tool("delegate", plain_brief(&w)).await.unwrap();
    let (block_id, _) = question_of(&w).await;
    w.f.host
        .answer_block(w.f.ws, block_id, BlockAnswer::Dismissed)
        .await
        .unwrap();
    assert!(w.grants().is_empty(), "nothing is granted");
    assert!(!w.holds_grant());
    assert!(w.tasks().is_empty(), "nothing starts");
    assert!(
        waiting_of(&w.f, "question").is_empty(),
        "it leaves Needs you"
    );
    assert!(
        eventually(|| turns_with(
            &w,
            "The person chose Not now: Document agent may not read Docs, so nothing started."
        ) == 1)
        .await,
        "{:?}",
        w.f.supervisor.turn_texts()
    );
}

// ---------------------------------------------------------------- OH-ACC-3

fn change_brief(w: &World) -> serde_json::Value {
    json!({
        "agent": w.agent.agent_instance_id.to_string(),
        "brief": "Update the rates table in CV.pdf (in Docs: CVs/CV.pdf).",
        "changes_documents": true
    })
}

// Scenario: Happy path — changing a linked document asks for read and change, and Allow grants it (OH-ACC-3)
// spec: ordin-desktop/components/OrdinHost#OH-ACC-3
#[tokio::test]
async fn happy_path_changing_a_linked_document_asks_for_read_and_change() {
    let w = documents_world().await;
    w.f.files
        .places
        .lock()
        .unwrap()
        .insert(w.docs, "/wc/docs".to_owned());
    ask_about_cv(&w).await;
    w.f.tool("delegate", change_brief(&w)).await.unwrap();
    let (block_id, q) = question_of(&w).await;
    assert_eq!(
        q.question,
        "Document agent needs to change Docs. Changes go back only after you approve them."
    );
    answer(&w, block_id, "Allow").await;
    assert_eq!(
        w.grants(),
        vec![(
            w.agent.agent_instance_id,
            w.docs,
            Some(FolderAccess::ReadAndChange)
        )],
        "read and change on the working copy only"
    );
    assert_eq!(w.tasks().len(), 1, "the task starts");
}

// Scenario: Happy path — changing a linked document with nothing attached still asks for read and change (OH-ACC-3, amended 2026-12-15)
// spec: ordin-desktop/components/OrdinHost#OH-ACC-3
#[tokio::test]
async fn happy_path_changing_a_linked_document_with_nothing_attached_asks() {
    let w = documents_world().await;
    w.f.files
        .places
        .lock()
        .unwrap()
        .insert(w.docs, "/wc/docs".to_owned());
    w.f.open().await;
    w.f.say("Please update the rates table.", vec![]).await;
    w.f.tool("delegate", change_brief(&w)).await.unwrap();
    let (block_id, q) = question_of(&w).await;
    assert_eq!(
        q.question,
        "Document agent needs to change Docs. Changes go back only after you approve them."
    );
    assert!(w.tasks().is_empty(), "nothing starts before the answer");
    answer(&w, block_id, "Allow").await;
    assert!(
        w.grants().contains(&(
            w.agent.agent_instance_id,
            w.docs,
            Some(FolderAccess::ReadAndChange)
        )),
        "{:?}",
        w.grants()
    );
    assert_eq!(w.tasks().len(), 1, "the task starts");
}

// Scenario: Edge — a Jira issue is never asked for change, so Allow grants the others (OH-ACC-3, amended 2026-12-15)
// spec: ordin-desktop/components/OrdinHost#OH-ACC-3
#[tokio::test]
async fn edge_a_jira_issue_is_never_asked_for_change() {
    let w = documents_world().await;
    let issue = PlaceId::new();
    w.f.workspaces.folders.lock().unwrap().push(AgentFolder {
        place_id: issue,
        name: "PROC-12".into(),
        read_only: true,
        granted: true,
    });
    {
        let mut places = w.f.files.places.lock().unwrap();
        places.insert(w.docs, "/wc/docs".to_owned());
        places.insert(issue, "/wc/proc-12".to_owned());
    }
    w.f.open().await;
    w.f.say("Please update the rates table.", vec![]).await;
    w.f.tool("delegate", change_brief(&w)).await.unwrap();
    let (block_id, q) = question_of(&w).await;
    assert_eq!(
        q.question,
        "Document agent needs to change Docs. Changes go back only after you approve them."
    );
    answer(&w, block_id, "Allow").await;
    assert_eq!(w.tasks().len(), 1, "the task starts");
}

// Scenario: Edge — work that changes no linked document, with nothing attached, asks nothing (OH-ACC-3)
// spec: ordin-desktop/components/OrdinHost#OH-ACC-3
#[tokio::test]
async fn edge_no_change_to_a_linked_document_with_nothing_attached_asks_nothing() {
    let w = documents_world().await;
    w.f.files
        .places
        .lock()
        .unwrap()
        .insert(w.docs, "/wc/docs".to_owned());
    let mut brief = change_brief(&w);
    brief["changes_documents"] = json!(false);
    w.f.open().await;
    w.f.say("Please update the rates table.", vec![]).await;
    w.f.tool("delegate", brief).await.unwrap();
    assert!(waiting_of(&w.f, "question").is_empty(), "nothing is asked");
    assert_eq!(w.tasks().len(), 1, "the task starts");
}

// Scenario: Edge — a place that is not a linked document's working copy is only ever asked for reading (OH-ACC-3)
// spec: ordin-desktop/components/OrdinHost#OH-ACC-3
#[tokio::test]
async fn edge_a_persons_folder_is_never_asked_for_change() {
    let w = documents_world().await;
    ask_about_cv(&w).await;
    w.f.tool("delegate", change_brief(&w)).await.unwrap();
    let (block_id, q) = question_of(&w).await;
    assert_eq!(q.question, "Document agent needs to read Docs to answer.");
    answer(&w, block_id, "Allow").await;
    assert_eq!(
        w.grants(),
        vec![(w.agent.agent_instance_id, w.docs, Some(FolderAccess::Read))]
    );
}

fn open_project(w: &World, place: PlaceId) {
    w.f.projects
        .projects
        .lock()
        .unwrap()
        .insert(place, (ordin_types::ProjectId::new(), true));
}

// Scenario: Happy path — a document agent's document inside an open project makes it code work (OH-TF-8)
// spec: ordin-desktop/components/OrdinHost#OH-TF-8
#[tokio::test]
async fn happy_path_a_document_agents_document_in_an_open_project_is_code_work() {
    let w = documents_world().await;
    *w.f.workspaces.repos.lock().unwrap() = vec![repo("acme/payments", w.docs)];
    open_project(&w, w.docs);
    let outcome = w
        .start(w.request(
            SUMMARISE,
            vec![document("document", w.docs, "docs/design.md")],
        ))
        .await
        .unwrap();
    assert!(
        matches!(outcome, StartTaskOutcome::Started { .. }),
        "{outcome:?}"
    );
    assert_eq!(w.f.projects.coding.lock().unwrap().len(), 1);
    let tasks = w.tasks();
    assert_eq!(tasks[0].1, WorkKind::Code);
}

// Scenario: Happy path — a document agent's files in a plain folder run as documents work (OH-TF-8)
// Scenario: Happy path — a document agent given no files is not sent into a project (OH-TF-8)
// spec: ordin-desktop/components/OrdinHost#OH-TF-8
#[tokio::test]
async fn happy_path_a_document_agent_outside_a_project_runs_as_documents_work() {
    let w = documents_world().await;
    let project = PlaceId::new();
    *w.f.workspaces.repos.lock().unwrap() = vec![repo("acme/payments", project)];
    open_project(&w, project);
    let outcome = w
        .start(w.request(
            SUMMARISE,
            vec![document("document", w.docs, "notes/design.md")],
        ))
        .await
        .unwrap();
    assert!(
        matches!(outcome, StartTaskOutcome::Started { .. }),
        "{outcome:?}"
    );
    assert!(
        waiting_of(&w.f, "question").is_empty(),
        "no repository question"
    );
    assert!(
        w.f.projects.coding.lock().unwrap().is_empty(),
        "not code work"
    );
    let tasks = w.tasks();
    assert_eq!(tasks[0].1, WorkKind::Documents);
    assert!(tasks[0].3.is_none(), "no coding task");
}

// Scenario: Happy path — a system-changing agent given no files keeps rule 4 (OH-TF-8)
// spec: ordin-desktop/components/OrdinHost#OH-TF-8
#[tokio::test]
async fn happy_path_any_system_changing_agent_keeps_rule_four() {
    // Not the software-engineering package: the place comes from authority, not the package id.
    let w = world(
        "urn:ordin:default:workspaces:other-engineer",
        "system_changing",
        vec![apply_command()],
    )
    .await;
    let project = PlaceId::new();
    *w.f.workspaces.repos.lock().unwrap() = vec![repo("acme/payments", project)];
    open_project(&w, project);
    let outcome = w
        .start(w.request(
            APPLY,
            vec![document("plan", w.docs, "plans/03.md"), text("phase", "2")],
        ))
        .await
        .unwrap();
    assert!(
        matches!(outcome, StartTaskOutcome::Started { .. }),
        "{outcome:?}"
    );
    assert_eq!(w.f.projects.coding.lock().unwrap().len(), 1);
    assert_eq!(w.tasks()[0].1, WorkKind::Code);
}

// Scenario: Error — documents in a closed repository are refused for any agent (OH-TF-8)
// spec: ordin-desktop/components/OrdinHost#OH-TF-8
#[tokio::test]
async fn error_a_document_agents_document_in_a_closed_repository_is_refused() {
    let w = documents_world().await;
    *w.f.workspaces.repos.lock().unwrap() = vec![repo("acme/payments", w.docs)];
    let outcome = w
        .start(w.request(
            SUMMARISE,
            vec![document("document", w.docs, "docs/design.md")],
        ))
        .await
        .unwrap();
    let StartTaskOutcome::Waiting { text } = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(
        text,
        "The chosen documents are in acme/payments; open it as a project first."
    );
    assert!(!w.holds_grant(), "nothing granted");
    assert!(w.tasks().is_empty(), "nothing started");
}

// ---------------------------------------------------------------- OH-OUT-1, OH-OUT-4, OH-SUB-1 to OH-SUB-9

const OWN_ROOT: &str = "/Users/asha/Documents/ordin/Payments";

/// W has no results folder; its own folder is at OWN_ROOT. Returns the folder's place.
fn own_folder(w: &World) -> PlaceId {
    let place = PlaceId::new();
    *w.f.workspaces.own_folder.lock().unwrap() = Some(place);
    w.f.files
        .places
        .lock()
        .unwrap()
        .insert(place, OWN_ROOT.to_owned());
    place
}

/// OH-SUB-4: what the agent is told for `folder`.
fn own_sentence(folder: &str) -> String {
    format!(
        "Save the files this task makes in {OWN_ROOT}/{folder}. Name each file by what it holds, in a few words; if the name is taken, add (2). Do not change other files in {OWN_ROOT}."
    )
}

/// The own folder holds these folders: (folder, its direct sub-folders); "" is the root.
fn own_folders(w: &World, folders: &[(&str, &[&str])]) {
    let mut held = w.f.files.subfolders.lock().unwrap();
    for (folder, subs) in folders {
        held.insert(
            (*folder).to_owned(),
            subs.iter().map(|s| (*s).to_owned()).collect(),
        );
    }
}

/// The next answers to the one question, in order; an `Err` is the adapter's code.
fn answers(w: &World, answers: &[Result<&str, &str>]) {
    let mut queue = w.f.supervisor.answers.lock().unwrap();
    for a in answers {
        queue.push_back(a.map(str::to_owned).map_err(str::to_owned));
    }
}

fn asked(w: &World) -> Vec<ordin_runtime_adapter::AskOnce> {
    w.f.supervisor.asked.lock().unwrap().clone()
}

const ACME: &str =
    r#"{"summary":"Read Acme's supply agreement","category":"Suppliers","sub_category":"Acme"}"#;

// Scenario: Happy path — a request about a supplier's contract (OH-SUB-1, OH-SUB-4)
// spec: ordin-desktop/components/OrdinHost#OH-OUT-1
// spec: ordin-desktop/components/OrdinHost#OH-SUB-1
// spec: ordin-desktop/components/OrdinHost#OH-SUB-4
// spec: ordin-desktop/components/OrdinHost#OH-SUB-9
#[tokio::test]
async fn happy_path_a_request_about_a_suppliers_contract_is_filed_by_subject() {
    let w = documents_world().await;
    let own = own_folder(&w);
    own_folders(
        &w,
        &[("", &["Suppliers", "other"]), ("Suppliers", &["Acme"])],
    );
    answers(&w, &[Ok(&format!("```json\n{ACME}\n```"))]);
    let outcome = w
        .start(w.request(COMPARE, compare_values(&w)))
        .await
        .unwrap();
    assert!(
        matches!(outcome, StartTaskOutcome::Started { .. }),
        "{outcome:?}"
    );
    let tasks = w.tasks();
    assert_eq!(
        results_arguments(&tasks[0]),
        vec![own_sentence("Suppliers/Acme")]
    );
    assert_eq!(
        tasks[0].0.summary.as_deref(),
        Some("Read Acme's supply agreement")
    );
    assert!(w.grants().contains(&(
        w.agent.agent_instance_id,
        own,
        Some(FolderAccess::ReadAndChange)
    )));
    let q = &asked(&w)[0];
    assert_eq!(q.level, ordin_runtime_adapter::ModelLevel::Smaller);
    assert!(q.input.starts_with("REQUEST:\n"), "{}", q.input);
    assert!(q.input.contains("FILE: acme.pdf\n"), "{}", q.input);
    assert!(
        q.input
            .contains("FOLDERS:\nSuppliers\nSuppliers/Acme\nLANGUAGE: "),
        "{}",
        q.input
    );
    assert!(q.instructions.contains("Do not carry out the request"));
}

// Scenario: Edge — a new subject (OH-SUB-4)
#[tokio::test]
async fn edge_a_new_subject_is_named_and_ordin_creates_nothing() {
    let w = documents_world().await;
    own_folder(&w);
    answers(
        &w,
        &[Ok(
            r#"{"summary":"Plan the 2027 budget","category":"Finance","sub_category":"Budgets"}"#,
        )],
    );
    w.start(w.request(COMPARE, compare_values(&w)))
        .await
        .unwrap();
    assert_eq!(
        results_arguments(&w.tasks()[0]),
        vec![own_sentence("Finance/Budgets")]
    );
    assert!(w.f.files.moved.lock().unwrap().is_empty());
}

// OH-SUB-4: a name equal to an existing folder's but for case takes the existing spelling.
#[tokio::test]
async fn edge_an_existing_folder_keeps_its_spelling() {
    let w = documents_world().await;
    own_folder(&w);
    own_folders(&w, &[("", &["Suppliers"]), ("Suppliers", &["Acme"])]);
    answers(
        &w,
        &[Ok(
            r#"{"summary":"s","category":"suppliers","sub_category":"ACME"}"#,
        )],
    );
    w.start(w.request(COMPARE, compare_values(&w)))
        .await
        .unwrap();
    assert_eq!(
        results_arguments(&w.tasks()[0]),
        vec![own_sentence("Suppliers/Acme")]
    );
}

// Scenario: Edge — a type is not a subject (OH-SUB-3, OH-SUB-4)
// spec: ordin-desktop/components/OrdinHost#OH-SUB-3
#[tokio::test]
async fn edge_a_type_is_not_a_subject() {
    let w = documents_world().await;
    own_folder(&w);
    answers(
        &w,
        &[Ok(
            r#"{"summary":"Compare the quotes","category":"reports","sub_category":null}"#,
        )],
    );
    w.start(w.request(COMPARE, compare_values(&w)))
        .await
        .unwrap();
    let tasks = w.tasks();
    assert_eq!(results_arguments(&tasks[0]), vec![own_sentence("Unsorted")]);
    // The summary is still the task's (OH-SUB-9).
    assert_eq!(tasks[0].0.summary.as_deref(), Some("Compare the quotes"));
}

// Scenario: Error — no answer (OH-SUB-5)
// spec: ordin-desktop/components/OrdinHost#OH-SUB-5
#[tokio::test]
async fn error_no_answer_files_to_unsorted_and_the_task_starts() {
    for answer in [
        Err("RA_DEADLINE"),
        Err("RA_SIGNED_OUT"),
        Ok("I would rather not."),
    ] {
        let w = documents_world().await;
        own_folder(&w);
        answers(&w, &[answer]);
        let outcome = w
            .start(w.request(COMPARE, compare_values(&w)))
            .await
            .unwrap();
        assert!(
            matches!(outcome, StartTaskOutcome::Started { .. }),
            "{answer:?}"
        );
        let tasks = w.tasks();
        assert_eq!(
            results_arguments(&tasks[0]),
            vec![own_sentence("Unsorted")],
            "{answer:?}"
        );
        assert_eq!(tasks[0].0.summary, None, "{answer:?}");
    }
    // A harness that offers no question at all.
    let w = documents_world().await;
    own_folder(&w);
    w.start(w.request(COMPARE, compare_values(&w)))
        .await
        .unwrap();
    assert_eq!(
        results_arguments(&w.tasks()[0]),
        vec![own_sentence("Unsorted")]
    );
}

fn sha256_of(text: &str) -> String {
    use sha2::Digest;
    format!("{:x}", sha2::Sha256::digest(text.as_bytes()))
}

/// Starts a task filed to `Unsorted/` whose run wrote `path` at `hash`, then ends the run.
async fn unsorted_task_ends(w: &World, path: &str, hash: String) {
    let own = own_folder(w);
    own_folders(w, &[("", &["Suppliers"]), ("Suppliers", &["Acme"])]);
    answers(w, &[Err("RA_DEADLINE"), Ok(ACME)]);
    w.start(w.request(COMPARE, compare_values(w)))
        .await
        .unwrap();
    let run_id = w.f.supervisor.task_runs.lock().unwrap()[0];
    w.f.files
        .written_hashes
        .lock()
        .unwrap()
        .insert(run_id, vec![(own, path.to_owned(), hash)]);
    w.f.supervisor.end(run_id);
    for _ in 0..50 {
        if asked(w).len() >= 2 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
}

// Scenario: Happy path — filed at the end (OH-SUB-6)
// spec: ordin-desktop/components/OrdinHost#OH-SUB-6
#[tokio::test]
async fn happy_path_an_unsorted_task_is_filed_when_it_ends() {
    let w = documents_world().await;
    let path = "Unsorted/Notes on rates.md";
    unsorted_task_ends(&w, path, sha256_of(path)).await;
    assert_eq!(
        *w.f.files.moved.lock().unwrap(),
        vec![(path.to_owned(), "Suppliers/Acme/".to_owned())]
    );
    let q = &asked(&w)[1];
    assert!(q.input.contains("FILE: Notes on rates.md\n"), "{}", q.input);
}

// Scenario: Edge — the person's change is kept (OH-SUB-6, OH-SUB-7)
// spec: ordin-desktop/components/OrdinHost#OH-SUB-7
#[tokio::test]
async fn edge_a_file_the_person_changed_is_not_moved() {
    let w = documents_world().await;
    unsorted_task_ends(
        &w,
        "Unsorted/Notes on rates.md",
        sha256_of("the run's text"),
    )
    .await;
    assert!(w.f.files.moved.lock().unwrap().is_empty());
}

// Error Table: at the end, `files.move` refuses → the file stays; the task's end is still shown.
#[tokio::test]
async fn error_a_refused_move_leaves_the_file() {
    let w = documents_world().await;
    w.f.f.always("files.move_into", "FILE_MOVE_IN_USE", false);
    let path = "Unsorted/Notes on rates.md";
    unsorted_task_ends(&w, path, sha256_of(path)).await;
    assert!(w.f.files.moved.lock().unwrap().is_empty());
}

// Scenario: Edge — other can go (OH-SUB-8)
// spec: ordin-desktop/components/OrdinHost#OH-SUB-8
#[tokio::test]
async fn edge_other_is_never_offered_nor_written_to() {
    let w = documents_world().await;
    own_folder(&w);
    own_folders(&w, &[("", &["other", "reports", "Suppliers"])]);
    answers(
        &w,
        &[Ok(r#"{"summary":"Tidy the folder","category":"other"}"#)],
    );
    w.start(w.request(COMPARE, compare_values(&w)))
        .await
        .unwrap();
    let q = &asked(&w)[0];
    assert!(
        q.input.contains("FOLDERS:\nSuppliers\nLANGUAGE: "),
        "{}",
        q.input
    );
    assert_eq!(
        results_arguments(&w.tasks()[0]),
        vec![own_sentence("Unsorted")]
    );
}

// Scenario: Edge — a team workspace keeps its results folder (OH-OUT-1); the agent's read and change
// on the own folder (OH-FIND-5) is not an output grant.
#[tokio::test]
async fn edge_a_team_workspace_keeps_its_results_folder() {
    let w = documents_world().await;
    let own = own_folder(&w);
    team(&w, Some(FolderAccess::ReadAndChange));
    w.start(w.request(COMPARE, compare_values(&w)))
        .await
        .unwrap();
    assert_eq!(results_arguments(&w.tasks()[0]), vec![results_sentence(&w)]);
    // The own folder's read and change comes from OH-FIND-5 (amended 2026-12-09), not OH-OUT-1:
    // no results folder is named in the task's arguments.
    let _ = own;
    // Read once, for OH-FIND-5's grant only; OH-OUT-1 does not look for it.
    assert_eq!(w.f.f.count("workspaces.own_folder"), 1);
}

// Scenario: Edge — a coding task is not given an output folder; it asks for the summary only
// (OH-OUT-1, OH-SUB-1)
#[tokio::test]
async fn edge_a_coding_task_gets_no_own_folder() {
    let w = engineering_world().await;
    let own = own_folder(&w);
    *w.f.workspaces.repos.lock().unwrap() = vec![repo("acme/payments", w.docs)];
    w.f.projects
        .projects
        .lock()
        .unwrap()
        .insert(w.docs, (ordin_types::ProjectId::new(), true));
    answers(
        &w,
        &[Ok(
            r#"{"summary":"Apply phase 2 of the key rotation plan"}"#,
        )],
    );
    w.start(w.request(
        APPLY,
        vec![
            document("plan", w.docs, "plans/03-key-rotation.md"),
            text("phase", "2"),
        ],
    ))
    .await
    .unwrap();
    let tasks = w.tasks();
    assert_eq!(tasks[0].1, WorkKind::Code);
    assert!(results_arguments(&tasks[0]).is_empty());
    // The own folder's read and change comes from OH-FIND-5 (amended 2026-12-09), not OH-OUT-1:
    // no results folder is named in the task's arguments.
    let _ = own;
    assert_eq!(
        tasks[0].0.summary.as_deref(),
        Some("Apply phase 2 of the key rotation plan")
    );
    assert!(!asked(&w)[0].input.contains("FOLDERS:"));
}

// An agent that already holds read and change on the own folder gets no second grant.
#[tokio::test]
async fn edge_a_held_grant_is_not_set_again() {
    let w = documents_world().await;
    let own = own_folder(&w);
    let grant = agent_grant(
        &w,
        w.agent.agent_instance_id,
        own,
        FolderAccess::ReadAndChange,
    );
    w.f.workspaces.grants.lock().unwrap().push(grant);
    w.start(w.request(COMPARE, compare_values(&w)))
        .await
        .unwrap();
    assert_eq!(results_arguments(&w.tasks()[0]).len(), 1);
    assert!(!w.grants().iter().any(|(_, p, _)| *p == own));
}

// Scenario: Error — the own folder or the grant fails (OH-OUT-1, OH-OUT-4); a failed folder listing
// only leaves the folders out of the question (OH-SUB-3).
// spec: ordin-desktop/components/OrdinHost#OH-OUT-4
#[tokio::test]
async fn error_a_failure_leaves_the_sentence_out_and_the_task_starts() {
    for (call, code) in [
        ("workspaces.own_folder", "WS_NOT_FOUND"),
        ("files.place", "FILE_PLACE_NOT_FOUND"),
        ("workspaces.grants", "WS_DATASTORE_UNAVAILABLE"),
        ("workspaces.set_grant", "WS_NOT_ACTIVE"),
    ] {
        let w = documents_world().await;
        let own = own_folder(&w);
        w.f.f.always(call, code, false);
        let outcome = w.start(w.request(COMPARE, compare_values(&w))).await;
        if call == "workspaces.set_grant" {
            // The form's own read grant on Docs fails too, so the form start itself is refused;
            // check the step alone instead.
            let mut args = Vec::new();
            let mut text = None;
            let naming = crate::tools::TaskNaming {
                request: "Compare documents".into(),
                files: vec![],
            };
            w.f.host
                .name_task_folder(
                    w.f.ws,
                    w.agent.agent_instance_id,
                    &naming,
                    &mut args,
                    &mut text,
                )
                .await;
            assert!(args.is_empty(), "{call}");
            continue;
        }
        assert!(
            matches!(outcome, Ok(StartTaskOutcome::Started { .. })),
            "{call}: {outcome:?}"
        );
        let tasks = w.tasks();
        assert_eq!(tasks.len(), 1, "{call}: the task starts");
        assert!(results_arguments(&tasks[0]).is_empty(), "{call}");
        // The own folder's read and change comes from OH-FIND-5 (amended 2026-12-09), not OH-OUT-1.
        let _ = own;
    }
    let w = documents_world().await;
    own_folder(&w);
    w.f.f.always("files.subfolders", "FILE_IO", false);
    answers(&w, &[Ok(ACME)]);
    w.start(w.request(COMPARE, compare_values(&w)))
        .await
        .unwrap();
    assert_eq!(
        results_arguments(&w.tasks()[0]),
        vec![own_sentence("Suppliers/Acme")]
    );
}

// OH-OUT-3 and OH-SUB-8: `kind` is still accepted, and ignored.
#[tokio::test]
async fn edge_a_kind_is_accepted_and_ignored() {
    let w = documents_world().await;
    own_folder(&w);
    w.f.workspaces.folders.lock().unwrap()[0].granted = true;
    w.f.open().await;
    w.f.tool(
        "delegate",
        json!({
            "agent": w.agent.agent_instance_id.to_string(),
            "brief": "Turn these notes into something I can send",
            "kind": "drafts"
        }),
    )
    .await
    .unwrap();
    let expected = format!(
        "Turn these notes into something I can send\n\n{}\n\n{PLAN_FIRST}",
        own_sentence("Unsorted")
    );
    assert_eq!(w.tasks()[0].0.free_text.as_deref(), Some(expected.as_str()));
}

// Scenario: Error — an unknown kind is refused (OH-OUT-3)
#[tokio::test]
async fn error_an_unknown_kind_is_refused() {
    let w = documents_world().await;
    own_folder(&w);
    w.f.open().await;
    let err =
        w.f.tool(
            "delegate",
            json!({
                "agent": w.agent.agent_instance_id.to_string(),
                "brief": "Draw me something",
                "kind": "pictures"
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(err.code, "OH_INPUT_INVALID");
    assert_eq!(
        err.message,
        "kind must be one of designs, specs, plans, reports, summaries, minutes, drafts, other."
    );
    assert!(w.tasks().is_empty());
}

const PLAN_FIRST: &str = "Plan first: state 3 to 7 steps in the person's words with `plan`, then mark each step now when you start it and done when it is finished.";

fn plan_first_values(task: &SubmittedTask) -> Vec<String> {
    task.0
        .arguments
        .iter()
        .filter(|a| a.name == "plan_first")
        .map(|a| a.value.clone())
        .collect()
}

// Scenario: Happy path — the person starts a task from its form (OH-PLF-1)
// spec: ordin-desktop/components/OrdinHost#OH-PLF-1
#[tokio::test]
async fn happy_path_a_task_from_its_form_is_asked_for_a_plan() {
    let w = documents_world().await;
    team(&w, Some(FolderAccess::ReadAndChange));
    w.start(w.request(COMPARE, compare_values(&w)))
        .await
        .unwrap();
    let task = &w.tasks()[0];
    assert_eq!(plan_first_values(task), vec![PLAN_FIRST.to_owned()]);
    let names: Vec<&str> = task.0.arguments.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(&names[names.len() - 2..], ["results_folder", "plan_first"]);
}

// Scenario: Happy path — Ordin starts a task whose inputs need no form (OH-PLF-1)
#[tokio::test]
async fn happy_path_ordin_s_start_without_a_form_is_asked_for_a_plan() {
    let w = documents_world().await;
    w.f.workspaces.folders.lock().unwrap()[0].granted = true;
    w.f.open().await;
    w.f.say(
        "Run Summarise a document on strategy.pdf, a few lines",
        vec![],
    )
    .await;
    w.f.tool(
        "delegate",
        json!({
            "agent": w.agent.agent_instance_id.to_string(),
            "brief": "Summarise the strategy",
            "command": "/summarise-document",
            "inputs": { "document": "Docs: plans/strategy.pdf", "length": "A few lines" }
        }),
    )
    .await
    .unwrap();
    assert_eq!(
        plan_first_values(&w.tasks()[0]),
        vec![PLAN_FIRST.to_owned()]
    );
}

// Scenario: Edge case — no room for another argument (OH-PLF-1)
#[tokio::test]
async fn edge_no_room_or_one_already_there_adds_no_plan_first() {
    let ws = ordin_types::WorkspaceId::new();
    let mut full = numbered_arguments(50);
    assert!(!crate::tools::add_plan_first(ws, Some("t"), &mut full));
    assert_eq!(full, numbered_arguments(50), "nothing is added");
    let mut room = numbered_arguments(49);
    assert!(crate::tools::add_plan_first(ws, Some("t"), &mut room));
    assert_eq!(room[49].name, "plan_first");
    assert!(
        !crate::tools::add_plan_first(ws, None, &mut room),
        "never twice"
    );
    assert_eq!(room.len(), 50);
}

// OH-PLF-2 replaces OH-PLF-1's edge case: a delegated command without a form is asked too.
// spec: ordin-desktop/components/OrdinHost#OH-PLF-2
#[tokio::test]
async fn edge_a_delegated_command_without_a_form_gets_plan_first() {
    let w = documents_world().await;
    w.f.workspaces.folders.lock().unwrap()[0].granted = true;
    w.f.inspector.agents.lock().unwrap()[0]
        .commands
        .push(DirectoryCommand {
            name: "compare-quotes".into(),
            ..Default::default()
        });
    w.f.open().await;
    w.f.tool(
        "delegate",
        json!({
            "agent": w.agent.agent_instance_id.to_string(),
            "brief": "Compare the quotes",
            "command": "compare-quotes",
            "arguments": "Kestrel and Acme"
        }),
    )
    .await
    .unwrap();
    assert_eq!(
        plan_first_values(&w.tasks()[0]),
        vec![PLAN_FIRST.to_owned()]
    );
}

// Scenario: Happy path — a brief in the person's words (OH-PLF-2)
// spec: ordin-desktop/components/OrdinHost#OH-PLF-2
#[tokio::test]
async fn happy_path_a_free_text_brief_ends_with_plan_first() {
    let w = documents_world().await;
    w.f.workspaces.folders.lock().unwrap()[0].granted = true;
    w.f.open().await;
    w.f.tool(
        "delegate",
        json!({
            "agent": w.agent.agent_instance_id.to_string(),
            "brief": "Add bluestuff-approach.md to memory"
        }),
    )
    .await
    .unwrap();
    let task = &w.tasks()[0];
    let text = task.0.free_text.clone().unwrap_or_default();
    assert!(
        text.starts_with("Add bluestuff-approach.md to memory\n\n"),
        "{text}"
    );
    assert!(text.ends_with(&format!("\n\n{PLAN_FIRST}")), "{text}");
    assert!(
        plan_first_values(task).is_empty(),
        "free text gains no argument"
    );
}

// Scenario: Edge — Ordin already asked for a plan (OH-PLF-2)
#[tokio::test]
async fn edge_a_brief_that_already_asks_for_a_plan_is_not_asked_twice() {
    let w = documents_world().await;
    w.f.workspaces.folders.lock().unwrap()[0].granted = true;
    w.f.open().await;
    let brief = format!("Add bluestuff-approach.md to memory.\n\n{PLAN_FIRST}");
    w.f.tool(
        "delegate",
        json!({ "agent": w.agent.agent_instance_id.to_string(), "brief": brief }),
    )
    .await
    .unwrap();
    let text = w.tasks()[0].0.free_text.clone().unwrap_or_default();
    assert_eq!(text.matches("Plan first:").count(), 1, "{text}");
}

// OH-PLF-2 `full`: a free text that would pass 8,000 characters gains nothing.
#[tokio::test]
async fn edge_a_free_text_with_no_room_gains_no_plan_first() {
    let ws = ordin_types::WorkspaceId::new();
    let added = 2 + PLAN_FIRST.chars().count();
    let mut args = Vec::new();
    let mut fits = Some("é".repeat(8_000 - added));
    assert!(crate::tools::add_plan_first_to_task(
        ws, None, &mut args, &mut fits
    ));
    assert_eq!(fits.expect("text").chars().count(), 8_000);
    let long = "é".repeat(8_001 - added);
    let mut over = Some(long.clone());
    assert!(!crate::tools::add_plan_first_to_task(
        ws, None, &mut args, &mut over
    ));
    assert_eq!(over, Some(long));
    assert!(args.is_empty());
}

// ---------------------------------------------------------------- OH-SAVE-1 to OH-SAVE-6, OH-DEST-1 to OH-DEST-3

const DOCS_ROOT: &str = "/Users/asha/Documents/documents";

/// W links "Docs", a person's folder at DOCS_ROOT that the agent may only read; its own folder is
/// at OWN_ROOT. Answers the own folder's place.
async fn save_world() -> (World, PlaceId) {
    save_world_on(documents_world().await).await
}

/// `save_world` with the agents offered the sandbox's tools (OH-RUN-1).
async fn sandbox_save_world() -> (World, PlaceId) {
    let mut config = crate::testkit::config();
    config.sandbox_offered = true;
    let f = fixture_with(config, crate::testkit::policy()).await;
    let w = world_on(
        f,
        "urn:ordin:default:workspaces:document-agent",
        "document_only",
        vec![summarise_command(), compare_command(), draft_command()],
    )
    .await;
    save_world_on(w).await
}

async fn save_world_on(w: World) -> (World, PlaceId) {
    w.f.open().await;
    let own = own_folder(&w);
    w.f.files
        .places
        .lock()
        .unwrap()
        .insert(w.docs, DOCS_ROOT.to_owned());
    w.f.files.kinds.lock().unwrap().insert(
        w.docs,
        ordin_types::domain::places::PlaceKind::PersonsFolder,
    );
    w.f.files
        .kinds
        .lock()
        .unwrap()
        .insert(own, ordin_types::domain::places::PlaceKind::WorkspaceFolder);
    held(&w, w.docs, FolderAccess::Read);
    (w, own)
}

/// The agent holds `access` on `place`, as the Workspace Service answers it.
fn held(w: &World, place: PlaceId, access: FolderAccess) {
    let mut grants = w.f.workspaces.grants.lock().unwrap();
    grants.retain(|g| g.place_id != place);
    grants.push(ordin_types::domain::places::FolderGrant {
        id: ordin_types::FolderGrantId::new(),
        workspace_id: w.f.ws,
        grantee: ordin_types::domain::places::Grantee::AgentInstance {
            agent_instance_id: w.agent.agent_instance_id,
        },
        place_id: place,
        access,
        granted_at: ordin_types::time::Timestamp::now(),
    });
}

impl World {
    async fn delegate_saving(
        &self,
        save_in: Option<&str>,
    ) -> Result<ordin_mcp_front::ToolOutput, ordin_mcp_front::ToolFailure> {
        let mut args = json!({
            "agent": self.agent.agent_instance_id.to_string(),
            "brief": "Write up the casino approach",
        });
        if let Some(save_in) = save_in {
            args["save_in"] = json!(save_in);
        }
        self.f.tool("delegate", args).await
    }

    fn free_text(&self) -> String {
        self.tasks()[0].0.free_text.clone().unwrap_or_default()
    }

    /// Ends the first task's run and waits for its end to be handled.
    async fn end_first_run(&self) {
        let run_id = self.f.supervisor.task_runs.lock().unwrap()[0];
        self.f.supervisor.end(run_id);
        let host = self.f.host.clone();
        assert!(
            eventually(move || !crate::host::lock(&host.state).finish.contains_key(&run_id)).await
        );
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

fn docs_sentence(folder: &str) -> String {
    format!(
        "Save the files this task makes in {DOCS_ROOT}/{folder}. Name each file by what it holds, in a few words; if the name is taken, add (2). Do not change other files in {DOCS_ROOT}."
    )
}

// Scenario: Happy path — saved where the person said (OH-SAVE-1 to OH-SAVE-5, OH-DEST-1)
// spec: ordin-desktop/components/OrdinHost#OH-SAVE-1
// spec: ordin-desktop/components/OrdinHost#OH-SAVE-3
// spec: ordin-desktop/components/OrdinHost#OH-SAVE-4
// spec: ordin-desktop/components/OrdinHost#OH-SAVE-5
// spec: ordin-desktop/components/OrdinHost#OH-DEST-1
#[tokio::test]
async fn happy_path_saved_where_the_person_said() {
    let (w, _) = save_world().await;
    answers(&w, &[Ok(r#"{"summary":"Write up the casino approach"}"#)]);
    let out = w
        .delegate_saving(Some("docs/casino//./docs"))
        .await
        .unwrap();
    assert_eq!(out.text, "Started: Document agent is working on it.");
    assert!(
        w.free_text().contains(&docs_sentence("casino/docs")),
        "{}",
        w.free_text()
    );
    assert!(w.grants().contains(&(
        w.agent.agent_instance_id,
        w.docs,
        Some(FolderAccess::ReadAndChange)
    )));
    // No subject folder: the one question asks for the summary only, and nothing is unsorted.
    let q = asked(&w);
    assert_eq!(q.len(), 1);
    assert!(!q[0].input.contains("FOLDERS:"), "{}", q[0].input);
    assert_eq!(
        w.tasks()[0].0.summary.as_deref(),
        Some("Write up the casino approach")
    );
    assert!(crate::host::lock(&w.f.host.state).unsorted.is_empty());
    assert_eq!(
        *w.f.files.created.lock().unwrap(),
        vec![
            (w.docs, "casino".to_owned()),
            (w.docs, "casino/docs".to_owned())
        ]
    );
    // The run ends: read again, and a person's folder is left as made.
    held(&w, w.docs, FolderAccess::ReadAndChange);
    w.end_first_run().await;
    assert_eq!(
        w.grants().last(),
        Some(&(w.agent.agent_instance_id, w.docs, Some(FolderAccess::Read)))
    );
    assert!(w.f.files.removed.lock().unwrap().is_empty());
}

// Scenario: Happy path — a script runs without asking (OH-RUN-1, OH-RUN-2)
// spec: ordin-desktop/components/OrdinHost#OH-RUN-1
// spec: ordin-desktop/components/OrdinHost#OH-RUN-2
#[tokio::test]
async fn happy_path_a_script_runs_without_asking() {
    let (w, _) = sandbox_save_world().await;
    answers(&w, &[Ok(r#"{"summary":"Write up the casino approach"}"#)]);
    w.delegate_saving(Some("docs/casino/docs")).await.unwrap();
    let expected = format!(
        "Save the files this task makes in {DOCS_ROOT}/casino/docs. Run any script with the sandbox tools, not with commands; to save a script's file there, use saveTo with place id `{}` and a path under `casino/docs`. Name each file by what it holds",
        w.docs
    );
    assert!(w.free_text().contains(&expected), "{}", w.free_text());
    // The agent holds read and change on the place for the run, so `saveTo` may write there.
    assert!(w.grants().contains(&(
        w.agent.agent_instance_id,
        w.docs,
        Some(FolderAccess::ReadAndChange)
    )));

    // Without the sandbox's tools the sentence is left out.
    let (w, _) = save_world().await;
    w.delegate_saving(Some("docs/casino/docs")).await.unwrap();
    assert!(!w.free_text().contains("saveTo"), "{}", w.free_text());
}

// OH-RUN-2 for the own folder's subject sentence (OH-SUB-4).
// spec: ordin-desktop/components/OrdinHost#OH-RUN-2
#[tokio::test]
async fn the_subject_sentence_names_the_own_folder_for_save_to() {
    let (w, own) = sandbox_save_world().await;
    answers(
        &w,
        &[Ok(
            r#"{"summary":"s","category":"Finance","sub_category":"Budgets"}"#,
        )],
    );
    w.delegate_saving(None).await.unwrap();
    assert!(
        w.free_text().contains(&format!(
            "use saveTo with place id `{own}` and a path under `Finance/Budgets`."
        )),
        "{}",
        w.free_text()
    );
}

// OH-SAVE-4: a grant the person changed during the run is left as they set it; a grant the agent
// already held is not made, so nothing is set back.
// spec: ordin-desktop/components/OrdinHost#OH-SAVE-4
#[tokio::test]
async fn edge_a_grant_the_person_changed_or_already_held_is_left() {
    let (w, _) = save_world().await;
    w.delegate_saving(Some("Docs/casino")).await.unwrap();
    // The person took the grant back to Read during the run.
    held(&w, w.docs, FolderAccess::Read);
    let before = w.grants().len();
    w.end_first_run().await;
    assert_eq!(w.grants().len(), before);

    let (w, _) = save_world().await;
    held(&w, w.docs, FolderAccess::ReadAndChange);
    w.delegate_saving(Some("Docs")).await.unwrap();
    assert!(w
        .free_text()
        .contains(&format!("Save the files this task makes in {DOCS_ROOT}. ")));
    assert!(!w
        .grants()
        .iter()
        .any(|(_, p, a)| *p == w.docs && *a == Some(FolderAccess::ReadAndChange)));
    assert!(w.f.files.created.lock().unwrap().is_empty());
}

// Scenario: Happy path — the subject folder is made first (OH-DEST-1, OH-DEST-2)
// spec: ordin-desktop/components/OrdinHost#OH-DEST-1
// spec: ordin-desktop/components/OrdinHost#OH-DEST-2
#[tokio::test]
async fn happy_path_the_subject_folder_is_made_first() {
    let (w, own) = save_world().await;
    answers(&w, &[Err("RA_DEADLINE")]);
    w.delegate_saving(None).await.unwrap();
    assert_eq!(
        *w.f.files.created.lock().unwrap(),
        vec![(own, "Unsorted".to_owned())]
    );
    assert!(
        w.free_text().contains(&own_sentence("Unsorted")),
        "{}",
        w.free_text()
    );
    assert!(!w.free_text().contains("Create that folder"));
}

// Error Table: OH-DEST-1's create_folder fails → the sentence is given and the task starts.
// spec: ordin-desktop/components/OrdinHost#OH-DEST-2
#[tokio::test]
async fn error_a_folder_not_made_still_starts_the_task() {
    let (w, _) = save_world().await;
    w.f.f.always("files.create_folder", "FILE_IO", true);
    let out = w.delegate_saving(Some("Docs/casino/docs")).await.unwrap();
    assert_eq!(out.text, "Started: Document agent is working on it.");
    assert!(w.free_text().contains(&docs_sentence("casino/docs")));
}

// Scenario: Edge — an unused folder is tidied (OH-DEST-3)
// spec: ordin-desktop/components/OrdinHost#OH-DEST-3
#[tokio::test]
async fn edge_an_unused_folder_is_tidied() {
    let (w, own) = save_world().await;
    answers(
        &w,
        &[Ok(
            r#"{"summary":"Plan the budget","category":"Finance","sub_category":"Budgets"}"#,
        )],
    );
    w.delegate_saving(None).await.unwrap();
    assert!(w.free_text().contains(&own_sentence("Finance/Budgets")));
    w.end_first_run().await;
    assert_eq!(
        *w.f.files.removed.lock().unwrap(),
        vec![
            (own, "Finance/Budgets".to_owned()),
            (own, "Finance".to_owned())
        ]
    );
}

// OH-DEST-3: a folder that holds a file stops the walk; nothing above it is removed.
// spec: ordin-desktop/components/OrdinHost#OH-DEST-3
#[tokio::test]
async fn edge_a_folder_with_files_stops_the_tidy() {
    let (w, own) = save_world().await;
    w.f.files
        .not_empty
        .lock()
        .unwrap()
        .push("Finance/Budgets".to_owned());
    answers(
        &w,
        &[Ok(
            r#"{"summary":"Plan the budget","category":"Finance","sub_category":"Budgets"}"#,
        )],
    );
    w.delegate_saving(None).await.unwrap();
    w.end_first_run().await;
    assert!(w.f.files.removed.lock().unwrap().is_empty());
    // A save_in in the own folder is tidied too.
    let (w, own2) = save_world().await;
    let name = w.f.workspaces.name.lock().unwrap().clone();
    w.delegate_saving(Some(&format!("{name}/Drafts")))
        .await
        .unwrap();
    w.end_first_run().await;
    assert_eq!(
        *w.f.files.removed.lock().unwrap(),
        vec![(own2, "Drafts".to_owned())]
    );
    let _ = own;
}

// Scenario: Error — save_in names an unknown place (OH-SAVE-2)
// spec: ordin-desktop/components/OrdinHost#OH-SAVE-2
#[tokio::test]
async fn error_save_in_names_an_unknown_place() {
    let (w, _) = save_world().await;
    let name = w.f.workspaces.name.lock().unwrap().clone();
    let e = w
        .delegate_saving(Some("elsewhere/notes"))
        .await
        .unwrap_err();
    assert_eq!(e.code, "OH_INPUT_INVALID");
    assert_eq!(
        e.message,
        format!(
            "save_in must start with the workspace's name or a linked folder's name: {name}, Docs."
        )
    );
    assert!(w.tasks().is_empty());
}

// Error Table: save_in's path fails a rule of OH-SAVE-2 → nothing starts.
// spec: ordin-desktop/components/OrdinHost#OH-SAVE-2
#[tokio::test]
async fn error_save_in_paths_that_break_a_rule() {
    let (w, _) = save_world().await;
    let deep = format!("Docs/{}", vec!["a"; 21].join("/"));
    let long = format!("Docs/{}", "a".repeat(1000));
    for bad in [
        "",
        "Docs/../elsewhere",
        "Docs/knowledge/notes",
        "Docs/notes/.git",
        "Docs/a:b",
        deep.as_str(),
        long.as_str(),
    ] {
        let e = w.delegate_saving(Some(bad)).await.unwrap_err();
        assert_eq!(e.code, "OH_INPUT_INVALID", "{bad}");
        assert_eq!(
            e.message, "save_in's folder is not one a result can be saved in.",
            "{bad}"
        );
    }
    assert!(w.tasks().is_empty());
    assert!(w.f.files.created.lock().unwrap().is_empty());
}

// Scenario: Error — a repository is not a save place (OH-SAVE-2), nor a working copy.
// spec: ordin-desktop/components/OrdinHost#OH-SAVE-2
#[tokio::test]
async fn error_a_repository_is_not_a_save_place() {
    let (w, _) = save_world().await;
    let repo = TempDir::new();
    std::fs::create_dir_all(repo.0.join(".git")).unwrap();
    w.f.files
        .places
        .lock()
        .unwrap()
        .insert(w.docs, repo.0.to_string_lossy().into_owned());
    let e = w.delegate_saving(Some("Docs/docs")).await.unwrap_err();
    assert_eq!(e.code, "OH_INPUT_INVALID");
    assert_eq!(
        e.message,
        "Results can be saved in the workspace's folder or a linked folder of your own, not in a repository."
    );
    w.f.files
        .kinds
        .lock()
        .unwrap()
        .insert(w.docs, ordin_types::domain::places::PlaceKind::WorkingCopy);
    let e = w.delegate_saving(Some("Docs/docs")).await.unwrap_err();
    assert_eq!(e.code, "OH_INPUT_INVALID");
    assert!(
        e.message.ends_with("not in a linked document's copy."),
        "{}",
        e.message
    );
    assert!(w.tasks().is_empty());
}

// Error Table: OH-SAVE-4's grant fails → the delegation fails and nothing starts.
// spec: ordin-desktop/components/OrdinHost#OH-SAVE-4
#[tokio::test]
async fn error_the_run_grant_fails_and_nothing_starts() {
    let (w, _) = save_world().await;
    w.f.f
        .always("workspaces.set_grant", "WS_STORE_FAILED", true);
    let e = w.delegate_saving(Some("Docs/casino")).await.unwrap_err();
    assert_eq!(e.code, "WS_STORE_FAILED");
    assert!(w.tasks().is_empty());
    assert!(w.f.files.created.lock().unwrap().is_empty());
}

// ---------------------------------------------------------------- OH-SAVE-7

// OH-SAVE-7: a task with named inputs keeps `save_in`, whether it starts at once or its form waits
// for the person.
// spec: ordin-desktop/components/OrdinHost#OH-SAVE-7
#[tokio::test]
async fn save_in_is_kept_by_a_task_with_named_inputs_and_by_its_form() {
    let (w, _) = save_world().await;
    w.f.workspaces.folders.lock().unwrap()[0].granted = true;
    w.f.say(
        "Run Summarise a document on strategy.pdf, a few lines, and save it in docs/casino",
        vec![],
    )
    .await;
    let out =
        w.f.tool(
            "delegate",
            json!({
                "agent": w.agent.agent_instance_id.to_string(),
                "brief": "Summarise the strategy",
                "command": "/summarise-document",
                "inputs": { "document": "Docs: plans/strategy.pdf", "length": "A few lines" },
                "save_in": "docs/casino"
            }),
        )
        .await
        .unwrap();
    assert_eq!(out.text, "Started: Document agent is working on it.");
    let pairs = argument_pairs(&w.tasks()[0]);
    assert!(
        pairs.iter().any(|(_, v)| v == &docs_sentence("casino")),
        "{pairs:?}"
    );
    assert!(w.grants().contains(&(
        w.agent.agent_instance_id,
        w.docs,
        Some(FolderAccess::ReadAndChange)
    )));

    // An incomplete request opens the form; the person's start carries the folder.
    let (w, _) = save_world().await;
    w.f.workspaces.folders.lock().unwrap()[0].granted = true;
    w.f.say("Please run Compare documents on the Q2 quote", vec![])
        .await;
    w.f.tool(
        "delegate",
        json!({
            "agent": w.agent.agent_instance_id.to_string(),
            "brief": "Compare the quotes",
            "command": "/compare-documents",
            "inputs": { "reference": "Docs: q2.pdf" },
            "save_in": "docs/casino"
        }),
    )
    .await
    .unwrap();
    assert!(w.tasks().is_empty());
    let forms = waiting_of(&w.f, "form");
    assert_eq!(forms.len(), 1);
    let mut request = w.request(
        COMPARE,
        vec![
            document("reference", w.docs, "q2.pdf"),
            document("other", w.docs, "q3.pdf"),
        ],
    );
    request.block_id = Some(forms[0].block_id);
    let outcome = w.start(request).await.unwrap();
    assert!(
        matches!(outcome, StartTaskOutcome::Started { .. }),
        "{outcome:?}"
    );
    let pairs = argument_pairs(&w.tasks()[0]);
    assert!(
        pairs.iter().any(|(_, v)| v == &docs_sentence("casino")),
        "{pairs:?}"
    );
}

// OH-SAVE-7: Try again saves in the folder the earlier task was told, with read and change for the
// run again, the folder made again, and the sentence given once.
// spec: ordin-desktop/components/OrdinHost#OH-SAVE-7
#[tokio::test]
async fn try_again_saves_in_the_folder_the_earlier_task_was_told() {
    let (w, _) = save_world().await;
    let old = ordin_types::domain::runs::Task {
        id: ordin_types::TaskId::new(),
        workspace_id: w.f.ws,
        target: ordin_types::domain::runs::TaskTarget::AgentInstance {
            agent_instance_id: w.agent.agent_instance_id,
        },
        command: None,
        free_text: Some(format!(
            "Write up the casino approach\n\n{}",
            docs_sentence("casino/docs")
        )),
        arguments: vec![],
        attached_artefacts: vec![],
        run_again_of: None,
        delegated_by: None,
        conversation: false,
        requested_at: ordin_types::time::Timestamp::now(),
        summary: None,
    };
    let run_id = ordin_types::RunId::new();
    let run: ordin_types::domain::runs::Run = serde_json::from_value(json!({
        "id": run_id,
        "origin": { "kind": "task", "task_id": old.id },
        "agent": { "kind": "agent_instance", "agent_instance_id": w.agent.agent_instance_id },
        "adapter": "claude_local",
        "state": "failed",
        "limits": { "wall_clock_secs": 3600, "idle_timeout_secs": 600 },
        "usage": { "model_turns": 3, "tool_calls": 1 },
        "inputs_used": [],
        "queued_at": ordin_types::time::Timestamp::now(),
    }))
    .unwrap();
    w.f.supervisor
        .stored
        .lock()
        .unwrap()
        .insert(run_id, (run, w.f.ws, Some(old.clone())));
    let outcome = w.f.host.try_again_run(w.f.ws, run_id).await.unwrap();
    assert!(
        matches!(outcome, crate::TryAgainOutcome::Started { .. }),
        "{outcome:?}"
    );
    let text = w.free_text();
    assert_eq!(
        text.matches(&docs_sentence("casino/docs")).count(),
        1,
        "{text}"
    );
    assert!(w.grants().contains(&(
        w.agent.agent_instance_id,
        w.docs,
        Some(FolderAccess::ReadAndChange)
    )));
    assert!(w
        .f
        .files
        .created
        .lock()
        .unwrap()
        .contains(&(w.docs, "casino/docs".to_owned())));
}
