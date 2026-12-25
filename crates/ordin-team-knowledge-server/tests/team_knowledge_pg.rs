//! Team Knowledge Server against PostgreSQL 18 in a test container (TeamKnowledgeServer.md
//! *Acceptance Criteria* and *Error Table*). Members join through a real invitation and pairing; the
//! Git sources are served by Git's own HTTP backend, which can ask for a token; Confluence is a
//! stand-in with the REST answers this crate reads.

#[path = "../../ordin-remote-api/tests/support/mod.rs"]
mod remote;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::body::Bytes;
use axum::extract::{Path as Route, RawQuery, State};
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use base64::Engine as _;
use ordin_remote_api::TEAM_MAX_PAIRED_DESKTOPS;
use ordin_service_api::CallOrigin;
use ordin_team_knowledge_server::{
    CredentialUse, KnowledgeEvent, NotRefreshed, SourceCredential, SourceTokens,
    TeamKnowledgeError, TeamKnowledgeServer, TestSeams, ALL_CODES,
};
use ordin_team_server::{TeamServer, TeamServerConfig};
use ordin_types::domain::register::{TeamFunction, TeamRole};
use ordin_types::wire::knowledge_query::{KnowledgeHit, KnowledgeQueryRequest, KnowledgeResult};
use ordin_types::wire::team_knowledge::{KnowledgeSource, SourceSpec, SourceState};
use ordin_types::{CodedError, DesktopPairingId, TeamId};
use serde_json::{json, Value};
use tokio::io::AsyncWriteExt as _;
use zeroize::Zeroizing;

// ---------------------------------------------------------------- the sources

#[derive(Default)]
struct Page {
    title: String,
    text: String,
    version: u64,
    when: String,
    restricted: bool,
    above: Vec<String>,
}

/// One HTTP server with both kinds of source.
struct Site {
    root: PathBuf,
    /// Asked for on every request when set.
    token: Mutex<Option<String>>,
    /// Before a fetch, or a page, is answered.
    delay: Mutex<Duration>,
    /// Every answer is 503.
    down: Mutex<bool>,
    redirect: Mutex<Option<String>>,
    pages: Mutex<HashMap<String, Page>>,
    requests: AtomicU64,
}

async fn slowly(site: &Site) {
    let delay = *site.delay.lock().unwrap();
    tokio::time::sleep(delay).await;
}

fn refusal(site: &Site, headers: &HeaderMap) -> Option<Response> {
    site.requests.fetch_add(1, Ordering::Relaxed);
    if *site.down.lock().unwrap() {
        return Some(StatusCode::SERVICE_UNAVAILABLE.into_response());
    }
    let token = site.token.lock().unwrap().clone()?;
    let basic = |pair: String| {
        format!(
            "Basic {}",
            base64::engine::general_purpose::STANDARD.encode(pair)
        )
    };
    let given = headers.get("authorization").and_then(|h| h.to_str().ok());
    let right = [
        basic(format!("x-access-token:{token}")),
        format!("Bearer {token}"),
    ];
    if given.is_some_and(|g| right.iter().any(|r| r == g)) {
        return None;
    }
    let ask = [("www-authenticate", "Basic realm=\"docs\"")];
    Some((StatusCode::UNAUTHORIZED, ask).into_response())
}

/// Git's own `git http-backend`, as a web server runs it.
async fn git(
    State(site): State<Arc<Site>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Some(refused) = refusal(&site, &headers) {
        return refused;
    }
    if let Some(to) = site.redirect.lock().unwrap().clone() {
        return (StatusCode::FOUND, [("location", format!("{to}{uri}"))]).into_response();
    }
    if method == Method::POST {
        slowly(&site).await;
    }
    let header = |name: &str| {
        let value = headers.get(name).and_then(|h| h.to_str().ok());
        value.unwrap_or_default().to_owned()
    };
    let mut child = tokio::process::Command::new("git")
        .arg("http-backend")
        .env("GIT_PROJECT_ROOT", site.root.join("git"))
        .env("GIT_HTTP_EXPORT_ALL", "1")
        .env("REQUEST_METHOD", method.as_str())
        .env("PATH_INFO", uri.path().strip_prefix("/git").unwrap())
        .env("QUERY_STRING", uri.query().unwrap_or_default())
        .env("CONTENT_TYPE", header("content-type"))
        .env("HTTP_CONTENT_ENCODING", header("content-encoding"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("git http-backend");
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(&body).await.unwrap();
    drop(stdin);
    let out = child.wait_with_output().await.unwrap().stdout;
    let end = out.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let mut response = Response::new(out[end + 4..].to_vec().into());
    for line in std::str::from_utf8(&out[..end]).unwrap().lines() {
        let (name, value) = line.split_once(": ").unwrap();
        if name == "Status" {
            *response.status_mut() = StatusCode::from_bytes(&value.as_bytes()[..3]).unwrap();
        } else {
            let name = axum::http::HeaderName::try_from(name).unwrap();
            response.headers_mut().insert(name, value.parse().unwrap());
        }
    }
    response
}

fn page_json(id: &str, page: &Page) -> Value {
    let who = if page.restricted {
        json!([{ "username": "asha" }])
    } else {
        json!([])
    };
    let above: Vec<Value> = page.above.iter().map(|id| json!({ "id": id })).collect();
    json!({
        "id": id, "type": "page", "title": page.title,
        "version": { "number": page.version, "when": page.when },
        "ancestors": above,
        "body": { "storage": { "value": page.text } },
        "restrictions": { "read": { "restrictions": {
            "user": { "results": who }, "group": { "results": [] } } } },
    })
}

async fn list(
    State(site): State<Arc<Site>>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
) -> Response {
    if let Some(refused) = refusal(&site, &headers) {
        return refused;
    }
    let query = query.unwrap_or_default();
    let number = |name: &str| {
        let part = query.split('&').find_map(|p| p.strip_prefix(name));
        part.and_then(|n| n.parse::<usize>().ok())
    };
    let (start, limit) = (number("start=").unwrap_or(0), number("limit=").unwrap());
    let pages = site.pages.lock().unwrap();
    let mut ids: Vec<&String> = pages.keys().collect();
    ids.sort_by_key(|id| std::cmp::Reverse((&pages[*id].when, *id)));
    // Two to a request, so that a space has several.
    let step = limit.min(2);
    let results: Vec<Value> = ids
        .iter()
        .skip(start)
        .take(step)
        .map(|id| page_json(id, &pages[*id]))
        .collect();
    let mut links = json!({});
    if start + step < ids.len() {
        let next = format!(
            "/rest/api/content/search?limit={limit}&start={}",
            start + step
        );
        links["next"] = json!(next);
    }
    axum::Json(json!({ "results": results, "_links": links })).into_response()
}

async fn page(
    State(site): State<Arc<Site>>,
    Route(id): Route<String>,
    headers: HeaderMap,
) -> Response {
    if let Some(refused) = refusal(&site, &headers) {
        return refused;
    }
    slowly(&site).await;
    match site.pages.lock().unwrap().get(&id) {
        Some(page) => axum::Json(page_json(&id, page)).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

impl Site {
    async fn start(root: &Path) -> (Arc<Site>, String) {
        let site = Arc::new(Site {
            root: root.to_path_buf(),
            token: Mutex::default(),
            delay: Mutex::default(),
            down: Mutex::default(),
            redirect: Mutex::default(),
            pages: Mutex::default(),
            requests: AtomicU64::new(0),
        });
        let app = axum::Router::new()
            .route("/git/{*rest}", axum::routing::any(git))
            .route("/wiki/rest/api/content/search", axum::routing::get(list))
            .route("/wiki/rest/api/content/{id}", axum::routing::get(page))
            .with_state(site.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (site, address)
    }

    /// Commits the files to `main` of a repository, `None` for one deleted.
    fn commit(&self, repository: &str, files: &[(&str, Option<&[u8]>)]) -> String {
        let folder = self.root.join("git").join(repository);
        let repo = git2::Repository::open_bare(&folder)
            .unwrap_or_else(|_| git2::Repository::init_bare(&folder).unwrap());
        let parent = repo
            .refname_to_id("refs/heads/main")
            .ok()
            .map(|id| repo.find_commit(id).unwrap());
        let mut index = git2::Index::new().unwrap();
        repo.set_index(&mut index).unwrap();
        if let Some(parent) = &parent {
            index.read_tree(&parent.tree().unwrap()).unwrap();
        }
        for (path, content) in files {
            match content {
                None => index.remove_path(Path::new(path)).unwrap(),
                Some(content) => {
                    let id = repo.blob(content).unwrap();
                    let entry = git2::IndexEntry {
                        ctime: git2::IndexTime::new(0, 0),
                        mtime: git2::IndexTime::new(0, 0),
                        dev: 0,
                        ino: 0,
                        mode: 0o100_644,
                        uid: 0,
                        gid: 0,
                        file_size: 0,
                        id,
                        flags: 0,
                        flags_extended: 0,
                        path: path.as_bytes().to_vec(),
                    };
                    index.add(&entry).unwrap();
                }
            }
        }
        let tree = repo.find_tree(index.write_tree_to(&repo).unwrap()).unwrap();
        let by = git2::Signature::now("fixture", "fixture@example.invalid").unwrap();
        let parents: Vec<&git2::Commit> = parent.iter().collect();
        repo.commit(Some("refs/heads/main"), &by, &by, "docs", &tree, &parents)
            .unwrap()
            .to_string()
    }

    fn put_page(&self, id: &str, title: &str, text: &str, minute: u32) {
        let mut pages = self.pages.lock().unwrap();
        let page = pages.entry(id.to_owned()).or_default();
        page.title = title.to_owned();
        page.text = format!("<p>{text}</p>");
        page.version += 1;
        page.when = format!("2026-12-01T10:{minute:02}:00.000Z");
    }

    fn change(&self, id: &str, change: impl FnOnce(&mut Page)) {
        change(self.pages.lock().unwrap().get_mut(id).unwrap());
    }
}

// ---------------------------------------------------------------- the server

#[derive(Default)]
struct Tokens(Mutex<HashMap<String, String>>);

#[async_trait::async_trait]
impl SourceTokens for Tokens {
    async fn token(&self, name: &str) -> Result<Option<Zeroizing<String>>, &'static str> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .get(name)
            .cloned()
            .map(Zeroizing::new))
    }
    async fn put(&self, name: &str, token: Zeroizing<String>) -> Result<(), &'static str> {
        let mut held = self.0.lock().unwrap();
        held.insert(name.to_owned(), token.to_string());
        Ok(())
    }
    async fn remove(&self, name: &str) -> Result<(), &'static str> {
        self.0.lock().unwrap().remove(name);
        Ok(())
    }
}

struct Rig {
    team_server: Arc<TeamServer>,
    knowledge: Arc<TeamKnowledgeServer>,
    remote: remote::Server,
    site: Arc<Site>,
    address: String,
    team: TeamId,
    owner: CallOrigin,
    dir: PathBuf,
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.knowledge.stop();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const GIT: &str = "https://git.example.org/";

fn repository(name: &str) -> SourceSpec {
    SourceSpec::Git {
        url: format!("{GIT}{name}"),
        branch: "main".into(),
    }
}

fn space() -> SourceSpec {
    SourceSpec::Confluence {
        site: "https://acme.atlassian.net".into(),
        space: "OPS".into(),
    }
}

struct Heard {
    result: KnowledgeResult,
    answered_after: Duration,
    more: Vec<KnowledgeHit>,
    done_after: Duration,
    not_refreshed: Vec<NotRefreshed>,
}

fn paths(hits: &[KnowledgeHit]) -> Vec<&str> {
    let mut paths: Vec<&str> = hits.iter().map(|h| h.path.as_str()).collect();
    paths.sort_unstable();
    paths.dedup();
    paths
}

impl Heard {
    fn paths(&self) -> Vec<&str> {
        paths(&self.result.hits)
    }
}

fn request(query: &str) -> KnowledgeQueryRequest {
    serde_json::from_value(json!({
        "request_id": uuid::Uuid::now_v7(), "query": query, "limit": 20, "hop_budget": 1,
        "deadline_ms": 1000, "more_until_ms": 5000,
    }))
    .unwrap()
}

impl Rig {
    async fn new() -> Rig {
        let dir = std::env::temp_dir().join(format!("ordin-tkn-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(dir.join("git")).unwrap();
        let remote = remote::Server::start_built(
            remote::Server::build_full(
                None,
                TEAM_MAX_PAIRED_DESKTOPS,
                50,
                vec![TeamServer::migrations(), TeamKnowledgeServer::migrations()],
            )
            .await,
        )
        .await;
        let config = TeamServerConfig {
            retention_days: 400,
            file_store: dir.join("team-files"),
            max_file_bytes: 1024,
        };
        let pool = remote.store.postgres().cloned();
        let team_server = TeamServer::open(pool.clone(), config, remote.api.clone(), true, true)
            .await
            .expect("open the team server");
        let (site, address) = Site::start(&dir).await;
        let knowledge = TeamKnowledgeServer::with_seams(
            pool.unwrap(),
            team_server.clone(),
            &dir,
            Arc::new(Tokens::default()),
            TestSeams {
                addresses: vec![
                    (GIT.into(), format!("{address}/git/")),
                    ("https://acme.atlassian.net".into(), address.clone()),
                ],
            },
        )
        .expect("the knowledge server");
        team_server.register_function(knowledge.policy());
        let team = team_server.create_team("Platform").await.unwrap();
        let mut rig = Rig {
            team_server,
            knowledge: Arc::new(knowledge),
            remote,
            site,
            address,
            team,
            owner: CallOrigin::LocalScreens,
            dir,
        };
        rig.owner = rig.join(TeamRole::Owner, "ANA-MBP").await;
        rig
    }

    async fn join(&self, role: TeamRole, computer: &str) -> CallOrigin {
        let invitation = self
            .team_server
            .invite(self.team, &CallOrigin::LocalScreens, role)
            .await
            .unwrap();
        let line = invitation.pairing_line.expect("a pairing line");
        let code = line.rsplit(':').next().unwrap();
        let (status, body) = self.remote.pair_raw(code, computer).await;
        assert_eq!(status, 200, "{body}");
        let id = body["result"]["desktop_pairing_id"].as_str().unwrap();
        CallOrigin::PairedDesktop {
            desktop_pairing_id: DesktopPairingId::parse(id).unwrap(),
            computer_name: computer.into(),
        }
    }

    async fn add(
        &self,
        spec: SourceSpec,
        credential: Option<&str>,
    ) -> Result<KnowledgeSource, TeamKnowledgeError> {
        let credential = credential.map(str::to_owned);
        self.knowledge
            .add_source(self.team, &self.owner, spec, true, credential)
            .await
    }

    /// The team's only source, once its look has ended.
    async fn settled(&self) -> KnowledgeSource {
        let started = Instant::now();
        loop {
            let mut sources = self
                .knowledge
                .sources(self.team, &self.owner)
                .await
                .unwrap();
            let source = sources.pop().expect("a source");
            if source.state != SourceState::Reading {
                return source;
            }
            assert!(started.elapsed() < Duration::from_secs(20), "{source:?}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    async fn added(&self, spec: SourceSpec) -> KnowledgeSource {
        self.add(spec, None).await.expect("add the source");
        let source = self.settled().await;
        assert_eq!(source.state, SourceState::Ready, "{source:?}");
        source
    }

    async fn ask_as(&self, who: &CallOrigin, query: &str) -> Heard {
        let started = Instant::now();
        let mut events = self
            .knowledge
            .ask(self.team, who, request(query))
            .await
            .expect("the question is taken");
        let Some(KnowledgeEvent::Result(result)) = events.recv().await else {
            panic!("no result first");
        };
        let mut heard = Heard {
            result: *result,
            answered_after: started.elapsed(),
            more: Vec::new(),
            done_after: Duration::ZERO,
            not_refreshed: Vec::new(),
        };
        while let Some(event) = events.recv().await {
            match event {
                KnowledgeEvent::Result(_) => panic!("two results"),
                KnowledgeEvent::MoreFound { hits } => heard.more.extend(hits),
                KnowledgeEvent::Done { not_refreshed } => {
                    heard.done_after = started.elapsed();
                    heard.not_refreshed = not_refreshed;
                }
            }
        }
        assert!(heard.done_after > Duration::ZERO, "done was sent");
        heard
    }

    async fn ask(&self, query: &str) -> Heard {
        self.ask_as(&self.owner, query).await
    }
}

fn code<T: std::fmt::Debug>(outcome: Result<T, TeamKnowledgeError>) -> &'static str {
    outcome.expect_err("refused").code()
}

const BACKUPS: &[u8] = b"# Backups\nThe ledger database is copied every night.\n";
const ROTAS: &[u8] = b"# Rotas\nThe harbour team changes shift on Tuesday.\n";

// ---------------------------------------------------------------- Git

#[tokio::test]
async fn happy_path_unchanged_source_no_read() {
    let rig = Rig::new().await;
    let head = rig.site.commit(
        "platform-docs.git",
        &[
            ("ops/backups.md", Some(BACKUPS)),
            ("ops/rotas.txt", Some(ROTAS)),
            ("logo.png", Some(b"\x89PNG")),
        ],
    );
    let source = rig.added(repository("platform-docs.git")).await;
    assert_eq!(source.last_head.as_deref(), Some(head.as_str()));
    assert_eq!((source.documents, source.left_out), (2, 0));
    assert_eq!(source.stated_by, "ANA-MBP");
    let read = rig.knowledge.documents_read();

    let heard = rig.ask("When is the ledger copied?").await;
    assert_eq!(rig.knowledge.documents_read(), read, "nothing is read");
    assert!(heard.answered_after < Duration::from_secs(1));
    assert_eq!(heard.paths(), ["ops/backups.md"]);
    let hit = &heard.result.hits[0];
    assert_eq!(hit.statement, "The ledger database is copied every night.");
    assert_eq!(hit.section.as_deref(), Some("Backups"));
    assert_eq!(hit.repository, "git.example.org/platform-docs");
    assert_eq!(
        (hit.commit.as_str(), hit.agent.as_str()),
        (&*head, "Platform")
    );
    assert!(!hit.may_be_out_of_date && !heard.result.more_expected);
    assert!(heard.more.is_empty() && heard.not_refreshed.is_empty());
}

#[tokio::test]
async fn changed_source_only_changed_documents_read() {
    let rig = Rig::new().await;
    let names: Vec<String> = (0..30).map(|n| format!("guide-{n:02}.md")).collect();
    let files: Vec<(&str, Option<&[u8]>)> =
        names.iter().map(|n| (n.as_str(), Some(ROTAS))).collect();
    rig.site.commit("docs.git", &files);
    rig.added(repository("docs.git")).await;
    let read = rig.knowledge.documents_read();
    rig.site.commit(
        "docs.git",
        &[
            (
                "guide-01.md",
                Some(b"# Moorings\nMoorings are inspected in spring.\n"),
            ),
            (
                "guide-02.md",
                Some(b"# Moorings\nMoorings are painted in autumn.\n"),
            ),
            (
                "guide-30.md",
                Some(b"# Moorings\nMoorings are numbered from the lighthouse.\n"),
            ),
            ("guide-03.md", None),
        ],
    );

    // The read outlasts the first answer, so what it finds follows.
    *rig.site.delay.lock().unwrap() = Duration::from_millis(1_500);

    let heard = rig.ask("What happens to the moorings?").await;
    assert_eq!(rig.knowledge.documents_read() - read, 3);
    assert!(heard.result.hits.is_empty() && heard.result.more_expected);
    assert_eq!(
        paths(&heard.more),
        ["guide-01.md", "guide-02.md", "guide-30.md"]
    );
    assert_eq!(heard.more.len(), 3);
    assert_eq!(rig.settled().await.documents, 30, "one added, one gone");
}

#[tokio::test]
async fn edge_case_a_slow_refresh_returns_more_found() {
    let rig = Rig::new().await;
    rig.site
        .commit("docs.git", &[("backups.md", Some(BACKUPS))]);
    rig.added(repository("docs.git")).await;
    let late: &[u8] = b"# Ledger\nThe ledger moves to the new store in March.\n";
    rig.site.commit("docs.git", &[("ledger.md", Some(late))]);
    *rig.site.delay.lock().unwrap() = Duration::from_millis(2_500);

    let heard = rig.ask("What about the ledger?").await;
    assert!(heard.answered_after < Duration::from_secs(1));
    assert!(heard.result.more_expected);
    assert_eq!(heard.paths(), ["backups.md"]);
    assert!(heard.result.hits[0].may_be_out_of_date);
    assert_eq!(paths(&heard.more), ["ledger.md"]);
    assert!(heard.done_after > Duration::from_secs(2) && heard.done_after < Duration::from_secs(5));
    assert!(heard.not_refreshed.is_empty());
}

#[tokio::test]
async fn a_refresh_longer_than_the_question_is_named_and_goes_on() {
    let rig = Rig::new().await;
    rig.site
        .commit("docs.git", &[("backups.md", Some(BACKUPS))]);
    rig.added(repository("docs.git")).await;
    rig.site.commit("docs.git", &[("rotas.md", Some(ROTAS))]);
    *rig.site.delay.lock().unwrap() = Duration::from_secs(6);
    let heard = rig.ask("harbour shift").await;
    assert!(heard.done_after < Duration::from_millis(5_100));
    assert_eq!(
        heard.not_refreshed,
        [NotRefreshed {
            source: "git.example.org/docs".into(),
            code: "TKN_SOURCE_UNREACHABLE"
        }]
    );
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(rig.ask("harbour shift").await.paths(), ["rotas.md"]);
}

#[tokio::test]
async fn error_path_a_source_that_refuses_the_server_is_withheld() {
    let rig = Rig::new().await;
    rig.site
        .commit("docs.git", &[("backups.md", Some(BACKUPS))]);
    rig.added(repository("docs.git")).await;
    *rig.site.token.lock().unwrap() = Some("changed".into());
    let heard = rig.ask("ledger").await;
    assert!(heard.result.hits.is_empty() && heard.more.is_empty());
    assert_eq!(heard.not_refreshed.len(), 1);
    assert_eq!(heard.not_refreshed[0].source, "git.example.org/docs");
    assert_eq!(rig.settled().await.state, SourceState::Refused);

    // It answers again once a read succeeds, with nothing read again.
    *rig.site.token.lock().unwrap() = None;
    let read = rig.knowledge.documents_read();
    let heard = rig.ask("ledger").await;
    assert_eq!(heard.paths(), ["backups.md"]);
    assert_eq!(rig.knowledge.documents_read(), read);
    assert_eq!(rig.settled().await.state, SourceState::Ready);
}

#[tokio::test]
async fn a_source_that_is_only_unreachable_still_answers_and_is_named() {
    let rig = Rig::new().await;
    rig.site
        .commit("docs.git", &[("backups.md", Some(BACKUPS))]);
    rig.added(repository("docs.git")).await;
    *rig.site.down.lock().unwrap() = true;
    let heard = rig.ask("ledger").await;
    assert_eq!(heard.paths(), ["backups.md"]);
    assert!(heard.result.hits[0].may_be_out_of_date);
    assert_eq!(heard.not_refreshed[0].code, "TKN_SOURCE_UNREACHABLE");
}

#[tokio::test]
async fn happy_path_a_private_repository() {
    let rig = Rig::new().await;
    rig.site
        .commit("private.git", &[("backups.md", Some(BACKUPS))]);
    *rig.site.token.lock().unwrap() = Some("s3cret-token".into());
    let docs = SourceCredential {
        name: "docs".into(),
        kind: CredentialUse::Git,
        host: "git.example.org".into(),
    };
    rig.knowledge
        .add_credential(docs.clone(), Zeroizing::new("s3cret-token".into()))
        .await
        .unwrap();
    assert_eq!(rig.knowledge.credentials().await.unwrap(), [docs]);
    let added = rig.add(repository("private.git"), Some("docs")).await;
    assert_eq!(added.unwrap().credential.as_deref(), Some("docs"));
    let source = rig.settled().await;
    assert_eq!(source.state, SourceState::Ready);
    assert_eq!(rig.ask("ledger").await.paths(), ["backups.md"]);
    assert!(!serde_json::to_string(&source).unwrap().contains("s3cret"));

    // Removed on the server, it signs in nowhere.
    assert!(rig.knowledge.remove_credential("docs").await.unwrap());
    assert!(!rig.knowledge.remove_credential("docs").await.unwrap());
    assert!(rig.ask("ledger").await.result.hits.is_empty());
}

#[tokio::test]
async fn a_credential_is_for_one_kind_of_source_at_one_host() {
    let rig = Rig::new().await;
    for (name, kind, host) in [
        ("elsewhere", CredentialUse::Git, "git.example.com"),
        ("wiki", CredentialUse::Confluence, "git.example.org"),
    ] {
        let credential = SourceCredential {
            name: name.into(),
            kind,
            host: host.into(),
        };
        rig.knowledge
            .add_credential(credential, Zeroizing::new("token".into()))
            .await
            .unwrap();
        let refused = rig.add(repository("docs.git"), Some(name)).await;
        assert_eq!(code(refused), "TKN_SOURCE_INVALID");
    }
    let refused = rig.add(repository("docs.git"), Some("nobody")).await;
    assert_eq!(code(refused), "TKN_SOURCE_INVALID");
    assert_eq!(rig.site.requests.load(Ordering::Relaxed), 0);
    for (name, host, token) in [
        ("Docs", "git.example.org", "token"),
        ("docs", "https://git.example.org", "token"),
        ("docs", "git.example.org", ""),
        ("docs", "git.example.org", "two lines\n"),
    ] {
        let credential = SourceCredential {
            name: name.into(),
            kind: CredentialUse::Git,
            host: host.into(),
        };
        let refused = rig
            .knowledge
            .add_credential(credential, Zeroizing::new(token.into()))
            .await;
        assert_eq!(code(refused), "SVC_INPUT_INVALID", "{name} {host}");
    }
}

#[tokio::test]
async fn a_redirect_to_another_host_is_not_followed() {
    let rig = Rig::new().await;
    let other = rig.dir.join("other");
    std::fs::create_dir_all(other.join("git")).unwrap();
    let (elsewhere, address) = Site::start(&other).await;
    elsewhere.commit("docs.git", &[("backups.md", Some(BACKUPS))]);
    // The same computer by another name is another host.
    let named = address.replace("127.0.0.1", "localhost");
    *rig.site.redirect.lock().unwrap() = Some(named);
    rig.add(repository("docs.git"), None).await.unwrap();
    assert_eq!(rig.settled().await.state, SourceState::Unreachable);
    assert_eq!(elsewhere.requests.load(Ordering::Relaxed), 0);
}

#[tokio::test]
async fn what_is_too_large_or_not_text_is_counted_and_not_read_again() {
    let rig = Rig::new().await;
    let large = vec![b'a'; 1024 * 1024 + 1];
    rig.site.commit(
        "docs.git",
        &[
            ("large.md", Some(&large)),
            ("bytes.txt", Some(&[0xff, 0xfe])),
            ("backups.md", Some(BACKUPS)),
        ],
    );
    let source = rig.added(repository("docs.git")).await;
    assert_eq!((source.documents, source.left_out), (1, 2));
    let read = rig.knowledge.documents_read();
    rig.site.commit("docs.git", &[("rotas.md", Some(ROTAS))]);
    rig.ask("harbour").await;
    assert_eq!(rig.knowledge.documents_read() - read, 1);
    assert_eq!(rig.settled().await.left_out, 2);
}

// Scenario: Error path — a team at its limit of sources.
// spec: ordin-desktop/components/TeamKnowledgeServer#TKN_SOURCES_TOO_MANY
#[tokio::test]
async fn a_team_has_at_most_fifty_sources() {
    let rig = Rig::new().await;
    for n in 0..50 {
        rig.add(repository(&format!("d{n}.git")), None)
            .await
            .unwrap();
    }
    let refused = rig.add(repository("d50.git"), None).await;
    assert_eq!(code(refused), "TKN_SOURCES_TOO_MANY");
    // One it has already takes a new statement.
    rig.add(repository("d7.git"), None).await.unwrap();
}

// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-21
#[tokio::test]
async fn a_document_of_too_many_passages_is_left_out() {
    let rig = Rig::new().await;
    let many: String = (0..2_001).map(|n| format!("# h{n}\nword\n")).collect();
    rig.site.commit(
        "docs.git",
        &[
            ("many.md", Some(many.as_bytes())),
            ("backups.md", Some(BACKUPS)),
        ],
    );
    let source = rig.added(repository("docs.git")).await;
    assert_eq!((source.documents, source.left_out), (1, 1));
}

// ---------------------------------------------------------------- Confluence

#[tokio::test]
async fn error_path_a_restricted_page_is_left_out() {
    let rig = Rig::new().await;
    rig.site
        .put_page("1", "Moorings", "Moorings are inspected in spring.", 1);
    rig.site
        .put_page("2", "Pay", "Moorings pay is reviewed in June.", 2);
    rig.site
        .put_page("3", "Bonuses", "Moorings bonuses are paid in May.", 3);
    rig.site
        .put_page("4", "Ropes", "Moorings ropes are stored dry.", 4);
    rig.site.change("2", |p| p.restricted = true);
    rig.site.change("3", |p| p.above = vec!["2".into()]);
    rig.site.change("4", |p| p.above = vec!["1".into()]);
    let source = rig.added(space()).await;
    assert_eq!(source.documents, 2, "neither the page nor the one below it");
    let heard = rig.ask("moorings").await;
    assert_eq!(heard.paths(), ["pages/1", "pages/4"]);
    let hit = heard
        .result
        .hits
        .iter()
        .find(|h| h.path == "pages/1")
        .unwrap();
    assert_eq!(hit.statement, "Moorings are inspected in spring.");
    assert_eq!(hit.repository, "acme.atlassian.net/OPS");
    assert_eq!(hit.commit, "1");
}

#[tokio::test]
async fn edge_case_a_page_restricted_after_it_was_read() {
    let rig = Rig::new().await;
    rig.site
        .put_page("1", "Moorings", "Moorings are inspected in spring.", 1);
    rig.site
        .put_page("2", "Pay", "Moorings pay is reviewed in June.", 2);
    // Read a minute ago, as far as what is remembered goes: another server over the same database.
    rig.added(space()).await;
    let rested = rig.restarted();
    rig.site.change("2", |p| p.restricted = true);
    let heard = rested.ask_with(&rig, "moorings").await;
    assert_eq!(heard, ["pages/1"]);
    // It is no longer held either.
    let held = rig.knowledge.sources(rig.team, &rig.owner).await.unwrap();
    assert_eq!(held[0].documents, 1);
}

#[tokio::test]
async fn a_changed_space_reads_its_changed_pages_and_a_whole_check_finds_deleted_ones() {
    let rig = Rig::new().await;
    for n in 1..=5 {
        let text = format!("Berth {n} takes one ship.");
        rig.site.put_page(&n.to_string(), "Berths", &text, n);
    }
    let source = rig.added(space()).await;
    assert_eq!(source.documents, 5);
    let read = rig.knowledge.documents_read();
    rig.site
        .put_page("2", "Berths", "Berth 2 is closed for dredging.", 9);
    let heard = rig.ask("dredging").await;
    assert_eq!(rig.knowledge.documents_read() - read, 1);
    let mut all = heard.result.hits;
    all.extend(heard.more);
    assert_eq!(paths(&all), ["pages/2"]);

    rig.site.pages.lock().unwrap().remove("3");
    rig.knowledge.check_all().await;
    assert_eq!(rig.settled().await.documents, 5, "the check is off");
    rig.knowledge
        .set_nightly_check(rig.team, &rig.owner, true)
        .await
        .unwrap();
    rig.knowledge.check_all().await;
    assert_eq!(rig.settled().await.documents, 4);
}

impl Rig {
    /// The knowledge server as it is after a restart: the same database, nothing remembered.
    fn restarted(&self) -> Restarted {
        let knowledge = TeamKnowledgeServer::with_seams(
            self.remote.store.postgres().cloned().unwrap(),
            self.team_server.clone(),
            &self.dir,
            Arc::new(Tokens::default()),
            TestSeams {
                addresses: vec![("https://acme.atlassian.net".into(), self.address.clone())],
            },
        )
        .unwrap();
        Restarted(Arc::new(knowledge))
    }
}

struct Restarted(Arc<TeamKnowledgeServer>);

impl Restarted {
    async fn ask_with(&self, rig: &Rig, query: &str) -> Vec<String> {
        let mut events = self
            .0
            .ask(rig.team, &rig.owner, request(query))
            .await
            .unwrap();
        let Some(KnowledgeEvent::Result(result)) = events.recv().await else {
            panic!("no result");
        };
        while events.recv().await.is_some() {}
        paths(&result.hits).into_iter().map(str::to_owned).collect()
    }
}

// ---------------------------------------------------------------- who, and what is refused

#[tokio::test]
async fn every_member_receives_the_same_documents() {
    let rig = Rig::new().await;
    rig.site.commit(
        "docs.git",
        &[("backups.md", Some(BACKUPS)), ("rotas.md", Some(ROTAS))],
    );
    rig.added(repository("docs.git")).await;
    let reader = rig.join(TeamRole::Reader, "BEN-PC").await;
    let query = "ledger harbour";
    let (one, two) = (rig.ask(query).await, rig.ask_as(&reader, query).await);
    assert_eq!(one.paths(), ["backups.md", "rotas.md"]);
    assert_eq!(one.paths(), two.paths());
    // A reader sees the sources and changes none.
    let seen = rig.knowledge.sources(rig.team, &reader).await.unwrap();
    assert_eq!(seen[0].stated_by, "ANA-MBP");
    let refused = rig
        .knowledge
        .remove_source(rig.team, &reader, seen[0].id)
        .await;
    assert_eq!(code(refused), "TSRV_ROLE_REFUSED");
    let refused = rig
        .knowledge
        .set_nightly_check(rig.team, &reader, true)
        .await;
    assert_eq!(code(refused), "TSRV_ROLE_REFUSED");
    let refused = rig
        .knowledge
        .add_source(rig.team, &reader, repository("x.git"), true, None)
        .await;
    assert_eq!(code(refused), "TSRV_ROLE_REFUSED");
}

#[tokio::test]
async fn error_path_a_removed_member_is_refused() {
    let rig = Rig::new().await;
    let ben = rig.join(TeamRole::Reader, "BEN-PC").await;
    let CallOrigin::PairedDesktop {
        desktop_pairing_id, ..
    } = &ben
    else {
        unreachable!()
    };
    rig.team_server
        .remove(rig.team, &rig.owner, *desktop_pairing_id)
        .await
        .unwrap();
    let refused = rig.knowledge.ask(rig.team, &ben, request("ledger")).await;
    assert_eq!(code(refused.map(|_| ())), "TSRV_NOT_A_MEMBER");
    let other = rig.team_server.create_team("Other").await.unwrap();
    let refused = rig.knowledge.sources(other, &rig.owner).await;
    assert_eq!(code(refused), "TSRV_NOT_A_MEMBER");
}

#[tokio::test]
async fn error_path_a_per_person_source_an_own_address_and_a_function_off() {
    let rig = Rig::new().await;
    let refused = rig
        .knowledge
        .add_source(rig.team, &rig.owner, repository("docs.git"), false, None)
        .await;
    assert_eq!(code(refused), "TKN_SOURCE_NEEDS_PER_PERSON");
    let library = SourceSpec::SharePoint {
        site: "https://acme.example.org".into(),
        library: "Documents".into(),
    };
    assert_eq!(
        code(rig.add(library, None).await),
        "TKN_SOURCE_NEEDS_PER_PERSON"
    );
    let at = |url: &str, branch: &str| SourceSpec::Git {
        url: url.into(),
        branch: branch.into(),
    };
    for spec in [
        at("https://127.0.0.1/repo.git", "main"),
        at("https://localhost/repo.git", "main"),
        at("http://git.example.org/docs.git", "main"),
        at("https://git.example.org/", "main"),
        // At git.example.org to one reader of the address, and at the other host to the Git library.
        at(
            r"https://git.example.org\@elsewhere.example/docs.git",
            "main",
        ),
        at("https://git.example.org/docs.git", "ma in"),
        at("https://git.example.org/docs.git", "+main:other"),
        SourceSpec::Confluence {
            site: "https://acme.atlassian.net".into(),
            space: "OPS\" or space=\"HR".into(),
        },
    ] {
        let refused = rig.add(spec.clone(), None).await;
        assert_eq!(code(refused), "TKN_SOURCE_INVALID", "{spec:?}");
    }
    let held = rig.knowledge.sources(rig.team, &rig.owner).await.unwrap();
    assert!(held.is_empty());
    assert_eq!(rig.site.requests.load(Ordering::Relaxed), 0);

    let refused = rig
        .knowledge
        .remove_source(rig.team, &rig.owner, ordin_types::KnowledgeSourceId::new())
        .await;
    assert_eq!(code(refused), "TKN_SOURCE_UNKNOWN");

    rig.team_server
        .set_function(TeamFunction::Knowledge, false)
        .await
        .unwrap();
    let refused = rig.knowledge.sources(rig.team, &rig.owner).await;
    assert_eq!(code(refused), "TSRV_FUNCTION_OFF");
    let refused = rig.knowledge.ask(rig.team, &rig.owner, request("x")).await;
    assert_eq!(code(refused.map(|_| ())), "TSRV_FUNCTION_OFF");
}

#[tokio::test]
async fn a_removed_source_is_gone_when_the_command_answers_and_is_in_team_activity() {
    let rig = Rig::new().await;
    rig.site
        .commit("docs.git", &[("backups.md", Some(BACKUPS))]);
    let source = rig.added(repository("docs.git")).await;
    rig.knowledge
        .remove_source(rig.team, &rig.owner, source.id)
        .await
        .unwrap();
    assert!(rig.ask("ledger").await.result.hits.is_empty());
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM team_knowledge.passages")
        .fetch_one(rig.team_server.pool())
        .await
        .unwrap();
    assert_eq!(left, 0);
    let page = rig
        .team_server
        .activity(rig.team, &rig.owner, None)
        .await
        .unwrap();
    let mine = page
        .rows
        .iter()
        .filter(|a| a.function == TeamFunction::Knowledge && a.author == "ANA-MBP")
        .count();
    assert_eq!(mine, 2, "added and removed");
}

#[tokio::test]
async fn a_question_that_states_who_asks_or_breaks_a_limit_is_refused() {
    let rig = Rig::new().await;
    let mut long = request("x");
    long.query = Some("x".repeat(4_097));
    let mut none = request("x");
    none.query = None;
    let mut group = request("x");
    group.access_group = Some("everyone".into());
    let mut slow = request("x");
    slow.more_until_ms = 60_000;
    for asked in [long, none, group, slow] {
        let refused = rig.knowledge.ask(rig.team, &rig.owner, asked).await;
        assert_eq!(code(refused.map(|_| ())), "SVC_INPUT_INVALID");
    }
}

#[test]
fn every_code_is_registered_under_this_crate() {
    for code in ALL_CODES {
        let entry = ordin_types::error_registry::lookup(code).expect(code);
        assert_eq!(entry.owner_crate, "ordin-team-knowledge-server");
    }
}
