//! Sending a request and reading its status (Internal Logic §1.3 to §1.6, §3 step 4).

use std::time::{Duration, Instant};

use secrecy::{ExposeSecret as _, SecretString};
use tracing::Instrument as _;

use crate::adapter::LeanixAdapter;
use crate::address::LeanixAddress;
use crate::error::{code, LeanixError, WriteError};
use crate::{
    CONNECT_TIMEOUT, MAX_RESPONSE_BYTES, READ_ATTEMPTS, REQUEST_TIMEOUT, RETRY_AFTER_CAP_S,
};

/// One API request: a method, a path under the API base, query pairs and an optional JSON body.
pub(crate) struct Request {
    pub op: &'static str,
    pub method: reqwest::Method,
    pub path: String,
    pub query: Vec<(&'static str, String)>,
    pub body: Option<serde_json::Value>,
}

impl Request {
    pub fn get(op: &'static str, path: impl Into<String>) -> Self {
        Request {
            op,
            method: reqwest::Method::GET,
            path: path.into(),
            query: Vec::new(),
            body: None,
        }
    }
    pub fn post(op: &'static str, path: impl Into<String>, body: serde_json::Value) -> Self {
        Request {
            op,
            method: reqwest::Method::POST,
            path: path.into(),
            query: Vec::new(),
            body: Some(body),
        }
    }
}

/// What one attempt produced.
pub(crate) enum Outcome {
    Answer {
        status: u16,
        body: Vec<u8>,
        retry_after: Option<u64>,
    },
    /// No byte was sent (`is_connect`); `dns` when the host name did not resolve.
    NotConnected {
        dns: bool,
    },
    /// A timeout or a dropped connection after sending.
    Lost,
    TooLarge,
}

/// The body, up to `MAX_RESPONSE_BYTES`; beyond → Err.
pub(crate) async fn read_capped(mut response: reqwest::Response) -> Result<Vec<u8>, bool> {
    let mut body = Vec::new();
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) => {
                if body.len() + chunk.len() > MAX_RESPONSE_BYTES {
                    return Err(true);
                }
                body.extend_from_slice(&chunk);
            }
            Ok(None) => return Ok(body),
            Err(_) => return Err(false),
        }
    }
}

fn retry_after(headers: &reqwest::header::HeaderMap, now: i64) -> Option<u64> {
    let raw = headers
        .get(reqwest::header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim();
    if let Ok(seconds) = raw.parse::<u64>() {
        return Some(seconds);
    }
    let date = chrono::DateTime::parse_from_rfc2822(raw).ok()?;
    Some(u64::try_from((date.timestamp() - now).max(0)).unwrap_or(0))
}

fn is_dns(e: &reqwest::Error) -> bool {
    let mut source: Option<&dyn std::error::Error> = Some(e);
    while let Some(err) = source {
        let text = err.to_string().to_ascii_lowercase();
        if text.contains("dns") || text.contains("lookup") || text.contains("resolve") {
            return true;
        }
        source = err.source();
    }
    false
}

impl LeanixAdapter {
    /// §1.3: one attempt with the pass. Logs `leanix.request` without a header, body, pass or value.
    pub(crate) async fn send(
        &self,
        address: &LeanixAddress,
        request: &Request,
        pass: &SecretString,
        attempt: u32,
    ) -> Outcome {
        let Ok(mut url) = address.api_base().join(&request.path) else {
            return Outcome::NotConnected { dns: false };
        };
        if !request.query.is_empty() {
            url.query_pairs_mut()
                .extend_pairs(request.query.iter().map(|(k, v)| (*k, v.as_str())));
        }
        let url = self.route(url);
        #[cfg(feature = "test-support")]
        if let Some(base) = &self.base {
            assert_eq!(
                url.host_str(),
                base.host_str(),
                "a request left for another host"
            );
        }
        let mut builder = self
            .http
            .request(request.method.clone(), url)
            .header(
                reqwest::header::AUTHORIZATION,
                format!("Bearer {}", pass.expose_secret()),
            )
            .header(reqwest::header::ACCEPT, "application/json")
            .timeout(REQUEST_TIMEOUT);
        if let Some(body) = &request.body {
            builder = builder
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(serde_json::to_vec(body).unwrap_or_default());
        }
        let started = Instant::now();
        let sent = tokio::time::timeout(REQUEST_TIMEOUT + CONNECT_TIMEOUT, builder.send()).await;
        let outcome = match sent {
            Err(_) => Outcome::Lost,
            Ok(Err(e)) if e.is_connect() => Outcome::NotConnected { dns: is_dns(&e) },
            Ok(Err(_)) => Outcome::Lost,
            Ok(Ok(response)) => {
                let status = response.status().as_u16();
                let retry = retry_after(response.headers(), self.now());
                match read_capped(response).await {
                    Ok(body) => Outcome::Answer {
                        status,
                        body,
                        retry_after: retry,
                    },
                    Err(true) => Outcome::TooLarge,
                    Err(false) => Outcome::Lost,
                }
            }
        };
        let status = match &outcome {
            Outcome::Answer { status, .. } => *status,
            _ => 0,
        };
        tracing::debug!(
            target: "ordin_leanix",
            op = request.op,
            status = status,
            attempt = attempt,
            duration_ms = started.elapsed().as_millis() as u64,
            host = address.host.as_str(),
            "leanix.request"
        );
        outcome
    }

    /// `BACKOFF`: 1 s, then 2 s, each ±20 % uniform jitter.
    async fn back_off(&self, attempt: u32) {
        let base = self.backoff_unit_ms * u64::from(1u32 << (attempt.saturating_sub(1)).min(4));
        let r = (uuid::Uuid::new_v4().as_u128() % 10_001) as f64 / 10_000.0;
        let ms = (base as f64 * (0.8 + 0.4 * r)) as u64;
        tokio::time::sleep(Duration::from_millis(ms)).await;
    }

    /// §1.4: a read or a check-only run. Answers the 200 body.
    pub(crate) async fn read(&self, request: Request) -> Result<Vec<u8>, LeanixError> {
        let span = tracing::debug_span!(target: "ordin_leanix", "leanix.call", op = request.op);
        self.read_in_span(request).instrument(span).await
    }

    async fn read_in_span(&self, request: Request) -> Result<Vec<u8>, LeanixError> {
        let (address, credential_id) = self.access().await?;
        let mut renewed = false;
        let mut attempt = 0;
        loop {
            attempt += 1;
            let pass = self.pass_for(&address, credential_id).await?;
            match self.send(&address, &request, &pass, attempt).await {
                Outcome::Answer {
                    status: 200, body, ..
                } => return Ok(body),
                Outcome::Answer { status: 401, .. } => {
                    if renewed {
                        return Err(self.refused_twice(credential_id).await);
                    }
                    self.renew_after_refusal(&address, credential_id, &pass)
                        .await?;
                    renewed = true;
                    attempt -= 1;
                }
                Outcome::Answer { status: 403, .. } => {
                    return Err(LeanixError::of(code::ACCESS_DENIED))
                }
                Outcome::Answer { status: 404, .. } => {
                    return Err(LeanixError::of(code::NOT_FOUND))
                }
                Outcome::Answer {
                    status: 429,
                    retry_after,
                    ..
                } => {
                    if retry_after.is_some_and(|s| s > RETRY_AFTER_CAP_S)
                        || attempt >= READ_ATTEMPTS
                    {
                        return Err(LeanixError::of(code::THROTTLED));
                    }
                    match retry_after {
                        Some(s) => tokio::time::sleep(Duration::from_secs(s)).await,
                        None => self.back_off(attempt).await,
                    }
                }
                Outcome::Answer {
                    status: 500 | 502 | 503 | 504,
                    ..
                }
                | Outcome::NotConnected { .. }
                | Outcome::Lost => {
                    if attempt >= READ_ATTEMPTS {
                        return Err(LeanixError::of(code::UNAVAILABLE));
                    }
                    self.back_off(attempt).await;
                }
                Outcome::TooLarge => return Err(LeanixError::of(code::TOO_LARGE)),
                Outcome::Answer { .. } => return Err(LeanixError::of(code::RESPONSE_INVALID)),
            }
        }
    }

    /// §1.5: an applying write. Never resent once its request may have reached LeanIX.
    pub(crate) async fn write(&self, request: Request) -> Result<Vec<u8>, WriteError> {
        let span = tracing::debug_span!(target: "ordin_leanix", "leanix.call", op = request.op);
        self.write_in_span(request).instrument(span).await
    }

    async fn write_in_span(&self, request: Request) -> Result<Vec<u8>, WriteError> {
        let (address, credential_id) = self.access().await.map_err(WriteError::before_sending)?;
        let mut renewed = false;
        loop {
            let pass = self
                .pass_for(&address, credential_id)
                .await
                .map_err(WriteError::before_sending)?;
            match self.send(&address, &request, &pass, 1).await {
                Outcome::Answer {
                    status: 200, body, ..
                } => return Ok(body),
                Outcome::NotConnected { .. } => {
                    return Err(WriteError::NotSent(LeanixError::of(code::UNAVAILABLE)))
                }
                Outcome::Answer { status: 401, .. } => {
                    if renewed {
                        return Err(WriteError::Refused(self.refused_twice(credential_id).await));
                    }
                    self.renew_after_refusal(&address, credential_id, &pass)
                        .await
                        .map_err(WriteError::before_sending)?;
                    renewed = true;
                }
                Outcome::Answer { status: 429, .. } => {
                    return Err(WriteError::Refused(LeanixError::of(code::THROTTLED)))
                }
                Outcome::Answer { status: 403, .. } => {
                    return Err(WriteError::Refused(LeanixError::of(code::ACCESS_DENIED)))
                }
                Outcome::Answer { status: 404, .. } => {
                    return Err(WriteError::Refused(LeanixError::of(code::NOT_FOUND)))
                }
                Outcome::Answer { status: 400, .. } => {
                    return Err(WriteError::Refused(LeanixError::of(code::REQUEST_REFUSED)))
                }
                Outcome::Answer { .. } | Outcome::Lost | Outcome::TooLarge => {
                    return Err(WriteError::UnknownOutcome)
                }
            }
        }
    }

    /// §3 step 4: `query WorkspaceCheck { allFactSheets(first: 1) { totalCount } }` with the new pass.
    pub(crate) async fn workspace_check(
        &self,
        address: &LeanixAddress,
        pass: &SecretString,
    ) -> Result<(), LeanixError> {
        let request = Request::post(
            "workspace_check",
            "graphql",
            serde_json::json!({ "query": crate::graphql::WORKSPACE_CHECK, "variables": {} }),
        );
        let mut attempt = 0;
        loop {
            attempt += 1;
            match self.send(address, &request, pass, attempt).await {
                Outcome::Answer {
                    status: 200, body, ..
                } => {
                    let json: serde_json::Value = serde_json::from_slice(&body)
                        .map_err(|_| LeanixError::of(code::RESPONSE_INVALID))?;
                    return json
                        .pointer("/data/allFactSheets/totalCount")
                        .and_then(serde_json::Value::as_u64)
                        .map(|_| ())
                        .ok_or_else(|| LeanixError::of(code::RESPONSE_INVALID));
                }
                Outcome::Answer {
                    status: 401 | 403, ..
                } => return Err(LeanixError::of(code::SIGN_IN_FAILED)),
                Outcome::Answer { status: 404, .. } | Outcome::NotConnected { dns: true } => {
                    return Err(LeanixError::of(code::ADDRESS_INVALID))
                }
                Outcome::Answer {
                    status: 500 | 502 | 503 | 504 | 429,
                    ..
                }
                | Outcome::NotConnected { dns: false }
                | Outcome::Lost => {
                    if attempt >= READ_ATTEMPTS {
                        return Err(LeanixError::of(code::UNAVAILABLE));
                    }
                    self.back_off(attempt).await;
                }
                Outcome::TooLarge => return Err(LeanixError::of(code::TOO_LARGE)),
                Outcome::Answer { .. } => return Err(LeanixError::of(code::RESPONSE_INVALID)),
            }
        }
    }
}
