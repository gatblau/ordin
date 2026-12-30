//! PushService.md amendment 2026-12-28 (ADR-151): a commit sent directly for the register, PSH-RG-1. One
//! test per Gherkin scenario and per Error Table row; the protected branch is in `standing.rs`, beside
//! the stand-in host that refuses.
mod support;

use std::path::{Path, PathBuf};
use std::time::Duration;

use ordin_journal::NewExternalAction;
use ordin_projects::GithubError;
use ordin_push::{CommitAsked, CommitPush, TeamSyncProposal};
use ordin_types::domain::runs::{ExternalActionKind, ExternalActionState};
use ordin_types::{ApprovalId, ExternalActionKey};
use support::*;
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

struct Copy {
    remote: PathBuf,
    clone: PathBuf,
    commit: git2::Oid,
}

fn copy(stack: &Stack) -> Copy {
    let remote = bare_with_main(stack.dir.path(), "register-remote");
    let clone = bare_clone_of(&remote, stack.dir.path(), "register-clone");
    let commit = commit_on(&clone, main_of(&clone), "x.json", "{}");
    Copy {
        remote,
        clone,
        commit,
    }
}

fn push_of(clone: &Path, commit: &str) -> CommitPush {
    CommitPush {
        clone_path: clone.to_owned(),
        commit: commit.to_owned(),
        host: "github.com".to_owned(),
        repository: "acme/architecture".to_owned(),
        branch: "main".to_owned(),
        key: ExternalActionKey::new(),
        asked: CommitAsked::Person,
    }
}

async fn state(stack: &Stack, key: ExternalActionKey) -> Option<ExternalActionState> {
    let action = stack.journal.external_action(key).await.expect("read");
    action.map(|a| a.state)
}

async fn cards(stack: &Stack) -> i64 {
    stack.scalar("SELECT COUNT(*) FROM approvals").await
}

// Scenario: Happy path — the person published
// spec: ordin-desktop/components/PushService#PSH-RG-1
#[tokio::test]
async fn happy_path_the_person_published() {
    let stack = Stack::new().await;
    let c = copy(&stack);
    let push = push_of(&c.clone, &c.commit.to_string());
    let key = push.key;
    stack.service.push_commit(push).await.expect("sent");
    assert_eq!(main_of(&c.remote), c.commit);
    assert_eq!(
        state(&stack, key).await,
        Some(ExternalActionState::Confirmed)
    );
    assert_eq!(cards(&stack).await, 0, "no card was raised");
}

// Scenario: Edge case — the branch moved
// Error Table: the branch moved
// spec: ordin-desktop/components/PushService#PSH-RG-1
#[tokio::test]
async fn edge_case_the_branch_moved() {
    let stack = Stack::new().await;
    let c = copy(&stack);
    let theirs = colleague_pushes(&c.remote, stack.dir.path());
    let push = push_of(&c.clone, &c.commit.to_string());
    let key = push.key;
    let error = stack.service.push_commit(push).await.expect_err("moved");
    assert_eq!(error.code, "PUSH_ORIGIN_CHANGED");
    assert_eq!(main_of(&c.remote), theirs, "nothing is forced");
    assert_eq!(state(&stack, key).await, Some(ExternalActionState::Refused));
}

/// The team-sync card is the plainest one this service raises.
async fn card(stack: &Stack) -> ApprovalId {
    stack
        .service
        .propose_team_sync(TeamSyncProposal {
            workspace_id: stack.workspace,
            host: "github.com".to_owned(),
            repository: "acme/architecture".to_owned(),
            card: card_text("Publish the architecture register?"),
        })
        .await
        .expect("card")
}

// Scenario: Error path — an approval that was rejected
// Error Table: the approval is missing
// spec: ordin-desktop/components/PushService#PSH-RG-1
#[tokio::test]
async fn error_an_approval_that_is_not_given() {
    let stack = Stack::new().await;
    let c = copy(&stack);
    let before = main_of(&c.remote);
    let waiting = card(&stack).await;
    let try_with = |id| {
        let mut push = push_of(&c.clone, &c.commit.to_string());
        push.asked = CommitAsked::Approval(id);
        push
    };
    let mut refused = vec![try_with(ApprovalId::new()), try_with(waiting)];
    for (i, push) in refused.drain(..).enumerate() {
        let key = push.key;
        let error = stack.service.push_commit(push).await.expect_err("no card");
        assert_eq!(error.code, "PUSH_APPROVAL_MISSING", "case {i}");
        assert_eq!(state(&stack, key).await, None, "nothing was begun");
    }
    stack.reject(waiting).await;
    let error = stack.service.push_commit(try_with(waiting)).await;
    assert_eq!(error.expect_err("rejected").code, "PUSH_APPROVAL_MISSING");
    assert_eq!(main_of(&c.remote), before, "nothing is sent");
}

// spec: ordin-desktop/components/PushService#PSH-RG-1
#[tokio::test]
async fn an_approved_card_sends_the_commit() {
    let stack = Stack::new().await;
    let c = copy(&stack);
    let given = card(&stack).await;
    stack.approve(given).await;
    let mut push = push_of(&c.clone, &c.commit.to_string());
    push.asked = CommitAsked::Approval(given);
    stack.service.push_commit(push).await.expect("sent");
    assert_eq!(main_of(&c.remote), c.commit);
}

// PSH-RG-1 point 1
#[tokio::test]
async fn a_request_that_is_not_whole_is_refused_before_anything_is_begun() {
    type Change = fn(&mut CommitPush);
    let stack = Stack::new().await;
    let c = copy(&stack);
    let cases: [(&str, Change, &str); 7] = [
        ("no host", |p| p.host.clear(), "PUSH_REQUEST_INVALID"),
        (
            "long repository",
            |p| p.repository = "r".repeat(256),
            "PUSH_REQUEST_INVALID",
        ),
        ("no branch", |p| p.branch.clear(), "PUSH_REQUEST_INVALID"),
        (
            "two branches",
            |p| p.branch = "main:other".to_owned(),
            "PUSH_REQUEST_INVALID",
        ),
        (
            "forced",
            |p| p.commit.insert(0, '+'),
            "PUSH_REQUEST_INVALID",
        ),
        (
            "unknown commit",
            |p| p.commit = "a".repeat(40),
            "PUSH_TEAM_COMMIT_MISSING",
        ),
        (
            "no copy",
            |p| p.clone_path.push("nowhere"),
            "PUSH_TEAM_COMMIT_MISSING",
        ),
    ];
    for (name, change, code) in cases {
        let mut push = push_of(&c.clone, &c.commit.to_string());
        change(&mut push);
        let key = push.key;
        let error = stack.service.push_commit(push).await.expect_err(name);
        assert_eq!(error.code, code, "{name}");
        assert_eq!(state(&stack, key).await, None, "{name}");
    }
}

// PSH-RG-1 point 4: nothing was sent, and the action is refused
#[tokio::test]
async fn a_missing_sign_in_and_a_host_that_is_not_reached() {
    let stack = Stack::new().await;
    let c = copy(&stack);
    for (answer, code) in [
        (GithubError::SignInNeeded, "PUSH_SIGN_IN_NEEDED"),
        (GithubError::Unreachable, "PUSH_ORIGIN_UNREACHABLE"),
    ] {
        stack.github.state.lock().unwrap().credentials = Some(Err(answer));
        let push = push_of(&c.clone, &c.commit.to_string());
        let key = push.key;
        let error = stack.service.push_commit(push).await.expect_err(code);
        assert_eq!(error.code, code);
        assert_eq!(state(&stack, key).await, Some(ExternalActionState::Refused));
    }
}

// Error Table: it is not known whether it arrived
// spec: ordin-desktop/components/PushService#PSH-RG-1
#[tokio::test]
async fn a_push_without_an_answer_in_time_stays_open_until_it_is_settled() {
    let stack = Stack::new().await;
    let c = copy(&stack);
    let host = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(500).set_delay(Duration::from_secs(3)))
        .mount(&host)
        .await;
    git2::Repository::open_bare(&c.clone)
        .expect("clone")
        .remote_set_url("origin", &format!("{}/acme/architecture.git", host.uri()))
        .expect("origin");
    let push = push_of(&c.clone, &c.commit.to_string());
    let key = push.key;
    let service = stack.service.clone();
    let sending = tokio::spawn(async move { service.push_commit(push).await });
    // The host has the question and does not answer; a minute goes by.
    while host
        .received_requests()
        .await
        .unwrap_or_default()
        .is_empty()
    {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(61)).await;
    tokio::time::resume();
    let error = sending.await.expect("task").expect_err("no answer");
    assert_eq!(error.code, "PUSH_OUTCOME_UNKNOWN");
    assert_eq!(state(&stack, key).await, Some(ExternalActionState::Sent));
    stack
        .service
        .settle_commit(key, false)
        .await
        .expect("settled");
    assert_eq!(state(&stack, key).await, Some(ExternalActionState::Refused));
}

// PSH-RG-1 point 5, also after a restart, when the Journal has marked the action as unknown
#[tokio::test]
async fn a_push_is_settled_as_the_caller_found_it() {
    let stack = Stack::new().await;
    for (restarted, arrived, wanted) in [
        (false, true, ExternalActionState::Confirmed),
        (false, false, ExternalActionState::Refused),
        (true, true, ExternalActionState::Confirmed),
        (true, false, ExternalActionState::Refused),
    ] {
        let key = ExternalActionKey::new();
        stack
            .journal
            .begin_external_action(NewExternalAction {
                action_key: key,
                run_id: None,
                kind: ExternalActionKind::OriginPush,
                destination: "github.com/acme/architecture#main".to_owned(),
            })
            .await
            .expect("begun");
        if restarted {
            stack
                .journal
                .recover_external_actions()
                .await
                .expect("recover");
        }
        for _ in 0..2 {
            stack
                .service
                .settle_commit(key, arrived)
                .await
                .expect("settled");
            assert_eq!(
                state(&stack, key).await,
                Some(wanted),
                "{restarted} {arrived}"
            );
        }
    }
    let unknown = stack
        .service
        .settle_commit(ExternalActionKey::new(), true)
        .await;
    assert_eq!(
        unknown.expect_err("no such action").code,
        "PUSH_STORE_FAILED"
    );
}
