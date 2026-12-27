//! Search and neighbours on the local tier (RegisterService.md *Internal Logic* 3 and 8).
//!
//! The SQL is assembled from fixed fragments joined with `AND`; every value from a request is bound
//! as a parameter, never written into the statement.

use ordin_types::domain::register::query::{
    check_filters, page_size, FieldKind, FieldRef, Resolved, NEIGHBOUR_DEPTH_MAX, NEIGHBOUR_ROW_CAP,
};
use ordin_types::domain::register::Tier;
use ordin_types::paging::{Cursor, Page};
use ordin_types::RegisterItemId;
use serde_json::Value;

use sqlx::AssertSqlSafe;

use crate::error::RegisterError;
use crate::model::{
    Direction, ElementOut, Filter, FilterOp, NeighboursAnswer, NeighboursRequest, RegisterRead,
    RegisterReadOf, SearchRequest,
};
use crate::registers::Register;
use crate::shared::is_shared;
use crate::store;

/// Where a core field's value is in a `register_items` row.
fn core_expr(name: &str) -> &'static str {
    match name {
        "id" => "i.id",
        "name" => "json_extract(i.body, '$.name')",
        "description" => "json_extract(i.body, '$.description')",
        "subtype" => "json_extract(i.body, '$.subtype')",
        "owner_note" => "json_extract(i.body, '$.owner_note')",
        "status" => "json_extract(i.body, '$.status')",
        "core_type" => "i.core_type",
        "parent" => "json_extract(i.body, '$.parent')",
        "tags" => "",
        "criticality" => "i.criticality",
        "radar_ring" => "i.radar_ring",
        "radar_quadrant" => "i.radar_quadrant",
        "radar_note" => "json_extract(i.body, '$.radar_note')",
        "maturity_current" => "json_extract(i.body, '$.maturity_current')",
        "maturity_target" => "json_extract(i.body, '$.maturity_target')",
        "maturity_assessed_on" => "i.maturity_assessed_on",
        "maturity_note" => "json_extract(i.body, '$.maturity_note')",
        "business_fit" => "i.business_fit",
        "technical_fit" => "i.technical_fit",
        "fit_assessed_on" => "json_extract(i.body, '$.fit_assessed_on')",
        "fit_note" => "json_extract(i.body, '$.fit_note')",
        "start" => "i.start_date",
        "end" => "i.end_date",
        _ => "NULL",
    }
}

/// The SQL expression of a field and the JSON path it binds; the expression is fixed text.
fn expression(field: &FieldRef) -> (&'static str, Option<String>) {
    match field {
        FieldRef::Core(name) => (core_expr(name), None),
        FieldRef::LifecycleStart(phase) => (
            "(SELECT json_extract(p.value, '$.start') FROM json_each(i.body, '$.lifecycle') p WHERE json_extract(p.value, '$.phase') = ?)",
            Some(phase.clone()),
        ),
        FieldRef::Extra(key) => (
            "json_extract(i.body, ?)",
            Some(format!("$.extra.{key}.value")),
        ),
    }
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
        let (expr, path) = expression(&resolved.field);
        binds.extend(path.map(Bind::Text));
        expr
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

impl Register {
    /// Internal Logic 8, local tier.
    pub async fn search(&self, req: SearchRequest) -> Result<Page<ElementOut>, RegisterError> {
        if is_shared(req.tier) {
            return match self.read_shared(RegisterRead::Search(req)).await?.answer {
                RegisterReadOf::Search(page) => Ok(page),
                _ => Err(RegisterError::Store),
            };
        }
        let decls = self.declarations().await?;
        let resolved = check_filters(&req.filters, &req.types, &decls)?;
        let limit = page_size(req.limit);
        let mut parts: Vec<String> = vec![
            "i.item_kind = 'element'".into(),
            "i.state != 'removed'".into(),
        ];
        let mut binds: Vec<Bind> = vec![Bind::Text(self.id.to_string())];
        if !req.types.is_empty() {
            parts.push(format!(
                "i.core_type IN ({})",
                vec!["?"; req.types.len()].join(",")
            ));
            binds.extend(req.types.iter().map(|t| Bind::Text(t.as_str().into())));
        }
        if !req.states.is_empty() {
            // A changed relation belongs to the element it starts from: only elements are searched, and without
            // its element here the change set review could not show it.
            // spec: ordin-desktop/components/RegisterService#RGS-WR-6
            let marks = vec!["?"; req.states.len()].join(",");
            parts.push(format!(
                "(i.state IN ({marks}) OR EXISTS (SELECT 1 FROM register_items r WHERE r.register_id = i.register_id AND r.item_kind = 'relation' \
                 AND r.rel_from = i.id AND r.state IN ({marks})))"
            ));
            for _ in 0..2 {
                binds.extend(req.states.iter().map(|s| Bind::Text(s.as_str().into())));
            }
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
                "i.row IN (SELECT rowid FROM register_fts WHERE register_fts MATCH ?)".into(),
            );
            binds.push(Bind::Text(fts_phrase(text)));
        }
        for (filter, resolved) in req.filters.iter().zip(&resolved) {
            parts.push(fragment(filter, resolved, &mut binds)?);
        }
        if let Some(cursor) = &req.cursor {
            // A cursor this service did not issue is refused at `cursor`.
            // spec: ordin-desktop/components/RegisterService#RGS-WR-5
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
            "SELECT {} FROM register_items i WHERE i.register_id = ? AND {} ORDER BY i.id LIMIT {}",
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
        if is_shared(req.tier) {
            return match self
                .read_shared(RegisterRead::Neighbours(req))
                .await?
                .answer
            {
                RegisterReadOf::Neighbours(answer) => Ok(answer),
                _ => Err(RegisterError::Store),
            };
        }
        if !(1..=NEIGHBOUR_DEPTH_MAX).contains(&req.depth) {
            return Err(RegisterError::FilterOperator {
                at: "/depth".into(),
            });
        }
        let mut conn = self.inner.pool.acquire().await?;
        store::load(&mut conn, self.id, req.id)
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
        // Numbered parameters only: ?1 the item, ?2.. the kinds, then the depth and the register.
        let kinds = if req.kinds.is_empty() {
            String::new()
        } else {
            let marks: Vec<String> = (0..req.kinds.len())
                .map(|n| format!("?{}", n + 2))
                .collect();
            format!(" AND r.rel_kind IN ({})", marks.join(","))
        };
        let depth_mark = format!("?{}", req.kinds.len() + 2);
        let register = format!("?{}", req.kinds.len() + 3);
        let live = "r.item_kind = 'relation' AND r.state NOT IN ('deleted','removed')";
        let sql = format!(
            "WITH RECURSIVE walk(rel_id, node, depth) AS ( \
               SELECT r.id, {next0}, 1 FROM register_items r WHERE r.register_id = {register} AND {live} AND {step0}{kinds} \
               UNION \
               SELECT r.id, {next1}, w.depth + 1 FROM register_items r JOIN walk w ON {step1} \
               WHERE r.register_id = {register} AND w.depth < {depth_mark} AND {live}{kinds} ) \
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
        query = query.bind(i64::from(req.depth)).bind(self.id.to_string());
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
                self.id,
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
                self.id,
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
