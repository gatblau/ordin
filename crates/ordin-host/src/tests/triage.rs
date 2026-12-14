//! OH-TRI-3: `estimate_work`, the two estimates Ordin compares before choosing a workflow or a
//! crew. One test per tool-level Gherkin scenario and per Error Table row of the OH-TRI amendment;
//! the scenario where Ordin asks before an expensive crew is Ordin's own move, checked by the
//! `warns-before-an-expensive-crew` evaluation (OH-TRI-4).

use ordin_usage_planner::{EstimateBand, UsageEstimate, WorkShape};
use serde_json::json;

use super::support::*;

fn estimate(band: EstimateBand, max_turns: u32) -> UsageEstimate {
    UsageEstimate {
        band,
        min_turns: 1,
        max_turns,
        typical_day_permille: max_turns * 4,
        based_on: vec![],
        ask_first: false,
    }
}

fn both(crew_members: u32) -> serde_json::Value {
    json!({
        "crew": { "members": crew_members, "max_rounds": 4 },
        "workflow": { "agent_steps": 3, "ordin_turns": 0 },
    })
}

// Scenario: Happy path — two crew-sized estimates compared (OH-TRI-3).
// spec: ordin-desktop/components/OrdinHost#OH-TRI-3
#[tokio::test]
async fn happy_path_two_estimates_compared() {
    let f = fixture().await;
    f.open().await;
    *f.usage.estimate.lock().unwrap() = Some(estimate(EstimateBand::Medium, 20));
    f.usage.estimates.lock().unwrap().clear();
    let out = f
        .tool("estimate_work", both(3))
        .await
        .expect("both estimates");
    let asked = f.usage.estimates.lock().unwrap().clone();
    assert_eq!(asked.len(), 2);
    assert_eq!(asked[0].work_key, "triage:crew");
    assert!(matches!(
        asked[0].shape,
        WorkShape::Crew {
            members: 3,
            max_rounds: 4
        }
    ));
    assert_eq!(asked[1].work_key, "triage:workflow");
    assert!(matches!(
        asked[1].shape,
        WorkShape::Workflow {
            agent_steps: 3,
            ordin_turns: 0
        }
    ));
    let s = out.structured.expect("a structured answer");
    assert_eq!(s["crew"]["max_turns"], 20);
    assert_eq!(s["workflow"]["band"], "medium");
}

// Scenario: Error — a value out of range (OH-TRI-3); Error Table row `OH_INPUT_INVALID`.
#[tokio::test]
async fn a_value_out_of_range_is_refused_at_its_pointer() {
    let f = fixture().await;
    f.open().await;
    *f.usage.estimate.lock().unwrap() = Some(estimate(EstimateBand::Light, 5));
    f.usage.estimates.lock().unwrap().clear();
    let e = f.tool("estimate_work", both(9)).await.expect_err("refused");
    assert_eq!(e.code, "OH_INPUT_INVALID");
    assert!(!e.retryable);
    assert!(e.message.starts_with("/crew/members"), "{}", e.message);
    let e = f
        .tool(
            "estimate_work",
            json!({ "crew": { "members": 2, "max_rounds": 4 }, "workflow": { "agent_steps": 3, "ordin_turns": 51 } }),
        )
        .await
        .expect_err("refused");
    assert!(
        e.message.starts_with("/workflow/ordin_turns"),
        "{}",
        e.message
    );
    assert!(f.usage.estimates.lock().unwrap().is_empty());
}

// Scenario: Error — the Usage Planner fails (OH-TRI-3); Error Table row `OH_ESTIMATE_UNAVAILABLE`.
#[tokio::test]
async fn the_usage_planner_fails() {
    let f = fixture().await;
    f.open().await;
    f.f.always("usage.estimate", "USAGE_TEST_TRIAGE_DOWN", true);
    let e = f
        .tool("estimate_work", both(3))
        .await
        .expect_err("no estimate");
    assert_eq!(e.code, "OH_ESTIMATE_UNAVAILABLE");
    assert!(!e.retryable);
    let lines = log_lines("USAGE_TEST_TRIAGE_DOWN");
    assert!(!lines.is_empty());
    assert!(lines
        .iter()
        .all(|l| l.contains("ordin_host.estimate_unavailable")));
}

// OH-TRI-3: the tool is in Ordin's table with the spec's description.
#[tokio::test]
async fn the_tool_is_offered_to_ordin() {
    let specs = crate::tools::specs(None);
    let s = specs
        .iter()
        .find(|s| s.name == "estimate_work")
        .expect("estimate_work is listed");
    assert_eq!(
        s.description,
        "Compare the usage estimates of a crew and a workflow for the same work before proposing either."
    );
    assert!(s.description.chars().count() <= 120);
}
