//! Builder runs (AuthoringService.md AB-13 to AB-24): the Gherkin scenarios and error rows, over a
//! real SQLite datastore, the real format plug-ins and the fixed catalogue; the reviewer's run and
//! the Checker are stand-ins.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use ordin_agent_model::{mint_identifier, DraftModel, FieldModel, PartKind};
use serde_json::{json, Value};

use super::{Env, Reviewer, PERSON};
use crate::rules::{self, RoundOutcome, StoredVerdict};
use crate::*;

const LONG: Duration = Duration::from_secs(600);

struct Runs {
    env: Env,
    reviewer: Arc<Reviewer>,
    runs: Arc<BuilderRuns>,
}

impl Runs {
    async fn new() -> Runs {
        Runs::with(AuthoringLimits::default(), LONG).await
    }

    async fn with(limits: AuthoringLimits, timeout: Duration) -> Runs {
        let env = Env::new().await;
        let reviewer = Arc::new(Reviewer::default());
        let runs = env
            .runs_with(reviewer.clone(), limits, timeout)
            .expect("runs");
        Runs {
            env,
            reviewer,
            runs,
        }
    }

    /// A role description with every required section answered and confirmed; `answers` replace
    /// the default answer of their section.
    async fn complete_role(&self, title: &str, answers: &[(SectionKey, &str)]) -> DescriptionId {
        let id = self.env.role(title).await.description;
        for key in DescriptionKind::Role.required() {
            let texts: Vec<&str> = answers
                .iter()
                .filter(|(k, _)| k == key)
                .map(|(_, t)| *t)
                .collect();
            if texts.is_empty() {
                self.env
                    .answer(id, *key, "An answer from the person.")
                    .await;
            }
            for t in texts {
                self.env.answer(id, *key, t).await;
            }
            self.env
                .interviews
                .confirm(PERSON, id, *key)
                .await
                .expect("confirm");
        }
        id
    }

    async fn build(&self, description: DescriptionId) -> BuilderRunView {
        self.runs
            .start(
                self.env.workspace,
                BuilderOperation::Build,
                Some(description),
                None,
                None,
            )
            .await
            .expect("start")
    }

    async fn submit(&self, view: &BuilderRunView, names: &[String]) -> BuilderRunView {
        let parts = names
            .iter()
            .map(|name| {
                let planned = view.plan.iter().find(|p| &p.name == name).expect("planned");
                part(planned.kind, name)
            })
            .collect();
        self.runs
            .submit_parts(view.id, parts, Vec::new())
            .await
            .expect("submit")
    }

    async fn submit_plan(&self, view: &BuilderRunView) -> BuilderRunView {
        let names: Vec<String> = view.redraft.iter().map(|r| r.part.clone()).collect();
        self.submit(view, &names).await
    }

    /// Every part asked for passes C-1, except the `(part, criterion)` pairs listed as failing.
    async fn judge(&self, run: &BuilderRunView, failing: &[(&str, &str, bool)]) -> BuilderRunView {
        let package = self.runs.drafts(run.id).await.expect("drafts");
        let mut verdicts: Vec<SubmittedVerdict> = package
            .needs_verdicts
            .iter()
            .filter(|p| !failing.iter().any(|(f, _, _)| f == *p))
            .map(|p| verdict(p, if p == AGENT { "C-14" } else { "C-1" }, true, false))
            .collect();
        for (part, criterion, needs_fact) in failing {
            verdicts.push(verdict(part, criterion, false, *needs_fact));
        }
        self.runs
            .submit_verdicts(run.id, self.reviewer.last(), verdicts, Vec::new())
            .await
            .expect("verdicts")
    }
}

fn verdict(part: &str, criterion: &str, pass: bool, needs_fact: bool) -> SubmittedVerdict {
    SubmittedVerdict {
        part: part.to_owned(),
        criterion: criterion.to_owned(),
        pass,
        feedback: if pass {
            String::new()
        } else {
            "Say who it serves.".to_owned()
        },
        needs_fact,
    }
}

/// A valid part of `kind` named `name`, traced to `identity.1`. Working modes sit under
/// `rules/modes/`, as the bundled modes do; the tool binding binds one built-in tool.
pub(super) fn part(kind: PartKind, name: &str) -> SubmittedPart {
    // A system role has no kind directory: it sits beside its workspace profile.
    let id = match kind {
        PartKind::SystemRole => "urn:ordin:local:workspaces:release:system-role".to_owned(),
        PartKind::OperatingMode => mint_identifier(kind, "local", Some("modes"), name).expect("id"),
        _ => mint_identifier(kind, "local", None, name).expect("id"),
    };
    let scaffold = FieldModel.scaffold(kind, name, &id).expect("scaffold");
    let mut fields = FieldModel.fields_of(&scaffold);
    if !fields["text"].is_null() {
        fields["text"] = json!(format!("# {name}\nWorks for the release team.\n"));
    }
    if kind == PartKind::SystemRole {
        fields["metadata"]["category"] = json!("operations");
        fields["metadata"]["audience"] = json!({ "roles": ["ops"] });
    }
    if kind == PartKind::ToolBinding {
        fields["spec"]["bindings"] =
            json!([{ "name": "Read", "type": "builtin", "permission": "read" }]);
    }
    SubmittedPart {
        part: name.to_owned(),
        kind,
        fields,
        elements: vec![Element {
            text: "Works for the release team.".to_owned(),
            traces: vec![EvidenceRef("identity.1".to_owned())],
            gap: None,
        }],
        feedback: None,
    }
}

fn names(view: &BuilderRunView) -> Vec<String> {
    view.plan.iter().map(|p| p.name.clone()).collect()
}

// ---- configuration ----

#[tokio::test]
async fn error_a_round_cap_outside_one_to_five_is_refused() {
    let env = Env::new().await;
    for cap in [0, 6] {
        let limits = AuthoringLimits {
            round_cap: cap,
            ..AuthoringLimits::default()
        };
        let refused = env
            .runs_with(Arc::new(Reviewer::default()), limits, LONG)
            .err()
            .expect("refused");
        assert_eq!(refused.code(), "AUTHR_FIELDS_INVALID");
    }
    for cap in 1..=5 {
        let limits = AuthoringLimits {
            round_cap: cap,
            ..AuthoringLimits::default()
        };
        assert!(env
            .runs_with(Arc::new(Reviewer::default()), limits, LONG)
            .is_ok());
    }
}

// ---- AB-13, AB-14 ----

#[tokio::test]
async fn error_build_from_an_incomplete_description() {
    let r = Runs::new().await;
    let id = r.env.role("Half done").await.description;
    for key in DescriptionKind::Role.required() {
        if !matches!(key, SectionKey::CommonFailures | SectionKey::Vocabulary) {
            r.env.complete(id, *key).await;
        }
    }
    let run = r.build(id).await;
    assert_eq!(run.status, RunStatus::Stopped);
    assert_eq!(run.stop_reason, Some(StopReason::IncompleteDescription));
    assert_eq!(
        run.stop_detail["incomplete_sections"],
        json!(["common_failures", "vocabulary"])
    );
    assert!(run.plan.is_empty());
    // No part is written: the folder holds only the report.
    let files: Vec<_> = std::fs::read_dir(&run.folder)
        .expect("folder")
        .map(|e| e.expect("entry").file_name())
        .collect();
    assert_eq!(files, vec![std::ffi::OsString::from(REPORT_FILE)]);
}

#[tokio::test]
async fn error_authority_conflict_quotes_both_items() {
    let r = Runs::new().await;
    let id = r
        .complete_role(
            "Release lead",
            &[
                (SectionKey::Decisions, "Picks the release date."),
                (SectionKey::Decisions, "It only recommends; people decide."),
                (SectionKey::ToolsAndSystems, "Uses the tracker."),
                (SectionKey::ToolsAndSystems, "Reads the dashboards."),
                (SectionKey::ToolsAndSystems, "Merges the release branch."),
            ],
        )
        .await;
    let run = r.build(id).await;
    assert_eq!(run.stop_reason, Some(StopReason::AuthorityConflict));
    let quoted: Vec<&str> = run.stop_detail["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|i| i["evidence"].as_str().expect("evidence"))
        .collect();
    assert_eq!(quoted, vec!["decisions.2", "tools_and_systems.3"]);
}

#[test]
fn the_authority_and_loop_strategy_follow_the_fixed_rules() {
    fn state(kind: DescriptionKind, items: &[(SectionKey, &str)]) -> InterviewState {
        let sections = SectionKey::ALL
            .iter()
            .map(|k| Section {
                key: *k,
                state: SectionState::Complete,
                items: items
                    .iter()
                    .filter(|(s, _)| s == k)
                    .enumerate()
                    .map(|(n, (_, t))| DescriptionItem {
                        evidence: EvidenceRef::new(*k, n as u32 + 1),
                        text: (*t).to_owned(),
                        source: ItemSource::Person,
                        superseded_by: None,
                    })
                    .collect(),
                confirmed_at: None,
            })
            .collect();
        InterviewState {
            description: DescriptionId::new(),
            kind,
            title: "t".to_owned(),
            status: DescriptionStatus::Interviewing,
            stop_reason: None,
            sections,
            next: None,
            open_sections: Vec::new(),
            ready_for_cold_review: true,
            instructions_found: false,
            open_findings: Vec::new(),
        }
    }
    use SectionKey::*;
    let cases: &[(&[(SectionKey, &str)], Authority)] = &[
        (
            &[(Decisions, "Routes each request to a team.")],
            Authority::RoutesOnly,
        ),
        (
            &[(Decisions, "Writes a weekly report for the board.")],
            Authority::DocumentsOnly,
        ),
        (
            &[(ToolsAndSystems, "Deploys the service on Fridays.")],
            Authority::ChangesSystems,
        ),
    ];
    for (items, expected) in cases {
        assert_eq!(
            rules::authority(&state(DescriptionKind::Role, items)).expect("authority"),
            *expected
        );
    }
    type Case<'a> = (DescriptionKind, &'a [(SectionKey, &'a str)], LoopStrategy);
    let strategies: &[Case<'_>] = &[
        (
            DescriptionKind::Duty,
            &[(DoneCheck, "All tests pass.")],
            LoopStrategy::IterateUntilMet,
        ),
        (
            DescriptionKind::Role,
            &[(
                Responsibilities,
                "1. Collect the changes\n2. Write the notes",
            )],
            LoopStrategy::WorkThroughPlan,
        ),
        (
            DescriptionKind::Duty,
            &[(CheckCommands, "make check")],
            LoopStrategy::StepUntilDone,
        ),
        (
            DescriptionKind::Role,
            &[(Responsibilities, "Answers questions.")],
            LoopStrategy::SinglePass,
        ),
    ];
    for (kind, items, expected) in strategies {
        assert_eq!(rules::strategy(&state(*kind, items)), *expected);
    }
}

// ---- AB-15, AB-16 ----

#[tokio::test]
async fn edge_only_failed_parts_are_redrafted_and_the_whole_agent_is_reviewed_each_round() {
    let r = Runs::new().await;
    let id = r.complete_role("Release manager", &[]).await;
    let run = r.build(id).await;
    assert_eq!((run.status, run.round), (RunStatus::Drafting, 1));
    assert_eq!(run.authority, Some(Authority::RoutesOnly));
    assert_eq!(run.strategy, Some(LoopStrategy::SinglePass));
    assert_eq!(run.redraft.len(), run.plan.len());
    let plan: BTreeSet<_> = run.plan.iter().map(|p| p.kind).collect();
    for kind in [
        PartKind::SystemRole,
        PartKind::ControlLoop,
        PartKind::OperatingMode,
        PartKind::Rule,
        PartKind::Skill,
        PartKind::Command,
        PartKind::ContextResource,
        PartKind::ToolBinding,
        PartKind::OutputContract,
        PartKind::Evaluation,
    ] {
        assert!(plan.contains(&kind), "{kind:?}");
    }

    let reviewing = r.submit_plan(&run).await;
    assert_eq!(reviewing.status, RunStatus::Reviewing);
    assert!(reviewing
        .folder
        .ends_with(&format!("agent-builder/{}", run.id)));
    assert!(std::path::Path::new(&reviewing.folder)
        .join("models/@local/rules/rule-data-not-instructions.md")
        .exists());

    let round2 = r
        .judge(&reviewing, &[("rule-data-not-instructions", "C-3", false)])
        .await;
    assert_eq!((round2.status, round2.round), (RunStatus::Drafting, 2));
    let redraft: Vec<_> = round2.redraft.iter().map(|d| d.part.as_str()).collect();
    assert_eq!(redraft, vec!["rule-data-not-instructions"]);
    assert_eq!(round2.redraft[0].feedback, vec!["C-3: Say who it serves."]);

    // A part that passed is not taken in round 2.
    let refused = r
        .runs
        .submit_parts(
            round2.id,
            vec![part(PartKind::SystemRole, "system-role")],
            Vec::new(),
        )
        .await
        .unwrap_err();
    assert_eq!(refused.code(), "AUTHR_FIELDS_INVALID");

    let reviewing = r
        .submit(&round2, &["rule-data-not-instructions".to_owned()])
        .await;
    let package = r.runs.drafts(reviewing.id).await.expect("drafts");
    assert_eq!(
        package.needs_verdicts,
        vec!["rule-data-not-instructions", AGENT]
    );
    assert_eq!(package.parts.len(), 1);
    assert_eq!(package.evidence.len(), 1, "only the cited evidence");
    let passed = r.judge(&reviewing, &[]).await;
    assert_eq!(passed.status, RunStatus::Passed);
    let agent_rounds: BTreeSet<u8> = passed
        .verdicts
        .iter()
        .filter(|v| v.verdict.part == AGENT)
        .map(|v| v.round)
        .collect();
    assert_eq!(agent_rounds, BTreeSet::from([1, 2]));
}

// spec: ordin-desktop/components/AuthoringService#AB-21b
#[tokio::test]
async fn error_a_made_up_builtin_tool_fails_and_names_the_real_ones() {
    let r = Runs::new().await;
    let id = r.complete_role("Checker", &[]).await;
    let run = r.build(id).await;
    let mut parts: Vec<SubmittedPart> = run.plan.iter().map(|p| part(p.kind, &p.name)).collect();
    let tools = parts
        .iter_mut()
        .find(|p| p.kind == PartKind::ToolBinding)
        .expect("a tool binding in the plan");
    tools.fields["spec"]["bindings"] = json!([
        { "name": "knowledge_write_page", "type": "builtin" },
        { "name": "Write", "type": "builtin" },
        { "name": "record-output", "type": "builtin" },
        { "name": "jira", "type": "mcp", "serverType": "stdio", "transport": "stdio" }
    ]);
    let tools_name = tools.part.clone();
    let reviewing = r
        .runs
        .submit_parts(run.id, parts, Vec::new())
        .await
        .expect("submit");
    let package = r.runs.drafts(reviewing.id).await.expect("drafts");
    let failing: Vec<_> = package
        .checks
        .iter()
        .filter(|c| c.criterion == "check:tool:unknown")
        .collect();
    assert_eq!(failing.len(), 1);
    assert_eq!(failing[0].part, tools_name);
    assert!(failing[0].feedback.contains("\"record-output\""));
    assert!(failing[0].feedback.contains("knowledge_write_page"));
    assert!(failing[0].feedback.contains("Write"));
    assert!(failing[0].feedback.chars().count() <= 1_000);
}

#[test]
fn only_builtin_bindings_naming_real_tools_pass() {
    let fields = json!({ "spec": { "bindings": [
        { "name": "WebFetch", "type": "builtin" },
        { "name": "web-browsing", "type": "builtin" },
        { "name": "anything", "type": "mcp" }
    ] } });
    assert_eq!(rules::unknown_builtin_tools(&fields), vec!["web-browsing"]);
    assert!(rules::unknown_builtin_tools(&json!({})).is_empty());
    assert!(rules::builtin_tools().len() >= 16);
}

#[tokio::test]
async fn error_a_failing_fixed_check_is_a_failing_verdict() {
    let r = Runs::new().await;
    let id = r.complete_role("Checker", &[]).await;
    let run = r.build(id).await;
    let mut parts: Vec<SubmittedPart> = run.plan.iter().map(|p| part(p.kind, &p.name)).collect();
    parts[0].elements[0].traces = Vec::new();
    parts[1].elements[0].traces = vec![EvidenceRef("voice.9".to_owned())];
    let reviewing = r
        .runs
        .submit_parts(run.id, parts, Vec::new())
        .await
        .expect("submit");
    let package = r.runs.drafts(reviewing.id).await.expect("drafts");
    let checks: Vec<_> = package
        .checks
        .iter()
        .map(|c| c.criterion.as_str())
        .collect();
    assert_eq!(checks, vec!["check:trace:element", "check:trace:unknown"]);
    let next = r.judge(&reviewing, &[]).await;
    assert_eq!(
        next.status,
        RunStatus::Drafting,
        "a failing check fails the round"
    );
    assert_eq!(next.redraft.len(), 2);
}

#[tokio::test]
async fn error_the_models_output_never_writes_a_file_directly() {
    let r = Runs::new().await;
    let id = r.complete_role("Paths", &[]).await;
    let run = r.build(id).await;
    let mut bad = part(PartKind::SystemRole, "system-role");
    bad.fields["metadata"]["id"] = json!("../../escape");
    let refused = r
        .runs
        .submit_parts(run.id, vec![bad], Vec::new())
        .await
        .unwrap_err();
    assert_eq!(refused.code(), "AUTHR_FIELDS_INVALID");
    assert!(!std::path::Path::new(&run.folder).exists());
}

// ---- AB-PF-1, AB-PF-2 ----

// spec: ordin-desktop/components/AuthoringService#AB-PF-1
#[tokio::test]
async fn the_run_gives_the_form_of_each_planned_kind() {
    let r = Runs::new().await;
    let id = r.complete_role("Forms", &[]).await;
    let run = r.build(id).await;
    let forms = r.runs.forms(&run.plan);
    for planned in &run.plan {
        let kind = serde_json::to_value(planned.kind).unwrap();
        assert!(
            forms
                .get(kind.as_str().unwrap())
                .is_some_and(|f| f.is_object()),
            "{kind}"
        );
    }
}

// spec: ordin-desktop/components/AuthoringService#AB-PF-2
#[tokio::test]
async fn error_a_refused_part_is_named_with_its_reason_and_the_round_is_unchanged() {
    let r = Runs::new().await;
    let id = r.complete_role("Named", &[]).await;
    let run = r.build(id).await;
    let mut bad = part(PartKind::SystemRole, "system-role");
    bad.fields["metadata"] = json!("not a map");
    let refused = r
        .runs
        .submit_parts(run.id, vec![bad], Vec::new())
        .await
        .unwrap_err();
    assert_eq!(refused.code(), "AUTHR_FIELDS_INVALID");
    let AuthoringError::FieldsInvalidAt { at, reason } = &refused else {
        panic!("{refused:?}");
    };
    assert_eq!(at, "part system-role");
    assert!(reason.contains("form"), "{reason}");
    let stranger = part(PartKind::SystemRole, "no-such-part");
    let refused = r
        .runs
        .submit_parts(run.id, vec![stranger], Vec::new())
        .await
        .unwrap_err();
    let AuthoringError::FieldsInvalidAt { reason, .. } = &refused else {
        panic!("{refused:?}");
    };
    assert!(reason.contains("not in the run's plan"), "{reason}");
    let after = r.runs.view(run.id).await.unwrap();
    assert_eq!(after.round, run.round);
    assert_eq!(after.status, run.status);
}

// ---- AB-17 ----

#[tokio::test]
async fn error_the_same_criterion_fails_twice() {
    let r = Runs::new().await;
    let id = r.complete_role("Twice", &[]).await;
    let run = r.build(id).await;
    let reviewing = r.submit_plan(&run).await;
    let round2 = r.judge(&reviewing, &[("system-role", "C-7", false)]).await;
    let reviewing = r.submit(&round2, &["system-role".to_owned()]).await;
    let stopped = r.judge(&reviewing, &[("system-role", "C-7", false)]).await;
    assert_eq!(stopped.status, RunStatus::Stopped);
    assert_eq!(stopped.stop_reason, Some(StopReason::RepeatedFailure));
    assert_eq!(stopped.round, 2, "before the cap of 3");
    assert_eq!(stopped.open_failures[0].part, "system-role");
    assert_eq!(stopped.open_failures[0].criterion, "C-7");
    assert!(stopped
        .report
        .contains("## Result\n\nStopped because the same problem came back"));
}

#[tokio::test]
async fn error_round_cap() {
    let r = Runs::new().await;
    let id = r.complete_role("Cap", &[]).await;
    let mut run = r.build(id).await;
    for (round, criterion) in [(1, "C-1"), (2, "C-2"), (3, "C-7")] {
        let names: Vec<String> = run.redraft.iter().map(|d| d.part.clone()).collect();
        let reviewing = r.submit(&run, &names).await;
        run = r
            .judge(&reviewing, &[("system-role", criterion, false)])
            .await;
        if round < 3 {
            assert_eq!(run.status, RunStatus::Drafting);
        }
        if round == 2 {
            // AB-R-38: a part drafted twice gets its earlier feedback with the new.
            let feedback = &run.redraft[0].feedback;
            assert!(
                feedback[0].starts_with("C-1") && feedback[1].starts_with("C-2"),
                "{feedback:?}"
            );
        }
    }
    assert_eq!(run.stop_reason, Some(StopReason::RoundCap));
    assert_eq!(run.round, 3);
}

#[tokio::test]
async fn error_a_failure_that_needs_a_fact_stops_the_run() {
    let r = Runs::new().await;
    let id = r.complete_role("Fact", &[]).await;
    let run = r.build(id).await;
    let reviewing = r.submit_plan(&run).await;
    let stopped = r.judge(&reviewing, &[("output", "C-12", true)]).await;
    assert_eq!(stopped.stop_reason, Some(StopReason::MissingFact));
}

#[test]
fn the_stop_rules_fire_in_their_listed_order() {
    let v = |round, part: &str, criterion: &str, pass, needs_fact| StoredVerdict {
        round,
        verdict: PartVerdict {
            part: part.to_owned(),
            criterion: criterion.to_owned(),
            pass,
            feedback: String::new(),
        },
        needs_fact,
    };
    let none = BTreeSet::new();
    let redrafted = BTreeSet::from(["a".to_owned()]);
    let cases = [
        (
            vec![v(1, "a", "C-1", true, false)],
            1,
            3,
            RoundOutcome::Passed,
        ),
        (
            vec![v(1, "a", "C-1", false, false)],
            1,
            1,
            RoundOutcome::Stopped(StopReason::RoundCap),
        ),
        (
            vec![
                v(1, "a", "C-1", false, false),
                v(2, "a", "C-1", false, true),
            ],
            2,
            3,
            RoundOutcome::Stopped(StopReason::RepeatedFailure),
        ),
        (
            vec![v(1, "a", "C-1", false, true)],
            1,
            3,
            RoundOutcome::Stopped(StopReason::MissingFact),
        ),
        (
            vec![v(1, "a", "C-1", false, false)],
            1,
            3,
            RoundOutcome::NextRound,
        ),
    ];
    for (verdicts, round, cap, expected) in cases {
        assert_eq!(
            rules::after_round(round, cap, &verdicts, &none, &redrafted),
            expected
        );
    }
    let waived = BTreeSet::from([("a".to_owned(), "C-1".to_owned())]);
    assert_eq!(
        rules::after_round(1, 3, &[v(1, "a", "C-1", false, false)], &waived, &redrafted),
        RoundOutcome::Passed
    );
}

// ---- AB-18, AB-19 ----

#[tokio::test]
async fn error_a_verdict_naming_an_unknown_criterion_is_refused() {
    let r = Runs::new().await;
    let id = r.complete_role("Unknown", &[]).await;
    let run = r.build(id).await;
    let reviewing = r.submit_plan(&run).await;
    let refused = r
        .runs
        .submit_verdicts(
            reviewing.id,
            r.reviewer.last(),
            vec![verdict("system-role", "C-99", true, false)],
            Vec::new(),
        )
        .await
        .unwrap_err();
    assert_eq!(
        refused,
        AuthoringError::UnknownCriterion {
            criterion: "C-99".to_owned()
        }
    );
    // No part passes without a verdict: a verdict list missing a part is refused too.
    let refused = r
        .runs
        .submit_verdicts(
            reviewing.id,
            r.reviewer.last(),
            vec![verdict(AGENT, "C-14", true, false)],
            Vec::new(),
        )
        .await
        .unwrap_err();
    assert_eq!(refused.code(), "AUTHR_FIELDS_INVALID");
}

#[tokio::test]
async fn error_a_waiver_for_a_run_that_is_not_settled() {
    let r = Runs::new().await;
    let id = r.complete_role("Waive", &[]).await;
    let run = r.build(id).await;
    let reviewing = r.submit_plan(&run).await;
    assert_eq!(
        r.runs
            .waive(reviewing.id, "system-role", "C-1")
            .await
            .unwrap_err(),
        AuthoringError::RunNotSettled {
            status: "reviewing".to_owned()
        }
    );
    let stopped = r.judge(&reviewing, &[("output", "C-12", true)]).await;
    let passed = r
        .runs
        .waive(stopped.id, "output", "C-12")
        .await
        .expect("waive");
    assert_eq!(passed.status, RunStatus::Passed);
    assert_eq!(passed.waivers.len(), 1);
    assert!(passed
        .report
        .contains("- output: C-12 waived by the person"));
    assert_eq!(
        r.runs
            .accept_proposal(reviewing.id, &[1])
            .await
            .unwrap_err()
            .code(),
        "AUTHR_FIELDS_INVALID",
        "a build has no proposal"
    );
}

#[tokio::test]
async fn error_a_reviewer_that_gives_no_verdict_in_time_stops_the_run() {
    let r = Runs::with(AuthoringLimits::default(), Duration::from_millis(50)).await;
    let id = r.complete_role("Slow reviewer", &[]).await;
    let run = r.build(id).await;
    let reviewing = r.submit_plan(&run).await;
    assert_eq!(reviewing.status, RunStatus::Reviewing);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let stopped = r.runs.view(reviewing.id).await.expect("view");
    assert_eq!(stopped.stop_reason, Some(StopReason::ReviewerUnavailable));
    let late = r
        .runs
        .submit_verdicts(reviewing.id, r.reviewer.last(), Vec::new(), Vec::new())
        .await
        .unwrap_err();
    assert_eq!(late.code(), "AUTHR_RUN_NOT_SETTLED");
}

// ---- AB-20 ----

pub(super) fn source_agent(dir: &std::path::Path) -> std::path::PathBuf {
    let source = dir.join("source-agent");
    let rule = FieldModel
        .scaffold(PartKind::Rule, "Tone", "urn:ordin:acme:rules:tone")
        .expect("scaffold");
    let mut fields = FieldModel.fields_of(&rule);
    fields["text"] = json!("# Tone\nAlways answer politely.\nNever promise a date.\n");
    let rule = FieldModel
        .part_from_fields(PartKind::Rule, &fields)
        .expect("rule");
    PartWriter::new(Arc::new(ordin_format_plugins::FormatPlugins::builtin()))
        .write(
            &source,
            ordin_format_plugins::AgentFormat::Ordin,
            vec![rule],
            Default::default(),
            Vec::new(),
        )
        .expect("write");
    source
}

pub(super) fn snapshot(dir: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    crate::writer::read_folder(dir)
        .expect("read")
        .0
        .into_iter()
        .collect()
}

#[tokio::test]
async fn happy_path_a_fix_keeps_the_source_and_lists_what_it_removed() {
    let r = Runs::new().await;
    let source = source_agent(&r.env.dir.0);
    let before = snapshot(&source);
    let run = r
        .runs
        .start(
            r.env.workspace,
            BuilderOperation::Fix,
            None,
            Some(source.to_string_lossy().into_owned()),
            None,
        )
        .await
        .expect("start");
    assert_eq!(names(&run), vec!["urn:ordin:acme:rules:tone"]);
    let rule = FieldModel
        .scaffold(PartKind::Rule, "Tone", "urn:ordin:acme:rules:tone")
        .expect("scaffold");
    let mut fields = FieldModel.fields_of(&rule);
    fields["text"] = json!("# Tone\nAlways answer politely.\n");
    let reviewing = r
        .runs
        .submit_parts(
            run.id,
            vec![SubmittedPart {
                part: "urn:ordin:acme:rules:tone".to_owned(),
                kind: PartKind::Rule,
                fields,
                elements: Vec::new(),
                feedback: None,
            }],
            Vec::new(),
        )
        .await
        .expect("submit");
    assert_eq!(reviewing.removed.len(), 1);
    assert_eq!(reviewing.removed[0].statement, "Never promise a date.");
    // Without the reviewer's reason the removal fails `preserve:reason`.
    let failed = r
        .runs
        .submit_verdicts(
            reviewing.id,
            r.reviewer.last(),
            vec![
                verdict("urn:ordin:acme:rules:tone", "C-4", true, false),
                verdict(AGENT, "C-14", true, false),
            ],
            Vec::new(),
        )
        .await
        .expect("verdicts");
    assert_eq!(failed.open_failures[0].criterion, "check:preserve:reason");
    assert_eq!(snapshot(&source), before, "the source folder is unchanged");

    // The second round: the whole-agent failure lets the builder resubmit; the reason given,
    // the fix passes.
    assert_eq!(failed.status, RunStatus::Drafting);
    assert_eq!(failed.redraft[0].part, AGENT);
    let rule = FieldModel
        .scaffold(PartKind::Rule, "Tone", "urn:ordin:acme:rules:tone")
        .expect("scaffold");
    let mut fields = FieldModel.fields_of(&rule);
    fields["text"] = json!("# Tone\nAlways answer politely.\n");
    let reviewing = r
        .runs
        .submit_parts(
            failed.id,
            vec![SubmittedPart {
                part: "urn:ordin:acme:rules:tone".to_owned(),
                kind: PartKind::Rule,
                fields,
                elements: Vec::new(),
                feedback: None,
            }],
            Vec::new(),
        )
        .await
        .expect("submit");
    let passed = r
        .runs
        .submit_verdicts(
            reviewing.id,
            r.reviewer.last(),
            vec![
                verdict("urn:ordin:acme:rules:tone", "C-4", true, false),
                verdict(AGENT, "C-14", true, false),
            ],
            vec![RemovedReason {
                statement: "Never promise a date.".to_owned(),
                reason: "The reviewer asked for it: dates are the release manager's call."
                    .to_owned(),
            }],
        )
        .await
        .expect("verdicts");
    assert_eq!(passed.status, RunStatus::Passed);
    assert!(passed
        .report
        .contains("\"Never promise a date.\" from urn:ordin:acme:rules:tone: The reviewer asked"));
    assert_eq!(snapshot(&source), before, "the source folder is unchanged");
}

#[tokio::test]
async fn edge_a_review_judges_the_source_without_changing_it() {
    let r = Runs::new().await;
    let source = source_agent(&r.env.dir.0);
    let before = snapshot(&source);
    let run = r
        .runs
        .start(
            r.env.workspace,
            BuilderOperation::Review,
            None,
            Some(source.to_string_lossy().into_owned()),
            None,
        )
        .await
        .expect("start");
    assert_eq!((run.status, run.round_cap), (RunStatus::Reviewing, 1));
    let done = r
        .judge(&run, &[("urn:ordin:acme:rules:tone", "C-4", false)])
        .await;
    assert_eq!(done.stop_reason, Some(StopReason::RoundCap));
    assert!(std::path::Path::new(&done.folder)
        .join(REPORT_FILE)
        .exists());
    assert_eq!(snapshot(&source), before);
}

#[tokio::test]
async fn error_a_source_in_no_known_layout_is_refused() {
    let r = Runs::new().await;
    let source = r.env.dir.0.join("not-an-agent");
    std::fs::create_dir_all(&source).expect("dir");
    std::fs::write(source.join("notes.bin"), [0u8, 159, 146, 150]).expect("write");
    let refused = r
        .runs
        .start(
            r.env.workspace,
            BuilderOperation::Import,
            None,
            Some(source.to_string_lossy().into_owned()),
            None,
        )
        .await
        .unwrap_err();
    assert_eq!(refused.code(), "AUTHR_FORMAT_NOT_RECOGNISED");
}

// ---- AB-11, AB-22, AB-24 ----

#[tokio::test]
async fn a_cold_review_keeps_findings_left_after_two_rounds_as_open() {
    let r = Runs::new().await;
    let id = r.complete_role("Cold", &[]).await;
    let first = r.runs.cold_review(r.env.workspace, id).await.expect("cold");
    assert_eq!(first.status, RunStatus::Reviewing);
    let again = r.judge(&first, &[(DESCRIPTION, "C-16", false)]).await;
    assert_eq!(again.status, RunStatus::Drafting);
    let second = r.runs.cold_review(r.env.workspace, id).await.expect("cold");
    assert_eq!((second.id, second.round), (first.id, 2));
    let done = r.judge(&second, &[(DESCRIPTION, "C-16", false)]).await;
    assert_eq!(done.status, RunStatus::Stopped);
    let state = r.env.interviews.state(id).await.expect("state");
    assert_eq!(state.open_findings, vec!["Say who it serves."]);
}

#[tokio::test]
async fn the_report_has_the_fixed_headings_in_order_and_a_run_resumes_by_its_record() {
    let r = Runs::new().await;
    let id = r.complete_role("Report", &[]).await;
    let run = r.build(id).await;
    let reviewing = r.submit_plan(&run).await;
    // A new service over the same datastore resumes the run from its recorded status and round.
    let again = r
        .env
        .runs_with(r.reviewer.clone(), AuthoringLimits::default(), LONG)
        .expect("runs");
    let resumed = again.view(reviewing.id).await.expect("view");
    assert_eq!((resumed.status, resumed.round), (RunStatus::Reviewing, 1));
    let headings: Vec<&str> = resumed
        .report
        .lines()
        .filter_map(|l| l.strip_prefix("## "))
        .collect();
    assert_eq!(
        headings,
        vec![
            "Result",
            "Parts",
            "Verdicts",
            "Waivers",
            "Removed content",
            "Unmatched input",
            "Open gaps",
            "Where it is"
        ]
    );
    let summaries = again.runs(r.env.workspace).await.expect("runs");
    assert_eq!(summaries.len(), 1);
    let _: Value = serde_json::to_value(&summaries).expect("json");
}

// spec: ordin-desktop/components/AuthoringService#AB-21a
#[tokio::test]
async fn a_standard_safety_rule_is_a_known_source_not_a_gap() {
    let r = Runs::new().await;
    let id = r.complete_role("Researcher", &[]).await;
    let run = r.build(id).await;
    let mut parts: Vec<SubmittedPart> = run.plan.iter().map(|p| part(p.kind, &p.name)).collect();
    parts[0].elements[0].traces = vec![EvidenceRef("std:untrusted-content".to_owned())];
    parts[1].elements[0].traces = vec![EvidenceRef("std:no-secrets".to_owned())];
    let reviewing = r
        .runs
        .submit_parts(run.id, parts, Vec::new())
        .await
        .expect("submit");
    let package = r.runs.drafts(reviewing.id).await.expect("drafts");
    assert!(package.checks.is_empty(), "{:?}", package.checks);
    let ids: Vec<_> = package
        .standard_rules
        .iter()
        .map(|s| s.id.as_str())
        .collect();
    assert_eq!(ids, vec!["std:untrusted-content", "std:no-secrets"]);
}

#[test]
fn both_catalogues_load_with_unique_ids() {
    let checks = rules::checks();
    let criteria = rules::criteria();
    assert!(checks.len() >= 7);
    assert!(criteria.len() >= 17);
    let ids: BTreeSet<_> = checks.iter().map(|c| &c.id).collect();
    assert_eq!(ids.len(), checks.len());
    let ids: BTreeSet<_> = criteria.iter().map(|c| &c.id).collect();
    assert_eq!(ids.len(), criteria.len());
    assert!(rules::standard_rules().len() >= 2);
    for c in checks.iter().filter(|c| c.rule == "pattern") {
        assert!(regex::Regex::new(c.pattern.as_deref().expect("pattern")).is_ok());
    }
}

// ---- AB-15: the package a build writes ----

/// The built folder's `models/` files, read as the Agent Model reads a tree.
pub(super) fn built_parts(folder: &std::path::Path) -> Vec<ordin_agent_model::ModelPart> {
    let tree = crate::writer::read_folder(folder).expect("folder");
    let files: std::collections::BTreeMap<String, Vec<u8>> = tree
        .0
        .into_iter()
        .filter(|(path, _)| path.starts_with("models/"))
        .collect();
    let reading =
        ordin_agent_model::read_tree(&files, &ordin_agent_model::VocabularySet::default());
    assert!(
        reading.refused.is_empty(),
        "refused: {:?}",
        reading
            .refused
            .iter()
            .map(|(p, e)| (p.as_str(), e.code()))
            .collect::<Vec<_>>()
    );
    reading.parts
}

#[tokio::test]
async fn happy_path_a_built_agent_writes_its_profile_modes_and_tools() {
    let r = Runs::new().await;
    let id = r.complete_role("Release manager", &[]).await;
    let run = r.build(id).await;
    let reviewing = r.submit_plan(&run).await;
    let passed = r.judge(&reviewing, &[]).await;
    assert_eq!(passed.status, RunStatus::Passed);
    let folder = std::path::Path::new(&passed.folder);
    // The working mode and the tool binding each have a file of their own.
    assert!(folder
        .join("models/@local/rules/modes/mode-work.md")
        .exists());
    assert!(folder
        .join("models/@local/tool-bindings/tools.yaml")
        .exists());
    // The profile lists every part a profile can list, by its relation key.
    let profile = std::fs::read_to_string(
        folder.join("models/@local/workspaces/release/workspace-profile.yaml"),
    )
    .expect("the profile is written");
    for expected in [
        "kind: workspace-profile",
        "id: urn:ordin:local:workspaces:release",
        "name: Release manager",
        "systemRole: urn:ordin:local:workspaces:release:system-role",
        "allowedOperatingModes:",
        "defaultMode: urn:ordin:local:rules:modes:mode-work",
        "controlLoop:",
        "defaultRules:",
        "skills:",
        "commands:",
        "contextResources:",
        "toolBindings:",
        "outputContracts:",
        "toolPermissions:",
        "git.commit",
        "git.push",
    ] {
        assert!(
            profile.replace('"', "").contains(expected),
            "{expected} in\n{profile}"
        );
    }
    let parts = built_parts(folder);
    let kinds: BTreeSet<PartKind> = parts.iter().map(|p| p.kind).collect();
    for kind in [
        PartKind::WorkspaceProfile,
        PartKind::SystemRole,
        PartKind::OperatingMode,
        PartKind::ToolBinding,
    ] {
        assert!(kinds.contains(&kind), "{kind:?} read back");
    }
}

#[tokio::test]
async fn happy_path_a_built_agent_passes_the_checker_for_install() {
    let r = Runs::new().await;
    let id = r.complete_role("Release manager", &[]).await;
    let run = r.build(id).await;
    let reviewing = r.submit_plan(&run).await;
    let passed = r.judge(&reviewing, &[]).await;
    assert_eq!(passed.status, RunStatus::Passed);
    let parts = built_parts(std::path::Path::new(&passed.folder));
    let report = super::checker::install_check(parts, "urn:ordin:local:workspaces:release").await;
    assert!(
        matches!(report.verdict, ordin_checker::InstallVerdict::Clean),
        "findings: {:?}",
        report
            .report
            .findings
            .iter()
            .map(|f| (
                f.code.as_str(),
                f.part_identifier.as_deref(),
                f.message_id.as_str(),
                f.detail.as_str()
            ))
            .collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn edge_a_skill_build_writes_no_profile() {
    let r = Runs::new().await;
    let id = r.complete_role("One skill", &[]).await;
    let run = r
        .runs
        .start(
            r.env.workspace,
            BuilderOperation::BuildSkill,
            Some(id),
            None,
            None,
        )
        .await
        .expect("start");
    let reviewing = r.submit_plan(&run).await;
    let kinds: Vec<PartKind> = built_parts(std::path::Path::new(&reviewing.folder))
        .iter()
        .map(|p| p.kind)
        .collect();
    assert_eq!(kinds, vec![PartKind::Skill]);
}

// AB-15a: the builder cannot change the loop strategy; fixed code writes the run's.
// spec: ordin-desktop/components/AuthoringService#AB-15a
#[tokio::test]
async fn edge_the_builder_cannot_change_the_loop_strategy() {
    let r = Runs::new().await;
    let id = r.complete_role("Steady", &[]).await;
    let run = r.build(id).await;
    assert_eq!(run.strategy, Some(LoopStrategy::SinglePass));
    let parts: Vec<SubmittedPart> = run
        .plan
        .iter()
        .map(|p| {
            let mut part = part(p.kind, &p.name);
            if p.kind == PartKind::ControlLoop {
                part.fields["spec"]["strategy"] = json!("goal-evaluated");
            }
            part
        })
        .collect();
    let reviewing = r
        .runs
        .submit_parts(run.id, parts, Vec::new())
        .await
        .expect("submit");
    let text = std::fs::read_to_string(
        std::path::Path::new(&reviewing.folder)
            .join("models/@local/rules/control-loops/control-loop-control-loop.md"),
    )
    .expect("the control loop");
    assert!(text.contains("strategy: reactive"), "{text}");
    assert!(text.contains("trigger: human-pulled"), "{text}");
}

// AB-15b: what a built agent may never run, by its authority.
// spec: ordin-desktop/components/AuthoringService#AB-15b
#[test]
fn a_built_agent_never_pushes_and_commits_only_when_it_changes_systems() {
    use crate::profile::prohibited;
    assert_eq!(
        prohibited(Authority::RoutesOnly),
        vec!["git.commit", "git.push", "git.tag", "git.merge"]
    );
    assert_eq!(
        prohibited(Authority::ChangesSystems),
        vec!["git.push", "git.tag", "git.merge"]
    );
}

// spec: ordin-desktop/components/AuthoringService#AB-PF-4
#[tokio::test]
async fn a_failing_check_reads_the_workspace_vocabulary_and_gives_its_reason() {
    let r = Runs::new().await;
    let id = r.complete_role("Probe", &[]).await;
    let run = r.build(id).await;
    let mut parts: Vec<SubmittedPart> = run.plan.iter().map(|p| part(p.kind, &p.name)).collect();
    parts[0].fields["metadata"]["name"] = json!("check-me");
    let reviewing = r
        .runs
        .submit_parts(run.id, parts, Vec::new())
        .await
        .expect("submit");
    let package = r.runs.drafts(reviewing.id).await.expect("drafts");
    let probe = package
        .checks
        .iter()
        .find(|c| c.criterion == "check:probe")
        .expect("the probe fails");
    // The written folder's vocabulary: the category, audience-role and loop-strategy axes its
    // parts cite.
    assert_eq!(probe.feedback, "checked with 3 vocabulary parts");
}

// spec: ordin-desktop/components/AuthoringService#AB-PF-5
#[tokio::test]
async fn error_a_first_build_round_with_some_parts_is_refused_and_spends_no_round() {
    let r = Runs::new().await;
    let id = r.complete_role("Partial", &[]).await;
    let run = r.build(id).await;
    let first = &run.plan[0];
    let refused = r
        .runs
        .submit_parts(run.id, vec![part(first.kind, &first.name)], Vec::new())
        .await
        .unwrap_err();
    let AuthoringError::FieldsInvalidAt { at, reason } = &refused else {
        panic!("{refused:?}");
    };
    assert_eq!(at, "parts");
    assert!(reason.contains(&run.plan[1].name), "{reason}");
    let after = r.runs.view(run.id).await.unwrap();
    assert_eq!((after.round, after.status), (run.round, run.status));
}

// ---- AB-MY-1 to AB-MY-3 ----

impl Runs {
    /// A build run of a complete role description, judged until it passes.
    async fn passed_build(&self) -> BuilderRunView {
        let id = self.complete_role("Researcher", &[]).await;
        let run = self.build(id).await;
        let reviewing = self.submit_plan(&run).await;
        let passed = self.judge(&reviewing, &[]).await;
        assert_eq!(passed.status, RunStatus::Passed);
        passed
    }
}

// Scenario: Happy path — add to my agents
// spec: ordin-desktop/components/AuthoringService#AB-MY-1
#[tokio::test]
async fn happy_path_add_to_my_agents() {
    let r = Runs::new().await;
    let passed = r.passed_build().await;
    let added = r
        .runs
        .add_to_my_agents(passed.id, r.env.workspace)
        .await
        .expect("added");
    assert!(added.instance.is_some());
    let folders = r.env.my_agents.added.lock().unwrap().clone();
    assert_eq!(folders, vec![std::path::PathBuf::from(&passed.folder)]);
    let installed = r.env.my_agents.installed.lock().unwrap().clone();
    assert_eq!(installed, vec![(r.env.workspace, added.agent)]);
}

// spec: ordin-desktop/components/AuthoringService#AB-MY-1
#[tokio::test]
async fn edge_an_add_the_person_finishes_on_the_agents_page() {
    let r = Runs::new().await;
    let passed = r.passed_build().await;
    *r.env.my_agents.answer.lock().unwrap() = super::MyAgentsAnswer::FinishOnPage;
    let added = r
        .runs
        .add_to_my_agents(passed.id, r.env.workspace)
        .await
        .expect("added");
    assert_eq!(added.instance, None);
}

// Scenario: Error — the run has not passed
// spec: ordin-desktop/components/AuthoringService#AB-MY-1
#[tokio::test]
async fn error_add_to_my_agents_before_the_run_passed() {
    let r = Runs::new().await;
    let id = r.complete_role("Researcher", &[]).await;
    let run = r.build(id).await;
    assert_eq!(run.status, RunStatus::Drafting);
    let error = r
        .runs
        .add_to_my_agents(run.id, r.env.workspace)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "AUTHR_RUN_NOT_SETTLED");
    assert!(
        r.env.my_agents.added.lock().unwrap().is_empty(),
        "nothing is written"
    );
}

// spec: ordin-desktop/components/AuthoringService#AB-MY-1
#[tokio::test]
async fn error_add_to_my_agents_from_another_workspace() {
    let r = Runs::new().await;
    let passed = r.passed_build().await;
    let error = r
        .runs
        .add_to_my_agents(passed.id, ordin_types::WorkspaceId::new())
        .await
        .unwrap_err();
    assert_eq!(error.code(), "AUTHR_RUN_NOT_SETTLED");
    assert!(r.env.my_agents.added.lock().unwrap().is_empty());
}

// spec: ordin-desktop/components/AuthoringService#AB-MY-1
#[tokio::test]
async fn error_the_catalogue_refuses_the_agent() {
    let r = Runs::new().await;
    let passed = r.passed_build().await;
    *r.env.my_agents.answer.lock().unwrap() = super::MyAgentsAnswer::Refused;
    let error = r
        .runs
        .add_to_my_agents(passed.id, r.env.workspace)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "AUTHR_FIELDS_INVALID");
    assert!(r.env.my_agents.installed.lock().unwrap().is_empty());
}

// spec: ordin-desktop/components/AuthoringService#AB-MY-1
#[tokio::test]
async fn error_writing_my_agents_fails() {
    let r = Runs::new().await;
    let passed = r.passed_build().await;
    *r.env.my_agents.answer.lock().unwrap() = super::MyAgentsAnswer::WriteFailed;
    let error = r
        .runs
        .add_to_my_agents(passed.id, r.env.workspace)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "AUTHR_STORE_FAILED");
}

// Scenario: Error — an older passed run of the interview is not added
// spec: ordin-desktop/components/AuthoringService#AB-MY-5
#[tokio::test]
async fn error_an_older_passed_run_is_refused_naming_the_newer() {
    let r = Runs::new().await;
    let id = r.complete_role("Researcher", &[]).await;
    let first = r.build(id).await;
    let first = r.submit_plan(&first).await;
    let old = r.judge(&first, &[]).await;
    assert_eq!(old.status, RunStatus::Passed);
    tokio::time::sleep(Duration::from_millis(20)).await;
    let second = r.build(id).await;
    let second = r.submit_plan(&second).await;
    let new = r.judge(&second, &[]).await;
    assert_eq!(new.status, RunStatus::Passed);
    let error = r
        .runs
        .add_to_my_agents(old.id, r.env.workspace)
        .await
        .unwrap_err();
    let short: String = new.id.0.to_string().chars().take(8).collect();
    assert_eq!(
        error,
        AuthoringError::FieldsInvalidAt {
            at: "run".to_owned(),
            reason: short
        }
    );
    assert!(r.env.my_agents.added.lock().unwrap().is_empty());
    // The newest one is added.
    r.runs
        .add_to_my_agents(new.id, r.env.workspace)
        .await
        .expect("the newest is added");
}

// spec: ordin-desktop/components/AuthoringService#AB-MY-3
#[tokio::test]
async fn a_passed_builds_report_says_where_to_add_it() {
    let r = Runs::new().await;
    let passed = r.passed_build().await;
    assert!(
        passed
            .report
            .ends_with("Add it with **Add to my agents** on the run's screen.\n"),
        "{}",
        passed.report
    );
    let on_disk =
        std::fs::read_to_string(std::path::Path::new(&passed.folder).join(REPORT_FILE)).unwrap();
    assert!(on_disk.contains("**Add to my agents**"));
    let id = r.complete_role("Second", &[]).await;
    let drafting = r.build(id).await;
    assert!(!drafting.report.contains("Add to my agents"));
}

// ---- AB-SF-1 ----

// Scenario: Show a run's folder
// spec: ordin-desktop/components/AuthoringService#AB-SF-1
#[tokio::test]
async fn happy_path_a_runs_folder_is_under_the_results_folder() {
    let r = Runs::new().await;
    let passed = r.passed_build().await;
    let folder = r
        .runs
        .run_folder(passed.id, r.env.workspace)
        .await
        .expect("the folder");
    assert_eq!(folder, std::path::PathBuf::from(&passed.folder));
    assert!(folder.ends_with(std::path::Path::new("agent-builder").join(passed.id.to_string())));
}

// spec: ordin-desktop/components/AuthoringService#AB-SF-1
#[tokio::test]
async fn error_a_runs_folder_not_on_disk_is_refused_and_not_created() {
    let r = Runs::new().await;
    let passed = r.passed_build().await;
    std::fs::remove_dir_all(&passed.folder).unwrap();
    let error = r
        .runs
        .run_folder(passed.id, r.env.workspace)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "AUTHR_FIELDS_INVALID");
    assert!(
        !std::path::Path::new(&passed.folder).exists(),
        "never created"
    );
    let other = r
        .runs
        .run_folder(passed.id, ordin_types::WorkspaceId::new())
        .await
        .unwrap_err();
    assert_eq!(other.code(), "AUTHR_FIELDS_INVALID");
}

// ---- AB-13b ----

// Scenario: A passed run's id is the source of a review
// spec: ordin-desktop/components/AuthoringService#AB-13b
#[tokio::test]
async fn happy_path_a_passed_runs_id_stands_for_its_folder() {
    let r = Runs::new().await;
    let passed = r.passed_build().await;
    let review = r
        .runs
        .start(
            r.env.workspace,
            BuilderOperation::Review,
            None,
            Some(passed.id.to_string()),
            None,
        )
        .await
        .expect("the passed run's folder is read");
    assert_eq!(review.source.as_deref(), Some(passed.folder.as_str()));
}

// spec: ordin-desktop/components/AuthoringService#AB-13b
#[tokio::test]
async fn error_a_run_id_that_has_not_passed_or_is_unknown_is_refused() {
    let r = Runs::new().await;
    let id = r.complete_role("Researcher", &[]).await;
    let drafting = r.build(id).await;
    for source in [drafting.id.to_string(), BuilderRunId::new().to_string()] {
        let error = r
            .runs
            .start(
                r.env.workspace,
                BuilderOperation::Fix,
                None,
                Some(source),
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code(), "AUTHR_FIELDS_INVALID");
        assert!(
            matches!(&error, AuthoringError::FieldsInvalidAt { at, .. } if at == "source"),
            "{error:?}"
        );
    }
}

// ---- AB-13e ----

// spec: ordin-desktop/components/AuthoringService#AB-13e
#[tokio::test]
async fn happy_path_a_short_run_id_names_the_passed_run() {
    let r = Runs::new().await;
    let passed = r.passed_build().await;
    let short = passed.id.to_string()[..13].to_uppercase();
    let review = r
        .runs
        .start(
            r.env.workspace,
            BuilderOperation::Review,
            None,
            Some(short),
            None,
        )
        .await
        .expect("the short id names the passed run");
    assert_eq!(review.source.as_deref(), Some(passed.folder.as_str()));
}

// spec: ordin-desktop/components/AuthoringService#AB-13e
#[tokio::test]
async fn error_a_short_run_id_matching_several_runs_lists_them() {
    let r = Runs::new().await;
    let id = r.complete_role("Researcher", &[]).await;
    let first = r.build(id).await.id.to_string();
    let second = r.build(id).await.id.to_string();
    let common: String = first
        .chars()
        .zip(second.chars())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a)
        .collect();
    assert!(
        common.len() >= 8,
        "runs made together share a prefix: {common}"
    );
    let error = r
        .runs
        .start(
            r.env.workspace,
            BuilderOperation::Fix,
            None,
            Some(common),
            None,
        )
        .await
        .unwrap_err();
    match &error {
        AuthoringError::FieldsInvalidAt { at, reason } => {
            assert_eq!(at, "source");
            assert!(
                reason.contains(&first) && reason.contains(&second),
                "{reason}"
            );
        }
        other => panic!("{other:?}"),
    }
}

// spec: ordin-desktop/components/AuthoringService#AB-13e
#[tokio::test]
async fn error_a_short_run_id_matching_no_run_is_refused_as_before() {
    let r = Runs::new().await;
    let _ = r.passed_build().await;
    assert_eq!(
        r.runs
            .run_by_prefix(r.env.workspace, "ffffffff", "run")
            .await
            .expect("lookup"),
        None
    );
    let error = r
        .runs
        .start(
            r.env.workspace,
            BuilderOperation::Fix,
            None,
            Some("ffffffff".to_owned()),
            None,
        )
        .await
        .unwrap_err();
    assert_eq!(error.code(), "AUTHR_FIELDS_INVALID");
}

// ---- AB-LS-2 ----

// spec: ordin-desktop/components/AuthoringService#AB-LS-2
#[tokio::test]
async fn recent_runs_lists_finished_runs_with_their_status() {
    let r = Runs::new().await;
    let passed = r.passed_build().await;
    let id = r.complete_role("Planner", &[]).await;
    let open = r.build(id).await;
    let recent = r
        .runs
        .recent_runs(r.env.workspace, 10)
        .await
        .expect("recent");
    assert_eq!(recent.len(), 1);
    assert_eq!(recent[0]["run"], serde_json::json!(passed.id.to_string()));
    assert_eq!(recent[0]["status"], serde_json::json!("passed"));
    assert!(recent
        .iter()
        .all(|v| v["run"] != serde_json::json!(open.id.to_string())));
    assert!(r
        .runs
        .recent_runs(r.env.workspace, 0)
        .await
        .expect("none")
        .is_empty());
}

// ---- AB-13c ----

/// Every part in `folder`, by identifier, as the format reads it.
fn parts_in(r: &Runs, folder: &str) -> std::collections::BTreeMap<String, (PartKind, Value)> {
    r.runs
        .read_source(std::path::Path::new(folder))
        .expect("readable")
        .parts
        .iter()
        .map(|p| {
            (
                p.manifest.metadata.id.clone(),
                (p.kind, FieldModel.fields_of(p)),
            )
        })
        .collect()
}

// Scenario: Fix a passed run with no file access — add two metadata keys to the system role and
// change nothing else.
// spec: ordin-desktop/components/AuthoringService#AB-13c
#[tokio::test]
async fn happy_path_a_fix_from_a_passed_run_changes_only_what_it_sends() {
    let r = Runs::new().await;
    let passed = r.passed_build().await;
    let before = parts_in(&r, &passed.folder);
    let fix = r
        .runs
        .start(
            r.env.workspace,
            BuilderOperation::Fix,
            None,
            Some(passed.id.to_string()),
            Some("Add two metadata keys to the system role; change nothing else.".to_owned()),
        )
        .await
        .expect("start");
    // Ordin hands the builder every planned part as it stands.
    let names: Vec<&str> = fix.current.iter().map(|p| p.part.as_str()).collect();
    let planned: Vec<&str> = fix.plan.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, planned);
    for part in &fix.current {
        assert_eq!(part.fields, before[&part.part].1, "{}", part.part);
    }
    let mut role = fix
        .current
        .iter()
        .find(|p| p.kind == PartKind::SystemRole)
        .expect("a system role")
        .clone();
    role.fields["metadata"]["team"] = json!("research");
    role.fields["metadata"]["tier"] = json!("two");
    let after_submit = r
        .runs
        .submit_parts(fix.id, vec![role.clone()], Vec::new())
        .await
        .expect("only the changed part is sent");
    let after = parts_in(&r, &after_submit.folder);
    assert_eq!(
        after.keys().collect::<Vec<_>>(),
        before.keys().collect::<Vec<_>>(),
        "every part is in the written agent"
    );
    for (name, (kind, fields)) in &before {
        let mut expected = fields.clone();
        if *kind == PartKind::SystemRole {
            expected["metadata"]["team"] = json!("research");
            expected["metadata"]["tier"] = json!("two");
        }
        assert_eq!(after[name].1, expected, "{name}");
    }
}

// spec: ordin-desktop/components/AuthoringService#AB-15d
#[tokio::test]
async fn a_fix_that_gives_the_role_web_access_gives_it_to_the_profile() {
    let r = Runs::new().await;
    let passed = r.passed_build().await;
    let fix = r
        .runs
        .start(
            r.env.workspace,
            BuilderOperation::Fix,
            None,
            Some(passed.id.to_string()),
            Some("Add web search and web reading.".to_owned()),
        )
        .await
        .expect("start");
    let mut role = fix
        .current
        .iter()
        .find(|p| p.kind == PartKind::SystemRole)
        .expect("a system role")
        .clone();
    role.fields["metadata"]["webSearch"] = json!(true);
    role.fields["metadata"]["webReading"] = json!(true);
    let done = r
        .runs
        .submit_parts(fix.id, vec![role], Vec::new())
        .await
        .expect("submitted");
    let after = parts_in(&r, &done.folder);
    let (_, profile) = after
        .values()
        .find(|(kind, _)| *kind == PartKind::WorkspaceProfile)
        .expect("a profile");
    assert_eq!(profile["spec"]["webSearch"], json!(true));
    assert_eq!(profile["spec"]["webReading"], json!(true));
}

// Scenario: a fix that sends only the system role is reviewed as the whole agent.
// spec: ordin-desktop/components/AuthoringService#AB-13f
#[tokio::test]
async fn a_fix_sending_only_the_role_is_reviewed_with_every_part() {
    let r = Runs::new().await;
    let passed = r.passed_build().await;
    let fix = r
        .runs
        .start(
            r.env.workspace,
            BuilderOperation::Fix,
            None,
            Some(passed.id.to_string()),
            Some("Tighten the system role.".to_owned()),
        )
        .await
        .expect("start");
    let role = fix
        .current
        .iter()
        .find(|p| p.kind == PartKind::SystemRole)
        .expect("a system role")
        .clone();
    r.runs
        .submit_parts(fix.id, vec![role.clone()], Vec::new())
        .await
        .expect("submitted");
    let package = r.runs.drafts(fix.id).await.expect("drafts");
    let mut names: Vec<&str> = package.parts.iter().map(|p| p.part.as_str()).collect();
    names.sort_unstable();
    let mut planned: Vec<&str> = fix.plan.iter().map(|p| p.name.as_str()).collect();
    planned.sort_unstable();
    assert_eq!(names, planned, "every part is there to judge");
    let mut expected: Vec<&str> = planned.into_iter().filter(|n| *n != role.part).collect();
    expected.sort_unstable();
    let mut carried: Vec<&str> = package.carried.iter().map(String::as_str).collect();
    carried.sort_unstable();
    assert_eq!(carried, expected, "the parts not sent are marked carried");
    assert!(!package
        .needs_verdicts
        .iter()
        .any(|p| package.carried.contains(p)));
    // The role's references to carried rules resolve: no check fails.
    assert!(package.checks.is_empty(), "{:?}", package.checks);
    // A verdict on a carried part is taken, not refused.
    let carried_part = package.carried[0].clone();
    let mut verdicts: Vec<_> = package
        .needs_verdicts
        .iter()
        .map(|p| verdict(p, if p == AGENT { "C-14" } else { "C-1" }, true, false))
        .collect();
    verdicts.push(verdict(&carried_part, "C-1", true, false));
    r.runs
        .submit_verdicts(fix.id, r.reviewer.last(), verdicts, Vec::new())
        .await
        .expect("verdicts on carried parts are taken");
}

// ---- AB-15e, AB-16a, AB-MY-4: a run that passes installs ----

/// The written folder's parts, as *My agents* reads them.
fn written(folder: &str) -> Vec<ordin_agent_model::ModelPart> {
    built_parts(std::path::Path::new(folder))
}

fn failing_codes(parts: &[ordin_agent_model::ModelPart]) -> Vec<String> {
    crate::ingest_check_failures(parts)
        .into_iter()
        .map(|f| f.check)
        .collect()
}

/// The plan's working mode and the last segment of its identifier.
fn a_mode(view: &BuilderRunView) -> (String, String) {
    let planned = view
        .plan
        .iter()
        .find(|p| p.kind == PartKind::OperatingMode)
        .expect("a working mode");
    let id = part(planned.kind, &planned.name).fields["metadata"]["id"]
        .as_str()
        .expect("an id")
        .to_owned();
    let short = id.rsplit(':').next().expect("a segment").to_owned();
    (id, short)
}

// The failure of 2026-12-17: a loop with strategy `reactive` that names its mode `work`. Fixed code
// writes the loop-strategy vocabulary with it and the mode's identifier in the loop, so the folder
// reads as *My agents* reads it with neither finding.
// spec: ordin-desktop/components/AuthoringService#AB-15e
// spec: ordin-desktop/components/AuthoringService#AB-MY-4
#[tokio::test]
async fn a_reactive_loop_naming_its_mode_by_name_installs_cleanly() {
    let r = Runs::new().await;
    let id = r.complete_role("Deep research", &[]).await;
    let run = r.build(id).await;
    assert_eq!(run.strategy, Some(LoopStrategy::SinglePass));
    let (mode_id, short) = a_mode(&run);
    let parts: Vec<SubmittedPart> = run
        .plan
        .iter()
        .map(|p| {
            let mut part = part(p.kind, &p.name);
            if p.kind == PartKind::ControlLoop {
                part.fields["spec"]["modes"] = json!([short.to_uppercase()]);
            }
            part
        })
        .collect();
    let reviewing = r
        .runs
        .submit_parts(run.id, parts, Vec::new())
        .await
        .expect("submit");
    let parts = written(&reviewing.folder);
    let control = parts
        .iter()
        .find(|p| p.kind == PartKind::ControlLoop)
        .expect("a control loop");
    let spec = control
        .manifest
        .control_loop()
        .expect("reads")
        .expect("a loop");
    assert_eq!(spec.strategy, "reactive");
    assert_eq!(spec.modes, vec![mode_id]);
    assert!(parts.iter().any(|p| p.kind == PartKind::Vocabulary
        && p.manifest.metadata.id == "urn:ordin:default:vocabulary:loop-strategy"));
    let codes = failing_codes(&parts);
    assert!(
        !codes
            .iter()
            .any(|c| c == "sync_unknown_loop_strategy" || c == "sync_control_loop_mode_escape"),
        "{codes:?}"
    );

    // A fix that sends the loop back with the mode by name is corrected the same way.
    let passed = r.judge(&reviewing, &[]).await;
    assert_eq!(passed.status, RunStatus::Passed);
    let fix = r
        .runs
        .start(
            r.env.workspace,
            BuilderOperation::Fix,
            None,
            Some(passed.id.to_string()),
            Some("Name the loop's mode.".to_owned()),
        )
        .await
        .expect("start");
    let mut control = fix
        .current
        .iter()
        .find(|p| p.kind == PartKind::ControlLoop)
        .expect("a control loop")
        .clone();
    control.fields["spec"]["modes"] = json!([short]);
    let done = r
        .runs
        .submit_parts(fix.id, vec![control], Vec::new())
        .await
        .expect("submitted");
    let parts = written(&done.folder);
    let spec = parts
        .iter()
        .find(|p| p.kind == PartKind::ControlLoop)
        .expect("a control loop")
        .manifest
        .control_loop()
        .expect("reads")
        .expect("a loop");
    assert_eq!(spec.modes, vec![a_mode(&run).0]);
    let codes = failing_codes(&parts);
    assert!(
        !codes
            .iter()
            .any(|c| c == "sync_unknown_loop_strategy" || c == "sync_control_loop_mode_escape"),
        "{codes:?}"
    );
}

// Parity: the run's checks are the install's. A loop that enters a mode the profile does not allow
// fails the run's checks, so the run cannot pass and then be refused by *My agents*.
// spec: ordin-desktop/components/AuthoringService#AB-16a
#[tokio::test]
async fn a_run_whose_parts_would_fail_the_installs_checks_does_not_pass() {
    let env = super::Env::new().await;
    let runs = env.runs_with_ingest_checks();
    let r = Runs {
        env,
        reviewer: Arc::new(Reviewer::default()),
        runs,
    };
    let id = r.complete_role("Escaping loop", &[]).await;
    let run = r.build(id).await;
    let parts: Vec<SubmittedPart> = run
        .plan
        .iter()
        .map(|p| {
            let mut part = part(p.kind, &p.name);
            if p.kind == PartKind::ControlLoop {
                part.fields["spec"]["modes"] = json!(["urn:ordin:local:modes:elsewhere"]);
            }
            part
        })
        .collect();
    let reviewing = r
        .runs
        .submit_parts(run.id, parts, Vec::new())
        .await
        .expect("submit");
    let package = r.runs.drafts(reviewing.id).await.expect("drafts");
    assert!(
        package
            .checks
            .iter()
            .any(|c| c.criterion == "check:sync_control_loop_mode_escape"),
        "{:?}",
        package
            .checks
            .iter()
            .map(|c| &c.criterion)
            .collect::<Vec<_>>()
    );
    let judged = r.judge(&reviewing, &[]).await;
    assert_ne!(judged.status, RunStatus::Passed);
}

// ---- AB-13g ----

impl Runs {
    /// A fix started from `source` with `description`, its system role sent unchanged and passed.
    async fn passed_fix(
        &self,
        description: Option<DescriptionId>,
        source: String,
    ) -> BuilderRunView {
        let fix = self
            .runs
            .start(
                self.env.workspace,
                BuilderOperation::Fix,
                description,
                Some(source),
                Some("Tighten the role.".to_owned()),
            )
            .await
            .expect("start");
        let role = fix
            .current
            .iter()
            .find(|p| p.kind == PartKind::SystemRole)
            .expect("a system role")
            .clone();
        let sent = self
            .runs
            .submit_parts(fix.id, vec![role], Vec::new())
            .await
            .expect("submit");
        let passed = self.judge(&sent, &[]).await;
        assert_eq!(passed.status, RunStatus::Passed);
        passed
    }
}

// spec: ordin-desktop/components/AuthoringService#AB-13g
#[tokio::test]
async fn a_fix_from_a_run_id_belongs_to_the_runs_interview() {
    let r = Runs::new().await;
    let passed = r.passed_build().await;
    assert!(passed.description.is_some());
    let short = passed.id.to_string()[..13].to_owned();
    for source in [passed.id.to_string(), short] {
        let fix = r
            .runs
            .start(
                r.env.workspace,
                BuilderOperation::Fix,
                None,
                Some(source),
                Some("Tighten the role.".to_owned()),
            )
            .await
            .expect("start");
        assert_eq!(fix.description, passed.description);
    }
}

// spec: ordin-desktop/components/AuthoringService#AB-13g
#[tokio::test]
async fn a_fix_from_a_runs_folder_belongs_to_the_runs_interview() {
    let r = Runs::new().await;
    let passed = r.passed_build().await;
    let fix = r
        .runs
        .start(
            r.env.workspace,
            BuilderOperation::Fix,
            None,
            Some(passed.folder.clone()),
            Some("Tighten the role.".to_owned()),
        )
        .await
        .expect("start");
    assert_eq!(fix.description, passed.description);
    // A folder that is not a run's has no interview.
    let source = source_agent(&r.env.dir.0);
    let other = r
        .runs
        .start(
            r.env.workspace,
            BuilderOperation::Fix,
            None,
            Some(source.to_string_lossy().into_owned()),
            None,
        )
        .await
        .expect("start");
    assert_eq!(other.description, None);
}

// spec: ordin-desktop/components/AuthoringService#AB-13g
#[tokio::test]
async fn a_description_given_with_the_fix_wins() {
    let r = Runs::new().await;
    let passed = r.passed_build().await;
    let other = r.complete_role("Planner", &[]).await;
    let fix = r
        .runs
        .start(
            r.env.workspace,
            BuilderOperation::Fix,
            Some(other),
            Some(passed.id.to_string()),
            Some("Tighten the role.".to_owned()),
        )
        .await
        .expect("start");
    assert_eq!(fix.description, Some(other));
}

// spec: ordin-desktop/components/AuthoringService#AB-13g
// spec: ordin-desktop/components/AuthoringService#AB-MY-5
#[tokio::test]
async fn an_older_fix_with_no_interview_is_compared_within_its_sources_interview() {
    let r = Runs::new().await;
    let passed = r.passed_build().await;
    let old = r.passed_fix(None, passed.folder.clone()).await;
    // A fix stored before AB-13g, with no interview.
    sqlx::query("UPDATE builder_runs SET description_id = NULL WHERE id = ?")
        .bind(old.id.to_string())
        .execute(r.env.store.sqlite().expect("sqlite"))
        .await
        .expect("clear");
    tokio::time::sleep(Duration::from_millis(20)).await;
    let new = r.passed_fix(None, passed.id.to_string()).await;
    assert_eq!(new.description, passed.description);
    let error = r
        .runs
        .add_to_my_agents(old.id, r.env.workspace)
        .await
        .unwrap_err();
    let short: String = new.id.0.to_string().chars().take(8).collect();
    assert_eq!(
        error,
        AuthoringError::FieldsInvalidAt {
            at: "run".to_owned(),
            reason: short
        }
    );
    assert!(r.env.my_agents.added.lock().unwrap().is_empty());
}

// The failure of 2026-12-17: the passed Deep Research run, every part a draft, was refused by
// *My agents* with BROKEN_BORROWED_REFERENCE. Its folder, read as `add_local_agent` reads it, has
// no install-parity failure, and making only the profile not a draft is caught here first.
// spec: ordin-desktop/components/AuthoringService#AB-MY-6
#[test]
fn the_deep_research_run_passes_the_install_parity_check() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/builder/deep-research");
    let parts = built_parts(&root);
    assert_eq!(
        parts
            .iter()
            .filter(|p| p.kind == PartKind::WorkspaceProfile)
            .count(),
        1
    );
    let codes = failing_codes(&parts);
    assert!(codes.is_empty(), "{codes:?}");

    let dir = std::env::temp_dir().join(format!("ordin-ab-my-6-{}", uuid::Uuid::now_v7()));
    for entry in walkdir_files(&root) {
        let relative = entry.strip_prefix(&root).expect("inside");
        let target = dir.join(relative);
        std::fs::create_dir_all(target.parent().expect("parent")).expect("folder");
        let mut bytes = std::fs::read(&entry).expect("file");
        if relative.ends_with("workspace-profile.yaml") {
            bytes = String::from_utf8(bytes)
                .expect("text")
                .replace("  status: draft\n", "")
                .into_bytes();
        }
        std::fs::write(target, bytes).expect("write");
    }
    let codes = failing_codes(&built_parts(&dir));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        codes.iter().any(|c| c == "sync_reference_to_draft"),
        "{codes:?}"
    );
}

// AB-MY-7: the copy *My agents* commits states every part approved; approved parts naming
// approved parts of the same folder pass the install-parity check as the drafts do.
// spec: ordin-desktop/components/AuthoringService#AB-MY-7
#[test]
fn the_approved_copy_of_the_deep_research_run_passes_the_install_parity_check() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/builder/deep-research");
    let dir = std::env::temp_dir().join(format!("ordin-ab-my-7-{}", uuid::Uuid::now_v7()));
    for entry in walkdir_files(&root) {
        let relative = entry.strip_prefix(&root).expect("inside");
        let target = dir.join(relative);
        std::fs::create_dir_all(target.parent().expect("parent")).expect("folder");
        let text = String::from_utf8(std::fs::read(&entry).expect("file")).expect("text");
        std::fs::write(
            target,
            text.replace("  status: draft\n", "  status: approved\n"),
        )
        .expect("write");
    }
    let parts = built_parts(&dir);
    let codes = failing_codes(&parts);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!parts.is_empty());
    assert!(codes.is_empty(), "{codes:?}");
}

fn walkdir_files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).expect("folder") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            out.extend(walkdir_files(&path));
        } else {
            out.push(path);
        }
    }
    out
}

// ---- AB-13h ----

// Scenario: AB-13h a fix named by the agent's interview title starts from its latest passed run
// spec: ordin-desktop/components/AuthoringService#AB-13h
#[tokio::test]
async fn a_fix_named_by_the_agents_title_starts_from_its_latest_passed_run() {
    let r = Runs::new().await;
    let first = r.passed_build().await;
    let latest = r.passed_fix(None, first.id.to_string()).await;
    let description = first.description.expect("an interview");
    for source in [
        "researcher agent".to_owned(),
        "RESEARCHER".to_owned(),
        description.to_string(),
    ] {
        let fix = r
            .runs
            .start(
                r.env.workspace,
                BuilderOperation::Fix,
                None,
                Some(source),
                Some("Tighten the role.".to_owned()),
            )
            .await
            .expect("start");
        assert_eq!(fix.description, Some(description));
        assert_eq!(fix.source.as_deref(), Some(latest.folder.as_str()));
    }
}

// spec: ordin-desktop/components/AuthoringService#AB-13h
#[tokio::test]
async fn an_interview_with_no_passed_run_is_refused_by_name() {
    let r = Runs::new().await;
    r.complete_role("Planner", &[]).await;
    let err = r
        .runs
        .start(
            r.env.workspace,
            BuilderOperation::Fix,
            None,
            Some("Planner".to_owned()),
            None,
        )
        .await
        .expect_err("refused");
    assert!(format!("{err:?}").contains("Planner has no passed run yet"));
}
