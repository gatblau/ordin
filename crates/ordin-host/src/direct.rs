//! A direct conversation with an agent and the builder reviewer's run (OrdinHost.md Amendment
//! 2026-12-14, OH-DC-1 to OH-DC-8; ADR-142). Ordin hands the workspace's conversation to an agent
//! whose package declares `conversation: direct`; the person's turns go to that agent's run until
//! the conversation comes back. No message text is logged here.

use ordin_journal::NewJournalEntry;
use ordin_runtime_adapter::{PauseReason, ResumeDecision, RunEndReason, RunEvent};
use ordin_service_api::blocks::{Block, MessageBlock};
use ordin_service_api::commands::ordin::{MessageAuthor, MessageKind, OrdinSendMessageResult};
use ordin_types::domain::runs::{Task, TaskTarget};
use ordin_types::time::Timestamp;
use ordin_types::{RunId, TaskId, WorkspaceId};
use ordin_usage_planner::WorkKind;
use serde_json::json;

use crate::error::OhError;
use crate::host::{cut_chars, cut_sentence, lock, OrdinHost, Turn, COMPONENT, MESSAGE_MAX_CHARS};
use crate::ports::LocMessage;
use crate::store;
use crate::types::*;

/// OH-DC-5 step 3: the longest summary of the agent's last message, cut at a sentence end.
// spec: ordin-desktop/components/OrdinHost#OH-DC-5
pub(crate) const RETURN_SUMMARY_MAX_CHARS: usize = 1_000;
/// `ordin_held.agent_name`: 1–120 characters (Data Model).
#[cfg(feature = "authoring")]
const AGENT_NAME_MAX_CHARS: usize = 120;
/// OH-DC-8: a reviewer brief follows OH-DR-8's 1–8,000 characters.
const REVIEWER_BRIEF_MAX_CHARS: usize = 8_000;
/// OH-DC-5: the separator of the phrases in `ordin-host-direct-return-phrases`.
const PHRASE_SEPARATOR: char = '|';

impl ReturnReason {
    /// The snake_case word journalled and logged.
    fn word(self) -> &'static str {
        match self {
            ReturnReason::PersonAction => "person_action",
            ReturnReason::PersonPhrase => "person_phrase",
            ReturnReason::AgentFinished => "agent_finished",
            ReturnReason::AgentRunEnded => "agent_run_ended",
        }
    }
}

impl OrdinHost {
    /// OH-DC-1, OH-DC-2: the tool `hand_to_agent`. Checks in order: no crew run (OH-DC-7), the agent
    /// is installed in the workspace, its package declares `conversation: direct`, and the
    /// conversation is not already held. The agent's task run starts as `delegate` starts one, and is
    /// not followed by `follow_task`.
    // spec: ordin-desktop/components/OrdinHost#OH-DC-1
    // spec: ordin-desktop/components/OrdinHost#OH-DC-2
    // spec: ordin-desktop/components/OrdinHost#OH-DC-7
    #[cfg(feature = "authoring")]
    pub(crate) async fn hand_to_agent(
        &self,
        ws: WorkspaceId,
        a: HandToAgentArgs,
    ) -> Result<ordin_mcp_front::ToolOutput, ordin_mcp_front::ToolFailure> {
        use crate::tools::{dep_fail, fail, out, Delegated, Delegated8, Delegation, Stage};
        // OH-DC-7: a crew never holds the conversation.
        let in_crew = lock(&self.state)
            .convs
            .get(&ws)
            .is_some_and(|c| c.pending.is_some());
        if in_crew {
            return Err(fail(
                "OH_INPUT_INVALID",
                "agent: a crew run never hands the conversation to an agent.",
                false,
            ));
        }
        let agent = self
            .directory_hit(ws, &a.agent.to_string())
            .await?
            .ok_or_else(|| {
                fail(
                    "OH_INPUT_INVALID",
                    "agent: no agent with that key is installed in this workspace; use a key from the agent directory.",
                    false,
                )
            })?;
        let direct = self
            .ports
            .inspector
            .conversation_direct(agent.agent_instance_id)
            .await
            .map_err(|e| dep_fail(&e))?;
        if !direct {
            return Err(fail(
                &OhError::AgentNotDirect.code(),
                "That agent works through Ordin; give it the work with delegate.",
                false,
            ));
        }
        if lock(&self.state).held.contains_key(&ws) {
            let e = OhError::ConversationHeld;
            return Err(fail(&e.code(), e.message(), false));
        }
        self.ports
            .catalogue
            .ensure_ready(agent.agent_instance_id)
            .await
            .map_err(|e| dep_fail(&e))?;
        let name = match cut_chars(agent.display_name.trim(), AGENT_NAME_MAX_CHARS) {
            n if n.is_empty() => agent.agent_instance_id.to_string(),
            n => n,
        };
        let delegation = Delegation {
            workspace_id: ws,
            agent: agent.agent_instance_id,
            name: name.clone(),
            args: Delegated {
                brief: a.brief,
                command: None,
                arguments: None,
                artefacts: vec![],
                code_in: None,
                run_again_of: None,
                delegated_by: None,
                form: None,
                changes_documents: false,
                title: None,
                save_in: None,
            },
            stage: Stage::Direct,
        };
        let run_id = match self.start_task(delegation).await {
            Delegated8::Started { run_id, .. } => run_id,
            Delegated8::Waiting(o) => return Ok(o),
            Delegated8::Failed(f) => return Err(f),
        };
        let held = HeldConversation {
            agent_instance_id: agent.agent_instance_id,
            agent_name: name.clone(),
            run_id,
            since: Timestamp::now(),
        };
        if let Err(e) = self.hold(ws, held).await {
            // Nothing holds the conversation, so the run that would have held it is ended.
            self.cancel_logged(run_id).await;
            return Err(fail(
                &e.code(),
                "That did not work; try again.",
                e.retryable(),
            ));
        }
        Ok(out(
            format!(
                "The conversation is now with {name}, who talks with the person directly. End your turn without a reply; you will be told when the person is back."
            ),
            Some(json!({ "run_id": run_id })),
        ))
    }

    /// OH-DC-2: stores the held conversation, writes the `System` message, journals
    /// `conversation_handed` and follows the held run.
    // spec: ordin-desktop/components/OrdinHost#OH-DC-2
    #[cfg_attr(not(feature = "authoring"), allow(dead_code))]
    async fn hold(&self, ws: WorkspaceId, held: HeldConversation) -> Result<(), OhError> {
        {
            let mut c = self.pool.acquire().await?;
            store::put_held(&mut c, ws, &held).await?;
        }
        lock(&self.state).held.insert(ws, held.clone());
        let text = self.ports.localisation.message(&LocMessage::DirectStart {
            agent: held.agent_name.clone(),
        });
        if let Err(e) = self
            .system_message(ws, MessageKind::DirectStart, &text)
            .await
        {
            tracing::warn!(
                component = COMPONENT,
                code = e.code().as_str(),
                "ordin_host.direct_message_not_stored"
            );
        }
        self.direct_journal(
            ws,
            held.run_id,
            "conversation_handed",
            "Ordin handed the conversation to an agent.",
            json!({
                "workspace_id": ws,
                "agent_instance_id": held.agent_instance_id,
                "run_id": held.run_id,
            }),
        )
        .await;
        log_direct(ws, "handed", None);
        self.held_changed(ws, Some(held.agent_name.clone())).await;
        self.follow_held(ws, held);
        Ok(())
    }

    /// `conversation_held_changed` (ServiceApi.md SVC-AB-3): the agent's name on hand-over, none on
    /// return.
    // spec: ordin-desktop/components/ServiceApi#SVC-AB-3
    async fn held_changed(&self, ws: WorkspaceId, agent_name: Option<String>) {
        let event = ordin_service_api::ServiceEvent::ConversationHeldChanged {
            workspace_id: ws,
            agent_name,
        };
        self.emit(
            ordin_types::wire::events::EventKind::ConversationHeldChanged,
            event.to_journal_data(),
        )
        .await;
    }

    /// The workspace's held conversation, if an agent holds it.
    pub(crate) fn held(&self, ws: WorkspaceId) -> Option<HeldConversation> {
        lock(&self.state).held.get(&ws).cloned()
    }

    /// OH-DC-3: the held run's events. Each question for the person becomes a message by `Agent`;
    /// any pause or end closes the person's turn (OH-DC-6); the run's end returns the conversation
    /// (OH-DC-5). Approval pauses and cards reach the person as for any run (OH-DR-7 kept), and
    /// OH-DR-6 is not applied (OH-DC-4): no `task_paused` here.
    // spec: ordin-desktop/components/OrdinHost#OH-DC-3
    // spec: ordin-desktop/components/OrdinHost#OH-DC-4
    // spec: ordin-desktop/components/OrdinHost#OH-DC-6
    pub(crate) fn follow_held(&self, ws: WorkspaceId, held: HeldConversation) {
        let me = self.me.clone();
        let stop = self.background.clone();
        let mut events = match self.ports.supervisor.subscribe(held.run_id) {
            Ok(events) => events,
            Err(e) => {
                tracing::warn!(
                    component = COMPONENT,
                    workspace_id = ws.to_string().as_str(),
                    code = e.code.as_str(),
                    "ordin_host.held_run_not_followed"
                );
                tokio::spawn(async move {
                    if let Some(host) = me.upgrade() {
                        host.held_run_ended(ws, held.run_id, ReturnReason::AgentRunEnded, false)
                            .await;
                    }
                });
                return;
            }
        };
        tokio::spawn(async move {
            use tokio::sync::broadcast::error::RecvError;
            loop {
                let event = tokio::select! {
                    _ = stop.cancelled() => return,
                    e = events.recv() => e,
                };
                let Some(host) = me.upgrade() else { return };
                match event {
                    Ok(RunEvent::Paused { reason }) => {
                        lock(&host.state).person_turns.remove(&held.run_id);
                        if let PauseReason::Person { question } = reason {
                            host.agent_says(ws, &held, &question).await;
                        }
                    }
                    Ok(RunEvent::Ended { end }) => {
                        lock(&host.state).person_turns.remove(&held.run_id);
                        let reason = match end.final_message {
                            Some(text)
                                if end.reason == RunEndReason::Completed
                                    && !text.trim().is_empty() =>
                            {
                                // The agent's final message is what it last said to the person.
                                host.agent_says(ws, &held, &text).await;
                                ReturnReason::AgentFinished
                            }
                            _ => ReturnReason::AgentRunEnded,
                        };
                        host.held_run_ended(ws, held.run_id, reason, false).await;
                        return;
                    }
                    Ok(_) | Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => {
                        lock(&host.state).person_turns.remove(&held.run_id);
                        host.held_run_ended(ws, held.run_id, ReturnReason::AgentRunEnded, false)
                            .await;
                        return;
                    }
                }
            }
        });
    }

    /// OH-DC-3: what the held agent said, shown and stored with author `Agent` and its name, and
    /// appended as `block_shown`, as step 5 does for Ordin. Nothing once it no longer holds the
    /// conversation.
    // spec: ordin-desktop/components/OrdinHost#OH-DC-3
    async fn agent_says(&self, ws: WorkspaceId, held: &HeldConversation, text: &str) {
        if self.held(ws).map(|h| h.run_id) != Some(held.run_id) || text.trim().is_empty() {
            return;
        }
        let shown = match self.ensure_conversation(ws).await {
            Ok(conv) => {
                let block = Block::Message(MessageBlock {
                    text: cut_sentence(text, MESSAGE_MAX_CHARS),
                    attachments: vec![],
                    memory_used: vec![],
                });
                self.show_block_as(
                    conv,
                    ws,
                    MessageAuthor::Agent,
                    Some(&held.agent_name),
                    block,
                    false,
                )
                .await
                .map(|_| ())
            }
            Err(e) => Err(e),
        };
        if let Err(e) = shown {
            tracing::warn!(
                component = COMPONENT,
                code = e.code().as_str(),
                "ordin_host.agent_message_not_stored"
            );
        }
    }

    /// OH-DC-3: a person's message or block answer while held goes to the held run, not to Ordin's;
    /// no prefix lines are added. A run that cannot be resumed keeps the message and returns the
    /// conversation with `AgentRunEnded` (Error Table, `OH_DEPENDENCY_FAILED` logged).
    // spec: ordin-desktop/components/OrdinHost#OH-DC-3
    // spec: ordin-desktop/components/OrdinHost#OH-DC-6
    pub(crate) async fn send_to_held(
        &self,
        ws: WorkspaceId,
        held: &HeldConversation,
        text: String,
    ) -> OrdinSendMessageResult {
        lock(&self.state).person_turns.insert(held.run_id);
        if let Err(e) = self
            .ports
            .supervisor
            .resume_with_decision(held.run_id, ResumeDecision::Answer { text })
            .await
        {
            lock(&self.state).person_turns.remove(&held.run_id);
            tracing::warn!(
                component = COMPONENT,
                workspace_id = ws.to_string().as_str(),
                code = "OH_DEPENDENCY_FAILED",
                dependency_code = e.code.as_str(),
                "ordin_host.held_run_not_resumed"
            );
            self.held_run_ended(ws, held.run_id, ReturnReason::AgentRunEnded, true)
                .await;
        }
        OrdinSendMessageResult {
            accepted: true,
            position_in_queue: 0,
        }
    }

    /// OH-DC-5: the person's message, trimmed and case-folded, equals a return phrase.
    // spec: ordin-desktop/components/OrdinHost#OH-DC-5
    pub(crate) fn is_return_phrase(&self, text: &str) -> bool {
        let said = text.trim().to_lowercase();
        self.ports
            .localisation
            .message(&LocMessage::DirectReturnPhrases)
            .split(PHRASE_SEPARATOR)
            .map(|p| p.trim().to_lowercase())
            .any(|p| !p.is_empty() && p == said)
    }

    /// **Back to Ordin** (`ordin.return_to_ordin`, ServiceApi.md SVC-AB-2): the conversation comes
    /// back with `PersonAction`; `OH_CONVERSATION_NOT_HELD` when nothing holds it, and nothing
    /// changes.
    // spec: ordin-desktop/components/OrdinHost#OH-DC-5
    pub async fn return_to_ordin(&self, workspace_id: WorkspaceId) -> Result<(), OhError> {
        self.return_conversation(workspace_id, ReturnReason::PersonAction, true)
            .await
    }

    /// `ordin.held_conversation` (ServiceApi.md SVC-AB-5): the agent holding the workspace's
    /// conversation now, if any, so that a screen opened after the hand-over, or after a restart,
    /// draws the held bar without waiting for the next `conversation_held_changed`.
    // spec: ordin-desktop/components/OrdinHost#OH-DC-10
    pub fn held_conversation(&self, workspace_id: WorkspaceId) -> Option<HeldConversation> {
        self.held(workspace_id)
    }

    /// OH-DC-7: clearing or putting away a held conversation returns it first.
    // spec: ordin-desktop/components/OrdinHost#OH-DC-7
    pub(crate) async fn return_if_held(&self, ws: WorkspaceId) -> Result<(), OhError> {
        if self.held(ws).is_none() {
            return Ok(());
        }
        match self
            .return_conversation(ws, ReturnReason::PersonAction, true)
            .await
        {
            Err(OhError::ConversationNotHeld) => Ok(()),
            other => other,
        }
    }

    /// The held run ended or could not go on: the conversation returns when that run still holds it.
    async fn held_run_ended(
        &self,
        ws: WorkspaceId,
        run_id: RunId,
        reason: ReturnReason,
        live: bool,
    ) {
        if self.held(ws).map(|h| h.run_id) != Some(run_id) {
            return;
        }
        match self.return_conversation(ws, reason, live).await {
            Ok(()) | Err(OhError::ConversationNotHeld) => {}
            Err(e) => tracing::warn!(
                component = COMPONENT,
                code = e.code().as_str(),
                "ordin_host.direct_return_failed"
            ),
        }
    }

    /// OH-DC-5: the return. `live`: the held run may still be running, so it is cancelled.
    // spec: ordin-desktop/components/OrdinHost#OH-DC-5
    pub(crate) async fn return_conversation(
        &self,
        ws: WorkspaceId,
        reason: ReturnReason,
        live: bool,
    ) -> Result<(), OhError> {
        let held = {
            let mut state = lock(&self.state);
            let held = state.held.remove(&ws).ok_or(OhError::ConversationNotHeld)?;
            state.person_turns.remove(&held.run_id);
            held
        };
        // 1. A held run that is still live is ended; the agent's saved work stays in its own store.
        if live {
            self.cancel_logged(held.run_id).await;
        }
        // 2. The row goes, and the person is told.
        {
            let mut c = self.pool.acquire().await?;
            store::delete_held(&mut c, ws).await?;
        }
        self.held_changed(ws, None).await;
        let text = self.ports.localisation.message(&LocMessage::DirectEnd);
        if let Err(e) = self.system_message(ws, MessageKind::DirectEnd, &text).await {
            tracing::warn!(
                component = COMPONENT,
                code = e.code().as_str(),
                "ordin_host.direct_message_not_stored"
            );
        }
        // 3. Ordin's next turn is a fixed host turn; no transcript is sent.
        let turn = self.return_turn(ws, &held).await;
        if let Err(e) = self.send_turn(ws, Turn::fixed(turn)).await {
            tracing::warn!(
                component = COMPONENT,
                code = e.code().as_str(),
                "ordin_host.direct_return_turn_not_sent"
            );
        }
        // 4. The journal.
        self.direct_journal(
            ws,
            held.run_id,
            "conversation_returned",
            "The conversation came back to Ordin.",
            json!({
                "workspace_id": ws,
                "run_id": held.run_id,
                "reason": reason,
            }),
        )
        .await;
        log_direct(ws, "returned", Some(reason));
        Ok(())
    }

    /// OH-DC-5 step 3: "The person was talking to <agent name>. <summary> Saved: <references>."
    /// The summary is the agent's last message, cut to 1,000 characters at a sentence end; the
    /// references are the names of the artefacts the run wrote.
    // spec: ordin-desktop/components/OrdinHost#OH-DC-5
    pub(crate) async fn return_turn(&self, ws: WorkspaceId, held: &HeldConversation) -> String {
        let last = match self.pool.acquire().await {
            Ok(mut c) => store::last_agent_message(&mut c, ws, &held.agent_name, held.since)
                .await
                .unwrap_or_else(|_| {
                    tracing::warn!(
                        component = COMPONENT,
                        code = "OH_DATASTORE_UNAVAILABLE",
                        "ordin_host.direct_summary_unread"
                    );
                    None
                }),
            Err(_) => None,
        };
        let references = match self.ports.journal.artefact_names(held.run_id).await {
            Ok(names) => names,
            Err(e) => {
                tracing::warn!(
                    component = COMPONENT,
                    code = e.code.as_str(),
                    "ordin_host.direct_references_unread"
                );
                Vec::new()
            }
        };
        let mut text = format!("The person was talking to {}.", held.agent_name);
        if let Some(summary) = last.filter(|t| !t.trim().is_empty()) {
            text.push(' ');
            text.push_str(&cut_sentence(summary.trim(), RETURN_SUMMARY_MAX_CHARS));
        }
        // "Saved: nothing." when the run wrote nothing, so the turn keeps its fixed shape.
        // spec: ordin-desktop/components/OrdinHost#OH-DC-12
        let saved = if references.is_empty() {
            "nothing".to_owned()
        } else {
            references.join(", ")
        };
        text.push_str(&format!(" Saved: {saved}."));
        text
    }

    /// OH-DC-7: on start, each held conversation is read again; a run the Supervisor still follows
    /// is followed again, and any other has ended, so the conversation returns with
    /// `AgentRunEnded`.
    // spec: ordin-desktop/components/OrdinHost#OH-DC-7
    pub(crate) async fn restore_held(&self) -> Result<(), OhError> {
        let rows = {
            let mut c = self.pool.acquire().await?;
            store::held_all(&mut c).await?
        };
        for (ws, held) in rows {
            lock(&self.state).held.insert(ws, held.clone());
            self.follow_held(ws, held);
        }
        Ok(())
    }

    /// OH-DC-6: the implementation behind [`PersonTurnSource`].
    // spec: ordin-desktop/components/OrdinHost#OH-DC-6
    fn persons_turn(&self, run_id: RunId) -> bool {
        let state = lock(&self.state);
        state.person_turns.contains(&run_id) && state.held.values().any(|h| h.run_id == run_id)
    }

    /// OH-DC-8: the builder reviewer's own run, for the Authoring Service (AB-19). The run is a task
    /// of the reviewer's instance with `brief` as its text, not followed by Ordin and with no
    /// conversation; a pause for the person ends it, so the Authoring Service, which waits for the
    /// reviewer's verdict, reports `ReviewerUnavailable`. A Supervisor error is
    /// `OH_DEPENDENCY_FAILED`.
    // spec: ordin-desktop/components/OrdinHost#OH-DC-8
    pub async fn add_reviewer_run(&self, req: ReviewerRunRequest) -> Result<RunId, OhError> {
        let n = req.brief.chars().count();
        if n == 0 || n > REVIEWER_BRIEF_MAX_CHARS {
            return Err(OhError::input("OH_INPUT_INVALID", "/brief"));
        }
        // The program gives the bundled reviewer's instance once with `set_builder_reviewer`; until
        // it does, no run starts and the call answers `OH_DEPENDENCY_FAILED`.
        // spec: ordin-desktop/components/OrdinHost#OH-DC-13
        let reviewer = lock(&self.state).reviewer;
        let Some(reviewer) = reviewer else {
            tracing::warn!(
                component = COMPONENT,
                workspace_id = req.workspace_id.to_string().as_str(),
                "ordin_host.reviewer_not_registered"
            );
            return Err(OhError::DependencyFailed {
                dependency: "catalogue",
                code: "OH_DEPENDENCY_FAILED".to_owned(),
                retryable: false,
            });
        };
        let task = Task {
            id: TaskId::new(),
            workspace_id: req.workspace_id,
            target: TaskTarget::AgentInstance {
                agent_instance_id: reviewer,
            },
            command: None,
            free_text: Some(req.brief),
            arguments: vec![],
            attached_artefacts: vec![],
            run_again_of: None,
            delegated_by: None,
            requested_at: Timestamp::now(),
            summary: None,
        };
        let run_id = self
            .ports
            .supervisor
            .submit_task(task, WorkKind::Documents, false, None)
            .await
            .map_err(|e| self.dep("supervisor", e))?;
        self.watch_reviewer(req.workspace_id, run_id);
        Ok(run_id)
    }

    /// OH-DC-8: the program gives the bundled builder reviewer's agent instance.
    // spec: ordin-desktop/components/OrdinHost#OH-DC-8
    // spec: ordin-desktop/components/OrdinHost#OH-DC-13
    pub fn set_builder_reviewer(&self, agent_instance_id: ordin_types::AgentInstanceId) {
        lock(&self.state).reviewer = Some(agent_instance_id);
    }

    /// OH-DC-8: a reviewer run that pauses for the person is ended; nothing reaches the person.
    // spec: ordin-desktop/components/OrdinHost#OH-DC-8
    fn watch_reviewer(&self, ws: WorkspaceId, run_id: RunId) {
        let mut events = match self.ports.supervisor.subscribe(run_id) {
            Ok(events) => events,
            Err(e) => {
                tracing::warn!(
                    component = COMPONENT,
                    workspace_id = ws.to_string().as_str(),
                    code = e.code.as_str(),
                    "ordin_host.reviewer_run_not_followed"
                );
                return;
            }
        };
        let me = self.me.clone();
        let stop = self.background.clone();
        tokio::spawn(async move {
            use tokio::sync::broadcast::error::RecvError;
            loop {
                let event = tokio::select! {
                    _ = stop.cancelled() => return,
                    e = events.recv() => e,
                };
                match event {
                    Ok(RunEvent::Paused {
                        reason: PauseReason::Person { .. },
                    }) => {
                        let Some(host) = me.upgrade() else { return };
                        tracing::info!(
                            component = COMPONENT,
                            workspace_id = ws.to_string().as_str(),
                            run_id = run_id.to_string().as_str(),
                            "ordin_host.reviewer_asked_person"
                        );
                        host.cancel_logged(run_id).await;
                        return;
                    }
                    Ok(RunEvent::Ended { .. }) | Err(RecvError::Closed) => return,
                    Ok(_) | Err(RecvError::Lagged(_)) => {}
                }
            }
        });
    }

    /// A `System` message of the workspace's current conversation (OH-DC-2, OH-DC-5).
    async fn system_message(
        &self,
        ws: WorkspaceId,
        kind: MessageKind,
        text: &str,
    ) -> Result<(), OhError> {
        let conv = self.ensure_conversation(ws).await?;
        let mut c = self.pool.acquire().await?;
        store::insert_message(
            &mut c,
            conv,
            MessageAuthor::System,
            Some(store::message_kind_word(kind)),
            &cut_chars(text, MESSAGE_MAX_CHARS),
            None,
            Timestamp::now(),
        )
        .await?;
        Ok(())
    }

    async fn direct_journal(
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

/// OH-DC-6: the Authoring Service asks whether the held run's current turn is the person's.
// spec: ordin-desktop/components/OrdinHost#OH-DC-6
impl PersonTurnSource for OrdinHost {
    fn person_turn(&self, run_id: RunId) -> bool {
        self.persons_turn(run_id)
    }
}

/// Observability: `ordin_host.direct { workspace_id, event, reason }`; never message text.
// spec: ordin-desktop/components/OrdinHost#OH-DC-5
fn log_direct(ws: WorkspaceId, event: &'static str, reason: Option<ReturnReason>) {
    tracing::info!(
        component = COMPONENT,
        workspace_id = ws.to_string().as_str(),
        event,
        reason = reason.map_or("", ReturnReason::word),
        "ordin_host.direct"
    );
}
