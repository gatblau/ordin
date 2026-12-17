//! The person's own *My agents* repository (CatalogueService.md CAT-MY-1 to CAT-MY-4): one test
//! per Gherkin scenario of the CAT-MY amendment and one per error row.

mod support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ordin_catalogue::AgentRepositoryRef;
use ordin_types::domain::agents::{AgentFormat, AgentRepositoryState, PartKind, RepositorySource};
use support::*;

const AGENT: &str = "urn:ordin:acme:workspaces:deep-research";

/// A builder run's folder: `models/` holding `files` (whose paths start with `models/`).
fn run_folder(env: &Env, name: &str, files: &BTreeMap<String, Vec<u8>>) -> PathBuf {
    let folder = env.dir.0.join("runs").join(name);
    for (path, bytes) in files {
        let target = folder.join(path);
        std::fs::create_dir_all(target.parent().expect("parent")).expect("folder");
        std::fs::write(target, bytes).expect("file");
    }
    std::fs::create_dir_all(folder.join("models")).expect("models");
    folder
}

fn commits(clone: &Path) -> usize {
    let repo = git2::Repository::open(clone).expect("my agents");
    let mut walk = repo.revwalk().expect("walk");
    walk.push_head().expect("head");
    walk.count()
}

fn clone_of(env: &Env) -> PathBuf {
    env.dir.0.join("catalogue/clones/local/my-agents")
}

// spec: ordin-desktop/components/CatalogueService#CAT-MY-1
// spec: ordin-desktop/components/CatalogueService#CAT-MY-2
// spec: ordin-desktop/components/CatalogueService#CAT-MY-3
#[tokio::test(flavor = "multi_thread")]
async fn happy_path_a_built_agent_is_added() {
    let env = Env::new(&[]).await;
    let folder = run_folder(&env, "one", &agents_repo(&["deep-research"]));
    let part = env.service.add_local_agent(&folder).await.expect("added");
    let repo = env.service.my_agents().await.expect("my agents");
    assert_eq!(repo.source, RepositorySource::Local);
    assert_eq!(repo.display_name, "My agents");
    assert_eq!(
        (repo.host.as_str(), repo.repository.as_str()),
        ("local", "my-agents")
    );
    assert_eq!(repo.protected_branch, "main");
    assert_eq!(repo.format, AgentFormat::Ordin);
    assert_eq!(repo.state, AgentRepositoryState::Cloned);
    assert!(!repo.person_can_publish && !repo.person_can_curate);
    // The empty first commit, then the agent's.
    assert_eq!(commits(&clone_of(&env)), 2);
    let found = env
        .service
        .find_part(repo.id, PartKind::WorkspaceProfile, AGENT, None)
        .await
        .expect("the agent");
    assert_eq!(found.part.id, part);
    let listed = env.service.list_repositories().await.expect("list");
    let mine = listed
        .iter()
        .find(|r| r.repository.id == repo.id)
        .expect("listed in Settings");
    assert_eq!(mine.agent_count, 1);
    assert!(!mine.set_by_company);
    let reference = env.service.repository_ref(repo.id).await.expect("ref");
    assert_eq!(
        reference,
        AgentRepositoryRef::Address("local:my-agents".to_owned())
    );
    let back = env
        .service
        .repository_by_ref(&reference)
        .await
        .expect("by ref")
        .expect("found");
    assert_eq!(back.id, repo.id);
}

// spec: ordin-desktop/components/CatalogueService#CAT-MY-2
#[tokio::test(flavor = "multi_thread")]
async fn edge_my_agents_is_made_once() {
    let env = Env::new(&[]).await;
    let first = env.service.my_agents().await.expect("made");
    let second = env.service.my_agents().await.expect("again");
    assert_eq!(first.id, second.id);
    assert_eq!(commits(&clone_of(&env)), 1);
    assert_eq!(
        env.count("SELECT COUNT(*) FROM agent_repositories WHERE source = 'local'")
            .await,
        1
    );
    // Fetching it reads its own head and contacts no remote.
    let outcomes = env.service.fetch_now(Some(first.id)).await.expect("fetch");
    assert_eq!(outcomes.len(), 1);
    assert!(outcomes[0].commit.is_some());
}

// spec: ordin-desktop/components/CatalogueService#CAT-MY-3
#[tokio::test(flavor = "multi_thread")]
async fn edge_the_same_agent_again() {
    let env = Env::new(&[]).await;
    let folder = run_folder(&env, "first", &agents_repo(&["deep-research"]));
    env.service.add_local_agent(&folder).await.expect("first");
    let repo = env.service.my_agents().await.expect("my agents");
    let before = env
        .service
        .find_part(repo.id, PartKind::WorkspaceProfile, AGENT, None)
        .await
        .expect("the agent")
        .part
        .commit;
    let mut files = agents_repo(&[]);
    let (path, bytes) = agent_file(
        "deep-research",
        "Deep research reads sources. It writes a report.",
    );
    files.insert(path, bytes);
    let folder = run_folder(&env, "second", &files);
    env.service.add_local_agent(&folder).await.expect("second");
    assert_eq!(commits(&clone_of(&env)), 3);
    let after = env
        .service
        .find_part(repo.id, PartKind::WorkspaceProfile, AGENT, None)
        .await
        .expect("the agent")
        .part
        .commit;
    assert_ne!(before, after);
}

// spec: ordin-desktop/components/CatalogueService#CAT-MY-3
#[tokio::test(flavor = "multi_thread")]
async fn error_no_profile() {
    let env = Env::new(&[]).await;
    let folder = run_folder(&env, "none", &agents_repo(&[]));
    let error = env
        .service
        .add_local_agent(&folder)
        .await
        .expect_err("no profile");
    assert_eq!(error.code, "CAT_LOCAL_AGENT_INVALID");
    assert!(!error.retryable);
    assert!(!clone_of(&env).exists(), "nothing is committed");
}

// spec: ordin-desktop/components/CatalogueService#CAT-MY-3
#[tokio::test(flavor = "multi_thread")]
async fn error_more_than_one_profile() {
    let env = Env::new(&[]).await;
    let folder = run_folder(&env, "two", &agents_repo(&["one-agent", "two-agent"]));
    let error = env
        .service
        .add_local_agent(&folder)
        .await
        .expect_err("two profiles");
    assert_eq!(error.code, "CAT_LOCAL_AGENT_INVALID");
}

// spec: ordin-desktop/components/CatalogueService#CAT-MY-3
#[tokio::test(flavor = "multi_thread")]
async fn error_a_part_the_format_refuses_is_named() {
    let env = Env::new(&[]).await;
    let mut files = agents_repo(&["deep-research"]);
    files.insert(
        "models/@acme/rules/broken.md".to_owned(),
        b"---\napiVersion: ai.enterprise/v1\nkind: rule\nmetadata: [not, a, map]\n---\nBody.\n"
            .to_vec(),
    );
    let folder = run_folder(&env, "broken", &files);
    let error = env
        .service
        .add_local_agent(&folder)
        .await
        .expect_err("refused part");
    assert_eq!(error.code, "CAT_LOCAL_AGENT_INVALID");
    assert!(
        error.detail.contains("models/@acme/rules/broken"),
        "{}",
        error.detail
    );
}

// The failure of 2026-12-17: the agent's control loop names a strategy the folder has no
// vocabulary for. The add is refused with the part and the Checker's reason, and *My agents* is
// left as it was.
// spec: ordin-desktop/components/CatalogueService#CAT-MY-5
#[tokio::test(flavor = "multi_thread")]
async fn error_a_withheld_agent_is_refused_with_the_part_and_its_reason() {
    let env = Env::new(&[]).await;
    let mut files = agents_repo(&[]);
    files.insert(
        "models/@acme/workspaces/deep-research/workspace-profile.yaml".to_owned(),
        yaml(
            "workspace-profile",
            AGENT,
            "Deep research",
            &format!("  description: Deep research reads sources. It writes a report.\n{DESCRIPTIVE}"),
            &format!(
                "systemRole: {ROLE_ID}\ndefaultRules:\n  - {TONE_ID}\ncontrolLoop: urn:ordin:acme:loops:research\n"
            ),
        )
        .into_bytes(),
    );
    files.insert(
        "models/@acme/loops/research.md".to_owned(),
        b"---\napiVersion: ai.enterprise/v1\nkind: control-loop\nmetadata:\n  id: urn:ordin:acme:loops:research\n  name: Research loop\n  version: 1.0.0\n  owner: legal-ops\n  description: One research run.\nstrategy: no-such-strategy\ntrigger: human-pulled\n---\n# Control loop\n".to_vec(),
    );
    let folder = run_folder(&env, "withheld", &files);
    let error = env
        .service
        .add_local_agent(&folder)
        .await
        .expect_err("withheld");
    assert_eq!(error.code, "CAT_LOCAL_AGENT_INVALID");
    assert!(
        error.detail.starts_with("Research loop: "),
        "{}",
        error.detail
    );
    assert!(
        error.detail.contains("no-such-strategy"),
        "{}",
        error.detail
    );
    // Only the empty first commit is left.
    assert_eq!(commits(&clone_of(&env)), 1);
}

// spec: ordin-desktop/components/CatalogueService#CAT-MY-3
#[tokio::test(flavor = "multi_thread")]
async fn error_more_than_five_hundred_files() {
    let env = Env::new(&[]).await;
    let mut files = agents_repo(&["deep-research"]);
    for n in 0..501 {
        files.insert(format!("models/@acme/notes/n{n}.md"), b"x".to_vec());
    }
    let folder = run_folder(&env, "big", &files);
    let error = env
        .service
        .add_local_agent(&folder)
        .await
        .expect_err("too large");
    assert_eq!(error.code, "CAT_AGENT_TOO_LARGE");
}

// spec: ordin-desktop/components/CatalogueService#CAT-MY-3
#[tokio::test(flavor = "multi_thread")]
async fn error_writing_my_agents_fails() {
    let env = Env::new(&[]).await;
    // A file where the clone's folder must go: the folder cannot be made.
    let clones = env.dir.0.join("catalogue/clones");
    std::fs::create_dir_all(&clones).expect("clones");
    std::fs::write(clones.join("local"), b"in the way").expect("file");
    let folder = run_folder(&env, "blocked", &agents_repo(&["deep-research"]));
    let error = env
        .service
        .add_local_agent(&folder)
        .await
        .expect_err("write failed");
    assert_eq!(error.code, "CAT_LOCAL_WRITE_FAILED");
    assert!(error.retryable);
}

// spec: ordin-desktop/components/CatalogueService#CAT-MY-1
#[tokio::test(flavor = "multi_thread")]
async fn edge_my_agents_cannot_be_removed() {
    let env = Env::new(&[]).await;
    let repo = env.service.my_agents().await.expect("my agents");
    let error = env
        .service
        .remove_repository(repo.id)
        .await
        .expect_err("not removable");
    assert_eq!(error.code, "AREPO_REMOVE_NOT_OWN");
}

/// The folder of the passed Deep Research run of 2026-12-17, as the builder wrote it.
fn deep_research_folder(env: &Env, name: &str) -> PathBuf {
    run_folder(env, name, &testdata_tree("builder/deep-research"))
}

// The failure of 2026-12-17: every part a builder run writes is a draft, and the loop names its
// mode by identifier. Read as *My agents* reads it, the agent is offered.
// spec: ordin-desktop/components/CatalogueService#CAT-MY-6
#[tokio::test(flavor = "multi_thread")]
async fn happy_path_a_builder_run_of_draft_parts_is_added() {
    let env = Env::new(&[]).await;
    let folder = deep_research_folder(&env, "deep-research");
    let part = env.service.add_local_agent(&folder).await.expect("added");
    let repo = env.service.my_agents().await.expect("my agents");
    let found = env
        .service
        .find_part(
            repo.id,
            PartKind::WorkspaceProfile,
            "urn:ordin:deep-research:workspaces:deep-research",
            None,
        )
        .await
        .expect("the agent");
    assert_eq!(found.part.id, part);
    assert_eq!(commits(&clone_of(&env)), 2);
}

// A part that is not a draft may not use a draft: the profile is withheld and the refusal names
// the reference.
// spec: ordin-desktop/components/CatalogueService#CAT-MY-6
// spec: ordin-desktop/components/CatalogueService#CAT-MY-7
#[tokio::test(flavor = "multi_thread")]
async fn error_an_approved_part_using_a_draft_is_refused_naming_the_reference() {
    let env = Env::new(&[]).await;
    let mut files = testdata_tree("builder/deep-research");
    let path = "models/@deep-research/workspaces/deep-research/workspace-profile.yaml";
    let text = String::from_utf8(files[path].clone()).expect("text");
    files.insert(
        path.to_owned(),
        text.replace("  status: draft\n", "").into_bytes(),
    );
    let folder = run_folder(&env, "mixed", &files);
    let error = env
        .service
        .add_local_agent(&folder)
        .await
        .expect_err("withheld");
    assert_eq!(error.code, "CAT_LOCAL_AGENT_INVALID");
    assert!(
        error.detail.starts_with("Deep Research: "),
        "{}",
        error.detail
    );
    assert!(
        error.detail.contains("urn:ordin:deep-research:"),
        "{}",
        error.detail
    );
    assert_eq!(commits(&clone_of(&env)), 1);
}

/// Every file under `dir`, keyed by its path relative to `dir`.
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).expect("folder") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let bytes = std::fs::read(&path).expect("file");
                out.insert(
                    path.strip_prefix(root).expect("inside").to_path_buf(),
                    bytes,
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

// The failure of 2026-12-17, after CAT-MY-6: the added Deep Research agent was refused at install
// with RES_ROOT_NOT_APPROVED. Added as a passed builder run, its copy in *My agents* is approved,
// the Resolver builds it without allowing a draft root, and the run's folder stays as written.
// spec: ordin-desktop/components/CatalogueService#CAT-MY-8
#[tokio::test(flavor = "multi_thread")]
async fn happy_path_a_built_agent_is_approved_in_my_agents_and_resolves() {
    let env = Env::new(&[]).await;
    let folder = deep_research_folder(&env, "deep-research");
    let before = snapshot(&folder);
    let part = env.service.add_built_agent(&folder).await.expect("added");
    assert_eq!(snapshot(&folder), before, "the run's folder is not changed");

    let repo = env.service.my_agents().await.expect("my agents");
    let scope = env
        .service
        .source_scope(ordin_agent_model::RepositoryRef::Repository(repo.id))
        .await
        .expect("scope");
    let root = "urn:ordin:deep-research:workspaces:deep-research";
    let found = env
        .service
        .find_part(repo.id, PartKind::WorkspaceProfile, root, None)
        .await
        .expect("the agent");
    assert_eq!(found.part.id, part);
    let plan = env
        .resolver
        .resolve(&ordin_resolver::ResolveRequest {
            scope,
            root_id: root.to_owned(),
            root_version: None,
            target_harness: ordin_types::domain::HarnessKind::ClaudeCode,
            workspace_languages: Vec::new(),
            interface_language: "en-GB".to_owned(),
            pack_answers: Vec::new(),
            pack_changes: Vec::new(),
            overlay_changes: Vec::new(),
            replacements: Vec::new(),
            staged: Vec::new(),
            allow_draft_root: false,
            source: None,
        })
        .await
        .expect("the Resolver builds the added agent");
    assert_eq!(plan.root.id, root);
    assert!(
        plan.resolved
            .iter()
            .any(|p| p.id == "urn:ordin:deep-research:modes:work"),
        "{:?}",
        plan.resolved.iter().map(|p| &p.id).collect::<Vec<_>>()
    );

    // The committed copy states approved; nothing in it is a draft.
    let clone = clone_of(&env);
    let committed = snapshot(&clone.join("models/@deep-research"));
    assert!(!committed.is_empty());
    for (path, bytes) in &committed {
        let text = String::from_utf8_lossy(bytes);
        assert!(!text.contains("status: draft"), "{path:?}");
        assert!(text.contains("  status: approved\n"), "{path:?}");
    }
}
