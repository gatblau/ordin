//! TW-SY-29 and TW-SY-30 (amendment 2026-12-14, decision 118): a team workspace's principles and
//! boundaries travel in its description; the autonomy switch never does.

use super::support::*;
use super::team::shared;
use crate::files::{self, TeamPrinciplesEntry, TeamWorkspaceFile};
use crate::model::TeamActivityKind;

fn description(host: &Host) -> TeamWorkspaceFile {
    files::parse_description(&host.file(files::DESCRIPTION_FILE).expect("description"))
        .expect("readable")
}

fn set_here(rig: &Rig, principles: &[&str], boundaries: &[&str], on: bool) {
    rig.workspaces.state.lock().unwrap().principles.insert(
        rig.ws,
        (
            principles.iter().map(|s| (*s).to_owned()).collect(),
            boundaries.iter().map(|s| (*s).to_owned()).collect(),
            on,
        ),
    );
}

fn here(rig: &Rig) -> (Vec<String>, Vec<String>, bool) {
    rig.workspaces.state.lock().unwrap().principles[&rig.ws].clone()
}

/// Priya's commit of the description with these lists.
fn priya_sets(rig: &Rig, principles: &[&str], boundaries: &[&str]) {
    let mut d = description(&rig.host);
    d.principles = Some(TeamPrinciplesEntry {
        principles: principles.iter().map(|s| (*s).to_owned()).collect(),
        boundaries: boundaries.iter().map(|s| (*s).to_owned()).collect(),
        changed_by: "priya-shah".into(),
        changed_at: ordin_types::time::Timestamp::now(),
    });
    d.format = files::description_format(d.principles.as_ref());
    rig.host.commit(
        &[(files::DESCRIPTION_FILE, Some(&files::render(&d)))],
        "Priya Shah (priya-shah)",
    );
}

async fn share(rig: &Rig) {
    let p = rig.share().await.expect("share");
    rig.approve(&p).await;
}

async fn replaced(rig: &Rig) -> Vec<(Option<String>, Option<String>)> {
    rig.service
        .activity(rig.ws, None)
        .await
        .unwrap()
        .items
        .into_iter()
        .filter(|i| {
            i.kind == TeamActivityKind::Replaced
                && i.change.as_deref() == Some("principles_changed")
        })
        .map(|i| (i.by, i.replaced_by))
        .collect()
}

// Scenario: Happy path — the lists round-trip through the description
#[tokio::test]
async fn happy_path_the_lists_round_trip_through_the_description() {
    let (rig, _, _) = shared().await;
    set_here(
        &rig,
        &["Customers first", "Cheapest wins"],
        &["No spend over 100"],
        false,
    );
    share(&rig).await;
    let d = description(&rig.host);
    assert_eq!(d.format, 2);
    let p = d.principles.expect("principles shared");
    assert_eq!(p.principles, ["Customers first", "Cheapest wins"]);
    assert_eq!(p.boundaries, ["No spend over 100"]);
    let text = String::from_utf8(rig.host.file(files::DESCRIPTION_FILE).unwrap()).unwrap();
    assert!(
        !text.contains("autonomy"),
        "the switch is never written: {text}"
    );
}

// Scenario: Edge case — a description from before this amendment
#[tokio::test]
async fn edge_case_a_description_from_before_this_amendment() {
    let (rig, _, _) = shared().await;
    let d = description(&rig.host);
    assert_eq!(d.format, 1, "no lists, so the plain format");
    assert!(d.principles.is_none());
    // A format 2 description with no lists, or a list text over 300 characters, is unreadable.
    let mut bad = d.clone();
    bad.format = 2;
    assert!(!files::description_ok(&bad));
    let mut long = d;
    long.principles = Some(TeamPrinciplesEntry {
        principles: vec!["x".repeat(301)],
        boundaries: vec![],
        changed_by: "priya-shah".into(),
        changed_at: ordin_types::time::Timestamp::now(),
    });
    long.format = 2;
    assert!(!files::description_ok(&long));
}

// Scenario: Happy path — a colleague's lists are taken
#[tokio::test]
async fn happy_path_a_colleagues_lists_are_taken_and_the_switch_stays() {
    let (rig, _, _) = shared().await;
    set_here(&rig, &[], &[], false);
    priya_sets(&rig, &["Safety first"], &["Never email customers"]);
    rig.get().await.unwrap();
    let (p, b, on) = here(&rig);
    assert_eq!(p, ["Safety first"]);
    assert_eq!(b, ["Never email customers"]);
    assert!(!on, "syncing never turns the switch on or off");
    assert!(
        replaced(&rig).await.is_empty(),
        "nothing of mine was replaced"
    );
}

// Scenario: Edge case — the first sync finds the team's lists
#[tokio::test]
async fn edge_case_the_first_sync_finds_the_teams_lists() {
    let (rig, _, _) = shared().await;
    set_here(&rig, &["B"], &[], true);
    priya_sets(&rig, &["A"], &[]);
    rig.get().await.unwrap();
    assert_eq!(
        here(&rig).0,
        ["A"],
        "the team's lists win at the first sync"
    );
    let r = replaced(&rig).await;
    assert_eq!(r.len(), 1, "{r:?}");
    assert_eq!(r[0].1.as_deref(), Some("priya-shah"));
}

// Scenario: Edge case — both changed
#[tokio::test]
async fn edge_case_both_changed_the_later_share_wins() {
    let (rig, _, _) = shared().await;
    set_here(&rig, &["S"], &[], true);
    share(&rig).await;
    priya_sets(&rig, &["R"], &[]);
    set_here(&rig, &["L"], &[], true);
    rig.get().await.unwrap();
    assert_eq!(
        here(&rig).0,
        ["L"],
        "this person's lists are kept and shared next"
    );
    let r = replaced(&rig).await;
    assert_eq!(r.len(), 1, "{r:?}");
    assert_eq!(r[0].0.as_deref(), Some("priya-shah"));
    share(&rig).await;
    assert_eq!(description(&rig.host).principles.unwrap().principles, ["L"]);
}
