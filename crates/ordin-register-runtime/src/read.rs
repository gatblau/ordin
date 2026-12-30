//! `register_shared.read` (RegisterRuntime.md *Internal Logic* 6): the local tier's reads and reports
//! over a team's items. Deleted items are left out, and every answer states the shared tier and the
//! team's current revision.
//!
//! The SQL is assembled from fixed fragments joined with `AND`; every value from a request is bound as
//! a parameter, never written into the statement.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, NaiveDate, Utc};
use ordin_service_api::CallOrigin;
use ordin_types::domain::register::planning::{
    clashed_by, named_items, names, record_names, ItemType, PlanningKind,
};
use ordin_types::domain::register::query::{
    check_filters, page_size, FieldKind, FieldRef, Resolved, NEIGHBOUR_DEPTH_MAX, NEIGHBOUR_ROW_CAP,
};
use ordin_types::domain::register::reports::{
    Assessments, ItemDifference, RecordedRelation, RecordedVersion, ReportInputs, ReportPlan,
    REPORT_ROWS,
};
use ordin_types::domain::register::wire::{
    end_of, Direction, ElementDetail, ElementOut, Filter, FilterOp, HistoryAnswer, HistoryVersion,
    ListPlanning, NeighboursAnswer, NeighboursRequest, PlanningDetail, PlanningOut, RegisterRead,
    RegisterReadAnswer, RegisterReadOf, RelationOut, ReportAnswer, ReportRequest, SearchRequest,
};
use ordin_types::domain::register::{
    CoreType, ExtraFieldDecl, RegisterRefusal, SharedRevision, TeamFunction, TeamRole, Tier,
};
use ordin_types::time::Timestamp;
use ordin_types::{Cursor, Page, RegisterItemId, TeamId};
use serde_json::Value;
use sqlx::postgres::PgArguments;
use sqlx::query::QueryAs;
use sqlx::{AssertSqlSafe, PgConnection, PgPool, Postgres, Transaction};
use tracing::Instrument as _;
use uuid::Uuid;

use crate::error::RegisterRuntimeError;
use crate::RegisterRuntime;

type Outcome<T> = Result<T, RegisterRuntimeError>;

/// One moment of the store, so that an answer's items and its revision belong together.
pub(crate) async fn snapshot(pool: &PgPool) -> Outcome<Transaction<'static, Postgres>> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}

/// The team's current revision, which is the shared register's.
pub(crate) async fn revision(conn: &mut PgConnection, team: TeamId) -> Outcome<SharedRevision> {
    Ok(SharedRevision(
        sqlx::query_scalar("SELECT revision FROM team_core.team_revisions WHERE team_id = $1")
            .bind(team.0)
            .fetch_one(conn)
            .await?,
    ))
}

/// The body and the revision of a planning record.
type PlanningRow = (Value, i64);

fn planning_out((body, revision): PlanningRow) -> Outcome<PlanningOut> {
    Ok(PlanningOut {
        record: serde_json::from_value(body)?,
        meta: None,
        tier: Tier::Shared,
        revision: Some(SharedRevision(revision)),
    })
}

/// A bound value of an assembled statement.
enum Bind {
    Text(String),
    Texts(Vec<String>),
    Number(f64),
    Id(Uuid),
}

/// The conditions of a search and their values; the team is `$1`.
struct Conditions {
    parts: Vec<String>,
    binds: Vec<Bind>,
}

impl Conditions {
    /// The next parameter, holding `value`.
    fn bind(&mut self, value: Bind) -> String {
        self.binds.push(value);
        format!("${}", self.binds.len() + 1)
    }

    fn text(&mut self, value: impl Into<String>) -> String {
        self.bind(Bind::Text(value.into()))
    }

    fn filter(&mut self, filter: &Filter, resolved: &Resolved) -> Result<(), RegisterRefusal> {
        let misfit = || RegisterRefusal::FilterOperator {
            at: filter.field.clone(),
        };
        let one_of = || match &filter.value {
            Value::Array(values) if !values.is_empty() => Ok(values.iter().map(text_of).collect()),
            _ => Err(misfit()),
        };
        if resolved.kind == FieldKind::Tags {
            let wanted = match (filter.op, &filter.value) {
                (FilterOp::Contains, Value::String(tag)) => vec![tag.clone()],
                (FilterOp::OneOf, _) => one_of()?,
                _ => return Err(misfit()),
            };
            let tags = self.bind(Bind::Texts(wanted));
            self.parts.push(format!(
                "EXISTS (SELECT 1 FROM jsonb_array_elements_text(i.body->'tags') t(tag) WHERE t.tag = ANY({tags}))"
            ));
            return Ok(());
        }
        if resolved.kind == FieldKind::Number {
            return self.number(filter, resolved, misfit);
        }
        let expr = self.expression(&resolved.field);
        let part = match (filter.op, &filter.value) {
            (FilterOp::Equals, value) => format!("{expr} = {}", self.text(text_of(value))),
            (FilterOp::OneOf, _) => {
                let values = one_of()?;
                format!("{expr} = ANY({})", self.bind(Bind::Texts(values)))
            }
            (FilterOp::Contains, Value::String(part)) => {
                format!("strpos({expr}, {}) > 0", self.text(part.clone()))
            }
            // Dates are compared as their ISO text, byte by byte.
            (FilterOp::Before, value) => {
                format!("{expr} < {} COLLATE \"C\"", self.text(text_of(value)))
            }
            (FilterOp::After, value) => {
                format!("{expr} > {} COLLATE \"C\"", self.text(text_of(value)))
            }
            _ => return Err(misfit()),
        };
        self.parts.push(part);
        Ok(())
    }

    /// A filter on a declared number field.
    fn number(
        &mut self,
        filter: &Filter,
        resolved: &Resolved,
        misfit: impl Fn() -> RegisterRefusal,
    ) -> Result<(), RegisterRefusal> {
        let FieldRef::Extra(key) = &resolved.field else {
            return Err(misfit());
        };
        let key = self.text(key.clone());
        let expr = format!(
            "(CASE WHEN jsonb_typeof(i.body->'extra'->({key}::text)->'value') = 'number' \
             THEN (i.body->'extra'->({key}::text)->>'value')::double precision END)"
        );
        let mut number = |value: &Value| {
            value
                .as_f64()
                .map(|n| self.bind(Bind::Number(n)))
                .ok_or_else(&misfit)
        };
        let part = match (filter.op, &filter.value) {
            (FilterOp::OneOf, Value::Array(values)) if !values.is_empty() => {
                let marks = values.iter().map(number).collect::<Result<Vec<_>, _>>()?;
                format!("{expr} IN ({})", marks.join(","))
            }
            (FilterOp::Equals, value) => format!("{expr} = {}", number(value)?),
            (FilterOp::Before, value) => format!("{expr} < {}", number(value)?),
            (FilterOp::After, value) => format!("{expr} > {}", number(value)?),
            _ => return Err(misfit()),
        };
        self.parts.push(part);
        Ok(())
    }

    /// The SQL expression of a field; a core field's name is one of this build's own words.
    fn expression(&mut self, field: &FieldRef) -> String {
        match field {
            FieldRef::Core("core_type") => "i.core_type".to_owned(),
            FieldRef::Core(name) => format!("(i.body->>'{name}')"),
            FieldRef::LifecycleStart(phase) => {
                let phase = self.text(phase.clone());
                format!("(SELECT p->>'start' FROM jsonb_array_elements(i.body->'lifecycle') p WHERE p->>'phase' = {phase} LIMIT 1)")
            }
            FieldRef::Extra(key) => {
                let key = self.text(key.clone());
                format!("(i.body->'extra'->({key}::text)->>'value')")
            }
        }
    }
}

fn text_of(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// `id`, `body`, `revision` of an item.
type ItemRow = (Uuid, Value, i64);

fn element_out((_, body, revision): ItemRow) -> Outcome<ElementOut> {
    Ok(ElementOut {
        element: serde_json::from_value(body)?,
        meta: None,
        tier: Tier::Shared,
        revision: Some(SharedRevision(revision)),
    })
}

fn relation_out((_, body, revision): ItemRow) -> Outcome<RelationOut> {
    Ok(RelationOut {
        relation: serde_json::from_value(body)?,
        meta: None,
        tier: Tier::Shared,
        revision: Some(SharedRevision(revision)),
        conflict: None,
    })
}

/// One team's items at one moment.
struct Reader<'c> {
    conn: &'c mut PgConnection,
    team: TeamId,
    revision: SharedRevision,
    today: NaiveDate,
}

impl Reader<'_> {
    async fn declarations(&mut self) -> Outcome<Vec<ExtraFieldDecl>> {
        let rows: Vec<Value> = sqlx::query_scalar(
            "SELECT body FROM register_runtime.items \
             WHERE team_id = $1 AND item_kind = 'field_decl' AND NOT deleted ORDER BY id",
        )
        .bind(self.team.0)
        .fetch_all(&mut *self.conn)
        .await?;
        rows.into_iter()
            .map(|body| serde_json::from_value(body).map_err(RegisterRuntimeError::from))
            .collect()
    }

    async fn search(&mut self, req: SearchRequest) -> Outcome<Page<ElementOut>> {
        let declarations = self.declarations().await?;
        let resolved = check_filters(&req.filters, &req.types, &declarations)?;
        let limit = page_size(req.limit) as usize;
        let mut c = Conditions {
            parts: vec![
                "i.team_id = $1".into(),
                "i.item_kind = 'element'".into(),
                "NOT i.deleted".into(),
            ],
            binds: Vec::new(),
        };
        if !req.states.is_empty() {
            // A shared item has no draft state, so none is in the states asked for.
            c.parts.push("FALSE".into());
        }
        if !req.types.is_empty() {
            let types = req.types.iter().map(|t| t.as_str().to_owned()).collect();
            let types = c.bind(Bind::Texts(types));
            c.parts.push(format!("i.core_type = ANY({types})"));
        }
        if let Some(status) = req.status {
            let status = c.text(text_of(&serde_json::to_value(status)?));
            c.parts.push(format!("i.body->>'status' = {status}"));
        }
        if let Some(phase) = req.phase {
            // The current phase: the latest phase that has started by today.
            let today = c.text(self.today.to_string());
            let phase = c.text(phase.as_str());
            c.parts.push(format!(
                "(SELECT p->>'phase' FROM jsonb_array_elements(i.body->'lifecycle') p \
                 WHERE p->>'start' <= {today} COLLATE \"C\" ORDER BY p->>'start' COLLATE \"C\" DESC LIMIT 1) = {phase}"
            ));
        }
        if let Some(tag) = req.tag {
            let tag = c.bind(Bind::Texts(vec![tag]));
            c.parts.push(format!(
                "EXISTS (SELECT 1 FROM jsonb_array_elements_text(i.body->'tags') t(tag) WHERE t.tag = ANY({tag}))"
            ));
        }
        if let Some(text) = req.text.filter(|t| !t.is_empty()) {
            let text = c.text(text);
            c.parts
                .push(format!("i.search @@ phraseto_tsquery('simple', {text})"));
        }
        for (filter, resolved) in req.filters.iter().zip(&resolved) {
            c.filter(filter, resolved)?;
        }
        if let Some(cursor) = req.cursor {
            let last = serde_json::from_value::<Cursor>(Value::String(cursor))
                .ok()
                .and_then(|cursor| cursor.decode::<Uuid>().ok())
                .ok_or(RegisterRefusal::FilterOperator {
                    at: "cursor".into(),
                })?;
            let last = c.bind(Bind::Id(last));
            c.parts.push(format!("i.id > {last}"));
        }
        let sql = format!(
            "SELECT i.id, i.body, i.revision FROM register_runtime.items i WHERE {} ORDER BY i.id LIMIT {}",
            c.parts.join(" AND "),
            limit + 1
        );
        let mut query: QueryAs<'_, Postgres, ItemRow, PgArguments> =
            sqlx::query_as(AssertSqlSafe(sql)).bind(self.team.0);
        for bind in c.binds {
            query = match bind {
                Bind::Text(v) => query.bind(v),
                Bind::Texts(v) => query.bind(v),
                Bind::Number(v) => query.bind(v),
                Bind::Id(v) => query.bind(v),
            };
        }
        let mut rows = query.fetch_all(&mut *self.conn).await?;
        let more = rows.len() > limit;
        rows.truncate(limit);
        let next_cursor = rows
            .last()
            .filter(|_| more)
            .map(|(id, _, _)| Cursor::encode(id));
        Ok(Page {
            items: rows.into_iter().map(element_out).collect::<Outcome<_>>()?,
            next_cursor,
        })
    }

    /// The live items of `item_kind` among `ids`.
    async fn items(&mut self, item_kind: &str, ids: &[Uuid]) -> Outcome<Vec<ItemRow>> {
        Ok(sqlx::query_as(
            "SELECT id, body, revision FROM register_runtime.items \
             WHERE team_id = $1 AND item_kind = $2 AND NOT deleted AND id = ANY($3) ORDER BY id",
        )
        .bind(self.team.0)
        .bind(item_kind)
        .bind(ids)
        .fetch_all(&mut *self.conn)
        .await?)
    }

    async fn element(&mut self, id: RegisterItemId) -> Outcome<ElementOut> {
        self.items("element", &[id.0])
            .await?
            .pop()
            .ok_or_else(|| RegisterRuntimeError::of("RRT_NOT_FOUND"))
            .and_then(element_out)
    }

    async fn get(&mut self, id: RegisterItemId) -> Outcome<ElementDetail> {
        let element = self.element(id).await?;
        let relations: Vec<ItemRow> = sqlx::query_as(
            "SELECT id, body, revision FROM register_runtime.items \
             WHERE team_id = $1 AND item_kind = 'relation' AND NOT deleted AND (rel_from = $2 OR rel_to = $2) ORDER BY id",
        )
        .bind(self.team.0)
        .bind(id.0)
        .fetch_all(&mut *self.conn)
        .await?;
        Ok(ElementDetail {
            sources: Vec::new(),
            element,
            relations: relations
                .into_iter()
                .map(relation_out)
                .collect::<Outcome<_>>()?,
            conflict: None,
        })
    }

    async fn neighbours(&mut self, req: NeighboursRequest) -> Outcome<NeighboursAnswer> {
        if !(1..=NEIGHBOUR_DEPTH_MAX).contains(&req.depth) {
            return Err(RegisterRefusal::FilterOperator {
                at: "/depth".into(),
            }
            .into());
        }
        self.element(req.id).await?;
        let (step, next) = match req.direction {
            Direction::Out => ("r.rel_from = {node}", "r.rel_to"),
            Direction::In => ("r.rel_to = {node}", "r.rel_from"),
            Direction::Both => (
                "(r.rel_from = {node} OR r.rel_to = {node})",
                "CASE WHEN r.rel_from = {node} THEN r.rel_to ELSE r.rel_from END",
            ),
        };
        let live = "r.team_id = $1 AND r.item_kind = 'relation' AND NOT r.deleted \
                    AND (cardinality($3::text[]) = 0 OR r.rel_kind = ANY($3))";
        let sql = format!(
            "WITH RECURSIVE walk(rel_id, node, depth) AS ( \
               SELECT r.id, {next0}, 1 FROM register_runtime.items r WHERE {live} AND {step0} \
               UNION \
               SELECT r.id, {next1}, w.depth + 1 FROM register_runtime.items r JOIN walk w ON {step1} \
               WHERE w.depth < $4 AND {live} ) \
             SELECT rel_id FROM (SELECT rel_id, min(depth) AS d FROM walk GROUP BY rel_id) f ORDER BY d, rel_id LIMIT {cap}",
            next0 = next.replace("{node}", "$2"),
            step0 = step.replace("{node}", "$2"),
            next1 = next.replace("{node}", "w.node"),
            step1 = step.replace("{node}", "w.node"),
            cap = NEIGHBOUR_ROW_CAP + 1,
        );
        let kinds: Vec<&str> = req.kinds.iter().map(|k| k.0.as_str()).collect();
        let mut ids: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(sql))
            .bind(self.team.0)
            .bind(req.id.0)
            .bind(&kinds)
            .bind(i32::from(req.depth))
            .fetch_all(&mut *self.conn)
            .await?;
        let truncated = ids.len() > NEIGHBOUR_ROW_CAP;
        ids.truncate(NEIGHBOUR_ROW_CAP);
        let place: HashMap<Uuid, usize> = ids.iter().enumerate().map(|(n, id)| (*id, n)).collect();
        let mut relations = self
            .items("relation", &ids)
            .await?
            .into_iter()
            .map(relation_out)
            .collect::<Outcome<Vec<_>>>()?;
        relations.sort_by_key(|r| place.get(&r.relation.id.0).copied());
        let mut ends: Vec<Uuid> = relations
            .iter()
            .flat_map(|r| [r.relation.from.0, r.relation.to.0])
            .filter(|end| *end != req.id.0)
            .collect();
        ends.sort();
        ends.dedup();
        let elements = self
            .items("element", &ends)
            .await?
            .into_iter()
            .map(element_out)
            .collect::<Outcome<_>>()?;
        Ok(NeighboursAnswer {
            tier: Tier::Shared,
            revision: Some(self.revision),
            relations,
            elements,
            truncated,
        })
    }

    /// Internal Logic 9 of the Register Service, over the shared versions.
    // The shared tier keeps no `version` counter: its versions are numbered by the shared revision that wrote
    // each of them.
    // spec: ordin-desktop/components/RegisterRuntime#RRT-WR-3
    async fn history(
        &mut self,
        id: RegisterItemId,
        from: Option<NaiveDate>,
        to: Option<NaiveDate>,
    ) -> Outcome<HistoryAnswer> {
        type VersionRow = (i64, Value, DateTime<Utc>, Option<DateTime<Utc>>);
        let planning: Option<bool> = sqlx::query_scalar(
            "SELECT FALSE FROM register_runtime.items WHERE team_id = $1 AND id = $2 AND NOT deleted \
             UNION ALL \
             SELECT TRUE FROM register_runtime.planning WHERE team_id = $1 AND id = $2 AND NOT deleted",
        )
        .bind(self.team.0)
        .bind(id.0)
        .fetch_optional(&mut *self.conn)
        .await?;
        let (current, versions) = match planning {
            Some(true) => ("planning", "planning_versions"),
            Some(false) => ("items", "item_versions"),
            None => return Err(RegisterRuntimeError::of("RRT_NOT_FOUND")),
        };
        let from = from.map(|d| d.and_hms_opt(0, 0, 0).unwrap_or_default().and_utc());
        let rows: Vec<VersionRow> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT * FROM ( \
               SELECT revision, body, recorded_at, replaced_at AS recorded_to FROM register_runtime.{versions} \
                 WHERE team_id = $1 AND id = $2 AND NOT deleted \
               UNION ALL \
               SELECT revision, body, at, NULL FROM register_runtime.{current} WHERE team_id = $1 AND id = $2 \
             ) v WHERE ($3::timestamptz IS NULL OR recorded_to IS NULL OR recorded_to > $3) \
             AND ($4::timestamptz IS NULL OR recorded_at <= $4) ORDER BY recorded_at, revision"
        )))
        .bind(self.team.0)
        .bind(id.0)
        .bind(from)
        .bind(to.map(end_of))
        .fetch_all(&mut *self.conn)
        .await?;
        Ok(HistoryAnswer {
            tier: Tier::Shared,
            id,
            versions: rows
                .into_iter()
                .map(|(revision, body, at, to)| HistoryVersion {
                    version: u32::try_from(revision).unwrap_or(u32::MAX),
                    body,
                    recorded_at: Timestamp(at),
                    recorded_to: to.map(Timestamp),
                })
                .collect(),
        })
    }

    /// `list_planning`: the live planning records of one kind, by id.
    // spec: ordin-desktop/components/RegisterRuntime#RRT-TP-6
    async fn list_planning(&mut self, req: ListPlanning) -> Outcome<Page<PlanningOut>> {
        req.check()?;
        if !req.states.is_empty() {
            // A shared record has no draft state, so none is in the states asked for.
            return Ok(Page {
                items: Vec::new(),
                next_cursor: None,
            });
        }
        let after = req
            .cursor
            .map(|cursor| {
                serde_json::from_value::<Cursor>(Value::String(cursor))
                    .ok()
                    .and_then(|cursor| cursor.decode::<Uuid>().ok())
                    .ok_or(RegisterRefusal::FilterOperator {
                        at: "cursor".into(),
                    })
            })
            .transpose()?;
        let status = req.status.map(serde_json::to_value).transpose()?;
        let limit = page_size(req.limit) as usize;
        let mut rows: Vec<PlanningRow> = sqlx::query_as(
            "SELECT body, revision FROM register_runtime.planning \
             WHERE team_id = $1 AND record_kind = $2 AND NOT deleted AND ($3::uuid IS NULL OR parent_id = $3) \
             AND ($4::text IS NULL OR body->>'status' = $4) AND ($5::uuid IS NULL OR id > $5) ORDER BY id LIMIT $6",
        )
        .bind(self.team.0)
        .bind(req.kind.as_str())
        .bind(req.parent.map(|p| p.0))
        .bind(status.as_ref().and_then(Value::as_str))
        .bind(after)
        .bind(limit as i64 + 1)
        .fetch_all(&mut *self.conn)
        .await?;
        let more = rows.len() > limit;
        rows.truncate(limit);
        let items = rows
            .into_iter()
            .map(planning_out)
            .collect::<Outcome<Vec<_>>>()?;
        Ok(Page {
            next_cursor: items
                .last()
                .filter(|_| more)
                .map(|last| Cursor::encode(&last.record.id().0)),
            items,
        })
    }

    /// `get_planning`: one record with what is under it and the names of what they name.
    /// A principle's assessments may be thousands: they are listed, not given here.
    // spec: ordin-desktop/components/RegisterRuntime#RRT-TP-6
    // spec: ordin-desktop/components/RegisterRuntime#RRT-AP-1
    async fn get_planning(&mut self, id: RegisterItemId) -> Outcome<PlanningDetail> {
        type Named = (
            Uuid,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
            bool,
        );
        let rows: Vec<PlanningRow> = sqlx::query_as(
            "SELECT body, revision FROM register_runtime.planning \
             WHERE team_id = $1 AND NOT deleted AND (id = $2 \
             OR (parent_id = $2 AND record_kind <> 'principle_assessment') OR (record_kind = 'pattern_exception' \
             AND (subject_id = $2 OR parent_id IN (SELECT id FROM register_runtime.planning WHERE team_id = $1 AND parent_id = $2)))) \
             ORDER BY id",
        )
        .bind(self.team.0)
        .bind(id.0)
        .fetch_all(&mut *self.conn)
        .await?;
        let mut children = rows
            .into_iter()
            .map(planning_out)
            .collect::<Outcome<Vec<_>>>()?;
        let own = children
            .iter()
            .position(|out| out.record.id() == id)
            .ok_or(RegisterRefusal::NotFound)?;
        let record = children.remove(own);
        let records = || std::iter::once(&record.record).chain(children.iter().map(|c| &c.record));
        let ids = named_items(records());
        let rows: Vec<Named> = sqlx::query_as(
            "SELECT i.id, i.core_type, i.rel_kind, i.body->>'name', f.body->>'name', t.body->>'name', i.deleted \
             FROM register_runtime.items i \
             LEFT JOIN register_runtime.items f ON f.team_id = i.team_id AND f.id = i.rel_from \
             LEFT JOIN register_runtime.items t ON t.team_id = i.team_id AND t.id = i.rel_to \
             WHERE i.team_id = $1 AND i.id = ANY($2) AND i.item_kind IN ('element','relation')",
        )
        .bind(self.team.0)
        .bind(ids.iter().map(|id| id.0).collect::<Vec<_>>())
        .fetch_all(&mut *self.conn)
        .await?;
        let found = rows
            .into_iter()
            .map(|(id, core_type, kind, name, from, to, deleted)| {
                let (name, item) = match core_type {
                    Some(t) => (
                        name.unwrap_or_default(),
                        ItemType::Element(serde_json::from_value(Value::String(t))?),
                    ),
                    None => (
                        [from, kind, to].map(Option::unwrap_or_default).join(" "),
                        ItemType::Relation,
                    ),
                };
                Ok((RegisterItemId(id), (name, item, !deleted)))
            })
            .collect::<Outcome<_>>()?;
        let mut names = names(ids, records(), found);
        let named: Vec<Uuid> = record.record.records().iter().map(|(_, id)| id.0).collect();
        let named: Vec<(Uuid, Option<String>, bool)> = sqlx::query_as(
            "SELECT id, body->>'name', NOT deleted FROM register_runtime.planning WHERE team_id = $1 AND id = ANY($2)",
        )
        .bind(self.team.0)
        .bind(named)
        .fetch_all(&mut *self.conn)
        .await?;
        let named = named
            .into_iter()
            .map(|(id, name, live)| (RegisterItemId(id), (name.unwrap_or_default(), live)));
        names.extend(record_names(&record.record, named.collect()));
        let clashing: Vec<Value> = match record.record.kind() {
            PlanningKind::Principle => {
                sqlx::query_scalar(
                    "SELECT body FROM register_runtime.planning WHERE team_id = $1 AND record_kind = 'principle' AND NOT deleted \
                     AND body->'clashes' @> jsonb_build_array(jsonb_build_object('principle', $2::text))",
                )
                .bind(self.team.0)
                .bind(id.to_string())
                .fetch_all(&mut *self.conn)
                .await?
            }
            _ => Vec::new(),
        };
        let clashing = clashing
            .into_iter()
            .map(serde_json::from_value)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(PlanningDetail {
            record,
            children,
            names,
            clashed_by: clashed_by(id, clashing),
            conflict: None,
        })
    }

    async fn report(&mut self, req: ReportRequest) -> Outcome<ReportAnswer> {
        let plan = ReportPlan::parse(
            &ReportRequest {
                tier: Tier::Shared,
                ..req
            },
            self.today,
        )?;
        let mut inputs = ReportInputs {
            tier: Tier::Shared,
            today: self.today,
            elements: Vec::new(),
            relations: Vec::new(),
            declarations: self.declarations().await?,
            versions: Vec::new(),
            relation_versions: Vec::new(),
            differences: Vec::new(),
            planning: Vec::new(),
            unpublished: HashSet::new(),
            changed_at: HashMap::new(),
        };
        let rows: Vec<(String, Value)> = sqlx::query_as(
            "SELECT item_kind, body FROM register_runtime.items \
             WHERE team_id = $1 AND item_kind IN ('element','relation') AND NOT deleted ORDER BY id",
        )
        .bind(self.team.0)
        .fetch_all(&mut *self.conn)
        .await?;
        for (item_kind, body) in rows {
            if item_kind == "element" {
                inputs.elements.push(serde_json::from_value(body)?);
            } else {
                inputs.relations.push(serde_json::from_value(body)?);
            }
        }
        for core_type in plan.versions_of() {
            let versions = self.versions(*core_type).await?;
            inputs.versions.extend(versions);
        }
        if let Some(kind) = plan.relation_versions_of() {
            inputs.relation_versions = self.relation_versions(kind).await?;
        }
        if let Some((from, to)) = plan.changes_between() {
            inputs.differences = self.differences(from, to).await?;
        }
        if plan.reads_planning() {
            let (all, of) = match plan.assessments() {
                Assessments::All => (true, None),
                Assessments::Of(id) => (false, Some(id.0)),
                Assessments::None => (false, None),
            };
            let bodies: Vec<Value> = sqlx::query_scalar(
                "SELECT body FROM register_runtime.planning WHERE team_id = $1 AND NOT deleted \
                 AND ($2 OR record_kind NOT IN ('principle_assessment','principle_exception') OR subject_id = $3) ORDER BY id",
            )
            .bind(self.team.0)
            .bind(all)
            .bind(of)
            .fetch_all(&mut *self.conn)
            .await?;
            inputs.planning = bodies
                .into_iter()
                .map(serde_json::from_value)
                .collect::<Result<_, _>>()?;
        }
        if plan.reads_changed_at() {
            let rows: Vec<(Uuid, DateTime<Utc>)> = sqlx::query_as(
                "SELECT id, at FROM register_runtime.items WHERE team_id = $1 AND item_kind = 'element' AND NOT deleted",
            )
            .bind(self.team.0)
            .fetch_all(&mut *self.conn)
            .await?;
            inputs.changed_at = rows
                .into_iter()
                .map(|(id, at)| (RegisterItemId(id), at))
                .collect();
        }
        let (figures, truncated) = plan.run(&inputs)?;
        Ok(ReportAnswer {
            tier: Tier::Shared,
            revision: Some(self.revision),
            figures,
            truncated,
        })
    }

    /// Every recorded version of the live elements of `core_type`, oldest first.
    async fn versions(&mut self, core_type: CoreType) -> Outcome<Vec<RecordedVersion>> {
        let rows: Vec<(Value, DateTime<Utc>, Option<DateTime<Utc>>)> = sqlx::query_as(
            "SELECT body, recorded_at, recorded_to FROM ( \
               SELECT v.revision, v.body, v.recorded_at, v.replaced_at AS recorded_to \
                 FROM register_runtime.item_versions v JOIN register_runtime.items i ON i.team_id = v.team_id AND i.id = v.id \
                 WHERE i.team_id = $1 AND i.item_kind = 'element' AND i.core_type = $2 AND NOT i.deleted AND NOT v.deleted \
               UNION ALL \
               SELECT revision, body, at, NULL FROM register_runtime.items \
                 WHERE team_id = $1 AND item_kind = 'element' AND core_type = $2 AND NOT deleted \
             ) a ORDER BY recorded_at, revision",
        )
        .bind(self.team.0)
        .bind(core_type.as_str())
        .fetch_all(&mut *self.conn)
        .await?;
        rows.into_iter()
            .map(|(body, recorded_at, recorded_to)| {
                Ok(RecordedVersion {
                    element: serde_json::from_value(body)?,
                    recorded_at,
                    recorded_to,
                })
            })
            .collect()
    }

    /// Every recorded version of the live relations of `kind`, oldest first.
    async fn relation_versions(&mut self, kind: &str) -> Outcome<Vec<RecordedRelation>> {
        let rows: Vec<(Value, DateTime<Utc>, Option<DateTime<Utc>>)> = sqlx::query_as(
            "SELECT body, recorded_at, recorded_to FROM ( \
               SELECT v.revision, v.body, v.recorded_at, v.replaced_at AS recorded_to \
                 FROM register_runtime.item_versions v JOIN register_runtime.items i ON i.team_id = v.team_id AND i.id = v.id \
                 WHERE i.team_id = $1 AND i.item_kind = 'relation' AND i.rel_kind = $2 AND NOT i.deleted AND NOT v.deleted \
               UNION ALL \
               SELECT revision, body, at, NULL FROM register_runtime.items \
                 WHERE team_id = $1 AND item_kind = 'relation' AND rel_kind = $2 AND NOT deleted \
             ) a ORDER BY recorded_at, revision",
        )
        .bind(self.team.0)
        .bind(kind)
        .fetch_all(&mut *self.conn)
        .await?;
        rows.into_iter()
            .map(|(body, recorded_at, recorded_to)| {
                Ok(RecordedRelation {
                    relation: serde_json::from_value(body)?,
                    recorded_at,
                    recorded_to,
                })
            })
            .collect()
    }

    /// The elements and relations written after revision `from` and up to `to`, as each was at both.
    async fn differences(
        &mut self,
        from: SharedRevision,
        to: SharedRevision,
    ) -> Outcome<Vec<ItemDifference>> {
        let rows: Vec<(Uuid, String, Option<Value>, Option<Value>)> = sqlx::query_as(
            "WITH every AS ( \
               SELECT id, revision, body, deleted FROM register_runtime.items WHERE team_id = $1 \
               UNION ALL \
               SELECT id, revision, body, deleted FROM register_runtime.item_versions WHERE team_id = $1 \
               UNION ALL \
               SELECT id, revision, body, deleted FROM register_runtime.planning WHERE team_id = $1 \
               UNION ALL \
               SELECT id, revision, body, deleted FROM register_runtime.planning_versions WHERE team_id = $1 \
             ), kinds AS ( \
               SELECT id, item_kind FROM register_runtime.items WHERE team_id = $1 AND item_kind IN ('element','relation') \
               UNION ALL \
               SELECT id, record_kind FROM register_runtime.planning WHERE team_id = $1 \
             ), touched AS ( \
               SELECT i.id, i.item_kind FROM kinds i \
                 WHERE EXISTS (SELECT 1 FROM every e WHERE e.id = i.id AND e.revision > $2 AND e.revision <= $3) \
               ORDER BY i.id LIMIT $4 \
             ) SELECT t.id, t.item_kind, \
               (SELECT CASE WHEN e.deleted THEN NULL ELSE e.body END FROM every e \
                 WHERE e.id = t.id AND e.revision <= $2 ORDER BY e.revision DESC LIMIT 1), \
               (SELECT CASE WHEN e.deleted THEN NULL ELSE e.body END FROM every e \
                 WHERE e.id = t.id AND e.revision <= $3 ORDER BY e.revision DESC LIMIT 1) \
             FROM touched t ORDER BY t.id",
        )
        .bind(self.team.0)
        .bind(from.0)
        .bind(to.0)
        .bind(REPORT_ROWS as i64 + 1)
        .fetch_all(&mut *self.conn)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, item_kind, before, after)| ItemDifference {
                id: RegisterItemId(id),
                item_kind,
                before,
                after,
            })
            .collect())
    }
}

impl RegisterRuntime {
    /// `register_shared.read`.
    // spec: ordin-desktop/components/RegisterRuntime#register_shared.read
    // spec: ordin-desktop/components/RegisterRuntime#RRT_NOT_FOUND
    pub async fn read(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        request: RegisterRead,
    ) -> Outcome<RegisterReadAnswer> {
        let span = tracing::info_span!("register_runtime.read", team_id = %team);
        async {
            self.team.authorise(team, origin, TeamRole::Reader).await?;
            self.team.require_function(TeamFunction::Register).await?;
            let mut tx = snapshot(&self.pool).await?;
            let revision = revision(&mut tx, team).await?;
            let mut reader = Reader {
                conn: &mut tx,
                team,
                revision,
                today: crate::now().date_naive(),
            };
            let answer = match request {
                RegisterRead::Search(req) => RegisterReadOf::Search(reader.search(req).await?),
                RegisterRead::Get { id } => RegisterReadOf::Get(Box::new(reader.get(id).await?)),
                RegisterRead::Neighbours(req) => {
                    RegisterReadOf::Neighbours(reader.neighbours(req).await?)
                }
                RegisterRead::History { id, from, to } => {
                    RegisterReadOf::History(reader.history(id, from, to).await?)
                }
                RegisterRead::Report(req) => RegisterReadOf::Report(reader.report(req).await?),
                RegisterRead::ListPlanning(req) => {
                    RegisterReadOf::ListPlanning(reader.list_planning(req).await?)
                }
                RegisterRead::GetPlanning { id } => {
                    RegisterReadOf::GetPlanning(Box::new(reader.get_planning(id).await?))
                }
            };
            Ok(RegisterReadAnswer {
                tier: Tier::Shared,
                revision,
                answer,
            })
        }
        .instrument(span)
        .await
    }
}
