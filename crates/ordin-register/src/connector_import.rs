//! Imports from other tools (RegisterService.md RGS-CI-1 to RGS-CI-9).
//!
//! Rows of another tool are untrusted input. They are compared with the register field by field, in
//! memory, and the person sees what would change before anything is written. The same comparison is
//! made again with what the person picked, and its result is written whole or not at all.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use ordin_types::domain::register::rules::{self, linked_id};
use ordin_types::domain::register::{
    ConnectorName, CoreType, DraftState, Element, ExtraFieldDecl, Provenance, Relation,
};
use ordin_types::time::Timestamp;
use ordin_types::{RegisterId, RegisterItemId};
use serde::de::DeserializeOwned;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, SqliteConnection, Transaction};

use crate::connector::Content;
use crate::error::RegisterError;
use crate::file::{
    aside, order, Check, FileItem, Held, Item, Local, Preview, Previewed, World, ITEMS_MAX,
    LISTED_MAX,
};
use crate::model::{
    ConnectorBatch, ConnectorDone, ConnectorItem, ConnectorPicks, ConnectorPreview,
    ConnectorRefusal, Covers, FieldConflict, ImportChange, ImportId, ImportRowOut, LinkedItem,
    Pick, SourceDifference, SourceOut, Supplied,
};
use crate::registers::Register;
use crate::service::lock;
use crate::store::{self, Event, ItemRow, Stored};

/// The scope and an external id have at most this many characters.
const EXTERNAL_MAX: usize = 200;
/// Links written with one statement.
const LINKS_AT_ONCE: usize = 500;
const PARENT: &str = "parent";
/// Fields no other tool supplies: what an item is, where it comes from, and the person's extra fields.
const NOT_SUPPLIED: [&str; 9] = [
    "id",
    "core_type",
    "kind",
    "from",
    "to",
    PARENT,
    "extra",
    "external_links",
    "provenance",
];

type Fields = Map<String, Value>;

/// A batch that was read, with every choice its preview offers.
pub(crate) struct ConnectorRead {
    batch: ConnectorBatch,
    conflicts: HashSet<(RegisterItemId, String)>,
    gone: HashSet<RegisterItemId>,
    deleted_here: HashSet<RegisterItemId>,
}

/// The links of one place in another tool, by external id.
struct Links {
    by_external: HashMap<String, Link>,
    linked: HashSet<RegisterItemId>,
}

struct Link {
    item: RegisterItemId,
    /// What the last import supplied; empty when none is known.
    last: Fields,
}

impl Links {
    /// The links, with a mark that any change of them moves.
    async fn load(
        conn: &mut SqliteConnection,
        register: RegisterId,
        connector: &ConnectorName,
        scope: &str,
    ) -> Result<(Links, [u8; 32]), RegisterError> {
        let rows: Vec<(String, String, Option<String>, String)> = sqlx::query_as(
            "SELECT external_id, item_id, supplied, exchanged_at FROM register_links \
             WHERE register_id = ? AND connector = ? AND scope = ? ORDER BY external_id",
        )
        .bind(register.to_string())
        .bind(&connector.0)
        .bind(scope)
        .fetch_all(conn)
        .await?;
        let mut seen = Sha256::new();
        let mut links = Links {
            by_external: HashMap::with_capacity(rows.len()),
            linked: HashSet::with_capacity(rows.len()),
        };
        for (external, item, last, at) in rows {
            seen.update(json!([external, item, at]).to_string());
            let item = RegisterItemId::parse(&item).map_err(|_| RegisterError::Store)?;
            let last = match last {
                Some(last) => serde_json::from_str(&last)?,
                None => Map::new(),
            };
            links.linked.insert(item);
            links.by_external.insert(external, Link { item, last });
        }
        Ok((links, seen.finalize().into()))
    }

    fn last(&self, external: &str) -> Fields {
        let link = self.by_external.get(external);
        link.map(|l| l.last.clone()).unwrap_or_default()
    }
}

/// The two marks as one: any write to the register or its links since moves it.
fn mark(register: [u8; 32], links: [u8; 32]) -> [u8; 32] {
    let mut both = Sha256::new();
    both.update(register);
    both.update(links);
    both.finalize().into()
}

// ---- one field ----

/// An empty text, an empty list, `none` and an absent value all say the same: nothing.
fn empty(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::String(s) => s.is_empty() || s == "none",
        Value::Array(a) => a.is_empty(),
        _ => false,
    }
}

fn alike(a: &Value, b: &Value) -> bool {
    a == b || (empty(a) && empty(b))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Same,
    Mine,
    Theirs,
    Conflict,
}

/// The table of RGS-CI-3.
// spec: ordin-desktop/components/RegisterService#RGS-CI-3
fn compare(mine: &Value, theirs: &Value, last: Option<&Value>) -> Verdict {
    match last {
        _ if alike(mine, theirs) => Verdict::Same,
        Some(last) if alike(last, theirs) => Verdict::Mine,
        Some(last) if alike(last, mine) => Verdict::Theirs,
        None if empty(mine) => Verdict::Theirs,
        None if empty(theirs) => Verdict::Mine,
        _ => Verdict::Conflict,
    }
}

/// A field that differs on both sides, and whether the other tool's value is taken.
struct Dispute {
    field: String,
    mine: Value,
    theirs: Value,
    taken: bool,
}

fn picked<T: PartialEq>(pick: &Pick<T>, one: &T) -> bool {
    match pick {
        Pick::None => false,
        Pick::All => true,
        Pick::These(these) => these.contains(one),
    }
}

// ---- one row ----

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    /// The row can be used.
    Use,
    Refused(&'static str),
    /// Matched to an item that was deleted here and is not brought back.
    DeletedHere,
}

/// A row against the item it matches.
struct Row<'a> {
    external: &'a str,
    id: RegisterItemId,
    held: Option<&'a Held>,
    state: State,
    /// The item that is not live here comes back.
    back: bool,
    /// The item's fields as they would be.
    merged: Fields,
    taken: bool,
    disputes: Vec<Dispute>,
    /// What the link records as the last values.
    last: Fields,
    /// The parent the source names cannot be used, and the preview says so.
    parent_left_out: bool,
}

impl<'a> Row<'a> {
    fn live(&self) -> bool {
        self.held.is_some_and(|held| held.state.live())
    }

    fn writes(&self) -> bool {
        self.state == State::Use && (self.taken || !self.live())
    }

    /// Lays `theirs` over the item's fields by the table of RGS-CI-3. An item that is new, or that
    /// comes back, takes every value.
    fn merge(&mut self, theirs: Fields, last: Fields, picks: &ConnectorPicks) {
        let live = self.live();
        for (field, theirs) in &theirs {
            let mine = self.merged.get(field).cloned().unwrap_or(Value::Null);
            let verdict = if live {
                compare(&mine, theirs, last.get(field))
            } else {
                Verdict::Theirs
            };
            let taken = match verdict {
                Verdict::Theirs => true,
                Verdict::Same | Verdict::Mine => false,
                Verdict::Conflict => {
                    let taken = picked(&picks.take_theirs, &(self.id, field.clone()));
                    self.disputes.push(Dispute {
                        field: field.clone(),
                        mine,
                        theirs: theirs.clone(),
                        taken,
                    });
                    taken
                }
            };
            if taken {
                self.take(field, theirs);
            }
        }
        self.last = last;
        self.last.extend(theirs);
    }

    fn take(&mut self, field: &str, theirs: &Value) {
        self.taken = true;
        if theirs.is_null() {
            self.merged.remove(field);
        } else {
            self.merged.insert(field.to_owned(), theirs.clone());
        }
    }
}

fn read<T: DeserializeOwned>(fields: &Fields) -> Result<T, RegisterError> {
    Ok(serde_json::from_value(Value::Object(fields.clone()))?)
}

/// The supplied fields as the register would store them; an empty one is `null`.
fn stored(item: &impl serde::Serialize, supplied: &Fields) -> Result<Fields, RegisterError> {
    let stored = serde_json::to_value(item)?;
    Ok(supplied
        .keys()
        .map(|key| {
            let value = stored.get(key).filter(|v| !empty(v)).cloned();
            (key.clone(), value.unwrap_or(Value::Null))
        })
        .collect())
}

fn no_other_fields(supplied: &Fields) -> Result<(), RegisterError> {
    match supplied.keys().find(|k| NOT_SUPPLIED.contains(&k.as_str())) {
        Some(at) => Err(RegisterError::UnknownField { at: at.clone() }),
        None => Ok(()),
    }
}

/// Where an external id leads.
enum Where {
    Live(RegisterItemId),
    /// Its row is refused; the element may be here all the same.
    Refused(Option<RegisterItemId>),
    DeletedHere,
    Nowhere,
}

// ---- the whole batch ----

struct Work<'a> {
    local: &'a Local,
    links: &'a Links,
    batch: &'a ConnectorBatch,
    picks: &'a ConnectorPicks,
    /// Elements and relations, each in the order of the external ids.
    elements: Vec<Row<'a>>,
    relations: Vec<Row<'a>>,
    /// The place of each element's row.
    at: HashMap<&'a str, usize>,
    by_id: HashMap<RegisterItemId, usize>,
    /// The elements and links that are gone and that the person deletes.
    leaving: HashSet<RegisterItemId>,
    /// The relations that go with a deleted element.
    going_along: HashSet<RegisterItemId>,
}

/// What an import would do, or does.
struct Worked {
    writes: Vec<(FileItem, Change)>,
    /// The external id, the item and the values the link records.
    links: Vec<(String, RegisterItemId, Fields)>,
    deletions: Vec<RegisterItemId>,
    same: usize,
    rows: Vec<ImportRowOut>,
    conflicts: Vec<FieldConflict>,
    gone: Vec<LinkedItem>,
    gone_with: usize,
    deleted_here: Vec<LinkedItem>,
    refused: Vec<ConnectorRefusal>,
    same_name: usize,
    done: ConnectorDone,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Change {
    Added,
    Changed,
    Back,
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The batch's own limits.
fn within_limits(batch: &ConnectorBatch) -> Result<(), RegisterError> {
    let fits = |s: &str| (1..=EXTERNAL_MAX).contains(&s.chars().count());
    let mut seen = HashSet::with_capacity(batch.rows.len());
    let every = |row: &crate::model::ConnectorRow| {
        fits(&row.external_id) && seen.insert(row.external_id.clone())
    };
    if batch.rows.len() > ITEMS_MAX || !fits(&batch.scope) || !batch.rows.iter().all(every) {
        return Err(RegisterError::ImportUnreadable);
    }
    Ok(())
}

impl<'a> Work<'a> {
    fn new(
        local: &'a Local,
        links: &'a Links,
        batch: &'a ConnectorBatch,
        picks: &'a ConnectorPicks,
    ) -> Work<'a> {
        Work {
            local,
            links,
            batch,
            picks,
            elements: Vec::new(),
            relations: Vec::new(),
            at: HashMap::new(),
            by_id: HashMap::new(),
            leaving: HashSet::new(),
            going_along: HashSet::new(),
        }
    }

    /// The id worked out for an external id.
    fn own_id(&self, external: &str) -> RegisterItemId {
        linked_id(&self.batch.connector.0, &self.batch.scope, external)
    }

    /// The item an external id leads to: by its link, else by the id worked out for it.
    // spec: ordin-desktop/components/RegisterService#RGS-CI-1
    fn item_of(&self, external: &str) -> RegisterItemId {
        let link = self.links.by_external.get(external);
        link.map_or_else(|| self.own_id(external), |l| l.item)
    }

    fn row(&self, external: &'a str) -> Row<'a> {
        let id = self.item_of(external);
        Row {
            external,
            id,
            held: self.local.0.get(&id),
            state: State::Use,
            back: false,
            merged: Map::new(),
            taken: false,
            disputes: Vec::new(),
            last: Map::new(),
            parent_left_out: false,
        }
    }

    /// Settles what the matched item's state alone decides. True when the row is to be compared.
    // spec: ordin-desktop/components/RegisterService#RGS-CI-4
    // spec: ordin-desktop/components/RegisterService#RGS-CI-6
    fn admitted(&self, row: &mut Row<'a>) -> bool {
        let Some(held) = row.held else { return true };
        if held.state == Stored::Draft(DraftState::Conflicting) {
            row.state = State::Refused("RGS_CONFLICTS_UNRESOLVED");
        } else if !held.state.live() {
            row.back = picked(&self.picks.bring_back, &row.id);
            if !row.back {
                row.state = State::DeletedHere;
            }
        }
        row.state == State::Use
    }

    fn read_elements(&mut self, decls: &[ExtraFieldDecl]) {
        let mut rows = Vec::new();
        for given in &self.batch.rows {
            let ConnectorItem::Element {
                core_type,
                supplied,
                ..
            } = &given.item
            else {
                continue;
            };
            let mut row = self.row(&given.external_id);
            if self.admitted(&mut row) {
                if let Err(error) = self.read_element(&mut row, *core_type, supplied, decls) {
                    row.state = State::Refused(error.code());
                }
            }
            rows.push(row);
        }
        rows.sort_by_key(|row| row.external);
        self.at = rows
            .iter()
            .enumerate()
            .map(|(n, row)| (row.external, n))
            .collect();
        self.by_id = rows.iter().enumerate().map(|(n, r)| (r.id, n)).collect();
        self.elements = rows;
    }

    fn read_element(
        &self,
        row: &mut Row<'a>,
        core_type: CoreType,
        supplied: &Fields,
        decls: &[ExtraFieldDecl],
    ) -> Result<(), RegisterError> {
        no_other_fields(supplied)?;
        match row.held.map(|held| &held.item) {
            Some(Item::Register(Content::Element(e))) if e.core_type == core_type => {
                row.merged = fields_of(e)?;
            }
            Some(_) => return Err(RegisterError::StateTransition),
            None => {}
        }
        // The row by itself keeps the rules of a normal write, whether its values are taken or not.
        // spec: ordin-desktop/components/RegisterService#RGS-CI-5
        let mut alone = supplied.clone();
        alone.insert("core_type".into(), json!(core_type));
        if !alone.contains_key("name") {
            alone.extend(
                row.merged
                    .get("name")
                    .map(|n| ("name".to_owned(), n.clone())),
            );
        }
        let theirs = rules::element(row.id, &alone, decls, Provenance::Local)?;
        row.merged.insert("core_type".into(), json!(core_type));
        let last = self.links.last(row.external);
        row.merge(stored(&theirs, supplied)?, last, self.picks);
        let whole = rules::element(row.id, &row.merged, decls, Provenance::Local)?;
        row.merged = fields_of(&whole)?;
        Ok(())
    }

    /// What is gone at the source, and which of it the person deletes.
    // spec: ordin-desktop/components/RegisterService#RGS-CI-7
    fn find_gone(&mut self, world: &World) -> Vec<RegisterItemId> {
        let Covers {
            elements,
            relations,
        } = &self.batch.covers;
        let rows = self.batch.rows.iter();
        let matched: HashSet<RegisterItemId> =
            rows.map(|row| self.item_of(&row.external_id)).collect();
        let missing = |id: &RegisterItemId| !matched.contains(id);
        let mut gone: Vec<RegisterItemId> = self
            .links
            .linked
            .iter()
            .filter(|id| {
                let element = world.elements.get(id);
                element.is_some_and(|e| elements.contains(&e.core_type)) && missing(id)
            })
            .copied()
            .collect();
        let gone_elements: HashSet<RegisterItemId> = gone.iter().copied().collect();
        let type_of = |id: &RegisterItemId| world.elements.get(id).map(|e| e.core_type);
        gone.extend(self.links.linked.iter().filter(|id| {
            let Some(r) = world.relations.get(id) else {
                return false;
            };
            let covered = relations.iter().any(|(kind, from, to)| {
                *kind == r.kind && type_of(&r.from) == Some(*from) && type_of(&r.to) == Some(*to)
            });
            covered
                && missing(id)
                && !gone_elements.contains(&r.from)
                && !gone_elements.contains(&r.to)
        }));
        self.leaving = gone
            .iter()
            .filter(|id| picked(&self.picks.delete_gone, id))
            .copied()
            .collect();
        let leaving = &self.leaving;
        self.going_along = world
            .relations
            .values()
            .filter(|r| leaving.contains(&r.from) || leaving.contains(&r.to))
            .filter(|r| !leaving.contains(&r.id))
            .map(|r| r.id)
            .collect();
        gone
    }

    fn leads_to(&self, external: &str) -> Where {
        let here = |id: RegisterItemId| {
            let stays = self.local.live(id).is_some() && !self.leaving.contains(&id);
            stays.then_some(id)
        };
        if let Some(row) = self.at.get(external).map(|n| &self.elements[*n]) {
            return match row.state {
                State::Use => Where::Live(row.id),
                State::Refused(_) => Where::Refused(here(row.id)),
                State::DeletedHere => Where::DeletedHere,
            };
        }
        let id = self.item_of(external);
        match (here(id), self.local.0.contains_key(&id)) {
            (Some(id), _) => Where::Live(id),
            (None, true) => Where::DeletedHere,
            (None, false) => Where::Nowhere,
        }
    }

    /// Gives every usable element its parent. An element whose parent cannot stand is refused, which
    /// may leave another without one, so this is done until nothing more is refused.
    // spec: ordin-desktop/components/RegisterService#RGS-CI-5
    fn settle_parents(&mut self, world: &World) -> Result<(), RegisterError> {
        let named: HashMap<&str, &Supplied<String>> = self
            .batch
            .rows
            .iter()
            .filter_map(|row| match &row.item {
                ConnectorItem::Element { parent, .. } => Some((row.external_id.as_str(), parent)),
                ConnectorItem::Relation { .. } => None,
            })
            .collect();
        // Each round starts from the rows as they were before any parent was looked at.
        let before: Vec<(bool, usize, Fields)> = self
            .elements
            .iter()
            .map(|r| (r.taken, r.disputes.len(), r.last.clone()))
            .collect();
        loop {
            // The elements whose parent this import would set.
            let mut set: HashSet<RegisterItemId> = HashSet::new();
            for (n, (taken, disputes, last)) in before.iter().enumerate() {
                if self.elements[n].state != State::Use {
                    continue;
                }
                let own = own_parent(self.elements[n].held);
                let row = &mut self.elements[n];
                (row.taken, row.parent_left_out) = (*taken, false);
                row.disputes.truncate(*disputes);
                row.last.clone_from(last);
                put_parent(&mut row.merged, own);
                let external = self.elements[n].external;
                if self.settle_parent(n, own, named[external]) {
                    set.insert(self.elements[n].id);
                }
            }
            let mut parents: HashMap<CoreType, HashMap<RegisterItemId, Option<RegisterItemId>>> =
                HashMap::new();
            for e in world.elements.values() {
                if !self.leaving.contains(&e.id) {
                    parents
                        .entry(e.core_type)
                        .or_default()
                        .insert(e.id, e.parent);
                }
            }
            let mut wanted = Vec::with_capacity(self.elements.len());
            for (n, row) in self.elements.iter().enumerate() {
                if row.state == State::Use {
                    let parent = parent_in(&row.merged);
                    let core_type = rules::core_type_of(&row.merged)?;
                    let of_type = parents.entry(core_type).or_default();
                    of_type.insert(row.id, parent);
                    wanted.push((n, core_type, parent));
                }
            }
            let looped = in_loops(parents.values());
            let none = HashMap::new();
            let mut refused = Vec::new();
            for (n, core_type, parent) in wanted {
                let row = &self.elements[n];
                if looped.contains(&row.id) && set.contains(&row.id) {
                    refused.push((n, "RGS_PARENT_LOOP"));
                } else if looped.is_empty() && row.writes() {
                    let same_type = parents.get(&core_type).unwrap_or(&none);
                    if let Err(error) = rules::parent(row.id, core_type, parent, same_type) {
                        refused.push((n, error.code()));
                    }
                }
            }
            if refused.is_empty() {
                return Ok(());
            }
            for (n, code) in refused {
                self.elements[n].state = State::Refused(code);
            }
        }
    }

    /// Compares one element's parent. True when this import sets it.
    fn settle_parent(
        &mut self,
        n: usize,
        own: Option<RegisterItemId>,
        named: &Supplied<String>,
    ) -> bool {
        let live = self.elements[n].live();
        let own_stays = own.filter(|id| {
            let row = self.by_id.get(id).map(|n| &self.elements[*n]);
            let stays = self.local.live(*id).is_some() && !self.leaving.contains(id);
            stays || row.is_some_and(|row| row.state == State::Use)
        });
        let theirs = match named {
            Supplied::No => {
                // The parent of before may be gone by now.
                put_parent(&mut self.elements[n].merged, own_stays);
                return false;
            }
            Supplied::Empty => None,
            Supplied::Is(external) => {
                let known = self.item_of(external);
                match self.leads_to(external) {
                    Where::Live(id) => Some(id),
                    _ if live && own == Some(known) => {
                        put_parent(&mut self.elements[n].merged, own_stays);
                        return false;
                    }
                    _ => {
                        // The link keeps what it knew, so the parent is taken once it can be.
                        let row = &mut self.elements[n];
                        row.parent_left_out = true;
                        put_parent(&mut row.merged, own_stays);
                        return false;
                    }
                }
            }
        };
        let last = self.elements[n].last.get(PARENT).map(|last| match last {
            Value::String(external) => json!(self.item_of(external)),
            _ => Value::Null,
        });
        let (mine, theirs_id) = (json!(own), json!(theirs));
        let verdict = if live {
            compare(&mine, &theirs_id, last.as_ref())
        } else {
            Verdict::Theirs
        };
        let id = self.elements[n].id;
        let taken = match verdict {
            Verdict::Theirs => true,
            Verdict::Conflict => picked(&self.picks.take_theirs, &(id, PARENT.to_owned())),
            Verdict::Same | Verdict::Mine => false,
        };
        let row = &mut self.elements[n];
        if verdict == Verdict::Conflict {
            row.disputes.push(Dispute {
                field: PARENT.to_owned(),
                mine,
                theirs: theirs_id,
                taken,
            });
        }
        let external = match named {
            Supplied::Is(external) => json!(external),
            _ => Value::Null,
        };
        row.last.insert(PARENT.to_owned(), external);
        row.taken |= taken;
        put_parent(&mut row.merged, if taken { theirs } else { own_stays });
        taken
    }

    /// Matches the relation rows and lays them over what they match, in the world with the elements as
    /// they would be.
    fn read_relations(&mut self, world: World) -> Result<World, RegisterError> {
        let mut given: Vec<&crate::model::ConnectorRow> = self
            .batch
            .rows
            .iter()
            .filter(|row| matches!(row.item, ConnectorItem::Relation { .. }))
            .collect();
        given.sort_by(|a, b| a.external_id.cmp(&b.external_id));
        let mut rows: Vec<Row<'a>> = given
            .iter()
            .map(|given| self.row(&given.external_id))
            .collect();

        let mut check = Check {
            local: self.local,
            world,
            incoming: HashSet::new(),
            shared: false,
        };
        // Relations the person drew, which a row may be about.
        let claimed: HashSet<RegisterItemId> = rows.iter().map(|row| row.id).collect();
        let mut drawn: HashMap<(String, RegisterItemId, RegisterItemId), RegisterItemId> = check
            .world
            .relations
            .values()
            .filter(|r| !self.links.linked.contains(&r.id) && !claimed.contains(&r.id))
            .map(|r| ((r.kind.0.clone(), r.from, r.to), r.id))
            .collect();

        // First what is here: it stays, and a new one that cannot stand beside it is refused.
        let mut later = Vec::new();
        for (row, given) in rows.iter_mut().zip(&given) {
            let ConnectorItem::Relation {
                kind,
                from,
                to,
                supplied,
            } = &given.item
            else {
                continue;
            };
            let ends = match (self.leads_to(from), self.leads_to(to)) {
                (Where::DeletedHere, _) | (_, Where::DeletedHere) => {
                    // Its element is away, so nothing is said of it.
                    row.state = State::DeletedHere;
                    row.held = None;
                    continue;
                }
                (
                    Where::Live(a) | Where::Refused(Some(a)),
                    Where::Live(b) | Where::Refused(Some(b)),
                ) => (a, b),
                _ => {
                    row.state = State::Refused("RGS_NOT_FOUND");
                    continue;
                }
            };
            if row.held.is_none() {
                if let Some(id) = drawn.remove(&(kind.0.clone(), ends.0, ends.1)) {
                    (row.id, row.held) = (id, self.local.0.get(&id));
                }
            }
            if !self.admitted(row) {
                continue;
            }
            if let Err(error) = self.read_relation(row, &kind.0, ends, supplied) {
                row.state = State::Refused(error.code());
            } else if !row.live() {
                later.push(row);
            } else if row.taken {
                check.world.put(relation_item(row)?.item);
            }
        }
        for row in later {
            let item = relation_item(row)?;
            match check.check(&item) {
                Ok(_) => check.world.put(item.item),
                Err(error) => row.state = State::Refused(error.code()),
            }
        }
        self.relations = rows;
        Ok(check.world)
    }

    fn read_relation(
        &self,
        row: &mut Row<'a>,
        kind: &str,
        (from, to): (RegisterItemId, RegisterItemId),
        supplied: &Fields,
    ) -> Result<(), RegisterError> {
        no_other_fields(supplied)?;
        let what = json!({ "kind": kind, "from": from, "to": to });
        let Value::Object(what) = what else {
            return Err(RegisterError::Store);
        };
        match row.held.map(|held| &held.item) {
            Some(Item::Register(Content::Relation(r)))
                if r.kind.0 == kind && r.from == from && r.to == to =>
            {
                row.merged = fields_of(r)?;
            }
            Some(_) => return Err(RegisterError::StateTransition),
            None => row.merged = what.clone(),
        }
        let mut alone = supplied.clone();
        alone.extend(what);
        let theirs = rules::relation(row.id, &alone, Provenance::Local)?;
        let last = self.links.last(row.external);
        row.merge(stored(&theirs, supplied)?, last, self.picks);
        let whole = rules::relation(row.id, &row.merged, Provenance::Local)?;
        row.merged = fields_of(&whole)?;
        Ok(())
    }

    fn work(mut self) -> Result<Worked, RegisterError> {
        let before = World::of(self.local);
        let decls: Vec<ExtraFieldDecl> = self
            .local
            .0
            .values()
            .filter(|held| held.state.live())
            .filter_map(|held| match &held.item {
                Item::Register(Content::Declaration(_, decl)) => Some(decl.clone()),
                _ => None,
            })
            .collect();
        self.read_elements(&decls);
        // What is gone is worked out before the relations are compared, because a relation that leaves
        // makes room for another.
        let gone = self.find_gone(&before);
        self.settle_parents(&before)?;

        let mut world = World::of(self.local);
        for id in self.leaving.iter().chain(&self.going_along) {
            world.take(*id);
        }
        for row in self.elements.iter().filter(|row| row.writes()) {
            world.put(element_item(row)?.item);
        }
        let world = self.read_relations(world)?;
        self.told(&before, &world, gone)
    }

    /// The answer: what is written, and what the preview lists.
    fn told(
        self,
        before: &World,
        world: &World,
        gone: Vec<RegisterItemId>,
    ) -> Result<Worked, RegisterError> {
        let name = |id: &RegisterItemId| {
            let held = self.local.0.get(id);
            held.map(|held| before.name(&held.item)).unwrap_or_default()
        };
        let element_name = |id: &Value| {
            let id = serde_json::from_value::<RegisterItemId>(id.clone()).ok();
            let e = id.and_then(|id| world.elements.get(&id).or(before.elements.get(&id)));
            e.map_or(Value::Null, |e| json!(e.name))
        };
        let mut out = Worked {
            writes: Vec::new(),
            links: Vec::new(),
            deletions: Vec::new(),
            same: 0,
            rows: Vec::new(),
            conflicts: Vec::new(),
            gone: Vec::new(),
            gone_with: 0,
            deleted_here: Vec::new(),
            refused: Vec::new(),
            same_name: 0,
            done: ConnectorDone::default(),
        };

        let source_names: HashMap<&str, &str> = self
            .batch
            .rows
            .iter()
            .filter_map(|row| match &row.item {
                ConnectorItem::Element { supplied, .. } => {
                    Some((row.external_id.as_str(), supplied.get("name")?.as_str()?))
                }
                ConnectorItem::Relation { .. } => None,
            })
            .collect();
        let end_name = |external: &str| match source_names.get(external) {
            Some(name) => (*name).to_owned(),
            None => name(&self.item_of(external)),
        };
        let given: HashMap<&str, &ConnectorItem> = self
            .batch
            .rows
            .iter()
            .map(|row| (row.external_id.as_str(), &row.item))
            .collect();
        let row_name = |external: &str| match given.get(external) {
            Some(ConnectorItem::Relation { kind, from, to, .. }) => {
                let whole = format!("{} {} {}", end_name(from), kind.0, end_name(to));
                whole.trim().to_owned()
            }
            _ => end_name(external),
        };

        let matched: HashSet<RegisterItemId> = self.elements.iter().map(|row| row.id).collect();
        let others: HashSet<(CoreType, String)> = before
            .elements
            .values()
            .filter(|e| !matched.contains(&e.id))
            .map(|e| (e.core_type, e.name.to_lowercase()))
            .collect();

        let mut written = Vec::new();
        let elements = self.elements.iter().map(|row| (row, true));
        for (row, is_element) in elements.chain(self.relations.iter().map(|row| (row, false))) {
            match row.state {
                State::Refused(code) => {
                    out.refused.push(ConnectorRefusal {
                        external_id: row.external.to_owned(),
                        name: row_name(row.external),
                        reason: code.to_owned(),
                    });
                    continue;
                }
                State::DeletedHere => {
                    if let Some(held) = row.held {
                        out.deleted_here.push(LinkedItem {
                            id: row.id,
                            item_kind: held.item.kind().to_owned(),
                            name: row_name(row.external),
                        });
                    }
                    continue;
                }
                State::Use => {}
            }
            if row.parent_left_out {
                out.refused.push(ConnectorRefusal {
                    external_id: row.external.to_owned(),
                    name: row_name(row.external),
                    reason: "RGS_NOT_FOUND".to_owned(),
                });
            }
            out.links
                .push((row.external.to_owned(), row.id, row.last.clone()));
            let item = if row.writes() {
                Some(if is_element {
                    element_item(row)?
                } else {
                    relation_item(row)?
                })
            } else {
                None
            };
            for dispute in &row.disputes {
                let shown = |v: &Value| match dispute.field.as_str() {
                    PARENT => element_name(v),
                    _ => v.clone(),
                };
                if !dispute.taken {
                    out.done.kept += 1;
                }
                out.conflicts.push(FieldConflict {
                    id: row.id,
                    name: name(&row.id),
                    field: dispute.field.clone(),
                    mine: shown(&dispute.mine),
                    theirs: shown(&dispute.theirs),
                });
            }
            let Some(item) = item else {
                out.same += 1;
                continue;
            };
            let change = match (row.held, row.back) {
                (None, _) => Change::Added,
                (_, true) => Change::Back,
                _ => Change::Changed,
            };
            match change {
                Change::Added => out.done.added += 1,
                Change::Changed => out.done.changed += 1,
                Change::Back => out.done.brought_back += 1,
            }
            if let (Change::Added, Item::Register(Content::Element(e))) = (change, &item.item) {
                let is_there = others.contains(&(e.core_type, e.name.to_lowercase()));
                out.same_name += usize::from(is_there);
            }
            if change != Change::Back {
                let row = ImportRowOut {
                    id: row.id,
                    item_kind: item.item.kind().to_owned(),
                    name: world.name(&item.item),
                    change: match change {
                        Change::Changed => ImportChange::Changed,
                        _ => ImportChange::Added,
                    },
                };
                out.rows.push(row);
            }
            written.push((item, change));
        }
        out.rows
            .sort_by(|a, b| (&a.item_kind, &a.name, a.id).cmp(&(&b.item_kind, &b.name, b.id)));
        out.conflicts
            .sort_by(|a, b| (&a.name, a.id, &a.field).cmp(&(&b.name, b.id, &b.field)));
        out.refused
            .sort_by(|a, b| (&a.name, &a.external_id).cmp(&(&b.name, &b.external_id)));

        // spec: ordin-desktop/components/RegisterService#RGS-CI-7
        let all: HashSet<&RegisterItemId> = gone.iter().collect();
        let relations = before.relations.values();
        out.gone_with = relations
            .filter(|r| !all.contains(&r.id) && (all.contains(&r.from) || all.contains(&r.to)))
            .count();
        out.gone = gone
            .iter()
            .map(|id| LinkedItem {
                id: *id,
                item_kind: match before.elements.contains_key(id) {
                    true => "element".to_owned(),
                    false => "relation".to_owned(),
                },
                name: name(id),
            })
            .collect();
        for list in [&mut out.gone, &mut out.deleted_here] {
            // "element" comes before "relation".
            list.sort_by(|a, b| (&a.item_kind, &a.name, a.id).cmp(&(&b.item_kind, &b.name, b.id)));
        }
        // A relation goes with its element, so the picked relations are deleted first.
        out.deletions = self.leaving.iter().copied().collect();
        out.deletions
            .sort_by_key(|id| (before.elements.contains_key(id), *id));
        out.done.deleted = count(self.leaving.len() + self.going_along.len());

        // Parents first.
        let (items, changes): (Vec<FileItem>, Vec<Change>) = written.into_iter().unzip();
        let places = order(&items);
        let mut both: Vec<Option<(FileItem, Change)>> =
            items.into_iter().zip(changes).map(Some).collect();
        out.writes = places.into_iter().filter_map(|n| both[n].take()).collect();
        Ok(out)
    }
}

fn fields_of(item: &impl serde::Serialize) -> Result<Fields, RegisterError> {
    match serde_json::to_value(item)? {
        Value::Object(mut fields) => {
            fields.remove("external_links");
            Ok(fields)
        }
        _ => Err(RegisterError::Store),
    }
}

fn own_parent(held: Option<&Held>) -> Option<RegisterItemId> {
    match held.map(|held| &held.item) {
        Some(Item::Register(Content::Element(e))) => e.parent,
        _ => None,
    }
}

fn parent_in(fields: &Fields) -> Option<RegisterItemId> {
    let id = fields.get(PARENT)?.as_str()?;
    RegisterItemId::parse(id).ok()
}

fn put_parent(fields: &mut Fields, parent: Option<RegisterItemId>) {
    match parent {
        Some(id) => fields.insert(PARENT.to_owned(), json!(id)),
        None => fields.remove(PARENT),
    };
}

/// The elements that are above themselves.
fn in_loops<'a>(
    types: impl Iterator<Item = &'a HashMap<RegisterItemId, Option<RegisterItemId>>>,
) -> HashSet<RegisterItemId> {
    let mut looped = HashSet::new();
    for parents in types {
        let mut done: HashSet<RegisterItemId> = HashSet::new();
        for start in parents.keys() {
            let mut path = Vec::new();
            let mut on_path = HashSet::new();
            let mut at = Some(*start);
            while let Some(id) = at {
                if on_path.contains(&id) {
                    let from = path.iter().position(|p| *p == id).unwrap_or(0);
                    looped.extend(&path[from..]);
                    break;
                }
                if !done.insert(id) {
                    break;
                }
                on_path.insert(id);
                path.push(id);
                at = parents.get(&id).copied().flatten();
            }
        }
    }
    looped
}

fn element_item(row: &Row) -> Result<FileItem, RegisterError> {
    let mut fields = row.merged.clone();
    fields.insert("id".into(), json!(row.id));
    let element: Element = read(&fields)?;
    Ok(FileItem {
        item: Item::Register(Content::Element(element)),
        fields,
    })
}

fn relation_item(row: &Row) -> Result<FileItem, RegisterError> {
    let mut fields = row.merged.clone();
    fields.insert("id".into(), json!(row.id));
    let relation: Relation = read(&fields)?;
    Ok(FileItem {
        item: Item::Register(Content::Relation(relation)),
        fields,
    })
}

fn work_out(
    local: &Local,
    links: &Links,
    batch: &ConnectorBatch,
    picks: &ConnectorPicks,
) -> Result<Worked, RegisterError> {
    Work::new(local, links, batch, picks).work()
}

/// Refuses a pick the preview does not have.
fn offered<T: std::hash::Hash + Eq>(
    pick: &Pick<T>,
    offered: &HashSet<T>,
) -> Result<(), RegisterError> {
    match pick {
        Pick::These(these) if these.iter().any(|one| !offered.contains(one)) => {
            Err(RegisterError::NotFound)
        }
        _ => Ok(()),
    }
}

fn first<T>(mut list: Vec<T>) -> Vec<T> {
    list.truncate(LISTED_MAX);
    list
}

impl Register {
    /// The live elements that come from `scope` of `connector`, with their external ids.
    // spec: ordin-desktop/components/RegisterService#RGS-CI-7
    pub async fn linked_elements(
        &self,
        connector: &ConnectorName,
        scope: &str,
    ) -> Result<Vec<(CoreType, String)>, RegisterError> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT i.core_type, l.external_id FROM register_links l \
             JOIN register_items i ON i.register_id = l.register_id AND i.id = l.item_id \
             WHERE l.register_id = ? AND l.connector = ? AND l.scope = ? AND i.item_kind = 'element' \
             AND i.state NOT IN ('deleted','removed') ORDER BY l.external_id",
        )
        .bind(self.id.to_string())
        .bind(&connector.0)
        .bind(scope)
        .fetch_all(&self.inner.pool)
        .await?;
        rows.into_iter()
            .map(|(core_type, external)| {
                let core_type = serde_json::from_value(Value::String(core_type))?;
                Ok((core_type, external))
            })
            .collect()
    }

    /// Compares what another tool holds with this register and answers what importing it would change.
    /// Writes nothing.
    // spec: ordin-desktop/components/RegisterService#RGS-CI-2
    pub async fn read_change_set(
        &self,
        batch: ConnectorBatch,
    ) -> Result<ConnectorPreview, RegisterError> {
        within_limits(&batch)?;
        let mut tx = self.inner.pool.begin().await?;
        let (local, items) = Local::load(&mut tx, self.id).await?;
        let (links, linked) = Links::load(&mut tx, self.id, &batch.connector, &batch.scope).await?;
        drop(tx);
        let (batch, worked) = aside(move || {
            let worked = work_out(&local, &links, &batch, &ConnectorPicks::default());
            (batch, worked)
        })
        .await?;
        let worked = worked?;
        let (id, at) = (ImportId(uuid::Uuid::now_v7()), self.now());
        let gone_elements = worked.gone.iter().filter(|i| i.item_kind == "element");
        let gone_elements = gone_elements.count();
        let read = ConnectorRead {
            conflicts: worked
                .conflicts
                .iter()
                .map(|c| (c.id, c.field.clone()))
                .collect(),
            gone: worked.gone.iter().map(|i| i.id).collect(),
            deleted_here: worked.deleted_here.iter().map(|i| i.id).collect(),
            batch,
        };
        let preview = ConnectorPreview {
            import_id: id,
            connector: read.batch.connector.clone(),
            scope: read.batch.scope.clone(),
            read_at: at,
            added: worked.done.added,
            changed: worked.done.changed,
            same: count(worked.same),
            rows: first(worked.rows),
            conflicts_total: count(worked.conflicts.len()),
            conflicts: first(worked.conflicts),
            gone_elements: count(gone_elements),
            gone_relations: count(worked.gone.len() - gone_elements),
            gone_with: count(worked.gone_with),
            gone: first(worked.gone),
            deleted_here_total: count(worked.deleted_here.len()),
            deleted_here: first(worked.deleted_here),
            refused_total: count(worked.refused.len()),
            refused: first(worked.refused),
            same_name: count(worked.same_name),
        };
        let kept = Preview {
            id,
            at,
            register: mark(items, linked),
            of: Previewed::Connector(Arc::new(read)),
        };
        lock(&self.inner.previews).insert(self.id, kept);
        tracing::info!(
            target: "ordin::register",
            added = preview.added,
            changed = preview.changed,
            same = preview.same,
            conflicts = preview.conflicts_total,
            gone = preview.gone_elements + preview.gone_relations,
            deleted_here = preview.deleted_here_total,
            refused = preview.refused_total,
            "register.connector_read"
        );
        Ok(preview)
    }

    /// Writes what a preview showed, with the person's picks, whole or not at all.
    // spec: ordin-desktop/components/RegisterService#RGS-CI-8
    pub async fn apply_change_set(
        &self,
        import_id: ImportId,
        picks: ConnectorPicks,
    ) -> Result<ConnectorDone, RegisterError> {
        let writer = self.inner.write.lock().await;
        let (register, Previewed::Connector(read)) = self.previewed(import_id)? else {
            return Err(RegisterError::ImportStale);
        };
        let (connector, scope) = (&read.batch.connector, &read.batch.scope);
        let mut tx = store::begin(&self.inner.pool).await?;
        let (local, items) = Local::load(&mut tx, self.id).await?;
        let (links, linked) = Links::load(&mut tx, self.id, connector, scope).await?;
        if mark(items, linked) != register {
            return Err(RegisterError::ImportStale);
        }
        offered(&picks.take_theirs, &read.conflicts)?;
        offered(&picks.delete_gone, &read.gone)?;
        offered(&picks.bring_back, &read.deleted_here)?;
        let of = Arc::clone(&read);
        let (local, worked) = aside(move || {
            let worked = work_out(&local, &links, &of.batch, &picks);
            (local, worked)
        })
        .await?;
        let worked = worked?;

        // An import never makes an item conflicting, and never deletes one that is.
        let conflicting = Stored::Draft(DraftState::Conflicting);
        let conflicts: Vec<RegisterItemId> = worked
            .deletions
            .iter()
            .filter(|id| local.0.get(id).is_some_and(|h| h.state == conflicting))
            .copied()
            .collect();
        if !conflicts.is_empty() {
            return Err(RegisterError::ConflictsUnresolved { conflicts });
        }
        let by = Provenance::Connector {
            name: connector.clone(),
        };
        for (item, change) in &worked.writes {
            let Item::Register(content) = &item.item else {
                continue;
            };
            let held = local.0.get(&item.item.id());
            let event = match change {
                Change::Added => Event::LocalCreate,
                Change::Changed => Event::LocalEdit,
                Change::Back => Event::ImportAdd,
            };
            let state = store::transition(held.map(|h| h.state), event)?;
            let row = held.and_then(Held::item_row);
            let base = row.and_then(|row| row.base_revision);
            content.write(self, &mut tx, row, state, base, &by).await?;
        }
        let at = self.now();
        write_links(&mut tx, self.id, connector, scope, &worked.links, at).await?;
        for id in &worked.deletions {
            self.delete_in(&mut tx, *id).await?;
        }
        tx.commit().await?;
        lock(&self.inner.previews).remove(&self.id);
        drop(writer);
        self.withdraw_cards().await?;
        let done = worked.done;
        tracing::info!(
            target: "ordin::register",
            added = done.added,
            changed = done.changed,
            kept = done.kept,
            deleted = done.deleted,
            brought_back = done.brought_back,
            "register.connector_imported"
        );
        let mut event = json!(done);
        event["connector"] = json!(connector);
        self.event("register_connector_imported", event).await;
        Ok(done)
    }

    /// Where an element of the draft comes from, and what the other tool last said that is not said here.
    /// Asks nothing over the network.
    // spec: ordin-desktop/components/RegisterService#RGS-CI-9
    pub(crate) async fn sources(&self, row: &ItemRow) -> Result<Vec<SourceOut>, RegisterError> {
        let links: Vec<(String, String, String, Option<String>)> = sqlx::query_as(
            "SELECT connector, scope, exchanged_at, supplied FROM register_links \
             WHERE register_id = ? AND item_id = ? ORDER BY connector, scope",
        )
        .bind(self.id.to_string())
        .bind(row.id.to_string())
        .fetch_all(&self.inner.pool)
        .await?;
        let mine: Fields = serde_json::from_str(&row.body)?;
        let mut sources = Vec::with_capacity(links.len());
        for (connector, scope, at, last) in links {
            let last: Fields = match last {
                Some(last) => serde_json::from_str(&last)?,
                None => Map::new(),
            };
            let mut differs = BTreeMap::new();
            for (field, theirs) in last {
                let own = mine.get(&field).unwrap_or(&Value::Null);
                match (field.as_str(), &theirs) {
                    (PARENT, Value::String(external)) => {
                        let parent = self.linked_parent(&connector, &scope, external).await?;
                        if let Some((_, name)) = parent.filter(|(id, _)| *own != json!(id)) {
                            differs.insert(field, json!(name));
                        }
                    }
                    _ if !alike(own, &theirs) => {
                        differs.insert(field, theirs);
                    }
                    _ => {}
                }
            }
            sources.push(SourceOut {
                connector: ConnectorName::try_from(connector).map_err(|_| RegisterError::Store)?,
                scope,
                read_at: serde_json::from_value(Value::String(at))?,
                differs: differs
                    .into_iter()
                    .map(|(field, theirs)| SourceDifference { field, theirs })
                    .collect(),
            });
        }
        Ok(sources)
    }

    /// The id and the name of the element an external id leads to.
    async fn linked_parent(
        &self,
        connector: &str,
        scope: &str,
        external: &str,
    ) -> Result<Option<(String, String)>, RegisterError> {
        Ok(sqlx::query_as(
            "SELECT i.id, json_extract(i.body, '$.name') FROM register_links l \
             JOIN register_items i ON i.register_id = l.register_id AND i.id = l.item_id \
             WHERE l.register_id = ? AND l.connector = ? AND l.scope = ? AND l.external_id = ? AND i.item_kind = 'element'",
        )
        .bind(self.id.to_string())
        .bind(connector)
        .bind(scope)
        .bind(external)
        .fetch_optional(&self.inner.pool)
        .await?)
    }
}

async fn write_links(
    tx: &mut Transaction<'_, Sqlite>,
    register: RegisterId,
    connector: &ConnectorName,
    scope: &str,
    links: &[(String, RegisterItemId, Fields)],
    at: Timestamp,
) -> Result<(), RegisterError> {
    for some in links.chunks(LINKS_AT_ONCE) {
        let some: Vec<Value> = some
            .iter()
            .map(|(external, id, last)| Ok(json!([external, id, serde_json::to_string(last)?])))
            .collect::<Result<_, RegisterError>>()?;
        sqlx::query(
            "INSERT INTO register_links (register_id, item_id, connector, scope, external_id, exchanged_at, supplied) \
             SELECT ?1, value ->> 1, ?2, ?3, value ->> 0, ?4, value ->> 2 FROM json_each(?5) WHERE true \
             ON CONFLICT(register_id, item_id, connector, scope) DO UPDATE SET external_id = excluded.external_id, \
             exchanged_at = excluded.exchanged_at, supplied = excluded.supplied",
        )
        .bind(register.to_string())
        .bind(&connector.0)
        .bind(scope)
        .bind(at.to_wire())
        .bind(serde_json::to_string(&some)?)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}
