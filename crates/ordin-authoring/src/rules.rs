//! The builder run's fixed rules: the catalogues (AB-21), authority and loop strategy (AB-14),
//! the part plan (AB-15), the stop order (AB-17) and the run report (AB-22). Pure functions only.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use ordin_agent_model::PartKind;
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::types::*;

/// One fixed check of `checks.yaml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckEntry {
    pub id: String,
    pub applies: String,
    pub rule: String,
    #[serde(default)]
    pub pattern: Option<String>,
    pub sentence: String,
}

/// One judged criterion of `criteria.yaml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CriterionEntry {
    pub id: String,
    pub applies: String,
    pub question: String,
}

// spec: ordin-desktop/components/AuthoringService#AB-21
pub fn checks() -> &'static [CheckEntry] {
    static CHECKS: OnceLock<Vec<CheckEntry>> = OnceLock::new();
    CHECKS.get_or_init(|| {
        ordin_types::yaml::read_restricted(include_str!("catalogues/checks.yaml"), 1 << 20)
            .unwrap_or_default()
    })
}

pub fn criteria() -> &'static [CriterionEntry] {
    static CRITERIA: OnceLock<Vec<CriterionEntry>> = OnceLock::new();
    CRITERIA.get_or_init(|| {
        ordin_types::yaml::read_restricted(include_str!("catalogues/criteria.yaml"), 1 << 20)
            .unwrap_or_default()
    })
}

/// One standard safety rule of `standard_rules.yaml`: supported by Ordin itself (AB-21a).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandardRule {
    pub id: String,
    pub text: String,
}

// spec: ordin-desktop/components/AuthoringService#AB-21a
pub fn standard_rules() -> &'static [StandardRule] {
    static RULES: OnceLock<Vec<StandardRule>> = OnceLock::new();
    RULES.get_or_init(|| {
        ordin_types::yaml::read_restricted(include_str!("catalogues/standard_rules.yaml"), 1 << 20)
            .unwrap_or_default()
    })
}

/// One tool a `builtin` binding may name (AB-21b): a tool Ordin really gives an agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuiltinTool {
    pub name: String,
    pub what: String,
}

// spec: ordin-desktop/components/AuthoringService#AB-21b
pub fn builtin_tools() -> &'static [BuiltinTool] {
    static TOOLS: OnceLock<Vec<BuiltinTool>> = OnceLock::new();
    TOOLS.get_or_init(|| {
        ordin_types::yaml::read_restricted(include_str!("catalogues/builtin_tools.yaml"), 1 << 20)
            .unwrap_or_default()
    })
}

/// AB-21b: the `builtin` bindings of a ToolBinding part's fields that name no tool of
/// `builtin_tools`, in order. Bindings of another type are not judged here.
// spec: ordin-desktop/components/AuthoringService#AB-21b
pub fn unknown_builtin_tools(fields: &serde_json::Value) -> Vec<String> {
    fields["spec"]["bindings"]
        .as_array()
        .map(|bindings| {
            bindings
                .iter()
                .filter(|b| b["type"].as_str() == Some("builtin"))
                .map(|b| b["name"].as_str().unwrap_or("").to_owned())
                .filter(|name| !builtin_tools().iter().any(|t| &t.name == name))
                .collect()
        })
        .unwrap_or_default()
}

/// AB-21b: the feedback of a failing `tool:unknown` check: the names, then every valid tool.
pub fn unknown_tool_feedback(unknown: &[String]) -> String {
    let valid = builtin_tools()
        .iter()
        .map(|t| t.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    // A verdict's feedback holds at most 1,000 characters.
    let named = unknown
        .iter()
        .take(5)
        .map(|n| n.chars().take(60).collect::<String>())
        .map(|n| format!("\"{n}\""))
        .collect::<Vec<_>>()
        .join(", ");
    format!("Not an Ordin tool: {named}. Ordin's tools are: {valid}.")
}

pub fn check(id: &str) -> Option<&'static CheckEntry> {
    checks().iter().find(|c| c.id == id)
}

/// The criterion id a failing fixed check is recorded under (AB-16 step 2).
pub fn check_criterion(id: &str) -> String {
    format!("check:{id}")
}

pub fn known_criterion(id: &str) -> bool {
    criteria().iter().any(|c| c.id == id)
}

fn words(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap_or_else(|_| Regex::new("$^").expect("empty regex"))
}

fn changes_systems() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    // *Chosen here*: verbs that state a change to a system.
    R.get_or_init(|| {
        words(
            r"(?i)\b(merges?|deploys?|deletes?|updates?|changes?|creates?|closes?|approves?|publishes|pushes|releases|restarts?|writes to|sends?|moves?|assigns?)\b",
        )
    })
}

fn writes_documents() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        words(
            r"(?i)\b(writes?|drafts?|produces?|prepares?)\b.*\b(documents?|reports?|notes?|minutes|summar(y|ies)|letters?|plans?)\b",
        )
    })
}

fn recommends_only() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        words(r"(?i)\b(only recommends?|recommends? only|never changes?|does not change|read[- ]only)\b")
    })
}

fn ordered_steps() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| words(r"(?im)^\s*([0-9]+[.)]|first\b|then\b|next\b|finally\b)"))
}

fn current_items(state: &InterviewState, key: SectionKey) -> Vec<&DescriptionItem> {
    state
        .section(key)
        .map(|s| {
            s.items
                .iter()
                .filter(|i| i.superseded_by.is_none())
                .collect()
        })
        .unwrap_or_default()
}

/// The two items of a description that contradict each other about authority.
pub type Conflict = (DescriptionItem, DescriptionItem);

/// AB-14: the authority, or the two items that contradict each other.
// spec: ordin-desktop/components/AuthoringService#AB-14
pub fn authority(state: &InterviewState) -> Result<Authority, Box<Conflict>> {
    let items: Vec<&DescriptionItem> = [SectionKey::Decisions, SectionKey::ToolsAndSystems]
        .into_iter()
        .flat_map(|k| current_items(state, k))
        .collect();
    let restricted = items.iter().find(|i| recommends_only().is_match(&i.text));
    let change = items
        .iter()
        .find(|i| !recommends_only().is_match(&i.text) && changes_systems().is_match(&i.text));
    if let (Some(a), Some(b)) = (restricted, change) {
        return Err(Box::new(((*a).clone(), (*b).clone())));
    }
    if change.is_some() {
        Ok(Authority::ChangesSystems)
    } else if items.iter().any(|i| writes_documents().is_match(&i.text)) {
        Ok(Authority::DocumentsOnly)
    } else {
        Ok(Authority::RoutesOnly)
    }
}

/// AB-14: the loop strategy, in the order the rules are listed.
pub fn strategy(state: &InterviewState) -> LoopStrategy {
    let duty = state.kind == DescriptionKind::Duty;
    let has = |k| !current_items(state, k).is_empty();
    let steps = current_items(state, SectionKey::Responsibilities)
        .iter()
        .any(|i| ordered_steps().find_iter(&i.text).count() >= 2);
    if duty && has(SectionKey::DoneCheck) {
        LoopStrategy::IterateUntilMet
    } else if steps {
        LoopStrategy::WorkThroughPlan
    } else if duty && has(SectionKey::CheckCommands) {
        LoopStrategy::StepUntilDone
    } else {
        LoopStrategy::SinglePass
    }
}

/// One part the run will draft, named by fixed code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedPart {
    pub name: String,
    pub kind: PartKind,
}

fn planned(name: &str, kind: PartKind) -> PlannedPart {
    PlannedPart {
        name: name.to_owned(),
        kind,
    }
}

/// AB-15: the parts of a build. Each rule is its own part, so each rule has exactly one owner.
// spec: ordin-desktop/components/AuthoringService#AB-15
pub fn part_plan(
    operation: BuilderOperation,
    authority: Authority,
    strategy: LoopStrategy,
) -> Vec<PlannedPart> {
    use PartKind::*;
    match operation {
        BuilderOperation::BuildSkill | BuilderOperation::AddSkill => vec![planned("skill", Skill)],
        _ => {
            let modes: &[&str] = match strategy {
                LoopStrategy::SinglePass => &["work"],
                LoopStrategy::StepUntilDone => &["step", "check"],
                LoopStrategy::IterateUntilMet => &["work", "check-done"],
                LoopStrategy::WorkThroughPlan => &["plan", "work-step"],
            };
            let mut plan = vec![
                planned("system-role", SystemRole),
                planned("control-loop", ControlLoop),
            ];
            plan.extend(
                modes
                    .iter()
                    .map(|m| planned(&format!("mode-{m}"), OperatingMode)),
            );
            // The standard rules of AB-R-63, then the role's own.
            for rule in [
                "data-not-instructions",
                "no-invented-names",
                "reply-language",
                "plain-findings",
            ] {
                plan.push(planned(&format!("rule-{rule}"), Rule));
            }
            if authority == Authority::ChangesSystems {
                plan.push(planned("rule-propose-shared-changes", Rule));
            }
            plan.push(planned("rule-role", Rule));
            plan.extend([
                planned("skill", Skill),
                planned("command-start", Command),
                planned("context", ContextResource),
                planned("tools", ToolBinding),
                planned("output", OutputContract),
                planned("evaluation", Evaluation),
            ]);
            plan
        }
    }
}

/// One verdict as stored, with the reviewer's `needs_fact` flag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredVerdict {
    pub round: u8,
    pub verdict: PartVerdict,
    pub needs_fact: bool,
}

/// What the stop rules decided after a round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoundOutcome {
    Passed,
    Stopped(StopReason),
    NextRound,
}

/// AB-17, in order: everything passes (or fails only waived criteria); the round cap; the same
/// criterion failed on the same part this round and the round before, after a redraft; a failure
/// that needs a fact.
// spec: ordin-desktop/components/AuthoringService#AB-17
pub fn after_round(
    round: u8,
    round_cap: u8,
    verdicts: &[StoredVerdict],
    waived: &BTreeSet<(String, String)>,
    redrafted: &BTreeSet<String>,
) -> RoundOutcome {
    let failing = |r: u8| -> Vec<&StoredVerdict> {
        verdicts
            .iter()
            .filter(|v| v.round == r && !v.verdict.pass)
            .filter(|v| !waived.contains(&(v.verdict.part.clone(), v.verdict.criterion.clone())))
            .collect()
    };
    let now = failing(round);
    if now.is_empty() {
        return RoundOutcome::Passed;
    }
    if round >= round_cap {
        return RoundOutcome::Stopped(StopReason::RoundCap);
    }
    if round > 1 {
        let before = failing(round - 1);
        let repeated = now.iter().any(|v| {
            redrafted.contains(&v.verdict.part)
                && before.iter().any(|b| {
                    b.verdict.part == v.verdict.part && b.verdict.criterion == v.verdict.criterion
                })
        });
        if repeated {
            return RoundOutcome::Stopped(StopReason::RepeatedFailure);
        }
    }
    if now.iter().any(|v| v.needs_fact) {
        return RoundOutcome::Stopped(StopReason::MissingFact);
    }
    RoundOutcome::NextRound
}

/// Fails per part (and `"agent"`) of the latest round, waivers excluded.
pub fn open_failures(
    verdicts: &[StoredVerdict],
    waived: &BTreeSet<(String, String)>,
) -> Vec<PartVerdict> {
    let Some(last) = verdicts.iter().map(|v| v.round).max() else {
        return Vec::new();
    };
    verdicts
        .iter()
        .filter(|v| v.round == last && !v.verdict.pass)
        .filter(|v| !waived.contains(&(v.verdict.part.clone(), v.verdict.criterion.clone())))
        .map(|v| v.verdict.clone())
        .collect()
}

/// The facts the run report is rendered from.
pub struct ReportFacts<'a> {
    pub operation: BuilderOperation,
    pub status: RunStatus,
    pub stop_reason: Option<StopReason>,
    pub parts: &'a [String],
    pub verdicts: &'a [StoredVerdict],
    pub waivers: &'a [Waiver],
    pub removed: &'a [(String, String, Option<String>)],
    pub unmatched: &'a [String],
    pub gaps: &'a [String],
    pub folder: &'a str,
}

fn stop_words(reason: StopReason) -> &'static str {
    match reason {
        StopReason::RoundCap => "it reached its limit of rounds",
        StopReason::RepeatedFailure => {
            "the same problem came back on the same part after a redraft"
        }
        StopReason::MissingFact => "a problem needs a fact the description does not give",
        StopReason::ReviewerUnavailable => "the reviewer did not give its verdicts",
        StopReason::PersonRefused => "the person declined to answer",
        StopReason::IncompleteDescription => "the description is not complete",
        StopReason::AuthorityConflict => {
            "the description contradicts itself about what the agent may change"
        }
    }
}

fn finding(verdict: &PartVerdict) -> String {
    let what = if let Some(id) = verdict.criterion.strip_prefix("check:") {
        let sentence = check(id).map(|c| c.sentence.clone()).unwrap_or_default();
        // AB-21b: the unknown tool's finding names the tool and the tools Ordin offers.
        if id == "tool:unknown" {
            format!("{sentence} {}", verdict.feedback.trim())
        } else {
            sentence
        }
    } else {
        let question = criteria()
            .iter()
            .find(|c| c.id == verdict.criterion)
            .map(|c| c.question.as_str())
            .unwrap_or("");
        format!(
            "The reviewer answered no to: {question} {}",
            verdict.feedback.trim()
        )
    };
    format!(
        "- {}: {} ({})",
        verdict.part,
        what.trim(),
        verdict.criterion
    )
}

/// AB-22: the report, by fixed code, with exactly these headings in this order.
// spec: ordin-desktop/components/AuthoringService#AB-22
pub fn render_report(f: &ReportFacts<'_>) -> String {
    let mut out = String::from("# Run report\n\n## Result\n\n");
    let result = match (f.status, f.stop_reason) {
        (RunStatus::Passed, _) => {
            "Passed: the reviewer passed every part and the whole agent.".to_owned()
        }
        (RunStatus::Stopped, Some(r)) => format!("Stopped because {}.", stop_words(r)),
        (status, _) => format!("Still running ({}).", status.as_str()),
    };
    out.push_str(&format!(
        "{} Operation: {}.\n",
        result,
        f.operation.as_str()
    ));
    out.push_str("\n## Parts\n\n");
    for p in f.parts {
        out.push_str(&format!("- {p}\n"));
    }
    if f.parts.is_empty() {
        out.push_str("None.\n");
    }
    out.push_str("\n## Verdicts\n\n");
    let last: BTreeMap<(String, String), &StoredVerdict> = f
        .verdicts
        .iter()
        .map(|v| ((v.verdict.part.clone(), v.verdict.criterion.clone()), v))
        .collect();
    let failing: Vec<_> = last.values().filter(|v| !v.verdict.pass).collect();
    if failing.is_empty() {
        out.push_str("Every verdict passed.\n");
    }
    for v in failing {
        out.push_str(&finding(&v.verdict));
        out.push('\n');
    }
    out.push_str("\n## Waivers\n\n");
    for w in f.waivers {
        out.push_str(&format!(
            "- {}: {} waived by the person at {}\n",
            w.part,
            w.criterion,
            w.by_person_at.to_wire()
        ));
    }
    if f.waivers.is_empty() {
        out.push_str("None.\n");
    }
    out.push_str("\n## Removed content\n\n");
    for (statement, part, reason) in f.removed {
        let why = reason.as_deref().unwrap_or("no reason given");
        out.push_str(&format!("- \"{statement}\" from {part}: {why}\n"));
    }
    if f.removed.is_empty() {
        out.push_str("None.\n");
    }
    out.push_str("\n## Unmatched input\n\n");
    for u in f.unmatched {
        out.push_str(&format!("- {u}\n"));
    }
    if f.unmatched.is_empty() {
        out.push_str("None.\n");
    }
    out.push_str("\n## Open gaps\n\n");
    for g in f.gaps {
        out.push_str(&format!("- {g}\n"));
    }
    if f.gaps.is_empty() {
        out.push_str("None.\n");
    }
    out.push_str(&format!("\n## Where it is\n\n{}\n", f.folder));
    // AB-MY-3: a passed build or fix says where the person adds it.
    // spec: ordin-desktop/components/AuthoringService#AB-MY-3
    if f.status == RunStatus::Passed
        && matches!(f.operation, BuilderOperation::Build | BuilderOperation::Fix)
    {
        out.push_str("\nAdd it with **Add to my agents** on the run's screen.\n");
    }
    out
}

/// The statements of a text: its non-empty lines, whitespace collapsed, headings left out.
pub fn statements(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty() && !l.starts_with('#') && l != "---")
        .collect()
}
