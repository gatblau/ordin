//! Planning records on the local tier: target architectures and reference patterns
//! (RegisterService.md RGS-TP-1 to RGS-TP-14).
//!
//! They are rows of `register_planning`, never of `register_items`, so no read of elements can meet
//! one. The rules both tiers share are `ordin_types::domain::register::planning`; this file adds what
//! only the desktop knows: who is asking, the draft states, and the names kept for items that go.

use std::collections::HashMap;

use ordin_types::domain::register::planning::{
    clashed_by, named_items, names, own_name, principle_fixed, record as read_record, record_names,
    target_fixed, wording_changed, ItemType, MadeBy, PlanningContext, PlanningKind, PlanningRecord,
    PrincipleState, Strength, TargetLine, TargetState,
};
use ordin_types::domain::register::query::page_size;
use ordin_types::domain::register::{
    CoreType, DraftState, ItemMeta, Provenance, RegisterRefusal, SharedRevision, Tier,
};
use ordin_types::paging::{Cursor, Page};
use ordin_types::time::Timestamp;
use ordin_types::{RegisterId, RegisterItemId};
use serde_json::{Map, Value};
use sqlx::{AssertSqlSafe, Sqlite, SqliteConnection, Transaction};

use crate::error::RegisterError;
use crate::model::{
    ClashedBy, ConflictOut, FieldChoice, ListPlanning, PlanningActor, PlanningDetail,
    PlanningInput, PlanningName, PlanningOut, RegisterRead, RegisterReadOf,
};
use crate::registers::Register;
use crate::service::{conflict_fields, merge, overlay};
use crate::shared::is_shared;
use crate::store::{self, Event, Stored};

/// The most characters of the name a line keeps for its item.
pub(crate) const ITEM_NAME_MAX: usize = 500;
/// The most characters of the name an assessment or an exception keeps for its element.
pub(crate) const ELEMENT_NAME_MAX: usize = 200;

/// The fields the service writes: a caller that sends one has it dropped, and in a conflict they are
/// not for the person to choose.
// spec: ordin-desktop/components/RegisterService#RGS-AP-11
pub(crate) const WRITTEN: [&str; 5] = [
    "item_name",
    "agreed_at",
    "made_at",
    "made_by",
    "element_name",
];

/// One row of `register_planning`.
#[derive(Debug, Clone)]
pub(crate) struct PlanningRow {
    pub record: PlanningRecord,
    pub state: Stored,
    pub base_revision: Option<i64>,
    pub version: i64,
}

impl PlanningRow {
    fn out(&self) -> PlanningOut {
        PlanningOut {
            record: self.record.clone(),
            meta: match self.state {
                Stored::Draft(state) => Some(ItemMeta {
                    state,
                    base_revision: self.base_revision.map(SharedRevision),
                    version: u32::try_from(self.version).unwrap_or(u32::MAX),
                }),
                Stored::Removed => None,
            },
            tier: Tier::Local,
            revision: None,
        }
    }
}

type Row = (String, String, Option<i64>, i64);

fn from_row((body, state, base_revision, version): Row) -> Result<PlanningRow, RegisterError> {
    Ok(PlanningRow {
        record: serde_json::from_str(&body)?,
        state: Stored::parse(&state)?,
        base_revision,
        version,
    })
}

/// The rows a condition selects, in the order of their ids.
pub(crate) async fn load_many(
    conn: &mut SqliteConnection,
    register: RegisterId,
    where_sql: &str,
    binds: &[String],
) -> Result<Vec<PlanningRow>, RegisterError> {
    let sql = format!(
        "SELECT body, state, base_revision, version FROM register_planning WHERE register_id = ? AND {where_sql} ORDER BY id"
    );
    let mut query = sqlx::query_as::<_, Row>(AssertSqlSafe(sql)).bind(register.to_string());
    for bind in binds {
        query = query.bind(bind);
    }
    query
        .fetch_all(conn)
        .await?
        .into_iter()
        .map(from_row)
        .collect()
}

pub(crate) async fn load(
    conn: &mut SqliteConnection,
    register: RegisterId,
    id: RegisterItemId,
) -> Result<Option<PlanningRow>, RegisterError> {
    Ok(load_many(conn, register, "id = ?", &[id.to_string()])
        .await?
        .pop())
}

/// Inserts or replaces a record at its next version and closes the previous version's interval, as
/// `store::write` does for elements.
pub(crate) async fn write(
    tx: &mut Transaction<'_, Sqlite>,
    register: RegisterId,
    previous: Option<&PlanningRow>,
    record: &PlanningRecord,
    state: Stored,
    base_revision: Option<i64>,
    now: Timestamp,
) -> Result<PlanningRow, RegisterError> {
    let version = previous.map_or(1, |row| row.version + 1);
    let provenance = record.provenance().stored();
    let (id, at, body) = (
        record.id().to_string(),
        now.to_wire(),
        serde_json::to_string(record)?,
    );
    sqlx::query(
        "INSERT INTO register_planning (register_id, id, record_kind, parent_id, subject_id, body, state, base_revision, version, provenance, updated_at) \
         VALUES (?,?,?,?,?,?,?,?,?,?,?) \
         ON CONFLICT(register_id, id) DO UPDATE SET parent_id = excluded.parent_id, subject_id = excluded.subject_id, body = excluded.body, \
         state = excluded.state, base_revision = excluded.base_revision, version = excluded.version, \
         provenance = excluded.provenance, updated_at = excluded.updated_at",
    )
    .bind(register.to_string())
    .bind(&id)
    .bind(record.kind().as_str())
    .bind(record.parent().map(|p| p.to_string()))
    .bind(record.subject().map(|s| s.to_string()))
    .bind(&body)
    .bind(state.as_str())
    .bind(base_revision)
    .bind(version)
    .bind(provenance)
    .bind(&at)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE register_planning_versions SET recorded_to = ? WHERE register_id = ? AND record_id = ? AND recorded_to IS NULL",
    )
    .bind(&at)
    .bind(register.to_string())
    .bind(&id)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "INSERT INTO register_planning_versions (register_id, record_id, version, body, recorded_at, recorded_to) VALUES (?,?,?,?,?,NULL)",
    )
    .bind(register.to_string())
    .bind(&id)
    .bind(version)
    .bind(&body)
    .bind(&at)
    .execute(&mut **tx)
    .await?;
    Ok(PlanningRow {
        record: record.clone(),
        state,
        base_revision,
        version,
    })
}

/// Sets the state and the shared revision the record is based on (no new version).
pub(crate) async fn settle(
    tx: &mut Transaction<'_, Sqlite>,
    register: RegisterId,
    id: RegisterItemId,
    state: Stored,
    base_revision: Option<i64>,
    now: Timestamp,
) -> Result<(), RegisterError> {
    sqlx::query(
        "UPDATE register_planning SET state = ?, base_revision = ?, updated_at = ? WHERE register_id = ? AND id = ?",
    )
    .bind(state.as_str())
    .bind(base_revision)
    .bind(now.to_wire())
    .bind(register.to_string())
    .bind(id.to_string())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Keeps the other side of a record in conflict; null when it was deleted there.
pub(crate) async fn record_conflict(
    tx: &mut Transaction<'_, Sqlite>,
    register: RegisterId,
    id: RegisterItemId,
    theirs: &Value,
    revision: i64,
) -> Result<(), RegisterError> {
    sqlx::query(
        "INSERT INTO register_planning_conflicts (register_id, record_id, theirs, theirs_revision) VALUES (?,?,?,?) \
         ON CONFLICT(register_id, record_id) DO UPDATE SET theirs = excluded.theirs, theirs_revision = excluded.theirs_revision",
    )
    .bind(register.to_string())
    .bind(id.to_string())
    .bind(theirs.to_string())
    .bind(revision)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub(crate) async fn clear_conflict(
    tx: &mut Transaction<'_, Sqlite>,
    register: RegisterId,
    id: RegisterItemId,
) -> Result<(), RegisterError> {
    sqlx::query("DELETE FROM register_planning_conflicts WHERE register_id = ? AND record_id = ?")
        .bind(register.to_string())
        .bind(id.to_string())
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub(crate) const LIVE: &str = "state NOT IN ('deleted','removed')";

/// The records under one, with the exceptions of its followings and, for a role, the exceptions and the
/// connections that name it.
async fn below(
    conn: &mut SqliteConnection,
    register: RegisterId,
    id: RegisterItemId,
) -> Result<Vec<PlanningRow>, RegisterError> {
    let id = id.to_string();
    load_many(
        conn,
        register,
        &format!(
            "{LIVE} AND (parent_id = ? OR (record_kind = 'pattern_exception' AND \
             (subject_id = ? OR parent_id IN (SELECT id FROM register_planning WHERE register_id = ? AND parent_id = ?))) \
             OR (record_kind = 'pattern_link' AND \
             (json_extract(body, '$.from') = ? OR json_extract(body, '$.to') = ?)))"
        ),
        &[id.clone(), id.clone(), register.to_string(), id.clone(), id.clone(), id],
    )
    .await
}

/// What the register calls each of `ids`: its name, its type and whether it is live. A relation is
/// "from-name kind to-name".
pub(crate) async fn names_of(
    conn: &mut SqliteConnection,
    register: RegisterId,
    ids: &[RegisterItemId],
) -> Result<HashMap<RegisterItemId, (String, ItemType, bool)>, RegisterError> {
    type Named = (
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        String,
    );
    let rows: Vec<Named> = sqlx::query_as(
        "SELECT i.id, i.item_kind, i.core_type, i.rel_kind, json_extract(i.body, '$.name'), \
         json_extract(f.body, '$.name'), json_extract(t.body, '$.name'), i.state \
         FROM register_items i LEFT JOIN register_items f ON f.register_id = i.register_id AND f.id = i.rel_from \
         LEFT JOIN register_items t ON t.register_id = i.register_id AND t.id = i.rel_to \
         WHERE i.register_id = ? AND i.item_kind IN ('element','relation') AND i.id IN (SELECT value FROM json_each(?))",
    )
    .bind(register.to_string())
    .bind(serde_json::to_string(ids)?)
    .fetch_all(conn)
    .await?;
    rows.into_iter()
        .map(|(id, item_kind, core_type, kind, name, from, to, state)| {
            let id = RegisterItemId::parse(&id).map_err(|_| RegisterError::Store)?;
            let live = Stored::parse(&state)?.live();
            Ok(if item_kind == "relation" {
                let name = [from, kind, to].map(Option::unwrap_or_default).join(" ");
                (id, (name, ItemType::Relation, live))
            } else {
                let core_type: CoreType =
                    serde_json::from_value(Value::String(core_type.unwrap_or_default()))?;
                let name = name.unwrap_or_default();
                (id, (name, ItemType::Element(core_type), live))
            })
        })
        .collect()
}

/// The part of the register one record is checked against: the items it names, the records of its kind
/// beside it, and its parent.
async fn context(
    conn: &mut SqliteConnection,
    register: RegisterId,
    record: &PlanningRecord,
) -> Result<(PlanningContext, HashMap<RegisterItemId, String>), RegisterError> {
    let ids: Vec<RegisterItemId> = record.items().into_iter().map(|(_, id)| id).collect();
    let mut items = HashMap::new();
    let mut names = HashMap::new();
    for (id, (name, item, live)) in names_of(conn, register, &ids).await? {
        if live {
            items.insert(id, item);
            names.insert(id, name);
        }
    }
    let around = match record.parent() {
        None => {
            // Those of its kind, and the patterns a principle names.
            let kind = record.kind().as_str().to_owned();
            let wanted: Vec<_> = record.records().into_iter().map(|(_, id)| id).collect();
            load_many(
                conn,
                register,
                &format!("{LIVE} AND (record_kind = ? OR id IN (SELECT value FROM json_each(?)))"),
                &[kind, serde_json::to_string(&wanted)?],
            )
            .await?
        }
        Some(parent) => {
            let mut wanted = vec![parent.to_string()];
            wanted.extend(record.records().into_iter().map(|(_, id)| id.to_string()));
            let wanted = serde_json::to_string(&wanted)?;
            load_many(
                conn,
                register,
                &format!(
                    "{LIVE} AND (id IN (SELECT value FROM json_each(?)) OR (parent_id = ? AND record_kind = ?))"
                ),
                &[wanted, parent.to_string(), record.kind().as_str().to_owned()],
            )
            .await?
        }
    };
    Ok((
        PlanningContext::new(items, around.into_iter().map(|row| row.record)),
        names,
    ))
}

/// What an agent may not write: a target's or a principle's state, confirmed initiatives, a line's done,
/// an exception, and what a person assessed.
// spec: ordin-desktop/components/RegisterService#RGS-TP-6
// spec: ordin-desktop/components/RegisterService#RGS-AP-4
fn person_only(previous: Option<&PlanningRecord>, next: &PlanningRecord) -> bool {
    match (previous, next) {
        (Some(PlanningRecord::Target(before)), PlanningRecord::Target(after)) => {
            before.state != after.state
        }
        (_, PlanningRecord::Target(after)) => after.state != TargetState::Draft,
        (Some(PlanningRecord::TargetLine(before)), PlanningRecord::TargetLine(after)) => {
            before.done != after.done || before.initiatives != after.initiatives
        }
        (_, PlanningRecord::TargetLine(after)) => {
            after.done.is_some() || !after.initiatives.is_empty()
        }
        (Some(PlanningRecord::Principle(before)), PlanningRecord::Principle(after)) => {
            before.state != after.state || before.initiatives != after.initiatives
        }
        (_, PlanningRecord::Principle(after)) => {
            after.state != PrincipleState::Draft || !after.initiatives.is_empty()
        }
        (Some(before), PlanningRecord::PrincipleAssessment(_)) => persons(before),
        (_, PlanningRecord::PatternException(_) | PlanningRecord::PrincipleException(_)) => true,
        _ => false,
    }
}

/// True for a record that says what a person decided: an exception, or a person's assessment.
// spec: ordin-desktop/components/RegisterService#RGS-AP-4
fn persons(record: &PlanningRecord) -> bool {
    match record {
        PlanningRecord::PatternException(_) | PlanningRecord::PrincipleException(_) => true,
        PlanningRecord::PrincipleAssessment(a) => a.made_by == MadeBy::Person,
        _ => false,
    }
}

/// Puts what the service writes in place of what the caller sent.
// spec: ordin-desktop/components/RegisterService#RGS-AP-2
// spec: ordin-desktop/components/RegisterService#RGS-AP-5
fn service_fields(
    fields: &mut Map<String, Value>,
    previous: Option<&PlanningRecord>,
    by: PlanningActor,
    now: Timestamp,
) -> Result<(), RegisterError> {
    for key in WRITTEN {
        fields.remove(key);
    }
    let text = |key: &str| fields.get(key).and_then(Value::as_str);
    let kind = text("kind").and_then(PlanningKind::parse);
    if kind == Some(PlanningKind::Principle) {
        let (agreed, at) = match previous {
            Some(PlanningRecord::Principle(p)) => (p.state == PrincipleState::Agreed, p.agreed_at),
            _ => (false, None),
        };
        let agrees = text("state") == Some("agreed") && !agreed;
        let at = if agrees { Some(now) } else { at };
        fields.insert("agreed_at".into(), serde_json::to_value(at)?);
    } else if kind == Some(PlanningKind::PrincipleAssessment) {
        let made_by = match by {
            PlanningActor::Person => MadeBy::Person,
            PlanningActor::Agent => MadeBy::Agent,
        };
        fields.insert("made_at".into(), serde_json::to_value(now)?);
        fields.insert("made_by".into(), serde_json::to_value(made_by)?);
    }
    Ok(())
}

/// After a person chose between two versions, the times and the maker of the version whose content the
/// record has, theirs before mine; with the content of neither, those of the choice.
// spec: ordin-desktop/components/RegisterService#RGS-AP-11
fn settle_written(record: &mut PlanningRecord, sides: &[&PlanningRecord], now: Timestamp) {
    match record {
        PlanningRecord::Principle(next) if next.state == PrincipleState::Agreed => {
            let same = sides.iter().find_map(|side| match side {
                PlanningRecord::Principle(p)
                    if p.state == PrincipleState::Agreed && wording_changed(p, next).is_none() =>
                {
                    p.agreed_at
                }
                _ => None,
            });
            next.agreed_at = Some(same.unwrap_or(now));
        }
        PlanningRecord::PrincipleAssessment(next) => {
            let same = sides.iter().find_map(|side| match side {
                PlanningRecord::PrincipleAssessment(a)
                    if (a.result, &a.note) == (next.result, &next.note) =>
                {
                    Some((a.made_at, a.made_by))
                }
                _ => None,
            });
            (next.made_at, next.made_by) = same.unwrap_or((now, MadeBy::Person));
        }
        _ => {}
    }
}

fn as_line(record: Option<&PlanningRecord>) -> Option<&TargetLine> {
    match record {
        Some(PlanningRecord::TargetLine(line)) => Some(line),
        _ => None,
    }
}

/// True when the record's parent is an agreed target.
fn of_agreed(context: &PlanningContext, record: &PlanningRecord) -> bool {
    record
        .parent()
        .and_then(|parent| context.get(parent))
        .is_some_and(is_agreed)
}

fn is_agreed(record: &PlanningRecord) -> bool {
    matches!(record, PlanningRecord::Target(t) if t.state == TargetState::Agreed)
}

/// What an agreement fixes, for a target and for its lines.
// spec: ordin-desktop/components/RegisterService#RGS-TP-7
fn check_agreed(
    context: &PlanningContext,
    previous: Option<&PlanningRecord>,
    next: &PlanningRecord,
) -> Result<(), RegisterRefusal> {
    match (previous, next) {
        (Some(PlanningRecord::Target(before)), PlanningRecord::Target(after)) => {
            target_fixed(before, after)
        }
        (_, PlanningRecord::TargetLine(after)) if of_agreed(context, next) => {
            context.line_of_agreed(as_line(previous), Some(after))
        }
        _ => Ok(()),
    }
}

impl Register {
    /// The record with this id when it is live in the local tier; `None` when no planning record has it.
    pub(crate) async fn live_planning(
        &self,
        id: RegisterItemId,
    ) -> Result<Option<PlanningRow>, RegisterError> {
        let mut conn = self.inner.pool.acquire().await?;
        match load(&mut conn, self.id, id).await? {
            Some(row) if row.state == Stored::Removed => Err(RegisterError::NotFound),
            found => Ok(found),
        }
    }

    /// The planning records of one kind, by id: the order they were made in.
    pub async fn list_planning(
        &self,
        req: ListPlanning,
    ) -> Result<Page<PlanningOut>, RegisterError> {
        req.check()?;
        if is_shared(req.tier) {
            return match self
                .read_shared(RegisterRead::ListPlanning(req))
                .await?
                .answer
            {
                RegisterReadOf::ListPlanning(page) => Ok(page),
                _ => Err(RegisterError::Store),
            };
        }
        let mut parts = vec!["record_kind = ?".to_owned()];
        let mut binds = vec![req.kind.as_str().to_owned()];
        if req.states.is_empty() {
            parts.push(LIVE.to_owned());
        } else {
            let marks = vec!["?"; req.states.len()].join(",");
            parts.push(format!("state IN ({marks})"));
            binds.extend(req.states.iter().map(|s| s.as_str().to_owned()));
        }
        if let Some(parent) = req.parent {
            parts.push("parent_id = ?".into());
            binds.push(parent.to_string());
        }
        if let Some(status) = req.status {
            parts.push("json_extract(body, '$.status') = ?".into());
            let status = serde_json::to_value(status)?;
            binds.push(status.as_str().unwrap_or_default().to_owned());
        }
        if let Some(cursor) = req.cursor {
            let refused = || RegisterError::FilterOperator {
                at: "cursor".into(),
            };
            let cursor: Cursor =
                serde_json::from_value(Value::String(cursor)).map_err(|_| refused())?;
            parts.push("id > ?".into());
            binds.push(cursor.decode().map_err(|_| refused())?);
        }
        let mut conn = self.inner.pool.acquire().await?;
        let limit = page_size(req.limit) as usize;
        let mut rows = load_many(&mut conn, self.id, &parts.join(" AND "), &binds).await?;
        let next_cursor = (rows.len() > limit).then(|| {
            rows.truncate(limit);
            Cursor::encode(&rows[limit - 1].record.id().to_string())
        });
        Ok(Page {
            items: rows.iter().map(PlanningRow::out).collect(),
            next_cursor,
        })
    }

    /// One planning record with what is under it and the names of what they name.
    pub async fn get_planning(
        &self,
        tier: Tier,
        id: RegisterItemId,
    ) -> Result<PlanningDetail, RegisterError> {
        if is_shared(tier) {
            return match self
                .read_shared(RegisterRead::GetPlanning { id })
                .await?
                .answer
            {
                RegisterReadOf::GetPlanning(detail) => Ok(*detail),
                _ => Err(RegisterError::Store),
            };
        }
        let row = self
            .live_planning(id)
            .await?
            .ok_or(RegisterError::NotFound)?;
        let mut conn = self.inner.pool.acquire().await?;
        // A principle's assessments may be thousands: they are listed, not given here.
        let children = if row.record.kind() == PlanningKind::Principle {
            let of = format!("{LIVE} AND parent_id = ? AND record_kind = 'principle_exception'");
            load_many(&mut conn, self.id, &of, &[id.to_string()]).await?
        } else {
            below(&mut conn, self.id, id).await?
        };
        let records =
            || std::iter::once(&row.record).chain(children.iter().map(|child| &child.record));
        let ids = named_items(records());
        let found = names_of(&mut conn, self.id, &ids).await?;
        let mut names = names(ids, records(), found);
        names.extend(self.record_names(&mut conn, &row.record).await?);
        let clashed_by = self.clashed_by(&mut conn, &row.record).await?;
        let theirs: Option<(String, Option<i64>)> = sqlx::query_as(
            "SELECT theirs, theirs_revision FROM register_planning_conflicts WHERE register_id = ? AND record_id = ?",
        )
        .bind(self.id.to_string())
        .bind(id.to_string())
        .fetch_optional(&mut *conn)
        .await?;
        let conflict = theirs
            .map(|(theirs, revision)| {
                let theirs: Value = serde_json::from_str(&theirs)?;
                Ok::<_, RegisterError>(ConflictOut {
                    fields: conflict_fields(&body(&row.record)?, &theirs),
                    theirs,
                    theirs_revision: revision.map(SharedRevision),
                })
            })
            .transpose()?;
        Ok(PlanningDetail {
            record: row.out(),
            children: children.iter().map(PlanningRow::out).collect(),
            names,
            clashed_by,
            conflict,
        })
    }

    /// What the other planning records are called that a principle, an assessment or an exception names.
    async fn record_names(
        &self,
        conn: &mut SqliteConnection,
        record: &PlanningRecord,
    ) -> Result<Vec<PlanningName>, RegisterError> {
        let mut found = HashMap::new();
        for (_, id) in record.records() {
            if let Some(row) = load(conn, self.id, id).await? {
                let name = own_name(&row.record).unwrap_or_default().to_owned();
                found.insert(id, (name, row.state.live()));
            }
        }
        Ok(record_names(record, found))
    }

    /// The live principles that name this one in their clashes, by name.
    async fn clashed_by(
        &self,
        conn: &mut SqliteConnection,
        record: &PlanningRecord,
    ) -> Result<Vec<ClashedBy>, RegisterError> {
        if record.kind() != PlanningKind::Principle {
            return Ok(Vec::new());
        }
        let naming = format!(
            "{LIVE} AND record_kind = 'principle' AND EXISTS \
             (SELECT 1 FROM json_each(body, '$.clashes') c WHERE json_extract(c.value, '$.principle') = ?)"
        );
        let rows = load_many(conn, self.id, &naming, &[record.id().to_string()]).await?;
        Ok(clashed_by(record.id(), rows.into_iter().map(|r| r.record)))
    }

    /// Creates or changes one planning record; the first broken rule refuses the write.
    // spec: ordin-desktop/components/RegisterService#RGS-TP-3
    // spec: ordin-desktop/components/RegisterService#RGS_PLANNING_REFERENCE
    pub async fn upsert_planning(
        &self,
        input: PlanningInput,
        base: Option<u32>,
        by: PlanningActor,
    ) -> Result<PlanningOut, RegisterError> {
        let id = input.id.unwrap_or_default();
        let mut fields = input.fields;
        let _writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        let row = load(&mut tx, self.id, id).await?;
        let previous = row.as_ref().filter(|r| r.state != Stored::Removed);
        // An agent sends the changes to a record that exists, the person the whole of it.
        // spec: ordin-desktop/components/RegisterService#RGS-PU-1
        // spec: ordin-desktop/components/RegisterService#RGS-PU-6
        if let (PlanningActor::Agent, Some(row)) = (by, previous) {
            let stored = body(&row.record)?;
            // Another kind has other fields: refused before they are read together.
            // spec: ordin-desktop/components/RegisterService#RGS-PU-4
            if fields
                .get("kind")
                .is_some_and(|kind| !kind.is_null() && Some(kind) != stored.get("kind"))
            {
                return Err(RegisterError::NotFound);
            }
            fields = overlay(stored, fields);
        }
        let now = self.now();
        service_fields(&mut fields, previous.map(|r| &r.record), by, now)?;
        let mut record = read_record(id, &fields, Provenance::Local)?;
        if store::load(&mut tx, self.id, id).await?.is_some() {
            return Err(RegisterError::NotFound);
        }
        if row
            .as_ref()
            .is_some_and(|r| r.record.kind() != record.kind())
        {
            return Err(RegisterError::NotFound);
        }
        let (context, names) = context(&mut tx, self.id, &record).await?;
        let before = previous.map(|r| &r.record);
        context.check(&record, before.as_slice())?;
        if by == PlanningActor::Agent && person_only(before, &record) {
            return Err(RegisterError::PersonOnly);
        }
        check_agreed(&context, before, &record)?;
        // spec: ordin-desktop/components/RegisterService#RGS-AP-3
        if let (Some(PlanningRecord::Principle(before)), PlanningRecord::Principle(after)) =
            (before, &record)
        {
            principle_fixed(before, after)?;
        }
        // spec: ordin-desktop/components/RegisterService#RGS-AP-6
        if let (None, PlanningRecord::PrincipleException(exception)) = (before, &record) {
            let of = context.get(exception.principle);
            if matches!(of, Some(PlanningRecord::Principle(p)) if p.strength == Strength::Should) {
                return Err(RegisterError::PrincipleException);
            }
        }
        if let (Some(base), Some(row)) = (base, previous) {
            if i64::from(base) != row.version {
                return Err(RegisterError::VersionStale);
            }
        }
        let state = store::transition(
            previous.map(|r| r.state),
            if previous.is_some() {
                Event::LocalEdit
            } else {
                Event::LocalCreate
            },
        )?;
        name_item(&mut record, before, &names);
        let written = write(
            &mut tx,
            self.id,
            row.as_ref(),
            &record,
            state,
            previous.and_then(|r| r.base_revision),
            now,
        )
        .await?;
        tx.commit().await?;
        drop(_writer);
        self.planning_changed(&written).await?;
        Ok(written.out())
    }

    /// Internal Logic 12 for a planning record in conflict.
    // spec: ordin-desktop/components/RegisterService#RGS-TP-14
    pub async fn resolve_planning(
        &self,
        id: RegisterItemId,
        choices: Vec<FieldChoice>,
    ) -> Result<PlanningOut, RegisterError> {
        let _writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        let row = load(&mut tx, self.id, id)
            .await?
            .filter(|r| r.state != Stored::Removed)
            .ok_or(RegisterError::NotFound)?;
        let state = store::transition(Some(row.state), Event::Resolve)?;
        let conflict: Option<(String, Option<i64>)> = sqlx::query_as(
            "SELECT theirs, theirs_revision FROM register_planning_conflicts WHERE register_id = ? AND record_id = ?",
        )
        .bind(self.id.to_string())
        .bind(id.to_string())
        .fetch_optional(&mut *tx)
        .await?;
        let (theirs, theirs_revision) = conflict.ok_or(RegisterError::Store)?;
        let theirs: Value = serde_json::from_str(&theirs)?;
        let base = theirs_revision.or(row.base_revision);
        let now = self.now();
        let written = match merge(&body(&row.record)?, &theirs, &choices)? {
            None => {
                settle(&mut tx, self.id, id, Stored::Removed, base, now).await?;
                PlanningRow {
                    state: Stored::Removed,
                    ..row
                }
            }
            Some(merged) => {
                let mut record = read_record(id, &merged, Provenance::Local)?;
                let theirs: Option<PlanningRecord> = serde_json::from_value(theirs)?;
                let (context, names) = context(&mut tx, self.id, &record).await?;
                let sides: Vec<_> = theirs.iter().chain([&row.record]).collect();
                settle_written(&mut record, &sides, now);
                context.check(&record, &sides)?;
                check_agreed(&context, theirs.as_ref(), &record)?;
                name_item(&mut record, Some(&row.record), &names);
                write(&mut tx, self.id, Some(&row), &record, state, base, now).await?
            }
        };
        clear_conflict(&mut tx, self.id, id).await?;
        tx.commit().await?;
        drop(_writer);
        self.planning_changed(&written).await?;
        Ok(written.out())
    }

    /// Deletes a planning record with everything under it; `None` when no planning record has the id.
    // spec: ordin-desktop/components/RegisterService#RGS-TP-8
    pub(crate) async fn delete_planning_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        id: RegisterItemId,
        by: PlanningActor,
    ) -> Result<Option<Stored>, RegisterError> {
        let Some(row) = load(tx, self.id, id).await? else {
            return Ok(None);
        };
        if row.state == Stored::Removed {
            return Err(RegisterError::NotFound);
        }
        let under = below(tx, self.id, id).await?;
        let agreed = is_agreed(&row.record)
            || matches!(&row.record, PlanningRecord::Principle(p) if p.state == PrincipleState::Agreed);
        // spec: ordin-desktop/components/RegisterService#RGS-AP-4
        if by == PlanningActor::Agent
            && (agreed || persons(&row.record) || under.iter().any(|r| persons(&r.record)))
        {
            return Err(RegisterError::PersonOnly);
        }
        if row.record.kind() == PlanningKind::TargetLine {
            let (context, _) = context(tx, self.id, &row.record).await?;
            if of_agreed(&context, &row.record) {
                context.line_of_agreed(as_line(Some(&row.record)), None)?;
            }
        }
        let state = store::transition(Some(row.state), Event::LocalDelete)?;
        let now = self.now();
        settle(tx, self.id, id, state, row.base_revision, now).await?;
        for child in under {
            let to = match child.state {
                // The deletion of its parent settles a conflict: the record goes either way.
                Stored::Draft(DraftState::Conflicting) => {
                    clear_conflict(tx, self.id, child.record.id()).await?;
                    Stored::Draft(DraftState::Deleted)
                }
                from => store::transition(Some(from), Event::LocalDelete)?,
            };
            settle(tx, self.id, child.record.id(), to, child.base_revision, now).await?;
        }
        Ok(Some(state))
    }

    /// Writes a record that is new here, by the rules of every write.
    // spec: ordin-desktop/components/RegisterService#RGS-NR-5
    pub(crate) async fn add_planning(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        record: PlanningRecord,
    ) -> Result<(), RegisterError> {
        let record = read_record(record.id(), &body(&record)?, Provenance::Local)?;
        let (context, _) = context(tx, self.id, &record).await?;
        context.check(&record, &[])?;
        let state = store::transition(None, Event::LocalCreate)?;
        write(tx, self.id, None, &record, state, None, self.now()).await?;
        Ok(())
    }

    async fn planning_changed(&self, row: &PlanningRow) -> Result<(), RegisterError> {
        self.withdraw_cards().await?;
        tracing::info!(
            register.action = "upsert_planning",
            register.tier = "local",
            register.record_kind = row.record.kind().as_str(),
            "register.written"
        );
        self.event(
            "register_changed",
            serde_json::json!({ "id": row.record.id(), "state": row.state.as_str() }),
        )
        .await;
        Ok(())
    }
}

/// Internal Logic 16 for the planning records of every register.
pub(crate) async fn prune(
    tx: &mut Transaction<'_, Sqlite>,
    cutoff: &str,
) -> Result<(), RegisterError> {
    for sql in [
        "DELETE FROM register_planning_versions WHERE recorded_to IS NOT NULL AND recorded_to < ?1 AND EXISTS \
         (SELECT 1 FROM register_planning p WHERE p.register_id = register_planning_versions.register_id AND p.id = record_id \
         AND p.state = 'clean' AND p.version > register_planning_versions.version)",
        "DELETE FROM register_planning_versions WHERE (register_id, record_id) IN \
         (SELECT register_id, id FROM register_planning WHERE state = 'removed' AND updated_at < ?1)",
        "DELETE FROM register_planning_conflicts WHERE (register_id, record_id) IN \
         (SELECT register_id, id FROM register_planning WHERE state = 'removed' AND updated_at < ?1)",
        "DELETE FROM register_planning WHERE state = 'removed' AND updated_at < ?1 AND register_id IS NOT NULL",
    ] {
        sqlx::query(sql).bind(cutoff).execute(&mut **tx).await?;
    }
    Ok(())
}

/// A record's body as its fields.
pub(crate) fn body(record: &PlanningRecord) -> Result<Map<String, Value>, RegisterError> {
    match serde_json::to_value(record)? {
        Value::Object(fields) => Ok(fields),
        _ => Err(RegisterError::Store),
    }
}

/// Writes on a line what its item is called, so the line still says what it is about when the item is
/// gone.
fn name_item(
    record: &mut PlanningRecord,
    previous: Option<&PlanningRecord>,
    names: &HashMap<RegisterItemId, String>,
) {
    let (element, element_name) = match record {
        PlanningRecord::PrincipleAssessment(a) => (a.element, &mut a.element_name),
        PlanningRecord::PrincipleException(e) => (e.element, &mut e.element_name),
        PlanningRecord::TargetLine(line) => return name_line(line, previous, names),
        _ => return,
    };
    // spec: ordin-desktop/components/RegisterService#RGS-AP-7
    let kept = || previous.and_then(own_name).map(str::to_owned);
    let name = names.get(&element).cloned().or_else(kept);
    let name = name.unwrap_or_default();
    *element_name = name.chars().take(ELEMENT_NAME_MAX).collect();
}

fn name_line(
    line: &mut TargetLine,
    previous: Option<&PlanningRecord>,
    names: &HashMap<RegisterItemId, String>,
) {
    let name = match (&line.item, &line.proposed) {
        (Some(item), _) => names.get(item).cloned().or_else(|| {
            previous
                .and_then(own_name)
                .filter(|_| as_line(previous).is_some_and(|l| l.item == Some(*item)))
                .map(str::to_owned)
        }),
        (None, proposed) => proposed.as_ref().map(|p| p.name.clone()),
    };
    line.item_name = name
        .unwrap_or_default()
        .chars()
        .take(ITEM_NAME_MAX)
        .collect();
}
