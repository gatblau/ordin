//! `RefuseOnStaleBase`, the register's conflict policy (RegisterRuntime.md *Internal Logic* 2 to 4 and
//! 7): the whole change set is checked before anything is written, and one stale base refuses it.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use ordin_team_server::{ConflictPolicy, PolicyRefusal};
use ordin_types::domain::register::planning::{
    self, ItemType, PlanningContext, PlanningKind, PlanningRecord, PrincipleState, TargetLine,
    TargetState,
};
use ordin_types::domain::register::{
    check_relation, rules, CoreType, Element, ExtraFieldDecl, LiveRelation, Provenance,
    RegisterRefusal, Relation, RelationEnd, TeamChangeSet, TeamFunction, TeamRevision, WAITS_FOR,
};
use ordin_types::{RegisterItemId, TeamId, TeamItemId};
use serde_json::{Map, Value};
use sqlx::PgConnection;
use tracing::Instrument as _;
use uuid::Uuid;

use crate::error::{refused, store, INPUT_INVALID};

pub(crate) struct RefuseOnStaleBase;

/// What one change asks for, before its fields are checked.
enum Asked {
    Element(Map<String, Value>),
    Relation(Map<String, Value>),
    Planning(Map<String, Value>),
    Declaration(Value),
    Delete,
}

struct Change {
    id: RegisterItemId,
    base: Option<i64>,
    asked: Asked,
}

/// A checked change, ready to write.
enum Checked {
    Element(Element),
    Relation(Relation),
    Planning(PlanningRecord),
    Declaration(ExtraFieldDecl),
    Delete,
}

/// The current row of an item the change set names.
struct Current {
    revision: i64,
    /// `element`, `relation` or `field_decl`, or the kind of the planning record.
    item_kind: String,
    core_type: Option<String>,
}

impl Current {
    fn planning(&self) -> bool {
        PlanningKind::parse(&self.item_kind).is_some()
    }
}

fn unreadable() -> PolicyRefusal {
    PolicyRefusal::of(INPUT_INVALID, Vec::new())
}

/// Reads the changes of the set. The content is a register change whose id is the item's.
fn read_changes(cs: &TeamChangeSet) -> Result<Vec<Change>, PolicyRefusal> {
    let mut seen = HashSet::new();
    cs.changes
        .iter()
        .map(|change| {
            let content = change.content.as_ref().ok_or_else(unreadable)?;
            let fields = |name: &str| content.get(name).and_then(Value::as_object).cloned();
            let own_id = |fields: &Map<String, Value>| {
                fields.get("id").and_then(Value::as_str) == Some(&change.item_id.to_string())
            };
            let asked = match (
                content.get("op").and_then(Value::as_str),
                change.item_kind.as_str(),
            ) {
                (Some("upsert_element"), "element") => fields("element")
                    .filter(own_id)
                    .map(Asked::Element)
                    .ok_or_else(unreadable)?,
                (Some("upsert_relation"), "relation") => fields("relation")
                    .filter(own_id)
                    .map(Asked::Relation)
                    .ok_or_else(unreadable)?,
                (Some("upsert_planning"), "planning") => fields("record")
                    .filter(own_id)
                    .map(Asked::Planning)
                    .ok_or_else(unreadable)?,
                (Some("declare_field"), "field_decl") => Asked::Declaration(
                    content
                        .get("decl")
                        .cloned()
                        .filter(|decl| declaration_id_of(decl) == Some(change.item_id.0))
                        .ok_or_else(unreadable)?,
                ),
                (Some("delete"), "delete") => {
                    if content.get("id").and_then(Value::as_str)
                        != Some(&change.item_id.to_string())
                    {
                        return Err(unreadable());
                    }
                    Asked::Delete
                }
                _ => return Err(unreadable()),
            };
            // A set that names one item twice is refused as unreadable: its second change could only build on
            // the first, which has no revision yet.
            // spec: ordin-desktop/components/RegisterRuntime#RRT-WR-2
            if !seen.insert(change.item_id) {
                return Err(unreadable());
            }
            Ok(Change {
                id: RegisterItemId(change.item_id.0),
                base: content.get("base").and_then(Value::as_i64),
                asked,
            })
        })
        .collect()
}

fn declaration_id_of(decl: &Value) -> Option<Uuid> {
    let text = |name: &str| decl.get(name).and_then(Value::as_str);
    Some(rules::declaration_id(text("core_type")?, text("key")?).0)
}

fn core_type(raw: &str) -> Option<CoreType> {
    CoreType::ALL.into_iter().find(|t| t.as_str() == raw)
}

/// The shared register's live elements, as the checks of parents and relation ends need them, with the
/// change set applied on top.
struct Elements(HashMap<RegisterItemId, (CoreType, Option<RegisterItemId>)>);

impl Elements {
    async fn load(conn: &mut PgConnection, team: TeamId) -> Result<Elements, PolicyRefusal> {
        let rows: Vec<(Uuid, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT id, core_type, body->>'parent' FROM register_runtime.items \
             WHERE team_id = $1 AND item_kind = 'element' AND NOT deleted",
        )
        .bind(team.0)
        .fetch_all(conn)
        .await
        .map_err(store)?;
        Ok(Elements(
            rows.into_iter()
                .filter_map(|(id, t, parent)| {
                    let parent = parent.and_then(|p| RegisterItemId::parse(&p).ok());
                    Some((RegisterItemId(id), (core_type(&t?)?, parent)))
                })
                .collect(),
        ))
    }

    fn parents_of(&self, core_type: CoreType) -> HashMap<RegisterItemId, Option<RegisterItemId>> {
        self.0
            .iter()
            .filter(|(_, (t, _))| *t == core_type)
            .map(|(id, (_, parent))| (*id, *parent))
            .collect()
    }
}

/// Internal Logic 2: every change against the model rules, before any write. The first kind of failure
/// found refuses the set: broken rules, then missing relation ends.
// spec: ordin-desktop/components/RegisterRuntime#RRT_INVALID
// spec: ordin-desktop/components/RegisterRuntime#RRT_RELATION_END_MISSING
async fn validate(
    conn: &mut PgConnection,
    team: TeamId,
    changes: &[Change],
    current: &HashMap<RegisterItemId, Current>,
) -> Result<Vec<Checked>, PolicyRefusal> {
    let mut invalid: Vec<(RegisterItemId, &'static str)> = Vec::new();
    let mut missing: Vec<(RegisterItemId, &'static str)> = Vec::new();

    // An item keeps its kind: a relation written over an element would leave a row that is neither. An
    // element's kind is checked with its type below.
    // spec: ordin-desktop/components/RegisterRuntime#RRT-WR-6
    // spec: ordin-desktop/components/RegisterRuntime#RRT-TP-1
    for change in changes {
        let Some(row) = current.get(&change.id) else {
            continue;
        };
        let same = match &change.asked {
            Asked::Relation(_) => row.item_kind == "relation",
            Asked::Declaration(_) => row.item_kind == "field_decl",
            Asked::Planning(fields) => {
                fields.get("kind").and_then(Value::as_str) == Some(&row.item_kind)
            }
            Asked::Element(_) => !row.planning(),
            Asked::Delete => true,
        };
        if !same {
            invalid.push((change.id, RegisterRefusal::NotFound.code()));
        }
    }

    // The declarations: the team's own, then the set's.
    let stored: Vec<(Uuid, Value)> = sqlx::query_as(
        "SELECT id, body FROM register_runtime.items \
         WHERE team_id = $1 AND item_kind = 'field_decl' AND NOT deleted",
    )
    .bind(team.0)
    .fetch_all(&mut *conn)
    .await
    .map_err(store)?;
    let mut declarations: HashMap<RegisterItemId, ExtraFieldDecl> = stored
        .into_iter()
        .filter_map(|(id, body)| Some((RegisterItemId(id), serde_json::from_value(body).ok()?)))
        .collect();
    let mut elements = Elements::load(conn, team).await?;
    for change in changes {
        match &change.asked {
            Asked::Delete => {
                declarations.remove(&change.id);
                elements.0.remove(&change.id);
            }
            Asked::Declaration(raw) => {
                let read = serde_json::from_value::<ExtraFieldDecl>(raw.clone())
                    .map_err(|_| RegisterRefusal::FieldKind { at: "decl".into() })
                    .and_then(|decl| rules::declaration(&decl).map(|()| decl));
                match read {
                    Ok(decl) => {
                        declarations.insert(change.id, decl);
                    }
                    Err(refusal) => invalid.push((change.id, refusal.code())),
                }
            }
            _ => {}
        }
    }
    let declared: Vec<ExtraFieldDecl> = declarations.values().cloned().collect();

    // The elements, so that a parent or a relation end may be in the same set.
    let mut checked: Vec<Option<Checked>> = Vec::with_capacity(changes.len());
    for change in changes {
        checked.push(match &change.asked {
            Asked::Element(fields) => {
                match rules::element(change.id, fields, &declared, Provenance::Shared) {
                    Ok(element) => {
                        let same_type = current.get(&change.id).is_none_or(|row| {
                            row.planning()
                                || row.item_kind == "element"
                                    && row.core_type.as_deref() == Some(element.core_type.as_str())
                        });
                        if !same_type {
                            invalid.push((change.id, "RGS_CORE_FIELD_NOT_FOR_TYPE"));
                        }
                        elements
                            .0
                            .insert(change.id, (element.core_type, element.parent));
                        Some(Checked::Element(element))
                    }
                    Err(refusal) => {
                        invalid.push((change.id, refusal.code()));
                        None
                    }
                }
            }
            Asked::Relation(fields) => {
                match rules::relation(change.id, fields, Provenance::Shared) {
                    Ok(relation) => Some(Checked::Relation(relation)),
                    Err(refusal) => {
                        invalid.push((change.id, refusal.code()));
                        None
                    }
                }
            }
            Asked::Planning(fields) => {
                match planning::record(change.id, fields, Provenance::Shared) {
                    Ok(record) => Some(Checked::Planning(record)),
                    Err(refusal) => {
                        invalid.push((change.id, refusal.code()));
                        None
                    }
                }
            }
            Asked::Declaration(_) => declarations
                .get(&change.id)
                .cloned()
                .map(Checked::Declaration),
            Asked::Delete => Some(Checked::Delete),
        });
    }
    let mut parents: HashMap<CoreType, HashMap<RegisterItemId, Option<RegisterItemId>>> =
        HashMap::new();
    for checked in checked.iter().flatten() {
        if let Checked::Element(element) = checked {
            if element.parent.is_none() {
                continue;
            }
            let same_type = parents
                .entry(element.core_type)
                .or_insert_with(|| elements.parents_of(element.core_type));
            if let Err(refusal) =
                rules::parent(element.id, element.core_type, element.parent, same_type)
            {
                invalid.push((element.id, refusal.code()));
            }
        }
    }

    // The relations: allowed for their ends, and within the cardinality rules counted over the shared
    // register and the set together.
    let named: Vec<Uuid> = changes.iter().map(|c| c.id.0).collect();
    let from: Vec<Uuid> = checked
        .iter()
        .flatten()
        .filter_map(|c| match c {
            Checked::Relation(r) => Some(r.from.0),
            _ => None,
        })
        .collect();
    let mut live: Vec<(String, RegisterItemId, RegisterItemId)> =
        sqlx::query_as::<_, (String, Uuid, Uuid)>(
            "SELECT rel_kind, rel_from, rel_to FROM register_runtime.items \
         WHERE team_id = $1 AND item_kind = 'relation' AND NOT deleted \
         AND rel_from = ANY($2) AND NOT (id = ANY($3))",
        )
        .bind(team.0)
        .bind(&from)
        .bind(&named)
        .fetch_all(&mut *conn)
        .await
        .map_err(store)?
        .into_iter()
        .map(|(kind, from, to)| (kind, RegisterItemId(from), RegisterItemId(to)))
        .filter(|(_, from, to)| elements.0.contains_key(from) && elements.0.contains_key(to))
        .collect();
    for checked in checked.iter().flatten() {
        let Checked::Relation(relation) = checked else {
            continue;
        };
        let (Some((from, _)), Some((to, _))) =
            (elements.0.get(&relation.from), elements.0.get(&relation.to))
        else {
            missing.push((relation.id, RegisterRefusal::NotFound.code()));
            continue;
        };
        let outcome = check_relation(
            &relation.kind.0,
            RelationEnd {
                id: relation.from,
                core_type: *from,
            },
            RelationEnd {
                id: relation.to,
                core_type: *to,
            },
            live.iter().map(|(kind, from, to)| LiveRelation {
                kind: kind.as_str(),
                from: *from,
                to: *to,
            }),
        );
        if let Err(refusal) = outcome {
            invalid.push((relation.id, refusal.code()));
        }
        live.push((relation.kind.0.clone(), relation.from, relation.to));
    }
    // spec: ordin-desktop/components/RegisterRuntime#RRT-TP-7
    let waiting: Vec<&Relation> = checked
        .iter()
        .flatten()
        .filter_map(|c| match c {
            Checked::Relation(r) if r.kind.0 == WAITS_FOR => Some(r),
            _ => None,
        })
        .collect();
    if !waiting.is_empty() {
        let stored: Vec<(Uuid, Uuid)> = sqlx::query_as(
            "SELECT rel_from, rel_to FROM register_runtime.items WHERE team_id = $1 \
             AND item_kind = 'relation' AND NOT deleted AND rel_kind = $2 AND NOT (id = ANY($3))",
        )
        .bind(team.0)
        .bind(WAITS_FOR)
        .bind(&named)
        .fetch_all(&mut *conn)
        .await
        .map_err(store)?;
        let mut waits: HashMap<RegisterItemId, Vec<RegisterItemId>> = HashMap::new();
        let stored = stored
            .into_iter()
            .map(|(from, to)| (RegisterItemId(from), RegisterItemId(to)))
            .filter(|(from, to)| elements.0.contains_key(from) && elements.0.contains_key(to));
        for (from, to) in stored.chain(waiting.iter().map(|r| (r.from, r.to))) {
            waits.entry(from).or_default().push(to);
        }
        let waited_for = |id| waits.get(&id).cloned().unwrap_or_default();
        for relation in waiting {
            let named = invalid.iter().any(|(id, _)| *id == relation.id);
            if let (false, Err(refusal)) =
                (named, rules::waits(relation.from, relation.to, waited_for))
            {
                invalid.push((relation.id, refusal.code()));
            }
        }
    }
    let (records, deleted) = (
        checked
            .iter()
            .flatten()
            .filter_map(|c| match c {
                Checked::Planning(record) => Some(record),
                _ => None,
            })
            .collect::<Vec<_>>(),
        changes
            .iter()
            .filter(|c| matches!(c.asked, Asked::Delete))
            .filter(|c| current.get(&c.id).is_some_and(Current::planning))
            .map(|c| c.id)
            .collect::<Vec<_>>(),
    );
    if !records.is_empty() || !deleted.is_empty() {
        let relations = checked.iter().flatten().filter_map(|c| match c {
            Checked::Relation(r) => Some((r.id, ItemType::Relation)),
            _ => None,
        });
        let own = elements
            .0
            .iter()
            .map(|(id, (t, _))| (*id, ItemType::Element(*t)))
            .chain(relations)
            .collect();
        for (id, reason) in validate_planning(conn, team, &records, &deleted, own).await? {
            // One reason for each item: the first.
            if !invalid.iter().any(|(named, _)| *named == id) {
                invalid.push((id, reason));
            }
        }
    }
    if !invalid.is_empty() {
        return Err(refused("RRT_INVALID", invalid));
    }
    if !missing.is_empty() {
        return Err(refused("RRT_RELATION_END_MISSING", missing));
    }
    Ok(checked.into_iter().flatten().collect())
}

/// The planning records of the set against the shared register with the set applied: the rules the
/// desktop checks too, and what an agreement fixed since the draft was made. `items` holds the live
/// elements and the set's relations.
// spec: ordin-desktop/components/RegisterRuntime#RRT-TP-2
// spec: ordin-desktop/components/RegisterRuntime#RRT-TP-3
async fn validate_planning(
    conn: &mut PgConnection,
    team: TeamId,
    records: &[&PlanningRecord],
    deleted: &[RegisterItemId],
    mut items: HashMap<RegisterItemId, ItemType>,
) -> Result<Vec<(RegisterItemId, &'static str)>, PolicyRefusal> {
    // An item deleted from the shared register is still one a record may name.
    let named: Vec<Uuid> = planning::named_items(records.iter().copied())
        .into_iter()
        .filter(|id| !items.contains_key(id))
        .map(|id| id.0)
        .collect();
    let rows: Vec<(Uuid, String, Option<String>)> = sqlx::query_as(
        "SELECT id, item_kind, core_type FROM register_runtime.items \
         WHERE team_id = $1 AND id = ANY($2) AND item_kind IN ('element','relation')",
    )
    .bind(team.0)
    .bind(&named)
    .fetch_all(&mut *conn)
    .await
    .map_err(store)?;
    for (id, item_kind, t) in rows {
        let item = match t.as_deref().and_then(core_type) {
            Some(t) if item_kind == "element" => ItemType::Element(t),
            _ => ItemType::Relation,
        };
        items.insert(RegisterItemId(id), item);
    }

    // The live records the set's are checked with: their own rows, what they name, what is beside them
    // under one parent, and what is under a deleted one. The parent of a deleted record says whether an
    // agreement holds it.
    let near: Vec<Uuid> = records
        .iter()
        .flat_map(|r| r.records().into_iter().map(|(_, id)| id).chain([r.id()]))
        .chain(deleted.iter().copied())
        .map(|id| id.0)
        .collect();
    let roots: Vec<&str> = records
        .iter()
        .filter(|r| r.parent().is_none())
        .map(|r| r.kind().as_str())
        .collect();
    let bodies: Vec<Value> = sqlx::query_scalar(
        "SELECT body FROM register_runtime.planning p WHERE team_id = $1 AND NOT deleted \
         AND (id = ANY($2) OR parent_id = ANY($2) OR record_kind = ANY($3) \
           OR (record_kind = 'pattern_exception' AND subject_id = ANY($2)) \
           OR (record_kind = 'pattern_link' AND ((body->>'from')::uuid = ANY($2) OR (body->>'to')::uuid = ANY($2))) \
           OR id IN (SELECT parent_id FROM register_runtime.planning WHERE team_id = $1 AND id = ANY($2)))",
    )
    .bind(team.0)
    .bind(&near)
    .bind(&roots)
    .fetch_all(&mut *conn)
    .await
    .map_err(store)?;
    let mut stored: HashMap<RegisterItemId, PlanningRecord> = HashMap::new();
    for body in bodies {
        let record: PlanningRecord = serde_json::from_value(body)
            .map_err(|_| PolicyRefusal::of("TSRV_STORE", Vec::new()))?;
        stored.insert(record.id(), record);
    }
    let mut after = stored.clone();
    after.retain(|id, _| !deleted.contains(id));
    after.extend(records.iter().map(|r| (r.id(), (*r).clone())));

    let mut invalid = Vec::new();
    // What a deletion leaves behind. A record of the set is refused by its own check below.
    let written: HashSet<RegisterItemId> = records.iter().map(|r| r.id()).collect();
    for left in after.values().filter(|r| !written.contains(&r.id())) {
        if left.goes_with().iter().any(|id| deleted.contains(id)) {
            let at = "parent".to_owned();
            invalid.push((left.id(), RegisterRefusal::PlanningReference { at }.code()));
        }
    }

    let context = PlanningContext::new(items, after.into_values());
    // The line's target when it is agreed as stored and the set leaves the target itself alone.
    let agreed = |line: &TargetLine| {
        !written.contains(&line.target)
            && !deleted.contains(&line.target)
            && matches!(stored.get(&line.target),
                Some(PlanningRecord::Target(t)) if t.state == TargetState::Agreed)
    };
    let line_of = |id: &RegisterItemId| match stored.get(id) {
        Some(PlanningRecord::TargetLine(line)) => Some(line),
        _ => None,
    };
    for record in records {
        let previous = stored.get(&record.id());
        let checked = context
            .check(record, previous.as_slice())
            .and_then(|()| match record {
                PlanningRecord::TargetLine(line) if agreed(line) => {
                    context.line_of_agreed(line_of(&line.id), Some(line))
                }
                // A later time says that it was drafted, changed and agreed again before this publish.
                // spec: ordin-desktop/components/RegisterRuntime#RRT-AP-2
                PlanningRecord::Principle(next) => match previous {
                    Some(PlanningRecord::Principle(before))
                        if before.state == PrincipleState::Agreed
                            && next.state == PrincipleState::Agreed
                            && before.agreed_at == next.agreed_at =>
                    {
                        planning::principle_fixed(before, next)
                    }
                    _ => Ok(()),
                },
                _ => Ok(()),
            });
        if let Err(refusal) = checked {
            invalid.push((record.id(), refusal.code()));
        }
    }
    for line in deleted.iter().filter_map(line_of).filter(|l| agreed(l)) {
        if let Err(refusal) = context.line_of_agreed(Some(line), None) {
            invalid.push((line.id, refusal.code()));
        }
    }
    Ok(invalid)
}

/// Copies the current row into the versions, with the interval it was current in.
async fn keep_version(
    conn: &mut PgConnection,
    team: TeamId,
    ids: &[Uuid],
    at: DateTime<Utc>,
) -> Result<(), PolicyRefusal> {
    // An id is in one of the two tables only.
    for sql in [
        "INSERT INTO register_runtime.item_versions (team_id, id, revision, body, deleted, recorded_at, replaced_at) \
         SELECT team_id, id, revision, body, deleted, at, $3 FROM register_runtime.items \
         WHERE team_id = $1 AND id = ANY($2)",
        "INSERT INTO register_runtime.planning_versions (team_id, id, revision, body, deleted, recorded_at, replaced_at) \
         SELECT team_id, id, revision, body, deleted, at, $3 FROM register_runtime.planning \
         WHERE team_id = $1 AND id = ANY($2)",
    ] {
        sqlx::query(sql)
            .bind(team.0)
            .bind(ids)
            .bind(at)
            .execute(&mut *conn)
            .await
            .map_err(store)?;
    }
    Ok(())
}

/// The set, its team and the revision it is written at.
struct Apply<'a> {
    team: TeamId,
    cs: &'a TeamChangeSet,
    revision: i64,
    at: DateTime<Utc>,
}

impl Apply<'_> {
    async fn write(
        &self,
        conn: &mut PgConnection,
        id: RegisterItemId,
        item: &Checked,
    ) -> Result<(), PolicyRefusal> {
        let unwritable = |_| PolicyRefusal::of("TSRV_STORE", Vec::new());
        let mut core_type = None;
        let mut relation = None;
        let mut search = None;
        let (item_kind, body) = match item {
            Checked::Element(element) => {
                core_type = Some(element.core_type.as_str());
                search = Some(format!(
                    "{}\n{}\n{}",
                    element.name,
                    element.description,
                    element.tags.join("\n")
                ));
                (
                    "element",
                    serde_json::to_value(element).map_err(unwritable)?,
                )
            }
            Checked::Relation(r) => {
                relation = Some(r);
                ("relation", serde_json::to_value(r).map_err(unwritable)?)
            }
            Checked::Declaration(decl) => (
                "field_decl",
                serde_json::to_value(decl).map_err(unwritable)?,
            ),
            Checked::Planning(record) => return self.write_planning(conn, record).await,
            Checked::Delete => return self.tombstone(conn, &[id.0]).await,
        };
        sqlx::query(
            "INSERT INTO register_runtime.items (team_id, id, item_kind, core_type, rel_kind, rel_from, rel_to, body, \
             search, revision, deleted, author, agent, at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, to_tsvector('simple', $9), $10, FALSE, $11, $12, $13) \
             ON CONFLICT (team_id, id) DO UPDATE SET core_type = $4, rel_kind = $5, rel_from = $6, rel_to = $7, \
             body = $8, search = EXCLUDED.search, revision = $10, deleted = FALSE, author = $11, agent = $12, at = $13",
        )
        .bind(self.team.0)
        .bind(id.0)
        .bind(item_kind)
        .bind(core_type)
        .bind(relation.map(|r| r.kind.0.as_str()))
        .bind(relation.map(|r| r.from.0))
        .bind(relation.map(|r| r.to.0))
        .bind(body)
        .bind(search)
        .bind(self.revision)
        .bind(&self.cs.author)
        .bind(&self.cs.agent)
        .bind(self.at)
        .execute(conn)
        .await
        .map(drop)
        .map_err(store)
    }

    /// Marks the items deleted; the rows stay, so that a pull delivers the deletion.
    async fn tombstone(&self, conn: &mut PgConnection, ids: &[Uuid]) -> Result<(), PolicyRefusal> {
        for sql in [
            "UPDATE register_runtime.items SET deleted = TRUE, revision = $3, author = $4, agent = $5, at = $6 \
             WHERE team_id = $1 AND id = ANY($2)",
            "UPDATE register_runtime.planning SET deleted = TRUE, revision = $3, author = $4, agent = $5, at = $6 \
             WHERE team_id = $1 AND id = ANY($2)",
        ] {
            sqlx::query(sql)
                .bind(self.team.0)
                .bind(ids)
                .bind(self.revision)
                .bind(&self.cs.author)
                .bind(&self.cs.agent)
                .bind(self.at)
                .execute(&mut *conn)
                .await
                .map_err(store)?;
        }
        Ok(())
    }

    // spec: ordin-desktop/components/RegisterRuntime#RRT-TP-1
    async fn write_planning(
        &self,
        conn: &mut PgConnection,
        record: &PlanningRecord,
    ) -> Result<(), PolicyRefusal> {
        let body = serde_json::to_value(record)
            .map_err(|_| PolicyRefusal::of("TSRV_STORE", Vec::new()))?;
        sqlx::query(
            "INSERT INTO register_runtime.planning (team_id, id, record_kind, parent_id, subject_id, body, \
             revision, deleted, author, agent, at) VALUES ($1, $2, $3, $4, $5, $6, $7, FALSE, $8, $9, $10) \
             ON CONFLICT (team_id, id) DO UPDATE SET parent_id = $4, subject_id = $5, body = $6, revision = $7, \
             deleted = FALSE, author = $8, agent = $9, at = $10",
        )
        .bind(self.team.0)
        .bind(record.id().0)
        .bind(record.kind().as_str())
        .bind(record.parent().map(|id| id.0))
        .bind(record.subject().map(|id| id.0))
        .bind(body)
        .bind(self.revision)
        .bind(&self.cs.author)
        .bind(&self.cs.agent)
        .bind(self.at)
        .execute(conn)
        .await
        .map(drop)
        .map_err(store)
    }
}

#[async_trait::async_trait]
impl ConflictPolicy for RefuseOnStaleBase {
    fn function(&self) -> TeamFunction {
        TeamFunction::Register
    }

    // spec: ordin-desktop/components/RegisterRuntime#RRT_STALE_BASE
    async fn apply(
        &self,
        tx: &mut PgConnection,
        team: TeamId,
        cs: &TeamChangeSet,
        revision: TeamRevision,
    ) -> Result<Vec<TeamItemId>, PolicyRefusal> {
        let span = tracing::info_span!(
            "register_runtime.apply",
            team_id = %team,
            revision = revision.0,
            items = cs.changes.len(),
            planning_items = cs.changes.iter().filter(|c| c.item_kind == "planning").count()
        );
        async {
            let changes = read_changes(cs)?;
            let ids: Vec<Uuid> = changes.iter().map(|c| c.id.0).collect();
            // Internal Logic 3's lock, taken first so that the checks read what the writes replace.
            let current: HashMap<RegisterItemId, Current> =
                sqlx::query_as::<_, (Uuid, i64, String, Option<String>)>(
                    "WITH held AS (SELECT id, revision, item_kind, core_type FROM register_runtime.items \
                       WHERE team_id = $1 AND id = ANY($2) FOR UPDATE), \
                     planned AS (SELECT id, revision, record_kind, NULL::text FROM register_runtime.planning \
                       WHERE team_id = $1 AND id = ANY($2) FOR UPDATE) \
                     SELECT * FROM held UNION ALL SELECT * FROM planned",
                )
                .bind(team.0)
                .bind(&ids)
                .fetch_all(&mut *tx)
                .await
                .map_err(store)?
                .into_iter()
                .map(|(id, revision, item_kind, core_type)| {
                    (
                        RegisterItemId(id),
                        Current {
                            revision,
                            item_kind,
                            core_type,
                        },
                    )
                })
                .collect();
            let checked = validate(tx, team, &changes, &current).await?;

            let stale: Vec<TeamItemId> = changes
                .iter()
                .filter(|c| {
                    let now = current.get(&c.id).map(|row| row.revision);
                    now != c.base || (now.is_none() && matches!(c.asked, Asked::Delete))
                })
                .map(|c| TeamItemId(c.id.0))
                .collect();
            if !stale.is_empty() {
                tracing::info!(target: "ordin::register_runtime", conflicts = stale.len(), "register_runtime.stale_base");
                return Err(PolicyRefusal::of("RRT_STALE_BASE", stale));
            }

            let apply = Apply {
                team,
                cs,
                revision: revision.0,
                at: crate::now(),
            };
            // A deleted element takes its relations with it; those the set names are its own changes.
            let deleted: Vec<Uuid> = changes
                .iter()
                .filter(|c| matches!(c.asked, Asked::Delete))
                .map(|c| c.id.0)
                .collect();
            let touching: Vec<Uuid> = sqlx::query_scalar(
                "SELECT id FROM register_runtime.items WHERE team_id = $1 AND item_kind = 'relation' \
                 AND NOT deleted AND (rel_from = ANY($2) OR rel_to = ANY($2)) AND NOT (id = ANY($3)) FOR UPDATE",
            )
            .bind(team.0)
            .bind(&deleted)
            .bind(&ids)
            .fetch_all(&mut *tx)
            .await
            .map_err(store)?;

            keep_version(tx, team, &ids, apply.at).await?;
            keep_version(tx, team, &touching, apply.at).await?;
            for (change, item) in changes.iter().zip(&checked) {
                apply.write(tx, change.id, item).await?;
            }
            apply.tombstone(tx, &touching).await?;
            Ok(current
                .keys()
                .map(|id| TeamItemId(id.0))
                .chain(touching.into_iter().map(TeamItemId))
                .collect())
        }
        .instrument(span)
        .await
    }

    /// Internal Logic 7: only replaced versions go; current rows and tombstones stay.
    // spec: ordin-desktop/components/RegisterRuntime#item_versions
    async fn retain(
        &self,
        conn: &mut PgConnection,
        cutoff: DateTime<Utc>,
    ) -> Result<u64, PolicyRefusal> {
        let mut removed = 0;
        for sql in [
            "DELETE FROM register_runtime.item_versions WHERE replaced_at < $1",
            "DELETE FROM register_runtime.planning_versions WHERE replaced_at < $1",
        ] {
            removed += sqlx::query(sql)
                .bind(cutoff)
                .execute(&mut *conn)
                .await
                .map_err(store)?
                .rows_affected();
        }
        Ok(removed)
    }
}
