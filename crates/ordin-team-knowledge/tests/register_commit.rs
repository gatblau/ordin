//! A commit written by the Team Knowledge Service and sent by the real Push Service is read back from a
//! second copy, byte for byte (TW-RG-2, PSH-RG-1). The Push Service is built by its own test support.

#[path = "../../ordin-push/tests/support/mod.rs"]
mod push;

use ordin_push::{CommitAsked, CommitPush};
use ordin_team_knowledge::test_support as team;
use ordin_types::domain::register::FolderPlace;
use ordin_types::ExternalActionKey;
use push::Stack;

// First into a repository that has no commit, then onto that commit.
// spec: ordin-desktop/components/PushService#PSH-RG-1
// spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-2
#[tokio::test]
async fn a_commit_of_the_team_knowledge_service_is_read_back_from_a_second_copy() {
    let stack = Stack::new().await;
    let here = team::Rig::new().await;
    let bare = here.host.base.join(format!("{}.git", team::REPO));
    std::fs::remove_dir_all(&bare).expect("remove");
    std::fs::create_dir_all(&bare).expect("dir");
    git2::Repository::init_bare(&bare).expect("bare");
    let place: FolderPlace = here
        .service
        .repo_place(&here.host.url())
        .await
        .expect("place");
    let all_bytes: Vec<u8> = (0..=255).collect();
    let first = vec![
        ("ordin-register.json".to_owned(), b"{\n}\n".to_vec()),
        ("elements/21/x.json".to_owned(), all_bytes),
    ];
    let second = vec![(
        "elements/21/x.json".to_owned(),
        "caf\u{e9}\r\n".as_bytes().to_vec(),
    )];
    let mut parent = None;
    for files in [first, second] {
        let tip = here.service.repo_fetch(&place).await.expect("fetch");
        assert_eq!(tip.commit, parent);
        let changes = files
            .iter()
            .map(|(p, b)| (p.clone(), Some(b.clone())))
            .collect();
        let (clone, made) = here
            .service
            .repo_commit(&place, parent.as_deref(), changes, "Architecture register")
            .await
            .expect("commit");
        let push = CommitPush {
            clone_path: clone,
            commit: made.commit.clone(),
            host: place.host.clone(),
            repository: place.repository.clone(),
            branch: place.branch.clone(),
            key: ExternalActionKey::new(),
            asked: CommitAsked::Person,
        };
        stack.service.push_commit(push).await.expect("sent");

        let there = here.colleague("priya-shah", "Priya Shah").await;
        let tip = there.service.repo_fetch(&place).await.expect("fetch");
        assert_eq!(tip.commit.as_deref(), Some(made.commit.as_str()));
        assert_eq!(tip.tree.as_deref(), Some(made.tree.as_str()));
        let listed = there
            .service
            .repo_list(&place, &made.commit)
            .await
            .expect("list");
        assert_eq!(listed.len(), 2);
        for (path, bytes) in &files {
            let file = listed.iter().find(|f| f.path == *path).expect("listed");
            let ids = [file.file_id.clone()];
            let read = there.service.repo_read(&place, &ids, 1_024).await;
            assert_eq!(read.expect("read"), std::slice::from_ref(bytes), "{path}");
        }
        parent = Some(made.commit);
    }
}
