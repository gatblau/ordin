//! OH-DR-6, OH-DR-7, OH-DR-12: a question from a single delegated task Ordin follows (OH-SIL-5) is
//! decided for the person under the crew's fixed rules (CrewOrchestrator.md CO-DR-6), or put to them
//! with its options. Only `Paused { Person }` of a followed delegated run reaches this module, so an
//! approval, the Rules Engine's *ask*, a folder-access card, a task form's inputs and Ordin's own
//! question never do (OH-DR-7).

use ordin_crew_orchestrator::{
    basis_kind, decide_by_rules, parse_options, reason_name, usable, AskedPersonReason,
    DecisionBasis, DecisionSources, MemberOption, RuleOutcome, MAX_ANSWERS_PER_STEP,
    MAX_OPTIONS_REPLY, OPTIONS_REQUEST,
};
use ordin_journal::NewJournalEntry;
use ordin_runtime_adapter::ResumeDecision;
use ordin_service_api::blocks::{Block, MessageBlock};
use ordin_service_api::commands::ordin::MessageAuthor;
use ordin_types::{AgentInstanceId, RunId, WorkspaceId};

use crate::coordinator::basis_line;
use crate::host::{cut_chars, lock, Kept, OrdinHost, COMPONENT, MESSAGE_MAX_CHARS};

/// OH-DR-6 step 5: the question as Ordin's note quotes it, in characters.
const NOTE_QUESTION_MAX_CHARS: usize = 200;

/// OH-DR-6 step 2: a delegated run asked for its options; its next `Paused { Person }` holds them.
pub(crate) struct TaskAwaiting {
    question: String,
    sources: DecisionSources,
}

impl OrdinHost {
    /// OH-DR-6: a followed delegated run paused for the person with `text`. `awaiting` is the
    /// question whose options this pause carries, if the run was asked for them. Returns what the
    /// next pause carries.
    // spec: ordin-desktop/components/OrdinHost#OH-DR-6
    // spec: ordin-desktop/components/OrdinHost#OH-DR-7
    pub(crate) async fn task_paused(
        &self,
        ws: WorkspaceId,
        run_id: RunId,
        agent: AgentInstanceId,
        text: String,
        awaiting: Option<TaskAwaiting>,
    ) -> Option<TaskAwaiting> {
        if let Some(waiting) = awaiting {
            self.task_decide(ws, run_id, agent, waiting, &text).await;
            return None;
        }
        // OH-DR-3: off → today's path; the question stays with the task.
        let sources = match self.decision_sources(ws).await {
            Ok(Some(sources)) => sources,
            Ok(None) => return None,
            Err(_) => {
                tracing::warn!(
                    component = COMPONENT,
                    run_id = run_id.to_string().as_str(),
                    method = "decision_sources",
                    outcome = "unavailable",
                    "ordin_host.coordinator"
                );
                return None;
            }
        };
        // 1. The sixth question is the person's.
        let answered = lock(&self.state).answers.get(&run_id).copied().unwrap_or(0);
        if answered >= MAX_ANSWERS_PER_STEP {
            self.task_ask(
                ws,
                run_id,
                agent,
                &text,
                &[],
                AskedPersonReason::AnswerLimit,
            )
            .await;
            return None;
        }
        // 2. The run is asked for its options.
        match self
            .ports
            .supervisor
            .resume_with_decision(
                run_id,
                ResumeDecision::Answer {
                    text: OPTIONS_REQUEST.to_owned(),
                },
            )
            .await
        {
            Ok(()) => Some(TaskAwaiting {
                question: text,
                sources,
            }),
            Err(e) => {
                tracing::warn!(
                    component = COMPONENT,
                    run_id = run_id.to_string().as_str(),
                    code = e.code.as_str(),
                    "ordin_host.task_not_resumed"
                );
                None
            }
        }
    }

    /// OH-DR-6 steps 2 to 6: reads the options as CO-AU-3 does, has Ordin judge them, and applies
    /// the rules.
    async fn task_decide(
        &self,
        ws: WorkspaceId,
        run_id: RunId,
        agent: AgentInstanceId,
        waiting: TaskAwaiting,
        reply: &str,
    ) {
        let TaskAwaiting { question, sources } = waiting;
        let options = parse_options(&cut_chars(reply, MAX_OPTIONS_REPLY));
        if options.len() < 2 {
            self.task_ask(
                ws,
                run_id,
                agent,
                &question,
                &[],
                AskedPersonReason::TooFewOptions,
            )
            .await;
            return;
        }
        let name = self.task_agent_name(ws, agent).await;
        // 3. Ordin judges in a fixed host turn of its conversation in the run's workspace.
        let judged = self
            .judge(ws, &self.background, &name, &question, &options, &sources)
            .await;
        // 4. The crew's rules; an unusable judgement, or none, puts the question to the person.
        let outcome = match judged {
            Ok(judgement) if usable(&judgement, options.len(), &sources) => {
                decide_by_rules(&judgement, &options, &sources)
            }
            // An unusable judgement, an unusable turn and an unavailable conversation alike.
            Ok(_) | Err(_) => RuleOutcome::Ask(AskedPersonReason::JudgementUnusable),
        };
        match outcome {
            RuleOutcome::Choose {
                option,
                basis,
                reason,
            } => {
                self.task_choose(ws, run_id, &name, question, options, option, basis, reason)
                    .await
            }
            RuleOutcome::Ask(why) => {
                self.task_ask(ws, run_id, agent, &question, &options, why)
                    .await
            }
        }
    }

    /// OH-DR-6 step 5: the run is resumed with Ordin's choice, Ordin says what it chose and why,
    /// and the choice is journalled with its basis.
    #[allow(clippy::too_many_arguments)]
    async fn task_choose(
        &self,
        ws: WorkspaceId,
        run_id: RunId,
        name: &str,
        question: String,
        options: Vec<MemberOption>,
        chosen: u8,
        basis: DecisionBasis,
        reason: String,
    ) {
        let label = options
            .get(usize::from(chosen).saturating_sub(1))
            .map(|o| o.label.clone())
            .unwrap_or_default();
        let answer_number = {
            let mut state = lock(&self.state);
            let count = state.answers.entry(run_id).or_insert(0);
            *count = count.saturating_add(1);
            *count
        };
        if let Err(e) = self
            .ports
            .supervisor
            .resume_with_decision(
                run_id,
                ResumeDecision::Answer {
                    text: format!("Ordin chose for you: {label}."),
                },
            )
            .await
        {
            tracing::warn!(
                component = COMPONENT,
                run_id = run_id.to_string().as_str(),
                code = e.code.as_str(),
                "ordin_host.task_not_resumed"
            );
        }
        let rendered = basis_line(&basis);
        let note = format!(
            "I answered {name}'s question \"{}\": {label}. Basis: {rendered}. Tell me if you want it changed.",
            cut_chars(&question, NOTE_QUESTION_MAX_CHARS)
        );
        let shown = self
            .show_block(
                ws,
                MessageAuthor::Ordin,
                Block::Message(MessageBlock {
                    text: cut_chars(&note, MESSAGE_MAX_CHARS),
                    attachments: vec![],
                    memory_used: vec![],
                }),
                false,
            )
            .await;
        if let Err(e) = shown {
            tracing::warn!(
                component = COMPONENT,
                code = e.code().as_str(),
                "ordin_host.task_choice_not_shown"
            );
        }
        let deciding_principle = match &basis {
            DecisionBasis::Principle { position, .. } => Some(*position),
            _ => None,
        };
        // CO-DR-4's data, with the run in place of the crew's fields.
        // spec: ordin-desktop/components/CrewOrchestrator#CO-DR-4
        self.task_journal(
            ws,
            run_id,
            "task_autonomous_choice",
            "Ordin answered a delegated task's question for the person.",
            serde_json::json!({
                "run_id": run_id,
                "question": question,
                "options": options,
                "chosen": chosen,
                "deciding_principle": deciding_principle,
                "deciding_principle_text": rendered,
                "basis": basis,
                "answer_number": answer_number,
                "reason": reason,
            }),
        )
        .await;
        log_task_autonomy(run_id, &format!("chosen:{}", basis_kind(&basis)));
    }

    /// OH-DR-6 step 6: the question card, as OH-AU-4, with OH-DR-5's sentence. The person's
    /// answer resumes the run as the task screen does.
    async fn task_ask(
        &self,
        ws: WorkspaceId,
        run_id: RunId,
        agent: AgentInstanceId,
        question: &str,
        options: &[MemberOption],
        why: AskedPersonReason,
    ) {
        let reason = reason_name(why);
        self.task_journal(
            ws,
            run_id,
            "task_asked_person",
            "A delegated task's question was put to the person.",
            serde_json::json!({
                "run_id": run_id,
                "question": question,
                "options": options,
                "reason": reason,
            }),
        )
        .await;
        log_task_autonomy(run_id, &format!("asked_person:{reason}"));
        let name = self.task_agent_name(ws, agent).await;
        let block = self.options_question(&name, question, options, why);
        let (tx, rx) = tokio::sync::oneshot::channel();
        let id = match self
            .show_block(ws, MessageAuthor::Ordin, Block::Question(block), true)
            .await
        {
            Ok(id) => id,
            Err(e) => {
                tracing::warn!(
                    component = COMPONENT,
                    code = e.code().as_str(),
                    "ordin_host.task_question_not_shown"
                );
                return;
            }
        };
        lock(&self.state).kept.insert(id, (ws, Kept::Ask(tx)));
        let me = self.me.clone();
        let stop = self.background.clone();
        tokio::spawn(async move {
            let answer = tokio::select! {
                _ = stop.cancelled() => return,
                r = rx => match r { Ok(answer) => answer, Err(_) => return },
            };
            let Some(host) = me.upgrade() else { return };
            if let Err(e) = host
                .ports
                .supervisor
                .resume_with_decision(run_id, ResumeDecision::Answer { text: answer })
                .await
            {
                tracing::warn!(
                    component = COMPONENT,
                    run_id = run_id.to_string().as_str(),
                    code = e.code.as_str(),
                    "ordin_host.task_not_resumed"
                );
            }
        });
    }

    async fn task_agent_name(&self, ws: WorkspaceId, agent: AgentInstanceId) -> String {
        match self.directory_hit(ws, &agent.to_string()).await {
            Ok(Some(a)) => a.display_name,
            _ => "The agent".to_owned(),
        }
    }

    async fn task_journal(
        &self,
        ws: WorkspaceId,
        run_id: RunId,
        kind: &str,
        summary: &str,
        data: serde_json::Value,
    ) {
        let entry = NewJournalEntry {
            kind: kind.to_owned(),
            component: COMPONENT.to_owned(),
            run_id: Some(run_id),
            crew_run_id: None,
            workspace_id: Some(ws),
            summary: summary.to_owned(),
            data,
        };
        if let Err(e) = self.ports.journal.append_entry(entry).await {
            tracing::error!(
                component = COMPONENT,
                code = e.code.as_str(),
                "ordin_host.journal_failed"
            );
        }
    }
}

/// OH-DR-12: one line per decided or asked question; never its text.
// spec: ordin-desktop/components/OrdinHost#OH-DR-12
fn log_task_autonomy(run_id: RunId, outcome: &str) {
    tracing::info!(
        component = COMPONENT,
        run_id = run_id.to_string().as_str(),
        outcome,
        "ordin_host.task_autonomy"
    );
}
