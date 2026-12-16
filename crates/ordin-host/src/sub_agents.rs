//! An agent hands work to its sub-agents (OrdinHost.md OH-SA-1 to OH-SA-6, as corrected
//! 2026-12-15 and 2026-12-16): the tools `delegate` and `wait_for_sub_agents` offered to a parent
//! agent's run, the sub-agent runs followed for their parent, and the reports given back.

use std::time::Duration;

use ordin_mcp_front::{ToolCallContext, ToolFailure, ToolOutput};
use ordin_runtime_adapter::{PauseReason, RunEndReason, RunEvent};
use ordin_types::domain::runs::RunState;
use ordin_types::time::Timestamp;
use ordin_types::{AgentInstanceId, RunId, WorkspaceId};
use serde_json::{json, Value};

use crate::host::{cut_chars, lock, OrdinHost, COMPONENT};
use crate::tools::{fail, out, typed, PRODUCED_SUMMARY_MAX_CHARS};
use crate::types::DelegateArgs;

/// The tools a parent agent's run is offered (OH-SA-1, OH-SA-6).
pub(crate) const PARENT_TOOLS: [&str; 2] = ["delegate", "wait_for_sub_agents"];

/// How often a waiting parent looks again at its live sub-agent runs.
const WAIT_POLL: Duration = Duration::from_millis(500);

/// One ended sub-agent run, as its parent's `wait_for_sub_agents` returns it (OH-SA-6).
#[derive(Debug, Clone)]
pub(crate) struct SubAgentEnd {
    /// The sub-agent's name in its parent's file.
    pub name: String,
    pub state: RunState,
    /// The end report: the text Ordin receives for a delegated run.
    pub report: String,
}

/// `run_state_changed`'s word for a final state.
fn state_of(reason: RunEndReason) -> RunState {
    match reason {
        RunEndReason::Completed => RunState::Completed,
        RunEndReason::Failed => RunState::Failed,
        RunEndReason::StoppedAtLimit => RunState::StoppedAtLimit,
        RunEndReason::Cancelled => RunState::Cancelled,
        RunEndReason::Interrupted => RunState::Interrupted,
        RunEndReason::Abandoned => RunState::Abandoned,
        RunEndReason::NoReply => RunState::NoReply,
    }
}

impl OrdinHost {
    /// OH-SA-1: whether `instance` has at least one sub-agent. A failure to read it is no.
    // spec: ordin-desktop/components/OrdinHost#OH-SA-1
    pub(crate) async fn has_sub_agents(&self, instance: AgentInstanceId) -> bool {
        self.ports
            .catalogue
            .sub_agents(instance)
            .await
            .is_ok_and(|subs| !subs.is_empty())
    }

    /// OH-SA-2, OH-SA-6: a parent agent's call of `delegate` or `wait_for_sub_agents`. None when
    /// the run is not a parent's, so the caller refuses it as before.
    // spec: ordin-desktop/components/OrdinHost#OH-SA-2
    pub(crate) async fn parent_tool(
        &self,
        ctx: &ToolCallContext,
        tool: &str,
        a: &Value,
    ) -> Option<Result<ToolOutput, ToolFailure>> {
        if !PARENT_TOOLS.contains(&tool) {
            return None;
        }
        let subs = self
            .ports
            .catalogue
            .sub_agents(ctx.agent_instance_id)
            .await
            .ok()
            .filter(|subs| !subs.is_empty())?;
        let bad = |at: &str, reason: &str| {
            fail(
                "MCP_ARGUMENTS_INVALID",
                &format!("Wrong arguments for {tool} at {at}: {reason}"),
                false,
            )
        };
        if tool == "wait_for_sub_agents" {
            return Some(self.wait_for_sub_agents(ctx).await);
        }
        let mut d: DelegateArgs = match typed(a) {
            Ok(d) => d,
            Err(p) => return Some(Err(bad(&p.at, &p.reason))),
        };
        // OH-SA-2: the agent named is one of this instance's direct sub-agents, by its name.
        let Some(sub) = subs.iter().find(|s| s.name == d.agent) else {
            return Some(Err(bad("/agent", "not one of your own agents")));
        };
        lock(&self.state)
            .sub_agent_names
            .insert(sub.agent_instance_id, sub.name.clone());
        d.agent = sub.agent_instance_id.to_string();
        let name = sub.name.clone();
        let result = self.delegate(ctx.workspace_id, d, Some(ctx.run_id)).await;
        if let Ok(output) = &result {
            if let Some(child) = output
                .structured
                .as_ref()
                .and_then(|s| s.get("run_id"))
                .and_then(|r| serde_json::from_value::<RunId>(r.clone()).ok())
            {
                tracing::info!(
                    component = COMPONENT,
                    run_id = child.to_string().as_str(),
                    parent_run_id = ctx.run_id.to_string().as_str(),
                    sub_agent_name = name.as_str(),
                    "ordin_host.sub_agent_delegated"
                );
            }
        }
        Some(result)
    }

    /// OH-SA-3: a sub-agent's run, followed for its parent. A question for the person is shown in
    /// the workspace's conversation under the sub-agent's name; the end is kept for the parent's
    /// `wait_for_sub_agents`, and Ordin's conversation is not told.
    // spec: ordin-desktop/components/OrdinHost#OH-SA-3
    pub(crate) fn follow_sub_agent(
        &self,
        ws: WorkspaceId,
        run_id: RunId,
        agent: AgentInstanceId,
        parent: RunId,
        display_name: String,
    ) {
        lock(&self.state)
            .sub_agent_runs
            .entry(parent)
            .or_default()
            .push(run_id);
        let since = Timestamp::now();
        let me = self.me.clone();
        let events = self.ports.supervisor.subscribe(run_id);
        self.start_following(ws, run_id, agent);
        tokio::spawn(async move {
            let mut events = match events {
                Ok(events) => events,
                Err(_) => {
                    if let Some(host) = me.upgrade() {
                        host.stop_following(ws, run_id);
                        host.sub_agent_ended(run_id, agent, RunState::Interrupted, String::new());
                    }
                    return;
                }
            };
            let mut awaiting = None;
            loop {
                let event = match events.recv().await {
                    Ok(e) => e,
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                        if let Some(host) = me.upgrade() {
                            host.stop_following(ws, run_id);
                            host.finish_run(run_id).await;
                            host.sub_agent_ended(
                                run_id,
                                agent,
                                RunState::Interrupted,
                                format!("{display_name} stopped before it finished."),
                            );
                        }
                        return;
                    }
                };
                let Some(host) = me.upgrade() else { return };
                match event {
                    RunEvent::Paused {
                        reason: PauseReason::Person { question },
                    } => {
                        awaiting = host
                            .task_paused(ws, run_id, agent, question, awaiting.take())
                            .await;
                    }
                    RunEvent::Ended { end } => {
                        host.stop_following(ws, run_id);
                        host.file_unsorted(ws, run_id).await;
                        host.finish_run(run_id).await;
                        let report = host.end_report(run_id, &display_name, &end, since).await;
                        host.sub_agent_ended(run_id, agent, state_of(end.reason), report);
                        host.count_run(ws, run_id).await;
                        return;
                    }
                    _ => {}
                }
            }
        });
    }

    fn sub_agent_ended(
        &self,
        run_id: RunId,
        agent: AgentInstanceId,
        state: RunState,
        report: String,
    ) {
        let mut st = lock(&self.state);
        let name = st.sub_agent_names.get(&agent).cloned().unwrap_or_default();
        st.sub_agent_ends.insert(
            run_id,
            SubAgentEnd {
                name,
                state,
                report,
            },
        );
    }

    /// OH-SA-3: the text Ordin receives for a delegated run: what it said and the files it wrote,
    /// or the sentence saying how it stopped.
    async fn end_report(
        &self,
        run_id: RunId,
        name: &str,
        end: &ordin_runtime_adapter::RunEnd,
        since: Timestamp,
    ) -> String {
        match end.reason {
            RunEndReason::Completed => {
                let summary = end
                    .final_message
                    .as_deref()
                    .map(str::trim)
                    .filter(|m| !m.is_empty())
                    .map(|m| cut_chars(m, PRODUCED_SUMMARY_MAX_CHARS))
                    .unwrap_or_else(|| format!("{name} finished."));
                let written = self.written_files(run_id, since).await;
                let files = self.written_files_text(written.as_deref()).await;
                format!("{summary}\n\n{files}")
            }
            RunEndReason::Cancelled => format!("{name} was stopped."),
            RunEndReason::StoppedAtLimit => {
                format!("{name} stopped at its limit before it finished.")
            }
            _ => {
                let failed = self.task_failure(run_id).await;
                match (failed.never_ran, failed.reason) {
                    (true, Some(reason)) => format!("{name} couldn't start: {reason}."),
                    (true, None) => format!("{name} couldn't start."),
                    (false, Some(reason)) => {
                        format!("{name} stopped before it finished: {reason}.")
                    }
                    (false, None) => format!("{name} stopped before it finished."),
                }
            }
        }
    }

    /// OH-SA-6: returns at once with no reports when the run has no live child; otherwise marks
    /// the run waiting, waits until every live child it delegated has ended, and returns their
    /// reports oldest first. Cancelling the parent run ends the call.
    // spec: ordin-desktop/components/OrdinHost#OH-SA-6
    pub(crate) async fn wait_for_sub_agents(
        &self,
        ctx: &ToolCallContext,
    ) -> Result<ToolOutput, ToolFailure> {
        let run_id = ctx.run_id;
        let live = self.live_children(run_id).await?;
        if live.is_empty() {
            return Ok(out(
                "None of your own agents is working.",
                Some(json!({ "reports": [] })),
            ));
        }
        let n = u32::try_from(live.len()).unwrap_or(u32::MAX);
        self.ports.supervisor.set_waiting(run_id, n);
        tracing::info!(
            component = COMPONENT,
            run_id = run_id.to_string().as_str(),
            waiting_for = n,
            "ordin_host.parent_waiting"
        );
        let waited = async {
            loop {
                let live = self.live_children(run_id).await?;
                let followed = {
                    let st = lock(&self.state);
                    st.sub_agent_runs
                        .get(&run_id)
                        .is_none_or(|runs| runs.iter().all(|r| st.sub_agent_ends.contains_key(r)))
                };
                if live.is_empty() && followed {
                    return Ok::<(), ToolFailure>(());
                }
                tokio::select! {
                    () = ctx.cancel.cancelled() => {
                        return Err(fail("MCP_CALL_CANCELLED", "The wait was stopped.", false));
                    }
                    () = tokio::time::sleep(WAIT_POLL) => {}
                }
            }
        }
        .await;
        self.ports.supervisor.clear_waiting(run_id);
        waited?;
        let reports: Vec<Value> = {
            let mut st = lock(&self.state);
            let runs = st.sub_agent_runs.remove(&run_id).unwrap_or_default();
            runs.iter()
                .filter_map(|r| st.sub_agent_ends.remove(r))
                .map(|end| {
                    json!({ "sub_agent": end.name, "state": end.state, "report": end.report })
                })
                .collect()
        };
        tracing::info!(
            component = COMPONENT,
            run_id = run_id.to_string().as_str(),
            count = reports.len(),
            "ordin_host.sub_agents_waited"
        );
        Ok(out(
            format!("{} of your own agents finished.", reports.len()),
            Some(json!({ "reports": reports })),
        ))
    }

    async fn live_children(&self, run_id: RunId) -> Result<Vec<RunId>, ToolFailure> {
        self.ports.supervisor.children(run_id).await.map_err(|e| {
            fail(
                &e.code,
                "Your own agents could not be read; try again.",
                e.retryable,
            )
        })
    }
}
