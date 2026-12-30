//! A register shared through a real repository: the Register Service over this service and the real Push
//! Service, joined by the program's own code (RegisterService.md RGS-GS-1 to RGS-GS-17, OrdinDesktop.md
//! DSK-RG-15). The scenarios one by one are in `ordin-register/tests/folder_get.rs` and
//! `folder_publish.rs`, over repositories in memory.

#[path = "../../ordin-push/tests/support/mod.rs"]
mod push;
#[path = "../../ordin-register/tests/support/mod.rs"]
mod register;
#[path = "../../../apps/desktop/src/shared_folders.rs"]
mod shared_folders;

use std::path::PathBuf;
use std::sync::Arc;

use ordin_team_knowledge::test_support as team;
use ordin_types::domain::register::{DraftState, Tier};
use push::Stack;
use register::pair::{code, everything, published, refusal, Computer};
use register::Rig;
use shared_folders::RepositoryFolders;

/// A computer with services and copies of its own, and the address they share.
struct Real {
    computer: Computer,
    address: String,
    _push: Stack,
}

async fn real(here: &team::Rig) -> Real {
    let push = Stack::new().await;
    let folders = RepositoryFolders::new(here.service.clone(), push.service.clone());
    let rig = Rig::sharing(Arc::new(folders)).await;
    let address = here.host.url();
    rig.service.connect_folder(&address).await.unwrap();
    Real {
        // The repositories in memory are not used.
        computer: Computer {
            rig,
            folders: register::folders::Site::new().computer("nobody"),
        },
        address,
        _push: push,
    }
}

fn bare(here: &team::Rig) -> PathBuf {
    here.host.base.join(format!("{}.git", team::REPO))
}

fn commits(here: &team::Rig) -> usize {
    let repo = git2::Repository::open_bare(bare(here)).expect("bare");
    let mut walk = repo.revwalk().expect("walk");
    walk.push_ref("refs/heads/main").expect("main");
    walk.count()
}

// Scenario: Happy path — a round trip
// Scenario: Error path — the same element
// Scenario: Error path — the folder was emptied
// spec: ordin-desktop/components/RegisterService#RGS-GS-10
// spec: ordin-desktop/components/RegisterService#RGS-GS-11
// spec: ordin-desktop/components/OrdinDesktop#DSK-RG-15
#[tokio::test]
async fn a_register_goes_through_a_real_repository() {
    let host = team::Rig::new().await;
    // The repository is empty.
    std::fs::remove_dir_all(bare(&host)).expect("remove");
    std::fs::create_dir_all(bare(&host)).expect("dir");
    git2::Repository::init_bare(bare(&host)).expect("bare");
    let ana = real(&host).await;
    everything(&ana.computer.rig).await;
    let count = ana.computer.items().await.len() as u32;
    assert_eq!(ana.computer.publish().await, published(1, count));

    let there = host.colleague("priya-shah", "Priya Shah").await;
    let ben = real(&there).await;
    assert_eq!(ben.computer.items().await, ana.computer.items().await);
    assert_eq!(ben.computer.states().await, ["clean"]);

    let one = ana.computer.rig.el("application", "One").await;
    let two = ana.computer.rig.el("application", "Two").await;
    assert_eq!(ana.computer.publish().await, published(2, 2));
    ben.computer.register().pull().await.unwrap();
    // Two elements, both ways; then one that both changed.
    ana.computer.rename(one, "One by Ana").await;
    ben.computer.rename(two, "Two by Ben").await;
    ana.computer.publish().await;
    assert_eq!(ben.computer.publish().await, published(4, 1));
    ana.computer.register().pull().await.unwrap();
    assert_eq!(ben.computer.items().await, ana.computer.items().await);
    let before = commits(&host);
    ana.computer.rename(one, "One again").await;
    ben.computer.rename(one, "One by Ben").await;
    ana.computer.publish().await;
    let refused = refusal(ben.computer.publish().await);
    assert_eq!(refused, (vec![one], vec![]));
    assert_eq!(commits(&host), before + 1);
    assert_eq!(
        ben.computer.now(one).await.unwrap().1,
        DraftState::Conflicting
    );

    let history = ben.computer.register();
    let history = history.history(Tier::Shared, one, None, None).await;
    let names: Vec<_> = history
        .unwrap()
        .versions
        .into_iter()
        .map(|v| v.body["name"].clone())
        .collect();
    assert_eq!(names, ["One", "One by Ana", "One again"]);
    let used = ben
        .computer
        .rig
        .registers
        .look_at_folder(&ben.address)
        .await;
    assert!(used.unwrap().used_by.is_some());

    // Someone empties the folder: nothing goes here.
    let held = ben.computer.items().await;
    let repo = git2::Repository::open_bare(bare(&host)).expect("bare");
    let parent = repo.refname_to_id("refs/heads/main").expect("main");
    let parent = repo.find_commit(parent).expect("commit");
    let tree = repo.treebuilder(None).expect("tree").write().expect("tree");
    let (tree, by) = (repo.find_tree(tree).expect("tree"), push::signature());
    repo.commit(
        Some("refs/heads/main"),
        &by,
        &by,
        "Emptied",
        &tree,
        &[&parent],
    )
    .expect("commit");
    let gone = ben.computer.register().pull().await;
    assert_eq!(code(gone), "RGS_SHARED_GONE");
    assert_eq!(ben.computer.items().await, held);
    let elsewhere = ben.computer.register().connect_folder("no address").await;
    assert_eq!(code(elsewhere), "RGS_SHARED_ADDRESS");
}
