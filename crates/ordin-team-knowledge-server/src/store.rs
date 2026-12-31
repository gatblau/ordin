//! The module's tables (*Data Model*).

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use ordin_types::time::Timestamp;
use ordin_types::wire::knowledge_query::{KnowledgeHit, KnowledgeHitKind, PageStatus, PageTier};
use ordin_types::wire::team_knowledge::{KnowledgeSource, SourceSpec, SourceState};
use ordin_types::{KnowledgeSourceId, TeamId};
use serde::de::DeserializeOwned;
use serde::Serialize;
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row as _};
use uuid::Uuid;

use crate::passages::Document;

/// The most words of a question that are searched for.
const WORDS: i64 = 24;

/// A value's own wire text.
fn text<T: Serialize>(value: T) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(text)) => text,
        _ => String::new(),
    }
}

fn value<T: DeserializeOwned>(text: String) -> Option<T> {
    serde_json::from_value(serde_json::Value::String(text)).ok()
}

/// One row of `sources`.
#[derive(Debug, Clone)]
pub(crate) struct Source {
    pub team: TeamId,
    pub view: KnowledgeSource,
    pub key: String,
}

fn source_of(row: &PgRow) -> Option<Source> {
    Some(Source {
        team: TeamId(row.get("team_id")),
        key: row.get("source_key"),
        view: KnowledgeSource {
            id: KnowledgeSourceId(row.get("id")),
            spec: serde_json::from_value(row.get("spec")).ok()?,
            last_head: row.get("last_head"),
            last_read_at: row
                .get::<Option<DateTime<Utc>>, _>("last_read_at")
                .map(Timestamp),
            readable_by_every_member: row.get("readable_by_every_member"),
            state: value(row.get("state"))?,
            documents: u32::try_from(row.get::<i64, _>("held")).ok()?,
            left_out: u32::try_from(row.get::<i64, _>("left_out")).ok()?,
            stated_by: row.get("stated_by"),
            stated_at: Timestamp(row.get("stated_at")),
            credential: row.get("credential"),
        },
    })
}

/// The team's sources, or all of those the nightly check reads.
pub(crate) async fn sources(
    pool: &PgPool,
    team: Option<TeamId>,
) -> Result<Vec<Source>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT s.*, \
                (SELECT count(*) FROM team_knowledge.documents d \
                  WHERE d.team_id = s.team_id AND d.source_id = s.id AND NOT d.left_out) AS held, \
                s.beyond + (SELECT count(*) FROM team_knowledge.documents d \
                  WHERE d.team_id = s.team_id AND d.source_id = s.id AND d.left_out) AS left_out \
           FROM team_knowledge.sources s \
          WHERE s.team_id = $1 OR ($1 IS NULL AND EXISTS ( \
                SELECT 1 FROM team_knowledge.settings n WHERE n.team_id = s.team_id AND n.nightly_check)) \
          ORDER BY s.source_key, s.branch",
    )
    .bind(team.map(|t| t.0))
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().filter_map(source_of).collect())
}

pub(crate) struct NewSource<'a> {
    pub spec: &'a SourceSpec,
    pub key: &'a str,
    pub branch: &'a str,
    pub credential: Option<&'a str>,
    pub stated_by: &'a str,
}

/// Adds the source; one the team has already takes the new statement and credential.
pub(crate) async fn add_source(
    pool: &PgPool,
    team: TeamId,
    new: NewSource<'_>,
) -> Result<KnowledgeSourceId, sqlx::Error> {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO team_knowledge.sources \
            (team_id, id, spec, source_key, branch, readable_by_every_member, stated_by, stated_at, credential, state) \
         VALUES ($1, $2, $3, $4, $5, TRUE, $6, $7, $8, 'reading') \
         ON CONFLICT (team_id, source_key, branch) DO UPDATE \
            SET spec = EXCLUDED.spec, stated_by = EXCLUDED.stated_by, stated_at = EXCLUDED.stated_at, \
                credential = EXCLUDED.credential \
         RETURNING id",
    )
    .bind(team.0)
    .bind(KnowledgeSourceId::new().0)
    .bind(serde_json::to_value(new.spec).unwrap_or_default())
    .bind(new.key)
    .bind(new.branch)
    .bind(new.stated_by)
    .bind(Utc::now())
    .bind(new.credential)
    .fetch_one(pool)
    .await?;
    Ok(KnowledgeSourceId(id))
}

/// Deletes the source and, with it, everything read from it.
pub(crate) async fn remove_source(
    pool: &PgPool,
    team: TeamId,
    id: KnowledgeSourceId,
) -> Result<bool, sqlx::Error> {
    let gone = sqlx::query("DELETE FROM team_knowledge.sources WHERE team_id = $1 AND id = $2")
        .bind(team.0)
        .bind(id.0)
        .execute(pool)
        .await?;
    Ok(gone.rows_affected() > 0)
}

pub(crate) async fn set_nightly(pool: &PgPool, team: TeamId, on: bool) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO team_knowledge.settings (team_id, nightly_check) VALUES ($1, $2) \
         ON CONFLICT (team_id) DO UPDATE SET nightly_check = EXCLUDED.nightly_check",
    )
    .bind(team.0)
    .bind(on)
    .execute(pool)
    .await
    .map(|_| ())
}

pub(crate) async fn set_state(
    pool: &PgPool,
    source: &Source,
    state: SourceState,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE team_knowledge.sources SET state = $3 WHERE team_id = $1 AND id = $2")
        .bind(source.team.0)
        .bind(source.view.id.0)
        .bind(text(state))
        .execute(pool)
        .await
        .map(|_| ())
}

pub(crate) async fn set_read(
    pool: &PgPool,
    source: &Source,
    head: &str,
    beyond: Option<usize>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE team_knowledge.sources \
            SET state = 'ready', last_head = $3, last_read_at = $4, beyond = COALESCE($5, beyond) \
          WHERE team_id = $1 AND id = $2",
    )
    .bind(source.team.0)
    .bind(source.view.id.0)
    .bind(head)
    .bind(Utc::now())
    .bind(beyond.map(|n| i32::try_from(n).unwrap_or(i32::MAX)))
    .execute(pool)
    .await
    .map(|_| ())
}

/// The version held of every document of the source.
pub(crate) async fn versions(
    pool: &PgPool,
    source: &Source,
) -> Result<HashMap<String, String>, sqlx::Error> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT path, version FROM team_knowledge.documents WHERE team_id = $1 AND source_id = $2",
    )
    .bind(source.team.0)
    .bind(source.view.id.0)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().collect())
}

pub(crate) async fn forget(
    pool: &PgPool,
    team: TeamId,
    source: KnowledgeSourceId,
    paths: &[String],
) -> Result<(), sqlx::Error> {
    if paths.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "DELETE FROM team_knowledge.documents \
          WHERE team_id = $1 AND source_id = $2 AND path = ANY($3)",
    )
    .bind(team.0)
    .bind(source.0)
    .bind(paths)
    .execute(pool)
    .await
    .map(|_| ())
}

/// Replaces what is held of one document; `None` records one that is left out.
pub(crate) async fn put_document(
    pool: &PgPool,
    source: &Source,
    path: &str,
    version: &str,
    document: Option<&Document>,
) -> Result<(), sqlx::Error> {
    let (team, id) = (source.team.0, source.view.id.0);
    let mut tx = pool.begin().await?;
    sqlx::query(
        "DELETE FROM team_knowledge.documents WHERE team_id = $1 AND source_id = $2 AND path = $3",
    )
    .bind(team)
    .bind(id)
    .bind(path)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO team_knowledge.documents \
            (team_id, source_id, path, version, left_out, title, kind, tier, status, stale_after) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(team)
    .bind(id)
    .bind(path)
    .bind(version)
    .bind(document.is_none())
    .bind(document.map_or("", |d| &d.title))
    .bind(text(
        document.map_or(KnowledgeHitKind::Document, |d| d.kind),
    ))
    .bind(document.and_then(|d| d.tier).map(text))
    .bind(text(document.map_or(PageStatus::Stable, |d| d.status)))
    .bind(document.and_then(|d| d.stale_after))
    .execute(&mut *tx)
    .await?;
    if let Some(document) = document {
        let headings: Vec<&str> = document.passages.iter().map(|p| &*p.heading).collect();
        let bodies: Vec<&str> = document.passages.iter().map(|p| &*p.body).collect();
        sqlx::query(
            "INSERT INTO team_knowledge.passages (team_id, source_id, path, n, heading, body, words) \
             SELECT $1, $2, $3, n, heading, body, \
                    setweight(to_tsvector('english', $4 || ' ' || heading), 'A') \
                    || setweight(to_tsvector('english', body), 'D') \
               FROM unnest($5::text[], $6::text[]) WITH ORDINALITY AS p (heading, body, n)",
        )
        .bind(team)
        .bind(id)
        .bind(path)
        .bind(&document.title)
        .bind(headings)
        .bind(bodies)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await
}

pub(crate) struct Found {
    pub source: KnowledgeSourceId,
    pub path: String,
    pub hit: KnowledgeHit,
}

/// The passages that hold the question's words, the rarer words first. A deprecated page and a source
/// that refuses the server are not answered.
pub(crate) async fn search(
    pool: &PgPool,
    team: TeamId,
    team_name: &str,
    sources: &[KnowledgeSourceId],
    question: &str,
    limit: u8,
) -> Result<Vec<Found>, sqlx::Error> {
    let ids: Vec<Uuid> = sources.iter().map(|s| s.0).collect();
    let rows = sqlx::query(
        "WITH words AS ( \
             SELECT plainto_tsquery('simple', word) AS q \
               FROM unnest(tsvector_to_array(to_tsvector('english', $3))) AS word LIMIT $5), \
         total AS (SELECT count(*)::float8 AS n FROM team_knowledge.passages \
                    WHERE team_id = $1 AND source_id = ANY($2)), \
         weighed AS ( \
             SELECT q, ln(1 + total.n / greatest(1, (SELECT count(*) FROM team_knowledge.passages p \
                        WHERE p.team_id = $1 AND p.source_id = ANY($2) AND p.words @@ q))) AS weight \
               FROM words, total), \
         best AS ( \
             SELECT p.source_id, p.path, p.n, sum(w.weight * ts_rank(p.words, w.q, 1)) AS score \
               FROM weighed w JOIN team_knowledge.passages p ON p.words @@ w.q \
               JOIN team_knowledge.documents d USING (team_id, source_id, path) \
              WHERE p.team_id = $1 AND p.source_id = ANY($2) AND d.status <> 'deprecated' \
              GROUP BY p.source_id, p.path, p.n \
              ORDER BY score DESC, p.source_id, p.path, p.n LIMIT $4) \
         SELECT b.source_id, b.path, p.heading, p.body, d.version, d.title, d.kind, d.tier, d.status, \
                d.stale_after, s.source_key, s.last_head, s.last_read_at, s.spec->>'kind' AS system \
           FROM best b JOIN team_knowledge.passages p \
             ON p.team_id = $1 AND p.source_id = b.source_id AND p.path = b.path AND p.n = b.n \
           JOIN team_knowledge.documents d \
             ON d.team_id = $1 AND d.source_id = b.source_id AND d.path = b.path \
           JOIN team_knowledge.sources s ON s.team_id = $1 AND s.id = b.source_id \
          WHERE s.state <> 'refused' \
          ORDER BY b.score DESC, b.source_id, b.path, b.n",
    )
    .bind(team.0)
    .bind(ids)
    .bind(question)
    .bind(i64::from(limit))
    .bind(WORDS)
    .fetch_all(pool)
    .await?;
    let now = Utc::now();
    Ok(rows
        .iter()
        .filter_map(|row| {
            let kind: KnowledgeHitKind = value(row.get("kind"))?;
            let heading: String = row.get("heading");
            let version: String = row.get("version");
            let head: Option<String> = row.get("last_head");
            let git = row.get::<String, _>("system") == "git";
            let path: String = row.get("path");
            Some(Found {
                source: KnowledgeSourceId(row.get("source_id")),
                path: path.clone(),
                hit: KnowledgeHit {
                    statement: row.get("body"),
                    agent: team_name.chars().take(80).collect(),
                    repository: row.get("source_key"),
                    path,
                    // A file's own id until the first read is finished and the commit is known.
                    commit: if git {
                        head.unwrap_or(version)
                    } else {
                        version
                    },
                    section: (!heading.is_empty()).then_some(heading),
                    page_title: (kind == KnowledgeHitKind::Page).then(|| row.get("title")),
                    kind,
                    tier: row
                        .get::<Option<String>, _>("tier")
                        .and_then(value::<PageTier>),
                    status: value(row.get("status"))?,
                    may_be_out_of_date: row
                        .get::<Option<DateTime<Utc>>, _>("stale_after")
                        .is_some_and(|after| after < now),
                    as_of: Timestamp(
                        row.get::<Option<DateTime<Utc>>, _>("last_read_at")
                            .unwrap_or(now),
                    ),
                    answer_id: None,
                    shared_identity: None,
                    things: Vec::new(),
                    person_checked: false,
                },
            })
        })
        .collect())
}

/// How many passages of each source hold a word of the question, most first.
pub(crate) async fn in_scope(
    pool: &PgPool,
    team: TeamId,
    question: &str,
    most: usize,
) -> Result<Vec<KnowledgeSourceId>, sqlx::Error> {
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "WITH words AS ( \
             SELECT plainto_tsquery('simple', word) AS q \
               FROM unnest(tsvector_to_array(to_tsvector('english', $2))) AS word LIMIT $4) \
         SELECT p.source_id FROM words JOIN team_knowledge.passages p ON p.words @@ words.q \
          WHERE p.team_id = $1 GROUP BY p.source_id ORDER BY count(*) DESC, p.source_id LIMIT $3",
    )
    .bind(team.0)
    .bind(question)
    .bind(i64::try_from(most).unwrap_or(i64::MAX))
    .bind(WORDS)
    .fetch_all(pool)
    .await?;
    Ok(ids.into_iter().map(KnowledgeSourceId).collect())
}

pub(crate) async fn team_name(pool: &PgPool, team: TeamId) -> Result<String, sqlx::Error> {
    let name: Option<String> =
        sqlx::query_scalar("SELECT name FROM team_core.teams WHERE team_id = $1")
            .bind(team.0)
            .fetch_optional(pool)
            .await?;
    Ok(name.unwrap_or_default())
}
