//! Search and neighbours on the local tier (RegisterService.md *Internal Logic* 3 and 8).
//!
//! The SQL is assembled from fixed fragments joined with `AND`; every value from a request is bound
//! as a parameter, never written into the statement.

use ordin_types::domain::register::{CoreType, ExtraFieldDecl, ExtraFieldKind, Tier};
use ordin_types::paging::{Cursor, Page};
use ordin_types::RegisterItemId;
use serde_json::Value;

use sqlx::AssertSqlSafe;

use crate::error::RegisterError;
use crate::model::{
    Direction, ElementOut, Filter, FilterOp, NeighboursAnswer, NeighboursRequest, SearchRequest,
};
use crate::service::{tier_local, RegisterService};
use crate::store;

/// `register.neighbour_row_cap`.
pub(crate) const NEIGHBOUR_ROW_CAP: usize = 500;
const PAGE_DEFAULT: u32 = 50;
const PAGE_MAX: u32 = 200;

/// The kind of value a filterable field holds, which decides the operators it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FieldKind {
    Text,
    Choice,
    Date,
    Number,
    Tags,
    Boolean,
}

/// A filter field resolved to its SQL value expression; the expression is fixed text, and the
/// JSON path of an extra field is bound as a parameter.
pub(crate) struct Resolved {
    pub kind: FieldKind,
    pub expr: &'static str,
    pub path_bind: Option<String>,
}

const CORE: &[(&str, FieldKind, &str)] = &[
    ("name", FieldKind::Text, "json_extract(i.body, '$.name')"),
    (
        "description",
        FieldKind::Text,
        "json_extract(i.body, '$.description')",
    ),
    (
        "subtype",
        FieldKind::Text,
        "json_extract(i.body, '$.subtype')",
    ),
    (
        "owner_note",
        FieldKind::Text,
        "json_extract(i.body, '$.owner_note')",
    ),
    (
        "status",
        FieldKind::Choice,
        "json_extract(i.body, '$.status')",
    ),
    ("core_type", FieldKind::Choice, "i.core_type"),
    (
        "parent",
        FieldKind::Choice,
        "json_extract(i.body, '$.parent')",
    ),
    ("tags", FieldKind::Tags, ""),
    ("criticality", FieldKind::Choice, "i.criticality"),
    ("radar_ring", FieldKind::Choice, "i.radar_ring"),
    ("radar_quadrant", FieldKind::Choice, "i.radar_quadrant"),
    (
        "radar_note",
        FieldKind::Text,
        "json_extract(i.body, '$.radar_note')",
    ),
    (
        "maturity_current",
        FieldKind::Choice,
        "json_extract(i.body, '$.maturity_current')",
    ),
    (
        "maturity_target",
        FieldKind::Choice,
        "json_extract(i.body, '$.maturity_target')",
    ),
    (
        "maturity_assessed_on",
        FieldKind::Date,
        "i.maturity_assessed_on",
    ),
    (
        "maturity_note",
        FieldKind::Text,
        "json_extract(i.body, '$.maturity_note')",
    ),
    ("start", FieldKind::Date, "i.start_date"),
    ("end", FieldKind::Date, "i.end_date"),
];

const PHASES: &[&str] = &["plan", "phase_in", "active", "phase_out", "end_of_life"];

/// Internal Logic 3: a filter's field must be a core field, `extra.<key>` declared for one of the
/// requested types (any type when none is requested), or `lifecycle.<phase>`.
pub(crate) fn resolve_field(
    field: &str,
    types: &[CoreType],
    decls: &[ExtraFieldDecl],
) -> Option<Resolved> {
    if let Some((_, kind, expr)) = CORE.iter().find(|(name, _, _)| *name == field) {
        return Some(Resolved {
            kind: *kind,
            expr,
            path_bind: None,
        });
    }
    if let Some(phase) = field.strip_prefix("lifecycle.") {
        if PHASES.contains(&phase) {
            return Some(Resolved {
                kind: FieldKind::Date,
                expr: "(SELECT json_extract(p.value, '$.start') FROM json_each(i.body, '$.lifecycle') p WHERE json_extract(p.value, '$.phase') = ?)",
                path_bind: Some(phase.to_owned()),
            });
        }
        return None;
    }
    let key = field.strip_prefix("extra.")?;
    let decl = decls
        .iter()
        .find(|d| d.key.0 == key && (types.is_empty() || types.contains(&d.core_type)))?;
    let kind = match decl.kind {
        ExtraFieldKind::String => FieldKind::Text,
        ExtraFieldKind::Enum => FieldKind::Choice,
        ExtraFieldKind::Number => FieldKind::Number,
        ExtraFieldKind::Date => FieldKind::Date,
        ExtraFieldKind::Boolean => FieldKind::Boolean,
    };
    Some(Resolved {
        kind,
        expr: "json_extract(i.body, ?)",
        path_bind: Some(format!("$.extra.{key}.value")),
    })
}

/// Internal Logic 3: the operator must fit the field's kind.
pub(crate) fn operator_fits(kind: FieldKind, op: FilterOp) -> bool {
    match op {
        FilterOp::Equals | FilterOp::OneOf => kind != FieldKind::Tags || op == FilterOp::OneOf,
        FilterOp::Contains => matches!(kind, FieldKind::Text | FieldKind::Tags),
        FilterOp::Before | FilterOp::After => matches!(kind, FieldKind::Date | FieldKind::Number),
    }
}

/// Checks every filter of a request; the error names the filter's position.
pub(crate) fn check_filters(
    filters: &[Filter],
    types: &[CoreType],
    decls: &[ExtraFieldDecl],
) -> Result<Vec<Resolved>, RegisterError> {
    filters
        .iter()
        .enumerate()
        .map(|(n, filter)| {
            let resolved = resolve_field(&filter.field, types, decls).ok_or_else(|| {
                RegisterError::FilterFieldUnknown {
                    at: format!("/filters/{n}/field"),
                }
            })?;
            if !operator_fits(resolved.kind, filter.op) {
                return Err(RegisterError::FilterOperator {
                    at: format!("/filters/{n}/op"),
                });
            }
            Ok(resolved)
        })
        .collect()
}

/// A bound value: text, number or boolean, as SQLite compares it with `json_extract`.
#[derive(Debug, Clone)]
pub(crate) enum Bind {
    Text(String),
    Number(f64),
    Int(i64),
}

fn scalar(value: &Value) -> Bind {
    match value {
        Value::String(s) => Bind::Text(s.clone()),
        Value::Number(n) => n
            .as_i64()
            .map_or_else(|| Bind::Number(n.as_f64().unwrap_or(0.0)), Bind::Int),
        Value::Bool(b) => Bind::Int(i64::from(*b)),
        other => Bind::Text(other.to_string()),
    }
}

/// One `AND` fragment for one filter, with its binds in order.
fn fragment(
    filter: &Filter,
    resolved: &Resolved,
    binds: &mut Vec<Bind>,
) -> Result<String, RegisterError> {
    let at = || RegisterError::FilterOperator {
        at: filter.field.to_string(),
    };
    if resolved.kind == FieldKind::Tags {
        return match (filter.op, &filter.value) {
            (FilterOp::Contains, Value::String(tag)) => {
                binds.push(Bind::Text(tag.clone()));
                Ok("EXISTS (SELECT 1 FROM json_each(i.body, '$.tags') t WHERE t.value = ?)".into())
            }
            (FilterOp::OneOf, Value::Array(tags)) if !tags.is_empty() => {
                let marks = vec!["?"; tags.len()].join(",");
                binds.extend(tags.iter().map(scalar));
                Ok(format!("EXISTS (SELECT 1 FROM json_each(i.body, '$.tags') t WHERE t.value IN ({marks}))"))
            }
            _ => Err(at()),
        };
    }
    let push_expr = |binds: &mut Vec<Bind>| {
        if let Some(path) = &resolved.path_bind {
            binds.push(Bind::Text(path.clone()));
        }
        resolved.expr
    };
    let sql = match (filter.op, &filter.value) {
        (FilterOp::Equals, value) => {
            let expr = push_expr(binds);
            binds.push(scalar(value));
            format!("{expr} = ?")
        }
        (FilterOp::OneOf, Value::Array(values)) if !values.is_empty() => {
            let expr = push_expr(binds);
            binds.extend(values.iter().map(scalar));
            format!("{expr} IN ({})", vec!["?"; values.len()].join(","))
        }
        (FilterOp::Contains, Value::String(part)) => {
            let expr = push_expr(binds);
            binds.push(Bind::Text(part.clone()));
            format!("instr({expr}, ?) > 0")
        }
        (FilterOp::Before, value) => {
            let expr = push_expr(binds);
            binds.push(scalar(value));
            format!("{expr} < ?")
        }
        (FilterOp::After, value) => {
            let expr = push_expr(binds);
            binds.push(scalar(value));
            format!("{expr} > ?")
        }
        _ => return Err(at()),
    };
    Ok(sql)
}

/// FTS5 string form of the search text: one quoted phrase, with inner quotes doubled.
fn fts_phrase(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

impl RegisterService {
    /// Internal Logic 8, local tier.
    pub async fn search(&self, req: SearchRequest) -> Result<Page<ElementOut>, RegisterError> {
        tier_local(req.tier)?;
        if req.filters.len() > 10 {
            return Err(RegisterError::FilterFieldUnknown {
                at: "/filters".into(),
            });
        }
        let decls = self.declarations().await?;
        let resolved = check_filters(&req.filters, &req.types, &decls)?;
        let limit = match req.limit {
            0 => PAGE_DEFAULT,
            n => n.min(PAGE_MAX),
        };
        let mut parts: Vec<String> = vec![
            "i.item_kind = 'element'".into(),
            "i.state != 'removed'".into(),
        ];
        let mut binds: Vec<Bind> = Vec::new();
        if !req.types.is_empty() {
            parts.push(format!(
                "i.core_type IN ({})",
                vec!["?"; req.types.len()].join(",")
            ));
            binds.extend(req.types.iter().map(|t| Bind::Text(t.as_str().into())));
        }
        if !req.states.is_empty() {
            parts.push(format!(
                "i.state IN ({})",
                vec!["?"; req.states.len()].join(",")
            ));
            binds.extend(req.states.iter().map(|s| Bind::Text(s.as_str().into())));
        }
        if let Some(status) = req.status {
            parts.push("json_extract(i.body, '$.status') = ?".into());
            binds.push(Bind::Text(
                serde_json::to_value(status)?
                    .as_str()
                    .unwrap_or_default()
                    .into(),
            ));
        }
        if let Some(phase) = req.phase {
            // The current phase: the latest phase that has started by today.
            parts.push(
                "(SELECT json_extract(p.value, '$.phase') FROM json_each(i.body, '$.lifecycle') p \
                 WHERE json_extract(p.value, '$.start') <= ? ORDER BY json_extract(p.value, '$.start') DESC LIMIT 1) = ?"
                    .into(),
            );
            binds.push(Bind::Text(self.today().to_string()));
            binds.push(Bind::Text(phase.as_str().into()));
        }
        if let Some(tag) = &req.tag {
            parts.push(
                "EXISTS (SELECT 1 FROM json_each(i.body, '$.tags') t WHERE t.value = ?)".into(),
            );
            binds.push(Bind::Text(tag.clone()));
        }
        if let Some(text) = req.text.as_deref().filter(|t| !t.is_empty()) {
            parts.push(
                "i.rowid IN (SELECT rowid FROM register_fts WHERE register_fts MATCH ?)".into(),
            );
            binds.push(Bind::Text(fts_phrase(text)));
        }
        for (filter, resolved) in req.filters.iter().zip(&resolved) {
            parts.push(fragment(filter, resolved, &mut binds)?);
        }
        if let Some(cursor) = &req.cursor {
            // SPEC-GAP-9: the error table has no code for a cursor this service did not issue; it is
            // refused as an operator that does not fit, at `cursor`.
            let cursor: Cursor =
                serde_json::from_value(Value::String(cursor.clone())).map_err(|_| {
                    RegisterError::FilterOperator {
                        at: "cursor".into(),
                    }
                })?;
            let last: String = cursor.decode().map_err(|_| RegisterError::FilterOperator {
                at: "cursor".into(),
            })?;
            parts.push("i.id > ?".into());
            binds.push(Bind::Text(last));
        }
        let sql = format!(
            "SELECT {} FROM register_items i WHERE {} ORDER BY i.id LIMIT {}",
            store_columns(),
            parts.join(" AND "),
            limit + 1
        );
        let mut query = sqlx::query_as::<_, StoreRow>(AssertSqlSafe(sql));
        for bind in binds {
            query = match bind {
                Bind::Text(t) => query.bind(t),
                Bind::Number(n) => query.bind(n),
                Bind::Int(n) => query.bind(n),
            };
        }
        let mut rows: Vec<store::ItemRow> = query
            .fetch_all(&self.inner.pool)
            .await?
            .into_iter()
            .map(store::from_row)
            .collect::<Result<_, _>>()?;
        let next_cursor = if rows.len() > limit as usize {
            rows.truncate(limit as usize);
            rows.last().map(|row| Cursor::encode(&row.id.to_string()))
        } else {
            None
        };
        let mut items = Vec::with_capacity(rows.len());
        for row in &rows {
            items.push(self.element_out(row, self.links(row.id).await?)?);
        }
        tracing::info!(
            register.action = "search",
            register.tier = "local",
            register.items = items.len(),
            "register.read"
        );
        Ok(Page { items, next_cursor })
    }

    /// Internal Logic 8: a recursive walk over `register_relations` from the item, at most 500 rows.
    pub async fn neighbours(
        &self,
        req: NeighboursRequest,
    ) -> Result<NeighboursAnswer, RegisterError> {
        tier_local(req.tier)?;
        if !(1..=3).contains(&req.depth) {
            return Err(RegisterError::FilterOperator {
                at: "/depth".into(),
            });
        }
        let mut conn = self.inner.pool.acquire().await?;
        store::load(&mut conn, req.id)
            .await?
            .filter(|r| r.state.live())
            .ok_or(RegisterError::NotFound)?;
        drop(conn);
        let (step, next) = match req.direction {
            Direction::Out => ("r.rel_from = {node}", "r.rel_to"),
            Direction::In => ("r.rel_to = {node}", "r.rel_from"),
            Direction::Both => (
                "(r.rel_from = {node} OR r.rel_to = {node})",
                "CASE WHEN r.rel_from = {node} THEN r.rel_to ELSE r.rel_from END",
            ),
        };
        // Numbered parameters only: ?1 the item, ?2.. the kinds, then the depth.
        let kinds = if req.kinds.is_empty() {
            String::new()
        } else {
            let marks: Vec<String> = (0..req.kinds.len())
                .map(|n| format!("?{}", n + 2))
                .collect();
            format!(" AND r.rel_kind IN ({})", marks.join(","))
        };
        let depth_mark = format!("?{}", req.kinds.len() + 2);
        let live = "r.item_kind = 'relation' AND r.state NOT IN ('deleted','removed')";
        let sql = format!(
            "WITH RECURSIVE walk(rel_id, node, depth) AS ( \
               SELECT r.id, {next0}, 1 FROM register_items r WHERE {live} AND {step0}{kinds} \
               UNION \
               SELECT r.id, {next1}, w.depth + 1 FROM register_items r JOIN walk w ON {step1} \
               WHERE w.depth < {depth_mark} AND {live}{kinds} ) \
             SELECT rel_id FROM (SELECT rel_id, min(depth) AS d FROM walk GROUP BY rel_id) ORDER BY d, rel_id LIMIT {cap}",
            next0 = next.replace("{node}", "?1"),
            step0 = step.replace("{node}", "?1"),
            next1 = next.replace("{node}", "w.node"),
            step1 = step.replace("{node}", "w.node"),
            cap = NEIGHBOUR_ROW_CAP + 1,
        );
        let mut query = sqlx::query_as::<_, (String,)>(AssertSqlSafe(sql)).bind(req.id.to_string());
        for kind in &req.kinds {
            query = query.bind(&kind.0);
        }
        query = query.bind(i64::from(req.depth));
        let mut ids: Vec<String> = query
            .fetch_all(&self.inner.pool)
            .await?
            .into_iter()
            .map(|(id,)| id)
            .collect();
        let truncated = ids.len() > NEIGHBOUR_ROW_CAP;
        ids.truncate(NEIGHBOUR_ROW_CAP);
        let mut relations = Vec::with_capacity(ids.len());
        let mut ends: Vec<RegisterItemId> = Vec::new();
        for chunk in ids.chunks(400) {
            let marks = vec!["?"; chunk.len()].join(",");
            let rows = store::load_many(
                &self.inner.pool,
                &format!("id IN ({marks}) ORDER BY id"),
                chunk,
            )
            .await?;
            for row in rows {
                let out = self.relation_out(&row)?;
                for end in [out.relation.from, out.relation.to] {
                    if end != req.id && !ends.contains(&end) {
                        ends.push(end);
                    }
                }
                relations.push(out);
            }
        }
        let order: std::collections::HashMap<&String, usize> =
            ids.iter().enumerate().map(|(n, id)| (id, n)).collect();
        relations.sort_by_key(|r| {
            order
                .get(&r.relation.id.to_string())
                .copied()
                .unwrap_or(usize::MAX)
        });
        let mut elements = Vec::with_capacity(ends.len());
        let end_ids: Vec<String> = ends.iter().map(ToString::to_string).collect();
        for chunk in end_ids.chunks(400) {
            let marks = vec!["?"; chunk.len()].join(",");
            for row in store::load_many(
                &self.inner.pool,
                &format!("id IN ({marks}) ORDER BY id"),
                chunk,
            )
            .await?
            {
                elements.push(self.element_out(&row, Vec::new())?);
            }
        }
        Ok(NeighboursAnswer {
            tier: Tier::Local,
            revision: None,
            relations,
            elements,
            truncated,
        })
    }
}

type StoreRow = (
    String,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    String,
    String,
    Option<i64>,
    i64,
    String,
);

fn store_columns() -> String {
    store::ITEM_COLUMNS
        .split(", ")
        .map(|c| format!("i.{c}"))
        .collect::<Vec<_>>()
        .join(", ")
}
