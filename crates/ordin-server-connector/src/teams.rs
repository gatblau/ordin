//! The team servers this desktop is paired with (ServerConnector.md SC-TS-1), and one call that sends a
//! team server's command by its name.

use std::time::{Duration, Instant};

use bytes::Bytes;
use ordin_service_api::commands::{BackendProfile, ServiceHello};
use ordin_service_api::{CommandEnvelope, CommandName, ServiceApiVersion, ServiceError};
use ordin_types::domain::register::{TeamFunction, TeamRole};
use ordin_types::domain::server::ServerConnectionState;
use ordin_types::{BackendId, CodedError, CommandRequestId, ServerConnectionId, TeamId};
use serde_json::{json, Value};

use crate::conn::Conn;
use crate::error::ConnectorError;
use crate::wire::{read_reply, Shape};
use crate::{log, Inner, ServerConnector};

/// The wait for the greeting and for `team.mine`.
const ASK_WAIT: Duration = Duration::from_secs(10);

/// One connected team server.
#[derive(Debug, Clone, PartialEq)]
pub struct TeamServerView {
    pub connection: ServerConnectionId,
    pub backend: BackendId,
    pub name: String,
    pub teams: Vec<TeamMembershipView>,
    /// The functions switched on for the teams listed.
    pub functions: Vec<TeamFunction>,
}

/// One team this desktop belongs to on that server.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct TeamMembershipView {
    pub team_id: TeamId,
    #[serde(rename = "name")]
    pub team_name: String,
    pub role: TeamRole,
}

/// A row of `team.mine`, as far as this crate reads it.
#[derive(serde::Deserialize)]
struct Mine {
    #[serde(flatten)]
    team: TeamMembershipView,
    #[serde(default)]
    functions: Vec<TeamFunction>,
}

/// What a server's greeting and `team.mine` said, kept until the server is connected again or names a
/// team this desktop does not know.
#[derive(Debug, Clone)]
pub(crate) enum Greeted {
    NotATeamServer,
    Team(TeamServerView),
}

impl ServerConnector {
    /// The name this desktop gives itself when it pairs.
    pub fn computer_name(&self) -> &str {
        &self.inner.cfg.computer_name
    }

    /// The connected servers whose greeting names the profile `team`, with the teams this desktop
    /// belongs to on each, ordered by name. A server that does not answer is left out; when none
    /// answers, the last failure is returned.
    // spec: ordin-desktop/components/ServerConnector#SC-TS-1
    pub async fn team_servers(&self) -> Result<Vec<TeamServerView>, ConnectorError> {
        let conns: Vec<_> = self
            .inner
            .conns
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .values()
            .cloned()
            .collect();
        let mut views = Vec::new();
        let mut failure = None;
        for conn in conns {
            if conn.state() != ServerConnectionState::Connected {
                continue;
            }
            match self.greeted(&conn).await {
                Ok(Greeted::Team(view)) => views.push(view),
                Ok(Greeted::NotATeamServer) => {}
                Err(error) => {
                    log::teams_unread(conn.id, error.code());
                    failure = Some(error);
                }
            }
        }
        if let (true, Some(error)) = (views.is_empty(), failure) {
            return Err(error);
        }
        views.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(views)
    }

    async fn greeted(&self, conn: &Conn) -> Result<Greeted, ConnectorError> {
        if let Some(known) = self.inner.known_teams(conn.id) {
            return Ok(known);
        }
        let hello: ServiceHello = self
            .ask(conn.backend, "service.hello", json!({}), ASK_WAIT)
            .await?;
        let greeted = if hello.profile == BackendProfile::Team {
            let mine: Vec<Mine> = self
                .ask(conn.backend, "team.mine", json!({}), ASK_WAIT)
                .await?;
            let mut functions: Vec<TeamFunction> = Vec::new();
            for function in mine.iter().flat_map(|m| &m.functions) {
                if !functions.contains(function) {
                    functions.push(*function);
                }
            }
            Greeted::Team(TeamServerView {
                connection: conn.id,
                backend: conn.backend,
                name: conn.display_name.clone(),
                teams: mine.into_iter().map(|m| m.team).collect(),
                functions,
            })
        } else {
            Greeted::NotATeamServer
        };
        self.inner
            .teams
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(conn.id, greeted.clone());
        Ok(greeted)
    }

    async fn ask<T: serde::de::DeserializeOwned>(
        &self,
        backend: BackendId,
        command: &str,
        input: Value,
        within: Duration,
    ) -> Result<T, ConnectorError> {
        let answer = self
            .send_named(backend, command, input, within)
            .await?
            .map_err(|_| ConnectorError::BadAnswer)?;
        serde_json::from_value(answer).map_err(|_| ConnectorError::BadAnswer)
    }

    /// Sends the command called `command` to the server behind `backend` and reads its reply: the
    /// command's result, or the server's own refusal. A command this build does not have is
    /// `NotConnected`, as no server can be asked for it.
    pub async fn send_named(
        &self,
        backend: BackendId,
        command: &str,
        input: Value,
        within: Duration,
    ) -> Result<Result<Value, Box<ServiceError>>, ConnectorError> {
        let meta = ordin_service_api::command(command).ok_or(ConnectorError::NotConnected)?;
        let envelope = CommandEnvelope {
            api_version: ServiceApiVersion::CURRENT,
            request_id: CommandRequestId::new(),
            command: CommandName::new(command),
            backend,
            input,
        };
        let body = serde_json::to_vec(&envelope).map_err(|_| ConnectorError::BadAnswer)?;
        let reply = self
            .send_command(backend, meta, Bytes::from(body), Instant::now() + within)
            .await?;
        match read_reply(&reply).ok_or(ConnectorError::BadAnswer)? {
            Shape::Ok(value) => Ok(Ok(value)),
            Shape::Error(error) => Ok(Err(Box::new(error))),
        }
    }
}

impl ServerConnector {
    /// Sends a question to the team server behind `backend` for the team `team`: the open response,
    /// whatever its status, whose body is the stream of events. `body` is the Knowledge Query Client's.
    // spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-7
    pub async fn ask_knowledge(
        &self,
        backend: BackendId,
        team: TeamId,
        body: String,
        within: Duration,
    ) -> Result<reqwest::Response, ConnectorError> {
        let inner = &self.inner;
        let conn = inner
            .by_backend(backend)
            .ok_or(ConnectorError::UnknownServer)?;
        if conn.state() != ServerConnectionState::Connected {
            return Err(ConnectorError::NotConnected);
        }
        let key = inner
            .keys
            .get_desktop_key(&conn.keychain_ref)
            .await
            .map_err(|_| ConnectorError::Keychain)?
            .ok_or(ConnectorError::Keychain)?;
        let bundle = inner.bundle(&conn).await?;
        let response = bundle
            .client
            .post(inner.url(&conn, &format!("/v1/knowledge/query?team={team}")))
            .header(reqwest::header::ACCEPT, "text/event-stream")
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .header(reqwest::header::AUTHORIZATION, crate::command::bearer(&key))
            .timeout(within)
            .body(body)
            .send()
            .await
            .map_err(|_| ConnectorError::NotConnected)?;
        // Not a member any more, or the function is off: what the server said before is out of date.
        if matches!(response.status().as_u16(), 403 | 409) {
            inner.forget_teams(conn.id);
        }
        Ok(response)
    }
}

impl Inner {
    fn known_teams(&self, id: ServerConnectionId) -> Option<Greeted> {
        self.teams
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&id)
            .cloned()
    }

    /// The server is connected again: what it said before may be out of date.
    pub(crate) fn forget_teams(&self, id: ServerConnectionId) {
        self.teams
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&id);
    }

    /// A `team_revision` event named `team`; a team not known on that server is asked for again.
    pub(crate) fn team_seen(&self, id: ServerConnectionId, team: TeamId) {
        let known = match self.known_teams(id) {
            Some(Greeted::Team(view)) => view.teams.iter().any(|t| t.team_id == team),
            Some(Greeted::NotATeamServer) => false,
            None => true,
        };
        if !known {
            self.forget_teams(id);
        }
    }
}
