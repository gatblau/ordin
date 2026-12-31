//! The `register` tool against the real MCP Front. The front checks a tool's name and text when the program
//! starts, so a description it refuses keeps ordin from starting at all.

mod support;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use ordin_approval::{ApprovalConfig, ApprovalService};
use ordin_journal::{
    ApplyMode, Datastore, DatastoreConfig, Journal, JournalOptions, MigrationRegistry,
    ModuleMigrations, SystemClock, MIGRATIONS,
};
use ordin_mcp_front::{McpFront, McpFrontConfig};
use ordin_organisation_profile::{
    Clock, InstallerSettings, OrganisationProfileService, ProfileMode, ProfileOptions, Timestamp,
    MODULE_NAME, SQLITE_MIGRATIONS,
};
use ordin_rules::{
    CardWording, ControlLine, FactError, MessageRule, ProgramKind, Proposal, RulesConfig,
    RulesEngine, RulesHost, RunKey,
};
use ordin_service_api::blocks::StandardBlockCheck;
use ordin_types::wire::approval::AffectedItem;
use ordin_types::wire::rules::ActionProposal;
use ordin_types::{BackendId, RunId};
use serde_json::Value;
use support::{Rig, TempDir};

struct WallClock;

impl Clock for WallClock {
    fn now(&self) -> Timestamp {
        Timestamp::now()
    }
}

struct Host;

#[async_trait]
impl RulesHost for Host {
    async fn path_exists(&self, _: &RunKey, _: &str) -> Result<bool, FactError> {
        Ok(false)
    }
    async fn path_contains(&self, _: &RunKey, _: &str, _: &str) -> Result<bool, FactError> {
        Ok(false)
    }
    async fn read_text(&self, _: &RunKey, _: &str) -> Result<Option<String>, FactError> {
        Ok(None)
    }
    async fn append_line(&self, _: &RunKey, _: &str, _: &str) -> Result<(), FactError> {
        Ok(())
    }
    async fn remove(&self, _: &RunKey, _: &str) -> Result<(), FactError> {
        Ok(())
    }
    async fn runs_in_progress(&self, _: &str) -> Result<u32, FactError> {
        Ok(1)
    }
    async fn paused_run_with_command(&self, _: &[String], _: RunId) -> Result<bool, FactError> {
        Ok(false)
    }
    async fn run_ended(&self, _: &str) -> Result<Option<bool>, FactError> {
        Ok(None)
    }
    async fn setting_value(&self, _: Option<&str>, _: &str) -> Result<Value, FactError> {
        Ok(Value::Null)
    }
    async fn setting_rules(&self, _: &str) -> Result<Vec<(String, MessageRule)>, FactError> {
        Ok(Vec::new())
    }
    fn word(&self, _: &RunKey, _: &Proposal) -> CardWording {
        let affects = vec![AffectedItem::Record {
            label: "A record".to_owned(),
        }];
        CardWording {
            question: "Allow this action?".to_owned(),
            verb: "Allow".to_owned(),
            where_line: "This computer".to_owned(),
            affects: affects.clone(),
            changes: "The action runs.".to_owned(),
            content_label: None,
            proposal: ActionProposal {
                action: "Run a tool".to_owned(),
                destination: "This computer".to_owned(),
                affects,
                consequence: "The action runs.".to_owned(),
            },
        }
    }
    fn plain_line(&self, line: &ControlLine) -> String {
        format!("{} applies.", line.name)
    }
}

// spec: ordin-desktop/components/McpFront#ADR-100
#[tokio::test]
async fn the_front_accepts_the_register_tool_as_the_desktop_starts() {
    let rig = Rig::new().await;
    let dir = TempDir::new();
    let store = Datastore::open(DatastoreConfig::Sqlite {
        path: dir.0.join("journal.db"),
        backup_dir: dir.0.join("backups"),
    })
    .await
    .expect("datastore");
    let mut registry = MigrationRegistry::new();
    registry.register(MIGRATIONS).expect("journal");
    registry
        .register(ModuleMigrations {
            module: MODULE_NAME,
            sqlite: SQLITE_MIGRATIONS,
            postgres: &[],
        })
        .expect("profile");
    registry
        .register(ApprovalService::migrations())
        .expect("approval");
    registry.register(RulesEngine::migrations()).expect("rules");
    registry
        .apply(&store, ApplyMode::ApplyPending)
        .await
        .expect("migrations");
    let journal = Arc::new(
        Journal::start(
            store.clone(),
            JournalOptions {
                automatic_pruning: false,
                prune_interval: Duration::from_secs(86_400),
                clock: Arc::new(SystemClock),
            },
        )
        .await
        .expect("journal"),
    );
    let approvals = ApprovalService::new(
        store.clone(),
        journal.clone(),
        ApprovalConfig {
            backend: BackendId::new(),
            local_computer_name: "Test laptop".into(),
            approvers: None,
        },
    )
    .await
    .expect("approvals");
    let profile = OrganisationProfileService::start(
        ProfileMode::Read {
            pool: store.sqlite().expect("SQLite").clone().into(),
            data_root: dir.0.clone(),
            http: reqwest::Client::new(),
            build_defaults: InstallerSettings::default(),
        },
        ProfileOptions {
            refresh_interval: Duration::from_secs(3_600),
            clock: Arc::new(WallClock),
        },
    )
    .await
    .expect("profile");
    let engine = RulesEngine::new(
        store.clone(),
        journal.clone(),
        Arc::new(profile),
        approvals,
        Arc::new(Host),
        RulesConfig {
            ordin_servers: vec!["ordin".to_owned(), "work".to_owned()],
            ordin_server_prefixes: Vec::new(),
            protected_roots: vec![dir.0.join("protected")],
            app_data_root: dir.0.clone(),
            program: ProgramKind::Desktop,
            instance_name: "local".to_owned(),
        },
    );
    // The default configuration is the desktop's: a tool description has at most 120 characters.
    let front = McpFront::new(
        McpFrontConfig {
            app_data_root: dir.0.clone(),
            installation_id: uuid::Uuid::now_v7(),
            hook_program: PathBuf::from("/opt/ordin/ordin-hook"),
            ..McpFrontConfig::default()
        },
        engine,
        journal.as_ref().clone(),
        Arc::new(StandardBlockCheck),
        None,
    );
    front
        .register(rig.registers.tool_provider())
        .expect("the front takes the register tool");
}
