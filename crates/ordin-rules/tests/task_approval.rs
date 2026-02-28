//! Approve for this task and read-only commands (RulesEngine.md RE-TA-1 to RE-TA-6, RE-RO-1 to
//! RE-RO-3), with the real Approval Service and Journal.

mod support;

use ordin_approval::{ApprovedFor, PressOrigin};
use ordin_rules::{CallContext, RulesOutcome};
use ordin_types::domain::agents::Authority;
use ordin_types::wire::approval::{ApprovalPress, PressDecision};
use ordin_types::wire::rules::{ToolCall, ToolOrigin, Verdict};
use ordin_types::{ApprovalId, RunId};
use serde_json::json;
use support::{fixture, rule_set, running, start, Fixture, Running};

use ordin_rules::ProgramKind;

async fn press(f: &Fixture, approval: ApprovalId, decision: PressDecision) {
    let record = f.approvals.get(approval).await.expect("the approval");
    f.approvals
        .decide(
            ApprovalPress {
                card_ref: record.card.buttons.approve.clone(),
                decision,
            },
            PressOrigin::LocalScreen,
        )
        .await
        .expect("the press is taken");
}

async fn decide(f: &Fixture, call: &ToolCall) -> RulesOutcome {
    f.engine
        .decide_tool_call(call, &CallContext::default())
        .await
}

fn asks(outcome: &RulesOutcome) -> bool {
    matches!(outcome.decision.verdict, Verdict::Ask { .. })
}

fn rule(outcome: &RulesOutcome) -> &str {
    &outcome.decision.rule.rule_id
}

/// Asks for `call`, approves for the task, and lets the asked call run (D.6).
async fn approve_for_task(f: &Fixture, call: &ToolCall) -> ApprovalId {
    let asked = decide(f, call).await;
    assert!(asks(&asked), "the first call asks");
    let approval = asked.approval_id.expect("an approval");
    let card = f.approvals.get(approval).await.unwrap().card;
    assert!(card.for_task, "the card offers Approve for this task");
    press(f, approval, PressDecision::ApproveForTask).await;
    let record = f.approvals.get(approval).await.unwrap();
    assert_eq!(record.approved_for, ApprovedFor::Task);
    let repeated = decide(f, call).await;
    assert_eq!(rule(&repeated), "app.approved_once");
    approval
}

async fn writer(f: &Fixture) -> Running {
    let mut set = rule_set(Authority::SystemChanging, &f.folder("eng-1"));
    set.approval_list = vec!["Write".to_owned(), "Edit".to_owned()];
    running(f, set, None).await
}

fn write(r: &Running, f: &Fixture, name: &str) -> ToolCall {
    let path = f.folder("eng-1").join(name);
    r.call(
        "Write",
        ToolOrigin::BuiltIn,
        json!({"file_path": path.display().to_string(), "content": "x"}),
    )
}

fn bash(r: &Running, command: &str) -> ToolCall {
    r.call("Bash", ToolOrigin::BuiltIn, json!({"command": command}))
}

#[tokio::test]
async fn a_task_approval_covers_the_same_tool_with_other_arguments() {
    let f = fixture(ProgramKind::Desktop).await;
    let r = writer(&f).await;
    approve_for_task(&f, &write(&r, &f, "a.md")).await;
    let next = decide(&f, &write(&r, &f, "b.md")).await;
    assert!(matches!(next.decision.verdict, Verdict::Allow));
    // RE-TA-6: journalled with its rule; the approval id goes to the log line.
    assert_eq!(rule(&next), "app.approved_for_task");
}

#[tokio::test]
async fn not_another_tool() {
    let f = fixture(ProgramKind::Desktop).await;
    let r = writer(&f).await;
    approve_for_task(&f, &write(&r, &f, "a.md")).await;
    let path = f.folder("eng-1").join("a.md");
    let edit = r.call(
        "Edit",
        ToolOrigin::BuiltIn,
        json!({"file_path": path.display().to_string(), "old_string": "x", "new_string": "y"}),
    );
    assert!(asks(&decide(&f, &edit).await));
}

#[tokio::test]
async fn not_another_run_and_gone_when_the_run_ends() {
    let f = fixture(ProgramKind::Desktop).await;
    let r = writer(&f).await;
    approve_for_task(&f, &write(&r, &f, "a.md")).await;
    // A second run of the same agent.
    let other = RunId::new();
    f.engine
        .begin_run(start(other, r.agent, r.workspace))
        .await
        .expect("the run begins");
    let s = Running {
        agent: r.agent,
        run: other,
        workspace: r.workspace,
    };
    assert!(asks(&decide(&f, &write(&s, &f, "b.md")).await));
    f.engine.end_run(r.run).await;
    let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM rules_task_approvals")
        .fetch_one(f.pool())
        .await
        .unwrap();
    assert_eq!(rows, 0, "end_run deletes the run's task approvals");
}

#[tokio::test]
async fn approve_once_is_unchanged() {
    let f = fixture(ProgramKind::Desktop).await;
    let r = writer(&f).await;
    let call = write(&r, &f, "a.md");
    let asked = decide(&f, &call).await;
    press(&f, asked.approval_id.unwrap(), PressDecision::Approve).await;
    assert_eq!(rule(&decide(&f, &call).await), "app.approved_once");
    assert!(asks(&decide(&f, &write(&r, &f, "b.md")).await));
}

#[tokio::test]
async fn deny_checks_still_apply() {
    let f = fixture(ProgramKind::Desktop).await;
    let r = writer(&f).await;
    approve_for_task(&f, &write(&r, &f, "a.md")).await;
    let outside = r.call(
        "Write",
        ToolOrigin::BuiltIn,
        json!({"file_path": "/etc/ordin-outside.md", "content": "x"}),
    );
    assert!(matches!(
        decide(&f, &outside).await.decision.verdict,
        Verdict::Deny { .. }
    ));
}

#[tokio::test]
async fn a_shell_approval_covers_the_same_program() {
    let f = fixture(ProgramKind::Desktop).await;
    let set = rule_set(Authority::SystemChanging, &f.folder("eng-1"));
    let r = running(&f, set, None).await;
    approve_for_task(&f, &bash(&r, "npm test")).await;
    let build = decide(&f, &bash(&r, "npm run build")).await;
    assert_eq!(rule(&build), "app.approved_for_task");
    assert!(asks(&decide(&f, &bash(&r, "npx eslint .")).await));
}

#[tokio::test]
async fn a_git_approval_covers_one_subcommand() {
    let f = fixture(ProgramKind::Desktop).await;
    let set = rule_set(Authority::SystemChanging, &f.folder("eng-1"));
    let r = running(&f, set, None).await;
    approve_for_task(&f, &bash(&r, "git add a.md")).await;
    assert_eq!(
        rule(&decide(&f, &bash(&r, "git add b.md")).await),
        "app.approved_for_task"
    );
    assert!(asks(&decide(&f, &bash(&r, "git commit -m x")).await));
}

#[tokio::test]
async fn chained_and_outward_commands_are_not_offered() {
    let f = fixture(ProgramKind::Desktop).await;
    let set = rule_set(Authority::SystemChanging, &f.folder("eng-1"));
    let r = running(&f, set, None).await;
    for command in [
        "npm test && npm run build",
        "git push origin main",
        "curl https://example.org",
    ] {
        let asked = decide(&f, &bash(&r, command)).await;
        assert!(asks(&asked), "{command}");
        let card = f
            .approvals
            .get(asked.approval_id.unwrap())
            .await
            .unwrap()
            .card;
        assert!(!card.for_task, "{command}");
        // A press of Approve for this task on such a card is refused (AS-TA-2).
        let refused = f
            .approvals
            .decide(
                ApprovalPress {
                    card_ref: card.buttons.approve.clone(),
                    decision: PressDecision::ApproveForTask,
                },
                PressOrigin::LocalScreen,
            )
            .await;
        assert!(refused.is_err(), "{command}");
    }
}

#[tokio::test]
async fn read_only_commands_do_not_ask() {
    let f = fixture(ProgramKind::Desktop).await;
    let set = rule_set(Authority::SystemChanging, &f.folder("eng-1"));
    let r = running(&f, set, None).await;
    let cases = [
        ("ls -la docs", true),
        ("grep -rn TODO src | head -20", true),
        ("git log --oneline -5", true),
        ("git branch", true),
        ("find . -name \"*.md\"", true),
        ("find . -name \"*.tmp\" -delete", false),
        ("git branch -D old", false),
        ("git diff --output=x.patch", false),
        ("cat a.md > b.md", false),
        ("ls; rm a.md", false),
        ("grep x $(cat list)", false),
        ("cat a.md | sh", false),
    ];
    for (command, free) in cases {
        let outcome = decide(&f, &bash(&r, command)).await;
        if free {
            assert!(
                matches!(outcome.decision.verdict, Verdict::Allow),
                "{command}"
            );
            assert_eq!(rule(&outcome), "app.shell.read_only", "{command}");
        } else {
            assert!(
                !matches!(outcome.decision.verdict, Verdict::Allow),
                "{command}"
            );
        }
    }
}
