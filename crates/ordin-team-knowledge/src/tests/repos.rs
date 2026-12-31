//! TW-RG-1, TW-RG-2 and TW-RG-4 (amendment 2026-12-28, ADR-151): a folder of a repository for the
//! register, against real bare repositories (no network).

use git2::{Oid, Repository, Signature};
use ordin_projects::{GithubError, RepoPermission};
use ordin_types::domain::register::{FolderPlace, SharedAccess};

use super::support::*;
use super::team::shared;

pub(super) fn place(folder: &str) -> FolderPlace {
    FolderPlace {
        host: "github.com".into(),
        repository: REPO.into(),
        branch: "main".into(),
        folder: folder.into(),
    }
}

/// The copies under `repos/`.
fn copies(rig: &Rig) -> usize {
    std::fs::read_dir(rig.service.repos_dir()).map_or(0, |d| d.count())
}

// Scenario: Edge case — the address of a repository
// spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-2
// spec: ordin-desktop/components/RegisterService#RGS-GS-4
#[tokio::test]
async fn an_address_always_means_the_folder_architecture_register() {
    let rig = Rig::new().await;
    for address in [
        "https://github.com/acme/architecture",
        " https://GitHub.com/acme/architecture.git/ ",
        "https://github.com/acme/architecture?tab=readme#top",
        "git@github.com:acme/architecture.git",
    ] {
        let place = rig.service.repo_place(address).await.expect(address);
        assert_eq!(place.host, "github.com", "{address}");
        assert_eq!(place.repository, "acme/architecture", "{address}");
        assert_eq!(place.branch, "main", "{address}");
        assert_eq!(place.folder, "architecture-register", "{address}");
    }
}

// Scenario: Error path — the address of a folder
// Error Table: the address is not that of a repository on a known host
// spec: ordin-desktop/components/RegisterService#RGS-GS-4
#[tokio::test]
async fn an_address_that_is_not_a_repositorys_own_is_not_suitable() {
    let rig = Rig::new().await;
    let long = format!("https://github.com/acme/{}", "a".repeat(1_010));
    for address in [
        "",
        "acme/architecture",
        "http://github.com/acme/architecture",
        "https://github.com/acme",
        "https://someone:secret@github.com/acme/architecture",
        "https://github.com/acme/architecture/blob/main/README.md",
        "https://github.com/acme/architecture/tree/main",
        "https://github.com/acme/architecture/tree/main/docs",
        "https://github.com/acme/architecture/tree/main/architecture-register",
        "https://github.com/acme/architecture/-/tree/main/docs",
        long.as_str(),
    ] {
        let e = rig.service.repo_place(address).await.expect_err(address);
        assert_eq!(e.code, "TEAM_LINK_NOT_SUITABLE", "{address}");
    }
}

// Error Table: sign-in needed, no access, host not reached
#[tokio::test]
async fn access_is_what_the_host_says() {
    let rig = Rig::new().await;
    let at = place("architecture-register");
    for (answer, wanted) in [
        (Ok(RepoPermission::Write), Ok(SharedAccess::ReadWrite)),
        (Ok(RepoPermission::Read), Ok(SharedAccess::ReadOnly)),
        (Ok(RepoPermission::None), Err("TEAM_NO_ACCESS")),
        (Err(GithubError::SignInNeeded), Err("TEAM_SIGN_IN_NEEDED")),
        (
            Err(GithubError::Unreachable),
            Err("TEAM_REMOTE_UNREACHABLE"),
        ),
        (
            Err(GithubError::HostNotSupported),
            Err("TEAM_LINK_NOT_SUITABLE"),
        ),
    ] {
        *rig.repos.permission.lock().unwrap() = answer;
        let got = rig.service.repo_access(&at).await.map_err(|e| e.code);
        assert_eq!(got, wanted);
    }
}

// Scenario: Happy path — one copy for the registers
// spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-1
#[tokio::test]
async fn two_places_in_one_repository_have_one_copy_and_a_team_workspace_its_own() {
    let rig = Rig::new().await;
    rig.on().await;
    let first = rig.service.repo_place(&rig.host.url()).await.unwrap();
    assert_eq!(first, place("architecture-register"));
    let mut second = place("other/architecture-register");
    rig.service.repo_fetch(&first).await.unwrap();
    rig.service.repo_fetch(&second).await.unwrap();
    assert_eq!(copies(&rig), 1);
    assert!(
        rig.service.clone_path(rig.ws).exists(),
        "the workspace keeps its own"
    );
    second.repository = REPO.to_uppercase();
    assert_eq!(
        rig.service.repo_path(&first),
        rig.service.repo_path(&second)
    );
}

// Risk of plan 55 Phase 4: a copy cleaned up while a register uses it.
// spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-1
#[tokio::test]
async fn a_copy_stays_while_a_register_uses_it_and_goes_after() {
    let rig = Rig::new().await;
    rig.on().await;
    let at = place(FOLDER);
    let tip = rig.service.repo_fetch(&at).await.unwrap().commit.unwrap();
    // Another folder of the same repository keeps it too.
    for used in [vec![at.clone()], vec![place("elsewhere")]] {
        rig.service.repos_in_use(used).await;
        assert_eq!(copies(&rig), 1);
        rig.service.repo_list(&at, &tip).await.expect("still read");
    }
    rig.service.repos_in_use(Vec::new()).await;
    assert_eq!(copies(&rig), 0);
    assert_eq!(
        rig.service.repo_list(&at, &tip).await.unwrap_err().code,
        "TEAM_CLONE_FAILED"
    );
    assert!(
        rig.service.clone_path(rig.ws).exists(),
        "not a register's copy"
    );
    rig.service.repo_fetch(&at).await.expect("made again");
}

// Scenario: Edge case — an empty repository
// spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-2
#[tokio::test]
async fn an_empty_repository_gets_its_first_commit() {
    let rig = Rig::new().await;
    let path = rig.host.base.join(format!("{REPO}.git"));
    std::fs::remove_dir_all(&path).unwrap();
    std::fs::create_dir_all(&path).unwrap();
    Repository::init_bare(&path).unwrap();
    let at = place("architecture-register");
    let tip = rig.service.repo_fetch(&at).await.unwrap();
    assert_eq!((tip.commit, tip.tree), (None, None));
    let (copy, made) = rig
        .service
        .repo_commit(
            &at,
            None,
            vec![("a/b.json".into(), Some(b"{}\n".to_vec()))],
            "First",
        )
        .await
        .unwrap();
    push_to_host(&copy, &made.commit, &rig.host, "main");
    let tip = rig.service.repo_fetch(&at).await.unwrap();
    assert_eq!(tip.commit.as_deref(), Some(made.commit.as_str()));
    assert_eq!(tip.tree.as_deref(), Some(made.tree.as_str()));
    let commit = rig
        .host
        .repo()
        .find_commit(rig.host.tip())
        .unwrap()
        .parent_count();
    assert_eq!(commit, 0);
}

// TW-RG-2 point 3: a folder that is not there, and a branch that is not there.
#[tokio::test]
async fn an_absent_folder_has_no_tree_and_an_absent_branch_is_not_suitable() {
    let rig = Rig::new().await;
    let at = place("architecture-register");
    let tip = rig.service.repo_fetch(&at).await.unwrap();
    assert_eq!(tip.commit, Some(rig.host.tip().to_string()));
    assert_eq!(tip.tree, None);
    assert_eq!(
        rig.service
            .repo_list(&at, &tip.commit.unwrap())
            .await
            .unwrap(),
        []
    );
    // A file with the folder's name is not the folder.
    assert_eq!(
        rig.service
            .repo_fetch(&place("README.md"))
            .await
            .unwrap()
            .tree,
        None
    );
    let mut nowhere = at;
    nowhere.branch = "nope".into();
    let e = rig.service.repo_fetch(&nowhere).await.unwrap_err();
    assert_eq!(e.code, "TEAM_LINK_NOT_SUITABLE");
}

// Scenario: Error path — a link in the folder
// spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-2
#[tokio::test]
async fn a_link_and_a_submodule_are_listed_and_not_followed() {
    let rig = Rig::new().await;
    rig.host.commit(&[("a/one.json", Some(b"one"))], "Priya");
    let repo = rig.host.repo();
    let parent = repo.find_commit(rig.host.tip()).unwrap();
    let root = parent.tree().unwrap();
    let old = repo.find_tree(root.get_name(FOLDER).unwrap().id()).unwrap();
    let mut folder = repo.treebuilder(Some(&old)).unwrap();
    let target = repo.blob(b"../README.md").unwrap();
    folder.insert("link.json", target, 0o120_000).unwrap();
    folder.insert("module", parent.id(), 0o160_000).unwrap();
    folder.insert("run.sh", target, 0o100_755).unwrap();
    let mut top = repo.treebuilder(Some(&root)).unwrap();
    top.insert(FOLDER, folder.write().unwrap(), 0o040_000)
        .unwrap();
    let tree = repo.find_tree(top.write().unwrap()).unwrap();
    let sig = Signature::now("Priya", "priya@example.org").unwrap();
    repo.commit(
        Some("refs/heads/main"),
        &sig,
        &sig,
        "links",
        &tree,
        &[&parent],
    )
    .unwrap();

    let at = place(FOLDER);
    let tip = rig.service.repo_fetch(&at).await.unwrap().commit.unwrap();
    let files = rig.service.repo_list(&at, &tip).await.unwrap();
    let seen: Vec<(&str, u64, bool)> = files
        .iter()
        .map(|f| (f.path.as_str(), f.size, f.regular))
        .collect();
    assert_eq!(
        seen,
        [
            ("a/one.json", 3, true),
            ("link.json", 12, false),
            ("module", 0, false),
            ("run.sh", 12, true),
        ]
    );
}

// Scenario: the branch moved between the fetch and the commit
#[tokio::test]
async fn a_commit_on_an_old_tip_is_not_in_the_branch_that_moved() {
    let rig = Rig::new().await;
    let at = place(FOLDER);
    let old = rig.service.repo_fetch(&at).await.unwrap().commit.unwrap();
    let (_, mine) = rig
        .service
        .repo_commit(
            &at,
            Some(&old),
            vec![("mine.json".into(), Some(b"mine".to_vec()))],
            "Mine",
        )
        .await
        .unwrap();
    let theirs = rig
        .host
        .commit(&[("theirs.json", Some(b"theirs"))], "Priya");
    let new = rig.service.repo_fetch(&at).await.unwrap().commit.unwrap();
    assert_eq!(new, theirs.to_string());
    assert!(rig.service.repo_contains(&at, &old).await.unwrap());
    assert!(rig.service.repo_contains(&at, &new).await.unwrap());
    assert!(!rig.service.repo_contains(&at, &mine.commit).await.unwrap());
    let unknown = "1".repeat(40);
    assert!(!rig.service.repo_contains(&at, &unknown).await.unwrap());
}

// TW-RG-2 points 4 and 5
#[tokio::test]
async fn a_commit_changes_only_its_folder_and_moves_no_branch() {
    let rig = Rig::new().await;
    rig.host.commit(
        &[("keep.json", Some(b"keep")), ("drop.json", Some(b"drop"))],
        "Priya",
    );
    let at = place(FOLDER);
    let before = rig.service.repo_fetch(&at).await.unwrap();
    let parent = before.commit.clone().unwrap();
    let bytes = b"\x00\r\nany bytes\xff".to_vec();
    let changes = vec![
        ("elements/21/x.json".to_owned(), Some(bytes.clone())),
        ("drop.json".to_owned(), None),
    ];
    let (copy, made) = rig
        .service
        .repo_commit(&at, Some(&parent), changes, "Architecture register")
        .await
        .unwrap();
    let listed = rig.service.repo_list(&at, &made.commit).await.unwrap();
    let paths: Vec<&str> = listed.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["elements/21/x.json", "keep.json"]);
    let id = listed[0].file_id.clone();
    assert_eq!(
        made.file_ids,
        [("elements/21/x.json".to_owned(), id.clone())]
    );
    let read = rig
        .service
        .repo_read(&at, std::slice::from_ref(&id), 64)
        .await
        .unwrap();
    assert_eq!(read, [bytes]);
    let e = rig.service.repo_read(&at, &[id], 4).await.unwrap_err();
    assert_eq!(e.code, "TEAM_FILE_UNREADABLE");

    let repo = Repository::open_bare(&copy).unwrap();
    assert_eq!(
        repo.refname_to_id("refs/remotes/origin/main")
            .unwrap()
            .to_string(),
        parent,
        "no branch moved"
    );
    let commit = repo
        .find_commit(Oid::from_str(&made.commit).unwrap())
        .unwrap();
    // SA-TEAM-03: the person, without the login that a team workspace adds.
    assert_eq!(commit.author().name().unwrap(), "Asha Patel");
    assert_eq!(commit.author().email().unwrap(), "asha@example.org");
    assert_eq!(commit.message().unwrap(), "Architecture register");
    assert!(commit.tree().unwrap().get_name("README.md").is_some());

    for outside in ["../README.md", "/README.md", "a/../../b", ".git/config", ""] {
        let changes = vec![(outside.to_owned(), Some(b"x".to_vec()))];
        let e = rig
            .service
            .repo_commit(&at, Some(&parent), changes, "No")
            .await;
        assert_eq!(e.unwrap_err().code, "TEAM_CLONE_FAILED", "{outside:?}");
    }
}

// TW-RG-2 point 4: the versions of a file
#[tokio::test]
async fn the_history_of_a_file_has_each_version_and_its_deletion() {
    let rig = Rig::new().await;
    let one = rig.host.commit(&[("x.json", Some(b"1"))], "Asha");
    rig.host.commit(&[("other.json", Some(b"-"))], "Sam");
    rig.host.commit(&[("x.json", Some(b"2"))], "Priya");
    rig.host.commit(&[("x.json", None)], "Sam");
    let at = place(FOLDER);
    rig.service.repo_fetch(&at).await.unwrap();
    let all = rig.service.repo_history(&at, "x.json", 50).await.unwrap();
    let seen: Vec<(&str, bool)> = all
        .iter()
        .map(|v| (v.author.as_str(), v.file_id.is_some()))
        .collect();
    assert_eq!(seen, [("Sam", false), ("Priya", true), ("Asha", true)]);
    let first = crate::git::blob_at(&rig.host.repo(), one, FOLDER, "x.json").unwrap();
    assert_eq!(all[2].file_id, Some(first.to_string()));
    assert_eq!(
        rig.service.repo_history(&at, "x.json", 2).await.unwrap(),
        all[..2]
    );
    assert_eq!(
        rig.service.repo_history(&at, "none.json", 9).await.unwrap(),
        []
    );
}

// Scenario: Edge case — a register's files in the team folder
// spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-4
#[tokio::test]
async fn a_register_in_the_team_folder_is_no_part_of_it() {
    let (rig, _, _) = shared().await;
    let id = "0194a000-0000-7000-8000-000000000021";
    let element = format!("architecture-register/elements/21/{id}.json");
    let files = [
        ("ordin-register.json", b"not json".as_slice()),
        ("architecture-register/ordin-register.json", b"{}"),
        // The names of a team folder's own kinds, below the register.
        ("architecture-register/facts/x.json", b"not json"),
        (element.as_str(), b"{}"),
    ];
    for (path, _) in &files {
        assert_eq!(crate::files::classify(path), None, "{path}");
    }
    let changes: Vec<(&str, Option<&[u8]>)> = files.iter().map(|(p, b)| (*p, Some(*b))).collect();
    let before = rig.status().await.problems.len();
    rig.host.commit(&changes, "Priya Shah (priya-shah)");
    rig.get().await.expect("the get goes on");
    let status = rig.status().await;
    assert_eq!(status.problems.len(), before);
    assert!(status.available.is_none(), "nothing of it is offered");
    rig.memory.add(fact("Acme pays in 30 days", "entity:acme"));
    let share = rig.share().await.expect("share");
    rig.approve(&share).await;
    for (path, bytes) in files {
        assert_eq!(
            rig.host.file(path).as_deref(),
            Some(bytes),
            "{path} is still there"
        );
    }
}

// Scenarios: Happy path — the workspace's own copy is used; Edge case — no team workspace is in it
// spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-7
#[tokio::test]
async fn the_first_copy_starts_from_the_copy_of_the_workspace() {
    let rig = Rig::new().await;
    let at = place("architecture-register");
    rig.service.start_from_workspace(&at).await;
    assert_eq!(copies(&rig), 0);
    rig.on().await;
    // Nothing is asked of the host.
    rig.service.start_from_workspace(&at).await;
    let tip = |path: std::path::PathBuf| {
        let repo = Repository::open_bare(path).expect("a copy");
        repo.refname_to_id("refs/remotes/origin/main").expect("tip")
    };
    let copied = tip(rig.service.repo_path(&at));
    assert_eq!(copied, tip(rig.service.clone_path(rig.ws)));
    let fetched = rig.service.repo_fetch(&at).await.unwrap();
    assert_eq!(fetched.commit, Some(copied.to_string()));
}
