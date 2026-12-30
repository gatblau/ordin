//! The register as a file: written, read back as a preview, and imported (RegisterService.md RGS-IO-1
//! to RGS-IO-3).
//!
//! A file is untrusted. Its size and number of items are limited before anything is kept, every item
//! passes the rules of a normal write, and nothing is written until the person has seen what would
//! change. The check runs on the register as it would be after the import, held in memory: items that
//! break a rule are taken out one at a time, until what is left stands on its own.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use ordin_types::domain::register::planning::{
    self as rules_of, link_name, own_name, principle_fixed, target_fixed, ItemType,
    PlanningContext, PlanningRecord, PrincipleState, TargetLine, TargetState,
};
use ordin_types::domain::register::rules::{self, declaration_id};
use ordin_types::domain::register::{
    check_relation, CoreType, DraftState, Element, ExtraFieldDecl, LiveRelation, Provenance,
    RegisterRefusal, Relation, RelationEnd, WAITS_FOR,
};
use ordin_types::time::Timestamp;
use ordin_types::{RegisterId, RegisterItemId};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;

use crate::connector::Content;
use crate::connector_import::ConnectorRead;
use crate::error::RegisterError;
use crate::model::{
    ImportChange, ImportDone, ImportId, ImportPreview, ImportRefusal, ImportRowOut, RegisterFile,
};
use crate::planning::{self, PlanningRow, ELEMENT_NAME_MAX, ITEM_NAME_MAX};
use crate::registers::{name_of, Register};
use crate::service::lock;
use crate::shared::shared_id;
use crate::store::{self, Event, ItemRow, Stored};

const FORMAT: &str = "ordin-register";
const VERSION: u64 = 1;
const BYTES_MAX: usize = 64 * 1024 * 1024;
pub(crate) const ITEMS_MAX: usize = 100_000;
/// The most rows, and the most refusals, a preview lists.
pub(crate) const LISTED_MAX: usize = 500;
const PREVIEW_MINUTES: i64 = 30;

/// What was read to be imported, with the register it was read against. One place holds the preview of a
/// register file and that of another tool, so the newer replaces the older.
// spec: ordin-desktop/components/RegisterService#RGS-CI-2
pub(crate) struct Preview {
    pub id: ImportId,
    pub at: Timestamp,
    pub register: [u8; 32],
    pub of: Previewed,
}

#[derive(Clone)]
pub(crate) enum Previewed {
    File(Arc<Vec<FileItem>>),
    Connector(Arc<ConnectorRead>),
}

/// What a register file says.
struct Read {
    made_at: Timestamp,
    register_name: Option<String>,
    items: Vec<FileItem>,
}

/// One item of a file: its fields as they came, and what they say.
pub(crate) struct FileItem {
    pub fields: Map<String, Value>,
    pub item: Item,
}

#[derive(Clone)]
pub(crate) enum Item {
    Register(Content),
    Planning(PlanningRecord),
}

impl Item {
    pub(crate) fn id(&self) -> RegisterItemId {
        match self {
            Item::Register(content) => content.id(),
            Item::Planning(record) => record.id(),
        }
    }

    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Item::Register(Content::Declaration(..)) => "field_decl",
            Item::Register(Content::Element(_)) => "element",
            Item::Register(Content::Relation(_)) => "relation",
            Item::Planning(record) => record.kind().as_str(),
        }
    }

    /// The order items are written in, and listed in.
    pub(crate) fn place(&self) -> u8 {
        match self {
            Item::Register(Content::Declaration(..)) => 0,
            Item::Register(Content::Element(_)) => 1,
            Item::Register(Content::Relation(_)) => 2,
            Item::Planning(record) => 3 + record.kind().depth(),
        }
    }

    /// The item without what a file does not hold, to tell whether two say the same.
    fn plain(mut self) -> Item {
        match &mut self {
            Item::Register(Content::Element(e)) => {
                e.provenance = Provenance::Local;
                e.external_links = Vec::new();
            }
            Item::Register(Content::Relation(r)) => r.provenance = Provenance::Local,
            Item::Register(Content::Declaration(..)) => {}
            Item::Planning(record) => {
                record.set_provenance(Provenance::Local);
                match record {
                    PlanningRecord::TargetLine(line) => line.item_name = String::new(),
                    PlanningRecord::PrincipleAssessment(a) => a.element_name = String::new(),
                    PlanningRecord::PrincipleException(e) => e.element_name = String::new(),
                    _ => {}
                }
            }
        }
        self
    }

    fn says_the_same(&self, other: &Item) -> bool {
        match (self.clone().plain(), other.clone().plain()) {
            (
                Item::Register(Content::Declaration(_, a)),
                Item::Register(Content::Declaration(_, b)),
            ) => a == b,
            (Item::Register(Content::Element(a)), Item::Register(Content::Element(b))) => a == b,
            (Item::Register(Content::Relation(a)), Item::Register(Content::Relation(b))) => a == b,
            (Item::Planning(a), Item::Planning(b)) => a == b,
            _ => false,
        }
    }
}

// ---- the local register, in memory ----

/// A stored item that a file's item may meet, live or not.
pub(crate) struct Held {
    pub item: Item,
    pub state: Stored,
    row: HeldRow,
}

impl Held {
    /// The stored row of an element, a relation or a field.
    pub(crate) fn item_row(&self) -> Option<&ItemRow> {
        match &self.row {
            HeldRow::Item(row) => Some(row),
            HeldRow::Planning(_) => None,
        }
    }
}

#[derive(Clone)]
enum HeldRow {
    Item(Box<ItemRow>),
    Planning(Box<PlanningRow>),
}

impl HeldRow {
    fn base(&self) -> Option<i64> {
        match self {
            HeldRow::Item(row) => row.base_revision,
            HeldRow::Planning(row) => row.base_revision,
        }
    }
}

/// Every stored item by the id a file knows it by.
#[derive(Default)]
pub(crate) struct Local(pub HashMap<RegisterItemId, Held>);

fn content_of(row: &ItemRow) -> Result<Content, RegisterError> {
    Ok(match row.item_kind.as_str() {
        "element" => Content::Element(serde_json::from_str(&row.body)?),
        "relation" => Content::Relation(serde_json::from_str(&row.body)?),
        _ => {
            let id = shared_id(row).ok_or(RegisterError::Store)?;
            Content::Declaration(id, serde_json::from_str(&row.body)?)
        }
    })
}

impl Local {
    pub(crate) async fn load(
        conn: &mut SqliteConnection,
        register: RegisterId,
    ) -> Result<(Local, [u8; 32]), RegisterError> {
        let rows = store::load_many(&mut *conn, register, "1 = 1 ORDER BY id", &[]).await?;
        let records = planning::load_many(conn, register, "1 = 1", &[]).await?;
        // Any write changes a row's version, state or shared revision.
        let mut seen = Sha256::new();
        let mut all: HashMap<RegisterItemId, Held> = HashMap::new();
        for row in rows {
            let base = row.base_revision;
            seen.update(format!(
                "{}{}{}{base:?};",
                row.id,
                row.version,
                row.state.as_str()
            ));
            let held = Held {
                item: Item::Register(content_of(&row)?),
                state: row.state,
                row: HeldRow::Item(Box::new(row)),
            };
            // A field removed and declared again may have left two rows; the live one counts.
            let id = held.item.id();
            if !all.get(&id).is_some_and(|other| other.state.live()) {
                all.insert(id, held);
            }
        }
        for row in records {
            let (id, base) = (row.record.id(), row.base_revision);
            seen.update(format!(
                "{id}{}{}{base:?};",
                row.version,
                row.state.as_str()
            ));
            let held = Held {
                item: Item::Planning(row.record.clone()),
                state: row.state,
                row: HeldRow::Planning(Box::new(row)),
            };
            all.insert(id, held);
        }
        Ok((Local(all), seen.finalize().into()))
    }

    pub(crate) fn live(&self, id: RegisterItemId) -> Option<&Held> {
        self.0.get(&id).filter(|held| held.state.live())
    }
}

// ---- the register as it would be ----

#[derive(Default)]
pub(crate) struct World {
    fields: BTreeMap<RegisterItemId, ExtraFieldDecl>,
    pub elements: HashMap<RegisterItemId, Element>,
    /// The elements of each type with their parents.
    parents: HashMap<CoreType, HashMap<RegisterItemId, Option<RegisterItemId>>>,
    pub relations: HashMap<RegisterItemId, Relation>,
    /// The relations that start at an element.
    from: HashMap<RegisterItemId, HashSet<RegisterItemId>>,
    planning: PlanningContext,
}

impl World {
    /// The live items of the local register.
    pub(crate) fn of(local: &Local) -> World {
        let mut world = World::default();
        for held in local.0.values().filter(|held| held.state.live()) {
            world.put(held.item.clone());
        }
        world
    }

    pub(crate) fn put(&mut self, item: Item) {
        self.take(item.id());
        match item {
            Item::Register(Content::Declaration(id, decl)) => {
                self.fields.insert(id, decl);
            }
            Item::Register(Content::Element(e)) => {
                self.parents
                    .entry(e.core_type)
                    .or_default()
                    .insert(e.id, e.parent);
                self.planning.put_item(e.id, ItemType::Element(e.core_type));
                self.elements.insert(e.id, e);
            }
            Item::Register(Content::Relation(r)) => {
                self.from.entry(r.from).or_default().insert(r.id);
                self.planning.put_item(r.id, ItemType::Relation);
                self.relations.insert(r.id, r);
            }
            Item::Planning(record) => self.planning.put(record),
        }
    }

    pub(crate) fn take(&mut self, id: RegisterItemId) {
        self.fields.remove(&id);
        if let Some(e) = self.elements.remove(&id) {
            if let Some(same_type) = self.parents.get_mut(&e.core_type) {
                same_type.remove(&id);
            }
            self.planning.take_item(id);
        }
        if let Some(r) = self.relations.remove(&id) {
            if let Some(beside) = self.from.get_mut(&r.from) {
                beside.remove(&id);
            }
            self.planning.take_item(id);
        }
        self.planning.take(id);
    }

    fn relations_from(&self, id: RegisterItemId) -> impl Iterator<Item = &Relation> {
        let ids = self.from.get(&id).into_iter().flatten();
        ids.filter_map(|id| self.relations.get(id))
    }

    fn element_name(&self, id: RegisterItemId) -> &str {
        self.elements.get(&id).map_or("", |e| e.name.as_str())
    }

    pub(crate) fn name(&self, item: &Item) -> String {
        match item {
            Item::Register(Content::Declaration(_, decl)) => decl.label.clone(),
            Item::Register(Content::Element(e)) => e.name.clone(),
            Item::Register(Content::Relation(r)) => {
                let (from, to) = (self.element_name(r.from), self.element_name(r.to));
                format!("{from} {} {to}", r.kind.0).trim().to_owned()
            }
            Item::Planning(record) => {
                let part = |id| self.planning.get(id).and_then(own_name).map(str::to_owned);
                match record {
                    PlanningRecord::PatternLink(link) => link_name(link, part),
                    PlanningRecord::PatternFollowing(f) => {
                        self.element_name(f.application).to_owned()
                    }
                    PlanningRecord::PatternException(e) => part(e.role).unwrap_or_default(),
                    other => own_name(other).unwrap_or_default().to_owned(),
                }
            }
        }
    }
}

/// What an import would do.
struct Plan {
    /// The items to write, in the order they are written, each with whether it is new here.
    write: Vec<(Item, bool)>,
    same: usize,
    rows: Vec<ImportRowOut>,
    refused: Vec<ImportRefusal>,
    refused_total: usize,
}

impl Plan {
    fn count(&self, added: bool) -> u32 {
        let n = self.write.iter().filter(|(_, new)| *new == added).count();
        u32::try_from(n).unwrap_or(u32::MAX)
    }
}

/// The refusal of one item of the file, before what else the file holds matters.
fn meets(file: &Item, held: Option<&Held>) -> Result<(), RegisterError> {
    let Some(held) = held else { return Ok(()) };
    if held.state == Stored::Draft(DraftState::Conflicting) {
        return Err(RegisterError::ConflictsUnresolved {
            conflicts: vec![file.id()],
        });
    }
    if file.kind() != held.item.kind() {
        return Err(RegisterError::NotFound);
    }
    match (file, &held.item) {
        (Item::Register(Content::Element(a)), Item::Register(Content::Element(b)))
            if a.core_type != b.core_type =>
        {
            Err(RegisterError::CoreFieldNotForType {
                at: "core_type".into(),
            })
        }
        _ => Ok(()),
    }
}

pub(crate) struct Check<'a> {
    pub local: &'a Local,
    pub world: World,
    /// The items of the file that are in the world.
    pub incoming: HashSet<RegisterItemId>,
    /// The items are those of a shared register. One may name what was deleted after it was written: that
    /// was asked where the change was made, so the record counts as its own earlier version here.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-9
    pub shared: bool,
}

impl Check<'_> {
    /// One item against the world it would be in, by the rules of a normal write. Answers the item as
    /// it would be written.
    // spec: ordin-desktop/components/RegisterService#RGS-IO-2
    pub(crate) fn check(&self, of: &FileItem) -> Result<Item, RegisterError> {
        let local = Provenance::Local;
        match &of.item {
            Item::Register(Content::Declaration(id, decl)) => {
                rules::declaration(decl)?;
                let misfit = self.world.elements.values().any(|e| {
                    let value = e.extra.get(&decl.key);
                    e.core_type == decl.core_type
                        && !self.incoming.contains(&e.id)
                        && value.is_some_and(|v| !rules::fits(decl, v))
                });
                if misfit {
                    return Err(RegisterError::FieldInUse);
                }
                Ok(Item::Register(Content::Declaration(*id, decl.clone())))
            }
            Item::Register(Content::Element(e)) => {
                let decls: Vec<ExtraFieldDecl> = if e.extra.is_empty() {
                    Vec::new()
                } else {
                    self.world.fields.values().cloned().collect()
                };
                let element = rules::element(e.id, &of.fields, &decls, local)?;
                if element.parent.is_some() {
                    let none = HashMap::new();
                    let same_type = self.world.parents.get(&element.core_type).unwrap_or(&none);
                    rules::parent(element.id, element.core_type, element.parent, same_type)?;
                }
                Ok(Item::Register(Content::Element(element)))
            }
            Item::Register(Content::Relation(r)) => {
                let relation = rules::relation(r.id, &of.fields, local)?;
                let end = |id: RegisterItemId| {
                    let found = self.world.elements.get(&id);
                    found.map(|e| RelationEnd {
                        id,
                        core_type: e.core_type,
                    })
                };
                let (Some(from), Some(to)) = (end(relation.from), end(relation.to)) else {
                    return Err(RegisterError::NotFound);
                };
                let others = self.world.relations_from(relation.from);
                let live = others
                    .filter(|o| o.id != relation.id)
                    .map(|o| LiveRelation {
                        kind: o.kind.0.as_str(),
                        from: o.from,
                        to: o.to,
                    });
                check_relation(&relation.kind.0, from, to, live).map_err(RegisterRefusal::from)?;
                if relation.kind.0 == WAITS_FOR {
                    rules::waits(relation.from, relation.to, |id| {
                        let of = self.world.relations_from(id);
                        of.filter(|r| r.kind.0 == WAITS_FOR).map(|r| r.to).collect()
                    })?;
                }
                Ok(Item::Register(Content::Relation(relation)))
            }
            Item::Planning(record) => {
                let read = rules_of::record(record.id(), &of.fields, local)?;
                self.record(read).map(Item::Planning)
            }
        }
    }

    fn record(&self, mut record: PlanningRecord) -> Result<PlanningRecord, RegisterError> {
        let context = &self.world.planning;
        let held = self.local.0.get(&record.id());
        let own = self.shared.then(|| record.clone());
        // A record that was deleted here comes back with what it already named.
        let before = held.and_then(|held| match &held.item {
            Item::Planning(record) => Some(record),
            _ => None,
        });
        let before = own.as_ref().or(before);
        context.check(&record, before.as_slice())?;
        if !held.is_some_and(|held| held.state.live()) {
            context.room(&record)?;
        }
        let live = |id| match self.local.live(id).map(|held| &held.item) {
            Some(Item::Planning(record)) => Some(record),
            _ => None,
        };
        let agreed = |r: Option<&PlanningRecord>| matches!(r, Some(PlanningRecord::Target(t)) if t.state == TargetState::Agreed);
        match (&record, live(record.id())) {
            (PlanningRecord::Target(next), Some(PlanningRecord::Target(before))) => {
                target_fixed(before, next)?;
            }
            // A later agreement elsewhere may have other words.
            // spec: ordin-desktop/components/RegisterService#RGS-AP-3
            (PlanningRecord::Principle(next), Some(PlanningRecord::Principle(before)))
                if next.state == PrincipleState::Agreed
                    && before.state == PrincipleState::Agreed
                    && next.agreed_at == before.agreed_at =>
            {
                principle_fixed(before, next)?;
            }
            // The lines of a target that is agreed here, and stays so.
            // spec: ordin-desktop/components/RegisterService#RGS-TP-7
            (PlanningRecord::TargetLine(next), before)
                if agreed(live(next.target)) && agreed(context.get(next.target)) =>
            {
                let before: Option<&TargetLine> = match before {
                    Some(PlanningRecord::TargetLine(line)) => Some(line),
                    _ => None,
                };
                context.line_of_agreed(before, Some(next))?;
            }
            _ => {}
        }
        if let PlanningRecord::TargetLine(line) = &mut record {
            if line.item_name.is_empty() {
                let name = match (&line.item, &line.proposed) {
                    (Some(id), _) => match self.world.relations.get(id) {
                        Some(r) => self
                            .world
                            .name(&Item::Register(Content::Relation(r.clone()))),
                        None => self.world.element_name(*id).to_owned(),
                    },
                    (None, proposed) => proposed
                        .as_ref()
                        .map_or_else(String::new, |p| p.name.clone()),
                };
                line.item_name = name.chars().take(ITEM_NAME_MAX).collect();
            }
        }
        let (element, name) = match &mut record {
            PlanningRecord::PrincipleAssessment(a) => (a.element, &mut a.element_name),
            PlanningRecord::PrincipleException(e) => (e.element, &mut e.element_name),
            _ => return Ok(record),
        };
        if name.is_empty() {
            let of = self.world.element_name(element);
            *name = of.chars().take(ELEMENT_NAME_MAX).collect();
        }
        Ok(record)
    }
}

/// The order the items are checked and written in: what an item needs comes before it.
pub(crate) fn order(file: &[FileItem]) -> Vec<usize> {
    let parents: HashMap<RegisterItemId, RegisterItemId> = file
        .iter()
        .filter_map(|of| match &of.item {
            Item::Register(Content::Element(e)) => Some((e.id, e.parent?)),
            _ => None,
        })
        .collect();
    let mut depths: HashMap<RegisterItemId, usize> = HashMap::new();
    for id in parents.keys() {
        let mut chain = vec![*id];
        let mut seen: HashSet<RegisterItemId> = chain.iter().copied().collect();
        let mut above = 0;
        while let Some(parent) = chain.last().and_then(|id| parents.get(id)) {
            if let Some(known) = depths.get(parent) {
                above = known + 1;
                break;
            }
            if !seen.insert(*parent) {
                break;
            }
            chain.push(*parent);
        }
        for (n, id) in chain.iter().rev().enumerate() {
            depths.entry(*id).or_insert(above + n);
        }
    }
    let mut order: Vec<usize> = (0..file.len()).collect();
    order.sort_by_key(|n| {
        let item = &file[*n].item;
        let depth = depths.get(&item.id()).copied().unwrap_or(0);
        (item.place(), depth, item.id())
    });
    order
}

/// What importing `file` would do to `local`; without `update`, items that differ are left alone.
// spec: ordin-desktop/components/RegisterService#RGS-IO-2
fn plan(local: &Local, file: &[FileItem], update: bool) -> Plan {
    let mut world = World::of(local);
    let mut same = 0;
    let mut wanted: Vec<usize> = Vec::new();
    let mut refused: Vec<(usize, &'static str)> = Vec::new();
    for n in order(file) {
        let item = &file[n].item;
        let live = local.live(item.id());
        if live.is_some_and(|held| held.item.says_the_same(item)) {
            same += 1;
        } else if let Err(error) = meets(item, local.0.get(&item.id())) {
            refused.push((n, error.code()));
        } else if live.is_none() || update {
            wanted.push(n);
        }
    }
    for n in &wanted {
        world.put(file[*n].item.clone());
    }
    let incoming = wanted.iter().map(|n| file[*n].item.id()).collect();
    let mut check = Check {
        local,
        world,
        incoming,
        shared: false,
    };
    // Each pass takes out what breaks a rule, which may leave something else without what it needs.
    let mut ready: Vec<(Item, bool)>;
    loop {
        ready = Vec::with_capacity(wanted.len());
        let before = wanted.len();
        wanted.retain(|n| {
            let of = &file[*n];
            let id = of.item.id();
            let live = check.local.live(id);
            match check.check(of) {
                Ok(item) => {
                    ready.push((item, live.is_none()));
                    true
                }
                Err(error) => {
                    check.incoming.remove(&id);
                    match live {
                        Some(held) => check.world.put(held.item.clone()),
                        None => check.world.take(id),
                    }
                    refused.push((*n, error.code()));
                    false
                }
            }
        });
        if wanted.len() == before {
            break;
        }
    }

    let world = &check.world;
    let mut rows: Vec<(u8, ImportRowOut)> = ready
        .iter()
        .map(|(item, added)| {
            let row = ImportRowOut {
                id: item.id(),
                item_kind: item.kind().to_owned(),
                name: world.name(item),
                change: if *added {
                    ImportChange::Added
                } else {
                    ImportChange::Changed
                },
            };
            (item.place(), row)
        })
        .collect();
    rows.sort_by(|(a, x), (b, y)| {
        (a, &x.item_kind, &x.name, x.id).cmp(&(b, &y.item_kind, &y.name, y.id))
    });
    rows.truncate(LISTED_MAX);
    let refused_total = refused.len();
    let mut refusals: Vec<(u8, ImportRefusal)> = refused
        .into_iter()
        .map(|(n, reason)| {
            let item = &file[n].item;
            let refusal = ImportRefusal {
                id: item.id(),
                name: world.name(item),
                reason: reason.to_owned(),
            };
            (item.place(), refusal)
        })
        .collect();
    refusals.sort_by(|(a, x), (b, y)| (a, &x.name, x.id).cmp(&(b, &y.name, y.id)));
    refusals.truncate(LISTED_MAX);
    Plan {
        write: ready,
        same,
        rows: rows.into_iter().map(|(_, row)| row).collect(),
        refused: refusals.into_iter().map(|(_, refusal)| refusal).collect(),
        refused_total,
    }
}

// ---- the file ----

/// Reads a file's items; nothing about the register matters yet.
// spec: ordin-desktop/components/RegisterService#RGS_IMPORT_UNREADABLE
// spec: ordin-desktop/components/RegisterService#RGS_IMPORT_TOO_NEW
fn parse(bytes: &[u8]) -> Result<Read, RegisterError> {
    let unreadable = RegisterError::ImportUnreadable;
    if bytes.len() > BYTES_MAX {
        return Err(unreadable);
    }
    let Ok(Value::Object(mut file)) = serde_json::from_slice(bytes) else {
        return Err(unreadable);
    };
    if file.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(unreadable);
    }
    match file.get("version").and_then(Value::as_u64) {
        Some(VERSION) => {}
        Some(newer) if newer > VERSION => return Err(RegisterError::ImportTooNew),
        _ => return Err(unreadable),
    }
    let made_at = file
        .remove("made_at")
        .and_then(|at| serde_json::from_value(at).ok())
        .ok_or(RegisterError::ImportUnreadable)?;
    // The file is untrusted: a name no register could have is no name.
    // spec: ordin-desktop/components/RegisterService#RGS-NR-8
    let name = file.get("name").and_then(Value::as_str);
    let register_name = name
        .and_then(|name| name_of(name).ok())
        .map(|(name, _)| name);
    let mut arrays = Vec::with_capacity(4);
    for name in ["fields", "elements", "relations", "planning"] {
        let Some(Value::Array(items)) = file.remove(name) else {
            return Err(unreadable);
        };
        arrays.push((name, items));
    }
    if arrays.iter().map(|(_, items)| items.len()).sum::<usize>() > ITEMS_MAX {
        return Err(unreadable);
    }
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    for (name, values) in arrays {
        for value in values {
            let item = match name {
                "fields" => serde_json::from_value(value.clone()).map(|decl: ExtraFieldDecl| {
                    let id = declaration_id(decl.core_type.as_str(), &decl.key.0);
                    Item::Register(Content::Declaration(id, decl))
                }),
                "elements" => serde_json::from_value(value.clone())
                    .map(|e| Item::Register(Content::Element(e))),
                "relations" => serde_json::from_value(value.clone())
                    .map(|r| Item::Register(Content::Relation(r))),
                _ => serde_json::from_value(value.clone()).map(Item::Planning),
            };
            let (Ok(item), Value::Object(fields)) = (item, value) else {
                return Err(unreadable);
            };
            if !seen.insert(item.id()) {
                return Err(unreadable);
            }
            items.push(FileItem { fields, item });
        }
    }
    Ok(Read {
        made_at,
        register_name,
        items,
    })
}

/// An item as the file holds it.
pub(crate) fn exported(item: &Item) -> Result<Value, RegisterError> {
    let mut value = match item {
        Item::Register(Content::Declaration(_, decl)) => serde_json::to_value(decl)?,
        Item::Register(Content::Element(e)) => serde_json::to_value(e)?,
        Item::Register(Content::Relation(r)) => serde_json::to_value(r)?,
        Item::Planning(record) => serde_json::to_value(record)?,
    };
    if let Value::Object(fields) = &mut value {
        fields.remove("provenance");
        fields.remove("external_links");
    }
    Ok(value)
}

/// Runs work that takes a processor for a while where it holds up nothing else.
pub(crate) async fn aside<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, RegisterError> {
    tokio::task::spawn_blocking(work).await.map_err(|error| {
        tracing::error!(target: "ordin::register", error = %error, "register.file_work_failed");
        RegisterError::Store
    })
}

impl Register {
    /// The whole local register as one file.
    // spec: ordin-desktop/components/RegisterService#RGS-IO-1
    pub async fn export_file(&self) -> Result<RegisterFile, RegisterError> {
        let mut tx = self.inner.pool.begin().await?;
        let (local, _) = Local::load(&mut tx, self.id).await?;
        let name = self.name(&mut tx).await?;
        drop(tx);
        let made_at = self.now();
        let file = aside(move || {
            let mut live: Vec<&Item> = local
                .0
                .values()
                .filter(|held| held.state.live())
                .map(|held| &held.item)
                .collect();
            live.sort_by_key(|item| item.id());
            let part = |wanted: fn(&Item) -> bool| {
                let items = live.iter().filter(|item| wanted(item));
                items
                    .map(|item| exported(item))
                    .collect::<Result<Vec<_>, _>>()
            };
            let file = json!({
                "format": FORMAT,
                "version": VERSION,
                "made_at": made_at,
                "app_version": env!("CARGO_PKG_VERSION"),
                "name": name,
                "fields": part(|i| matches!(i, Item::Register(Content::Declaration(..))))?,
                "elements": part(|i| matches!(i, Item::Register(Content::Element(_))))?,
                "relations": part(|i| matches!(i, Item::Register(Content::Relation(_))))?,
                "planning": part(|i| matches!(i, Item::Planning(_)))?,
            });
            Ok::<_, RegisterError>(RegisterFile {
                bytes: serde_json::to_vec(&file)?,
                items: u32::try_from(live.len()).unwrap_or(u32::MAX),
            })
        })
        .await??;
        tracing::info!(target: "ordin::register", items = file.items, "register_exported");
        Ok(file)
    }

    /// Reads a register file and answers what importing it would change. Writes nothing.
    // spec: ordin-desktop/components/RegisterService#RGS-IO-2
    pub async fn read_import(&self, bytes: Vec<u8>) -> Result<ImportPreview, RegisterError> {
        let Read {
            made_at,
            register_name,
            items,
        } = aside(move || parse(&bytes)).await??;
        let mut tx = self.inner.pool.begin().await?;
        let (local, register) = Local::load(&mut tx, self.id).await?;
        drop(tx);
        let items = Arc::new(items);
        let read = items.clone();
        let plan = aside(move || plan(&local, &read, true)).await?;
        let id = ImportId(uuid::Uuid::now_v7());
        let read = Preview {
            id,
            at: self.now(),
            register,
            of: Previewed::File(items),
        };
        lock(&self.inner.previews).insert(self.id, read);
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        let preview = ImportPreview {
            import_id: id,
            register_name,
            made_at,
            added: plan.count(true),
            changed: plan.count(false),
            same: count(plan.same),
            rows: plan.rows,
            refused: plan.refused,
            refused_total: count(plan.refused_total),
        };
        tracing::info!(
            target: "ordin::register",
            added = preview.added,
            changed = preview.changed,
            same = preview.same,
            refused = preview.refused_total,
            "register_import_read"
        );
        Ok(preview)
    }

    /// The preview `import_id` names, while it is the newest of this register and not too old.
    pub(crate) fn previewed(
        &self,
        import_id: ImportId,
    ) -> Result<([u8; 32], Previewed), RegisterError> {
        let oldest = self.now().0 - chrono::Duration::minutes(PREVIEW_MINUTES);
        let mut previews = lock(&self.inner.previews);
        if previews.get(&self.id).is_some_and(|p| p.at.0 < oldest) {
            previews.remove(&self.id);
        }
        previews
            .get(&self.id)
            .filter(|p| p.id == import_id)
            .map(|p| (p.register, p.of.clone()))
            .ok_or(RegisterError::ImportStale)
    }

    /// Imports a file that was read: what is not here and, with `update`, what differs.
    // spec: ordin-desktop/components/RegisterService#RGS-IO-3
    // spec: ordin-desktop/components/RegisterService#RGS_IMPORT_STALE
    pub async fn apply_import(
        &self,
        import_id: ImportId,
        update: bool,
    ) -> Result<ImportDone, RegisterError> {
        let writer = self.inner.write.lock().await;
        let (register, Previewed::File(items)) = self.previewed(import_id)? else {
            return Err(RegisterError::ImportStale);
        };
        let mut tx = store::begin(&self.inner.pool).await?;
        let (local, now) = Local::load(&mut tx, self.id).await?;
        if now != register {
            return Err(RegisterError::ImportStale);
        }
        let (local, plan) = aside(move || {
            let plan = plan(&local, &items, update);
            (local, plan)
        })
        .await?;
        let by = Provenance::Local;
        for (item, added) in &plan.write {
            let held = local.0.get(&item.id());
            let event = if *added {
                Event::ImportAdd
            } else {
                Event::LocalEdit
            };
            let state = store::transition(held.map(|h| h.state), event)?;
            let base = held.and_then(|h| h.row.base());
            match (item, held.map(|h| &h.row)) {
                (Item::Register(content), Some(HeldRow::Item(row))) => {
                    content
                        .write(self, &mut tx, Some(&**row), state, base, &by)
                        .await?;
                }
                (Item::Register(content), _) => {
                    content.write(self, &mut tx, None, state, base, &by).await?;
                }
                (Item::Planning(record), row) => {
                    let row = match row {
                        Some(HeldRow::Planning(row)) => Some(&**row),
                        _ => None,
                    };
                    planning::write(&mut tx, self.id, row, record, state, base, self.now()).await?;
                }
            }
        }
        tx.commit().await?;
        lock(&self.inner.previews).remove(&self.id);
        drop(writer);
        self.withdraw_cards().await?;
        self.refresh_decls().await?;
        let done = ImportDone {
            added: plan.count(true),
            changed: plan.count(false),
        };
        tracing::info!(
            register.action = "import",
            register.tier = "local",
            added = done.added,
            changed = done.changed,
            "register.written"
        );
        self.event("register_imported", json!(done)).await;
        Ok(done)
    }
}
