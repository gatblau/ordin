//! The Register Runtime (RegisterRuntime.md): the shared tier of the architecture register, one of the
//! team server's functions (ADR-151). It keeps each team's elements, relations and field declarations
//! in PostgreSQL, applies a change set only when every item's base revision is the shared one, and
//! answers the reads and the reports of the local tier over the shared items.
//!
//! The rules, the filter fields and the reports are those of `ordin_types::domain::register`, which the
//! desktop's Register Service uses too. The crate owns the error prefix `RRT_`.
#![forbid(unsafe_code)]

mod error;
mod policy;
mod read;

use std::sync::Arc;

use chrono::{DateTime, Utc};
use ordin_journal::{MigrationStep, ModuleMigrations};
use ordin_service_api::CallOrigin;
use ordin_team_server::{ConflictPolicy, TeamServer};
use ordin_types::domain::register::rules::declaration_id;
use ordin_types::domain::register::wire::{SharedChangeSet, SharedItem, SharedPullPage};
use ordin_types::domain::register::{
    RegisterChange, SharedRevision, TeamChange, TeamChangeSet, TeamFunction, TeamRevision, TeamRole,
};
use ordin_types::id::TeamChangeSetId;
use ordin_types::{RegisterItemId, TeamId, TeamItemId};
use serde_json::Value;
use sqlx::{PgPool, Row};
use tracing::Instrument as _;

pub use error::{RegisterRuntimeError, ALL_CODES};

/// The module's name in the migration registry.
pub const MODULE: &str = "register_runtime";
/// Items of one page of `pull`.
pub const PULL_PAGE: usize = 500;
/// The most bytes of item bodies in one page of `pull`, so that a page stays under the reply limit.
const PULL_PAGE_BYTES: i64 = 8 * 1024 * 1024;

/// The same for a page of `pull_planning`.
const PLANNING_PAGE_BYTES: i64 = 4 * 1024 * 1024;

const MIGRATIONS: &[MigrationStep] = &[
    (
        1,
        "create the shared register",
        include_str!("sql/postgres_v1.sql"),
    ),
    (
        2,
        "add targets and patterns",
        include_str!("sql/postgres_v2.sql"),
    ),
    (3, "add principles", include_str!("sql/postgres_v3.sql")),
];

/// The shared tier of the register.
#[derive(Clone)]
pub struct RegisterRuntime {
    pool: PgPool,
    team: Arc<TeamServer>,
}

impl RegisterRuntime {
    /// Module `register_runtime`, PostgreSQL only.
    pub fn migrations() -> ModuleMigrations {
        ModuleMigrations {
            module: MODULE,
            sqlite: &[],
            postgres: MIGRATIONS,
        }
    }

    pub fn new(pool: PgPool, team: Arc<TeamServer>) -> RegisterRuntime {
        RegisterRuntime { pool, team }
    }

    /// The conflict policy the program registers with the Team Server; it holds no Team Server.
    // spec: ordin-desktop/components/RegisterRuntime#ConflictPolicy
    pub fn policy(&self) -> Arc<dyn ConflictPolicy> {
        Arc::new(policy::RefuseOnStaleBase)
    }

    /// `register_shared.publish`: the change set applies whole at one revision, or not at all.
    // spec: ordin-desktop/components/RegisterRuntime#register_shared.publish
    pub async fn publish(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        change_set: SharedChangeSet,
    ) -> Result<SharedRevision, RegisterRuntimeError> {
        // The message is checked at the Service API and not kept.
        // spec: ordin-desktop/components/RegisterRuntime#RRT-WR-1
        let changes = change_set
            .changes
            .into_iter()
            .map(team_change)
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| RegisterRuntimeError::of(error::INPUT_INVALID))?;
        let (revision, _) = self
            .team
            .apply_change_set(
                team,
                origin,
                TeamChangeSet {
                    id: TeamChangeSetId(change_set.id.0),
                    function: TeamFunction::Register,
                    workspace_id: None,
                    author: change_set.author,
                    agent: change_set.agent,
                    changes,
                },
            )
            .await?;
        Ok(SharedRevision(revision.0))
    }

    /// `register_shared.pull`: every item changed after `since`, deleted ones included, 500 a page.
    // spec: ordin-desktop/components/RegisterRuntime#register_shared.pull
    pub async fn pull(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        since: SharedRevision,
        cursor: Option<&str>,
    ) -> Result<SharedPullPage, RegisterRuntimeError> {
        self.team.authorise(team, origin, TeamRole::Reader).await?;
        self.team.require_function(TeamFunction::Register).await?;
        let (after_revision, after_id) = page_start(since, cursor)?;
        let mut tx = read::snapshot(&self.pool).await?;
        let revision = read::revision(&mut tx, team).await?;
        let rows = sqlx::query(
            "WITH found AS ( \
               SELECT id, item_kind, body, revision, deleted FROM register_runtime.items \
               WHERE team_id = $1 AND (revision, id) > ($2, $3) ORDER BY revision, id LIMIT $4 \
             ), measured AS ( \
               SELECT *, row_number() OVER page AS place, count(*) OVER () AS found_rows, \
                 sum(octet_length(body::text)) OVER page AS body_bytes \
               FROM found WINDOW page AS (ORDER BY revision, id) \
             ) SELECT * FROM measured WHERE place = 1 OR (place < $4 AND body_bytes <= $5) \
             ORDER BY revision, id",
        )
        .bind(team.0)
        .bind(after_revision)
        .bind(after_id)
        .bind(PULL_PAGE as i64 + 1)
        .bind(PULL_PAGE_BYTES)
        .fetch_all(&mut *tx)
        .await?;
        let (items, next) = page_of(&rows)?;
        tracing::info!(target: "ordin::register_runtime", team_id = %team, revision = revision.0, items = items.len(), "register_runtime.pull");
        Ok(SharedPullPage {
            items,
            revision,
            next,
        })
    }

    /// `register_shared.pull_planning`: the planning records changed after `since` and up to `until`,
    /// deleted ones included. `pull` never returns one, so an older desktop still pulls the rest.
    // spec: ordin-desktop/components/RegisterRuntime#RRT-TP-4
    // spec: ordin-desktop/components/RegisterRuntime#RRT-TP-5
    pub async fn pull_planning(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        since: SharedRevision,
        until: SharedRevision,
        cursor: Option<&str>,
    ) -> Result<SharedPullPage, RegisterRuntimeError> {
        let span = tracing::info_span!("register_runtime.pull_planning", team_id = %team);
        async {
            self.team.authorise(team, origin, TeamRole::Reader).await?;
            self.team.require_function(TeamFunction::Register).await?;
            let (after_revision, after_id) = page_start(since, cursor)?;
            let mut tx = read::snapshot(&self.pool).await?;
            let revision = read::revision(&mut tx, team).await?;
            let rows = sqlx::query(
                "WITH found AS ( \
                   SELECT id, 'planning' AS item_kind, body, revision, deleted FROM register_runtime.planning \
                   WHERE team_id = $1 AND (revision, id) > ($2, $3) AND revision <= $6 ORDER BY revision, id LIMIT $4 \
                 ), measured AS ( \
                   SELECT *, row_number() OVER page AS place, count(*) OVER () AS found_rows, \
                     sum(octet_length(body::text)) OVER page AS body_bytes \
                   FROM found WINDOW page AS (ORDER BY revision, id) \
                 ) SELECT * FROM measured WHERE place = 1 OR (place < $4 AND body_bytes <= $5) \
                 ORDER BY revision, id",
            )
            .bind(team.0)
            .bind(after_revision)
            .bind(after_id)
            .bind(PULL_PAGE as i64 + 1)
            .bind(PLANNING_PAGE_BYTES)
            .bind(until.0)
            .fetch_all(&mut *tx)
            .await?;
            let (items, next) = page_of(&rows)?;
            tracing::info!(target: "ordin::register_runtime", revision = revision.0, planning_items = items.len(), "register_runtime.pull_planning");
            Ok(SharedPullPage {
                items,
                revision,
                next,
            })
        }
        .instrument(span)
        .await
    }
}

/// Where a page of a pull starts: after the cursor's item, or after every item of `since`.
fn page_start(
    since: SharedRevision,
    cursor: Option<&str>,
) -> Result<(i64, uuid::Uuid), RegisterRuntimeError> {
    match cursor {
        Some(cursor) => cursor
            .split_once(':')
            .and_then(|(r, id)| Some((r.parse().ok()?, id.parse().ok()?)))
            .ok_or_else(|| RegisterRuntimeError::of(error::INPUT_INVALID)),
        None => Ok((since.0, uuid::Uuid::max())),
    }
}

/// The items of a page and the cursor of the next one, when there is one.
fn page_of(
    rows: &[sqlx::postgres::PgRow],
) -> Result<(Vec<SharedItem>, Option<String>), RegisterRuntimeError> {
    let found = rows.first().map_or(0, |r| r.get::<i64, _>("found_rows"));
    let items = rows.iter().map(shared_item).collect::<Result<_, _>>()?;
    let next = rows.last().filter(|_| found > rows.len() as i64).map(|r| {
        format!(
            "{}:{}",
            r.get::<i64, _>("revision"),
            r.get::<uuid::Uuid, _>("id")
        )
    });
    Ok((items, next))
}

fn shared_item(row: &sqlx::postgres::PgRow) -> Result<SharedItem, RegisterRuntimeError> {
    let revision = SharedRevision(row.get("revision"));
    let id = RegisterItemId(row.get("id"));
    let body: Value = row.get("body");
    let base = Some(revision);
    let change = if row.get("deleted") {
        RegisterChange::Delete { id, base: revision }
    } else {
        match row.get::<String, _>("item_kind").as_str() {
            "element" => RegisterChange::UpsertElement {
                element: serde_json::from_value(body)?,
                base,
            },
            "relation" => RegisterChange::UpsertRelation {
                relation: serde_json::from_value(body)?,
                base,
            },
            "planning" => RegisterChange::UpsertPlanning {
                record: serde_json::from_value(body)?,
                base,
            },
            _ => RegisterChange::DeclareField {
                decl: serde_json::from_value(body)?,
                base,
            },
        }
    };
    Ok(SharedItem { change, revision })
}

/// One register change as a team change (RegisterRuntime.md *Shared Context*); `None` when it names no
/// operation or no item.
fn team_change(change: Value) -> Option<TeamChange> {
    let text = |v: Option<&Value>| v.and_then(Value::as_str).map(str::to_owned);
    let (item_kind, id) = match change.get("op")?.as_str()? {
        "upsert_element" => ("element", text(change.pointer("/element/id"))?),
        "upsert_relation" => ("relation", text(change.pointer("/relation/id"))?),
        // spec: ordin-desktop/components/RegisterRuntime#RRT-TP-1
        "upsert_planning" => ("planning", text(change.pointer("/record/id"))?),
        "delete" => ("delete", text(change.get("id"))?),
        "declare_field" => (
            "field_decl",
            declaration_id(
                &text(change.pointer("/decl/core_type"))?,
                &text(change.pointer("/decl/key"))?,
            )
            .to_string(),
        ),
        _ => return None,
    };
    let base = match change.get("base") {
        None | Some(Value::Null) => None,
        Some(base) => Some(TeamRevision(base.as_i64()?)),
    };
    Some(TeamChange {
        item_id: TeamItemId(RegisterItemId::parse(&id).ok()?.0),
        item_kind: item_kind.to_owned(),
        content: Some(change),
        base,
        file: None,
    })
}

/// The server's clock, read once per applied change set.
fn now() -> DateTime<Utc> {
    Utc::now()
}
