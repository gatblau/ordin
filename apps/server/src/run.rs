//! What each command does (OrdinServer.md Internal Logic 1 to 4, 8 and 11), for the parts every
//! profile shares.

use std::time::Instant;

use ordin_journal::{ApplyMode, Datastore, DatastoreConfig, MigrationRegistry, MIGRATIONS};
use ordin_types::domain::ServerProfileKind;
use ordin_types::error::CodedError;
use ordin_types::log::LogSink;

use crate::cli::Command;
use crate::control;
use crate::data_root;
use crate::env::ServerEnv;
use crate::error::{ServerError, SERVER_PROFILE_MISMATCH};
use crate::profile;

/// Daily log files kept (A-09).
const LOG_FILES_KEPT: usize = 14;
/// PostgreSQL connections of the one pool.
const MAX_CONNECTIONS: u32 = 10;

pub async fn run(command: Command) -> Result<(), ServerError> {
    match command {
        Command::Start => start().await,
        Command::Health => health().await,
        #[cfg(feature = "team-profile")]
        Command::Setup { step } => crate::setup::run(step).await,
        #[cfg(not(feature = "team-profile"))]
        Command::Setup { .. } => Err(ServerError::profile_not_built("team")),
        // spec: ordin-desktop/components/OrdinServer#SRV-TS-1
        Command::Agent { .. } => Err(ServerError::profile_not_built("agent")),
    }
}

async fn health() -> Result<(), ServerError> {
    let env = ServerEnv::read()?;
    data_root::prepare(&env.data_dir)?;
    let _guard = ordin_types::log::install(LogSink::Stderr, env.log_level);
    control::health(&data_root::control_socket(&env.data_dir)).await
}

/// The daily log files, for `start` and the setup commands.
pub fn install_log(env: &ServerEnv) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    ordin_types::log::install(
        LogSink::DailyFiles {
            dir: data_root::logs_dir(&env.data_dir),
            prefix: "ordin-server.log",
            suffix: "",
            keep: LOG_FILES_KEPT,
        },
        env.log_level,
    )
}

async fn start() -> Result<(), ServerError> {
    let started = Instant::now();
    // Steps 1 and 2.
    let mut env = ServerEnv::read()?;
    data_root::prepare(&env.data_dir)?;
    let _lock = data_root::lock(&env.data_dir)?;
    // Step 3: daily files `ordin-server.log.<date>`; errors before this went to standard error only.
    let _guard = install_log(&env);
    // Step 4: the one datastore and the one migration registry.
    // The URL is moved into the one connect call and dropped after it.
    let url = env.team_database_url.take();
    // The team profile refuses SQLite, so a build with no other profile opens no SQLite file.
    // spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-1
    #[cfg(all(feature = "team-profile", not(feature = "personal-profile")))]
    if url.is_none() {
        return Err(ServerError::team_database_not_set());
    }
    let store = open_datastore(&env, url).await?;
    let outcome = start_on(&env, store.clone(), started).await;
    store.close().await;
    outcome
}

pub async fn open_datastore(
    env: &ServerEnv,
    url: Option<ordin_journal::DatabaseUrl>,
) -> Result<Datastore, ServerError> {
    let config = match url {
        Some(url) => DatastoreConfig::Postgres {
            url,
            max_connections: MAX_CONNECTIONS,
        },
        None => DatastoreConfig::Sqlite {
            path: env.data_dir.join("ordin.db"),
            backup_dir: env.data_dir.join("backups"),
        },
    };
    Datastore::open(config)
        .await
        .map_err(|e| ServerError::start_failed("ordin-journal", e.code()))
}

/// The one migration registry, applied.
pub async fn migrate(store: &Datastore) -> Result<(), ServerError> {
    let mut registry = MigrationRegistry::new();
    let registered = registry
        .register(MIGRATIONS)
        .and_then(|()| registry.register(profile::migrations()));
    // Only the team profile runs on PostgreSQL here, and its modules' tables are there or nowhere.
    #[cfg(feature = "team-profile")]
    let registered = registered.and_then(|()| match store {
        Datastore::Postgres(_) => crate::team::register_migrations(&mut registry),
        Datastore::Sqlite(_) => Ok(()),
    });
    registered.map_err(|e| ServerError::start_failed("ordin-journal", e.code()))?;
    registry
        .apply(store, ApplyMode::ApplyPending)
        .await
        .map(|_| ())
        .map_err(|e| ServerError::start_failed("ordin-journal", e.code()))
}

async fn start_on(env: &ServerEnv, store: Datastore, started: Instant) -> Result<(), ServerError> {
    migrate(&store).await?;
    let Some(record) = profile::read(&store).await? else {
        return Err(ServerError::not_set_up());
    };
    match record.profile {
        ServerProfileKind::Agent => Err(ServerError::named(
            SERVER_PROFILE_MISMATCH,
            "This server is set up for the agent profile; use ordin-server agent start.",
        )),
        ServerProfileKind::Personal => Err(ServerError::profile_not_built("personal")),
        #[cfg(feature = "team-profile")]
        ServerProfileKind::Team => crate::team::run_until_stopped(env, store, started).await,
        #[cfg(not(feature = "team-profile"))]
        ServerProfileKind::Team => {
            let _ = (env, started);
            Err(ServerError::profile_not_built("team"))
        }
    }
}
