//! The router: request pre-checks, the version header, and the pairing and command routes
//! (RemoteApi.md *Routes*, Internal Logic 2, 5, 7, 8, 11).

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::{to_bytes, Body};
use axum::extract::{ConnectInfo, Path, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::sse::Sse;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use ordin_service_api::{
    command, Budget, CallOrigin, ServiceApiVersion, MAX_BODY_BYTES, MAX_TEAM_FILE_BODY_BYTES,
    MAX_TEXT_SAVE_BODY_BYTES,
};
use ordin_types::RepairAction;
use serde_json::{json, Value};

use crate::keys::Refused;
use crate::Inner;

/// The pairing body limit (Internal Logic 2).
const PAIRING_BODY_BYTES: usize = 4 * 1024;
/// A question of 4,096 characters, or four of 500, with its envelope.
#[cfg(feature = "team-profile")]
const KNOWLEDGE_BODY_BYTES: usize = 64 * 1024;
/// The commands whose body may reach `MAX_TEXT_SAVE_BODY_BYTES` (Internal Logic 2).
const TEXT_SAVE_COMMANDS: &[&str] = &[
    "files.save_edit",
    "knowledge.save_edit",
    "projects.save_file",
    // A change set of up to 8 MiB (TeamServer.md Internal Logic 5).
    "team_sync.publish",
    "register_shared.publish",
];
/// The command whose body may reach `MAX_TEAM_FILE_BODY_BYTES`.
// spec: ordin-desktop/components/RemoteApi#RAPI-WR-6
const TEAM_FILE_COMMAND: &str = "team_sync.put_file";

type Shared = Arc<Inner>;

pub(crate) fn router(inner: Shared) -> Router {
    let router = Router::new();
    #[cfg(feature = "team-profile")]
    let router = router.route("/v1/knowledge/query", post(knowledge_route));
    router
        .route("/v1/pairing", post(pair))
        .route("/v1/pairing/end", post(pairing_end))
        .route("/v1/events", get(events_route))
        .route("/v1/{module}/{verb}", post(command_route))
        .fallback(no_route)
        .method_not_allowed_fallback(wrong_method)
        .layer(middleware::from_fn_with_state(inner.clone(), pre_checks))
        .with_state(inner)
}

/// The error object of a reply: the code, its sentence and at most one action.
fn error_object(inner: &Inner, code: &str, sentence_code: &str) -> Value {
    let mut error = json!({ "code": code, "message": inner.sentences.sentence(sentence_code) });
    if let Some(action) = inner.sentences.action(sentence_code) {
        error["action"] = serde_json::to_value(action).unwrap_or(Value::Null);
    }
    error
}

fn json_response(status: u16, body: String) -> Response {
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let mut response = (status, body).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    response
}

/// `{"kind":"error","error":…}`: pairing and routing refusals.
fn refusal(inner: &Inner, status: u16, code: &str) -> Response {
    refusal_with_sentence(inner, status, code, code)
}

fn refusal_with_sentence(inner: &Inner, status: u16, code: &str, sentence_code: &str) -> Response {
    let body = json!({ "kind": "error", "error": error_object(inner, code, sentence_code) });
    json_response(status, body.to_string())
}

/// `{"request_id":null,"kind":"error","error":…}`: a bearer route refused before its envelope is read.
fn bearer_refusal(inner: &Inner, refused: Refused) -> Response {
    bearer_error(inner, refused, None)
}

fn bearer_error(inner: &Inner, refused: Refused, action: Option<RepairAction>) -> Response {
    let (status, code) = match refused {
        Refused::Locked => (429, "DESK_ADDRESS_LOCKED"),
        Refused::Unauthenticated => (401, "SVC_UNAUTHENTICATED"),
        Refused::RateLimited => (429, "SVC_RATE_LIMITED"),
    };
    let mut error = error_object(inner, code, code);
    if let (Some(action), None) = (action, error.get("action")) {
        error["action"] = serde_json::to_value(action).unwrap_or(Value::Null);
    }
    let body = json!({ "request_id": null, "kind": "error", "error": error });
    json_response(status, body.to_string())
}

/// Internal Logic 2 and 11: a request with an `Origin` header is refused; every response carries the
/// version header and `Cache-Control: no-store`, and no CORS header.
// spec: ordin-desktop/components/RemoteApi#SA-XC-11
async fn pre_checks(State(inner): State<Shared>, request: Request, next: Next) -> Response {
    let mut response = if request.headers().contains_key(header::ORIGIN) {
        refusal(&inner, 403, "SRV_REFUSED")
    } else {
        next.run(request).await
    };
    let version = ServiceApiVersion::CURRENT;
    if let Ok(value) = HeaderValue::from_str(&format!("{}.{}", version.major, version.minor)) {
        response.headers_mut().insert("ordin-api-version", value);
    }
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

async fn no_route(State(inner): State<Shared>) -> Response {
    refusal(&inner, 404, "SRV_NO_ROUTE")
}

async fn wrong_method(State(inner): State<Shared>) -> Response {
    refusal(&inner, 405, "SRV_METHOD_NOT_ALLOWED")
}

/// Reads at most `limit` bytes; `None` when the body is larger (Internal Logic 2).
async fn read_body(headers: &HeaderMap, body: Body, limit: usize) -> Option<axum::body::Bytes> {
    let declared = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<usize>().ok());
    if declared.is_some_and(|n| n > limit) {
        return None;
    }
    to_bytes(body, limit).await.ok()
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
}

/// `POST /v1/pairing`.
async fn pair(State(inner): State<Shared>, headers: HeaderMap, body: Body) -> Response {
    let Some(body) = read_body(&headers, body, PAIRING_BODY_BYTES).await else {
        return refusal(&inner, 422, "SVC_BODY_TOO_LARGE");
    };
    match inner.pair(&body).await {
        Ok(reply) => {
            let body = json!({ "kind": "ok", "result": reply });
            json_response(200, body.to_string())
        }
        Err(failure) => refusal_with_sentence(
            &inner,
            failure.status(),
            failure.code(),
            failure.sentence_code(),
        ),
    }
}

/// `POST /v1/pairing/end`: the desktop ends its own pairing (Internal Logic 7).
async fn pairing_end(
    State(inner): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    let origin = match inner.check_key(peer.ip(), bearer(&headers)).await {
        Ok(origin) => origin,
        Err(refused) => return bearer_refusal(&inner, refused),
    };
    let CallOrigin::PairedDesktop {
        desktop_pairing_id, ..
    } = origin
    else {
        return bearer_refusal(&inner, Refused::Unauthenticated);
    };
    match inner.end(desktop_pairing_id).await {
        Ok(()) | Err(crate::RemoteApiError::UnknownPairing) => {
            json_response(200, json!({ "kind": "ok", "result": {} }).to_string())
        }
        Err(_) => refusal(&inner, 503, "RAPI_DATASTORE"),
    }
}

fn deadline(budget: Budget) -> Duration {
    match budget {
        Budget::Interactive | Budget::Search => Duration::from_secs(10),
        Budget::Transfer => Duration::from_secs(60),
        Budget::WaitsForPerson => Duration::from_secs(11 * 60),
    }
}

/// `POST /v1/{module}/{verb}`: the key check, then the Service API's own envelope checks and dispatch
/// (Internal Logic 8.1, 8.3, 8.5).
async fn command_route(
    State(inner): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Path((module, verb)): Path<(String, String)>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let started = Instant::now();
    let origin = match inner.check_key(peer.ip(), bearer(&headers)).await {
        Ok(origin) => origin,
        Err(refused) => return bearer_refusal(&inner, refused),
    };
    if let CallOrigin::PairedDesktop {
        desktop_pairing_id, ..
    } = &origin
    {
        if !inner.rate.take(
            *desktop_pairing_id,
            inner.cfg.commands_per_second,
            Instant::now(),
        ) {
            return bearer_error(&inner, Refused::RateLimited, Some(RepairAction::TryAgain));
        }
    }
    let routed_name = format!("{module}.{verb}");
    let limit = if routed_name == TEAM_FILE_COMMAND {
        MAX_TEAM_FILE_BODY_BYTES
    } else if TEXT_SAVE_COMMANDS.contains(&routed_name.as_str()) {
        MAX_TEXT_SAVE_BODY_BYTES
    } else {
        MAX_BODY_BYTES
    };
    let Some(body) = read_body(&headers, body, limit).await else {
        return refusal(&inner, 422, "SVC_BODY_TOO_LARGE");
    };
    let budget = command(&routed_name).map_or(Budget::Interactive, |meta| meta.budget);
    let pairing = match &origin {
        CallOrigin::PairedDesktop {
            desktop_pairing_id, ..
        } => desktop_pairing_id.to_string(),
        CallOrigin::LocalScreens => String::new(),
    };
    // Cancelled when this future is dropped, that is, when the desktop closes the connection.
    let cancel = tokio_util::sync::CancellationToken::new();
    let _dropped = cancel.clone().drop_guard();
    let ((http_status, json), replayed) = inner
        .run_command(crate::commands::Command {
            body: &body,
            routed_name: &routed_name,
            origin,
            deadline: Instant::now() + deadline(budget),
            cancel: cancel.clone(),
        })
        .await;
    let parsed = serde_json::from_str::<Value>(&json).ok();
    let request_id = parsed
        .as_ref()
        .and_then(|v| {
            v.get("request_id")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_default();
    let code = parsed
        .as_ref()
        .and_then(|v| {
            v.pointer("/error/code")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_default();
    tracing::info!(
        target: "ordin::remote_api",
        request_id = %request_id,
        command = %routed_name,
        desktop_pairing_id = %pairing,
        status = http_status,
        code = %code,
        elapsed_ms = started.elapsed().as_millis() as u64,
        replayed,
        "rapi.command"
    );
    json_response(http_status, json)
}

#[cfg(feature = "team-profile")]
#[derive(serde::Deserialize)]
struct OfTeam {
    team: ordin_types::TeamId,
}

/// `POST /v1/knowledge/query?team=`: the key check, the pairing's share of requests, then the answer's
/// events as the Team Knowledge Server sends them. The desktop closing the connection ends the answer.
// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-7
#[cfg(feature = "team-profile")]
async fn knowledge_route(
    State(inner): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    team: Result<axum::extract::Query<OfTeam>, axum::extract::rejection::QueryRejection>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let origin = match inner.check_key(peer.ip(), bearer(&headers)).await {
        Ok(origin) => origin,
        Err(refused) => return bearer_refusal(&inner, refused),
    };
    let CallOrigin::PairedDesktop {
        desktop_pairing_id, ..
    } = &origin
    else {
        return bearer_refusal(&inner, Refused::Unauthenticated);
    };
    let share = inner.cfg.commands_per_second;
    if !inner.rate.take(*desktop_pairing_id, share, Instant::now()) {
        return bearer_error(&inner, Refused::RateLimited, Some(RepairAction::TryAgain));
    }
    let Some(knowledge) = inner.teams.knowledge() else {
        return refusal(&inner, 404, "SRV_NO_ROUTE");
    };
    let Some(body) = read_body(&headers, body, KNOWLEDGE_BODY_BYTES).await else {
        return refusal(&inner, 422, "SVC_BODY_TOO_LARGE");
    };
    let (Ok(team), Ok(request)) = (team, serde_json::from_slice(&body)) else {
        return refusal(&inner, 422, "SVC_INPUT_INVALID");
    };
    match knowledge.query(team.0.team, &origin, request).await {
        Ok(events) => {
            let stream = futures::stream::unfold(events, |mut events| async move {
                let (name, json) = events.recv().await?;
                let event = axum::response::sse::Event::default().event(name).data(json);
                Some((Ok::<_, std::convert::Infallible>(event), events))
            });
            Sse::new(stream).into_response()
        }
        Err(code) => {
            let status = ordin_types::error_registry::lookup(code)
                .and_then(|entry| entry.http_status)
                .filter(|status| *status >= 400)
                .unwrap_or(422);
            refusal(&inner, status, code)
        }
    }
}

/// `GET /v1/events`: the key check, then one stream per pairing (Internal Logic 9).
async fn events_route(
    State(inner): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    let origin = match inner.check_key(peer.ip(), bearer(&headers)).await {
        Ok(origin) => origin,
        Err(refused) => return bearer_refusal(&inner, refused),
    };
    let CallOrigin::PairedDesktop {
        desktop_pairing_id, ..
    } = origin
    else {
        return bearer_refusal(&inner, Refused::Unauthenticated);
    };
    let resume =
        crate::events::resume_point(headers.get("last-event-id").and_then(|v| v.to_str().ok()));
    let frames = inner.open_stream(desktop_pairing_id, resume);
    let stream = futures::stream::unfold(frames, |mut frames| async move {
        frames.recv().await.map(|frame| (frame, frames))
    });
    Sse::new(stream).into_response()
}
