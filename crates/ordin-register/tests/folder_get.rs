//! Connecting a register to a folder of a repository, getting from it, stopping, and reading the shared
//! tier (RegisterService.md RGS-GS-1 to RGS-GS-10 and RGS-GS-14 to RGS-GS-17).

mod support;

use std::sync::atomic::Ordering;

use ordin_register::{
    Choice, FieldChoice, ListPlanning, Need, NeighboursRequest, ReportKey, ReportRequest,
    SearchRequest,
};
use ordin_types::domain::register::{DraftState, RegisterAt, SharedAccess, Tier};
use ordin_types::RegisterItemId;
use serde_json::{json, Value};
use support::folders::{Site, ADDRESS, OTHER};
use support::pair::{changed, code, everything, path, published, Computer};

/// The status without the time of the last look.
async fn codes(computer: &Computer) -> Vec<(String, Option<String>, String)> {
    let left = computer.register().left_out().await.unwrap();
    left.into_iter().map(|l| (l.path, l.name, l.code)).collect()
}

// Scenario: Happy path — a round trip (AC 1)
// Scenario: Happy path — the same bytes (AC 3)
// spec: ordin-desktop/components/RegisterService#RGS-GS-2
// spec: ordin-desktop/components/RegisterService#RGS-GS-5
#[tokio::test]
async fn a_round_trip_of_every_kind() {
    let site = Site::new();
    let ana = Computer::connected(&site, "Ana").await;
    everything(&ana.rig).await;
    let sent = ana.items().await.len();
    assert_eq!(ana.publish().await, published(1, sent as u32));

    let ben = Computer::connected(&site, "Ben").await;
    assert_eq!(ana.states().await, ["clean"]);
    assert_eq!(ben.items().await, ana.items().await);
    let status = ben.register().status().await.unwrap();
    assert_eq!((status.changes, status.conflicts), (0, 0));
    let shared = status.shared.unwrap();
    assert_eq!(shared.label, "acme/architecture › architecture-register");
    assert_eq!(
        (shared.left_out, shared.newer, shared.confirming),
        (0, false, false)
    );
    assert_eq!(shared.trouble, None);
    assert_eq!(shared.as_of, status.last_pull);
    let list = ben.rig.registers.list().await.unwrap();
    assert_eq!(list[0].shared.as_deref(), Some(shared.label.as_str()));

    // Another computer that holds the same writes the same files, byte for byte.
    let files = site.main.files();
    let second = Site::new();
    let export = ana.register().export_file().await.unwrap().bytes;
    let cem = Computer::connected(&second, "Cem").await;
    let read = cem.register().read_import(export).await.unwrap();
    let import = cem.register().apply_import(read.import_id, false).await;
    import.unwrap();
    cem.publish().await;
    let mut theirs = second.main.files();
    let mut ours = files.clone();
    assert_ne!(
        ours.remove("ordin-register.json"),
        theirs.remove("ordin-register.json")
    );
    // Where it came from is not in the file, so an import is no difference.
    assert_eq!(
        ours.keys().collect::<Vec<_>>(),
        theirs.keys().collect::<Vec<_>>()
    );
    for (path, bytes) in &ours {
        assert_eq!(
            String::from_utf8_lossy(bytes),
            String::from_utf8_lossy(&theirs[path]),
            "{path}"
        );
    }

    // Publishing with no changes adds no commit.
    assert_eq!(code(ben.try_publish(None).await), "RGS_STATE_TRANSITION");
    assert_eq!(site.main.log().len(), 1);
}

// spec: ordin-desktop/components/RegisterService#RGS-GS-2
#[tokio::test]
async fn the_file_of_an_element_is_the_one_of_the_example() {
    let site = Site::new();
    let ana = Computer::connected(&site, "Ana").await;
    let id = ana.rig.el("application", "Billing").await;
    ana.rig
        .edit(
            id,
            json!({ "core_type": "application", "name": "Billing", "criticality": "high" }),
        )
        .await
        .unwrap();
    ana.publish().await;
    let files = site.main.files();
    let expected = format!(
        r#"{{
  "item": {{
    "core_type": "application",
    "criticality": "high",
    "description": "",
    "external_links": [],
    "extra": {{}},
    "id": "{id}",
    "lifecycle": [],
    "name": "Billing",
    "provenance": {{
      "source": "shared"
    }},
    "status": "active",
    "tags": []
  }},
  "kind": "element"
}}
"#
    );
    assert_eq!(String::from_utf8_lossy(&files[&path(id)]), expected);
    let head: Value = serde_json::from_slice(&files["ordin-register.json"]).unwrap();
    assert_eq!(head["format"], "ordin-register-folder");
    assert_eq!(head["version"], 1);
    assert_eq!(head["name"], "My architecture");
}

// Scenario: Happy path — connecting a register that has items
// spec: ordin-desktop/components/RegisterService#RGS-GS-4
// spec: ordin-desktop/components/RegisterService#RGS-GS-5
#[tokio::test]
async fn connecting_a_register_that_has_items() {
    let site = Site::new();
    let ana = Computer::connected(&site, "Ana").await;
    let (same, other) = (
        ana.rig.el("application", "Same").await,
        ana.rig.el("application", "Other").await,
    );
    ana.publish().await;

    let ben = Computer::new(&site, "Ben").await;
    let look = ben.rig.registers.look_at_folder(ADDRESS).await.unwrap();
    let holds = look.holds.unwrap();
    assert_eq!((holds.name.as_str(), holds.items), ("My architecture", 2));
    assert_eq!(look.access, SharedAccess::ReadWrite);
    assert_eq!(look.used_by, None);
    let before = ben.whole().await;
    // The same items by their ids, one with other content, and one of the same name that is another item.
    let export = ana.register().export_file().await.unwrap().bytes;
    let read = ben.register().read_import(export).await.unwrap();
    ben.register()
        .apply_import(read.import_id, false)
        .await
        .unwrap();
    assert_ne!(ben.whole().await, before);
    ben.rename(other, "Other by Ben").await;
    let named = ben.rig.el("application", "Same").await;
    let status = ben.register().connect_folder(ADDRESS).await.unwrap();
    assert_eq!((status.changes, status.conflicts), (1, 1));
    assert_eq!(
        ben.now(same).await,
        Some(("Same".into(), DraftState::Clean, Some(1)))
    );
    let conflicting = ben.now(other).await.unwrap();
    assert_eq!(
        (conflicting.0.as_str(), conflicting.1),
        ("Other by Ben", DraftState::Conflicting)
    );
    assert_eq!(
        ben.now(named).await,
        Some(("Same".into(), DraftState::New, None))
    );
    // Connected already: the same status, and nobody is asked twice.
    assert_eq!(
        ben.register()
            .connect_folder(ADDRESS)
            .await
            .unwrap()
            .conflicts,
        1
    );

    // Settled for theirs, there is nothing left to publish of it.
    let theirs = |field: &str| FieldChoice {
        field: field.into(),
        choice: Choice::TakeTheirs,
    };
    ben.register()
        .resolve(other, vec![theirs("name")])
        .await
        .unwrap();
    assert_eq!(ben.publish().await, published(2, 2));
    assert_eq!(ben.states().await, ["clean"]);
}

// Behaviour: after a failed connection the database is equal to the one before it.
// Error Table: an address that is none, no sign-in at hand, a newer version, a file that is not ours, read access
// spec: ordin-desktop/components/RegisterService#RGS-GS-5
#[tokio::test]
async fn a_connection_that_fails_changes_nothing() {
    let site = Site::new();
    let ana = Computer::connected(&site, "Ana").await;
    ana.rig.el("application", "A").await;
    ana.publish().await;
    let ben = Computer::new(&site, "Ben").await;
    ben.rig.el("application", "B").await;
    let before = ben.whole().await;
    let connect = |address| ben.register().connect_folder(address);

    assert_eq!(code(connect("nowhere").await), "RGS_SHARED_ADDRESS");
    ben.folders.is_offline(true);
    assert_eq!(code(connect(ADDRESS).await), "RGS_SHARED_UNREACHABLE");
    ben.folders.is_offline(false);
    ben.folders.read_only.store(true, Ordering::SeqCst);
    // Nothing there to read, and nothing may be written.
    assert_eq!(code(connect(OTHER).await), "RGS_SHARED_READ_ONLY");
    let good = site.main.files()["ordin-register.json"].clone();
    for (head, expected) in [
        (&b"{"[..], "RGS_SHARED_UNREADABLE"),
        (
            b"{\"format\":\"other\",\"version\":1}",
            "RGS_SHARED_UNREADABLE",
        ),
        (
            b"{\"format\":\"ordin-register-folder\",\"version\":1,\"name\":\"\"}",
            "RGS_SHARED_UNREADABLE",
        ),
        (
            b"{\"format\":\"ordin-register-folder\",\"version\":2,\"new\":1}",
            "RGS_SHARED_TOO_NEW",
        ),
    ] {
        site.main.by_hand(&[("ordin-register.json", Some(head))]);
        assert_eq!(code(connect(ADDRESS).await), expected);
        let look = ben.rig.registers.look_at_folder(ADDRESS).await;
        assert_eq!(code(look), expected);
    }
    site.main.by_hand(&[("ordin-register.json", Some(&good))]);
    assert_eq!(ben.whole().await, before);
    // With read access a register that is there can be read.
    let status = connect(ADDRESS).await.unwrap();
    assert_eq!(status.shared.unwrap().access, SharedAccess::ReadOnly);
}

// Scenario: Error path — a second register for the place (AC 17)
// spec: ordin-desktop/components/RegisterService#RGS-GS-1
#[tokio::test]
async fn a_place_has_one_register_of_a_computer() {
    let site = Site::new();
    let ana = Computer::connected(&site, "Ana").await;
    ana.rig.el("application", "A").await;
    ana.publish().await;
    let second = ana.rig.registers.create("Second".into(), None).await;
    let second = second.unwrap();
    let at = ana.rig.registers.look_at_folder(ADDRESS).await.unwrap();
    assert_eq!(at.used_by.unwrap().id, ana.register().id());
    let at = RegisterAt::Named {
        register: second.id,
    };
    let register = ana.rig.registers.at(at, Need::SetUp).await.unwrap();
    // In whatever case the address is written.
    let refused = register
        .connect_folder("https://github.com/ACME/Architecture")
        .await;
    let refused = refused.unwrap_err();
    assert!(
        matches!(&refused, ordin_register::RegisterError::FolderTaken { name } if name == "My architecture"),
        "{refused:?}"
    );
    assert_eq!(code::<()>(Err(refused)), "RGS_FOLDER_TAKEN");
}

// Scenario: Edge case — a colleague deletes what was edited here (AC 9)
// spec: ordin-desktop/components/RegisterService#RGS-GS-10
#[tokio::test]
async fn an_edit_here_meets_a_change_and_a_deletion_there() {
    let site = Site::new();
    let ana = Computer::connected(&site, "Ana").await;
    let mut ids = Vec::new();
    for name in ["Changed", "Deleted", "Left", "Gone", "Both"] {
        ids.push(ana.rig.el("application", name).await);
    }
    ana.publish().await;
    let ben = Computer::connected(&site, "Ben").await;
    ana.rename(ids[0], "Changed by Ana").await;
    ana.rename(ids[2], "Left by Ana").await;
    for id in [ids[1], ids[3], ids[4]] {
        ana.register().delete(id).await.unwrap();
    }
    assert_eq!(ana.publish().await, published(2, 5));

    ben.rename(ids[0], "Changed by Ben").await;
    ben.rename(ids[1], "Deleted by Ana").await;
    ben.register().delete(ids[4]).await.unwrap();
    let got = ben.register().pull().await.unwrap();
    assert_eq!((got.updated, got.new_conflicts, got.left_out), (3, 2, 0));
    assert_eq!(got.revision.0, 2);
    let now = |id| ben.now(id);
    let mine = |name: &str| Some((name.to_owned(), DraftState::Conflicting, Some(1)));
    assert_eq!(now(ids[0]).await, mine("Changed by Ben"));
    assert_eq!(now(ids[1]).await, mine("Deleted by Ana"));
    assert_eq!(
        now(ids[2]).await,
        Some(("Left by Ana".into(), DraftState::Clean, Some(2)))
    );
    assert_eq!(now(ids[3]).await, None);
    assert_eq!(now(ids[4]).await, None);

    // Nothing new: only the time of the last get is written.
    let status = ben.register().status().await.unwrap();
    let got = ben.register().pull().await.unwrap();
    assert_eq!((got.updated, got.new_conflicts), (0, 0));
    assert_eq!(got.revision.0, 2);
    let after = ben.register().status().await.unwrap();
    assert!(after.last_pull > status.last_pull);
    assert_eq!(after.conflicts, 2);
}

// Scenario Outline: Error path — a file that was changed by hand (AC 11)
// spec: ordin-desktop/components/RegisterService#RGS-GS-8
// spec: ordin-desktop/components/RegisterService#RGS-GS-9
#[tokio::test]
async fn a_file_that_is_broken_is_left_out_and_the_rest_comes() {
    let site = Site::new();
    let ana = Computer::connected(&site, "Ana").await;
    let good = ana.rig.el("application", "Good").await;
    let bad = ana.rig.el("application", "Bad").await;
    let database = ana.rig.el("it_component", "Database").await;
    let uses = ana.rig.relate("uses", bad, database).await.unwrap();
    let uses = uses.relation.id;
    ana.publish().await;
    let start = site.main.files();
    let ben = Computer::connected(&site, "Ben").await;
    let last_good = ben.items().await;

    let of = path(bad);
    let relation = path(uses).replace("elements/", "relations/");
    let large = vec![b' '; 1024 * 1024 + 1];
    let elsewhere = format!("elements/zz/{bad}.json");
    let unknown = changed(&start, &of, "colour", json!("red"));
    let lacking = {
        let mut file: Value = serde_json::from_slice(&start[&of]).unwrap();
        file["item"].as_object_mut().unwrap().remove("name");
        serde_json::to_vec(&file).unwrap()
    };
    let wrong = changed(&start, &relation, "kind", json!("realises"));
    let nameless = changed(&start, &of, "name", json!(""));
    let loose = changed(&start, &relation, "to", json!(RegisterItemId::new()));
    type Change<'a> = (&'a str, Option<&'a [u8]>);
    let faults: [(&[Change], &str, &str); 8] = [
        (&[(&of, Some(b"{ not json"))], &of, "RGS_FILE_UNREADABLE"),
        (&[(&of, Some(&unknown))], &of, "RGS_FILE_UNREADABLE"),
        (&[(&of, Some(&lacking))], &of, "RGS_FILE_UNREADABLE"),
        (&[(&of, Some(&large))], &of, "RGS_FILE_TOO_LARGE"),
        (
            &[(&of, None), (&elsewhere, Some(&start[&of]))],
            &elsewhere,
            "RGS_FILE_NAME",
        ),
        (
            &[(&relation, Some(&wrong))],
            &relation,
            "RGS_RELATION_NOT_ALLOWED",
        ),
        (&[(&relation, Some(&loose))], &relation, "RGS_NOT_FOUND"),
        (&[(&of, Some(&nameless))], &of, "RGS_CORE_FIELD_VALUE"),
    ];
    for (n, (changes, shown, expected)) in faults.into_iter().enumerate() {
        let name = format!("Good {n}");
        let better = changed(&start, &path(good), "name", json!(name));
        let mut changes = changes.to_vec();
        let good_path = path(good);
        changes.push((&good_path, Some(&better)));
        site.main.by_hand(&changes);
        let got = ben.register().pull().await.unwrap();
        assert_eq!((got.updated, got.left_out), (1, 1), "{n} {expected}");
        let left = codes(&ben).await;
        assert_eq!(left.len(), 1);
        assert_eq!((left[0].0.as_str(), left[0].2.as_str()), (shown, expected));
        let called = if shown == relation {
            "Bad uses Database"
        } else {
            "Bad"
        };
        assert_eq!(left[0].1.as_deref(), Some(called));
        assert_eq!(ben.now(good).await.unwrap().0, name);
        assert_eq!(
            ben.now(bad).await,
            Some(("Bad".into(), DraftState::Clean, Some(1)))
        );
        let status = ben.register().status().await.unwrap();
        assert_eq!(status.shared.unwrap().left_out, 1);

        // Put right, it leaves the list.
        let mut back: Vec<Change> = vec![(&good_path, Some(&better))];
        back.push((&elsewhere, None));
        back.push((&of, Some(&start[&of])));
        back.push((&relation, Some(&start[&relation])));
        site.main.by_hand(&back);
        assert_eq!(ben.register().pull().await.unwrap().left_out, 0);
        assert!(codes(&ben).await.is_empty());
    }
    site.main.link(&of);
    ben.register().pull().await.unwrap();
    assert_eq!(codes(&ben).await[0].2, "RGS_FILE_UNREADABLE");
    let files: Vec<_> = start
        .iter()
        .map(|(p, b)| (p.as_str(), Some(b.as_slice())))
        .collect();
    site.main.by_hand(&files);
    ben.register().pull().await.unwrap();
    assert_eq!(ben.items().await, last_good);
    // Another form of the same content is the same content, and other files are nobody's business.
    let value: Value = serde_json::from_slice(&start[&of]).unwrap();
    let short = serde_json::to_vec(&value).unwrap();
    site.main
        .by_hand(&[(&of, Some(&short)), ("README.md", Some(b"Hello"))]);
    let got = ben.register().pull().await.unwrap();
    assert_eq!((got.updated, got.left_out), (0, 0));
}

// An item that another needs takes that one out too, and both come when it is put right.
// spec: ordin-desktop/components/RegisterService#RGS-GS-9
#[tokio::test]
async fn what_needs_a_broken_item_is_left_out_with_it() {
    let site = Site::new();
    let ana = Computer::connected(&site, "Ana").await;
    ana.rig.el("application", "First").await;
    ana.publish().await;
    let ben = Computer::connected(&site, "Ben").await;
    let above = ana.rig.el("business_capability", "Above").await;
    let below = json!({ "core_type": "business_capability", "name": "Below", "parent": above });
    let below = ana.rig.element(below).await.unwrap().element.id;
    ana.publish().await;
    let whole = site.main.files();
    site.main.by_hand(&[(&path(above), Some(b"[]"))]);
    let got = ben.register().pull().await.unwrap();
    assert_eq!((got.updated, got.left_out), (0, 2));
    assert_eq!(ben.now(below).await, None);
    let left: Vec<String> = codes(&ben).await.into_iter().map(|l| l.2).collect();
    assert!(left.contains(&"RGS_FILE_UNREADABLE".to_owned()), "{left:?}");
    site.main
        .by_hand(&[(&path(above), Some(&whole[&path(above)]))]);
    let got = ben.register().pull().await.unwrap();
    assert_eq!((got.updated, got.left_out), (2, 0));
}

// Scenario: Error path — a newer version (AC 12)
// Scenario: Error path — the folder was emptied
// spec: ordin-desktop/components/RegisterService#RGS-GS-7
#[tokio::test]
async fn an_emptied_replaced_or_newer_folder_takes_nothing_away() {
    let site = Site::new();
    let ana = Computer::connected(&site, "Ana").await;
    ana.rig.el("application", "A").await;
    ana.publish().await;
    let ben = Computer::connected(&site, "Ben").await;
    let mine = ben.rig.el("application", "B").await;
    let files = site.main.files();
    let before = ben.items().await;
    let newer = b"{\"format\":\"ordin-register-folder\",\"version\":2}";
    let mut with = files.clone();
    with.insert("ordin-register.json".into(), newer.to_vec());
    let another = Site::new();
    let cem = Computer::connected(&another, "Cem").await;
    cem.rig.el("application", "C").await;
    cem.publish().await;
    for (now, expected) in [
        (Default::default(), "RGS_SHARED_GONE"),
        (another.main.files(), "RGS_SHARED_GONE"),
        (with, "RGS_SHARED_TOO_NEW"),
    ] {
        site.main.replace(site.main.tip(), now);
        let tip = site.main.tip();
        assert_eq!(code(ben.register().pull().await), expected);
        assert_eq!(code(ben.try_publish(None).await), expected);
        assert_eq!(site.main.tip(), tip);
        assert_eq!(ben.items().await, before);
        let status = ben.register().status().await.unwrap();
        assert_eq!(status.shared.unwrap().trouble.as_deref(), Some(expected));
    }
    site.main.replace(site.main.tip(), files);
    ben.register().pull().await.unwrap();
    let status = ben.register().status().await.unwrap();
    assert_eq!(status.shared.unwrap().trouble, None);
    assert_eq!(ben.now(mine).await.unwrap().1, DraftState::New);
}

// Scenario: Edge case — the history was rewritten (AC 13)
// spec: ordin-desktop/components/RegisterService#RGS-GS-7
#[tokio::test]
async fn a_history_that_was_rewritten() {
    let site = Site::new();
    let ana = Computer::connected(&site, "Ana").await;
    let (a, b) = (
        ana.rig.el("application", "A").await,
        ana.rig.el("application", "B").await,
    );
    ana.publish().await;
    let ben = Computer::connected(&site, "Ben").await;
    ben.rename(b, "B by Ben").await;
    let mut files = site.main.files();
    let new = changed(&files, &path(a), "name", json!("A anew"));
    files.insert(path(a), new);
    site.main.replace(None, files);
    let got = ben.register().pull().await.unwrap();
    assert_eq!((got.updated, got.new_conflicts), (1, 0));
    assert_eq!(ben.now(a).await.unwrap().0, "A anew");
    assert_eq!(
        ben.now(b).await,
        Some(("B by Ben".into(), DraftState::Edited, Some(1)))
    );
    assert_eq!(ben.publish().await, published(3, 1));
}

fn search(states: Vec<DraftState>) -> SearchRequest {
    let request = json!({ "tier": "shared", "states": states });
    serde_json::from_value(request).unwrap()
}

// Scenario: Edge case — no network (AC 16)
// spec: ordin-desktop/components/RegisterService#RGS-GS-14
#[tokio::test]
async fn the_shared_tier_is_read_without_a_network() {
    let site = Site::new();
    let ana = Computer::connected(&site, "Ana").await;
    let register = ana.register();
    assert_eq!(
        register.search(search(vec![])).await.unwrap().items.len(),
        0
    );
    let app = ana.rig.el("application", "One").await;
    let database = ana.rig.el("it_component", "Database").await;
    ana.rig.relate("uses", app, database).await.unwrap();
    ana.rig.target("Stage", "2028-12-31").await;
    ana.publish().await;
    ana.rename(app, "Two").await;
    ana.publish().await;
    ana.register().delete(database).await.unwrap();
    ana.publish().await;
    ana.rename(app, "Not published").await;
    ana.folders.is_offline(true);
    let fetches = ana.folders.fetches.load(Ordering::SeqCst);

    let found = register.search(search(vec![])).await.unwrap().items;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].element.name, "Two");
    assert_eq!(
        (found[0].tier, found[0].meta.is_none()),
        (Tier::Shared, true)
    );
    assert_eq!(found[0].revision.map(|r| r.0), Some(2));
    let none = register.search(search(vec![DraftState::New])).await;
    assert!(none.unwrap().items.is_empty());
    let detail = register.get(Tier::Shared, app).await.unwrap();
    assert_eq!(detail.element.element.name, "Two");
    assert!(detail.relations.is_empty());
    assert_eq!(
        code(register.get(Tier::Shared, database).await),
        "RGS_NOT_FOUND"
    );
    let around = json!({ "tier": "shared", "id": app, "direction": "both", "depth": 1 });
    let around: NeighboursRequest = serde_json::from_value(around).unwrap();
    let around = register.neighbours(around).await.unwrap();
    assert_eq!(around.revision.map(|r| r.0), Some(3));
    let targets = json!({ "tier": "shared", "kind": "target" });
    let targets: ListPlanning = serde_json::from_value(targets).unwrap();
    let targets = register.list_planning(targets).await.unwrap().items;
    assert_eq!(targets.len(), 1);
    let target = targets[0].record.id();
    let target = register.get_planning(Tier::Shared, target).await.unwrap();
    assert_eq!(target.record.tier, Tier::Shared);

    // The versions are those of the file in the copy of the repository.
    let history = register.history(Tier::Shared, app, None, None).await;
    let history = history.unwrap();
    let names: Vec<_> = history
        .versions
        .iter()
        .map(|v| (v.version, v.body["name"].clone()))
        .collect();
    assert_eq!(names, [(1, json!("One")), (2, json!("Two"))]);
    assert!(history.versions[0].recorded_to.is_some());
    assert!(history.versions[1].recorded_to.is_none());

    let report = |key, params: Value| ReportRequest {
        tier: Tier::Shared,
        key,
        params: params.as_object().unwrap().clone(),
    };
    let changes = |from: i64, to: i64| {
        register.report(report(
            ReportKey::Changes,
            json!({ "from": from, "to": to }),
        ))
    };
    let answer = changes(1, 3).await.unwrap();
    assert_eq!(answer.revision.map(|r| r.0), Some(3));
    let shown = serde_json::to_string(&answer.figures).unwrap();
    assert!(shown.contains("Two"), "{shown}");
    assert!(shown.contains("Database"), "{shown}");
    for (from, to, at) in [(0, 3, "from"), (1, 9, "to")] {
        let refused = changes(from, to).await.unwrap_err();
        assert!(
            matches!(&refused, ordin_register::RegisterError::ReportParam { at: found } if found == at),
            "{refused:?}"
        );
    }
    register
        .report(report(ReportKey::Portfolio, json!({})))
        .await
        .unwrap();
    assert_eq!(ana.folders.fetches.load(Ordering::SeqCst), fetches);

    assert_eq!(code(register.pull().await), "RGS_SHARED_UNREACHABLE");
    assert_eq!(code(ana.try_publish(None).await), "RGS_SHARED_UNREACHABLE");
    let status = register.status().await.unwrap();
    assert_eq!(
        status.shared.unwrap().trouble.as_deref(),
        Some("RGS_SHARED_UNREACHABLE")
    );
    let alone = Computer::new(&site, "Ben").await;
    assert_eq!(
        code(alone.register().search(search(vec![])).await),
        "RGS_NOT_CONNECTED"
    );
    assert_eq!(code(alone.register().pull().await), "RGS_NOT_CONNECTED");
    assert_eq!(code(alone.register().left_out().await), "RGS_NOT_CONNECTED");
}

// Scenario: Happy path — sharing is stopped
// spec: ordin-desktop/components/RegisterService#RGS-GS-6
#[tokio::test]
async fn sharing_is_stopped_and_every_item_stays() {
    let site = Site::new();
    let ana = Computer::connected(&site, "Ana").await;
    let mut ids = Vec::new();
    for name in ["Clean", "Edited", "Conflicting", "Deleted"] {
        ids.push(ana.rig.el("application", name).await);
    }
    let target = ana.rig.target("Stage", "2028-12-31").await;
    ana.publish().await;
    let ben = Computer::connected(&site, "Ben").await;
    ana.rename(ids[2], "By Ana").await;
    ana.publish().await;
    ben.rename(ids[1], "Edited by Ben").await;
    ben.rename(ids[2], "By Ben").await;
    ben.register().delete(ids[3]).await.unwrap();
    ben.register().pull().await.unwrap();
    let files = site.main.files();
    let status = ben.register().stop_sharing().await.unwrap();
    assert_eq!((status.changes, status.conflicts), (4, 0));
    assert_eq!((status.shared, status.shared_revision), (None, None));
    assert_eq!(ben.states().await, ["new"]);
    for (id, name) in ids.iter().zip(["Clean", "Edited by Ben", "By Ben"]) {
        assert_eq!(
            ben.now(*id).await,
            Some((name.into(), DraftState::New, None))
        );
    }
    assert_eq!(ben.now(ids[3]).await, None);
    ben.register()
        .get_planning(Tier::Local, target)
        .await
        .unwrap();
    assert_eq!(site.main.files(), files);
    assert!(ben.folders.used.lock().unwrap().is_empty());
    assert_eq!(
        code(ben.register().stop_sharing().await),
        "RGS_NOT_CONNECTED"
    );

    // Another place: what the register holds goes with it, as new.
    ana.register().connect_folder(OTHER).await.unwrap();
    assert_eq!(ana.states().await, ["new"]);
    assert_eq!(
        ana.folders.used.lock().unwrap()[0].repository,
        "acme/second"
    );
    assert_eq!(ana.publish().await, published(1, 5));
    assert_eq!(site.other.log().len(), 1);
    assert_eq!(site.main.files(), files);
}

// spec: ordin-desktop/components/RegisterService#RGS-GS-15
#[tokio::test]
async fn looking_for_changes() {
    let site = Site::new();
    let ana = Computer::connected(&site, "Ana").await;
    let id = ana.rig.el("application", "A").await;
    ana.publish().await;
    let ben = Computer::connected(&site, "Ben").await;
    ana.rename(id, "A2").await;
    ana.publish().await;
    let shared = |status: ordin_register::RegisterStatus| status.shared.unwrap();
    let fetches = || ben.folders.fetches.load(Ordering::SeqCst);
    // Within a minute of the last look nobody is asked.
    let before = fetches();
    let status = ben.register().check_shared().await.unwrap();
    assert!(!shared(status).newer);
    assert_eq!(fetches(), before);
    ben.rig.set_today("2027-01-02");
    let status = ben.register().check_shared().await.unwrap();
    assert!(shared(status).newer);
    assert_eq!(fetches(), before + 1);
    assert_eq!(ben.now(id).await.unwrap().0, "A");
    ben.folders.is_offline(true);
    ben.rig.set_today("2027-01-03");
    let status = shared(ben.register().check_shared().await.unwrap());
    assert_eq!(status.trouble.as_deref(), Some("RGS_SHARED_UNREACHABLE"));
    assert!(status.newer);
    ben.folders.is_offline(false);
    ben.register().pull().await.unwrap();
    let status = shared(ben.register().status().await.unwrap());
    assert_eq!((status.trouble, status.newer), (None, false));
}

// Scenario: Happy path — two workspaces, one register (AC 18)
// Scenario: Happy path — opening a shared register in a workspace
// spec: ordin-desktop/components/RegisterService#RGS-GS-16
#[tokio::test]
async fn opening_a_shared_register_in_a_workspace() {
    let site = Site::new();
    let ana = Computer::connected(&site, "Ana").await;
    let first = ana.register().id();
    ana.rig
        .registers
        .rename(first, "Payments".into())
        .await
        .unwrap();
    ana.rig.el("application", "A").await;
    ana.publish().await;

    let ben = Computer::new(&site, "Ben").await;
    let registers = &ben.rig.registers;
    let own = ben.register().id();
    registers.rename(own, "Payments".into()).await.unwrap();
    let kept = ben.rig.el("application", "Ben's own").await;
    let (one, two) = (ben.rig.workspace().await, ben.rig.workspace().await);
    let before = ben.whole().await;
    assert_eq!(
        code(registers.open_shared(one, OTHER).await),
        "RGS_SHARED_GONE"
    );
    assert_eq!(ben.whole().await, before);
    let opened = registers.open_shared(one, ADDRESS).await.unwrap();
    assert_eq!((opened.name.as_str(), opened.elements), ("Payments (2)", 1));
    assert_eq!(opened.main_of, [one]);
    // What the workspace had is still there, and the second workspace gets the same register.
    assert!(ben.now(kept).await.is_some());
    let again = registers.open_shared(two, ADDRESS).await.unwrap();
    assert_eq!(again.id, opened.id);
    assert_eq!(again.main_of.len(), 2);
    assert_eq!(registers.list().await.unwrap().len(), 2);
    assert_eq!(ben.folders.used.lock().unwrap().len(), 1);
}
