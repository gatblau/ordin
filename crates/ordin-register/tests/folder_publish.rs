//! Publishing to a folder of a repository (RegisterService.md RGS-GS-11 to RGS-GS-13 and RGS-GS-17).

mod support;

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use ordin_approval::PressOrigin;
use ordin_register::{
    Choice, FieldChoice, PublishAsker, PublishOutcome, PublishRequest, PushAsked, SharedFolders,
};
use ordin_types::domain::register::DraftState;
use ordin_types::wire::approval::{ApprovalContent, ApprovalPress, PressDecision};
use ordin_types::{ApprovalId, RegisterItemId, RunId};
use serde_json::{json, Value};
use support::folders::{Push, Site};
use support::pair::{changed, code, path, published, refusal, Computer};

const SENDS: &str = "SELECT count(*) FROM register_sends";

/// Two computers with the same three applications, clean at state 1.
async fn two(site: &Site) -> (Computer, Computer, [RegisterItemId; 3]) {
    let ana = Computer::connected(site, "Ana").await;
    let mut ids = Vec::new();
    for name in ["A", "B", "C"] {
        ids.push(ana.rig.el("application", name).await);
    }
    ana.publish().await;
    let ben = Computer::connected(site, "Ben").await;
    (ana, ben, ids.try_into().unwrap())
}

// Scenario: Happy path — one file for one item (AC 2)
// Scenario: Happy path — different elements (AC 4)
// spec: ordin-desktop/components/RegisterService#RGS-GS-11
#[tokio::test]
async fn different_elements_are_both_published() {
    let site = Site::new();
    let (ana, ben, [a, b, c]) = two(&site).await;
    let start = site.main.files();
    ana.rename(a, "A by Ana").await;
    ben.rename(b, "B by Ben").await;
    assert_eq!(ana.publish().await, published(2, 1));
    let files = site.main.files();
    let differ: Vec<&String> = files
        .iter()
        .filter(|(path, bytes)| start.get(*path) != Some(bytes))
        .map(|(path, _)| path)
        .collect();
    assert_eq!(differ, [&path(a)]);
    assert_eq!(files.len(), start.len());
    assert_eq!(
        site.main.head().message,
        "Architecture register: 0 new, 1 changed, 0 deleted"
    );
    assert_eq!(ben.publish().await, published(3, 1));
    ana.register().pull().await.unwrap();
    assert_eq!(ana.items().await, ben.items().await);
    assert_eq!(ana.now(b).await.unwrap().0, "B by Ben");

    // Only what is chosen, with the person's own words.
    ben.rename(b, "B again").await;
    ben.rename(c, "C by Ben").await;
    let request = PublishRequest {
        items: Some(vec![c]),
        message: " The third ".into(),
    };
    let sent = ben.register().publish(request, PublishAsker::Person).await;
    assert_eq!(sent.unwrap(), published(4, 1));
    assert_eq!(site.main.head().message, "The third");
    assert_eq!(ben.now(b).await.unwrap().1, DraftState::Edited);
    assert_eq!(
        *ben.folders.asked.lock().unwrap(),
        [PushAsked::Person, PushAsked::Person]
    );

    // A change that was taken back is clean, and adds no commit.
    let tip = site.main.tip();
    ben.rename(b, "B by Ben").await;
    assert!(matches!(
        ben.publish().await,
        PublishOutcome::Published { items: 1, .. }
    ));
    assert_eq!(ben.states().await, ["clean"]);
    assert_eq!(site.main.tip(), tip);
}

// Scenario: Error path — the same element (AC 5)
// spec: ordin-desktop/components/RegisterService#RGS-GS-11
#[tokio::test]
async fn the_same_element_is_refused_and_then_settled() {
    let site = Site::new();
    let (ana, ben, [a, b, _]) = two(&site).await;
    ana.rename(a, "A by Ana").await;
    ben.rename(a, "A by Ben").await;
    ben.rename(b, "B by Ben").await;
    ana.publish().await;
    let tip = site.main.tip();
    for _ in 0..2 {
        assert_eq!(refusal(ben.publish().await), (vec![a], vec![]));
        assert_eq!(site.main.tip(), tip);
        assert_eq!(
            ben.now(a).await,
            Some(("A by Ben".into(), DraftState::Conflicting, Some(1)))
        );
    }
    let keep = FieldChoice {
        field: "name".into(),
        choice: Choice::KeepMine,
    };
    ben.register().resolve(a, vec![keep]).await.unwrap();
    assert_eq!(ben.publish().await, published(3, 2));
    ana.register().pull().await.unwrap();
    assert_eq!(ana.now(a).await.unwrap().0, "A by Ben");
}

// Scenario: Happy path — a register that is kept in step
// spec: ordin-desktop/components/RegisterService#RGS-GS-18
#[tokio::test]
async fn a_register_in_step_sends_and_gets_by_itself() {
    let site = Site::new();
    let (ana, ben, [a, b, c]) = two(&site).await;
    let standing = ApprovalId::new();
    ben.rig.registers.set_in_step(&[ben.register().id()].into());
    ana.rename(a, "A by Ana").await;
    ana.publish().await;

    // Without the approval changes are only got.
    ben.rename(b, "B by Ben").await;
    let tip = site.main.tip();
    ben.register().keep_in_step(None).await.unwrap();
    assert_eq!(ben.now(a).await.unwrap().0, "A by Ana");
    assert_eq!(site.main.tip(), tip);

    ben.register().keep_in_step(Some(standing)).await.unwrap();
    assert_eq!(
        *ben.folders.asked.lock().unwrap(),
        [PushAsked::Approval(standing)]
    );
    ana.register().pull().await.unwrap();
    assert_eq!(ana.now(b).await.unwrap().0, "B by Ben");

    // Both changed one item: that one waits for the person, and the rest goes.
    ana.rename(a, "A again by Ana").await;
    ana.publish().await;
    ben.rename(a, "A by Ben").await;
    ben.rename(c, "C by Ben").await;
    ben.register().keep_in_step(Some(standing)).await.unwrap();
    assert_eq!(ben.now(a).await.unwrap().1, DraftState::Conflicting);
    ana.register().pull().await.unwrap();
    assert_eq!(ana.now(c).await.unwrap().0, "C by Ben");
    let shared = ben.register().status().await.unwrap().shared.unwrap();
    assert_eq!((shared.in_step, shared.held), (true, 1));

    // Looking again sends nothing.
    let tip = site.main.tip();
    ben.register().keep_in_step(Some(standing)).await.unwrap();
    assert_eq!(site.main.tip(), tip);

    let keep = FieldChoice {
        field: "name".into(),
        choice: Choice::KeepMine,
    };
    ben.register().resolve(a, vec![keep]).await.unwrap();
    ben.register().keep_in_step(Some(standing)).await.unwrap();
    ana.register().pull().await.unwrap();
    assert_eq!(ana.now(a).await.unwrap().0, "A by Ben");
    let shared = ben.register().status().await.unwrap().shared.unwrap();
    assert_eq!(shared.held, 0);
}

// Scenario: Edge case — the branch moves between the fetch and the push (AC 6)
// spec: ordin-desktop/components/RegisterService#RGS_SHARED_BUSY
#[tokio::test]
async fn a_branch_that_keeps_moving() {
    let site = Site::new();
    let (_, ben, [a, b, _]) = two(&site).await;
    ben.rename(b, "B by Ben").await;
    let start = site.main.files();
    let commits = Arc::new(std::sync::Mutex::new(Vec::new()));
    for n in 0..5 {
        let (repo, commits, of) = (site.main.clone(), commits.clone(), path(a));
        let new = changed(&start, &of, "name", json!(format!("A {n}")));
        ben.folders.before_push(move || {
            let id = repo.by_hand(&[(&of, Some(&new))]);
            commits.lock().unwrap().push(id);
        });
    }
    assert_eq!(code(ben.try_publish(None).await), "RGS_SHARED_BUSY");
    let log = site.main.log();
    let theirs = commits.lock().unwrap().clone();
    assert_eq!(theirs.len(), 5);
    assert!(theirs.iter().all(|id| log.contains(id)));
    assert_eq!(log.len(), 6);
    assert_eq!(ben.folders.pushed.load(Ordering::SeqCst), 0);
    assert_eq!(
        ben.now(b).await,
        Some(("B by Ben".into(), DraftState::Edited, Some(1)))
    );
    assert_eq!(ben.rig.count(SENDS).await, 0);
    assert!(matches!(
        ben.publish().await,
        PublishOutcome::Published { items: 1, .. }
    ));
    assert_eq!(site.main.log()[1..], log);
}

// Scenario: Edge case — the branch moves once, with the same element
// spec: ordin-desktop/components/RegisterService#RGS-GS-11
#[tokio::test]
async fn a_branch_that_moves_once() {
    let site = Site::new();
    let (_, ben, [a, b, _]) = two(&site).await;
    let start = site.main.files();
    for (mine, theirs) in [(a, b), (a, a)] {
        ben.rename(mine, "By Ben").await;
        let (repo, of) = (site.main.clone(), path(theirs));
        let new = changed(&start, &of, "name", json!("By hand"));
        ben.folders.before_push(move || {
            repo.by_hand(&[(&of, Some(&new))]);
        });
        let outcome = ben.publish().await;
        if mine == theirs {
            assert_eq!(refusal(outcome), (vec![a], vec![]));
        } else {
            assert!(matches!(
                outcome,
                PublishOutcome::Published { items: 1, .. }
            ));
            assert_eq!(ben.now(b).await.unwrap().0, "By hand");
            ben.rename(a, "Another").await;
            ben.publish().await;
        }
    }
}

// Scenario: Error path — a relation to a deleted element (AC 7)
// Scenario: Error path — deleting an element a colleague related to
// spec: ordin-desktop/components/RegisterService#RGS-GS-11
#[tokio::test]
async fn a_relation_and_the_deletion_of_its_end() {
    let site = Site::new();
    let (ana, ben, [a, b, c]) = two(&site).await;
    let ledger = ana.rig.el("it_component", "Ledger").await;
    ana.publish().await;
    ben.register().pull().await.unwrap();

    ana.register().delete(ledger).await.unwrap();
    ana.publish().await;
    let uses = ben.rig.relate("uses", a, ledger).await.unwrap().relation.id;
    let request = PublishRequest {
        items: Some(vec![uses]),
        message: String::new(),
    };
    let tip = site.main.tip();
    let refused = ben.register().publish(request, PublishAsker::Person).await;
    let PublishOutcome::Refused {
        conflicts,
        problems,
    } = refused.unwrap()
    else {
        panic!("not refused")
    };
    assert!(conflicts.is_empty());
    assert_eq!(problems.len(), 1);
    assert_eq!(
        (
            problems[0].id,
            problems[0].name.as_str(),
            problems[0].code.as_str()
        ),
        (uses, "A uses Ledger", "RGS_NOT_FOUND")
    );
    assert_eq!(site.main.tip(), tip);
    ben.register().delete(uses).await.unwrap();

    ben.rig.relate("depends_on", b, c).await.unwrap();
    ben.publish().await;
    ana.register().delete(c).await.unwrap();
    let refused = refusal(ana.publish().await);
    assert_eq!(refused, (vec![], vec![(c, "RGS_NOT_FOUND".to_owned())]));
}

// Scenario Outline: Edge case — the program stops during a publish (AC 8)
// spec: ordin-desktop/components/RegisterService#RGS-GS-12
#[tokio::test]
async fn the_program_stops_during_a_publish() {
    for arrived in [false, true] {
        let site = Site::new();
        let (ana, ben, [a, b, _]) = two(&site).await;
        ben.rename(a, "A by Ben").await;
        ben.register().delete(b).await.unwrap();
        ben.folders.next_push(Push::Hangs { arrived });
        let stopped = tokio::time::timeout(Duration::from_secs(2), ben.publish()).await;
        assert!(stopped.is_err());
        assert_eq!(site.main.log().len(), if arrived { 2 } else { 1 });
        assert_eq!(ben.rig.count(SENDS).await, 1);

        // Started again without a network, the register is there, and says that it is not known.
        ben.folders.is_offline(true);
        let folders: Arc<dyn SharedFolders> = ben.folders.clone();
        let register = ben.rig.again(folders.clone()).await;
        let shared = register.status().await.unwrap().shared.unwrap();
        assert!(shared.confirming);
        assert_eq!(code(register.pull().await), "RGS_SHARED_UNKNOWN");
        assert_eq!(
            code(register.stop_sharing().await),
            "RGS_SHARED_UNREACHABLE"
        );

        // With one, the start settles it by itself, also when a colleague went on from there.
        ben.folders.is_offline(false);
        if arrived {
            ana.register().pull().await.unwrap();
            let id = ana.rig.el("application", "D").await;
            ana.publish().await;
            assert!(ana.now(id).await.is_some());
        }
        let register = ben.rig.again(folders).await;
        for _ in 0..100 {
            if ben.rig.count(SENDS).await == 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert_eq!(ben.rig.count(SENDS).await, 0);
        let settled = ben.folders.settled.lock().unwrap().clone();
        assert_eq!(settled.iter().map(|s| s.1).collect::<Vec<_>>(), [arrived]);
        let changes = register.status().await.unwrap().changes;
        assert_eq!(changes, if arrived { 0 } else { 2 });
        register.pull().await.unwrap();
        ana.register().pull().await.unwrap();
        if arrived {
            assert_eq!(ana.items().await, ben.items().await);
            assert_eq!(ben.now(b).await, None);
        } else {
            assert_eq!(
                ben.now(a).await,
                Some(("A by Ben".into(), DraftState::Edited, Some(1)))
            );
        }
    }
}

// Scenario: Edge case — edited while the outcome was not known
// spec: ordin-desktop/components/RegisterService#RGS-GS-12
// spec: ordin-desktop/components/RegisterService#RGS_SHARED_UNKNOWN
#[tokio::test]
async fn a_push_whose_outcome_is_not_known() {
    let site = Site::new();
    let (_, ben, [a, b, c]) = two(&site).await;
    let offline_after = |on| ben.folders.offline_after_push.store(on, Ordering::SeqCst);

    // The next look finds it, in the same call.
    ben.rename(a, "A1").await;
    ben.folders.next_push(Push::LostAfter);
    assert_eq!(ben.publish().await, published(2, 1));
    // It did not arrive.
    ben.rename(a, "A2").await;
    ben.folders.next_push(Push::Lost);
    assert_eq!(code(ben.try_publish(None).await), "RGS_SHARED_UNREACHABLE");
    assert_eq!(ben.rig.count(SENDS).await, 0);
    assert_eq!(ben.now(a).await.unwrap().1, DraftState::Edited);

    // Nobody can be asked: it stays open, and the items sent are edited meanwhile.
    ben.rename(b, "B1").await;
    ben.register().delete(c).await.unwrap();
    let new = ben.rig.el("application", "New").await;
    let dropped = ben.rig.el("application", "Dropped").await;
    offline_after(true);
    ben.folders.next_push(Push::LostAfter);
    assert_eq!(code(ben.try_publish(None).await), "RGS_SHARED_UNKNOWN");
    offline_after(false);
    ben.rename(b, "B2").await;
    ben.rename(new, "New 2").await;
    ben.register().delete(dropped).await.unwrap();
    ben.folders.is_offline(false);
    ben.register().pull().await.unwrap();
    let edited = |name: &str| Some((name.to_owned(), DraftState::Edited, Some(3)));
    assert_eq!(
        ben.now(a).await,
        Some(("A2".into(), DraftState::Clean, Some(3)))
    );
    assert_eq!(ben.now(b).await, edited("B2"));
    assert_eq!(ben.now(new).await, edited("New 2"));
    assert_eq!(ben.now(c).await, None);
    let status = ben.register().status().await.unwrap();
    assert_eq!((status.changes, status.conflicts), (3, 0));
    assert_eq!(ben.publish().await, published(4, 3));
    assert!(!site.main.files().contains_key(&path(dropped)));

    // Pressed again after one that had arrived after all: what was published is the answer.
    ben.rename(a, "A3").await;
    offline_after(true);
    ben.folders.next_push(Push::LostAfter);
    assert_eq!(code(ben.try_publish(None).await), "RGS_SHARED_UNKNOWN");
    offline_after(false);
    ben.folders.is_offline(false);
    assert_eq!(ben.publish().await, published(5, 1));
}

// Scenario: Error path — a file broken since the last pull (AC 10)
// spec: ordin-desktop/components/RegisterService#RGS_SHARED_LEFT_OUT
#[tokio::test]
async fn a_file_broken_since_the_last_pull() {
    let site = Site::new();
    let (ana, ben, [a, ..]) = two(&site).await;
    ben.rename(a, "A by Ben").await;
    site.main.by_hand(&[(&path(a), Some(b"{"))]);
    let tip = site.main.tip();
    let refused = refusal(ben.publish().await);
    assert_eq!(
        refused,
        (vec![], vec![(a, "RGS_SHARED_LEFT_OUT".to_owned())])
    );
    assert_eq!(site.main.tip(), tip);
    assert_eq!(ben.now(a).await.unwrap().1, DraftState::Edited);
    assert!(matches!(
        ben.publish().await,
        PublishOutcome::Published { items: 1, .. }
    ));
    let status = ben.register().status().await.unwrap();
    assert_eq!(status.shared.unwrap().left_out, 0);
    assert_eq!(site.main.commit(&tip.unwrap()).files[&path(a)], b"{");
    ana.register().pull().await.unwrap();
    assert_eq!(ana.now(a).await.unwrap().0, "A by Ben");
}

// Scenario: Edge case — two people start in the same empty place (AC 14)
// spec: ordin-desktop/components/RegisterService#RGS-GS-7
#[tokio::test]
async fn two_people_start_in_the_same_empty_place() {
    let site = Site::new();
    let ana = Computer::connected(&site, "Ana").await;
    let ben = Computer::connected(&site, "Ben").await;
    let a = ana.rig.el("application", "A").await;
    let b = ben.rig.el("application", "B").await;
    // Ana's arrives while Ben's is on its way.
    let (tip, repo) = (site.main.tip(), site.main.clone());
    assert_eq!(tip, None);
    ana.publish().await;
    let head = repo.files()["ordin-register.json"].clone();
    assert!(matches!(
        ben.publish().await,
        PublishOutcome::Published { items: 1, .. }
    ));
    let files = site.main.files();
    assert_eq!(files.len(), 3);
    assert_eq!(files["ordin-register.json"], head);
    assert!(files.contains_key(&path(a)) && files.contains_key(&path(b)));
    ana.register().pull().await.unwrap();
    assert_eq!(ana.items().await, ben.items().await);

    // The same with the two pushes at once.
    let site = Site::new();
    let ana = Computer::connected(&site, "Ana").await;
    let ben = Computer::connected(&site, "Ben").await;
    ana.rig.el("application", "A").await;
    ben.rig.el("application", "B").await;
    let (one, two) = tokio::join!(ana.publish(), ben.publish());
    for outcome in [one, two] {
        assert!(matches!(
            outcome,
            PublishOutcome::Published { items: 1, .. }
        ));
    }
    assert_eq!(site.main.files().len(), 3);
    assert_eq!(site.main.log().len(), 2);
}

// Scenario: Error path — read access
// Scenario: Error path — a protected branch (AC 15)
// spec: ordin-desktop/components/RegisterService#RGS_SHARED_READ_ONLY
// spec: ordin-desktop/components/RegisterService#RGS_SHARED_REFUSED
#[tokio::test]
async fn a_push_that_is_not_allowed() {
    let site = Site::new();
    let (ana, ben, [a, b, _]) = two(&site).await;
    ben.rename(a, "A by Ben").await;
    let tip = site.main.tip();
    let before = ben.items().await;
    ben.folders.next_push(Push::Refused);
    assert_eq!(code(ben.try_publish(None).await), "RGS_SHARED_REFUSED");
    ben.folders.next_push(Push::Forbidden);
    assert_eq!(code(ben.try_publish(None).await), "RGS_SHARED_READ_ONLY");
    assert_eq!(ben.rig.count(SENDS).await, 0);
    ben.folders.read_only.store(true, Ordering::SeqCst);
    let asked = ben.folders.asked.lock().unwrap().len();
    assert_eq!(code(ben.try_publish(None).await), "RGS_SHARED_READ_ONLY");
    assert_eq!(ben.folders.asked.lock().unwrap().len(), asked);
    assert_eq!(site.main.tip(), tip);
    assert_eq!(ben.items().await, before);
    ana.rename(b, "B by Ana").await;
    ana.publish().await;
    ben.register().pull().await.unwrap();
    assert_eq!(ben.now(b).await.unwrap().0, "B by Ana");
}

// An item that a colleague's desktop would leave out is not sent.
// spec: ordin-desktop/components/RegisterService#RGS-GS-11
#[tokio::test]
async fn a_planning_record_of_a_target_that_is_gone() {
    let site = Site::new();
    let (ana, ben, [a, ..]) = two(&site).await;
    let target = ana.rig.target("Stage", "2028-12-31").await;
    ana.publish().await;
    ben.register().pull().await.unwrap();
    ana.register().delete(target).await.unwrap();
    ana.publish().await;
    let line = json!({ "kind": "target_line", "target": target, "outcome": "keep", "item": a });
    let line = ben.rig.planned(line).await;
    let refused = refusal(ben.publish().await);
    assert!(refused.0.is_empty());
    assert_eq!(refused.1.len(), 1);
    assert_eq!(refused.1[0].0, line);
}

async fn agent(computer: &Computer, workspace: ordin_types::WorkspaceId) -> PublishOutcome {
    let request = PublishRequest {
        items: None,
        message: "Review by the agent".into(),
    };
    let asker = PublishAsker::Agent {
        run_id: RunId::new(),
        agent_name: "Ordin".into(),
        workspace_id: workspace,
    };
    computer.register().publish(request, asker).await.unwrap()
}

async fn state(computer: &Computer, id: ApprovalId) -> String {
    sqlx::query_scalar("SELECT state FROM register_publish_requests WHERE approval_id = ?")
        .bind(id.to_string())
        .fetch_one(computer.rig.store.sqlite().unwrap())
        .await
        .unwrap()
}

async fn approve(computer: &Computer, id: ApprovalId) {
    let card = computer.rig.approvals.get(id).await.unwrap().card;
    let press = ApprovalPress {
        card_ref: card.buttons.approve,
        decision: PressDecision::Approve,
    };
    let approvals = &computer.rig.approvals;
    approvals
        .decide(press, PressOrigin::LocalScreen)
        .await
        .unwrap();
}

async fn reaches(computer: &Computer, id: ApprovalId, wanted: &str) {
    for _ in 0..200 {
        if state(computer, id).await == wanted && computer.rig.count(SENDS).await == 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("{} is not {wanted}", state(computer, id).await);
}

fn card(outcome: PublishOutcome) -> ApprovalId {
    match outcome {
        PublishOutcome::AwaitingApproval { approval_id } => approval_id,
        other => panic!("{other:?}"),
    }
}

// Scenario: Error path — an agent's publish
// spec: ordin-desktop/components/RegisterService#RGS-GS-13
#[tokio::test]
async fn an_agent_publishes_after_the_approval_only() {
    let site = Site::new();
    let (ana, ben, [a, b, c]) = two(&site).await;
    let workspace = ben.rig.workspace().await;
    let tip = site.main.tip();
    ben.rename(a, "A by an agent").await;
    let first = card(agent(&ben, workspace).await);
    let shown = ben.rig.approvals.get(first).await.unwrap().card;
    assert_eq!(
        shown.where_line,
        "The register in acme/architecture › architecture-register"
    );
    let Some(ApprovalContent::Message { text, .. }) = shown.content else {
        panic!("no text")
    };
    assert!(text.contains("name: A -> A by an agent"), "{text}");
    assert_eq!(site.main.tip(), tip);
    // Editing one of its items withdraws the card.
    ben.rename(a, "A by Ben").await;
    reaches(&ben, first, "withdrawn").await;
    assert_eq!(site.main.tip(), tip);

    let second = card(agent(&ben, workspace).await);
    approve(&ben, second).await;
    for _ in 0..100 {
        if site.main.log().len() == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    reaches(&ben, second, "sent").await;
    assert_eq!(
        site.main.head().message,
        "Review by the agent\n\nPrepared by Ordin and approved"
    );
    assert_eq!(
        *ben.folders.asked.lock().unwrap(),
        [PushAsked::Approval(second)]
    );

    // A get that brings one of its items withdraws the card; one that brings others does not.
    ben.rename(b, "B by an agent").await;
    let third = card(agent(&ben, workspace).await);
    ana.register().pull().await.unwrap();
    ana.rename(c, "C by Ana").await;
    ana.publish().await;
    ben.register().pull().await.unwrap();
    assert_eq!(state(&ben, third).await, "pending");
    ana.rename(b, "B by Ana").await;
    ana.publish().await;
    ben.register().pull().await.unwrap();
    assert_eq!(state(&ben, third).await, "withdrawn");
    // A conflict is met before the person is asked.
    assert_eq!(refusal(agent(&ben, workspace).await), (vec![b], vec![]));

    // Refused by the host: the request says so, and the change is still here.
    let theirs = FieldChoice {
        field: "name".into(),
        choice: Choice::Edit {
            value: Value::from("B of both"),
        },
    };
    ben.register().resolve(b, vec![theirs]).await.unwrap();
    let fourth = card(agent(&ben, workspace).await);
    ben.folders.next_push(Push::Refused);
    approve(&ben, fourth).await;
    reaches(&ben, fourth, "refused").await;
    assert_eq!(ben.now(b).await.unwrap().1, DraftState::Edited);
}

// 5,000 elements and 10,000 relations, 100 changes published and got (AC 25).
// spec: ordin-desktop/components/RegisterService#RGS-GS-11
#[tokio::test]
async fn publishing_and_getting_of_the_large_register() {
    let site = Site::new();
    let ana = Computer::connected(&site, "Ana").await;
    let pool = ana.rig.store.sqlite().unwrap();
    let types = ["application", "it_component"];
    let mut ids: Vec<Vec<RegisterItemId>> = Vec::new();
    for (t, of) in types.into_iter().enumerate() {
        ids.push(Vec::new());
        for n in 0..2_500 {
            let id = if n == 0 {
                ana.rig.el(of, "first").await
            } else {
                RegisterItemId::new()
            };
            ids[t].push(id);
        }
    }
    let uses = ana.rig.relate("uses", ids[0][0], ids[1][0]).await.unwrap();
    // The other rows are copies of the first of each kind.
    let mut tx = pool.begin().await.unwrap();
    for of in &ids {
        for (n, id) in of.iter().enumerate().skip(1) {
            copy(
                &mut tx,
                of[0],
                *id,
                &[("$.name", format!("Item {n}"))],
                [None; 2],
            )
            .await;
        }
    }
    for n in 1..10_000_usize {
        let (from, to) = (ids[0][n % 2_500], ids[1][(n + n / 2_500 * 7) % 2_500]);
        let ends = [("$.from", from.to_string()), ("$.to", to.to_string())];
        copy(
            &mut tx,
            uses.relation.id,
            RegisterItemId::new(),
            &ends,
            [Some(from), Some(to)],
        )
        .await;
    }
    tx.commit().await.unwrap();
    while ana.register().status().await.unwrap().changes > 0 {
        ana.publish().await;
    }
    assert_eq!(site.main.files().len(), 15_001);
    let ben = Computer::connected(&site, "Ben").await;
    let (mut sent, mut got) = (Vec::new(), Vec::new());
    for round in 0..20 {
        for id in &ids[0][round * 100..(round + 1) * 100] {
            ana.rename(*id, &format!("Round {round}")).await;
        }
        let started = std::time::Instant::now();
        assert!(matches!(
            ana.publish().await,
            PublishOutcome::Published { items: 100, .. }
        ));
        sent.push(started.elapsed());
        let started = std::time::Instant::now();
        assert_eq!(ben.register().pull().await.unwrap().updated, 100);
        got.push(started.elapsed());
    }
    let started = std::time::Instant::now();
    let shared = json!({ "tier": "shared" });
    let shared = serde_json::from_value(shared).unwrap();
    ben.register().search(shared).await.unwrap();
    let read = started.elapsed();
    sent.sort();
    got.sort();
    println!(
        "publish p95 {:?}, get p95 {:?}, first shared read {read:?}",
        sent[18], got[18]
    );
    assert!(sent[18] <= Duration::from_secs(2), "{sent:?}");
    assert!(got[18] <= Duration::from_secs(2), "{got:?}");
}

/// A new item like `of`, with some members of its body and the ends of a relation set.
async fn copy(
    tx: &mut sqlx::SqliteConnection,
    of: RegisterItemId,
    id: RegisterItemId,
    set: &[(&str, String)],
    [from, to]: [Option<RegisterItemId>; 2],
) {
    let text = |id: Option<RegisterItemId>| id.map(|id| id.to_string());
    let mut body = "json_set(body, '$.id', ?1".to_owned();
    for n in 0..set.len() {
        body.push_str(&format!(", ?{}, ?{}", 5 + n * 2, 6 + n * 2));
    }
    let sql = format!(
        "INSERT INTO register_items (register_id, id, item_kind, core_type, rel_kind, rel_from, rel_to, body, state, base_revision, version, provenance, updated_at) \
         SELECT register_id, ?1, item_kind, core_type, rel_kind, ?2, ?3, {body}), state, base_revision, version, provenance, updated_at \
         FROM register_items WHERE id = ?4"
    );
    let mut insert = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(id.to_string())
        .bind(text(from))
        .bind(text(to))
        .bind(of.to_string());
    for (at, value) in set {
        insert = insert.bind((*at).to_owned()).bind(value.clone());
    }
    insert.execute(tx).await.unwrap();
}
