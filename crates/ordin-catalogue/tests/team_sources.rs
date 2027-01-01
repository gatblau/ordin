//! A team folder's agents as an agent source (CatalogueService.md CAT-TA-1 to CAT-TA-7): one test
//! per Gherkin scenario of the CAT-TA amendment and its Data Model step 4, and the error rows.

mod support;

use std::collections::BTreeMap;
use std::path::PathBuf;

use ordin_catalogue::{
    AddRepositoryInput, AgentRepositoryRef, FetchResult, ProbeRepositoryInput, TeamAgentSource,
};
use ordin_journal::{ApplyMode, Datastore, DatastoreConfig, MigrationRegistry, MIGRATIONS};
use ordin_types::domain::agents::{AgentFormat, AgentRepositoryState, PartKind, RepositorySource};
use support::*;

const AGENT: &str = "urn:ordin:acme:workspaces:supplier-analyst";

/// Every file of `files` moved below `prefix`.
fn under(prefix: &str, files: &BTreeMap<String, Vec<u8>>) -> BTreeMap<String, Vec<u8>> {
    files
        .iter()
        .map(|(p, b)| (format!("{prefix}{p}"), b.clone()))
        .collect()
}

fn source(owner: &str, name: &str, folder: &str) -> TeamAgentSource {
    TeamAgentSource {
        host: "github.com".into(),
        repository: format!("{owner}/{name}"),
        branch: "main".into(),
        folder: folder.into(),
    }
}

/// The team repository's tree: a page outside `agents/`, and an ordin agent repository under
/// `<folder>/agents/ordin/`.
fn team_tree(folder: &str, slugs: &[&str]) -> BTreeMap<String, Vec<u8>> {
    let mut files = under(&format!("{folder}/agents/ordin/"), &agents_repo(slugs));
    files.insert(
        format!("{folder}/pages/note.md"),
        b"# A page of the team folder\n".to_vec(),
    );
    files
}

async fn team_row_count(env: &Env) -> i64 {
    env.count("SELECT COUNT(*) FROM agent_repositories WHERE source = 'team' AND state IN ('named','cloned')")
        .await
}

// spec: ordin-desktop/components/CatalogueService#CAT-TA-2
#[tokio::test(flavor = "multi_thread")]
async fn happy_path_a_team_source_offers_its_agents() {
    let env = Env::new(&[]).await;
    let owner = unique_owner();
    commit_tree(
        &owner,
        "supplier-team",
        &team_tree("knowledge", &["supplier-analyst"]),
    );
    let repo = env
        .service
        .add_team_source(source(&owner, "supplier-team", "knowledge"))
        .await
        .expect("the team source");
    assert_eq!(repo.source, RepositorySource::Team);
    assert_eq!(repo.format, AgentFormat::Ordin);
    assert_eq!(repo.state, AgentRepositoryState::Cloned);
    assert!(!repo.person_can_publish && !repo.person_can_curate);
    assert_eq!(
        repo.display_name,
        format!("Team agents — {owner}/supplier-team › knowledge")
    );
    let part = env
        .service
        .find_part(repo.id, PartKind::WorkspaceProfile, AGENT, None)
        .await
        .expect("the agent");
    assert_eq!(part.part.version, "1.0.0");
    // The page outside agents/ is not read: the part's paths are below the format folder.
    assert!(part.part.file_path.starts_with("models/"));
}

// spec: ordin-desktop/components/CatalogueService#CAT-TA-2
#[tokio::test(flavor = "multi_thread")]
async fn edge_case_no_agents_folder() {
    let env = Env::new(&[]).await;
    let owner = unique_owner();
    let mut files = BTreeMap::new();
    files.insert("knowledge/pages/note.md".to_owned(), b"# Note\n".to_vec());
    commit_tree(&owner, "empty-team", &files);
    let repo = env
        .service
        .add_team_source(source(&owner, "empty-team", "knowledge"))
        .await
        .expect("no error");
    assert_eq!(repo.state, AgentRepositoryState::Cloned);
    assert_eq!(repo.format_version, "");
    assert_eq!(
        env.count("SELECT COUNT(*) FROM parts p JOIN agent_repositories r ON r.id = p.agent_repository_id WHERE r.source = 'team'")
            .await,
        0
    );
}

// spec: ordin-desktop/components/CatalogueService#CAT-TA-4
#[tokio::test(flavor = "multi_thread")]
async fn happy_path_an_agents_files_with_its_parts() {
    let env = Env::new(&[]).await;
    let owner = unique_owner();
    commit_tree(&owner, "finance", &agents_repo(&["rate-checker"]));
    let probe = env
        .service
        .probe_repository(ProbeRepositoryInput {
            web_address: format!("https://github.com/{owner}/finance"),
        })
        .await
        .expect("the probe");
    let added = env
        .service
        .add_repository(AddRepositoryInput {
            probe_id: probe.probe_id,
            display_name: "Finance".into(),
        })
        .await
        .expect("the add");
    let agent = env
        .service
        .find_part(
            added.id,
            PartKind::WorkspaceProfile,
            "urn:ordin:acme:workspaces:rate-checker",
            None,
        )
        .await
        .expect("the agent");
    let files = env
        .service
        .agent_files(agent.part.id)
        .await
        .expect("the files");
    assert_eq!(files.format, AgentFormat::Ordin);
    let paths: Vec<&String> = files.files.0.keys().collect();
    // The agent, the system role it uses and the rule it uses: each once, in repository paths.
    assert!(paths
        .iter()
        .any(|p| p.as_str() == "models/@acme/workspaces/rate-checker/workspace-profile.yaml"));
    assert!(paths
        .iter()
        .any(|p| p.as_str() == "models/@acme/system-roles/reviewer.md"));
    assert!(paths.iter().any(|p| p.contains("rules/tone")));
    // Written under agents/ordin/ of a team folder, the files read back as the same agent.
    let owner2 = unique_owner();
    let mut base = base_files();
    base.extend(files.files.0.clone());
    commit_tree(&owner2, "team", &under("w/agents/ordin/", &base));
    let team = env
        .service
        .add_team_source(source(&owner2, "team", "w"))
        .await
        .expect("the team source");
    env.service
        .find_part(
            team.id,
            PartKind::WorkspaceProfile,
            "urn:ordin:acme:workspaces:rate-checker",
            None,
        )
        .await
        .expect("the agent from the team folder");
}

// spec: ordin-desktop/components/CatalogueService#CAT-TA-4
#[tokio::test(flavor = "multi_thread")]
async fn error_too_large() {
    let env = Env::new(&[]).await;
    let owner = unique_owner();
    let mut files = team_tree("k", &["big-analyst"]);
    // 25 files of 1,000,000 bytes in the agent's folder: 25 MB in all, each under the tree's limit.
    for n in 0..25 {
        files.insert(
            format!("k/agents/ordin/models/@acme/workspaces/big-analyst/data-{n:02}.txt"),
            vec![b'x'; 1_000_000],
        );
    }
    commit_tree(&owner, "big-team", &files);
    let repo = env
        .service
        .add_team_source(source(&owner, "big-team", "k"))
        .await
        .expect("the team source");
    let agent = env
        .service
        .find_part(
            repo.id,
            PartKind::WorkspaceProfile,
            "urn:ordin:acme:workspaces:big-analyst",
            None,
        )
        .await
        .expect("the agent");
    let error = env
        .service
        .agent_files(agent.part.id)
        .await
        .expect_err("too large");
    assert_eq!(error.code, "CAT_AGENT_TOO_LARGE");
}

// spec: ordin-desktop/components/CatalogueService#CAT-TA-4
#[tokio::test(flavor = "multi_thread")]
async fn error_a_parts_file_cannot_be_read() {
    let env = Env::new(&[]).await;
    let owner = unique_owner();
    commit_tree(&owner, "gone-team", &team_tree("k", &["gone-analyst"]));
    let repo = env
        .service
        .add_team_source(source(&owner, "gone-team", "k"))
        .await
        .expect("the team source");
    let agent = env
        .service
        .find_part(
            repo.id,
            PartKind::WorkspaceProfile,
            "urn:ordin:acme:workspaces:gone-analyst",
            None,
        )
        .await
        .expect("the agent");
    // The repository is no longer cloned: its files cannot be read.
    sqlx::query("UPDATE agent_repositories SET state = 'named' WHERE id = ?1")
        .bind(repo.id.to_string())
        .execute(env.pool())
        .await
        .expect("the update");
    let error = env
        .service
        .agent_files(agent.part.id)
        .await
        .expect_err("unreadable");
    assert_eq!(error.code, "CAT_PART_UNREADABLE");
}

// spec: ordin-desktop/components/CatalogueService#CAT-TA-2
#[tokio::test(flavor = "multi_thread")]
async fn error_the_team_repository_cannot_be_fetched() {
    let env = Env::new(&[]).await;
    let owner = unique_owner();
    // No such repository in the mirror: the fetch fails with the existing fetch codes, and the
    // source is still added, as add_repository's incomplete ingest is.
    let repo = env
        .service
        .add_team_source(source(&owner, "missing", "k"))
        .await
        .expect("added");
    assert_eq!(repo.state, AgentRepositoryState::Named);
    let error = env
        .service
        .add_team_source(TeamAgentSource {
            host: "github.com".into(),
            repository: "not-owner-name".into(),
            branch: "main".into(),
            folder: "k".into(),
        })
        .await
        .expect_err("not owner/name");
    assert_eq!(error.code, "AREPO_NAME_INVALID");
}

// spec: ordin-desktop/components/CatalogueService#CAT-TA-1
#[tokio::test(flavor = "multi_thread")]
async fn a_team_source_is_not_listed_and_is_found_by_its_address() {
    let env = Env::new(&[]).await;
    let owner = unique_owner();
    commit_tree(
        &owner,
        "listed-team",
        &team_tree("k", &["supplier-analyst"]),
    );
    let team = source(&owner, "listed-team", "k");
    let repo = env
        .service
        .add_team_source(team.clone())
        .await
        .expect("the team source");
    let listed = env.service.list_repositories().await.expect("the list");
    assert!(listed.iter().all(|r| r.repository.id != repo.id));
    assert_eq!(
        team.address(),
        format!("https://github.com/{owner}/listed-team/tree/main/k/agents")
    );
    let found = env
        .service
        .repository_by_ref(&AgentRepositoryRef::Address(team.address()))
        .await
        .expect("the lookup")
        .expect("the team row");
    assert_eq!(found.id, repo.id);
    assert_eq!(
        env.service.repository_ref(repo.id).await.expect("the ref"),
        AgentRepositoryRef::Address(team.address())
    );
    // The repository's own address does not name the team source.
    assert!(env
        .service
        .repository_by_ref(&AgentRepositoryRef::Address(format!(
            "https://github.com/{owner}/listed-team"
        )))
        .await
        .expect("the lookup")
        .is_none());
}

// spec: ordin-desktop/components/CatalogueService#CAT-TA-3
#[tokio::test(flavor = "multi_thread")]
async fn removing_a_team_source_removes_its_rows_and_clone() {
    let env = Env::new(&[]).await;
    let owner = unique_owner();
    commit_tree(&owner, "gone", &team_tree("k", &["supplier-analyst"]));
    let team = source(&owner, "gone", "k");
    let repo = env
        .service
        .add_team_source(team.clone())
        .await
        .expect("the team source");
    let clone = PathBuf::from(&repo.clone_path);
    assert!(clone.exists());
    env.service
        .remove_team_source(team.clone())
        .await
        .expect("removed");
    assert_eq!(team_row_count(&env).await, 0);
    assert_eq!(
        env.count(
            "SELECT COUNT(*) FROM agent_repositories WHERE source = 'team' AND state = 'removed'"
        )
        .await,
        2
    );
    assert!(!clone.exists());
    // Removing again is not an error.
    env.service
        .remove_team_source(team)
        .await
        .expect("removed again");
}

// spec: ordin-desktop/components/CatalogueService#CAT-TA-7
#[tokio::test(flavor = "multi_thread")]
async fn happy_path_a_team_source_beside_a_persons_repository_of_the_same_address() {
    let env = Env::new(&[]).await;
    let owner = unique_owner();
    let mut files = agents_repo(&["rate-checker"]);
    files.extend(team_tree("knowledge", &["supplier-analyst"]));
    commit_tree(&owner, "supplier-team", &files);
    let probe = env
        .service
        .probe_repository(ProbeRepositoryInput {
            web_address: format!("https://github.com/{owner}/supplier-team"),
        })
        .await
        .expect("the probe");
    let person = env
        .service
        .add_repository(AddRepositoryInput {
            probe_id: probe.probe_id,
            display_name: "Supplier team".into(),
        })
        .await
        .expect("the person's repository");
    assert_eq!(person.state, AgentRepositoryState::Cloned);
    let team = env
        .service
        .add_team_source(source(&owner, "supplier-team", "knowledge"))
        .await
        .expect("no unique-index failure");
    assert_ne!(team.id, person.id);
    assert_ne!(team.clone_path, person.clone_path);
    assert_eq!(team_row_count(&env).await, 2);
    // The person's address still names the person's repository.
    let found = env
        .service
        .repository_by_ref(&AgentRepositoryRef::Address(format!(
            "https://github.com/{owner}/supplier-team"
        )))
        .await
        .expect("the lookup")
        .expect("the person's row");
    assert_eq!(found.id, person.id);
}

// spec: ordin-desktop/components/CatalogueService#CAT-TA-6
#[tokio::test(flavor = "multi_thread")]
async fn happy_path_one_row_per_format() {
    let env = Env::new(&[]).await;
    let owner = unique_owner();
    commit_tree(
        &owner,
        "supplier-team",
        &team_tree("knowledge", &["supplier-analyst"]),
    );
    env.service
        .add_team_source(source(&owner, "supplier-team", "knowledge"))
        .await
        .expect("the team source");
    let rows: Vec<(String, i64, String)> = sqlx::query_as(
        "SELECT r.format, (SELECT COUNT(*) FROM parts p WHERE p.agent_repository_id = r.id), r.team_folder \
         FROM agent_repositories r WHERE r.source = 'team' ORDER BY r.format",
    )
    .fetch_all(env.pool())
    .await
    .expect("the rows");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].0, "apm");
    assert_eq!(rows[0].1, 0);
    assert_eq!(rows[1].0, "ordin");
    assert!(rows[1].1 > 0);
    assert!(rows.iter().all(|r| r.2 == "knowledge"));
    let refused = env
        .count(
            "SELECT COUNT(*) FROM repository_fetches f JOIN agent_repositories r ON r.id = f.agent_repository_id \
             WHERE r.source = 'team' AND f.result LIKE '%CAT_FORMAT_CHANGED%'",
        )
        .await;
    assert_eq!(refused, 0);
}

// spec: ordin-desktop/components/CatalogueService#CAT-TA-6
#[tokio::test(flavor = "multi_thread")]
async fn edge_case_the_same_source_twice() {
    let env = Env::new(&[]).await;
    let owner = unique_owner();
    commit_tree(
        &owner,
        "supplier-team",
        &team_tree("knowledge", &["supplier-analyst"]),
    );
    let team = source(&owner, "supplier-team", "knowledge");
    let first = env
        .service
        .add_team_source(team.clone())
        .await
        .expect("the first add");
    let second = env
        .service
        .add_team_source(team)
        .await
        .expect("the second add");
    assert_eq!(first.id, second.id);
    assert_eq!(team_row_count(&env).await, 2);
}

// spec: ordin-desktop/components/CatalogueService#CAT-TA-7
#[tokio::test(flavor = "multi_thread")]
async fn edge_case_two_folders_of_one_repository() {
    let env = Env::new(&[]).await;
    let owner = unique_owner();
    let mut files = team_tree("team-a", &["supplier-analyst"]);
    files.extend(team_tree("team-b", &["rate-checker"]));
    commit_tree(&owner, "shared", &files);
    let a = env
        .service
        .add_team_source(source(&owner, "shared", "team-a"))
        .await
        .expect("team-a");
    let b = env
        .service
        .add_team_source(source(&owner, "shared", "team-b"))
        .await
        .expect("team-b");
    assert_ne!(a.id, b.id);
    assert_eq!(team_row_count(&env).await, 4);
    // Each folder offers its own agent only.
    assert!(env
        .service
        .find_part(a.id, PartKind::WorkspaceProfile, AGENT, None)
        .await
        .is_ok());
    assert!(env
        .service
        .find_part(b.id, PartKind::WorkspaceProfile, AGENT, None)
        .await
        .is_err());
}

// spec: ordin-desktop/components/CatalogueService#CAT-TA-7
#[tokio::test(flavor = "multi_thread")]
async fn migration_migration_4_keeps_every_repository_and_part() {
    install_git_mirror();
    let dir = TempDir::new();
    let store = Datastore::open(DatastoreConfig::Sqlite {
        path: dir.0.join("journal.db"),
        backup_dir: dir.0.join("backups"),
    })
    .await
    .expect("the datastore");
    let full = ordin_catalogue::migrations();
    let at_step_3 = ordin_journal::ModuleMigrations {
        module: full.module,
        sqlite: &full.sqlite[..3],
        postgres: full.postgres,
    };
    let mut registry = MigrationRegistry::new();
    registry.register(MIGRATIONS).expect("the journal");
    registry
        .register(at_step_3)
        .expect("the catalogue at step 3");
    registry
        .apply(&store, ApplyMode::ApplyPending)
        .await
        .expect("steps 1 to 3");
    let pool = store.sqlite().expect("SQLite").clone();
    let bundled = "00000000-0000-0000-0000-000000000000";
    let profile = "018f0000-0000-7000-8000-000000000001";
    let person = "018f0000-0000-7000-8000-000000000002";
    let part_a = "018f0000-0000-7000-8000-0000000000a1";
    let part_b = "018f0000-0000-7000-8000-0000000000b1";
    let seed = format!(
        "INSERT INTO agent_repositories (id, display_name, host, repository, protected_branch, format, format_version, source, signed_merges_required, person_can_publish, person_can_curate, last_fetched_commit, profile_key, clone_path, state, added_at, ordin_version, bundled_digest) VALUES \
           ('{bundled}','ordin','bundled','ordin/bundled','main','ordin','1','profile',0,0,0,NULL,NULL,'/b','cloned','2026-12-12T00:00:00.000Z','0.1.0','d'), \
           ('{profile}','Legal','github.com','acme/legal','main','ordin','1','profile',1,0,0,'c1','legal','/p','cloned','2026-12-12T00:00:00.000Z',NULL,NULL), \
           ('{person}','Mine','github.com','me/mine','main','apm','1','person',NULL,1,1,'c2',NULL,'/m','cloned','2026-12-12T00:00:00.000Z',NULL,NULL); \
         INSERT INTO parts (id, agent_repository_id, kind, identifier, name, version, status, supersedes, owner, file_path, \"commit\", content_digest) VALUES \
           ('{part_a}','{profile}','WorkspaceProfile','urn:a','A','1.0.0','approved',NULL,'o','a.yaml','c1','d1'), \
           ('{part_b}','{person}','Vocabulary','urn:b','B','1.0.0','approved',NULL,'o','b.yaml','c2','d2'); \
         INSERT INTO part_dependencies (part_id, uses_part_id) VALUES ('{part_a}','{part_b}'); \
         INSERT INTO part_index (part_id, at_head, offered, summary, publisher) VALUES ('{part_a}',1,1,'A','acme'), ('{part_b}',1,1,'B','me'); \
         INSERT INTO part_search (name, summary, body, part_id) VALUES ('Supplier analyst','reads contracts','body','{part_a}'); \
         INSERT INTO vocabulary_terms (id, agent_repository_id, vocabulary_part_id, axis, code, label, description, state) VALUES ('v1','{person}','{part_b}','category','legal','Legal','','active'); \
         INSERT INTO withdrawn_list_entries (id, agent_repository_id, part_kind, part_identifier, reason, withdrawn_at, read_at) VALUES ('w1','{profile}','WorkspaceProfile','urn:old','gone','2026-12-12T00:00:00.000Z','2026-12-12T00:00:00.000Z'); \
         INSERT INTO lifecycles (id, part_id, agent_repository_id, identifier, name, stages, status, version) VALUES ('l1','{part_a}','{profile}','urn:l','L','[]','approved','1.0.0'); \
         INSERT INTO repository_fetches (agent_repository_id, at, result) VALUES ('{profile}','2026-12-12T00:00:00.000Z','\"unchanged\"'), ('{person}','2026-12-12T00:00:00.000Z','\"unchanged\"');"
    );
    sqlx::raw_sql(sqlx::AssertSqlSafe(seed))
        .execute(&pool)
        .await
        .expect("the rows at step 3");
    let tables = [
        "agent_repositories",
        "parts",
        "part_dependencies",
        "part_index",
        "part_search",
        "vocabulary_terms",
        "withdrawn_list_entries",
        "lifecycles",
        "repository_fetches",
    ];
    let mut before = Vec::new();
    for table in tables {
        let n: i64 =
            sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT COUNT(*) FROM {table}")))
                .fetch_one(&pool)
                .await
                .expect("a count");
        assert!(n > 0, "{table} holds rows before the step");
        before.push(n);
    }
    let mut registry = MigrationRegistry::new();
    registry.register(MIGRATIONS).expect("the journal");
    registry
        .register(ordin_catalogue::migrations())
        .expect("the catalogue");
    registry
        .apply(&store, ApplyMode::ApplyPending)
        .await
        .expect("step 4");
    for (table, n) in tables.iter().zip(before) {
        let after: i64 =
            sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT COUNT(*) FROM {table}")))
                .fetch_one(&pool)
                .await
                .expect("a count");
        assert_eq!(after, n, "{table} keeps every row");
    }
    let found: String =
        sqlx::query_scalar("SELECT part_id FROM part_search WHERE part_search MATCH 'supplier'")
            .fetch_one(&pool)
            .await
            .expect("part_search still finds the part");
    assert_eq!(found, part_a);
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM parts ORDER BY id")
        .fetch_all(&pool)
        .await
        .expect("the parts");
    assert_eq!(ids, vec![part_a.to_owned(), part_b.to_owned()]);
    let raw = sqlx::raw_sql("PRAGMA foreign_key_check")
        .fetch_all(&pool)
        .await
        .expect("the check");
    assert!(raw.is_empty());
    let with_folder: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM agent_repositories WHERE team_folder IS NOT NULL")
            .fetch_one(&pool)
            .await
            .expect("a count");
    assert_eq!(with_folder, 0);
    // A team row can now be stored, and one without its folder cannot.
    sqlx::query(
        "INSERT INTO agent_repositories (id, display_name, host, repository, protected_branch, format, format_version, source, person_can_publish, person_can_curate, clone_path, state, added_at, team_folder) \
         VALUES ('018f0000-0000-7000-8000-000000000003','Team agents — acme/legal › k','github.com','acme/legal','main','ordin','','team',0,0,'/t','named','2026-12-12T00:00:00.000Z','k')",
    )
    .execute(&pool)
    .await
    .expect("a team row beside the profile row of the same address");
    assert!(sqlx::query(
        "INSERT INTO agent_repositories (id, display_name, host, repository, protected_branch, format, format_version, source, person_can_publish, person_can_curate, clone_path, state, added_at) \
         VALUES ('018f0000-0000-7000-8000-000000000004','T','github.com','acme/other','main','ordin','','team',0,0,'/t','named','2026-12-12T00:00:00.000Z')",
    )
    .execute(&pool)
    .await
    .is_err());
}

/// Answers one address with one local copy.
struct OneMirror {
    host: String,
    at: PathBuf,
}

#[async_trait::async_trait]
impl ordin_catalogue::TeamMirrors for OneMirror {
    async fn mirror(&self, host: &str, _repository: &str) -> Option<PathBuf> {
        (host == self.host).then(|| self.at.clone())
    }
}

// A workspace a team server carries: its agents are read from this computer's copy, with no Git host.
// spec: ordin-desktop/components/CatalogueService#CAT-TA-2
#[tokio::test(flavor = "multi_thread")]
async fn a_server_carried_workspaces_agents_are_read_from_its_local_copy() {
    let env = Env::new(&[]).await;
    let dir = tempfile_dir();
    let repo = git2::Repository::init_bare(&dir).expect("the copy");
    let files = under("agents/ordin/", &agents_repo(&["supplier-analyst"]));
    let mut index = git2::Index::new().expect("index");
    for (path, bytes) in &files {
        let id = repo.blob(bytes).expect("blob");
        index
            .add(&git2::IndexEntry {
                ctime: git2::IndexTime::new(0, 0),
                mtime: git2::IndexTime::new(0, 0),
                dev: 0,
                ino: 0,
                mode: 0o100644,
                uid: 0,
                gid: 0,
                file_size: bytes.len() as u32,
                id,
                flags: 0,
                flags_extended: 0,
                path: path.clone().into_bytes(),
            })
            .expect("entry");
    }
    let tree = repo
        .find_tree(index.write_tree_to(&repo).expect("tree"))
        .expect("tree");
    let by = git2::Signature::now("Asha", "asha@example.org").expect("signature");
    repo.commit(Some("refs/heads/main"), &by, &by, "copy", &tree, &[])
        .expect("commit");
    let host = format!("{}.team-server", ordin_types::BackendId::new());
    env.service
        .install_team_mirrors(std::sync::Arc::new(OneMirror {
            host: host.clone(),
            at: dir.clone(),
        }));
    let repo = env
        .service
        .add_team_source(TeamAgentSource {
            host,
            repository: format!(
                "{}/{}",
                ordin_types::TeamId::new(),
                ordin_types::WorkspaceId::new()
            ),
            branch: "main".into(),
            folder: String::new(),
        })
        .await
        .expect("the team source");
    assert_eq!(repo.state, AgentRepositoryState::Cloned);
    assert_eq!(repo.display_name, "Team agents — team server");
    env.service
        .find_part(repo.id, PartKind::WorkspaceProfile, AGENT, None)
        .await
        .expect("the agent");
    let _ = std::fs::remove_dir_all(dir);
}

fn tempfile_dir() -> PathBuf {
    std::env::temp_dir().join(format!("ordin-cat-mirror-{}", uuid::Uuid::now_v7()))
}

// A host that takes the connection and then sends nothing.
// spec: ordin-desktop/components/CatalogueService#CAT-FT-1
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_silent_host_is_given_up() {
    let env = Env::new(&[]).await;
    let silent = std::net::TcpListener::bind("127.0.0.1:0").expect("a silent host");
    let at = format!(
        "http://{}/agents.git",
        silent.local_addr().expect("address")
    );
    env.service
        .install_team_mirrors(std::sync::Arc::new(OneMirror {
            host: "github.com".into(),
            at: at.into(),
        }));
    // The source is kept, not yet read; its next fetch says why.
    let repo = env
        .service
        .add_team_source(source("acme", "legal", "k"))
        .await
        .expect("the team source");
    assert_eq!(repo.state, AgentRepositoryState::Named);
    let started = std::time::Instant::now();
    let outcomes = env.service.fetch_now(Some(repo.id)).await.expect("a fetch");
    let spent = started.elapsed();
    assert_eq!(outcomes[0].result, FetchResult::Unreachable);
    assert!(
        spent >= SILENCE_LIMIT && spent < SILENCE_LIMIT * 3,
        "{spent:?}"
    );
}
