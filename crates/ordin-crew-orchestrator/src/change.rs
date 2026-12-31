//! Choose differently (CrewOrchestrator.md CO-AU-9, CO-AU-10): the person changes a choice Ordin
//! made while the member is still working. The member is told when its route offers `Tell`;
//! otherwise its run is cancelled and the same step starts again with the person's choice.

use ordin_session_supervisor::SupervisorError;
use ordin_types::DecisionId;
use tokio_util::sync::CancellationToken;

use crate::driver::{crew_log, lock, Crew};
use crate::error::CrewError;
use crate::types::{ChangeDelivery, ChangedChoice};

/// CO-AU-9: the person's own words are 1–500 characters after trimming.
const MAX_OTHER_TEXT: usize = 500;

impl Crew {
    // spec: ordin-desktop/components/CrewOrchestrator#CO-AU-9
    // spec: ordin-desktop/components/CrewOrchestrator#CO-AU-10
    pub(crate) async fn choose_differently(
        &self,
        decision_id: DecisionId,
        choice: ChangedChoice,
    ) -> Result<ChangeDelivery, CrewError> {
        let decision = lock(&self.live.decisions)
            .get(&decision_id)
            .cloned()
            .ok_or(CrewError::DecisionClosed)?;
        let chosen_label = decision
            .options
            .get(usize::from(decision.chosen).saturating_sub(1))
            .map(|o| o.label.clone())
            .unwrap_or_default();
        let new_label = match &choice {
            ChangedChoice::Option { option } => {
                let n = decision.options.len();
                if *option == 0 || usize::from(*option) > n || *option == decision.chosen {
                    return Err(CrewError::ChoiceInvalid);
                }
                decision.options[usize::from(*option) - 1].label.clone()
            }
            ChangedChoice::Other { text } => {
                let text = text.trim();
                let chars = text.chars().count();
                if chars == 0 || chars > MAX_OTHER_TEXT {
                    return Err(CrewError::ChoiceInvalid);
                }
                text.to_owned()
            }
        };
        // CO-AU-9: the decision closes at once, so it can be changed only once. A change that
        // arrives while another is being made finds it gone.
        // spec: ordin-desktop/components/CrewOrchestrator#CO-AU-11
        if lock(&self.live.decisions).remove(&decision_id).is_none() {
            return Err(CrewError::DecisionClosed);
        }
        let mut view = self.view();
        view.cancel = CancellationToken::new();
        self.coordinator.close_choice(&view, decision_id).await;

        // The text starts with "The person", never with `/`.
        let told = format!(
            "The person changed the decision on your question \"{}\": use \"{new_label}\" instead of \"{chosen_label}\". Carry on from where you are with this choice.",
            decision.question
        );
        let delivered = match self.o.supervisor.tell(decision.run_id, &told).await {
            Ok(()) => ChangeDelivery::Told,
            // The step had already finished.
            // spec: ordin-desktop/components/CrewOrchestrator#CO-AU-15
            Err(SupervisorError::RunEnded) | Err(SupervisorError::RunNotFound) => {
                return Err(CrewError::DecisionClosed)
            }
            Err(e) => {
                // CO-AU-10: VerbNotOffered, RunNotRunning and Adapter(_) redo the step. Any other
                // refusal of the message (its length) also redoes it, since a redo needs no `Tell`.
                crew_log!(
                    info,
                    crew_run_id = self.id.to_string().as_str(),
                    run_id = decision.run_id.to_string().as_str(),
                    code = e.code(),
                    "crew_step_redo"
                );
                lock(&self.live.redo).insert(
                    decision.run_id,
                    format!(
                        "The person decided, on the question \"{}\": {new_label}.",
                        decision.question
                    ),
                );
                if let Err(e) = self.o.supervisor.cancel(decision.run_id).await {
                    // The run ended before it could be cancelled: there is nothing to redo.
                    lock(&self.live.redo).remove(&decision.run_id);
                    crew_log!(
                        warn,
                        crew_run_id = self.id.to_string().as_str(),
                        run_id = decision.run_id.to_string().as_str(),
                        code = e.code(),
                        "crew_step_redo_not_started"
                    );
                    return Err(CrewError::DecisionClosed);
                }
                ChangeDelivery::StepRedone
            }
        };
        // spec: ordin-desktop/components/CrewOrchestrator#CO-AU-8
        self.journal(
            "crew_decision_changed",
            "The person changed a decision Ordin made.",
            serde_json::json!({
                "decision_id": decision_id,
                "member": decision.member,
                "choice": choice,
                "delivered": match delivered {
                    ChangeDelivery::Told => "told",
                    ChangeDelivery::StepRedone => "step_redone",
                },
            }),
        )
        .await;
        Ok(delivered)
    }
}
