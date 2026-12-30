//! Connecting a register to the folder of a repository and taking in what others published there
//! (RegisterService.md RGS-GS-3 to RGS-GS-10, RGS-GS-15 and RGS-GS-16).
//!
//! What is in the folder is read and checked before anything is written: `read_news` answers what would
//! change in the shared copy, and `take_in` writes that, and the draft with it, in one transaction.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

use ordin_types::domain::register::planning::{own_name, PlanningKind};
use ordin_types::domain::register::rules::declaration_id;
use ordin_types::domain::register::{
    FolderPlace, LeftOutItem, RegisterChange, SharedAccess, SharedPlace, SharedRevision,
};
use ordin_types::time::Timestamp;
use ordin_types::{ApprovalId, RegisterId, RegisterItemId, WorkspaceId};
use serde_json::{json, Value};
use sqlx::{Sqlite, SqliteConnection, Transaction};
use uuid::Uuid;

use crate::connector::Content;
use crate::error::RegisterError;
use crate::file::{aside, order, Check, FileItem, Item, Local, World};
use crate::folder::{label, FolderFile, FolderHolds, FolderLook, FolderTip, SharedFolders};
use crate::folder_items::{
    id_in, is_item, item_of, read_item, text_of, to_check, Fault, Head, BYTES_MAX, HEAD, TOO_LARGE,
    UNREADABLE, WRONG_NAME,
};
use crate::model::{PullOutcome, RegisterStatus, RegisterSummary, SharedItem};
use crate::registers::Register;
use crate::service::{lock, RegisterService};
use crate::shared::Applied;
use crate::store;

const LOG: &str = "ordin::register";
/// The most item files of one shared register.
const FILES_MAX: usize = 50_000;
/// The files read in one go.
const READ_MANY: usize = 500;
/// A look within so many seconds of the last one asks nobody.
const LOOK_AGAIN: i64 = 60;
/// The most characters of a path or a name in the list of files left out.
const SHOWN_MAX: usize = 200;

/// The place a register is shared through, and the state last taken in from it.
pub(crate) struct Folder {
    pub place: FolderPlace,
    pub shared_id: Option<Uuid>,
    pub commit: Option<String>,
    pub tree: Option<String>,
    pub access: SharedAccess,
    pub newer: bool,
    pub checked_at: Option<Timestamp>,
    pub trouble: Option<String>,
}

/// One item of the shared copy.
// spec: ordin-desktop/components/RegisterService#RGS-GS-3
#[derive(Debug, Clone)]
pub(crate) struct SharedRow {
    pub kind: String,
    pub path: String,
    pub file_id: String,
    pub body: String,
}

impl SharedRow {
    pub(crate) fn item(&self) -> Result<Item, RegisterError> {
        item_of(&self.kind, serde_json::from_str(&self.body)?).ok_or(RegisterError::Store)
    }
}

/// A file that was not taken in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LeftRow {
    pub file_id: String,
    pub item_id: Option<RegisterItemId>,
    pub code: String,
}

/// The shared copy of a register: its last good content, and the files that were left out.
#[derive(Default)]
pub(crate) struct SharedCopy {
    /// The state number; 0 before the first.
    pub number: i64,
    pub rows: HashMap<RegisterItemId, SharedRow>,
    pub left: HashMap<String, LeftRow>,
}

/// A new content of an item, with the file it is in.
pub(crate) struct Taken {
    pub item: Item,
    pub path: String,
    pub file_id: String,
    pub text: String,
}

/// What the folder would change in the shared copy.
#[derive(Default)]
pub(crate) struct News {
    pub taken: Vec<Taken>,
    /// The items that go, with their kinds.
    pub gone: Vec<(RegisterItemId, String)>,
    /// The items whose file has another form and the same content.
    pub refiled: Vec<(RegisterItemId, String)>,
    /// The whole list of the files left out.
    pub left: HashMap<String, LeftRow>,
}

/// A look at a place: what is there now.
pub(crate) struct Seen {
    pub tip: FolderTip,
    pub files: Vec<FolderFile>,
    pub head: Option<Head>,
}

/// What a get did, for the publish that may follow it.
pub(crate) struct Got {
    pub outcome: PullOutcome,
    pub seen: Seen,
}

fn access_text(access: SharedAccess) -> &'static str {
    match access {
        SharedAccess::ReadWrite => "read_write",
        SharedAccess::ReadOnly => "read_only",
    }
}

fn wire(raw: Option<String>) -> Result<Option<Timestamp>, RegisterError> {
    Ok(raw
        .map(|at| serde_json::from_value(Value::String(at)))
        .transpose()?)
}

/// `text` with at most `max` characters, the middle left out.
fn cut_middle(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        return text.to_owned();
    }
    let start = (max - 1) / 2;
    let end = max - 1 - start;
    let head = text.chars().take(start);
    head.chain(['…'])
        .chain(text.chars().skip(count - end))
        .collect()
}

/// What is at a place: its tip, its files and the register it holds.
// spec: ordin-desktop/components/RegisterService#RGS-GS-7
pub(crate) async fn see(
    folders: &dyn SharedFolders,
    place: &FolderPlace,
) -> Result<Seen, RegisterError> {
    let tip = folders.fetch(place).await?;
    let files = match &tip.commit {
        Some(commit) => folders.list(place, commit).await?,
        None => Vec::new(),
    };
    let head = match files.iter().find(|file| file.path == HEAD) {
        None => None,
        Some(file) if !file.regular || file.size > BYTES_MAX => {
            return Err(RegisterError::SharedUnreadable)
        }
        Some(file) => {
            let read = folders.read(place, std::slice::from_ref(&file.file_id), BYTES_MAX);
            let bytes = read.await?.pop().ok_or(RegisterError::Store)?;
            Some(Head::read(&bytes)?)
        }
    };
    Ok(Seen { tip, files, head })
}

/// What the folder changes in `copy`; the register that is there is the one that was taken in before.
// spec: ordin-desktop/components/RegisterService#RGS-GS-7
// spec: ordin-desktop/components/RegisterService#RGS_SHARED_TOO_LARGE
async fn read_news(
    folders: &dyn SharedFolders,
    place: &FolderPlace,
    files: &[FolderFile],
    copy: SharedCopy,
) -> Result<(SharedCopy, News), RegisterError> {
    let files: Vec<&FolderFile> = files.iter().filter(|f| is_item(&f.path)).collect();
    if files.len() > FILES_MAX {
        return Err(RegisterError::SharedTooLarge);
    }
    let at: HashMap<&str, (RegisterItemId, &str)> = copy
        .rows
        .iter()
        .map(|(id, row)| (row.path.as_str(), (*id, row.file_id.as_str())))
        .collect();
    let mut left = HashMap::new();
    let mut wanted: Vec<FolderFile> = Vec::new();
    for file in &files {
        let here = at.get(file.path.as_str());
        if here.is_some_and(|(_, file_id)| *file_id == file.file_id) {
            continue;
        }
        let known = copy.left.get(&file.path);
        let fault = |code: &str| LeftRow {
            file_id: file.file_id.clone(),
            item_id: here.map(|(id, _)| *id).or_else(|| id_in(&file.path)),
            code: code.to_owned(),
        };
        if !file.regular {
            left.insert(file.path.clone(), fault(UNREADABLE));
        } else if file.size > BYTES_MAX {
            left.insert(file.path.clone(), fault(TOO_LARGE));
        } else if let Some(row) = known.filter(|row| {
            // A file that broke a rule is read again: what it needs may have come since.
            row.file_id == file.file_id && [UNREADABLE, WRONG_NAME].contains(&row.code.as_str())
        }) {
            left.insert(file.path.clone(), row.clone());
        } else {
            wanted.push((*file).clone());
        }
    }
    let there: HashSet<String> = files.iter().map(|f| f.path.clone()).collect();
    drop(at);
    let mut read = Vec::with_capacity(wanted.len());
    for part in wanted.chunks(READ_MANY) {
        let ids: Vec<String> = part.iter().map(|f| f.file_id.clone()).collect();
        let bytes = folders.read(place, &ids, BYTES_MAX).await?;
        if bytes.len() != part.len() {
            return Err(RegisterError::Store);
        }
        read.extend(part.iter().cloned().zip(bytes));
    }
    aside(move || {
        let news = news_of(&copy, read, left, &there)?;
        Ok((copy, news))
    })
    .await?
}

/// One item of the register as it would be.
struct Slot {
    path: String,
    file_id: String,
    /// It differs from the shared copy.
    changed: bool,
    /// Its content in the shared copy, for when the new one breaks a rule.
    before: Option<FileItem>,
    out: bool,
}

/// Reads the files and checks the register as it would be; what breaks a rule keeps its last good content,
/// or goes.
// spec: ordin-desktop/components/RegisterService#RGS-GS-8
// spec: ordin-desktop/components/RegisterService#RGS-GS-9
fn news_of(
    copy: &SharedCopy,
    read: Vec<(FolderFile, Vec<u8>)>,
    mut left: HashMap<String, LeftRow>,
    there: &HashSet<String>,
) -> Result<News, RegisterError> {
    let mut refiled = Vec::new();
    let mut fresh: HashMap<RegisterItemId, (FolderFile, Item)> = HashMap::new();
    for (file, bytes) in read {
        let fault = match read_item(&file.path, &bytes) {
            Err(Fault { code, id }) => (code, id.or_else(|| id_in(&file.path))),
            Ok(item) => {
                let id = item.id();
                let row = copy.rows.get(&id);
                // An id has one kind: the one it was first shared with.
                let other = row.is_some_and(|r| r.path != file.path) || fresh.contains_key(&id);
                if other {
                    (RegisterError::NotFound.code(), Some(id))
                } else if row.is_some_and(|r| text_of(&item).is_ok_and(|text| text == r.body)) {
                    refiled.push((id, file.file_id));
                    continue;
                } else {
                    fresh.insert(id, (file, item));
                    continue;
                }
            }
        };
        let (code, item_id) = fault;
        left.insert(
            file.path,
            LeftRow {
                file_id: file.file_id,
                item_id,
                code: code.to_owned(),
            },
        );
    }
    // The item of a file with the wrong name is there all the same, so it was not deleted.
    let misnamed: HashSet<RegisterItemId> = left
        .values()
        .filter(|row| row.code == WRONG_NAME)
        .filter_map(|row| row.item_id)
        .collect();

    let mut gone: Vec<(RegisterItemId, String)> = Vec::new();
    let mut items: Vec<FileItem> = Vec::with_capacity(copy.rows.len() + fresh.len());
    let mut slots: Vec<Slot> = Vec::with_capacity(items.capacity());
    for (id, row) in &copy.rows {
        if !there.contains(&row.path) && !misnamed.contains(id) {
            gone.push((*id, row.kind.clone()));
            continue;
        }
        let before = to_check(row.item()?)?;
        let (path, file_id, item, held) = match fresh.remove(id) {
            None => (row.path.clone(), row.file_id.clone(), before, None),
            Some((file, item)) => (file.path, file.file_id, to_check(item)?, Some(before)),
        };
        items.push(item);
        slots.push(Slot {
            path,
            file_id,
            changed: held.is_some(),
            before: held,
            out: false,
        });
    }
    for (file, item) in fresh.into_values() {
        items.push(to_check(item)?);
        slots.push(Slot {
            path: file.path,
            file_id: file.file_id,
            changed: true,
            before: None,
            out: false,
        });
    }
    if !gone.is_empty() || slots.iter().any(|slot| slot.changed) {
        check_all(&mut items, &mut slots, &mut left);
    }

    let mut taken = Vec::new();
    for (of, slot) in items.into_iter().zip(slots) {
        let id = of.item.id();
        if slot.out {
            if let Some(row) = copy.rows.get(&id) {
                gone.push((id, row.kind.clone()));
            }
        } else if slot.changed {
            taken.push(Taken {
                text: text_of(&of.item)?,
                item: of.item,
                path: slot.path,
                file_id: slot.file_id,
            });
        }
    }
    let gone_ids: HashSet<RegisterItemId> = gone.iter().map(|(id, _)| *id).collect();
    refiled.retain(|(id, _)| !gone_ids.contains(id));
    Ok(News {
        taken,
        gone,
        refiled,
        left,
    })
}

/// Checks every item against the register it would be in, until nothing breaks a rule. An item that breaks
/// one goes back to its earlier content, and out when that breaks one too, so this ends.
// spec: ordin-desktop/components/RegisterService#RGS-GS-9
fn check_all(items: &mut [FileItem], slots: &mut [Slot], left: &mut HashMap<String, LeftRow>) {
    let mut world = World::default();
    for of in items.iter() {
        world.put(of.item.clone());
    }
    let changed = |(of, slot): (&FileItem, &Slot)| slot.changed.then(|| of.item.id());
    let incoming = items.iter().zip(slots.iter()).filter_map(changed).collect();
    let none = Local::default();
    let mut check = Check {
        local: &none,
        world,
        incoming,
        shared: true,
    };
    let order = order(items);
    loop {
        let mut broken = false;
        for n in &order {
            let slot = &mut slots[*n];
            if slot.out {
                continue;
            }
            let Err(error) = check.check(&items[*n]) else {
                continue;
            };
            broken = true;
            let id = items[*n].item.id();
            check.incoming.remove(&id);
            // The first rule it broke is the one of the file as it is now.
            left.entry(slot.path.clone()).or_insert_with(|| LeftRow {
                file_id: slot.file_id.clone(),
                item_id: Some(id),
                code: error.code().to_owned(),
            });
            slot.changed = false;
            match slot.before.take() {
                Some(before) => {
                    check.world.put(before.item.clone());
                    items[*n] = before;
                }
                None => {
                    check.world.take(id);
                    slot.out = true;
                }
            }
        }
        if !broken {
            return;
        }
    }
}

/// An item that breaks a rule, with the items it names.
pub(crate) struct Breach {
    pub id: RegisterItemId,
    pub code: &'static str,
    pub refers: Vec<RegisterItemId>,
}

/// The items that break a rule in the register that `items` make.
// spec: ordin-desktop/components/RegisterService#RGS-GS-11
pub(crate) fn breaches(items: &[FileItem], changed: HashSet<RegisterItemId>) -> Vec<Breach> {
    let mut world = World::default();
    for of in items {
        world.put(of.item.clone());
    }
    let none = Local::default();
    let check = Check {
        local: &none,
        world,
        incoming: changed,
        shared: true,
    };
    let broken = |of: &FileItem| {
        let error = check.check(of).err()?;
        Some(Breach {
            id: of.item.id(),
            code: error.code(),
            refers: named_by(&of.item),
        })
    };
    items.iter().filter_map(broken).collect()
}

/// The items an item names.
fn named_by(item: &Item) -> Vec<RegisterItemId> {
    match item {
        Item::Register(Content::Declaration(..)) => Vec::new(),
        Item::Register(Content::Element(e)) => {
            let decls = e.extra.keys();
            let decls = decls.map(|key| declaration_id(e.core_type.as_str(), &key.0));
            e.parent.into_iter().chain(decls).collect()
        }
        Item::Register(Content::Relation(r)) => vec![r.from, r.to],
        Item::Planning(record) => {
            let named = record.records().into_iter().chain(record.items());
            named.map(|(_, id)| id).chain(record.parent()).collect()
        }
    }
}

/// The place of a kind in the order items are written in.
fn place_of(kind: &str) -> u8 {
    match kind {
        "field_decl" => 0,
        "element" => 1,
        "relation" => 2,
        record => 3 + PlanningKind::parse(record).map_or(0, PlanningKind::depth),
    }
}

/// The change that brings an item in.
pub(crate) fn change_to(item: &Item) -> RegisterChange {
    let base = None;
    match item.clone() {
        Item::Register(Content::Declaration(_, decl)) => {
            RegisterChange::DeclareField { decl, base }
        }
        Item::Register(Content::Element(element)) => {
            RegisterChange::UpsertElement { element, base }
        }
        Item::Register(Content::Relation(relation)) => {
            RegisterChange::UpsertRelation { relation, base }
        }
        Item::Planning(record) => RegisterChange::UpsertPlanning { record, base },
    }
}

impl RegisterService {
    /// Gives the register the folders it can be shared through; once, before `start`.
    pub fn set_shared_folders(&self, folders: Arc<dyn SharedFolders>) {
        if self.inner.started.get().is_some() || self.inner.folders.set(folders).is_err() {
            tracing::error!(target: LOG, "register.shared_folders_too_late");
        }
    }

    pub(crate) fn folders(&self) -> Result<Arc<dyn SharedFolders>, RegisterError> {
        let folders = self.inner.folders.get().cloned();
        folders.ok_or(RegisterError::NotConnected)
    }

    /// The register of this computer that has the place.
    async fn at_place(&self, place: &FolderPlace) -> Result<Option<RegisterId>, RegisterError> {
        let found: Option<String> = sqlx::query_scalar(
            "SELECT register_id FROM register_folders WHERE host = ? AND repository = ? AND branch = ? AND folder = ?",
        )
        .bind(&place.host)
        .bind(&place.repository)
        .bind(&place.branch)
        .bind(&place.folder)
        .fetch_optional(&self.inner.pool)
        .await?;
        found
            .map(|id| RegisterId::parse(&id).map_err(|_| RegisterError::Store))
            .transpose()
    }

    async fn look(&self, address: &str) -> Result<(FolderLook, Seen), RegisterError> {
        let place = self.folders()?.place(address).await?;
        self.look_at(place).await
    }

    async fn look_at(&self, place: FolderPlace) -> Result<(FolderLook, Seen), RegisterError> {
        let folders = self.folders()?;
        let access = folders.access(&place).await?;
        let seen = see(&*folders, &place).await?;
        let items = seen.files.iter().filter(|f| is_item(&f.path)).count();
        let used_by = match self.at_place(&place).await? {
            Some(id) => Some(self.summary(id).await?),
            None => None,
        };
        let look = FolderLook {
            label: label(&place.repository, &place.folder),
            place,
            access,
            holds: seen.head.as_ref().map(|head| FolderHolds {
                shared_id: head.shared_id,
                name: head.name.clone(),
                items: u32::try_from(items).unwrap_or(u32::MAX),
            }),
            used_by,
        };
        Ok((look, seen))
    }

    /// What is at an address. It connects nothing and changes no register.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-4
    pub async fn look_at_folder(&self, address: &str) -> Result<FolderLook, RegisterError> {
        self.look(address).await.map(|(look, _)| look)
    }

    /// Makes the register at an address the one of a workspace: the one of this computer that has the
    /// place, or a new one.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-16
    pub async fn open_shared(
        &self,
        workspace: WorkspaceId,
        address: &str,
    ) -> Result<RegisterSummary, RegisterError> {
        let place = self.folders()?.place(address).await?;
        self.open_shared_at(workspace, place).await
    }

    /// The same for a place that is known, as a team workspace names it.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-16
    pub async fn open_shared_at(
        &self,
        workspace: WorkspaceId,
        place: FolderPlace,
    ) -> Result<RegisterSummary, RegisterError> {
        let _team = self.inner.team.lock().await;
        let (look, seen) = self.look_at(place).await?;
        let holds = look.holds.as_ref().ok_or(RegisterError::SharedGone)?;
        if let Some(used_by) = &look.used_by {
            self.set_workspace(workspace, used_by.id).await?;
            return self.summary(used_by.id).await;
        }
        let made = self.create_as(&holds.name).await?;
        let register = self.one(made.id);
        let opened = async {
            register.connect_to(look, seen).await?;
            self.set_workspace(workspace, made.id).await
        };
        if let Err(error) = opened.await {
            if let Err(error) = self.discard(made.id).await {
                tracing::warn!(target: LOG, code = error.code(), "register.discard_failed");
            }
            self.tell_places().await;
            return Err(error);
        }
        self.summary(made.id).await
    }

    /// A new register with the name, followed by " (2)" and upwards when it is in use here.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-16
    async fn create_as(&self, name: &str) -> Result<RegisterSummary, RegisterError> {
        let mut n = 1;
        loop {
            let end = if n == 1 {
                String::new()
            } else {
                format!(" ({n})")
            };
            let room = crate::registers::NAME_MAX - end.chars().count();
            let start: String = name.chars().take(room).collect();
            let made = self
                .create(format!("{}{end}", start.trim_end()), None)
                .await;
            match made {
                // There are at most 50 registers, so a free name is found.
                Err(RegisterError::RegisterName) => n += 1,
                made => return made,
            }
        }
    }

    /// Tells the folders which places are in use, so that no other copy is kept.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-17
    pub(crate) async fn tell_places(&self) {
        let Ok(folders) = self.folders() else { return };
        let rows: Result<Vec<(String, String, String, String)>, sqlx::Error> =
            sqlx::query_as("SELECT host, repository, branch, folder FROM register_folders")
                .fetch_all(&self.inner.pool)
                .await;
        match rows {
            Ok(rows) => {
                let place = |(host, repository, branch, folder)| FolderPlace {
                    host,
                    repository,
                    branch,
                    folder,
                };
                folders.in_use(rows.into_iter().map(place).collect()).await;
            }
            Err(error) => {
                tracing::warn!(target: LOG, error = %error, "register.places_unread");
            }
        }
    }

    /// Takes back the cards of publishes that an update of the register withdrew.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-6
    pub(crate) async fn take_back_withdrawn(&self) -> Result<(), RegisterError> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT register_id, approval_id FROM register_publish_requests WHERE state = 'withdrawn'",
        )
        .fetch_all(&self.inner.pool)
        .await?;
        for id in rows.iter().filter_map(|(_, id)| ApprovalId::parse(id).ok()) {
            let card = self.inner.approvals.get(id).await;
            if card
                .is_ok_and(|card| card.state == ordin_types::domain::runs::ApprovalState::Pending)
            {
                crate::shared::take_back(&self.inner, id).await;
            }
        }
        Ok(())
    }
}

pub(crate) async fn load_copy(
    conn: &mut SqliteConnection,
    register: RegisterId,
) -> Result<SharedCopy, RegisterError> {
    type Row = (String, String, String, String, String);
    let id = register.to_string();
    let number: i64 =
        sqlx::query_scalar("SELECT last_pull_revision FROM register_registers WHERE id = ?")
            .bind(&id)
            .fetch_one(&mut *conn)
            .await?;
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT id, item_kind, path, file_id, body FROM register_shared WHERE register_id = ?",
    )
    .bind(&id)
    .fetch_all(&mut *conn)
    .await?;
    let parsed = |id: &str| RegisterItemId::parse(id).map_err(|_| RegisterError::Store);
    let rows = rows
        .into_iter()
        .map(|(id, kind, path, file_id, body)| {
            let row = SharedRow {
                kind,
                path,
                file_id,
                body,
            };
            Ok((parsed(&id)?, row))
        })
        .collect::<Result<_, RegisterError>>()?;
    let left: Vec<(String, String, Option<String>, String)> = sqlx::query_as(
        "SELECT path, file_id, item_id, code FROM register_left_out WHERE register_id = ?",
    )
    .bind(&id)
    .fetch_all(&mut *conn)
    .await?;
    let left = left
        .into_iter()
        .map(|(path, file_id, item_id, code)| {
            let row = LeftRow {
                file_id,
                item_id: item_id.as_deref().map(parsed).transpose()?,
                code,
            };
            Ok((path, row))
        })
        .collect::<Result<_, RegisterError>>()?;
    Ok(SharedCopy { number, rows, left })
}

/// Makes a register one that is not shared: every item keeps its local content and has no base.
// spec: ordin-desktop/components/RegisterService#RGS-GS-6
pub(crate) async fn unshare(
    tx: &mut Transaction<'_, Sqlite>,
    register: RegisterId,
) -> Result<(), RegisterError> {
    for sql in [
        "DELETE FROM register_conflicts WHERE register_id = ?",
        "UPDATE register_items SET state = 'removed', base_revision = NULL WHERE register_id = ? AND state IN ('deleted','removed')",
        "UPDATE register_items SET state = 'new', base_revision = NULL WHERE register_id = ? AND state IN ('clean','edited','conflicting')",
        "DELETE FROM register_planning_conflicts WHERE register_id = ?",
        "UPDATE register_planning SET state = 'removed', base_revision = NULL WHERE register_id = ? AND state IN ('deleted','removed')",
        "UPDATE register_planning SET state = 'new', base_revision = NULL WHERE register_id = ? AND state IN ('clean','edited','conflicting')",
        "DELETE FROM register_sends WHERE register_id = ?",
        "DELETE FROM register_left_out WHERE register_id = ?",
        "DELETE FROM register_shared_states WHERE register_id = ?",
        "DELETE FROM register_shared WHERE register_id = ?",
        "DELETE FROM register_folders WHERE register_id = ?",
        "UPDATE register_registers SET backend_id = NULL, team_id = NULL, last_pull_revision = 0, last_pull_at = NULL, \
         last_planning_pull_revision = 0 WHERE id = ?",
    ] {
        sqlx::query(sql)
            .bind(register.to_string())
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

/// Puts an item in the shared copy at `number`.
pub(crate) async fn put_shared(
    tx: &mut Transaction<'_, Sqlite>,
    register: RegisterId,
    taken: &Taken,
    number: i64,
) -> Result<(), RegisterError> {
    sqlx::query(
        "INSERT INTO register_shared (register_id, id, item_kind, path, file_id, body, number) VALUES (?,?,?,?,?,?,?) \
         ON CONFLICT(register_id, id) DO UPDATE SET item_kind = excluded.item_kind, path = excluded.path, \
         file_id = excluded.file_id, body = excluded.body, number = excluded.number",
    )
    .bind(register.to_string())
    .bind(taken.item.id().to_string())
    .bind(taken.item.kind())
    .bind(&taken.path)
    .bind(&taken.file_id)
    .bind(&taken.text)
    .bind(number)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub(crate) async fn drop_shared(
    tx: &mut Transaction<'_, Sqlite>,
    register: RegisterId,
    id: RegisterItemId,
) -> Result<(), RegisterError> {
    sqlx::query("DELETE FROM register_shared WHERE register_id = ? AND id = ?")
        .bind(register.to_string())
        .bind(id.to_string())
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Records the state of the folder that the shared copy now is.
pub(crate) async fn put_state(
    tx: &mut Transaction<'_, Sqlite>,
    register: RegisterId,
    number: i64,
    raised: bool,
    commit: Option<&str>,
    tree: Option<&str>,
    now: Timestamp,
) -> Result<(), RegisterError> {
    let (id, at) = (register.to_string(), now.to_wire());
    if let Some(commit) = commit.filter(|_| raised) {
        sqlx::query(
            "INSERT INTO register_shared_states (register_id, number, commit_id, taken_at) VALUES (?,?,?,?)",
        )
        .bind(&id)
        .bind(number)
        .bind(commit)
        .bind(&at)
        .execute(&mut **tx)
        .await?;
    }
    sqlx::query(
        "UPDATE register_folders SET commit_id = ?, tree_id = ?, newer = 0, checked_at = ?, trouble = NULL WHERE register_id = ?",
    )
    .bind(commit)
    .bind(tree)
    .bind(&at)
    .bind(&id)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE register_registers SET last_pull_revision = ?, last_pull_at = ? WHERE id = ?",
    )
    .bind(number)
    .bind(&at)
    .bind(&id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// What an item of the shared copy is called.
async fn shared_name(
    conn: &mut SqliteConnection,
    register: RegisterId,
    id: RegisterItemId,
) -> Result<Option<String>, RegisterError> {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT item_kind, body FROM register_shared WHERE register_id = ? AND id = ?",
    )
    .bind(register.to_string())
    .bind(id.to_string())
    .fetch_optional(&mut *conn)
    .await?;
    let Some((kind, body)) = row else {
        return Ok(None);
    };
    let item = item_of(&kind, serde_json::from_str(&body)?).ok_or(RegisterError::Store)?;
    Ok(Some(match &item {
        Item::Register(Content::Declaration(_, decl)) => decl.label.clone(),
        Item::Register(Content::Element(e)) => e.name.clone(),
        Item::Register(Content::Relation(r)) => {
            let mut ends = Vec::with_capacity(2);
            for end in [r.from, r.to] {
                let name: Option<String> = sqlx::query_scalar(
                    "SELECT json_extract(body, '$.name') FROM register_shared WHERE register_id = ? AND id = ?",
                )
                .bind(register.to_string())
                .bind(end.to_string())
                .fetch_optional(&mut *conn)
                .await?;
                ends.push(name.unwrap_or_default());
            }
            format!("{} {} {}", ends[0], r.kind.0, ends[1])
        }
        Item::Planning(record) => own_name(record).unwrap_or_default().to_owned(),
    }))
}

impl Register {
    pub(crate) fn service(&self) -> RegisterService {
        RegisterService {
            inner: self.inner.clone(),
        }
    }

    /// The place the register is shared through, when it is shared through one.
    pub(crate) async fn folder(&self) -> Result<Option<Folder>, RegisterError> {
        type Row = (
            String,
            String,
            String,
            String,
            Option<String>,
            Option<String>,
            Option<String>,
            String,
            bool,
            Option<String>,
            Option<String>,
        );
        let row: Option<Row> = sqlx::query_as(
            "SELECT host, repository, branch, folder, shared_id, commit_id, tree_id, access, newer, checked_at, trouble \
             FROM register_folders WHERE register_id = ?",
        )
        .bind(self.id.to_string())
        .fetch_optional(&self.inner.pool)
        .await?;
        let Some((
            host,
            repository,
            branch,
            folder,
            shared_id,
            commit,
            tree,
            access,
            newer,
            checked_at,
            trouble,
        )) = row
        else {
            return Ok(None);
        };
        Ok(Some(Folder {
            place: FolderPlace {
                host,
                repository,
                branch,
                folder,
            },
            shared_id: shared_id
                .map(|id| Uuid::parse_str(&id).map_err(|_| RegisterError::Store))
                .transpose()?,
            commit,
            tree,
            access: if access == "read_only" {
                SharedAccess::ReadOnly
            } else {
                SharedAccess::ReadWrite
            },
            newer,
            checked_at: wire(checked_at)?,
            trouble,
        }))
    }

    /// Where the register is shared, for its status. It asks nobody.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-15
    pub(crate) async fn shared_place(
        &self,
        as_of: Option<Timestamp>,
    ) -> Result<Option<SharedPlace>, RegisterError> {
        let Some(folder) = self.folder().await? else {
            return Ok(None);
        };
        let (left_out, confirming): (u32, bool) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM register_left_out WHERE register_id = ?1), \
             EXISTS (SELECT 1 FROM register_sends WHERE register_id = ?1)",
        )
        .bind(self.id.to_string())
        .fetch_one(&self.inner.pool)
        .await?;
        let held = lock(&self.inner.in_step).get(&self.id).copied();
        Ok(Some(SharedPlace {
            in_step: held.is_some(),
            held: held.unwrap_or(0),
            label: label(&folder.place.repository, &folder.place.folder),
            place: folder.place,
            access: folder.access,
            as_of,
            newer: folder.newer,
            left_out,
            confirming,
            trouble: folder.trouble,
        }))
    }

    pub(crate) async fn set_access_of_place(
        &self,
        access: SharedAccess,
    ) -> Result<(), RegisterError> {
        sqlx::query("UPDATE register_folders SET access = ? WHERE register_id = ?")
            .bind(access_text(access))
            .bind(self.id.to_string())
            .execute(&self.inner.pool)
            .await?;
        Ok(())
    }

    /// Shares the register through the folder at an address, and takes in the register that is there.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-5
    // spec: ordin-desktop/components/RegisterService#RGS_FOLDER_TAKEN
    pub async fn connect_folder(&self, address: &str) -> Result<RegisterStatus, RegisterError> {
        let _team = self.inner.team.lock().await;
        let (look, seen) = self.service().look(address).await?;
        match &look.used_by {
            Some(other) if other.id != self.id => {
                return Err(RegisterError::FolderTaken {
                    name: other.name.clone(),
                })
            }
            Some(_) => return self.status().await,
            None => {}
        }
        if look.holds.is_none() && look.access == SharedAccess::ReadOnly {
            return Err(RegisterError::SharedReadOnly);
        }
        self.settle_to_leave().await?;
        self.connect_to(look, seen).await?;
        self.status().await
    }

    /// Connects to a place that no register of this computer has. The caller holds the team lock. What is
    /// there was read whole before the one transaction, so a failure changes nothing.
    async fn connect_to(&self, look: FolderLook, seen: Seen) -> Result<(), RegisterError> {
        let folders = self.service().folders()?;
        let news = match &seen.head {
            Some(_) => {
                let read = read_news(&*folders, &look.place, &seen.files, SharedCopy::default());
                read.await?.1
            }
            None => News::default(),
        };
        let had = self.folder().await?.is_some() || self.has_team().await?;
        let now = self.now();
        let writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        if had {
            unshare(&mut tx, self.id).await?;
        }
        sqlx::query(
            "INSERT INTO register_folders (register_id, host, repository, branch, folder, access, connected_at) VALUES (?,?,?,?,?,?,?)",
        )
        .bind(self.id.to_string())
        .bind(&look.place.host)
        .bind(&look.place.repository)
        .bind(&look.place.branch)
        .bind(&look.place.folder)
        .bind(access_text(look.access))
        .bind(now.to_wire())
        .execute(&mut *tx)
        .await?;
        let (outcome, _) = self.take_in(&mut tx, 0, &news, &seen).await?;
        tx.commit().await?;
        drop(writer);
        lock(&self.inner.newest).remove(&self.id);
        self.after_change().await;
        if had {
            self.withdraw_cards().await?;
        }
        self.refresh_decls().await?;
        self.service().tell_places().await;
        self.log_left_out(&news);
        tracing::info!(
            target: LOG,
            register_id = %self.id,
            items = outcome.updated,
            conflicts = outcome.new_conflicts,
            left_out = outcome.left_out,
            "register.shared_connected"
        );
        self.tell_changed(&outcome).await;
        Ok(())
    }

    async fn has_team(&self) -> Result<bool, RegisterError> {
        match self.connected().await {
            Ok(_) => Ok(true),
            Err(RegisterError::NotConnected) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Ends the sharing of this register on this computer. The folder stays as it is.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-6
    pub async fn stop_sharing(&self) -> Result<RegisterStatus, RegisterError> {
        let _team = self.inner.team.lock().await;
        if self.folder().await?.is_none() {
            return Err(RegisterError::NotConnected);
        }
        self.settle_to_leave().await?;
        let writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        unshare(&mut tx, self.id).await?;
        tx.commit().await?;
        drop(writer);
        self.after_change().await;
        self.withdraw_cards().await?;
        self.service().tell_places().await;
        tracing::info!(target: LOG, register_id = %self.id, "register.shared_stopped");
        self.event("register_changed", json!({})).await;
        self.status().await
    }

    /// Whether others published since the last get. It takes nothing in, and a failure is kept in the status.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-15
    pub async fn check_shared(&self) -> Result<RegisterStatus, RegisterError> {
        let folder = self.folder().await?.ok_or(RegisterError::NotConnected)?;
        let recent = folder.checked_at.is_some_and(|at| {
            let since = self.now().0 - at.0;
            (0..LOOK_AGAIN).contains(&since.num_seconds())
        });
        // A get or a publish that is under way says the same when it ends.
        let free = self.inner.team.try_lock();
        if recent || free.is_err() {
            return self.status().await;
        }
        let folders = self.service().folders()?;
        let looked = folders.fetch(&folder.place).await;
        let at = self.now().to_wire();
        match looked {
            Ok(tip) => {
                sqlx::query(
                    "UPDATE register_folders SET newer = (tree_id IS NOT ?), checked_at = ?, trouble = NULL WHERE register_id = ?",
                )
                .bind(tip.tree)
                .bind(at)
                .bind(self.id.to_string())
                .execute(&self.inner.pool)
                .await?;
            }
            Err(error) => {
                let code = RegisterError::from(error).code();
                tracing::info!(target: LOG, register_id = %self.id, code, "register.shared_failed");
                sqlx::query(
                    "UPDATE register_folders SET checked_at = ?, trouble = ? WHERE register_id = ?",
                )
                .bind(at)
                .bind(code)
                .bind(self.id.to_string())
                .execute(&self.inner.pool)
                .await?;
            }
        }
        self.status().await
    }

    /// The files of the shared folder that were not taken in.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-9
    pub async fn left_out(&self) -> Result<Vec<LeftOutItem>, RegisterError> {
        if self.folder().await?.is_none() {
            return Err(RegisterError::NotConnected);
        }
        let mut tx = self.inner.pool.begin().await?;
        let rows: Vec<(String, Option<String>, String)> = sqlx::query_as(
            "SELECT path, item_id, code FROM register_left_out WHERE register_id = ? ORDER BY path",
        )
        .bind(self.id.to_string())
        .fetch_all(&mut *tx)
        .await?;
        let mut found = Vec::with_capacity(rows.len());
        for (path, item, code) in rows {
            let name = match item.and_then(|id| RegisterItemId::parse(&id).ok()) {
                Some(id) => shared_name(&mut tx, self.id, id).await?,
                None => None,
            };
            found.push(LeftOutItem {
                path: cut_middle(&path, SHOWN_MAX),
                name: name.map(|name| cut_middle(&name, SHOWN_MAX)),
                code,
            });
        }
        Ok(found)
    }

    /// Gets what others published. The caller holds the team lock.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-10
    pub(crate) async fn get_shared(&self, folder: &Folder) -> Result<Got, RegisterError> {
        let started = Instant::now();
        let got = self.get_news(folder).await;
        match &got {
            Ok(got) => tracing::info!(
                target: LOG,
                register_id = %self.id,
                updated = got.outcome.updated,
                conflicts = got.outcome.new_conflicts,
                left_out = got.outcome.left_out,
                elapsed_ms = started.elapsed().as_millis() as u64,
                "register.shared_pulled"
            ),
            Err(error) => {
                tracing::info!(target: LOG, register_id = %self.id, code = error.code(), "register.shared_failed");
                sqlx::query("UPDATE register_folders SET trouble = ? WHERE register_id = ?")
                    .bind(error.code())
                    .bind(self.id.to_string())
                    .execute(&self.inner.pool)
                    .await?;
            }
        }
        got
    }

    async fn get_news(&self, folder: &Folder) -> Result<Got, RegisterError> {
        let folders = self.service().folders()?;
        let seen = see(&*folders, &folder.place).await?;
        // An emptied or replaced folder is not the deletion of everything.
        // spec: ordin-desktop/components/RegisterService#RGS_SHARED_GONE
        if folder.shared_id.is_some() && seen.head.as_ref().map(|h| h.shared_id) != folder.shared_id
        {
            return Err(RegisterError::SharedGone);
        }
        let copy = load_copy(&mut *self.inner.pool.acquire().await?, self.id).await?;
        let same = folder.commit.is_some() && seen.tip.tree == folder.tree;
        let (copy, news) = if same || seen.head.is_none() {
            let left = copy.left.clone();
            let unchanged = News {
                left,
                ..News::default()
            };
            (copy, unchanged)
        } else {
            read_news(&*folders, &folder.place, &seen.files, copy).await?
        };
        let writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        let (outcome, touched) = self.take_in(&mut tx, copy.number, &news, &seen).await?;
        tx.commit().await?;
        drop(writer);
        if !news.taken.is_empty() || !news.gone.is_empty() {
            self.after_change().await;
            self.refresh_decls().await?;
        }
        self.withdraw_cards_with(&touched).await?;
        if !same {
            self.log_left_out(&news);
        }
        self.tell_changed(&outcome).await;
        Ok(Got { outcome, seen })
    }

    /// Writes what is new in the folder to the shared copy and to the draft. Answers the items that changed
    /// or came into conflict here.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-10
    async fn take_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        number: i64,
        news: &News,
        seen: &Seen,
    ) -> Result<(PullOutcome, HashSet<RegisterItemId>), RegisterError> {
        let raised = !news.taken.is_empty() || !news.gone.is_empty();
        let number = number + i64::from(raised);
        let revision = SharedRevision(number);
        let mut taken: Vec<&Taken> = news.taken.iter().collect();
        taken.sort_by_key(|t| (t.item.place(), t.item.id()));
        let mut gone: Vec<&(RegisterItemId, String)> = news.gone.iter().collect();
        gone.sort_by_key(|(id, kind)| (std::cmp::Reverse(place_of(kind)), *id));

        let id = self.id.to_string();
        let changes = taken
            .iter()
            .map(|t| (t.item.id(), t.item.kind(), change_to(&t.item)))
            .chain(gone.iter().map(|(id, kind)| {
                let change = RegisterChange::Delete {
                    id: *id,
                    base: revision,
                };
                (*id, kind.as_str(), change)
            }));
        let (mut updated, mut new_conflicts) = (0, 0);
        let mut touched = HashSet::new();
        for (item_id, kind, change) in changes {
            let item = SharedItem { change, revision };
            let applied = if PlanningKind::parse(kind).is_some() {
                self.apply_planning(tx, &item).await?
            } else {
                self.apply_shared(tx, &item).await?
            };
            match applied {
                Applied::Updated => updated += 1,
                Applied::Conflict => new_conflicts += 1,
                Applied::Same => continue,
                // The ends of a relation were checked, and come before it.
                Applied::EndMissing => return Err(RegisterError::Store),
            }
            touched.insert(item_id);
        }

        // What goes makes room for its path first.
        for (item_id, _) in &gone {
            drop_shared(tx, self.id, *item_id).await?;
        }
        for t in &taken {
            put_shared(tx, self.id, t, number).await?;
        }
        for (item_id, file_id) in &news.refiled {
            sqlx::query("UPDATE register_shared SET file_id = ? WHERE register_id = ? AND id = ?")
                .bind(file_id)
                .bind(&id)
                .bind(item_id.to_string())
                .execute(&mut **tx)
                .await?;
        }
        sqlx::query("DELETE FROM register_left_out WHERE register_id = ?")
            .bind(&id)
            .execute(&mut **tx)
            .await?;
        for (path, row) in &news.left {
            sqlx::query(
                "INSERT INTO register_left_out (register_id, path, file_id, item_id, code) VALUES (?,?,?,?,?)",
            )
            .bind(&id)
            .bind(path)
            .bind(&row.file_id)
            .bind(row.item_id.map(|id| id.to_string()))
            .bind(&row.code)
            .execute(&mut **tx)
            .await?;
        }
        if let Some(head) = &seen.head {
            sqlx::query("UPDATE register_folders SET shared_id = ? WHERE register_id = ?")
                .bind(head.shared_id.to_string())
                .bind(&id)
                .execute(&mut **tx)
                .await?;
        }
        let (commit, tree) = (seen.tip.commit.as_deref(), seen.tip.tree.as_deref());
        put_state(tx, self.id, number, raised, commit, tree, self.now()).await?;
        let outcome = PullOutcome {
            updated,
            new_conflicts,
            revision,
            left_out: u32::try_from(news.left.len()).unwrap_or(u32::MAX),
        };
        Ok((outcome, touched))
    }

    fn log_left_out(&self, news: &News) {
        for row in news.left.values() {
            tracing::info!(target: LOG, register_id = %self.id, code = %row.code, "register.shared_left_out");
        }
    }

    async fn tell_changed(&self, outcome: &PullOutcome) {
        if outcome.updated > 0 || outcome.new_conflicts > 0 {
            let data = json!({ "revision": outcome.revision, "items": outcome.updated });
            self.event("register_changed", data).await;
        }
    }
}
