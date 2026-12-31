//! The command line (OrdinServer.md *Public Interface* › *Command line*; `clap` derive API).
//!
//! This build has `start`, `health`, `agent` and the team profile's `setup` commands (SRV-TS-2).

use std::net::IpAddr;
use std::path::PathBuf;

#[cfg(feature = "team-profile")]
use ordin_team_knowledge_server::CredentialUse;
use ordin_types::domain::register::{TeamFunction, TeamRole};

#[derive(Debug, clap::Parser)]
#[command(name = "ordin-server", version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    /// Run until stopped.
    Start,
    /// Ask the running server over its control socket; exit 0 healthy, 1 not.
    Health,
    /// Set this server up and look after its teams.
    Setup {
        #[command(subcommand)]
        step: Setup,
    },
    /// The agent profile's operator commands.
    Agent {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

// spec: ordin-desktop/components/OrdinServer#SRV-TS-2
#[derive(Debug, clap::Subcommand)]
pub enum Setup {
    /// Choose what this server is for; the choice is fixed for the installation.
    Profile { profile: ProfileName },
    /// Set the address desktops reach this server at, or switch it off.
    Listen {
        /// A loopback or private address.
        #[arg(long, required_unless_present = "off")]
        address: Option<IpAddr>,
        #[arg(long, default_value_t = 8443)]
        port: u32,
        /// The certificate chain, a PEM file.
        #[arg(long, value_name = "PEM_FILE", required_unless_present = "off")]
        certificate: Option<PathBuf>,
        /// The certificate's private key, a PEM file.
        #[arg(long, value_name = "PEM_FILE", required_unless_present = "off")]
        key: Option<PathBuf>,
        #[arg(long, conflicts_with_all = ["address", "port", "certificate", "key"])]
        off: bool,
    },
    /// Teams and their members.
    Team {
        #[command(subcommand)]
        step: Team,
    },
    /// Switch a shared function on or off for every team.
    Functions {
        state: OnOff,
        function: FunctionName,
    },
    /// This server's own sign-ins to private knowledge sources.
    SourceCredential {
        #[command(subcommand)]
        step: SourceCredentialStep,
    },
    /// Write a backup; needs pg_dump 18.
    Backup,
    /// Bring a backup back; the server must be stopped; needs pg_restore 18.
    Restore {
        /// The backup's .dump file; its .files.tar is read from the same folder.
        file: PathBuf,
    },
}

// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-1
#[derive(Debug, clap::Subcommand)]
pub enum SourceCredentialStep {
    /// Add one, or replace the one of that name. The token is read from standard input.
    Add {
        /// Lower-case letters, digits and hyphens, at most 40.
        name: String,
        #[arg(long)]
        kind: SourceKind,
        /// The only host the token is sent to, such as git.example.org.
        #[arg(long)]
        host: String,
    },
    /// Name them; a token is never shown.
    List,
    /// Delete one with its token.
    Remove { name: String },
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum SourceKind {
    Git,
    Confluence,
}

#[cfg(feature = "team-profile")]
impl From<SourceKind> for CredentialUse {
    fn from(kind: SourceKind) -> CredentialUse {
        match kind {
            SourceKind::Git => CredentialUse::Git,
            SourceKind::Confluence => CredentialUse::Confluence,
        }
    }
}

#[derive(Debug, clap::Subcommand)]
pub enum Team {
    /// Create a team.
    Create { name: String },
    /// List the teams and their members.
    List,
    /// Print a pairing line for one new member.
    Invite {
        team: String,
        #[arg(long)]
        role: RoleName,
    },
    /// Change a member's role.
    SetRole {
        team: String,
        computer_name: String,
        role: RoleName,
    },
    /// Remove a member.
    Remove { team: String, computer_name: String },
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum ProfileName {
    Team,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum OnOff {
    On,
    Off,
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum RoleName {
    Owner,
    Member,
    Reader,
}

impl From<RoleName> for TeamRole {
    fn from(role: RoleName) -> TeamRole {
        match role {
            RoleName::Owner => TeamRole::Owner,
            RoleName::Member => TeamRole::Member,
            RoleName::Reader => TeamRole::Reader,
        }
    }
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum FunctionName {
    Workspace,
    Memory,
    Knowledge,
    Register,
}

impl From<FunctionName> for TeamFunction {
    fn from(function: FunctionName) -> TeamFunction {
        match function {
            FunctionName::Workspace => TeamFunction::Workspace,
            FunctionName::Memory => TeamFunction::Memory,
            FunctionName::Knowledge => TeamFunction::Knowledge,
            FunctionName::Register => TeamFunction::Register,
        }
    }
}
