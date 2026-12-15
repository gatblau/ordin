//! A real Checker over a fresh SQLite journal and the default (empty) trust policy, bound to an
//! in-memory source holding a built agent's parts: what installing the built package would check.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ordin_agent_model::testkit::{ContractFixture, InMemorySource};
use ordin_agent_model::{
    ModelPart, PartSource, RepositoryRef, SourceOverride, SourceScope, StagedPart,
};
use ordin_checker::{Checker, InstallCheck, InstallCheckReport};
use ordin_journal::{
    ApplyMode, Datastore, DatastoreConfig, Journal, JournalOptions, MigrationRegistry, SystemClock,
    MIGRATIONS,
};
use ordin_organisation_profile::{
    Clock, OrganisationProfileService, ProfileMode, ProfileOptions, Timestamp,
};
use ordin_resolver::{ResolveRequest, ResolverAndCompiler, ResolverConfig};
use ordin_types::domain::HarnessKind;
use ordin_types::AgentRepositoryId;

struct Now;

impl Clock for Now {
    fn now(&self) -> Timestamp {
        Timestamp::now()
    }
}

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn home() -> RepositoryRef {
    RepositoryRef::Repository(AgentRepositoryId(uuid::Uuid::now_v7()))
}

/// `check_for_install` of the agent `root` over `parts`, as a trial of a draft agent: the parts are
/// both the source and staged.
pub(super) async fn install_check(parts: Vec<ModelPart>, root: &str) -> InstallCheckReport {
    let dir =
        Temp(std::env::temp_dir().join(format!("ordin-authoring-check-{}", uuid::Uuid::now_v7())));
    std::fs::create_dir_all(&dir.0).expect("a temporary folder");
    let repository = home();
    // A built agent is a draft: every part is staged, as a trial of the person's draft is.
    let staged: Vec<StagedPart> = parts
        .iter()
        .map(|part| StagedPart {
            part: part.clone(),
            repository: repository.clone(),
            repository_label: "built agent".to_owned(),
        })
        .collect();
    let source: Arc<dyn PartSource> = Arc::new(InMemorySource::new(&ContractFixture {
        repositories: vec![
            (repository.clone(), "built agent".to_owned(), parts),
            // The bundled catalogue's loop strategies, which every install resolves through.
            (
                RepositoryRef::Bundled,
                "bundled".to_owned(),
                vec![super::vocabulary_part(
                    "loop-strategy",
                    "loop-strategy",
                    "reactive",
                )],
            ),
        ],
        withdrawn: Vec::new(),
        refused: Vec::new(),
    }));
    let scope = SourceScope {
        home: repository,
        profile: Vec::new(),
        include_bundled: true,
    };
    let store = Datastore::open(DatastoreConfig::Sqlite {
        path: dir.0.join("journal.db"),
        backup_dir: dir.0.join("backups"),
    })
    .await
    .expect("open the datastore");
    let mut registry = MigrationRegistry::new();
    registry.register(MIGRATIONS).expect("the journal");
    registry
        .register(ordin_checker::migrations())
        .expect("the checker");
    registry
        .apply(&store, ApplyMode::ApplyPending)
        .await
        .expect("migrate");
    let journal = Arc::new(
        Journal::start(
            store,
            JournalOptions {
                automatic_pruning: false,
                prune_interval: Duration::from_secs(3600),
                clock: Arc::new(SystemClock),
            },
        )
        .await
        .expect("start the journal"),
    );
    let resolver = Arc::new(
        ResolverAndCompiler::new(ResolverConfig {
            bundle_root: dir.0.join("bundles"),
            compiler_version: "0.1.0-test".to_owned(),
        })
        .expect("a resolver"),
    );
    resolver
        .install_part_source(Arc::clone(&source))
        .expect("bind the resolver");
    let profile = Arc::new(
        OrganisationProfileService::start(
            ProfileMode::NotUsed,
            ProfileOptions {
                refresh_interval: Duration::from_secs(3600),
                clock: Arc::new(Now),
            },
        )
        .await
        .expect("the profile service"),
    );
    let checker = Checker::new(Arc::clone(&resolver), profile, journal);
    checker
        .install_part_source(Arc::clone(&source))
        .expect("bind the checker");
    let plan = resolver
        .resolve(&ResolveRequest {
            scope: scope.clone(),
            root_id: root.to_owned(),
            root_version: None,
            target_harness: HarnessKind::ClaudeCode,
            workspace_languages: Vec::new(),
            interface_language: "en-GB".to_owned(),
            pack_answers: Vec::new(),
            pack_changes: Vec::new(),
            overlay_changes: Vec::new(),
            replacements: Vec::new(),
            staged,
            allow_draft_root: true,
            source: Some(SourceOverride(Arc::clone(&source))),
        })
        .await
        .expect("a plan");
    checker
        .check_for_install(&InstallCheck {
            plan,
            scope,
            agent_instance_id: None,
            source: Some(SourceOverride(source)),
        })
        .await
        .expect("the install check")
}
