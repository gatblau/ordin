//! TW-TD-1 to TW-TD-3 (amendment 2026-12-28, ADR-151): the copies of repositories are tidied. One test
//! for each scenario, against real copies.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use git2::{Oid, Repository};
use ordin_types::domain::register::FolderPlace;

use super::repos::place;
use super::support::*;
use crate::tidy::{self, Stop, Tidied};

fn packs(copy: &Path) -> usize {
    std::fs::read_dir(copy.join("objects/pack"))
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .path()
                .extension()
                .is_some_and(|x| x == "idx")
        })
        .count()
}

fn objects(copy: &Path) -> BTreeSet<Oid> {
    let mut all = BTreeSet::new();
    let repo = Repository::open_bare(copy).unwrap();
    let odb = repo.odb().unwrap();
    odb.foreach(|id| all.insert(*id) || true).unwrap();
    all
}

/// Every object of `before` can be read from the copy, bytes and all.
fn all_there(copy: &Path, before: &BTreeSet<Oid>) {
    let repo = Repository::open_bare(copy).unwrap();
    let odb = repo.odb().unwrap();
    for id in before {
        let object = odb.read(*id).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert_eq!(Oid::hash_object(object.kind(), object.data()).unwrap(), *id);
    }
}

/// So many fetches that each bring something.
async fn fetches(rig: &Rig, at: &FolderPlace, n: usize) {
    for i in 0..n {
        let bytes = format!("{i} {}", uuid::Uuid::now_v7());
        rig.host.commit(
            &[(&format!("f{}.json", i % 7), Some(bytes.as_bytes()))],
            "Priya",
        );
        rig.service.repo_fetch(at).await.expect("fetch");
    }
}

fn copy_of(rig: &Rig) -> PathBuf {
    let mut copies = std::fs::read_dir(rig.service.repos_dir()).unwrap();
    copies.next().unwrap().unwrap().path()
}

/// A copy with `n` packs, which is under the limit, and a commit that was not sent.
async fn copy_with(n: usize) -> (Rig, PathBuf, String) {
    let rig = Rig::new().await;
    let at = place(FOLDER);
    fetches(&rig, &at, n).await;
    let parent = rig.host.tip().to_string();
    let (copy, unsent) = rig
        .service
        .repo_commit(
            &at,
            Some(&parent),
            vec![("mine.json".into(), Some(b"mine".to_vec()))],
            "Mine",
        )
        .await
        .unwrap();
    assert_eq!(packs(&copy), n);
    (rig, copy, unsent.commit)
}

/// On a thread of its own, as in the program: the lock is not one to wait for in a runtime.
fn tidy_now(copy: &Path) -> Result<Tidied, Stop> {
    let copy = copy.to_owned();
    std::thread::spawn(move || tidy::tidy(&copy, &tokio::sync::Mutex::new(())))
        .join()
        .unwrap()
}

async fn wait_tidied(rig: &Rig) {
    for _ in 0..2_000 {
        if rig.service.tidying.idle() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the tidying did not end");
}

// Scenario: Happy path — many fetches
// spec: ordin-desktop/components/TeamKnowledgeService#TW-TD-1
#[tokio::test]
async fn a_copy_with_101_packs_is_tidied_after_the_next_fetch_and_once_a_day() {
    let rig = Rig::new().await;
    let at = place(FOLDER);
    fetches(&rig, &at, 100).await;
    wait_tidied(&rig).await;
    let copy = copy_of(&rig);
    assert_eq!(packs(&copy), 100, "the limit is not passed");
    let before = objects(&copy);
    fetches(&rig, &at, 1).await;
    wait_tidied(&rig).await;
    assert!(packs(&copy) <= 2, "{} packs", packs(&copy));
    assert!(!copy.join(tidy::WORK).exists());
    all_there(&copy, &before);

    // Not again in the same day, however many packs there are.
    fetches(&rig, &at, 105).await;
    wait_tidied(&rig).await;
    assert!(packs(&copy) > 100);
    rig.service.tidying.a_day_later();
    fetches(&rig, &at, 1).await;
    wait_tidied(&rig).await;
    assert!(packs(&copy) <= 3, "{} packs", packs(&copy));
    all_there(&copy, &before);
}

// TW-TD-1: the copy of a team workspace too, and loose objects count.
// spec: ordin-desktop/components/TeamKnowledgeService#TW-TD-1
#[tokio::test]
async fn the_copy_of_a_team_workspace_is_tidied_for_its_loose_objects() {
    let rig = Rig::new().await;
    rig.on().await;
    wait_tidied(&rig).await;
    let copy = rig.service.clone_path(rig.ws);
    let repo = Repository::open_bare(&copy).unwrap();
    for i in 0..=tidy::MAX_LOOSE {
        repo.blob(format!("loose {i}").as_bytes()).unwrap();
    }
    let before = objects(&copy);
    rig.check().await.expect("check");
    wait_tidied(&rig).await;
    assert!(packs(&copy) <= 2);
    let loose = std::fs::read_dir(copy.join("objects"))
        .unwrap()
        .filter(|e| e.as_ref().unwrap().file_name().len() == 2)
        .flat_map(|e| std::fs::read_dir(e.unwrap().path()).unwrap())
        .count();
    assert_eq!(loose, 0);
    all_there(&copy, &before);
}

// Scenario: Happy path — a commit that was not sent yet
// spec: ordin-desktop/components/TeamKnowledgeService#TW-TD-2
#[tokio::test]
async fn a_commit_that_was_not_sent_can_be_sent_after_the_tidying() {
    let (rig, copy, unsent) = copy_with(12).await;
    let done = tidy_now(&copy).unwrap();
    assert_eq!((done.before, done.after, done.kept), (12, 2, 0));
    push_to_host(&copy, &unsent, &rig.host, "main");
    assert_eq!(
        rig.host.file("mine.json").as_deref(),
        Some(b"mine".as_slice())
    );
}

// Scenario: Edge case — work goes on meanwhile
// spec: ordin-desktop/components/TeamKnowledgeService#TW-TD-2
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn listing_reading_and_fetching_go_on_during_the_tidying() {
    let rig = Arc::new(Rig::new().await);
    let at = place(FOLDER);
    fetches(&rig, &at, 90).await;
    let copy = copy_of(&rig);
    let tip = rig.host.tip().to_string();
    let over = Arc::new(AtomicBool::new(false));
    let readers: Vec<_> = (0..3)
        .map(|_| {
            let (rig, at, tip, over) = (rig.clone(), at.clone(), tip.clone(), over.clone());
            tokio::spawn(async move {
                let mut reads = 0;
                while !over.load(Ordering::Relaxed) || reads == 0 {
                    let files = rig.service.repo_list(&at, &tip).await.expect("list");
                    let ids: Vec<String> = files.into_iter().map(|f| f.file_id).collect();
                    assert_eq!(ids.len(), 7);
                    rig.service.repo_read(&at, &ids, 1_024).await.expect("read");
                    rig.service
                        .repo_history(&at, "f1.json", 5)
                        .await
                        .expect("history");
                    reads += 1;
                }
            })
        })
        .collect();
    let copy_lock = rig
        .service
        .repo_lock(copy.file_stem().unwrap().to_str().unwrap());
    let tidier = {
        let (copy, copy_lock) = (copy.clone(), copy_lock.clone());
        std::thread::spawn(move || {
            (0..6)
                .map(|_| tidy::tidy(&copy, &copy_lock).expect("tidied"))
                .collect::<Vec<_>>()
        })
    };
    let before = objects(&copy);
    while !tidier.is_finished() {
        fetches(&rig, &at, 3).await;
    }
    let done = tidier.join().unwrap();
    over.store(true, Ordering::Relaxed);
    for reader in readers {
        reader.await.expect("no reader failed");
    }
    assert!(done[0].before >= 90);
    all_there(&copy, &before);
    let tip = rig.service.repo_fetch(&at).await.unwrap().commit.unwrap();
    assert_eq!(
        tip,
        rig.host.tip().to_string(),
        "what the fetches brought is there"
    );
    rig.service.repo_list(&at, &tip).await.expect("list");
}

/// Keeps a file from being deleted until it is dropped.
#[cfg(unix)]
struct InUse(PathBuf);

#[cfg(unix)]
impl InUse {
    fn new(file: &Path) -> InUse {
        use std::os::unix::fs::PermissionsExt;
        let dir = file.parent().unwrap().to_owned();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        InUse(dir)
    }
}

#[cfg(unix)]
impl Drop for InUse {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[cfg(windows)]
struct InUse(#[allow(dead_code)] std::fs::File);

#[cfg(windows)]
impl InUse {
    /// Open with sharing for reading only, as a program that maps the file has it.
    fn new(file: &Path) -> InUse {
        use std::os::windows::fs::OpenOptionsExt;
        let open = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(file);
        InUse(open.unwrap())
    }
}

// Scenario: Edge case — files in use
// spec: ordin-desktop/components/TeamKnowledgeService#TW-TD-2
#[tokio::test]
async fn a_file_in_use_stays_and_the_next_tidying_deletes_it() {
    let (_rig, copy, unsent) = copy_with(8).await;
    let before = objects(&copy);
    let loose = copy.join("objects").join(&unsent[..2]).join(&unsent[2..]);
    let in_use = InUse::new(&loose);
    let done = tidy_now(&copy).unwrap();
    assert!(done.kept >= 1, "{done:?}");
    assert!(loose.exists());
    all_there(&copy, &before);
    drop(in_use);
    let done = tidy_now(&copy).unwrap();
    assert_eq!(done.kept, 0);
    assert!(!loose.exists());
    all_there(&copy, &before);
}

// Scenario: Error path — stopped half-way
// spec: ordin-desktop/components/TeamKnowledgeService#TW-TD-3
#[tokio::test]
async fn a_copy_can_be_read_wherever_the_tidying_stopped() {
    for stop in 1..=6 {
        let (_rig, copy, _) = copy_with(8).await;
        let before = objects(&copy);
        // Step by step as `tidy` goes, and then no further, as when the program ends.
        let noted = tidy::note(&copy).unwrap();
        if stop == 1 {
            // In the middle of the new pack.
            std::fs::create_dir_all(copy.join("tidy/pack")).unwrap();
            std::fs::write(copy.join("tidy/pack/pack_half"), b"PACK").unwrap();
        } else {
            let name = tidy::write(&copy, &noted).unwrap();
            tidy::check(&copy, &noted).unwrap();
            if stop >= 3 {
                tidy::put_pack(&copy, &name).unwrap();
            }
            if stop >= 4 {
                tidy::put_index(&copy, &name).unwrap();
            }
            if stop == 5 {
                // Between the two files of an old pack.
                let old = std::fs::read_dir(copy.join("objects/pack"))
                    .unwrap()
                    .map(|e| e.unwrap().path())
                    .filter(|p| p.extension().is_some_and(|x| x == "pack"))
                    .filter(|p| p.file_stem().unwrap() != name.as_str())
                    .min_by_key(|p| p.metadata().unwrap().len())
                    .unwrap();
                std::fs::remove_file(old).unwrap();
            }
            if stop == 6 {
                assert_eq!(tidy::delete_old(&copy, &noted, &name), 0);
            }
        }
        all_there(&copy, &before);
        let done = tidy_now(&copy).unwrap_or_else(|e| panic!("stop {stop}: {e:?}"));
        assert_eq!((done.after, done.kept), (2, 0), "stop {stop}");
        assert!(!copy.join(tidy::WORK).exists(), "stop {stop}");
        let files = std::fs::read_dir(copy.join("objects/pack"))
            .unwrap()
            .count();
        assert_eq!(files, 4, "stop {stop}: two packs and no halves");
        all_there(&copy, &before);
    }
}

// Error Table: the new pack lacks an object
// spec: ordin-desktop/components/TeamKnowledgeService#TW-TD-2
#[tokio::test]
async fn a_new_pack_that_lacks_an_object_is_not_used() {
    let (_rig, copy, _) = copy_with(4).await;
    let mut noted = tidy::note(&copy).unwrap();
    let last = noted.objects.pop().unwrap();
    tidy::write(&copy, &noted).unwrap();
    tidy::check(&copy, &noted).unwrap();
    noted.objects.push(last);
    assert_eq!(tidy::check(&copy, &noted), Err(Stop::Check));
}

// Scenario: Error path — a full disk
// spec: ordin-desktop/components/TeamKnowledgeService#TW-TD-3
#[tokio::test]
async fn a_new_pack_that_cannot_be_written_changes_nothing() {
    let rig = Rig::new().await;
    let at = place(FOLDER);
    fetches(&rig, &at, 100).await;
    wait_tidied(&rig).await;
    let copy = copy_of(&rig);
    // A file where the work folder would be.
    std::fs::write(copy.join(tidy::WORK), b"").unwrap();
    fetches(&rig, &at, 1).await;
    wait_tidied(&rig).await;
    assert_eq!(packs(&copy), 101);
    assert_eq!(tidy_now(&copy), Err(Stop::Disk));
    all_there(&copy, &objects(&copy));
}

// TW-TD-1: a copy that is no longer used is not made again by its tidying.
#[tokio::test]
async fn a_copy_removed_during_its_tidying_stays_away() {
    let rig = Rig::new().await;
    let at = place(FOLDER);
    fetches(&rig, &at, 101).await;
    rig.service.repos_in_use(Vec::new()).await;
    wait_tidied(&rig).await;
    assert_eq!(
        std::fs::read_dir(rig.service.repos_dir()).unwrap().count(),
        0
    );
}

/// 15,000 files; 500 fetches of 100 changed files, 100 of them a day. Run alone and optimised:
/// `cargo test --release -p ordin-team-knowledge --lib -- --ignored tidied_copies_stay_fast --nocapture`
// spec: ordin-desktop/components/TeamKnowledgeService#TW-TD-1
#[tokio::test]
#[ignore = "speed test: minutes long, run alone and optimised"]
async fn tidied_copies_stay_fast() {
    let rig = Rig::new().await;
    let at = place(FOLDER);
    let path = |i: usize| format!("elements/{:02x}/{i:08}.json", i % 256);
    let commit = |from: usize, n: usize| {
        let files: Vec<(String, Vec<u8>)> = (from..from + n)
            .map(|i| i % 15_000)
            .map(|i| {
                (
                    path(i),
                    format!("{i} {}\n", uuid::Uuid::now_v7())
                        .repeat(12)
                        .into_bytes(),
                )
            })
            .collect();
        let changes: Vec<(&str, Option<&[u8]>)> = files
            .iter()
            .map(|(p, b)| (p.as_str(), Some(b.as_slice())))
            .collect();
        rig.host.commit(&changes, "Priya");
    };
    commit(0, 15_000);
    let mut worst = Duration::ZERO;
    for i in 0..500 {
        if i % 100 == 0 {
            rig.service.tidying.a_day_later();
        }
        commit(i * 100, 100);
        rig.service.repo_fetch(&at).await.unwrap();
        if i % 100 == 99 {
            wait_tidied(&rig).await;
            let tip = rig.host.tip().to_string();
            let mut took = Vec::new();
            for _ in 0..40 {
                let started = Instant::now();
                let files = rig.service.repo_list(&at, &tip).await.unwrap();
                took.push(started.elapsed());
                assert_eq!(files.len(), 15_000);
            }
            took.sort();
            println!(
                "after {} fetches: {} packs, p95 {:?}",
                i + 1,
                packs(&copy_of(&rig)),
                took[37]
            );
            worst = took[37];
        }
    }
    assert!(worst <= Duration::from_millis(100), "p95 {worst:?}");

    let (_rig, copy, _) = copy_with(1).await;
    let repo = Repository::open_bare(&copy).unwrap();
    for pack in 0..200 {
        let mut builder = repo.packbuilder().unwrap();
        for i in 0..25 {
            let id = repo
                .blob(format!("{pack} {i}").repeat(100).as_bytes())
                .unwrap();
            builder.insert_object(id, None).unwrap();
        }
        builder.write(&copy.join("objects/pack"), 0).unwrap();
    }
    let started = Instant::now();
    let done = tidy_now(&copy).unwrap();
    println!("{} packs joined in {:?}", done.before, started.elapsed());
    assert!(done.before > 200 && started.elapsed() <= Duration::from_secs(5));
}
