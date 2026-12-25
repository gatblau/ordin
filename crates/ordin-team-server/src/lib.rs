//! The Team Server (TeamServer.md): the core of the ordin server's team profile. It keeps the teams a
//! server hosts and which paired desktops belong to each with which role, and the one
//! publish-and-pull mechanism every shared function uses, with the workspace and memory functions
//! under *later share wins*.
//!
//! Commands carry the caller as the Service API's `CallOrigin`; invitations, member removal and the
//! team feed go through the Remote API (RAPI-TS-1 to RAPI-TS-3, TS-PG-2).
#![forbid(unsafe_code)]

mod error;
mod policy;
mod server;

pub use error::{ItemReasons, TeamServerError, ALL_CODES};
pub use policy::{ConflictPolicy, LaterShareWins, PolicyRefusal};
pub use server::{
    ActivityPage, ActivityRow, Invitation, Member, MyTeam, RetentionReport, SharedFact, TeamServer,
    TeamServerConfig, TeamWorkspace, DEFAULT_RETENTION_DAYS, INVITATION_MINUTES, MAX_CHANGES,
    MAX_CHANGE_SET_BYTES, MIN_RETENTION_DAYS, MODULE, PULL_PAGE, SEARCH_LIMIT,
};
