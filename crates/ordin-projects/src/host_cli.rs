//! Ordin's own host requests, sent direct over HTTPS (PRJ-DH-1 to PRJ-DH-8), and starting `gh` and
//! `glab` for the agents' tools (Internal Logic 8.3). Each child's environment is built explicitly,
//! never inherited wholesale (2D-1c); the token travels in the environment, never in an argument.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use ordin_identity::CredError;
use ordin_types::domain::CredentialKind;
use ordin_types::CodedError;
use tokio::process::Command;

use crate::error::GithubError;
use crate::service::{lock, ProjectService};

/// Inherited unchanged by a `gh` or `glab` child (2D-1c).
const INHERITED: [&str; 16] = [
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "SHELL",
    "LANG",
    "LC_ALL",
    "TMPDIR",
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "NO_PROXY",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "SystemRoot",
    "TEMP",
];

/// When no reply states one (seconds).
const DEFAULT_RETRY_AFTER_S: u32 = 60;

/// The two kinds of repository host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HostKind {
    Github,
    Gitlab,
}

impl HostKind {
    pub(crate) fn program(self) -> ordin_rules::host_forms::HostProgram {
        match self {
            HostKind::Github => ordin_rules::host_forms::HostProgram::Gh,
            HostKind::Gitlab => ordin_rules::host_forms::HostProgram::Glab,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            HostKind::Github => "github",
            HostKind::Gitlab => "gitlab",
        }
    }

    pub(crate) fn git_username(self) -> &'static str {
        match self {
            HostKind::Github => "x-access-token",
            HostKind::Gitlab => "oauth2",
        }
    }

    pub(crate) fn credential(self) -> CredentialKind {
        match self {
            HostKind::Github => CredentialKind::Github,
            HostKind::Gitlab => CredentialKind::Gitlab,
        }
    }
}

/// One field of a host request, as `gh api -f key=value` sent it: always a string (PRJ-DH-4).
#[derive(Debug, Clone)]
pub(crate) struct Field(pub String, pub String);

/// One REST call to GitHub or GitLab (PRJ-DH-2).
#[derive(Debug, Clone)]
pub(crate) struct ApiCall {
    pub operation: &'static str,
    pub method: &'static str,
    pub path: String,
    pub fields: Vec<Field>,
}

impl ApiCall {
    pub(crate) fn get(operation: &'static str, path: String) -> ApiCall {
        ApiCall {
            operation,
            method: "GET",
            path,
            fields: Vec::new(),
        }
    }

    pub(crate) fn with(
        operation: &'static str,
        method: &'static str,
        path: String,
        fields: Vec<Field>,
    ) -> ApiCall {
        ApiCall {
            operation,
            method,
            path,
            fields,
        }
    }
}

/// A reply with its HTTP status.
#[derive(Debug, Clone)]
pub(crate) struct HostReply {
    pub status: u16,
    headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HostReply {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    pub(crate) fn success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    pub(crate) fn json(&self) -> Result<serde_json::Value, GithubError> {
        serde_json::from_slice(&self.body)
            .map_err(|_| GithubError::Other("The host's reply could not be read.".to_owned()))
    }

    /// `Some(seconds)` on a 429, or a 403 with a rate-limit header.
    fn rate_limit(&self) -> Option<u32> {
        let exhausted = ["x-ratelimit-remaining", "ratelimit-remaining"]
            .iter()
            .any(|name| self.header(name).is_some_and(|value| value.trim() == "0"));
        let retry = self.header("retry-after");
        let limited = self.status == 429 || (self.status == 403 && (exhausted || retry.is_some()));
        limited.then(|| {
            retry
                .and_then(|value| value.trim().parse().ok())
                .unwrap_or(DEFAULT_RETRY_AFTER_S)
        })
    }
}

/// The folders searched for `gh` and `glab` after `PATH`: on macOS the two Homebrew folders. A
/// program started from Finder or the Dock gets only the system's short `PATH`, which leaves them out.
// spec: ordin-desktop/components/ProjectService#PRJ-GHP-1
fn tool_folders() -> Vec<PathBuf> {
    if cfg!(target_os = "macos") {
        vec![
            PathBuf::from("/opt/homebrew/bin"),
            PathBuf::from("/usr/local/bin"),
        ]
    } else {
        Vec::new()
    }
}

/// `program` unchanged when it names a folder, or is found on `path`; otherwise the first executable
/// of that name in `extra`, else `program` unchanged (starting it then fails as before).
// spec: ordin-desktop/components/ProjectService#PRJ-GHP-1
pub(crate) fn resolve_tool(
    program: PathBuf,
    path: Option<&std::ffi::OsStr>,
    extra: &[PathBuf],
) -> PathBuf {
    if program.components().count() != 1 {
        return program;
    }
    let names: Vec<PathBuf> = if cfg!(windows) {
        vec![program.with_extension("exe"), program.clone()]
    } else {
        vec![program.clone()]
    };
    let on_path = path
        .into_iter()
        .flat_map(std::env::split_paths)
        .chain(extra.iter().cloned());
    for dir in on_path {
        for name in &names {
            let candidate = dir.join(name);
            if is_executable(&candidate) {
                return candidate;
            }
        }
    }
    program
}

fn is_executable(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// PRJ-DH-4: the fields of a `POST`, `PUT` or `PATCH` as one JSON object, as `gh api -f` sent them.
/// `k` sets the string `k`; `k[]` appends to the array `k`; `k[][f]` sets `f` on the last object of
/// the array `k`, starting a new object when that object already has `f`. Every value is a string.
// spec: ordin-desktop/components/ProjectService#PRJ-DH-4
pub(crate) fn fields_json(fields: &[Field]) -> serde_json::Value {
    use serde_json::{Map, Value};
    let mut body = Map::new();
    for Field(key, value) in fields {
        let text = Value::String(value.clone());
        if let Some(name) = key.strip_suffix("[]") {
            if let Value::Array(items) = body
                .entry(name.to_owned())
                .or_insert_with(|| Value::Array(Vec::new()))
            {
                items.push(text);
            }
        } else if let Some((name, field)) = key
            .strip_suffix(']')
            .and_then(|rest| rest.split_once("[]["))
        {
            if let Value::Array(items) = body
                .entry(name.to_owned())
                .or_insert_with(|| Value::Array(Vec::new()))
            {
                let start_new = match items.last() {
                    Some(Value::Object(last)) => last.contains_key(field),
                    _ => true,
                };
                if start_new {
                    items.push(Value::Object(Map::new()));
                }
                if let Some(Value::Object(last)) = items.last_mut() {
                    last.insert(field.to_owned(), text);
                }
            }
        } else {
            body.insert(key.clone(), text);
        }
    }
    Value::Object(body)
}

/// PRJ-DH-4: the fields of a `GET` as query parameters, in their order.
// spec: ordin-desktop/components/ProjectService#PRJ-DH-4
pub(crate) fn fields_query(fields: &[Field]) -> Vec<(String, String)> {
    fields
        .iter()
        .map(|Field(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// PRJ-DH-2: `https://api.github.com/`, or `https://<host>/api/v4/` for GitLab.
// spec: ordin-desktop/components/ProjectService#PRJ-DH-2
pub(crate) fn host_api_base(kind: HostKind, host: &str) -> String {
    match kind {
        HostKind::Github => "https://api.github.com/".to_owned(),
        HostKind::Gitlab => {
            let host = if host.is_empty() { "gitlab.com" } else { host };
            format!("https://{host}/api/v4/")
        }
    }
}

/// PRJ-DH-6: never the client's own text, which may hold the address.
const SEND_FAILED: &str = "The request could not be sent.";

/// PRJ-DH-6: a client failure with no reply. A refused redirect, or anything other than a timeout
/// or a failed connection (which covers a host that does not resolve), is `GH_FAILED`.
// spec: ordin-desktop/components/ProjectService#PRJ-DH-6
fn client_failure(error: &reqwest::Error) -> GithubError {
    if !error.is_redirect() && (error.is_timeout() || error.is_connect()) {
        GithubError::Unreachable
    } else {
        GithubError::Other(SEND_FAILED.to_owned())
    }
}

impl ProjectService {
    /// PRJ-DH-2, PRJ-DH-8: where host requests go; a test's stand-in host when one is set.
    // spec: ordin-desktop/components/ProjectService#PRJ-DH-8
    pub(crate) fn api_base(&self, kind: HostKind, host: &str) -> String {
        #[cfg(any(test, feature = "test-support"))]
        if let Some(test) = &lock(&self.tunables).test_host {
            return test.address.clone();
        }
        host_api_base(kind, host)
    }

    /// One host request over the shared client (PRJ-DH-1), its reply read into the form the tool's
    /// `--include` output gave.
    // spec: ordin-desktop/components/ProjectService#PRJ-DH-1
    // spec: ordin-desktop/components/ProjectService#PRJ-DH-3
    // spec: ordin-desktop/components/ProjectService#PRJ-DH-5
    // spec: ordin-desktop/components/ProjectService#PRJ-DH-6
    // spec: ordin-desktop/components/ProjectService#PRJ-DH-7
    pub(crate) async fn send_direct(
        &self,
        kind: HostKind,
        host: &str,
        token: &str,
        call: &ApiCall,
    ) -> Result<HostReply, GithubError> {
        let limit = lock(&self.tunables).gh_timeout;
        let address = format!(
            "{}{}",
            self.api_base(kind, host),
            call.path.trim_start_matches('/')
        );
        let started = Instant::now();
        let reply = self.request(kind, token, call, &address, limit).await;
        crate::log::git_host_api(
            call.operation,
            kind.name(),
            reply.as_ref().map_or(0, |reply| reply.status),
            u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        );
        reply
    }

    async fn request(
        &self,
        kind: HostKind,
        token: &str,
        call: &ApiCall,
        address: &str,
        limit: Duration,
    ) -> Result<HostReply, GithubError> {
        let method = reqwest::Method::from_bytes(call.method.as_bytes())
            .map_err(|_| GithubError::Other(SEND_FAILED.to_owned()))?;
        let mut url =
            reqwest::Url::parse(address).map_err(|_| GithubError::Other(SEND_FAILED.to_owned()))?;
        if method == reqwest::Method::GET && !call.fields.is_empty() {
            url.query_pairs_mut()
                .extend_pairs(fields_query(&call.fields));
        }
        let mut request = self
            .http
            .request(method.clone(), url)
            .timeout(limit)
            .bearer_auth(token);
        if kind == HostKind::Github {
            request = request
                .header("accept", "application/vnd.github+json")
                .header("x-github-api-version", "2022-11-28");
        }
        if !call.fields.is_empty() && method != reqwest::Method::GET {
            request = request
                .header("content-type", "application/json")
                .body(fields_json(&call.fields).to_string());
        }
        let response = request.send().await.map_err(|e| client_failure(&e))?;
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .map(|(name, value)| {
                (
                    name.as_str().to_ascii_lowercase(),
                    String::from_utf8_lossy(value.as_bytes()).trim().to_owned(),
                )
            })
            .collect();
        let body = response.bytes().await.map_err(|e| client_failure(&e))?;
        Ok(HostReply {
            status,
            headers,
            body: body.to_vec(),
        })
    }
}

/// What a finished tool left.
pub(crate) struct ToolRun {
    pub exit_code: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

fn cred_failed(error: CredError) -> GithubError {
    if error.code() == "CRED_SIGN_IN_REQUIRED" {
        GithubError::SignInNeeded
    } else if error.retryable() {
        GithubError::Unreachable
    } else {
        GithubError::Other("The sign-in could not be read.".to_owned())
    }
}

impl ProjectService {
    /// Identity's token for one call (step 3.2).
    // spec: ordin-desktop/components/ProjectService#SA-RECON-05
    // spec: ordin-desktop/components/ProjectService#C-10
    // spec: ordin-desktop/components/ProjectService#C-30
    pub(crate) async fn host_token(&self, kind: HostKind) -> Result<String, GithubError> {
        let token = self
            .identity
            .access_token(kind.credential(), None)
            .await
            .map_err(cred_failed)?;
        Ok(token.token.expose().to_owned())
    }

    fn tool_program(&self, kind: HostKind) -> (PathBuf, Duration) {
        let tunables = lock(&self.tunables);
        let program = match kind {
            HostKind::Github => tunables.gh_program.clone(),
            HostKind::Gitlab => tunables.glab_program.clone(),
        };
        let path = std::env::var_os("PATH");
        let program = resolve_tool(program, path.as_deref(), &tool_folders());
        (program, tunables.gh_timeout)
    }

    /// Starts `gh` or `glab` with `arguments` as an argument list, within `GH_TIMEOUT`.
    // spec: ordin-desktop/components/ProjectService#SA-CLOSE-01
    pub(crate) async fn run_tool(
        &self,
        kind: HostKind,
        host: &str,
        token: &str,
        arguments: &[String],
        folder: Option<&Path>,
    ) -> Result<ToolRun, GithubError> {
        let (program, limit) = self.tool_program(kind);
        let mut command = Command::new(&program);
        command
            .args(arguments)
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        for name in INHERITED {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        command.env("NO_COLOR", "1");
        match kind {
            HostKind::Github => {
                command
                    .env("GH_TOKEN", token)
                    .env("GH_PROMPT_DISABLED", "1");
            }
            HostKind::Gitlab => {
                command.env("GITLAB_TOKEN", token).env("GITLAB_HOST", host);
            }
        }
        if let Some(folder) = folder {
            command.current_dir(folder);
        }
        let limit_ms = limit.as_millis() as u64;
        let tool = kind.tool_name();
        let child = command.spawn().map_err(|e| {
            crate::log::host_tool_failed(
                tool,
                "spawn",
                format!("{:?}", e.kind()).as_str(),
                limit_ms,
            );
            GithubError::Other(format!("{tool} could not be started."))
        })?;
        let output = tokio::time::timeout(limit, child.wait_with_output())
            .await
            .map_err(|_| {
                crate::log::host_tool_failed(tool, "timeout", "none", limit_ms);
                GithubError::Unreachable
            })?
            .map_err(|e| {
                crate::log::host_tool_failed(
                    tool,
                    "wait",
                    format!("{:?}", e.kind()).as_str(),
                    limit_ms,
                );
                GithubError::Other(format!("{tool} failed."))
            })?;
        Ok(ToolRun {
            exit_code: output.status.code().unwrap_or(-1),
            stdout: output.stdout,
            stderr: output.stderr,
        })
    }

    /// One API call, sent direct (PRJ-DH-1). The token and the network are step 1's; a rate limit is always an error; every
    /// other status is the caller's to read.
    pub(crate) async fn api(
        &self,
        kind: HostKind,
        host: &str,
        call: ApiCall,
    ) -> Result<HostReply, GithubError> {
        let token = self.host_token(kind).await?;
        let reply = self.send_direct(kind, host, &token, &call).await?;
        if let Some(retry_after_s) = reply.rate_limit() {
            return Err(GithubError::RateLimited { retry_after_s });
        }
        Ok(reply)
    }

    /// One API call that must succeed: a 404 or a 403 is `GH_NOT_FOUND`, any other failure
    /// `GH_FAILED` with the host's message.
    pub(crate) async fn api_ok(
        &self,
        kind: HostKind,
        host: &str,
        call: ApiCall,
    ) -> Result<HostReply, GithubError> {
        let reply = self.api(kind, host, call).await?;
        if reply.success() {
            return Ok(reply);
        }
        Err(failure_of(&reply))
    }
}

impl HostKind {
    pub(crate) fn tool_name(self) -> &'static str {
        match self {
            HostKind::Github => "gh",
            HostKind::Gitlab => "glab",
        }
    }
}

/// The error of a failed reply (Internal Logic 14.1).
pub(crate) fn failure_of(reply: &HostReply) -> GithubError {
    match reply.status {
        403 | 404 => GithubError::NotFound,
        status => {
            let message = reply
                .json()
                .ok()
                .and_then(|body| body["message"].as_str().map(str::to_owned))
                .unwrap_or_else(|| format!("The host answered {status}."));
            GithubError::Other(message)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rate_limit_needs_its_header_on_a_403() {
        let reply = |status: u16, headers: &[(&str, &str)]| HostReply {
            status,
            headers: headers
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
            body: Vec::new(),
        };
        let exhausted = reply(
            403,
            &[("x-ratelimit-remaining", "0"), ("retry-after", "30")],
        );
        assert_eq!(exhausted.rate_limit(), Some(30));
        let plain = reply(403, &[]);
        assert_eq!(plain.rate_limit(), None);
        let many = reply(429, &[]);
        assert_eq!(many.rate_limit(), Some(DEFAULT_RETRY_AFTER_S));
    }

    // spec: ordin-desktop/components/ProjectService#PRJ-GHP-1
    #[test]
    fn a_tool_off_the_short_path_is_found_in_the_extra_folders() {
        let root = std::env::temp_dir().join(format!("ordin-ghp-{}", std::process::id()));
        let folder = root.join("brew");
        let empty = root.join("short");
        std::fs::create_dir_all(&folder).expect("folder");
        std::fs::create_dir_all(&empty).expect("empty");
        let gh = folder.join("gh");
        std::fs::write(&gh, "#!/bin/sh\n").expect("write");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).expect("mode");
        }
        let short = empty.as_os_str();
        let extra = [folder.clone()];
        assert_eq!(resolve_tool("gh".into(), Some(short), &extra), gh);
        assert_eq!(
            resolve_tool("gh".into(), Some(short), &[]),
            PathBuf::from("gh")
        );
        let named = PathBuf::from("/no/such/gh");
        assert_eq!(resolve_tool(named.clone(), Some(short), &extra), named);
        let _ = std::fs::remove_dir_all(&root);
    }

    // spec: ordin-desktop/components/ProjectService#PRJ-DH-4
    #[test]
    fn fields_become_json_as_gh_sent_them() {
        let f = |k: &str, v: &str| Field(k.to_owned(), v.to_owned());
        let cases: Vec<(&str, Vec<Field>, serde_json::Value)> = vec![
            ("empty", vec![], serde_json::json!({})),
            (
                "tree",
                vec![
                    f("base_tree", "sha"),
                    f("tree[][path]", "a"),
                    f("tree[][mode]", "100644"),
                    f("tree[][type]", "blob"),
                    f("tree[][content]", "x"),
                    f("tree[][path]", "b"),
                    f("tree[][mode]", "100644"),
                    f("tree[][type]", "blob"),
                    f("tree[][content]", "y"),
                ],
                serde_json::json!({"base_tree": "sha", "tree": [
                    {"path": "a", "mode": "100644", "type": "blob", "content": "x"},
                    {"path": "b", "mode": "100644", "type": "blob", "content": "y"},
                ]}),
            ),
            (
                "labels",
                vec![f("labels[]", "handover"), f("labels[]", "x")],
                serde_json::json!({"labels": ["handover", "x"]}),
            ),
            (
                "parents",
                vec![f("message", "m"), f("tree", "t"), f("parents[]", "base")],
                serde_json::json!({"message": "m", "tree": "t", "parents": ["base"]}),
            ),
        ];
        for (name, fields, expected) in cases {
            assert_eq!(fields_json(&fields), expected, "{name}");
        }
        assert_eq!(
            fields_query(&[f("a", "1"), f("b", "2")]),
            vec![
                ("a".to_owned(), "1".to_owned()),
                ("b".to_owned(), "2".to_owned())
            ]
        );
    }

    // spec: ordin-desktop/components/ProjectService#PRJ-DH-2
    #[test]
    fn the_address_is_the_api_root_of_each_host() {
        assert_eq!(
            host_api_base(HostKind::Github, "github.com"),
            "https://api.github.com/"
        );
        assert_eq!(
            host_api_base(HostKind::Gitlab, "git.example"),
            "https://git.example/api/v4/"
        );
        assert_eq!(
            host_api_base(HostKind::Gitlab, ""),
            "https://gitlab.com/api/v4/"
        );
    }
    /// Maps a direct reply as `api()` will: a rate limit first, then `failure_of`.
    fn outcome(reply: Result<HostReply, GithubError>) -> Result<u16, GithubError> {
        let reply = reply?;
        if let Some(retry_after_s) = reply.rate_limit() {
            return Err(GithubError::RateLimited { retry_after_s });
        }
        if reply.success() {
            Ok(reply.status)
        } else {
            Err(failure_of(&reply))
        }
    }

    async fn on_stand_in() -> (crate::tests::support::Fixture, wiremock::MockServer) {
        let f = crate::tests::support::fixture().await;
        let server = wiremock::MockServer::start().await;
        f.service.use_test_host(&server.uri(), "unused").unwrap();
        (f, server)
    }

    // spec: ordin-desktop/components/ProjectService#PRJ-DH-3
    #[tokio::test]
    async fn a_direct_request_carries_the_bearer_token_and_github_headers() {
        use wiremock::matchers::{header, header_regex, method, path};
        let (f, server) = on_stand_in().await;
        wiremock::Mock::given(method("GET"))
            .and(path("/repos/acme/team"))
            .and(header("authorization", "Bearer t"))
            .and(header("accept", "application/vnd.github+json"))
            .and(header("x-github-api-version", "2022-11-28"))
            .and(header_regex("user-agent", "^ordin/"))
            .respond_with(
                wiremock::ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"permissions": {"push": true}})),
            )
            .expect(1)
            .mount(&server)
            .await;
        let call = ApiCall::get("repository_permission", "repos/acme/team".to_owned());
        let reply = f
            .service
            .send_direct(HostKind::Github, "github.com", "t", &call)
            .await
            .unwrap();
        assert_eq!(reply.status, 200);
        assert_eq!(reply.json().unwrap()["permissions"]["push"], true);
    }

    // spec: ordin-desktop/components/ProjectService#PRJ-DH-4
    #[tokio::test]
    async fn a_post_sends_one_json_body_and_a_get_sends_a_query() {
        use wiremock::matchers::{body_json, header, method, path, query_param};
        let (f, server) = on_stand_in().await;
        wiremock::Mock::given(method("POST"))
            .and(path("/repos/acme/team/issues/3/labels"))
            .and(header("content-type", "application/json"))
            .and(body_json(serde_json::json!({"labels": ["handover"]})))
            .respond_with(wiremock::ResponseTemplate::new(200))
            .expect(1)
            .mount(&server)
            .await;
        wiremock::Mock::given(method("GET"))
            .and(path("/search/issues"))
            .and(query_param("q", "is:pr label:\"a b\""))
            .respond_with(wiremock::ResponseTemplate::new(200))
            .expect(1)
            .mount(&server)
            .await;
        let post = ApiCall::with(
            "labels",
            "POST",
            "repos/acme/team/issues/3/labels".to_owned(),
            vec![Field("labels[]".to_owned(), "handover".to_owned())],
        );
        let get = ApiCall::with(
            "search",
            "GET",
            "search/issues".to_owned(),
            vec![Field("q".to_owned(), "is:pr label:\"a b\"".to_owned())],
        );
        for call in [post, get] {
            let reply = f
                .service
                .send_direct(HostKind::Github, "github.com", "t", &call)
                .await
                .unwrap();
            assert_eq!(reply.status, 200, "{}", call.operation);
        }
    }

    // spec: ordin-desktop/components/ProjectService#PRJ-DH-5
    #[tokio::test]
    async fn replies_map_to_the_same_codes() {
        use wiremock::matchers::{method, path};
        /// Status, one header, the body's `message`, the code.
        type Row<'a> = (u16, Option<(&'a str, &'a str)>, Option<&'a str>, &'a str);
        let rows: [Row; 5] = [
            (404, None, None, "GH_NOT_FOUND"),
            (403, None, None, "GH_NOT_FOUND"),
            (
                403,
                Some(("x-ratelimit-remaining", "0")),
                None,
                "GH_RATE_LIMITED",
            ),
            (429, Some(("retry-after", "30")), None, "GH_RATE_LIMITED"),
            (500, None, Some("boom"), "GH_FAILED"),
        ];
        for (status, header, message, code) in rows {
            let (f, server) = on_stand_in().await;
            let mut template = wiremock::ResponseTemplate::new(status);
            if let Some((name, value)) = header {
                template = template.insert_header(name, value);
            }
            if let Some(message) = message {
                template = template.set_body_json(serde_json::json!({"message": message}));
            }
            wiremock::Mock::given(method("GET"))
                .and(path("/repos/acme/x"))
                .respond_with(template)
                .mount(&server)
                .await;
            let call = ApiCall::get("repository_permission", "repos/acme/x".to_owned());
            let error = outcome(
                f.service
                    .send_direct(HostKind::Github, "github.com", "t", &call)
                    .await,
            )
            .unwrap_err();
            assert_eq!(error.code(), code, "{status}");
            if status == 429 {
                assert!(matches!(
                    error,
                    GithubError::RateLimited { retry_after_s: 30 }
                ));
            }
            if status == 500 {
                assert!(matches!(&error, GithubError::Other(m) if m == "boom"));
            }
        }
    }

    // spec: ordin-desktop/components/ProjectService#PRJ-DH-6
    #[tokio::test]
    async fn no_listener_is_unreachable() {
        let f = crate::tests::support::fixture().await;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        f.service.use_test_host(&base, "unused").unwrap();
        let call = ApiCall::get("repository_permission", "repos/acme/x".to_owned());
        let error = f
            .service
            .send_direct(HostKind::Github, "github.com", "t", &call)
            .await
            .unwrap_err();
        assert!(matches!(error, GithubError::Unreachable));
        assert!(error.retryable());
    }
}
