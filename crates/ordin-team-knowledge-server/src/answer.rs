//! One question of a member: an answer from what is held, by the asker's first deadline, then what a
//! changed source brings, and at the end what was not refreshed (Internal Logic 1 to 5).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt as _;
use ordin_service_api::CallOrigin;
use ordin_types::domain::register::TeamRole;
use ordin_types::wire::knowledge_query::{KnowledgeHit, KnowledgeQueryRequest, KnowledgeResult};
use ordin_types::{KnowledgeSourceId, TeamId};
use serde::Serialize;
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;
use tracing::Instrument as _;

use crate::error::TeamKnowledgeError;
use crate::reading::Stage;
use crate::store::{self, Found, Source};
use crate::TeamKnowledgeServer;

/// Internal Logic 1.
const SOURCES_IN_SCOPE: usize = 20;
/// Internal Logic 2.
const HEAD_CHECK: Duration = Duration::from_millis(300);
/// Kept free before a deadline to search and send.
const ALLOWANCE: Duration = Duration::from_millis(100);

/// A source whose latest state an answer does not have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotRefreshed {
    pub source: String,
    pub code: &'static str,
}

/// An event of a question's stream, named and shaped as the Knowledge Query Client reads it.
// The first event is `result`, the name the Knowledge Query Client reads.
// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-13
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum KnowledgeEvent {
    Result(Box<KnowledgeResult>),
    MoreFound { hits: Vec<KnowledgeHit> },
    Done { not_refreshed: Vec<NotRefreshed> },
}

impl KnowledgeEvent {
    pub fn name(&self) -> &'static str {
        match self {
            KnowledgeEvent::Result(_) => "result",
            KnowledgeEvent::MoreFound { .. } => "more_found",
            KnowledgeEvent::Done { .. } => "done",
        }
    }
}

/// The question's words, with the limits of the wire (`KnowledgeQueryRequest`).
fn question_of(request: &KnowledgeQueryRequest) -> Option<String> {
    let within = |text: &str, most: usize| {
        !text.trim().is_empty() && text.chars().count() <= most && !text.contains('\0')
    };
    let question = match (&request.query, &request.searches) {
        (Some(query), None) => within(query, 4_096).then(|| query.clone())?,
        (None, Some(searches)) => {
            let fine =
                (1..=4).contains(&searches.len()) && searches.iter().all(|s| within(&s.query, 500));
            let words: Vec<&str> = searches.iter().map(|s| s.query.as_str()).collect();
            fine.then(|| words.join(" "))?
        }
        _ => return None,
    };
    let fine = (1..=50).contains(&request.limit)
        && (100..=5_000).contains(&request.deadline_ms)
        && (request.deadline_ms..=10_000).contains(&request.more_until_ms)
        // No statement about who asks is accepted (Internal Logic 5 a).
        && request.asker.is_none()
        && request.delegation.is_none()
        && request.access_group.is_none();
    fine.then_some(question)
}

struct Watched {
    source: Source,
    stage: watch::Receiver<Stage>,
}

impl Watched {
    /// The look's stage; a task that ended without one could not look.
    fn stage(&self) -> Stage {
        let stage = *self.stage.borrow();
        if !stage.is_final() && self.stage.has_changed().is_err() {
            Stage::Unreachable
        } else {
            stage
        }
    }
}

impl TeamKnowledgeServer {
    /// `POST /v1/knowledge/query?team=`: the events, in order; the stream ends after `done`.
    // spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-5
    pub async fn ask(
        self: &Arc<Self>,
        team: TeamId,
        origin: &CallOrigin,
        request: KnowledgeQueryRequest,
    ) -> Result<mpsc::Receiver<KnowledgeEvent>, TeamKnowledgeError> {
        let started = Instant::now();
        self.allow(team, origin, TeamRole::Reader).await?;
        let question = question_of(&request).ok_or(TeamKnowledgeError::Own("SVC_INPUT_INVALID"))?;
        let pool = &self.reader.pool;
        let mut sources = store::sources(pool, Some(team)).await?;
        if sources.len() > SOURCES_IN_SCOPE {
            let scope = store::in_scope(pool, team, &question, SOURCES_IN_SCOPE).await?;
            sources.retain(|s| scope.contains(&s.view.id));
        }
        let asked = Asked {
            server: self.clone(),
            team,
            team_name: store::team_name(pool, team).await?,
            origin: origin.clone(),
            question,
            limit: request.limit,
            request_id: request.request_id,
            first: started + Duration::from_millis(request.deadline_ms.into()),
            until: started + Duration::from_millis(request.more_until_ms.into()),
            started,
            watched: sources
                .into_iter()
                .map(|source| Watched {
                    stage: self.reader.look(&source, false),
                    source,
                })
                .collect(),
        };
        let (tx, rx) = mpsc::channel(8);
        let span = tracing::info_span!(target: "ordin::team_knowledge", "knowledge.answer", team_id = %team);
        tokio::spawn(asked.run(tx).instrument(span));
        Ok(rx)
    }
}

struct Asked {
    server: Arc<TeamKnowledgeServer>,
    team: TeamId,
    team_name: String,
    origin: CallOrigin,
    question: String,
    limit: u8,
    request_id: uuid::Uuid,
    started: Instant,
    first: Instant,
    until: Instant,
    watched: Vec<Watched>,
}

type Sent = HashSet<(KnowledgeSourceId, String, Option<String>, String)>;

impl Asked {
    async fn run(self, tx: mpsc::Sender<KnowledgeEvent>) {
        // The head checks, within their budget.
        let budget = (self.started + HEAD_CHECK).min(self.first - ALLOWANCE);
        self.wait(budget, |stage| stage != Stage::Checking).await;

        let all: Vec<KnowledgeSourceId> = self.watched.iter().map(|w| w.source.view.id).collect();
        let mut sent = Sent::new();
        // A store that cannot be read ends the stream, which the asker counts as no answer.
        let Some(hits) = self.hits(&all, self.first - ALLOWANCE, &mut sent).await else {
            return;
        };
        let open = |w: &&Watched| !w.stage().is_final();
        let mut waiting: Vec<&Watched> = self.watched.iter().filter(open).collect();
        // Read between the head check and the search: it may not be in the answer yet.
        let mut late: Vec<KnowledgeSourceId> = self
            .watched
            .iter()
            .filter(|w| w.stage() == Stage::Read)
            .map(|w| w.source.view.id)
            .collect();
        let count = hits.len();
        let result = KnowledgeResult {
            request_id: self.request_id,
            hits,
            unanswered: Vec::new(),
            answer_id: None,
            from_cache: false,
            more_expected: !waiting.is_empty(),
            unchecked_sources: false,
            pending: Vec::new(),
        };
        if tx
            .send(KnowledgeEvent::Result(Box::new(result)))
            .await
            .is_err()
        {
            return;
        }
        tracing::info!(target: "ordin::team_knowledge", hits = count, waiting = waiting.len(), elapsed_ms = self.started.elapsed().as_millis() as u64, "team_knowledge.answered");

        // What each changed source brings, as it is read.
        loop {
            if !late.is_empty() {
                // The membership may have ended since the answer (Internal Logic 5 a).
                let allowed = self
                    .server
                    .allow(self.team, &self.origin, TeamRole::Reader)
                    .await;
                if allowed.is_err() {
                    return;
                }
                let Some(hits) = self.hits(&late, self.until, &mut sent).await else {
                    return;
                };
                if !hits.is_empty() && tx.send(KnowledgeEvent::MoreFound { hits }).await.is_err() {
                    return;
                }
                late.clear();
            }
            if waiting.is_empty() {
                break;
            }
            let ended = waiting.iter().map(|w| {
                let mut stage = w.stage.clone();
                Box::pin(async move {
                    let _ = stage.wait_for(|s| s.is_final()).await;
                })
            });
            let next = tokio::select! {
                _ = futures::future::select_all(ended) => true,
                () = tokio::time::sleep_until(self.until - ALLOWANCE) => false,
                () = tx.closed() => return,
            };
            if !next {
                break;
            }
            waiting.retain(|w| {
                let stage = w.stage();
                if stage == Stage::Read {
                    late.push(w.source.view.id);
                }
                !stage.is_final()
            });
        }
        let not_refreshed = self
            .watched
            .iter()
            .filter(|w| w.stage().failed() || !w.stage().is_final())
            .map(|w| NotRefreshed {
                source: w.source.key.clone(),
                code: "TKN_SOURCE_UNREACHABLE",
            })
            .collect();
        let _ = tx.send(KnowledgeEvent::Done { not_refreshed }).await;
    }

    /// Until every look passes `test`, or `by`.
    async fn wait(&self, by: Instant, test: impl Fn(Stage) -> bool) {
        let looks = self.watched.iter().map(|w| {
            let mut stage = w.stage.clone();
            let test = &test;
            async move {
                let _ = stage.wait_for(|s| test(*s)).await;
            }
        });
        let _ = tokio::time::timeout_at(by, futures::future::join_all(looks)).await;
    }

    /// The best passages of `sources` not sent yet, without a page some member may not read.
    async fn hits(
        &self,
        sources: &[KnowledgeSourceId],
        by: Instant,
        sent: &mut Sent,
    ) -> Option<Vec<KnowledgeHit>> {
        let pool = &self.server.reader.pool;
        let found = store::search(
            pool,
            self.team,
            &self.team_name,
            sources,
            &self.question,
            self.limit,
        )
        .await
        .ok()?;
        let open = self.open_pages(&found, by).await;
        let out_of_date: HashSet<KnowledgeSourceId> = self
            .watched
            .iter()
            .filter(|w| !matches!(w.stage(), Stage::Unchanged | Stage::Read))
            .map(|w| w.source.view.id)
            .collect();
        Some(
            found
                .into_iter()
                .filter(|f| open.get(&(f.source, f.path.clone())) == Some(&true))
                .filter(|f| {
                    sent.insert((
                        f.source,
                        f.path.clone(),
                        f.hit.section.clone(),
                        f.hit.statement.clone(),
                    ))
                })
                .map(|mut f| {
                    f.hit.may_be_out_of_date |= out_of_date.contains(&f.source);
                    f.hit
                })
                .collect(),
        )
    }

    /// Each page behind the answer, and whether every member may still read it (TKN-BD-5). One not
    /// checked in time is missing, and so left out; one now restricted is no longer held.
    // spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-5
    async fn open_pages(
        &self,
        found: &[Found],
        by: Instant,
    ) -> HashMap<(KnowledgeSourceId, String), bool> {
        let pages: HashSet<(KnowledgeSourceId, String)> =
            found.iter().map(|f| (f.source, f.path.clone())).collect();
        let mut checks = futures::stream::iter(pages.into_iter().map(|(id, path)| async move {
            let source = self.watched.iter().find(|w| w.source.view.id == id);
            let open = match source {
                Some(w) => self.server.reader.page_still_open(&w.source, &path).await,
                None => None,
            };
            ((id, path), open)
        }))
        .buffer_unordered(10);
        let mut out = HashMap::new();
        while let Ok(Some((page, open))) = tokio::time::timeout_at(by, checks.next()).await {
            if open == Some(false) {
                let (id, path) = &page;
                let paths = [path.clone()];
                let _ = store::forget(&self.server.reader.pool, self.team, *id, &paths).await;
            }
            if let Some(open) = open {
                out.insert(page, open);
            }
        }
        out
    }
}
