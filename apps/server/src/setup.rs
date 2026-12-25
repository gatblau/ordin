//! The team profile's setup commands (OrdinServer.md SRV-TS-2, Internal Logic 9): run by the
//! unprivileged service user, through the control socket when a server runs and in-process otherwise.

use std::io::Read as _;
use std::net::IpAddr;
use std::path::Path;
use std::sync::Arc;

use ordin_journal::Datastore;
use ordin_localisation::{id, ArgValue, Localisation, MessageArgs, MessageId};
use ordin_remote_api::{ListenSettings, RemoteApi, RemoteApiError};
use ordin_service_api::CallOrigin;
use ordin_team_knowledge_server::{
    CredentialUse, SourceCredential, TeamKnowledgeError, TeamKnowledgeServer,
};
use ordin_team_server::{Member, TeamServer, TeamServerError};
use ordin_types::domain::register::{TeamFunction, TeamRole};
use ordin_types::domain::ServerProfileKind;
use ordin_types::error::CodedError;
use ordin_types::wire::team_knowledge::{KnowledgeSource, SourceSpec};
use ordin_types::TeamId;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::cli::{OnOff, ProfileName, Setup, SourceCredentialStep, Team};
use crate::env::ServerEnv;
use crate::error::{
    ServerError, SERVER_ALREADY_RUNNING, SERVER_LISTENING_FORBIDDEN, SERVER_LISTENING_NOT_SET,
    SERVER_LISTEN_ADDRESS_REFUSED, SERVER_PAIRING_NAME_AMBIGUOUS, SERVER_PORT_INVALID,
    SERVER_PROFILE_IMMUTABLE, SVC_NOT_IN_THIS_VERSION,
};
use crate::{backup, control, data_root, profile, run, team};

/// One setup step as it travels over the control socket.
///
/// `setup profile team`, `setup backup` and `setup restore` never travel: the first is refused once a
/// server runs, a backup is read from the database by the command itself, and a restore needs the
/// server stopped.
// spec: ordin-desktop/components/OrdinServer#SRV-WR-6
#[derive(Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case", deny_unknown_fields)]
pub enum SetupStep {
    Listen {
        address: Option<IpAddr>,
        port: Option<u16>,
        certificate_pem: Option<String>,
        key_pem: Option<String>,
        off: bool,
    },
    Team {
        action: TeamAction,
    },
    Functions {
        function: TeamFunction,
        on: bool,
    },
    SourceCredential {
        action: SourceCredentialAction,
    },
}

// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-1
#[derive(Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum SourceCredentialAction {
    Add {
        name: String,
        kind: CredentialUse,
        host: String,
        token: String,
    },
    List,
    Remove {
        name: String,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum TeamAction {
    Create {
        name: String,
    },
    List,
    Invite {
        team: String,
        role: TeamRole,
    },
    SetRole {
        team: String,
        computer_name: String,
        role: TeamRole,
    },
    Remove {
        team: String,
        computer_name: String,
    },
}

/// `ordin-server setup …`: prints the step's lines on standard output.
// spec: ordin-desktop/components/OrdinServer#SRV-TS-2
pub async fn run(command: Setup) -> Result<(), ServerError> {
    let env = ServerEnv::read()?;
    data_root::prepare(&env.data_dir)?;
    let _guard = run::install_log(&env);
    let lines = match command {
        Setup::Profile {
            profile: ProfileName::Team,
        } => choose_team_profile(env).await?,
        Setup::Backup => backup::backup(env).await?,
        Setup::Restore { file } => backup::restore(env, &file).await?,
        Setup::Listen { off: true, .. } => {
            let step = SetupStep::Listen {
                address: None,
                port: None,
                certificate_pem: None,
                key_pem: None,
                off: true,
            };
            send_or_run(env, step).await?
        }
        Setup::Listen {
            address,
            port,
            certificate,
            key,
            off: false,
        } => {
            let step = SetupStep::Listen {
                address,
                port: Some(checked_port(port)?),
                certificate_pem: certificate.as_deref().map(read_pem).transpose()?,
                key_pem: key.as_deref().map(read_pem).transpose()?,
                off: false,
            };
            send_or_run(env, step).await?
        }
        Setup::Functions { state, function } => {
            let step = SetupStep::Functions {
                function: function.into(),
                on: state == OnOff::On,
            };
            send_or_run(env, step).await?
        }
        Setup::SourceCredential { step } => {
            let action = match step {
                SourceCredentialStep::Add { name, kind, host } => SourceCredentialAction::Add {
                    name,
                    kind: kind.into(),
                    host,
                    token: read_token()?,
                },
                SourceCredentialStep::List => SourceCredentialAction::List,
                SourceCredentialStep::Remove { name } => SourceCredentialAction::Remove { name },
            };
            send_or_run(env, SetupStep::SourceCredential { action }).await?
        }
        Setup::Team { step } => {
            let action = match step {
                Team::Create { name } => TeamAction::Create { name },
                Team::List => TeamAction::List,
                Team::Invite { team, role } => TeamAction::Invite {
                    team,
                    role: role.into(),
                },
                Team::SetRole {
                    team,
                    computer_name,
                    role,
                } => TeamAction::SetRole {
                    team,
                    computer_name,
                    role: role.into(),
                },
                Team::Remove {
                    team,
                    computer_name,
                } => TeamAction::Remove {
                    team,
                    computer_name,
                },
            };
            send_or_run(env, SetupStep::Team { action }).await?
        }
    };
    for line in lines {
        println!("{line}");
    }
    Ok(())
}

/// The token on standard input, without its line end; never an argument, which other people on the
/// computer could read.
// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-1
fn read_token() -> Result<String, ServerError> {
    let mut text = Zeroizing::new(String::new());
    std::io::stdin()
        .take(8 * 1024)
        .read_to_string(&mut text)
        .map_err(|_| ServerError::named("SVC_INPUT_INVALID", "The token cannot be read."))?;
    let token = text.trim();
    if token.is_empty() {
        return Err(ServerError::named(
            "SVC_INPUT_INVALID",
            "Give the token on standard input.",
        ));
    }
    Ok(token.to_owned())
}

fn checked_port(port: u32) -> Result<u16, ServerError> {
    u16::try_from(port)
        .ok()
        .filter(|port| *port >= 1025)
        .ok_or_else(port_invalid)
}

fn port_invalid() -> ServerError {
    ServerError::named(SERVER_PORT_INVALID, "Choose a port from 1025 to 65535.")
}

fn read_pem(path: &Path) -> Result<String, ServerError> {
    std::fs::read_to_string(path).map_err(|_| {
        ServerError::named(
            RemoteApiError::TlsMaterialInvalid.code(),
            format!("{} cannot be read.", path.display()),
        )
    })
}

/// Internal Logic 2 and 9: the data-root lock says whether a server runs. Held: the step goes to the
/// control socket. Free: this command holds it while it runs the step in-process.
async fn send_or_run(env: ServerEnv, step: SetupStep) -> Result<Vec<String>, ServerError> {
    match data_root::lock(&env.data_dir) {
        Ok(_lock) => run_in_process(env, step).await,
        Err(e) if e.code == SERVER_ALREADY_RUNNING => {
            control::setup(&data_root::control_socket(&env.data_dir), step).await
        }
        Err(e) => Err(e),
    }
}

async fn run_in_process(mut env: ServerEnv, step: SetupStep) -> Result<Vec<String>, ServerError> {
    let store = team_store(&mut env).await?;
    let outcome = async {
        match profile::read(&store).await? {
            Some(record) if record.profile == ServerProfileKind::Team => {}
            Some(_) => return Err(immutable()),
            None => return Err(ServerError::not_set_up()),
        }
        let journal = team::start_journal(&store, false).await?;
        let outcome = match team::build(&env, &store, &journal).await {
            Ok(parts) => parts.steps().run(step).await,
            Err(e) => Err(e),
        };
        journal.shutdown().await;
        outcome
    }
    .await;
    store.close().await;
    outcome
}

/// The team database, migrated.
async fn team_store(env: &mut ServerEnv) -> Result<Datastore, ServerError> {
    let url = env
        .team_database_url
        .take()
        .ok_or_else(ServerError::team_database_not_set)?;
    let store = run::open_datastore(env, Some(url)).await?;
    match run::migrate(&store).await {
        Ok(()) => Ok(store),
        Err(e) => {
            store.close().await;
            Err(e)
        }
    }
}

fn immutable() -> ServerError {
    ServerError::named(
        SERVER_PROFILE_IMMUTABLE,
        "The profile is fixed for this installation.",
    )
}

/// `setup profile team`: writes the one `server_profiles` row. A running server has a profile already.
async fn choose_team_profile(mut env: ServerEnv) -> Result<Vec<String>, ServerError> {
    let _lock = match data_root::lock(&env.data_dir) {
        Ok(lock) => lock,
        Err(e) if e.code == SERVER_ALREADY_RUNNING => return Err(immutable()),
        Err(e) => return Err(e),
    };
    let store = team_store(&mut env).await?;
    let written = async {
        if profile::read(&store).await?.is_some() {
            return Err(immutable());
        }
        profile::write_team(&store).await
    }
    .await;
    store.close().await;
    written?;
    let say = Say(team::messages().await?);
    Ok(vec![say.line(id::SERVER_SETUP_PROFILE_TEAM, &[])])
}

/// The catalogue's messages as terminal lines.
pub struct Say(pub Arc<Localisation>);

impl Say {
    pub fn line(&self, message: MessageId, args: &[(&'static str, &str)]) -> String {
        let args = args.iter().fold(MessageArgs::new(), |all, (name, value)| {
            all.with(name, ArgValue::Text((*value).to_owned()))
        });
        // Fluent wraps each value in direction marks, which a terminal shows or copies as rubbish.
        self.0
            .message(message, &args)
            .replace(['\u{2068}', '\u{2069}'], "")
    }
}

/// What a step acts on: the running server's modules, or the same ones built by the command.
pub struct Steps {
    pub remote: RemoteApi,
    pub team: Arc<TeamServer>,
    pub knowledge: Arc<TeamKnowledgeServer>,
    pub localisation: Arc<Localisation>,
}

/// The setup commands' origin: no remote transport ever sets it, and it passes every role check.
const OPERATOR: CallOrigin = CallOrigin::LocalScreens;

impl Steps {
    pub async fn run(&self, step: SetupStep) -> Result<Vec<String>, ServerError> {
        match step {
            SetupStep::Listen { off: true, .. } => {
                self.remote
                    .configure_listening(None)
                    .await
                    .map_err(|e| self.listen_error(&e))?;
                Ok(vec![self.say(id::SERVER_SETUP_LISTENING_OFF, &[])])
            }
            SetupStep::Listen {
                address: Some(address),
                port: Some(port),
                certificate_pem: Some(certificate_chain_pem),
                key_pem: Some(key_pem),
                off: false,
            } => {
                self.remote
                    .configure_listening(Some(ListenSettings {
                        address,
                        port,
                        certificate_chain_pem,
                        key_pem: Zeroizing::new(key_pem),
                    }))
                    .await
                    .map_err(|e| self.listen_error(&e))?;
                Ok(vec![self.say(
                    id::SERVER_SETUP_LISTENING,
                    &[
                        ("address", &address.to_string()),
                        ("port", &port.to_string()),
                    ],
                )])
            }
            // The command line asks for all four; only another program could leave one out.
            SetupStep::Listen { .. } => Err(self.coded("SVC_INPUT_INVALID")),
            SetupStep::Functions { function, on } => self.functions(function, on).await,
            SetupStep::Team { action } => self.team(action).await,
            SetupStep::SourceCredential { action } => self.source_credential(action).await,
        }
    }

    fn say(&self, message: MessageId, args: &[(&'static str, &str)]) -> String {
        Say(self.localisation.clone()).line(message, args)
    }

    /// A module's code with its catalogue sentence.
    fn coded(&self, code: &'static str) -> ServerError {
        ServerError::named(
            code,
            self.localisation.error_sentence(code, &MessageArgs::new()),
        )
    }

    fn team_error(&self, error: TeamServerError) -> ServerError {
        self.coded(error.code)
    }

    /// Internal Logic 9.3: three codes are the program's own; the others print as they are.
    // spec: ordin-desktop/components/OrdinServer#SERVER_LISTEN_ADDRESS_REFUSED
    fn listen_error(&self, error: &RemoteApiError) -> ServerError {
        match error {
            RemoteApiError::AddressNotPrivate => ServerError::named(
                SERVER_LISTEN_ADDRESS_REFUSED,
                "Only a loopback or private address can be used.",
            ),
            RemoteApiError::PortInvalid => port_invalid(),
            RemoteApiError::ListeningForbidden => ServerError {
                code: SERVER_LISTENING_FORBIDDEN,
                ..self.coded(error.code())
            },
            other => self.coded(other.code()),
        }
    }

    async fn functions(
        &self,
        function: TeamFunction,
        on: bool,
    ) -> Result<Vec<String>, ServerError> {
        let name = function_name(function);
        if on && !self.team.function_built(function) {
            return Err(ServerError::named(
                SVC_NOT_IN_THIS_VERSION,
                format!("The {name} function is not in this build of ordin-server."),
            ));
        }
        self.team
            .set_function(function, on)
            .await
            .map_err(|e| self.team_error(e))?;
        let message = if on {
            id::SERVER_SETUP_FUNCTION_ON
        } else {
            id::SERVER_SETUP_FUNCTION_OFF
        };
        Ok(vec![self.say(message, &[("function", name)])])
    }

    async fn team(&self, action: TeamAction) -> Result<Vec<String>, ServerError> {
        match action {
            TeamAction::Create { name } => {
                let name = name.trim();
                if !(1..=80).contains(&name.chars().count()) {
                    return Err(ServerError::named(
                        "SVC_INPUT_INVALID",
                        "A team's name has 1 to 80 characters.",
                    ));
                }
                if self.find_team(name).await?.is_some() {
                    return Err(ServerError::named(
                        "SVC_INPUT_INVALID",
                        format!("There is already a team called \"{name}\"."),
                    ));
                }
                self.team
                    .create_team(name)
                    .await
                    .map_err(|e| self.team_error(e))?;
                Ok(vec![
                    self.say(id::SERVER_SETUP_TEAM_CREATED, &[("team", name)])
                ])
            }
            TeamAction::List => self.list().await,
            TeamAction::Invite { team, role } => {
                let team_id = self.known_team(&team).await?;
                // spec: ordin-desktop/components/OrdinServer#SERVER_LISTENING_NOT_SET
                let not_listening = || {
                    ServerError::named(
                        SERVER_LISTENING_NOT_SET,
                        "Run ordin-server setup listen first.",
                    )
                };
                let listening = self.remote.listening().await;
                if listening.map_err(|e| self.coded(e.code()))?.is_none() {
                    return Err(not_listening());
                }
                // Before the invitation, so that a refusal leaves none open.
                let mut lines = self.sources_of(team_id, &team).await?;
                let invited = self
                    .team
                    .invite(team_id, &OPERATOR, role)
                    .await
                    .map_err(|e| self.team_error(e))?;
                let line = invited.pairing_line.ok_or_else(not_listening)?;
                let until = invited.expires_at.to_wire();
                lines.push(self.say(
                    id::SERVER_SETUP_INVITE,
                    &[("team", &team), ("until", &until)],
                ));
                lines.push(line);
                Ok(lines)
            }
            TeamAction::SetRole {
                team,
                computer_name,
                role,
            } => {
                let (team_id, member) = self.known_member(&team, &computer_name).await?;
                self.team
                    .set_role(team_id, &OPERATOR, member.desktop_pairing_id, role)
                    .await
                    .map_err(|e| self.team_error(e))?;
                Ok(vec![self.say(
                    id::SERVER_SETUP_ROLE_SET,
                    &[
                        ("computer", &computer_name),
                        ("team", &team),
                        ("role", &self.role_name(role)),
                    ],
                )])
            }
            // spec: ordin-desktop/components/TeamServer#TS-PG-3
            TeamAction::Remove {
                team,
                computer_name,
            } => {
                let (team_id, member) = self.known_member(&team, &computer_name).await?;
                self.team
                    .remove(team_id, &OPERATOR, member.desktop_pairing_id)
                    .await
                    .map_err(|e| self.team_error(e))?;
                Ok(vec![self.say(
                    id::SERVER_SETUP_MEMBER_REMOVED,
                    &[("computer", &computer_name), ("team", &team)],
                )])
            }
        }
    }

    /// What whoever joins may read: the team's sources, each on its own line; nothing when it has none
    /// or the function is off.
    // spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-8
    async fn sources_of(&self, team: TeamId, name: &str) -> Result<Vec<String>, ServerError> {
        let sources = match self.knowledge.sources(team, &OPERATOR).await {
            Ok(sources) => sources,
            Err(e) if e.code() == "TSRV_FUNCTION_OFF" => Vec::new(),
            Err(e) => return Err(self.knowledge_error(&e)),
        };
        if sources.is_empty() {
            return Ok(Vec::new());
        }
        let mut lines = vec![self.say(id::SERVER_SETUP_INVITE_SOURCES, &[("team", name)])];
        lines.extend(sources.iter().map(|s| format!("  {}", place_of(s))));
        Ok(lines)
    }

    fn knowledge_error(&self, error: &TeamKnowledgeError) -> ServerError {
        self.coded(error.code())
    }

    // spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-1
    async fn source_credential(
        &self,
        action: SourceCredentialAction,
    ) -> Result<Vec<String>, ServerError> {
        match action {
            SourceCredentialAction::Add {
                name,
                kind,
                host,
                token,
            } => {
                let host = host.to_ascii_lowercase();
                let line = self.say(
                    id::SERVER_SETUP_SOURCE_CREDENTIAL_ADDED,
                    &[("name", &name), ("host", &host)],
                );
                self.knowledge
                    .add_credential(SourceCredential { name, kind, host }, Zeroizing::new(token))
                    .await
                    .map_err(|e| self.knowledge_error(&e))?;
                Ok(vec![line])
            }
            SourceCredentialAction::List => {
                let held = self.knowledge.credentials().await;
                let held = held.map_err(|e| self.knowledge_error(&e))?;
                if held.is_empty() {
                    return Ok(vec![self.say(id::SERVER_SETUP_SOURCE_CREDENTIAL_NONE, &[])]);
                }
                Ok(held
                    .iter()
                    .map(|c| format!("{}: {}, {}", c.name, c.kind.as_str(), c.host))
                    .collect())
            }
            SourceCredentialAction::Remove { name } => {
                let removed = self.knowledge.remove_credential(&name).await;
                let message = if removed.map_err(|e| self.knowledge_error(&e))? {
                    id::SERVER_SETUP_SOURCE_CREDENTIAL_REMOVED
                } else {
                    id::SERVER_SETUP_SOURCE_CREDENTIAL_NONE
                };
                Ok(vec![self.say(message, &[("name", &name)])])
            }
        }
    }

    /// Each team, and under it the computers `set-role` and `remove` name.
    async fn list(&self) -> Result<Vec<String>, ServerError> {
        let teams = self
            .team
            .list_teams()
            .await
            .map_err(|e| self.team_error(e))?;
        if teams.is_empty() {
            return Ok(vec![self.say(id::SERVER_SETUP_TEAM_NONE, &[])]);
        }
        let mut lines = Vec::new();
        for (team, name) in teams {
            lines.push(name);
            for member in self.members(team).await? {
                let line = self.say(
                    id::SERVER_SETUP_MEMBER,
                    &[
                        ("computer", &member.computer_name),
                        ("role", &self.role_name(member.role)),
                    ],
                );
                lines.push(format!("  {line}"));
            }
        }
        Ok(lines)
    }

    fn role_name(&self, role: TeamRole) -> String {
        let message = match role {
            TeamRole::Owner => id::SERVER_SETUP_ROLE_OWNER,
            TeamRole::Member => id::SERVER_SETUP_ROLE_MEMBER,
            TeamRole::Reader => id::SERVER_SETUP_ROLE_READER,
        };
        self.say(message, &[])
    }

    async fn members(&self, team: TeamId) -> Result<Vec<Member>, ServerError> {
        self.team
            .members(team, &OPERATOR)
            .await
            .map_err(|e| self.team_error(e))
    }

    async fn find_team(&self, name: &str) -> Result<Option<TeamId>, ServerError> {
        let teams = self
            .team
            .list_teams()
            .await
            .map_err(|e| self.team_error(e))?;
        Ok(teams
            .into_iter()
            .find(|(_, known)| known == name.trim())
            .map(|(team, _)| team))
    }

    async fn known_team(&self, name: &str) -> Result<TeamId, ServerError> {
        self.find_team(name).await?.ok_or_else(|| {
            ServerError::named(
                "TSRV_NOT_A_MEMBER",
                format!("There is no team called \"{name}\"."),
            )
        })
    }

    /// The team's one member computer of that name (names are not unique, SA-RECON-03).
    // spec: ordin-desktop/components/OrdinServer#SERVER_PAIRING_NAME_AMBIGUOUS
    async fn known_member(
        &self,
        team: &str,
        computer: &str,
    ) -> Result<(TeamId, Member), ServerError> {
        let team_id = self.known_team(team).await?;
        let mut found = self
            .members(team_id)
            .await?
            .into_iter()
            .filter(|member| member.computer_name == computer);
        match (found.next(), found.next()) {
            (Some(member), None) => Ok((team_id, member)),
            (None, _) => Err(ServerError::named(
                "TSRV_NOT_A_MEMBER",
                format!("No computer called \"{computer}\" is in \"{team}\"."),
            )),
            (Some(_), Some(_)) => Err(ServerError::named(
                SERVER_PAIRING_NAME_AMBIGUOUS,
                format!(
                    "More than one computer is called \"{computer}\". End the one you mean from that \
                     computer: Settings › Servers › Disconnect this computer."
                ),
            )),
        }
    }
}

const fn function_name(function: TeamFunction) -> &'static str {
    match function {
        TeamFunction::Workspace => "workspace",
        TeamFunction::Memory => "memory",
        TeamFunction::Knowledge => "knowledge",
        TeamFunction::Register => "register",
    }
}

/// A source as one line of a terminal.
fn place_of(source: &KnowledgeSource) -> String {
    match &source.spec {
        SourceSpec::Git { url, branch } => format!("{url} ({branch})"),
        SourceSpec::Confluence { site, space } => format!("{site} ({space})"),
        SourceSpec::SharePoint { site, library } => format!("{site} ({library})"),
    }
}
