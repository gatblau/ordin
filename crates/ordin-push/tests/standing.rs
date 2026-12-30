//! PushService.md amendment 2026-12-12 (ADR-141): a team workspace's standing approval and the review
//! fallback, PSH-SY-1 to PSH-SY-4. One test per Gherkin scenario and per Error Table row, a direct push
//! to a Git host, and migration step 4 on a step-3 database.
//!
//! The Git host that refuses a push to a protected branch is a `wiremock` stand-in speaking Git's smart
//! HTTP protocol: it advertises the branch and answers the push with the report GitHub sends for a
//! protected branch ("protected branch hook declined").
mod support;

use ordin_push::{CardText, PushNotice, PushService, TeamSyncProposal};
use ordin_types::domain::places::{CopyDestination, CopyFormat, CopyOriginal, PublishedCopyState};
use ordin_types::wire::approval::AffectedItem;
use ordin_types::ApprovalId;
use serde_json::json;
use support::*;
use wiremock::matchers::{method, path, path_regex};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

const SYNC_ACTION: &str = "Keep a team workspace in step";

fn sync_card() -> CardText {
    CardText {
        question: "Keep this team workspace in step with acme/supplier-team?".to_owned(),
        verb: "Keep in step".to_owned(),
        where_line: "acme/supplier-team › main".to_owned(),
        affects: vec![AffectedItem::Record {
            label: "Supplier team".to_owned(),
        }],
        changes: "What you add is shared with the team, and their changes come to you.".to_owned(),
        content: None,
    }
}

fn sync_proposal(stack: &Stack) -> TeamSyncProposal {
    TeamSyncProposal {
        workspace_id: stack.workspace,
        host: "github.com".to_owned(),
        repository: "acme/supplier-team".to_owned(),
        card: sync_card(),
    }
}

async fn approvals(stack: &Stack) -> i64 {
    stack.scalar("SELECT COUNT(*) FROM approvals").await
}

/// An approved standing card for the stack's workspace.
async fn approved_standing(stack: &Stack) -> ApprovalId {
    let id = stack
        .service
        .propose_team_sync(sync_proposal(stack))
        .await
        .expect("propose_team_sync");
    stack.approve(id).await;
    let decided = stack
        .notice(|n| match n {
            PushNotice::TeamSyncDecided {
                approval_id,
                approved,
                ..
            } => Some((*approval_id, *approved)),
            _ => None,
        })
        .await;
    assert_eq!(decided, (id, true));
    id
}

struct Team {
    remote: std::path::PathBuf,
    clone: std::path::PathBuf,
    commit: git2::Oid,
}

fn team(stack: &Stack) -> Team {
    let remote = bare_with_main(stack.dir.path(), "team-remote");
    let clone = bare_clone_of(&remote, stack.dir.path(), "team-clone");
    let commit = commit_on(&clone, main_of(&clone), "facts.md", "12 new facts");
    Team {
        remote,
        clone,
        commit,
    }
}

async fn share_notice(stack: &Stack) -> PushNotice {
    stack
        .notice(|n| match n {
            PushNotice::TeamShareSent { .. }
            | PushNotice::TeamShareFailed { .. }
            | PushNotice::TeamShareMoved { .. }
            | PushNotice::TeamShareRejected { .. } => Some(n.clone()),
            _ => None,
        })
        .await
}

// Scenario: Happy path — a share under an approved standing approval is sent without a card (PSH-SY-1)
// spec: ordin-desktop/components/PushService#PSH-SY-1
#[tokio::test]
async fn happy_path_a_share_under_the_standing_approval_is_sent_without_a_card() {
    let stack = Stack::new().await;
    let standing = approved_standing(&stack).await;
    let cards = approvals(&stack).await;
    let t = team(&stack);
    let mut proposal = share_proposal(&stack, &t.clone, t.commit, None);
    proposal.standing = Some(standing);
    let share = proposal.share_id;
    let returned = stack
        .service
        .propose_team_share(proposal)
        .await
        .expect("standing share");
    assert_eq!(returned, standing);
    match share_notice(&stack).await {
        PushNotice::TeamShareSent {
            share_id,
            commit,
            pull_request,
        } => {
            assert_eq!(share_id, share);
            assert_eq!(commit, t.commit.to_string());
            assert!(pull_request.is_none());
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(approvals(&stack).await, cards, "no card is raised");
    assert_eq!(
        main_of(&t.remote),
        t.commit,
        "pushed directly to the branch"
    );
    let row: (String, String) =
        sqlx::query_as("SELECT state, approval_id FROM team_share_submissions")
            .fetch_one(&stack.pool)
            .await
            .expect("share");
    assert_eq!(row, ("sent".to_owned(), standing.to_string()));
}

// Scenario: Error — a standing approval that was rejected (PSH-SY-1)
// Error Table: a standing approval not found, not approved, or not a team-sync approval
#[tokio::test]
async fn error_a_standing_approval_that_was_rejected() {
    let stack = Stack::new().await;
    let id = stack
        .service
        .propose_team_sync(sync_proposal(&stack))
        .await
        .expect("propose_team_sync");
    stack.reject(id).await;
    let approved = stack
        .notice(|n| match n {
            PushNotice::TeamSyncDecided { approved, .. } => Some(*approved),
            _ => None,
        })
        .await;
    assert!(!approved);
    let state: String = sqlx::query_scalar("SELECT state FROM team_sync_proposals")
        .fetch_one(&stack.pool)
        .await
        .expect("row");
    assert_eq!(state, "rejected");
    let t = team(&stack);
    let mut proposal = share_proposal(&stack, &t.clone, t.commit, None);
    proposal.standing = Some(id);
    let error = stack
        .service
        .propose_team_share(proposal)
        .await
        .expect_err("refused");
    assert_eq!(error.code, "PUSH_APPROVAL_MISSING");
    assert_eq!(
        stack
            .scalar("SELECT COUNT(*) FROM team_share_submissions")
            .await,
        0,
        "nothing is stored"
    );
}

// Error Table: the standing approval is approved but is not a team-sync approval (PSH-SY-1)
#[tokio::test]
async fn push_approval_missing_for_an_approval_of_another_action() {
    let stack = Stack::new().await;
    let t = team(&stack);
    let first = share_proposal(&stack, &t.clone, t.commit, None);
    let card = stack
        .service
        .propose_team_share(first)
        .await
        .expect("an ordinary share");
    stack.approve(card).await;
    let _ = share_notice(&stack).await;
    let next = commit_on(&t.clone, t.commit, "more.md", "more facts");
    let mut proposal = share_proposal(&stack, &t.clone, next, None);
    proposal.standing = Some(card);
    let error = stack
        .service
        .propose_team_share(proposal)
        .await
        .expect_err("refused");
    assert_eq!(error.code, "PUSH_APPROVAL_MISSING");
}

// Error Table: a standing approval that does not exist (PSH-SY-3 uses the same check)
#[tokio::test]
async fn push_approval_missing_for_an_unknown_standing_approval() {
    let stack = Stack::new().await;
    let t = team(&stack);
    let mut proposal = share_proposal(&stack, &t.clone, t.commit, None);
    proposal.standing = Some(ApprovalId::new());
    assert_eq!(
        stack
            .service
            .propose_team_share(proposal)
            .await
            .expect_err("refused")
            .code,
        "PUSH_APPROVAL_MISSING"
    );
}

// PSH-SY-2: the first share of a team workspace asks for the standing approval, and its approval then
// passes PSH-SY-1's check.
// spec: ordin-desktop/components/PushService#PSH-SY-2
#[tokio::test]
async fn the_first_share_s_approval_becomes_the_standing_approval() {
    let stack = Stack::new().await;
    let t = team(&stack);
    let mut first = share_proposal(&stack, &t.clone, t.commit, None);
    first.card = sync_card();
    let card = stack
        .service
        .propose_team_share(first)
        .await
        .expect("first share");
    assert_eq!(
        stack
            .approvals
            .get(card)
            .await
            .expect("card")
            .proposal
            .action,
        SYNC_ACTION
    );
    stack.approve(card).await;
    assert!(matches!(
        share_notice(&stack).await,
        PushNotice::TeamShareSent { .. }
    ));
    let next = commit_on(&t.clone, t.commit, "more.md", "more facts");
    let mut later = share_proposal(&stack, &t.clone, next, None);
    later.standing = Some(card);
    stack
        .service
        .propose_team_share(later)
        .await
        .expect("a later share under the same approval");
    assert!(matches!(
        share_notice(&stack).await,
        PushNotice::TeamShareSent { .. }
    ));
    assert_eq!(main_of(&t.remote), next);
}

// Scenario: Edge case — the second sync card for one workspace (PSH-SY-2)
#[tokio::test]
async fn edge_case_the_second_sync_card_for_one_workspace() {
    let stack = Stack::new().await;
    let first = stack
        .service
        .propose_team_sync(sync_proposal(&stack))
        .await
        .expect("first");
    let cards = approvals(&stack).await;
    let second = stack
        .service
        .propose_team_sync(sync_proposal(&stack))
        .await
        .expect("second");
    assert_eq!(first, second, "the same approval id");
    assert_eq!(approvals(&stack).await, cards, "no second card");
    assert_eq!(
        stack
            .approvals
            .get(first)
            .await
            .expect("card")
            .proposal
            .action,
        SYNC_ACTION
    );
}

/// One change that makes a team sync proposal invalid.
type Change = fn(&mut TeamSyncProposal);

// Error Table: a team sync proposal outside the card limits or with an empty host (PSH-SY-2)
#[tokio::test]
async fn push_request_invalid_for_a_team_sync_proposal() {
    let cases: [(&str, Change); 3] = [
        ("empty host", |p| p.host.clear()),
        ("repository over 255 bytes", |p| {
            p.repository = "r".repeat(256)
        }),
        ("question without a question mark", |p| {
            p.card.question = "Keep in step".to_owned()
        }),
    ];
    let stack = Stack::new().await;
    for (name, change) in cases {
        let mut proposal = sync_proposal(&stack);
        change(&mut proposal);
        let error = stack
            .service
            .propose_team_sync(proposal)
            .await
            .expect_err(name);
        assert_eq!(error.code, "PUSH_REQUEST_INVALID", "{name}");
    }
    assert_eq!(
        stack
            .scalar("SELECT COUNT(*) FROM team_sync_proposals")
            .await,
        0
    );
}

// ---- PSH-SY-4: a Git host that refuses a direct push to a protected branch ----

fn pkt(line: &str) -> String {
    format!("{:04x}{line}", line.len() + 4)
}

/// Git's smart HTTP protocol for one repository whose `main` is protected: the push is read and
/// refused with GitHub's report for a protected branch.
struct ProtectedHost {
    main: git2::Oid,
    refusal: &'static str,
}

impl Respond for ProtectedHost {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        if request.method.as_str() == "GET" {
            let body = format!(
                "{}0000{}0000",
                pkt("# service=git-receive-pack\n"),
                pkt(&format!("{} refs/heads/main\0report-status\n", self.main)),
            );
            return ResponseTemplate::new(200)
                .insert_header(
                    "Content-Type",
                    "application/x-git-receive-pack-advertisement",
                )
                .set_body_bytes(body.into_bytes());
        }
        let body = format!(
            "{}{}0000",
            pkt("unpack ok\n"),
            pkt(&format!("ng refs/heads/main {}\n", self.refusal)),
        );
        ResponseTemplate::new(200)
            .insert_header("Content-Type", "application/x-git-receive-pack-result")
            .set_body_bytes(body.into_bytes())
    }
}

// Scenario: Error — a protected branch (PSH-SY-4)
// Error Table: a direct team-share push refused because the branch is protected
// spec: ordin-desktop/components/PushService#PSH-SY-4
#[tokio::test]
async fn error_a_protected_branch() {
    refused_direct_share("protected branch hook declined").await;
}

// Scenario: Error — the host refuses with its own wording (PSH-SY-7)
// spec: ordin-desktop/components/PushService#PSH-SY-7
#[tokio::test]
async fn error_the_host_refuses_with_its_own_wording() {
    refused_direct_share("pre-receive hook declined").await;
}

// Scenario: Error path — a protected branch, for a commit sent for the register (PSH-RG-1)
// Error Table: the host refuses a direct change
// spec: ordin-desktop/components/PushService#PSH-RG-1
#[tokio::test]
async fn error_a_protected_branch_refuses_a_commit() {
    let stack = Stack::new().await;
    let t = team(&stack);
    let before = stack.events_of("needs_you_changed").await.len();
    let host = MockServer::start().await;
    Mock::given(path_regex(r"^/acme/supplier-team\.git/"))
        .respond_with(ProtectedHost {
            main: main_of(&t.clone),
            refusal: "pre-receive hook declined",
        })
        .mount(&host)
        .await;
    git2::Repository::open_bare(&t.clone)
        .expect("clone")
        .remote_set_url("origin", &format!("{}/acme/supplier-team.git", host.uri()))
        .expect("origin");
    let key = ordin_types::ExternalActionKey::new();
    let push = ordin_push::CommitPush {
        clone_path: t.clone.clone(),
        commit: t.commit.to_string(),
        host: "github.com".to_owned(),
        repository: "acme/supplier-team".to_owned(),
        branch: "main".to_owned(),
        key,
        asked: ordin_push::CommitAsked::Person,
    };
    let error = stack.service.push_commit(push).await.expect_err("refused");
    assert_eq!(error.code, "PUSH_REVIEW_REQUIRED");
    let requests = host.received_requests().await.unwrap_or_default();
    let posts: Vec<_> = requests
        .iter()
        .filter(|r| r.method.as_str() == "POST")
        .collect();
    assert_eq!(posts.len(), 1, "one attempt");
    let sent = String::from_utf8_lossy(&posts[0].body);
    assert_eq!(sent.matches("refs/heads/").count(), 1, "no other branch");
    let action = stack
        .journal
        .external_action(key)
        .await
        .expect("read")
        .expect("begun");
    assert_eq!(
        action.state,
        ordin_types::domain::runs::ExternalActionState::Refused
    );
    assert_eq!(
        stack.events_of("needs_you_changed").await.len(),
        before,
        "nothing in Needs you"
    );
}

async fn refused_direct_share(refusal: &'static str) {
    let stack = Stack::new().await;
    let standing = approved_standing(&stack).await;
    let t = team(&stack);
    // The card's own events are the Approval Service's; this share must add none.
    let before = stack.events_of("needs_you_changed").await.len();
    let host = MockServer::start().await;
    Mock::given(path_regex(r"^/acme/supplier-team\.git/"))
        .respond_with(ProtectedHost {
            main: main_of(&t.clone),
            refusal,
        })
        .mount(&host)
        .await;
    git2::Repository::open_bare(&t.clone)
        .expect("clone")
        .remote_set_url("origin", &format!("{}/acme/supplier-team.git", host.uri()))
        .expect("origin");
    let mut proposal = share_proposal(&stack, &t.clone, t.commit, None);
    proposal.standing = Some(standing);
    let share = proposal.share_id;
    stack
        .service
        .propose_team_share(proposal)
        .await
        .expect("the share is accepted");
    match share_notice(&stack).await {
        PushNotice::TeamShareFailed { share_id, code } => {
            assert_eq!(share_id, share);
            assert_eq!(code, "PUSH_REVIEW_REQUIRED");
        }
        other => panic!("{other:?}"),
    }
    let posted = host
        .received_requests()
        .await
        .unwrap_or_default()
        .iter()
        .filter(|r| r.method.as_str() == "POST")
        .count();
    assert_eq!(posted, 1, "the push reached the host");
    let (state, code, key, refused): (String, String, String, String) = sqlx::query_as(
        "SELECT state, result_code, action_key, refused_keys FROM team_share_submissions",
    )
    .fetch_one(&stack.pool)
    .await
    .expect("share");
    assert_eq!(state, "failed");
    assert_eq!(code, "PUSH_REVIEW_REQUIRED");
    assert!(refused.contains(&key), "the attempt's key is remembered");
    assert_eq!(
        stack.events_of("needs_you_changed").await.len(),
        before,
        "no needs_you_changed event"
    );
    assert_ne!(main_of(&t.remote), t.commit, "nothing arrived");
}

// ---- PSH-SY-3: a result published under the standing approval ----

const RESULT: &str = "comparison.md";

fn result_request(stack: &Stack) -> ordin_push::PublishCopyRequest {
    ordin_push::PublishCopyRequest {
        workspace_id: stack.workspace,
        original: CopyOriginal::PlaceFile {
            place_id: stack.place.id,
            path: "rates.md".to_owned(),
        },
        original_version: "1".to_owned(),
        original_name: "rates.md".to_owned(),
        page_file: None,
        destination: CopyDestination::SharepointFile {
            site: "s".to_owned(),
            library: DRIVE.to_owned(),
            folder: FOLDER.to_owned(),
        },
        format: CopyFormat::ExactFile,
        followed_branch: None,
        keep_up_to_date: false,
        file_name: RESULT.to_owned(),
    }
}

/// The results folder, its audience (403: the C-42 fallback), and an upload that creates the file.
async fn mount_results_folder(stack: &Stack) {
    stack.mount_sharepoint_origin().await;
    Mock::given(method("GET"))
        .and(path_regex(r"/permissions$"))
        .respond_with(ResponseTemplate::new(403))
        .mount(&stack.graph)
        .await;
    Mock::given(method("PUT"))
        .and(path_regex(r"/content$"))
        .respond_with(ResponseTemplate::new(201).set_body_json(file_json(
            "01NEWCOPY",
            RESULT,
            "c1",
        )))
        .mount(&stack.graph)
        .await;
    Mock::given(method("GET"))
        .and(path(graph(&format!(
            "/drives/{DRIVE}/items/01NEWCOPY/versions"
        ))))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({"value": [{"id": "1.0", "lastModifiedDateTime": "2026-12-12T13:40:00Z"}]}),
        ))
        .mount(&stack.graph)
        .await;
}

// Scenario: Happy path — a result published under the standing approval (PSH-SY-3)
// spec: ordin-desktop/components/PushService#PSH-SY-3
#[tokio::test]
async fn happy_path_a_result_published_under_the_standing_approval() {
    let stack = Stack::new().await;
    let standing = approved_standing(&stack).await;
    let cards = approvals(&stack).await;
    mount_results_folder(&stack).await;
    stack.write_original("rates v1\n").await;
    let copy = stack
        .service
        .publish_copy_standing(result_request(&stack), standing)
        .await
        .expect("publish_copy_standing");
    stack
        .until("the copy is current", || async {
            stack
                .files
                .published_copy(copy)
                .await
                .map(|c| c.state == PublishedCopyState::Current)
                .unwrap_or(false)
        })
        .await;
    assert_eq!(approvals(&stack).await, cards, "no card is raised");
    let uploads = stack
        .graph
        .received_requests()
        .await
        .unwrap_or_default()
        .iter()
        .filter(|r| r.method.as_str() == "PUT")
        .count();
    assert_eq!(uploads, 1, "the file is created in the folder");
    assert_eq!(
        stack.scalar("SELECT COUNT(*) FROM copy_audiences").await,
        1,
        "the audience is stored"
    );
}

// Error Table: a result under a standing approval that was never approved (PSH-SY-3)
#[tokio::test]
async fn push_approval_missing_for_a_result_without_a_standing_approval() {
    let stack = Stack::new().await;
    mount_results_folder(&stack).await;
    stack.write_original("rates v1\n").await;
    let error = stack
        .service
        .publish_copy_standing(result_request(&stack), ApprovalId::new())
        .await
        .expect_err("refused");
    assert_eq!(error.code, "PUSH_APPROVAL_MISSING");
    assert_eq!(
        stack.scalar("SELECT COUNT(*) FROM copy_operations").await,
        0
    );
}

// PSH-SY-3: a name in use at the destination is refused and nothing is sent.
#[tokio::test]
async fn push_name_exists_for_a_result_under_the_standing_approval() {
    let stack = Stack::new().await;
    let standing = approved_standing(&stack).await;
    mount_results_folder(&stack).await;
    stack.mount_sharepoint_file("01TAKEN", RESULT, "c9").await;
    stack.write_original("rates v1\n").await;
    let error = stack
        .service
        .publish_copy_standing(result_request(&stack), standing)
        .await
        .expect_err("refused");
    assert_eq!(error.code, "PUSH_NAME_EXISTS");
    let uploads = stack
        .graph
        .received_requests()
        .await
        .unwrap_or_default()
        .iter()
        .filter(|r| r.method.as_str() == "PUT")
        .count();
    assert_eq!(uploads, 0, "nothing is sent");
}

// ---- migration step 4 ----

// Data Model: step 4 adds `team_sync_proposals` to a step-3 database and keeps what it holds.
#[tokio::test]
async fn migration_step_4_on_a_step_3_database() {
    let steps = PushService::migrations().sqlite;
    assert_eq!(
        steps.iter().map(|s| s.0).collect::<Vec<_>>(),
        vec![1, 2, 3, 4]
    );
    assert_eq!(steps[3].1, "team sync proposals");
    let dir = TempDir::new();
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(dir.path().join("push.db"))
                .create_if_missing(true),
        )
        .await
        .expect("open");
    for step in &steps[..3] {
        sqlx::raw_sql(step.2).execute(&pool).await.expect("v1..v3");
    }
    sqlx::query(
        "INSERT INTO copy_requests (published_copy_id, workspace_id, original_name, file_name) \
         VALUES ('c', 'w', 'rates.md', 'rates.md')",
    )
    .execute(&pool)
    .await
    .expect("a step-3 row");
    sqlx::raw_sql(steps[3].2).execute(&pool).await.expect("v4");
    let kept: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM copy_requests")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(kept, 1, "the step-3 data is kept");
    let index: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = 'team_sync_proposals_ws'",
    )
    .fetch_one(&pool)
    .await
    .expect("index");
    assert_eq!(index, 1);
    let unique: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = 'ux_team_share_approval'",
    )
    .fetch_one(&pool)
    .await
    .expect("index");
    assert_eq!(unique, 0, "PSH-SY-5: one approval id may cover many shares");
    let refused = sqlx::query(
        "INSERT INTO team_sync_proposals (approval_id, workspace_id, state, created_at) \
         VALUES ('short', 'w', 'proposed', 't')",
    )
    .execute(&pool)
    .await;
    assert!(refused.is_err(), "the approval id is 36 characters");
}

// PSH-SY-6: a consent given on ordin's own screens is recorded and approved at once, with no card waiting.
#[tokio::test]
async fn happy_path_a_consent_is_recorded_at_once() {
    let stack = Stack::new().await;
    let id = stack
        .service
        .record_team_sync_consent(sync_proposal(&stack))
        .await
        .expect("record_team_sync_consent");
    let decided = stack
        .notice(|n| match n {
            PushNotice::TeamSyncDecided {
                approval_id,
                approved,
                ..
            } => Some((*approval_id, *approved)),
            _ => None,
        })
        .await;
    assert_eq!(decided, (id, true));
    assert_eq!(
        stack
            .scalar("SELECT COUNT(*) FROM approvals WHERE state = 'approved'")
            .await,
        1,
        "approved at once"
    );
    assert_eq!(
        stack
            .scalar("SELECT COUNT(*) FROM approvals WHERE state = 'pending'")
            .await,
        0,
        "no card waits"
    );
}
