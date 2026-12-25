//! The team profile (OrdinServer.md SRV-TS-1, SRV-TS-3, SRV-PG-1): the Journal, the Organisation
//! Profile, Localisation, Identity, the Approval Service, the Remote API, the Service API and the
//! Team Server over one PostgreSQL database, and their orderly stop.

use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ordin_approval::{ApprovalConfig, ApprovalService};
use ordin_identity::{CredentialPool, IdentityConfig, IdentityService, Program};
use ordin_journal::{
    Datastore, Journal, JournalError, JournalOptions, MigrationRegistry, ModuleMigrations,
    SystemClock,
};
use ordin_localisation::{Localisation, LocalisationConfig, PreferenceStore};
use ordin_organisation_profile::{
    InstallerSettings, OrganisationProfileService, ProfileMode, ProfileOptions, ProfilePool,
};
use ordin_register_runtime::RegisterRuntime;
use ordin_remote_api::{
    RemoteApi, RemoteApiConfig, RemoteApiError, Serving, TEAM_MAX_PAIRED_DESKTOPS,
};
use ordin_service_api::ErrorSentences;
use ordin_team_knowledge_server::TeamKnowledgeServer;
use ordin_team_server::TeamServer;
use ordin_types::domain::ServerProfileKind;
use ordin_types::error::CodedError;
use ordin_types::time::Timestamp;
use ordin_types::BackendId;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::control::{self, ControlState};
use crate::data_root;
use crate::env::ServerEnv;
use crate::error::ServerError;
use crate::notify;
use crate::setup::Steps;
use crate::stop::{self, Signals};
use crate::team_api::{ServerErrorSentences, TeamServiceApi};
use crate::team_knowledge::{Answers, IdentityTokens};

/// Remote API requests in flight, then the Team Server's open transactions (SRV-TS-3).
const REMOTE_API_BOUND: Duration = Duration::from_secs(5);
const TEAM_SERVER_BOUND: Duration = Duration::from_secs(5);
/// Commands a pairing may send per second (Internal Logic 5.41).
const COMMANDS_PER_SECOND: u32 = 50;
/// The organisation profile is fetched again this often (2D-4).
const PROFILE_REFRESH: Duration = Duration::from_secs(60 * 60);

/// The modules' migrations, after the Journal's and the program's own; `remote_api` before
/// `team_server`, whose tables refer to its pairings.
// spec: ordin-desktop/components/OrdinServer#SRV-PG-1
pub fn register_migrations(registry: &mut MigrationRegistry) -> Result<(), JournalError> {
    registry.register(ApprovalService::migrations())?;
    registry.register(ModuleMigrations {
        module: ordin_organisation_profile::MODULE_NAME,
        sqlite: ordin_organisation_profile::SQLITE_MIGRATIONS,
        postgres: ordin_organisation_profile::POSTGRES_MIGRATIONS,
    })?;
    registry.register(ModuleMigrations {
        module: ordin_identity::MODULE_NAME,
        sqlite: ordin_identity::SQLITE_MIGRATIONS,
        postgres: ordin_identity::POSTGRES_MIGRATIONS,
    })?;
    registry.register(RemoteApi::migrations())?;
    registry.register(TeamServer::migrations())?;
    registry.register(RegisterRuntime::migrations())?;
    registry.register(TeamKnowledgeServer::migrations())
}

/// The running modules of the profile.
struct Modules {
    remote: RemoteApi,
    team: Arc<TeamServer>,
    /// The Service API holds it weakly, so it lives here.
    _register: Arc<RegisterRuntime>,
    knowledge: Arc<TeamKnowledgeServer>,
    nightly: JoinHandle<()>,
    steps: Arc<Steps>,
    serving: JoinHandle<Result<Serving, RemoteApiError>>,
    remote_stop: CancellationToken,
    retention: JoinHandle<()>,
    retention_stop: CancellationToken,
}

struct WallClock;

impl ordin_organisation_profile::Clock for WallClock {
    fn now(&self) -> Timestamp {
        Timestamp::now()
    }
}

/// The name desktops see for this server.
// spec: ordin-desktop/components/OrdinServer#SRV-WR-5
fn server_name() -> String {
    nix::unistd::gethostname()
        .ok()
        .and_then(|name| name.into_string().ok())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "ordin".to_owned())
}

fn failed<E: CodedError>(module: &'static str) -> impl Fn(E) -> ServerError {
    move |e| ServerError::start_failed(module, e.code())
}

/// The program's sentences and printed lines when no module is built yet (`setup profile team`,
/// `setup backup`, `setup restore`): the bundled catalogue, with no organisation profile.
pub async fn messages() -> Result<Arc<Localisation>, ServerError> {
    let profile = OrganisationProfileService::start(ProfileMode::NotUsed, profile_options())
        .await
        .map_err(failed("ordin-organisation-profile"))?;
    localisation(Arc::new(profile)).await
}

fn profile_options() -> ProfileOptions {
    ProfileOptions {
        refresh_interval: PROFILE_REFRESH,
        clock: Arc::new(WallClock),
    }
}

async fn localisation(
    profile: Arc<OrganisationProfileService>,
) -> Result<Arc<Localisation>, ServerError> {
    Localisation::start(
        LocalisationConfig {
            // The preference is a person's; Localisation keeps none on PostgreSQL.
            store: PreferenceStore::None,
            os_locales: Vec::new(),
            app_version: env!("CARGO_PKG_VERSION").to_owned(),
        },
        profile,
    )
    .await
    .map_err(failed("ordin-localisation"))
}

pub async fn start_journal(
    store: &Datastore,
    automatic_pruning: bool,
) -> Result<Journal, ServerError> {
    Journal::start(
        store.clone(),
        JournalOptions {
            automatic_pruning,
            prune_interval: Duration::from_secs(24 * 3600),
            clock: Arc::new(SystemClock),
        },
    )
    .await
    .map_err(failed("ordin-journal"))
}

/// The modules a running server and an in-process setup command share, not serving.
pub struct Parts {
    remote: RemoteApi,
    team: Arc<TeamServer>,
    register: Arc<RegisterRuntime>,
    knowledge: Arc<TeamKnowledgeServer>,
    localisation: Arc<Localisation>,
}

impl Parts {
    pub fn steps(&self) -> Steps {
        Steps {
            remote: self.remote.clone(),
            team: self.team.clone(),
            knowledge: self.knowledge.clone(),
            localisation: self.localisation.clone(),
        }
    }
}

/// Builds the modules in dependency order.
// spec: ordin-desktop/components/OrdinServer#SRV-TS-1
pub async fn build(
    env: &ServerEnv,
    store: &Datastore,
    journal: &Journal,
) -> Result<Parts, ServerError> {
    let pool = store
        .postgres()
        .ok_or_else(ServerError::team_database_not_set)?;
    let http = crate::http::outbound_client()
        .map_err(|_| ServerError::unexpected("the outbound HTTP client cannot be built"))?;
    let profile = Arc::new(
        OrganisationProfileService::start(
            ProfileMode::Read {
                pool: ProfilePool::Postgres(pool.clone()),
                data_root: env.data_dir.clone(),
                http: http.clone(),
                build_defaults: InstallerSettings::default(),
            },
            profile_options(),
        )
        .await
        .map_err(failed("ordin-organisation-profile"))?,
    );
    let localisation = localisation(profile.clone()).await?;
    let sentences: Arc<dyn ErrorSentences> = Arc::new(ServerErrorSentences {
        localisation: localisation.clone(),
    });

    // Identity's own codes pass through (Internal Logic 4).
    let secrets_failed =
        |e: ordin_identity::CredError| ServerError::named(e.code(), sentences.sentence(e.code()));
    let secret_backend = ordin_identity::server_secret_backend(
        env.dbus_session_bus_address.as_deref(),
        env.secrets_key_file.as_deref(),
        env.secrets_key_credential.as_deref(),
    )
    .map_err(secrets_failed)?;
    let identity = Arc::new(
        IdentityService::new(
            IdentityConfig {
                // The nearest of Identity's programs: a server with a database, and no browser.
                // spec: ordin-desktop/components/IdentityAndCredentials#ID-WR-1
                program: Program::PersonalServer,
                data_root: env.data_dir.clone(),
                keychain_service: "org.ordin.server".to_owned(),
                secret_backend,
                github_app_client_id: None,
                microsoft_client_id: None,
                http,
                browser: None,
            },
            Some(CredentialPool::Postgres(pool.clone())),
        )
        .await
        .map_err(secrets_failed)?,
    );

    let server_name = server_name();
    let approvals = ApprovalService::new(
        store.clone(),
        Arc::new(journal.clone()),
        ApprovalConfig {
            backend: BackendId(journal.backend_uuid()),
            local_computer_name: server_name.clone(),
            approvers: None,
        },
    )
    .await
    .map_err(failed("ordin-approval"))?;
    journal.subscribe(approvals.event_sink());
    journal.register_prune_participant(approvals.prune_participant());

    let api = Arc::new(TeamServiceApi::new(
        server_name.clone(),
        journal.clone(),
        approvals.clone(),
        sentences.clone(),
    ));
    let remote = RemoteApi::new(
        RemoteApiConfig {
            server_name,
            commands_per_second: COMMANDS_PER_SECOND,
            max_paired_desktops: TEAM_MAX_PAIRED_DESKTOPS,
        },
        api.clone(),
        sentences,
        approvals,
        journal.clone(),
        identity.clone(),
        profile,
    );
    journal.register_prune_participant(Arc::new(remote.clone()));

    // The build switches `team-workspace` and `team-memory` are one with `team-profile` here.
    let team = TeamServer::open(
        Some(pool.clone()),
        env.team.clone(),
        remote.clone(),
        true,
        true,
    )
    .await
    .map_err(failed("ordin-team-server"))?;
    api.set_team_server(&team);
    // The team's functions; `register-runtime` is one with `team-profile` too.
    let register = Arc::new(RegisterRuntime::new(pool.clone(), team.clone()));
    team.register_function(register.policy());
    api.set_register(&register);
    // spec: ordin-desktop/components/OrdinServer#SRV-TS-1
    let knowledge = Arc::new(
        TeamKnowledgeServer::new(
            pool.clone(),
            team.clone(),
            &env.data_dir,
            Arc::new(IdentityTokens(identity)),
        )
        .map_err(|_| ServerError::unexpected("the knowledge HTTP client cannot be built"))?,
    );
    team.register_function(knowledge.policy());
    api.set_knowledge(&knowledge);
    remote.set_team_knowledge(Arc::new(Answers(Arc::downgrade(&knowledge))));
    Ok(Parts {
        remote,
        team,
        register,
        knowledge,
        localisation,
    })
}

/// Builds the modules and starts serving.
async fn compose(
    env: &ServerEnv,
    store: &Datastore,
    journal: &Journal,
) -> Result<Modules, ServerError> {
    let parts = build(env, store, journal).await?;
    let steps = Arc::new(parts.steps());
    let Parts {
        remote,
        team,
        register,
        knowledge,
        ..
    } = parts;
    // After a restore every desktop loads everything again (TeamServer.md Internal Logic 12).
    if let Some(at) = std::fs::read_to_string(data_root::restored_mark(&env.data_dir))
        .ok()
        .and_then(|text| ordin_types::time::parse_rfc3339_ms_utc(text.trim()).ok())
    {
        remote.restored_at(Timestamp(at));
    }

    let retention_stop = CancellationToken::new();
    let retention = tokio::spawn(team.clone().run_retention(retention_stop.clone()));
    let nightly = tokio::spawn(knowledge.clone().run_nightly(retention_stop.clone()));
    let remote_stop = CancellationToken::new();
    let serving = tokio::spawn({
        let (remote, stop) = (remote.clone(), remote_stop.clone());
        async move { remote.serve(stop).await }
    });
    let mut modules = Modules {
        remote,
        team,
        _register: register,
        knowledge,
        nightly,
        steps,
        serving,
        remote_stop,
        retention,
        retention_stop,
    };
    modules.started().await?;
    Ok(modules)
}

impl Modules {
    /// Returns once the Remote API serves (or the profile keeps it off); an address it cannot use
    /// refuses the start.
    async fn started(&mut self) -> Result<(), ServerError> {
        while !self.remote.is_serving() {
            if self.serving.is_finished() {
                return self.ended().await.map_or(Ok(()), Err);
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        Ok(())
    }

    /// Waits for `serve` to end by itself: the failure it ended with, or `None` when the
    /// organisation profile switched listening off.
    async fn ended(&mut self) -> Option<ServerError> {
        match (&mut self.serving).await {
            Ok(Ok(_)) => None,
            Ok(Err(e)) => Some(ServerError::start_failed("ordin-remote-api", e.code())),
            Err(_) => Some(ServerError::unexpected(
                "the Remote API stopped unexpectedly",
            )),
        }
    }
}

/// Runs the team profile until a stop signal.
pub async fn run_until_stopped(
    env: &ServerEnv,
    store: Datastore,
    started: Instant,
) -> Result<(), ServerError> {
    let signals = Signals::install()?;
    let journal = start_journal(&store, true).await?;
    let mut modules = compose(env, &store, &journal).await?;

    let run = data_root::run_dir(&env.data_dir);
    let socket = data_root::control_socket(&env.data_dir);
    let listener = control::bind(&socket)
        .map_err(|_| ServerError::unexpected("the control socket cannot be opened"))?;
    let control_stop = CancellationToken::new();
    let control_task = tokio::spawn(control::serve(
        listener,
        ControlState {
            journal: journal.clone(),
            profile: ServerProfileKind::Team,
            started_at: Timestamp::now(),
            owner_uid: nix::unistd::geteuid().as_raw(),
            setup: Some(modules.steps.clone()),
        },
        control_stop.clone(),
    ));
    let _ = std::fs::write(run.join("started"), Timestamp::now().to_wire());
    let _ = std::fs::remove_file(run.join("clean-stop"));
    tracing::info!(
        component = "server",
        profile = "team",
        version = env!("CARGO_PKG_VERSION"),
        "start"
    );
    tracing::info!(
        component = "server",
        start_ms = started.elapsed().as_millis() as u64,
        "ready"
    );
    notify::tell(env.notify_socket.as_ref(), "READY=1");
    let watchdog_stop = CancellationToken::new();
    if let (Some(socket), true) = (env.notify_socket.clone(), env.watchdog) {
        tokio::spawn(notify::watchdog(
            socket,
            journal.clone(),
            watchdog_stop.clone(),
        ));
    }

    // A signal begins the stop; so does a Remote API that failed on its own, which ends the program
    // with that failure so the supervisor starts it again.
    let mut signal = std::pin::pin!(signals.first());
    let mut serving = !modules.serving.is_finished();
    let (reason, outcome) = loop {
        tokio::select! {
            signal = &mut signal => break (signal.name(), Ok(())),
            failure = modules.ended(), if serving => match failure {
                Some(failure) => break ("remote_api", Err(failure)),
                None => serving = false,
            },
        }
    };

    let stopping = Instant::now();
    notify::tell(env.notify_socket.as_ref(), "STOPPING=1");
    watchdog_stop.cancel();
    stop::step("control_socket", stop::STEP_BOUND, async {
        control_stop.cancel();
        let _ = control_task.await;
        let _ = std::fs::remove_file(&socket);
    })
    .await;
    stop_in_order(
        async {
            modules.remote_stop.cancel();
            if serving {
                let _ = (&mut modules.serving).await;
            }
        },
        async {
            modules.retention_stop.cancel();
            let _ = modules.retention.await;
            // A read half done is done again at the next question.
            modules.knowledge.stop();
            let _ = modules.nightly.await;
            modules.team.finish_transactions().await;
        },
        journal.shutdown(),
    )
    .await;
    stop::step("datastore", stop::STEP_BOUND, store.close()).await;
    let _ = std::fs::write(run.join("clean-stop"), Timestamp::now().to_wire());
    tracing::info!(
        component = "server",
        signal = reason,
        duration_ms = stopping.elapsed().as_millis() as u64,
        "stop"
    );
    outcome
}

/// The modules' stop: Remote API requests in flight, then the Team Server's open transactions, then
/// the Journal, each within its bound.
// spec: ordin-desktop/components/OrdinServer#SRV-TS-3
async fn stop_in_order(
    remote_api: impl Future<Output = ()>,
    team_server: impl Future<Output = ()>,
    journal: impl Future<Output = ()>,
) {
    stop::step("remote_api", REMOTE_API_BOUND, remote_api).await;
    stop::step("team_server", TEAM_SERVER_BOUND, team_server).await;
    stop::step("journal", stop::STEP_BOUND, journal).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    type Trace = Mutex<Vec<(&'static str, u64)>>;

    /// A module whose stop records when it began (in whole seconds) and lasts `takes`.
    async fn module(
        name: &'static str,
        takes: Duration,
        began: tokio::time::Instant,
        trace: &Trace,
    ) {
        trace
            .lock()
            .unwrap()
            .push((name, began.elapsed().as_secs()));
        tokio::time::sleep(takes).await;
    }

    async fn stopped(takes: Duration) -> (Vec<(&'static str, u64)>, u64) {
        let trace = Trace::default();
        let began = tokio::time::Instant::now();
        stop_in_order(
            module("remote_api", takes, began, &trace),
            module("team_server", takes, began, &trace),
            module("journal", takes, began, &trace),
        )
        .await;
        (trace.into_inner().unwrap(), began.elapsed().as_secs())
    }

    #[tokio::test(start_paused = true)]
    async fn a_module_that_overruns_its_bound_does_not_hold_the_next_one() {
        let (trace, all) = stopped(Duration::from_secs(3600)).await;
        assert_eq!(
            trace,
            [("remote_api", 0), ("team_server", 5), ("journal", 10)]
        );
        assert_eq!(all, 12);
    }

    #[tokio::test(start_paused = true)]
    async fn each_module_ends_before_the_next_begins() {
        let (trace, all) = stopped(Duration::from_secs(1)).await;
        assert_eq!(
            trace,
            [("remote_api", 0), ("team_server", 1), ("journal", 2)]
        );
        assert_eq!(all, 3);
    }
}
