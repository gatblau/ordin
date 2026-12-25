//! Crews — restated from `CrewOrchestrator.md` (`get`, `stop`, `continue`) and `OrdinHost.md` (`start`,
//! `discard_plan`) (SA-RECON-02).

use ordin_types::domain::{CrewCharter, CrewRun, Round};
use ordin_types::prelude::*;
use serde::{Deserialize, Serialize};

use crate::api::{CommandInput, InputRejection};

/// `crews.get`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct CrewsGetInput {
    pub crew_run_id: CrewRunId,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct CrewsGetResult {
    pub crew_run: CrewRun,
    pub rounds: Vec<Round>,
}

/// `crews.stop`: `kill`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct CrewsStopInput {
    pub crew_run_id: CrewRunId,
}

/// `crews.continue`: the program obtains the coordinator from the Ordin Host and calls `continue_crew`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct CrewsContinueInput {
    pub crew_run_id: CrewRunId,
}

/// `crews.start` (Ordin Host): the person pressed **Start** on the crew plan.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct CrewsStartInput {
    pub crew_charter_id: CrewCharterId,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct CrewsStartResult {
    pub crew_run_id: CrewRunId,
}

/// `crews.discard_plan` (Ordin Host).
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct CrewsDiscardPlanInput {
    pub crew_charter_id: CrewCharterId,
}

/// `crews.charter` (Ordin Host, OH-WR-2): the charter of a crew plan, read by its id.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct CrewsCharterInput {
    pub crew_charter_id: CrewCharterId,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct CrewsCharterResult {
    pub charter: CrewCharter,
}

macro_rules! no_rules {
    ($($ty:ty),*) => {$(
        impl CommandInput for $ty {
            fn check(&mut self) -> Result<(), InputRejection> {
                Ok(())
            }
        }
    )*};
}

/// `crews.choose_differently` (SVC-AU-2): the person changes a choice Ordin made. Desktop backend
/// only. The orchestrator checks the choice (`CREW_CHOICE_INVALID`), so this input has no rules.
// spec: ordin-desktop/components/ServiceApi#SVC-AU-2
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct CrewsChooseDifferentlyInput {
    pub crew_run_id: CrewRunId,
    pub decision_id: DecisionId,
    pub choice: ChangedChoice,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct CrewsChooseDifferentlyResult {
    pub delivered: ChangeDelivery,
}

no_rules!(
    CrewsChooseDifferentlyInput,
    CrewsGetInput,
    CrewsStopInput,
    CrewsContinueInput,
    CrewsStartInput,
    CrewsDiscardPlanInput,
    CrewsCharterInput
);

/// The person's changed choice for a decision Ordin made (W-AU-4, SVC-AU-2): one of the offered
/// options, 1-based, or their own words (1–500 characters).
// spec: ordin-desktop/phase-2c-shared-types-wire#W-AU-4
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ChangedChoice {
    Option { option: u8 },
    Other { text: String },
}

/// How a changed choice reached the member (W-AU-4, SVC-AU-2).
// spec: ordin-desktop/phase-2c-shared-types-wire#W-AU-4
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChangeDelivery {
    Told,
    StepRedone,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inputs_have_no_rules_beyond_shape() {
        let id = CrewRunId::new();
        assert!(CrewsGetInput { crew_run_id: id }.check().is_ok());
        assert!(CrewsStopInput { crew_run_id: id }.check().is_ok());
        assert!(CrewsContinueInput { crew_run_id: id }.check().is_ok());
        assert!(CrewsStartInput {
            crew_charter_id: CrewCharterId::new()
        }
        .check()
        .is_ok());
        assert!(CrewsDiscardPlanInput {
            crew_charter_id: CrewCharterId::new()
        }
        .check()
        .is_ok());
        assert!(CrewsCharterInput {
            crew_charter_id: CrewCharterId::new()
        }
        .check()
        .is_ok());
        let unknown = serde_json::json!({"crew_run_id": id, "force": true});
        assert!(serde_json::from_value::<CrewsStopInput>(unknown).is_err());
    }
}
