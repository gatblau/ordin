//! One look at a source: its head, and, when that changed, its changed documents (Internal Logic 2
//! and 4). There is at most one look at a source at a time; questions that arrive meanwhile watch it.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::StreamExt as _;
use ordin_types::wire::team_knowledge::{SourceSpec, SourceState};
use ordin_types::{KnowledgeSourceId, TeamId};
use sqlx::PgPool;
use tokio::sync::{watch, Semaphore};
use tokio_util::sync::CancellationToken;
use tracing::Instrument as _;
use zeroize::Zeroizing;

use crate::confluence::{self, Confluence, Listed, Restrictions};
use crate::credentials::{self, SourceTokens};
use crate::error::Failure;
use crate::git::{self, Git};
use crate::passages::{self, Document};
use crate::store::{self, Source};
use crate::TestSeams;

/// TKN-BD-4.
const DOCUMENTS: usize = 5_000;
const DOCUMENT_BYTES: usize = 1024 * 1024;
/// TKN-BD-21: the text of one source, the passages of one document, and the Git reads at a time for one
/// team, so that one team's sources cannot take the whole server.
const SOURCE_BYTES: usize = 256 * 1024 * 1024;
const PASSAGES: usize = 2_000;
const GIT_AT_ONCE: usize = 4;
/// The longest one look may take.
const LOOK: Duration = Duration::from_secs(30 * 60);
const PAGES_AT_ONCE: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    /// Asking the source for its head.
    Checking,
    /// It changed, and its documents are being read.
    Reading,
    Unchanged,
    Read,
    Refused,
    Unreachable,
}

impl Stage {
    pub fn is_final(self) -> bool {
        !matches!(self, Stage::Checking | Stage::Reading)
    }

    pub fn failed(self) -> bool {
        matches!(self, Stage::Refused | Stage::Unreachable)
    }
}

struct Look {
    stage: watch::Receiver<Stage>,
    stop: CancellationToken,
}

pub(crate) struct Reader {
    pub pool: PgPool,
    /// `<data root>/team-knowledge`.
    pub root: PathBuf,
    pub tokens: Arc<dyn SourceTokens>,
    pub http: reqwest::Client,
    pub seams: TestSeams,
    pub restrictions: Restrictions,
    pub stop: CancellationToken,
    /// Documents read since the start, for the log and the tests.
    pub documents_read: AtomicU64,
    looks: Mutex<HashMap<KnowledgeSourceId, Look>>,
    git_turns: Mutex<HashMap<TeamId, Arc<Semaphore>>>,
}

enum Fault {
    Source(Failure),
    /// This server's own database.
    Store,
}

impl From<Failure> for Fault {
    fn from(failure: Failure) -> Self {
        Fault::Source(failure)
    }
}

impl From<sqlx::Error> for Fault {
    fn from(_: sqlx::Error) -> Self {
        Fault::Store
    }
}

impl Reader {
    pub fn new(
        pool: PgPool,
        root: PathBuf,
        tokens: Arc<dyn SourceTokens>,
        http: reqwest::Client,
        seams: TestSeams,
    ) -> Reader {
        Reader {
            pool,
            root,
            tokens,
            http,
            seams,
            restrictions: Restrictions::default(),
            stop: CancellationToken::new(),
            documents_read: AtomicU64::new(0),
            looks: Mutex::new(HashMap::new()),
            git_turns: Mutex::new(HashMap::new()),
        }
    }

    fn looks(&self) -> std::sync::MutexGuard<'_, HashMap<KnowledgeSourceId, Look>> {
        self.looks.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn git_turns(&self, team: TeamId) -> Arc<Semaphore> {
        let mut turns = self.git_turns.lock().unwrap_or_else(|e| e.into_inner());
        let of_team = turns.entry(team);
        of_team
            .or_insert_with(|| Arc::new(Semaphore::new(GIT_AT_ONCE)))
            .clone()
    }

    fn folder(&self, source: &Source) -> PathBuf {
        self.root
            .join(source.team.to_string())
            .join(source.view.id.to_string())
    }

    /// The look in progress, or a new one. `whole` lists every document again, not only the changed ones.
    pub fn look(self: &Arc<Self>, source: &Source, whole: bool) -> watch::Receiver<Stage> {
        let mut looks = self.looks();
        if let Some(open) = looks.get(&source.view.id) {
            // An ended task's channel is closed.
            if !open.stage.borrow().is_final() && open.stage.has_changed().is_ok() {
                return open.stage.clone();
            }
        }
        let (tx, stage) = watch::channel(Stage::Checking);
        let stop = self.stop.child_token();
        looks.insert(
            source.view.id,
            Look {
                stage: stage.clone(),
                stop: stop.clone(),
            },
        );
        let span = tracing::info_span!(target: "ordin::team_knowledge", "knowledge.refresh", team_id = %source.team, source_id = %source.view.id);
        let (reader, source) = (self.clone(), source.clone());
        tokio::spawn(
            async move {
                let ended = tokio::select! {
                    () = stop.cancelled() => Err(Fault::Store),
                    ended = tokio::time::timeout(LOOK, reader.run(&source, whole, &tx, &stop)) => {
                        ended.unwrap_or(Err(Fault::Source(Failure::Unreachable)))
                    }
                };
                let (stage, state) = match ended {
                    Ok(stage) => (stage, None),
                    Err(Fault::Source(Failure::Refused)) => {
                        (Stage::Refused, Some(SourceState::Refused))
                    }
                    Err(Fault::Source(Failure::Unreachable)) => {
                        (Stage::Unreachable, Some(SourceState::Unreachable))
                    }
                    Err(Fault::Store) => (Stage::Unreachable, None),
                };
                if let Some(state) = state {
                    let _ = store::set_state(&reader.pool, &source, state).await;
                }
                tracing::info!(target: "ordin::team_knowledge", outcome = ?stage, "team_knowledge.looked");
                tx.send_replace(stage);
            }
            .instrument(span),
        );
        stage
    }

    /// Stops the look at a removed source and deletes its clone.
    pub fn drop_source(self: &Arc<Self>, source: &Source) {
        let look = self.looks().remove(&source.view.id);
        let folder = self.folder(source);
        tokio::spawn(async move {
            if let Some(mut look) = look {
                look.stop.cancel();
                let _ = look.stage.wait_for(|stage| stage.is_final()).await;
            }
            let _ = tokio::fs::remove_dir_all(folder).await;
        });
    }

    async fn token(&self, source: &Source) -> Result<Option<Zeroizing<String>>, Fault> {
        let Some(name) = &source.view.credential else {
            return Ok(None);
        };
        let host = source.key.split('/').next().unwrap_or_default();
        // The credential may have been removed, or added again for another host.
        if credentials::check(&self.pool, name, &source.view.spec, host)
            .await
            .is_err()
        {
            return Err(Fault::Source(Failure::Refused));
        }
        match self.tokens.token(name).await {
            Ok(Some(token)) => Ok(Some(token)),
            Ok(None) => Err(Fault::Source(Failure::Refused)),
            Err(code) => {
                tracing::warn!(target: "ordin::team_knowledge", code, "team_knowledge.token_unreadable");
                Err(Fault::Store)
            }
        }
    }

    async fn run(
        &self,
        source: &Source,
        whole: bool,
        tx: &watch::Sender<Stage>,
        stop: &CancellationToken,
    ) -> Result<Stage, Fault> {
        // A name may lead elsewhere since the source was added.
        // spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-3
        let url = crate::address_of(&source.view.spec).ok_or(Failure::Refused)?;
        if !self.seams.is_mapped(&source.view.spec) && !crate::address::leads_outside(&url).await {
            return Err(Fault::Source(Failure::Refused));
        }
        match &source.view.spec {
            SourceSpec::Git { branch, .. } => {
                let git = Git {
                    // The address that was checked, as it was read, and not the owner's own words.
                    // spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-19
                    address: self.seams.map(url.as_str()),
                    branch: branch.clone(),
                    token: self.token(source).await?,
                    stop: stop.clone(),
                    until: Instant::now() + LOOK,
                };
                self.read_git(source, git, whole, tx).await
            }
            SourceSpec::Confluence { space, .. } => {
                let confluence = self
                    .confluence(source, space)
                    .await?
                    .ok_or(Failure::Refused)?;
                self.read_confluence(source, &confluence, whole, tx).await
            }
            SourceSpec::SharePoint { .. } => Err(Fault::Source(Failure::Refused)),
        }
    }

    async fn confluence<'a>(
        &'a self,
        source: &Source,
        space: &'a str,
    ) -> Result<Option<Confluence<'a>>, Fault> {
        let Some(url) = crate::address_of(&source.view.spec) else {
            return Ok(None);
        };
        let mut base = url.as_str().trim_end_matches('/').to_owned();
        // A site in the cloud has its wiki below this path.
        if url.path() == "/"
            && url
                .host_str()
                .is_some_and(|h| h.ends_with(".atlassian.net"))
        {
            base.push_str("/wiki");
        }
        Ok(Some(Confluence {
            http: &self.http,
            base: self.seams.map(&base),
            space,
            token: self.token(source).await?,
            restrictions: &self.restrictions,
        }))
    }

    /// Ends the look when nothing changed; a source that answered again is ready again.
    async fn unchanged(&self, source: &Source) -> Result<Stage, Fault> {
        if source.view.state != SourceState::Ready {
            store::set_state(&self.pool, source, SourceState::Ready).await?;
        }
        Ok(Stage::Unchanged)
    }

    async fn read_git(
        &self,
        source: &Source,
        git: Git,
        whole: bool,
        tx: &watch::Sender<Stage>,
    ) -> Result<Stage, Fault> {
        let folder = self.folder(source);
        tokio::fs::create_dir_all(&folder)
            .await
            .map_err(|_| Fault::Store)?;
        let git = Arc::new(git);
        let turns = self.git_turns(source.team);
        let head = blocking(&turns, &git, &folder, |git, folder| git.head(folder)).await?;
        if !whole && source.view.last_head.as_deref() == Some(head.as_str()) {
            return self.unchanged(source).await;
        }
        tx.send_replace(Stage::Reading);
        let (head, (files, mut beyond)) = blocking(&turns, &git, &folder, |git, folder| {
            let head = git.fetch(folder)?;
            let files = git.files(folder, &head, DOCUMENTS, passages::is_text)?;
            Ok((head, files))
        })
        .await?;
        let held = store::versions(&self.pool, source).await?;
        let mut kept = HashSet::new();
        let mut text = 0;
        for file in files {
            if file.size <= DOCUMENT_BYTES {
                text += file.size;
                if text > SOURCE_BYTES {
                    beyond += 1;
                    continue;
                }
            }
            kept.insert(file.path.clone());
            if held.get(&file.path) == Some(&file.id) {
                continue;
            }
            let document = if file.size > DOCUMENT_BYTES {
                None
            } else {
                let id = file.id.clone();
                let bytes = blocking(&turns, &git, &folder, move |_, folder| {
                    git::content(folder, &id)
                })
                .await?;
                passages::read(&file.path, &bytes)
            };
            self.keep(source, &file.path, &file.id, document.as_ref())
                .await?;
        }
        self.drop_all_but(source, held, &kept).await?;
        store::set_read(&self.pool, source, &head, Some(beyond)).await?;
        Ok(Stage::Read)
    }

    async fn read_confluence(
        &self,
        source: &Source,
        confluence: &Confluence<'_>,
        whole: bool,
        tx: &watch::Sender<Stage>,
    ) -> Result<Stage, Fault> {
        let head = confluence.head().await?;
        let last = source.view.last_head.as_deref();
        if !whole && last == Some(head.as_str()) {
            return self.unchanged(source).await;
        }
        tx.send_replace(Stage::Reading);
        let since = last.filter(|_| !whole).and_then(confluence::time_of);
        let (pages, beyond) = confluence.pages(since, DOCUMENTS).await?;
        let head = pages
            .first()
            .map_or_else(|| confluence::EMPTY.to_owned(), Listed::head);
        let held = store::versions(&self.pool, source).await?;
        let path = |page: &Listed| format!("pages/{}", page.id);
        let kept: HashSet<String> = pages.iter().map(path).collect();
        let mut changed: Vec<Listed> = pages;
        changed.retain(|page| held.get(&path(page)) != Some(&page.version));
        let mut reads = futures::stream::iter(changed.into_iter().map(|listed| async move {
            let page = confluence.page(&listed.id).await;
            (listed, page)
        }))
        .buffer_unordered(PAGES_AT_ONCE);
        let mut text = 0;
        while let Some((listed, page)) = reads.next().await {
            let path = path(&listed);
            match page? {
                // Gone, or restricted: not read, and not held any longer.
                None => {
                    let (team, id) = (source.team, source.view.id);
                    store::forget(&self.pool, team, id, &[path]).await?;
                }
                Some(page) => {
                    text += page.storage.len();
                    let document = (page.storage.len() <= DOCUMENT_BYTES && text <= SOURCE_BYTES)
                        .then(|| {
                            ordin_confluence::ConfluenceAdapter::storage_to_markdown(&page.storage)
                        })
                        .and_then(Result::ok)
                        .map(|text| passages::plain(&page.title, &text.replace('\0', "")));
                    self.keep(source, &path, &page.version, document.as_ref())
                        .await?;
                }
            }
        }
        if since.is_none() {
            self.drop_all_but(source, held, &kept).await?;
        }
        // A read of the changed pages alone does not count those beyond the limit again.
        let beyond = since.is_none().then_some(beyond);
        store::set_read(&self.pool, source, &head, beyond).await?;
        Ok(Stage::Read)
    }

    async fn keep(
        &self,
        source: &Source,
        path: &str,
        version: &str,
        document: Option<&Document>,
    ) -> Result<(), Fault> {
        let document = document.filter(|d| d.passages.len() <= PASSAGES);
        store::put_document(&self.pool, source, path, version, document).await?;
        self.documents_read.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    async fn drop_all_but(
        &self,
        source: &Source,
        held: HashMap<String, String>,
        kept: &HashSet<String>,
    ) -> Result<(), Fault> {
        let gone: Vec<String> = held.into_keys().filter(|p| !kept.contains(p)).collect();
        store::forget(&self.pool, source.team, source.view.id, &gone).await?;
        Ok(())
    }

    /// Whether every member may still read a page behind an answer; not known counts as no.
    pub async fn page_still_open(&self, source: &Source, path: &str) -> Option<bool> {
        let SourceSpec::Confluence { space, .. } = &source.view.spec else {
            return Some(true);
        };
        let id = path.strip_prefix("pages/")?;
        let confluence = self.confluence(source, space).await.ok()??;
        confluence.still_open(id).await.ok()
    }
}

/// Runs Git work on a blocking thread in the team's turn. The turn ends with the work and not with the
/// look, so that a source that keeps its thread busy keeps no more than its own team waiting.
// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-21
async fn blocking<T: Send + 'static>(
    turns: &Arc<Semaphore>,
    git: &Arc<Git>,
    folder: &Path,
    work: impl FnOnce(&Git, &Path) -> Result<T, Failure> + Send + 'static,
) -> Result<T, Fault> {
    let (git, folder) = (git.clone(), folder.to_path_buf());
    let turn = turns.clone().acquire_owned().await;
    let turn = turn.map_err(|_| Fault::Store)?;
    tokio::task::spawn_blocking(move || {
        let _turn = turn;
        work(&git, &folder)
    })
    .await
    .map_err(|_| Fault::Store)?
    .map_err(Fault::Source)
}
