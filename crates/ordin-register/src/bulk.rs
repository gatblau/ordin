//! Deleting many items in one step, and the declared extra fields (RegisterService.md RGS-IO-4 and
//! RGS-IO-6).

use std::collections::{HashMap, HashSet};

use ordin_types::domain::register::planning::{PlanningKind, PlanningRecord, TargetState};
use ordin_types::domain::register::{
    rules, CoreType, DraftState, ExtraFieldDecl, ExtraValue, FieldKey,
};
use ordin_types::{RegisterId, RegisterItemId};
use serde_json::json;
use sqlx::{AssertSqlSafe, Sqlite, SqliteConnection, Transaction};

use crate::error::RegisterError;
use crate::model::{DeleteCount, DeleteWhat, FieldUse};
use crate::planning::{self, PlanningRow};
use crate::registers::Register;
use crate::store::{self, Event, ItemRow, Stored};

/// The most ids one request names.
const IDS_MAX: usize = 2_000;

/// What a deletion takes, with everything that goes with it.
struct Doomed {
    items: Vec<ItemRow>,
    planning: Vec<PlanningRow>,
}

impl Doomed {
    fn count(&self) -> DeleteCount {
        let of = |kind: &str| self.items.iter().filter(|r| r.item_kind == kind).count();
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        DeleteCount {
            elements: count(of("element")),
            relations: count(of("relation")),
            planning: count(self.planning.len()),
            fields: count(of("field_decl")),
        }
    }

    fn states(&self) -> impl Iterator<Item = Stored> + '_ {
        let planning = self.planning.iter().map(|r| r.state);
        self.items.iter().map(|r| r.state).chain(planning)
    }
}

async fn doomed(
    conn: &mut SqliteConnection,
    register: RegisterId,
    what: &DeleteWhat,
) -> Result<Doomed, RegisterError> {
    let items =
        store::load_many(&mut *conn, register, "state != 'removed' ORDER BY id", &[]).await?;
    let records = planning::load_many(&mut *conn, register, "state != 'removed'", &[]).await?;
    let mut taken: HashSet<RegisterItemId> = HashSet::new();
    match what {
        DeleteWhat::Items { ids } => {
            if ids.is_empty() || ids.len() > IDS_MAX {
                return Err(RegisterError::CoreFieldValue { at: "ids".into() });
            }
            let known: HashSet<RegisterItemId> = items
                .iter()
                .map(|r| r.id)
                .chain(records.iter().map(|r| r.record.id()))
                .collect();
            if ids.iter().any(|id| !known.contains(id)) {
                return Err(RegisterError::NotFound);
            }
            taken.extend(ids);
        }
        DeleteWhat::Kinds {
            types,
            targets,
            patterns,
        } => {
            let named = |t: &str| types.iter().any(|wanted| wanted.as_str() == t);
            let elements = items.iter().filter(|r| r.item_kind == "element");
            taken.extend(
                elements
                    .filter(|r| r.core_type.as_deref().is_some_and(named))
                    .map(|r| r.id),
            );
            taken.extend(records.iter().map(|r| &r.record).filter_map(|r| {
                let wanted = match r.kind() {
                    PlanningKind::Target => *targets,
                    PlanningKind::Pattern => *patterns,
                    _ => false,
                };
                wanted.then(|| r.id())
            }));
        }
        DeleteWhat::Everything => {
            taken.extend(items.iter().map(|r| r.id));
            taken.extend(records.iter().map(|r| r.record.id()));
        }
    }

    // A relation goes with either of its ends, and a record with those it is a part of.
    let ends = |r: &ItemRow| {
        [&r.rel_from, &r.rel_to].into_iter().any(|end| {
            end.as_deref()
                .and_then(|id| RegisterItemId::parse(id).ok())
                .is_some_and(|id| taken.contains(&id))
        })
    };
    let items: Vec<ItemRow> = items
        .iter()
        .filter(|r| r.state.live() && (taken.contains(&r.id) || ends(r)))
        .cloned()
        .collect();
    let mut order: Vec<&PlanningRow> = records.iter().filter(|r| r.state.live()).collect();
    order.sort_by_key(|r| r.record.kind().depth());
    let mut planning = Vec::new();
    for row in order {
        let with = row.record.goes_with();
        if taken.contains(&row.record.id()) || with.iter().any(|id| taken.contains(id)) {
            taken.insert(row.record.id());
            planning.push(row.clone());
        }
    }

    // What an agreement fixes is not taken from under it, one line at a time.
    // spec: ordin-desktop/components/RegisterService#RGS-TP-7
    let agreed: HashSet<RegisterItemId> = records
        .iter()
        .filter(|r| r.state.live() && !taken.contains(&r.record.id()))
        .filter(
            |r| matches!(&r.record, PlanningRecord::Target(t) if t.state == TargetState::Agreed),
        )
        .map(|r| r.record.id())
        .collect();
    let of_agreed = |r: &PlanningRow| {
        r.record.kind() == PlanningKind::TargetLine
            && r.record
                .parent()
                .is_some_and(|target| agreed.contains(&target))
    };
    if planning.iter().any(of_agreed) {
        return Err(RegisterError::TargetAgreed);
    }

    // A field goes only when no element that stays holds a value for it.
    // spec: ordin-desktop/components/RegisterService#RGS-IO-6
    let gone: HashSet<RegisterItemId> = items.iter().map(|r| r.id).collect();
    for field in items.iter().filter(|r| r.item_kind == "field_decl") {
        let decl: ExtraFieldDecl = serde_json::from_str(&field.body)?;
        let held: Vec<String> = sqlx::query_scalar(
            "SELECT id FROM register_items WHERE register_id = ? AND item_kind = 'element' AND core_type = ? \
             AND state NOT IN ('deleted','removed') AND EXISTS (SELECT 1 FROM json_each(body, '$.extra') e WHERE e.key = ?)",
        )
        .bind(register.to_string())
        .bind(decl.core_type.as_str())
        .bind(&decl.key.0)
        .fetch_all(&mut *conn)
        .await?;
        let stays = |id: &String| RegisterItemId::parse(id).is_ok_and(|id| !gone.contains(&id));
        if held.iter().any(stays) {
            return Err(RegisterError::FieldInUse);
        }
    }
    Ok(Doomed { items, planning })
}

/// Moves rows of one table to the states their deletion gives them.
async fn mark(
    tx: &mut Transaction<'_, Sqlite>,
    register: RegisterId,
    table: &str,
    rows: impl Iterator<Item = (RegisterItemId, Stored)>,
    at: &str,
) -> Result<(), RegisterError> {
    let mut to: HashMap<&'static str, Vec<RegisterItemId>> = HashMap::new();
    for (id, from) in rows {
        let state = store::transition(Some(from), Event::LocalDelete)?;
        to.entry(state.as_str()).or_default().push(id);
    }
    for (state, ids) in to {
        sqlx::query(AssertSqlSafe(format!(
            "UPDATE {table} SET state = ?, updated_at = ? WHERE register_id = ? AND id IN (SELECT value FROM json_each(?))"
        )))
        .bind(state)
        .bind(at)
        .bind(register.to_string())
        .bind(serde_json::to_string(&ids)?)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

impl Register {
    /// What [`Register::delete_many`] would delete.
    // spec: ordin-desktop/components/RegisterService#RGS-IO-4
    pub async fn count_deletion(&self, what: DeleteWhat) -> Result<DeleteCount, RegisterError> {
        let mut tx = self.inner.pool.begin().await?;
        Ok(doomed(&mut tx, self.id, &what).await?.count())
    }

    /// Deletes what `what` names with what goes with it, when it is still what `expect` counted.
    // spec: ordin-desktop/components/RegisterService#RGS-IO-4
    pub async fn delete_many(
        &self,
        what: DeleteWhat,
        expect: DeleteCount,
    ) -> Result<DeleteCount, RegisterError> {
        let writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        if let DeleteWhat::Items { ids } = &what {
            let named: Vec<_> = ids.iter().map(|id| ("ids".to_owned(), *id)).collect();
            self.held_elsewhere(&mut tx, &named).await?;
        }
        let doomed = doomed(&mut tx, self.id, &what).await?;
        let count = doomed.count();
        if count != expect {
            return Err(RegisterError::VersionStale);
        }
        let conflicting = Stored::Draft(DraftState::Conflicting);
        if doomed.states().any(|state| state == conflicting) {
            let items = doomed.items.iter().map(|r| (r.id, r.state));
            let planning = doomed.planning.iter().map(|r| (r.record.id(), r.state));
            let conflicts = items
                .chain(planning)
                .filter(|(_, state)| *state == conflicting)
                .map(|(id, _)| id)
                .collect();
            return Err(RegisterError::ConflictsUnresolved { conflicts });
        }
        let at = self.now().to_wire();
        let items = doomed.items.iter().map(|r| (r.id, r.state));
        mark(&mut tx, self.id, "register_items", items, &at).await?;
        let planning = doomed.planning.iter().map(|r| (r.record.id(), r.state));
        mark(&mut tx, self.id, "register_planning", planning, &at).await?;
        tx.commit().await?;
        drop(writer);
        self.withdraw_cards().await?;
        self.refresh_decls().await?;
        tracing::info!(
            register.action = "delete_many",
            register.tier = "local",
            elements = count.elements,
            relations = count.relations,
            planning = count.planning,
            fields = count.fields,
            "register.written"
        );
        self.event("register_deleted_many", json!(count)).await;
        Ok(count)
    }

    /// Every declared extra field, by core type then label.
    // spec: ordin-desktop/components/RegisterService#RGS-IO-6
    pub async fn field_use(&self) -> Result<Vec<FieldUse>, RegisterError> {
        let held: Vec<(String, String, i64)> = sqlx::query_as(
            "SELECT i.core_type, e.key, count(*) FROM register_items i, json_each(i.body, '$.extra') e \
             WHERE i.register_id = ? AND i.item_kind = 'element' AND i.state NOT IN ('deleted','removed') GROUP BY i.core_type, e.key",
        )
        .bind(self.id.to_string())
        .fetch_all(&self.inner.pool)
        .await?;
        let held: HashMap<(String, String), i64> =
            held.into_iter().map(|(t, key, n)| ((t, key), n)).collect();
        let mut decls = self.declarations().await?;
        decls.sort_by(|a, b| (a.core_type, &a.label, &a.key).cmp(&(b.core_type, &b.label, &b.key)));
        Ok(decls
            .into_iter()
            .map(|decl| {
                let key = (decl.core_type.as_str().to_owned(), decl.key.0.clone());
                let elements = held.get(&key).copied().unwrap_or(0);
                FieldUse {
                    decl,
                    elements: u32::try_from(elements).unwrap_or(u32::MAX),
                }
            })
            .collect())
    }

    /// Removes a declared extra field that no live element holds a value for.
    // spec: ordin-desktop/components/RegisterService#RGS-IO-6
    // spec: ordin-desktop/components/RegisterService#RGS_FIELD_IN_USE
    pub async fn remove_field(
        &self,
        core_type: CoreType,
        key: FieldKey,
    ) -> Result<(), RegisterError> {
        let writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        let row = self
            .declaration_of(&mut tx, core_type, &key)
            .await?
            .filter(|r| r.state.live())
            .ok_or(RegisterError::NotFound)?;
        if !held_values(&mut tx, self.id, core_type, &key)
            .await?
            .is_empty()
        {
            return Err(RegisterError::FieldInUse);
        }
        let state = self.delete_in(&mut tx, row.id).await?;
        tx.commit().await?;
        drop(writer);
        self.withdraw_cards().await?;
        self.refresh_decls().await?;
        self.event(
            "register_changed",
            json!({ "id": row.id, "state": state.as_str() }),
        )
        .await;
        Ok(())
    }

    /// True when a live element holds a value that `decl` does not allow.
    pub(crate) async fn misfits(
        &self,
        conn: &mut SqliteConnection,
        decl: &ExtraFieldDecl,
    ) -> Result<bool, RegisterError> {
        let held = held_values(conn, self.id, decl.core_type, &decl.key).await?;
        Ok(held.iter().any(|value| !rules::fits(decl, value)))
    }
}

/// The different values the live elements of `core_type` hold for `key`.
async fn held_values(
    conn: &mut SqliteConnection,
    register: RegisterId,
    core_type: CoreType,
    key: &FieldKey,
) -> Result<Vec<ExtraValue>, RegisterError> {
    let values: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT e.value FROM register_items i, json_each(i.body, '$.extra') e \
         WHERE i.register_id = ? AND i.item_kind = 'element' AND i.core_type = ? AND i.state NOT IN ('deleted','removed') AND e.key = ?",
    )
    .bind(register.to_string())
    .bind(core_type.as_str())
    .bind(&key.0)
    .fetch_all(conn)
    .await?;
    values
        .iter()
        .map(|v| serde_json::from_str(v).map_err(RegisterError::from))
        .collect()
}
