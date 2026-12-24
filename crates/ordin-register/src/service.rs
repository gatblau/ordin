//! The Register Service: the local tier's writes and reads (RegisterService.md *Internal Logic* 1 to
//! 9, 12 and 16).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use ordin_approval::ApprovalService;
use ordin_journal::{Journal, MigrationStep, ModuleMigrations};
use ordin_server_connector::ServerConnector;
use ordin_types::domain::register::{
    check_relation, CoreType, Element, ExtraFieldDecl, LiveRelation, Provenance, Relation,
    RelationEnd, RelationRefusal, SharedRevision, Tier,
};
use ordin_types::time::Timestamp;
use ordin_types::{AgentInstanceId, RegisterItemId, WorkspaceId};
use serde_json::{Map, Value};
use sqlx::SqlitePool;
use tokio_util::sync::CancellationToken;

use sqlx::AssertSqlSafe;

use crate::error::RegisterError;
use crate::model::{
    Choice, ElementDetail, ElementInput, ElementOut, FieldChoice, HistoryAnswer, HistoryVersion,
    RegisterAccess, RegisterStatus, RelationInput, RelationOut,
};
use crate::store::{self, Columns, Event, ItemRow, Stored, Write};
use crate::validate;

const MIGRATIONS: &[MigrationStep] = &[(
    1,
    "create register tables",
    include_str!("sql/sqlite_v1.sql"),
)];
/// `register.draft_retention_days`.
pub(crate) const RETENTION_DAYS: i64 = 400;
/// `register_settings`: the server, the team, the last pulled revision and when.
type SettingsRow = (Option<String>, Option<String>, i64, Option<String>);
const LOG: &str = "ordin::register";

/// The clock every write reads; a test seam replaces it.
pub type Clock = Arc<dyn Fn() -> Timestamp + Send + Sync>;

pub(crate) struct Inner {
    pub pool: SqlitePool,
    pub journal: Journal,
    #[allow(dead_code)] // the agent publish card (Internal Logic 10)
    pub approvals: Arc<ApprovalService>,
    #[allow(dead_code)] // the shared tier (Internal Logic 8, 10 and 11)
    pub connector: Arc<ServerConnector>,
    pub clock: Mutex<Clock>,
    /// One writer at a time, so a transition reads the state it changes.
    pub write: tokio::sync::Mutex<()>,
    /// The declarations, kept for the tool's argument check, which must not block.
    pub decls: Mutex<Vec<ExtraFieldDecl>>,
}

/// The person's local architecture register.
#[derive(Clone)]
pub struct RegisterService {
    pub(crate) inner: Arc<Inner>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

pub(crate) fn tier_local(tier: Tier) -> Result<(), RegisterError> {
    // Until a team is connected (`connect_team`) the shared tier has no source.
    match tier {
        Tier::Local => Ok(()),
        Tier::Shared => Err(RegisterError::NotConnected),
    }
}

impl RegisterService {
    /// Module `register`, SQLite only.
    // spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-1
    pub fn migrations() -> ModuleMigrations {
        ModuleMigrations {
            module: "register",
            sqlite: MIGRATIONS,
            postgres: &[],
        }
    }

    pub fn new(
        journal: Journal,
        approvals: Arc<ApprovalService>,
        connector: Arc<ServerConnector>,
    ) -> Result<RegisterService, RegisterError> {
        let pool = journal
            .datastore()
            .sqlite()
            .ok_or(RegisterError::Store)?
            .clone();
        Ok(RegisterService {
            inner: Arc::new(Inner {
                pool,
                journal,
                approvals,
                connector,
                clock: Mutex::new(Arc::new(Timestamp::now)),
                write: tokio::sync::Mutex::new(()),
                decls: Mutex::new(Vec::new()),
            }),
        })
    }

    /// Test seam: the clock every write and "today" reads.
    #[doc(hidden)]
    pub fn set_clock(&self, clock: Clock) {
        *lock(&self.inner.clock) = clock;
    }

    pub(crate) fn now(&self) -> Timestamp {
        let clock = lock(&self.inner.clock).clone();
        clock()
    }

    pub(crate) fn today(&self) -> chrono::NaiveDate {
        self.now().0.date_naive()
    }

    /// Internal Logic 1: reads the declarations, logs the counts and runs retention daily until
    /// `cancel`.
    pub async fn start(&self, cancel: CancellationToken) -> Result<(), RegisterError> {
        self.refresh_decls().await?;
        let (elements, relations, changes): (i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM register_items WHERE item_kind = 'element' AND state != 'removed'), \
             (SELECT count(*) FROM register_items WHERE item_kind = 'relation' AND state != 'removed'), \
             (SELECT count(*) FROM register_items WHERE state IN ('new','edited','deleted'))",
        )
        .fetch_one(&self.inner.pool)
        .await?;
        tracing::info!(target: LOG, elements, relations, changes, "register_started");
        let service = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = cancel.cancelled() => break,
                    _ = tokio::time::sleep(Duration::from_secs(86_400)) => {
                        if let Err(error) = service.prune().await {
                            tracing::warn!(target: LOG, code = error.code(), "register.prune_failed");
                        }
                    }
                }
            }
        });
        Ok(())
    }

    pub(crate) async fn refresh_decls(&self) -> Result<(), RegisterError> {
        let decls = self.declarations().await?;
        *lock(&self.inner.decls) = decls;
        Ok(())
    }

    pub(crate) fn cached_decls(&self) -> Vec<ExtraFieldDecl> {
        lock(&self.inner.decls).clone()
    }

    async fn event(&self, kind: &str, data: Value) {
        if let Err(error) = self.inner.journal.append_event(kind, data).await {
            tracing::warn!(target: LOG, kind, error = %error, "register.event_failed");
        }
    }

    // ---- reads ----

    pub(crate) fn element_out(
        &self,
        row: &ItemRow,
        links: Vec<ordin_types::domain::register::ExternalLink>,
    ) -> Result<ElementOut, RegisterError> {
        let mut element: Element = serde_json::from_str(&row.body)?;
        element.provenance = row.provenance();
        element.external_links = links;
        Ok(ElementOut {
            element,
            meta: row.meta(),
            tier: Tier::Local,
            revision: None,
        })
    }

    pub(crate) fn relation_out(&self, row: &ItemRow) -> Result<RelationOut, RegisterError> {
        let mut relation: Relation = serde_json::from_str(&row.body)?;
        relation.provenance = row.provenance();
        Ok(RelationOut {
            relation,
            meta: row.meta(),
            tier: Tier::Local,
            revision: None,
        })
    }

    pub(crate) async fn links(
        &self,
        id: RegisterItemId,
    ) -> Result<Vec<ordin_types::domain::register::ExternalLink>, RegisterError> {
        let rows: Vec<(String, String, String, Option<String>, String)> = sqlx::query_as(
            "SELECT connector, scope, external_id, external_revision, exchanged_at FROM register_links WHERE item_id = ? ORDER BY connector, scope",
        )
        .bind(id.to_string())
        .fetch_all(&self.inner.pool)
        .await?;
        rows.into_iter()
            .map(
                |(connector, scope, external_id, external_revision, exchanged_at)| {
                    Ok(ordin_types::domain::register::ExternalLink {
                        connector: ordin_types::domain::register::ConnectorName::try_from(
                            connector,
                        )
                        .map_err(|_| RegisterError::Store)?,
                        scope,
                        external_id,
                        external_revision,
                        exchanged_at: serde_json::from_value(Value::String(exchanged_at))?,
                    })
                },
            )
            .collect()
    }

    async fn live_row(&self, id: RegisterItemId) -> Result<ItemRow, RegisterError> {
        let mut conn = self.inner.pool.acquire().await?;
        match store::load(&mut conn, id).await? {
            Some(row) if row.state != Stored::Removed => Ok(row),
            _ => Err(RegisterError::NotFound),
        }
    }

    pub async fn get(
        &self,
        tier: Tier,
        id: RegisterItemId,
    ) -> Result<ElementDetail, RegisterError> {
        tier_local(tier)?;
        let row = self.live_row(id).await?;
        if row.item_kind != "element" {
            return Err(RegisterError::NotFound);
        }
        let element = self.element_out(&row, self.links(id).await?)?;
        let relations = store::load_many(
            &self.inner.pool,
            "item_kind = 'relation' AND state NOT IN ('deleted','removed') AND (rel_from = ? OR rel_to = ?) ORDER BY id",
            &[id.to_string(), id.to_string()],
        )
        .await?;
        let relations = relations
            .iter()
            .map(|r| self.relation_out(r))
            .collect::<Result<_, _>>()?;
        Ok(ElementDetail { element, relations })
    }

    /// Internal Logic 9: the versions whose recorded interval overlaps `from` to `to`.
    pub async fn history(
        &self,
        tier: Tier,
        id: RegisterItemId,
        from: Option<chrono::NaiveDate>,
        to: Option<chrono::NaiveDate>,
    ) -> Result<HistoryAnswer, RegisterError> {
        tier_local(tier)?;
        self.live_row(id).await?;
        let lower =
            from.map(|d| Timestamp(d.and_hms_opt(0, 0, 0).unwrap_or_default().and_utc()).to_wire());
        let upper = to.map(|d| Timestamp(crate::model::end_of(d)).to_wire());
        let rows: Vec<(i64, String, String, Option<String>)> = sqlx::query_as(
            "SELECT version, body, recorded_at, recorded_to FROM register_versions WHERE item_id = ? \
             AND (?2 IS NULL OR recorded_to IS NULL OR recorded_to > ?2) AND (?3 IS NULL OR recorded_at <= ?3) ORDER BY recorded_at, version",
        )
        .bind(id.to_string())
        .bind(lower)
        .bind(upper)
        .fetch_all(&self.inner.pool)
        .await?;
        let versions = rows
            .into_iter()
            .map(|(version, body, at, to)| {
                Ok(HistoryVersion {
                    version: u32::try_from(version).unwrap_or(u32::MAX),
                    body: serde_json::from_str(&body)?,
                    recorded_at: serde_json::from_value(Value::String(at))?,
                    recorded_to: to
                        .map(|t| serde_json::from_value(Value::String(t)))
                        .transpose()?,
                })
            })
            .collect::<Result<_, RegisterError>>()?;
        Ok(HistoryAnswer { tier, id, versions })
    }

    pub async fn status(&self) -> Result<RegisterStatus, RegisterError> {
        let (changes, conflicts): (i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM register_items WHERE state IN ('new','edited','deleted')), \
             (SELECT count(*) FROM register_items WHERE state = 'conflicting')",
        )
        .fetch_one(&self.inner.pool)
        .await?;
        let settings: Option<SettingsRow> =
            sqlx::query_as("SELECT backend_id, team_id, last_pull_revision, last_pull_at FROM register_settings WHERE id = 1")
                .fetch_optional(&self.inner.pool)
                .await?;
        let (team, shared_revision, last_pull) = match settings {
            Some((Some(backend), Some(team), revision, at)) => (
                ordin_types::TeamId::parse(&team)
                    .ok()
                    .map(|team| (backend, team)),
                (revision >= 1).then_some(SharedRevision(revision)),
                at.map(|a| serde_json::from_value(Value::String(a)))
                    .transpose()?,
            ),
            _ => (None, None, None),
        };
        Ok(RegisterStatus {
            changes: u32::try_from(changes).unwrap_or(u32::MAX),
            conflicts: u32::try_from(conflicts).unwrap_or(u32::MAX),
            team,
            shared_revision,
            last_pull,
        })
    }

    pub async fn declarations(&self) -> Result<Vec<ExtraFieldDecl>, RegisterError> {
        let rows = store::load_many(
            &self.inner.pool,
            "item_kind = 'field_decl' AND state NOT IN ('deleted','removed') ORDER BY id",
            &[],
        )
        .await?;
        rows.iter()
            .map(|r| serde_json::from_str(&r.body).map_err(RegisterError::from))
            .collect()
    }

    // ---- local draft writes ----

    /// Internal Logic 5.
    // spec: ordin-desktop/components/RegisterService#RGS_UNKNOWN_FIELD
    pub async fn upsert_element(
        &self,
        e: ElementInput,
        base: Option<u32>,
        by: Provenance,
    ) -> Result<ElementOut, RegisterError> {
        let _writer = self.inner.write.lock().await;
        let decls = self.declarations().await?;
        let mut tx = self.inner.pool.begin().await?;
        let previous = match e.id {
            Some(id) => store::load(&mut tx, id)
                .await?
                .filter(|row| row.state != Stored::Removed),
            None => None,
        };
        if let Some(row) = &previous {
            if row.item_kind != "element" {
                return Err(RegisterError::NotFound);
            }
        }
        if let (Some(base), Some(row)) = (base, &previous) {
            if i64::from(base) != row.version {
                return Err(RegisterError::VersionStale);
            }
        }
        let id = e.id.unwrap_or_default();
        let element = validate::element(id, &e.fields, &decls, by.clone())?;
        if let Some(row) = &previous {
            if row.core_type.as_deref() != Some(element.core_type.as_str()) {
                return Err(RegisterError::not_for_type("core_type"));
            }
        }
        self.check_parent(&mut tx, &element).await?;
        let state = store::transition(
            previous.as_ref().map(|r| r.state),
            if previous.is_some() {
                Event::LocalEdit
            } else {
                Event::LocalCreate
            },
        )?;
        let row = self
            .write_element(
                &mut tx,
                previous.as_ref(),
                &element,
                state,
                previous.as_ref().and_then(|r| r.base_revision),
                &by,
            )
            .await?;
        tx.commit().await?;
        tracing::info!(
            register.action = "upsert",
            register.tier = "local",
            register.items = 1,
            "register.written"
        );
        self.event(
            "register_changed",
            serde_json::json!({ "id": id, "state": state.as_str() }),
        )
        .await;
        self.element_out(&row, self.links(id).await?)
    }

    pub(crate) async fn write_element(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        previous: Option<&ItemRow>,
        element: &Element,
        state: Stored,
        base_revision: Option<i64>,
        by: &Provenance,
    ) -> Result<ItemRow, RegisterError> {
        let mut stored = element.clone();
        stored.external_links = Vec::new();
        stored.provenance = by.clone();
        let body = serde_json::to_string(&stored)?;
        let provenance = by.stored();
        let version = store::write(
            tx,
            previous,
            Write {
                id: element.id,
                item_kind: "element",
                columns: columns(element),
                body: &body,
                state,
                base_revision,
                provenance: &provenance,
            },
            self.now(),
        )
        .await?;
        Ok(ItemRow {
            id: element.id,
            item_kind: "element".into(),
            core_type: Some(element.core_type.as_str().into()),
            rel_kind: None,
            rel_from: None,
            rel_to: None,
            body,
            state,
            base_revision,
            version,
            provenance,
        })
    }

    async fn check_parent(
        &self,
        conn: &mut sqlx::SqliteConnection,
        element: &Element,
    ) -> Result<(), RegisterError> {
        let Some(parent) = element.parent else {
            return Ok(());
        };
        if !validate::may_have_parent(element.core_type) {
            return Err(RegisterError::ParentNotAllowed);
        }
        let mut at = parent;
        for _ in 0..10_000 {
            if at == element.id {
                return Err(RegisterError::ParentLoop);
            }
            let row = store::load(conn, at)
                .await?
                .filter(|r| r.state.live() && r.item_kind == "element");
            let Some(row) = row else {
                return Err(if at == parent {
                    RegisterError::ParentNotAllowed
                } else {
                    RegisterError::Store
                });
            };
            if row.core_type.as_deref() != Some(element.core_type.as_str()) {
                return Err(RegisterError::ParentNotAllowed);
            }
            let body: Element = serde_json::from_str(&row.body)?;
            match body.parent {
                Some(next) => at = next,
                None => return Ok(()),
            }
        }
        Err(RegisterError::ParentLoop)
    }

    /// Internal Logic 6.
    // spec: ordin-desktop/components/RegisterService#RGS_RELATION_NOT_ALLOWED
    pub async fn upsert_relation(
        &self,
        r: RelationInput,
        base: Option<u32>,
        by: Provenance,
    ) -> Result<RelationOut, RegisterError> {
        let _writer = self.inner.write.lock().await;
        let mut tx = self.inner.pool.begin().await?;
        let previous = match r.id {
            Some(id) => store::load(&mut tx, id)
                .await?
                .filter(|row| row.state != Stored::Removed),
            None => None,
        };
        if let Some(row) = &previous {
            if row.item_kind != "relation" {
                return Err(RegisterError::NotFound);
            }
        }
        if let (Some(base), Some(row)) = (base, &previous) {
            if i64::from(base) != row.version {
                return Err(RegisterError::VersionStale);
            }
        }
        let id = r.id.unwrap_or_default();
        let relation = validate::relation(id, &r.fields, by.clone())?;
        self.check_relation_ends(&mut tx, &relation).await?;
        let state = store::transition(
            previous.as_ref().map(|r| r.state),
            if previous.is_some() {
                Event::LocalEdit
            } else {
                Event::LocalCreate
            },
        )?;
        let row = self
            .write_relation(
                &mut tx,
                previous.as_ref(),
                &relation,
                state,
                previous.as_ref().and_then(|r| r.base_revision),
                &by,
            )
            .await?;
        tx.commit().await?;
        self.event(
            "register_changed",
            serde_json::json!({ "id": id, "state": state.as_str() }),
        )
        .await;
        self.relation_out(&row)
    }

    pub(crate) async fn check_relation_ends(
        &self,
        conn: &mut sqlx::SqliteConnection,
        relation: &Relation,
    ) -> Result<(), RegisterError> {
        let mut types = Vec::with_capacity(2);
        for end in [relation.from, relation.to] {
            let row = store::load(conn, end).await?.filter(|r| r.state.live());
            let Some(row) = row else {
                return Err(RegisterError::NotFound);
            };
            if row.item_kind != "element" {
                return Err(RegisterError::RelationNotAllowed);
            }
            let core_type: CoreType =
                serde_json::from_value(Value::String(row.core_type.unwrap_or_default()))
                    .map_err(|_| RegisterError::Store)?;
            types.push(core_type);
        }
        let live = store::load_many(
            &mut *conn,
            "item_kind = 'relation' AND state NOT IN ('deleted','removed') AND rel_kind = ? AND rel_from = ? AND id != ?",
            &[relation.kind.0.clone(), relation.from.to_string(), relation.id.to_string()],
        )
        .await?;
        let live: Vec<(String, String)> = live
            .into_iter()
            .map(|row| {
                (
                    row.rel_from.unwrap_or_default(),
                    row.rel_to.unwrap_or_default(),
                )
            })
            .collect();
        let from = relation.from.to_string();
        let to = relation.to.to_string();
        check_relation(
            &relation.kind.0,
            RelationEnd {
                id: from.as_str(),
                core_type: types[0],
            },
            RelationEnd {
                id: to.as_str(),
                core_type: types[1],
            },
            live.iter().map(|(f, t)| LiveRelation {
                kind: relation.kind.0.as_str(),
                from: f.as_str(),
                to: t.as_str(),
            }),
        )
        .map_err(|refusal| match refusal {
            RelationRefusal::NotAllowed => RegisterError::RelationNotAllowed,
            RelationRefusal::Cardinality => RegisterError::RelationCardinality,
        })
    }

    pub(crate) async fn write_relation(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        previous: Option<&ItemRow>,
        relation: &Relation,
        state: Stored,
        base_revision: Option<i64>,
        by: &Provenance,
    ) -> Result<ItemRow, RegisterError> {
        let mut stored = relation.clone();
        stored.provenance = by.clone();
        let body = serde_json::to_string(&stored)?;
        let provenance = by.stored();
        let columns = Columns {
            rel_kind: Some(relation.kind.0.clone()),
            rel_from: Some(relation.from.to_string()),
            rel_to: Some(relation.to.to_string()),
            ..Columns::default()
        };
        let version = store::write(
            tx,
            previous,
            Write {
                id: relation.id,
                item_kind: "relation",
                columns: columns.clone(),
                body: &body,
                state,
                base_revision,
                provenance: &provenance,
            },
            self.now(),
        )
        .await?;
        Ok(ItemRow {
            id: relation.id,
            item_kind: "relation".into(),
            core_type: None,
            rel_kind: columns.rel_kind,
            rel_from: columns.rel_from,
            rel_to: columns.rel_to,
            body,
            state,
            base_revision,
            version,
            provenance,
        })
    }

    /// Internal Logic 7.
    pub async fn delete(&self, id: RegisterItemId) -> Result<(), RegisterError> {
        let _writer = self.inner.write.lock().await;
        let mut tx = self.inner.pool.begin().await?;
        let state = self.delete_in(&mut tx, id).await?;
        tx.commit().await?;
        self.event(
            "register_changed",
            serde_json::json!({ "id": id, "state": state.as_str() }),
        )
        .await;
        Ok(())
    }

    pub(crate) async fn delete_in(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        id: RegisterItemId,
    ) -> Result<Stored, RegisterError> {
        let row = store::load(tx, id)
            .await?
            .filter(|r| r.state != Stored::Removed)
            .ok_or(RegisterError::NotFound)?;
        let state = store::transition(Some(row.state), Event::LocalDelete)?;
        let now = self.now();
        store::set_state(tx, id, state, now).await?;
        if row.item_kind == "element" {
            let touching = store::load_many(
                &mut **tx,
                "item_kind = 'relation' AND state IN ('new','clean','edited') AND (rel_from = ? OR rel_to = ?)",
                &[id.to_string(), id.to_string()],
            )
            .await?;
            for relation in touching {
                let to = store::transition(Some(relation.state), Event::LocalDelete)?;
                store::set_state(tx, relation.id, to, now).await?;
            }
        }
        Ok(state)
    }

    /// Declares (or redeclares) one extra field; a field declaration is a register item.
    pub async fn declare_field(&self, decl: ExtraFieldDecl) -> Result<(), RegisterError> {
        validate::declaration(&decl)?;
        let _writer = self.inner.write.lock().await;
        let mut tx = self.inner.pool.begin().await?;
        let existing = store::load_many(
            &mut *tx,
            "item_kind = 'field_decl' AND state != 'removed' AND json_extract(body, '$.core_type') = ? AND json_extract(body, '$.key') = ?",
            &[decl.core_type.as_str().to_owned(), decl.key.0.clone()],
        )
        .await?;
        let previous = existing.into_iter().next();
        let id = previous.as_ref().map_or_else(RegisterItemId::new, |r| r.id);
        let state = store::transition(
            previous.as_ref().map(|r| r.state),
            if previous.is_some() {
                Event::LocalEdit
            } else {
                Event::LocalCreate
            },
        )?;
        let body = serde_json::to_string(&decl)?;
        store::write(
            &mut tx,
            previous.as_ref(),
            Write {
                id,
                item_kind: "field_decl",
                columns: Columns::default(),
                body: &body,
                state,
                base_revision: previous.as_ref().and_then(|r| r.base_revision),
                provenance: "local",
            },
            self.now(),
        )
        .await?;
        tx.commit().await?;
        drop(_writer);
        self.refresh_decls().await?;
        self.event(
            "register_changed",
            serde_json::json!({ "id": id, "state": state.as_str() }),
        )
        .await;
        Ok(())
    }

    /// Internal Logic 12.
    pub async fn resolve(
        &self,
        id: RegisterItemId,
        choices: Vec<FieldChoice>,
    ) -> Result<ElementOut, RegisterError> {
        let _writer = self.inner.write.lock().await;
        let decls = self.declarations().await?;
        let mut tx = self.inner.pool.begin().await?;
        let row = store::load(&mut tx, id)
            .await?
            .filter(|r| r.state != Stored::Removed)
            .ok_or(RegisterError::NotFound)?;
        if row.item_kind != "element" {
            return Err(RegisterError::NotFound);
        }
        let state = store::transition(Some(row.state), Event::Resolve)?;
        let conflict: Option<(String, Option<i64>)> = sqlx::query_as(
            "SELECT theirs, theirs_revision FROM register_conflicts WHERE item_id = ?",
        )
        .bind(id.to_string())
        .fetch_optional(&mut *tx)
        .await?;
        let (theirs, theirs_revision) = conflict.ok_or(RegisterError::Store)?;
        let mine: Map<String, Value> = serde_json::from_str(&row.body)?;
        let theirs: Map<String, Value> = serde_json::from_str(&theirs)?;
        let differing = differing_fields(&mine, &theirs);
        if differing
            .iter()
            .any(|field| !choices.iter().any(|c| &c.field == field))
        {
            return Err(RegisterError::ResolveIncomplete);
        }
        let mut merged = mine.clone();
        for choice in &choices {
            let value = match &choice.choice {
                Choice::KeepMine => mine.get(&choice.field).cloned(),
                Choice::TakeTheirs => theirs.get(&choice.field).cloned(),
                Choice::Edit { value } => Some(value.clone()),
            };
            match value {
                Some(value) => merged.insert(choice.field.clone(), value),
                None => merged.remove(&choice.field),
            };
        }
        let element = validate::element(id, &merged, &decls, row.provenance())?;
        self.check_parent(&mut tx, &element).await?;
        let base = theirs_revision.or(row.base_revision);
        let written = self
            .write_element(
                &mut tx,
                Some(&row),
                &element,
                state,
                base,
                &row.provenance(),
            )
            .await?;
        sqlx::query("DELETE FROM register_conflicts WHERE item_id = ?")
            .bind(id.to_string())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        self.event(
            "register_changed",
            serde_json::json!({ "id": id, "state": state.as_str() }),
        )
        .await;
        self.element_out(&written, self.links(id).await?)
    }

    // ---- permissions ----

    /// `register.set_access`: one agent's level in one workspace; `None` removes it.
    pub async fn set_access(
        &self,
        workspace_id: WorkspaceId,
        agent: AgentInstanceId,
        level: Option<RegisterAccess>,
    ) -> Result<(), RegisterError> {
        match level.and_then(RegisterAccess::stored) {
            Some(stored) => {
                sqlx::query(
                    "INSERT INTO register_access (workspace_id, agent_instance_id, level) VALUES (?,?,?) \
                     ON CONFLICT(workspace_id, agent_instance_id) DO UPDATE SET level = excluded.level",
                )
                .bind(workspace_id.to_string())
                .bind(agent.to_string())
                .bind(stored)
                .execute(&self.inner.pool)
                .await?;
            }
            None => {
                sqlx::query(
                    "DELETE FROM register_access WHERE workspace_id = ? AND agent_instance_id = ?",
                )
                .bind(workspace_id.to_string())
                .bind(agent.to_string())
                .execute(&self.inner.pool)
                .await?;
            }
        }
        Ok(())
    }

    pub(crate) async fn access(
        &self,
        workspace_id: WorkspaceId,
        agent: AgentInstanceId,
    ) -> Result<RegisterAccess, RegisterError> {
        let level: Option<(String,)> = sqlx::query_as(
            "SELECT level FROM register_access WHERE workspace_id = ? AND agent_instance_id = ?",
        )
        .bind(workspace_id.to_string())
        .bind(agent.to_string())
        .fetch_optional(&self.inner.pool)
        .await?;
        Ok(level.map_or(RegisterAccess::None, |(l,)| RegisterAccess::from_stored(&l)))
    }

    // ---- retention ----

    /// Internal Logic 16.
    pub async fn prune(&self) -> Result<(), RegisterError> {
        let cutoff = Timestamp(self.now().0 - chrono::Duration::days(RETENTION_DAYS)).to_wire();
        let _writer = self.inner.write.lock().await;
        let mut tx = self.inner.pool.begin().await?;
        sqlx::query(
            "DELETE FROM register_versions WHERE recorded_to IS NOT NULL AND recorded_to < ? AND EXISTS \
             (SELECT 1 FROM register_items i WHERE i.id = register_versions.item_id AND i.state = 'clean' AND i.version > register_versions.version)",
        )
        .bind(&cutoff)
        .execute(&mut *tx)
        .await?;
        let removed: Vec<(String,)> = sqlx::query_as(
            "SELECT id FROM register_items WHERE state = 'removed' AND updated_at < ?",
        )
        .bind(&cutoff)
        .fetch_all(&mut *tx)
        .await?;
        for (id,) in removed {
            for table in [
                "register_versions WHERE item_id",
                "register_links WHERE item_id",
                "register_conflicts WHERE item_id",
                "register_proposed_deletions WHERE item_id",
            ] {
                sqlx::query(AssertSqlSafe(format!("DELETE FROM {table} = ?")))
                    .bind(&id)
                    .execute(&mut *tx)
                    .await?;
            }
            let referenced: (i64,) = sqlx::query_as(
                "SELECT count(*) FROM register_items WHERE rel_from = ?1 OR rel_to = ?1",
            )
            .bind(&id)
            .fetch_one(&mut *tx)
            .await?;
            if referenced.0 == 0 {
                sqlx::query("DELETE FROM register_items WHERE id = ?")
                    .bind(&id)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }
}

/// The top-level fields whose values differ between two bodies (the conflict's fields).
pub(crate) fn differing_fields(
    mine: &Map<String, Value>,
    theirs: &Map<String, Value>,
) -> Vec<String> {
    let mut keys: Vec<&String> = mine.keys().chain(theirs.keys()).collect();
    keys.sort();
    keys.dedup();
    keys.into_iter()
        .filter(|k| !matches!(k.as_str(), "id" | "provenance" | "external_links"))
        .filter(|k| mine.get(*k) != theirs.get(*k))
        .cloned()
        .collect()
}

/// The planning-view columns of an element (DM-RG-1).
pub(crate) fn columns(element: &Element) -> Columns {
    let enum_text = |v: Value| v.as_str().map(str::to_owned);
    Columns {
        core_type: Some(element.core_type.as_str().into()),
        criticality: Some(element.criticality.as_str().into()),
        radar_ring: element.radar_ring.map(|r| r.as_str().into()),
        radar_quadrant: element.radar_quadrant.map(|q| q.as_str().into()),
        maturity_current: element.maturity_current.map(|m| i64::from(m.score())),
        maturity_target: element.maturity_target.map(|m| i64::from(m.score())),
        maturity_assessed_on: element
            .maturity_assessed_on
            .and_then(|d| enum_text(serde_json::to_value(d).ok()?)),
        start_date: element
            .start
            .and_then(|d| enum_text(serde_json::to_value(d).ok()?)),
        end_date: element
            .end
            .and_then(|d| enum_text(serde_json::to_value(d).ok()?)),
        ..Columns::default()
    }
}
