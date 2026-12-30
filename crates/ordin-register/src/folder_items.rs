//! The files of a shared folder: the one that says what the folder is, and one for each item
//! (RegisterService.md RGS-GS-2 and RGS-GS-8).
//!
//! The bytes of an item are fixed, so two computers write the same file for the same item. What is read
//! was written by anyone: it is parsed, checked and stored, and no path in it is ever used on this computer.

use ordin_types::domain::register::planning::PlanningRecord;
use ordin_types::domain::register::rules::declaration_id;
use ordin_types::domain::register::{ExtraFieldDecl, Provenance};
use ordin_types::RegisterItemId;
use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::connector::Content;
use crate::error::RegisterError;
use crate::file::{exported, FileItem, Item};
use crate::registers::name_of;

/// The file that says what the folder is.
pub(crate) const HEAD: &str = "ordin-register.json";
const FORMAT: &str = "ordin-register-folder";
/// The newest version of the folder this build reads, and the one it writes.
const VERSION: u64 = 1;
/// The most bytes of one file.
pub(crate) const BYTES_MAX: u64 = 1024 * 1024;

pub(crate) const UNREADABLE: &str = "RGS_FILE_UNREADABLE";
pub(crate) const TOO_LARGE: &str = "RGS_FILE_TOO_LARGE";
pub(crate) const WRONG_NAME: &str = "RGS_FILE_NAME";

/// What `ordin-register.json` says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Head {
    pub shared_id: Uuid,
    pub name: String,
}

impl Head {
    // spec: ordin-desktop/components/RegisterService#RGS-GS-2
    pub(crate) fn bytes(&self) -> Result<Vec<u8>, RegisterError> {
        fixed(json!({
            "format": FORMAT,
            "name": self.name,
            "shared_id": self.shared_id,
            "version": VERSION,
        }))
    }

    // spec: ordin-desktop/components/RegisterService#RGS_SHARED_UNREADABLE
    // spec: ordin-desktop/components/RegisterService#RGS_SHARED_TOO_NEW
    pub(crate) fn read(bytes: &[u8]) -> Result<Head, RegisterError> {
        let unreadable = || RegisterError::SharedUnreadable;
        let file: Value = serde_json::from_slice(bytes).map_err(|_| unreadable())?;
        if file.get("format").and_then(Value::as_str) != Some(FORMAT) {
            return Err(unreadable());
        }
        // The version first: a newer one may have other members.
        match file.get("version").and_then(Value::as_u64) {
            Some(VERSION) => {}
            Some(newer) if newer > VERSION => return Err(RegisterError::SharedTooNew),
            _ => return Err(unreadable()),
        }
        let text = |key: &str| file.get(key).and_then(Value::as_str);
        let (name, _) = text("name")
            .and_then(|name| name_of(name).ok())
            .ok_or_else(unreadable)?;
        let shared_id = text("shared_id")
            .and_then(|id| Uuid::parse_str(id).ok())
            .ok_or_else(unreadable)?;
        Ok(Head { shared_id, name })
    }
}

/// The value with the members of every object in the order of their code points.
fn sorted(value: Value) -> Value {
    match value {
        Value::Object(fields) => {
            let mut fields: Vec<(String, Value)> = fields.into_iter().collect();
            fields.sort_by(|(a, _), (b, _)| a.cmp(b));
            Value::Object(fields.into_iter().map(|(k, v)| (k, sorted(v))).collect())
        }
        Value::Array(items) => Value::Array(items.into_iter().map(sorted).collect()),
        other => other,
    }
}

// spec: ordin-desktop/components/RegisterService#RGS-GS-2
fn fixed(value: Value) -> Result<Vec<u8>, RegisterError> {
    let mut bytes = serde_json::to_vec_pretty(&sorted(value))?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// An item as the shared register holds it.
pub(crate) fn as_shared(mut item: Item) -> Item {
    match &mut item {
        Item::Register(Content::Element(e)) => {
            e.provenance = Provenance::Shared;
            e.external_links = Vec::new();
        }
        Item::Register(Content::Relation(r)) => r.provenance = Provenance::Shared,
        Item::Register(Content::Declaration(..)) => {}
        Item::Planning(record) => record.set_provenance(Provenance::Shared),
    }
    item
}

fn value_of(item: &Item) -> Result<Value, RegisterError> {
    Ok(match item {
        Item::Register(Content::Declaration(_, decl)) => serde_json::to_value(decl)?,
        Item::Register(Content::Element(e)) => serde_json::to_value(e)?,
        Item::Register(Content::Relation(r)) => serde_json::to_value(r)?,
        Item::Planning(record) => serde_json::to_value(record)?,
    })
}

/// The item alone, in the one form in which equal items are equal texts.
pub(crate) fn text_of(item: &Item) -> Result<String, RegisterError> {
    Ok(sorted(value_of(item)?).to_string())
}

/// The bytes of an item's file.
// spec: ordin-desktop/components/RegisterService#RGS-GS-2
pub(crate) fn bytes_of(item: &Item) -> Result<Vec<u8>, RegisterError> {
    fixed(json!({ "kind": item.kind(), "item": value_of(item)? }))
}

/// Where an item's file is.
// spec: ordin-desktop/components/RegisterService#RGS-GS-2
pub(crate) fn path_for(kind: &str, id: RegisterItemId) -> String {
    let id = id.to_string();
    let end = &id[id.len() - 2..];
    match kind {
        "field_decl" => format!("fields/{end}/{id}.json"),
        "element" => format!("elements/{end}/{id}.json"),
        "relation" => format!("relations/{end}/{id}.json"),
        record => format!("planning/{record}/{end}/{id}.json"),
    }
}

pub(crate) fn path_of(item: &Item) -> String {
    path_for(item.kind(), item.id())
}

/// True for a file that is meant to be an item. Every other file of the folder is left alone.
pub(crate) fn is_item(path: &str) -> bool {
    let within = |folder| path.starts_with(folder);
    path.ends_with(".json")
        && ["fields/", "elements/", "relations/", "planning/"]
            .into_iter()
            .any(within)
}

/// The id in the name of an item's file.
pub(crate) fn id_in(path: &str) -> Option<RegisterItemId> {
    let name = path.rsplit('/').next()?.strip_suffix(".json")?;
    RegisterItemId::parse(name).ok()
}

/// An item of the shared register, by its kind.
pub(crate) fn item_of(kind: &str, value: Value) -> Option<Item> {
    let item = match kind {
        "field_decl" => {
            let decl: ExtraFieldDecl = serde_json::from_value(value).ok()?;
            let id = declaration_id(decl.core_type.as_str(), &decl.key.0);
            Item::Register(Content::Declaration(id, decl))
        }
        "element" => Item::Register(Content::Element(serde_json::from_value(value).ok()?)),
        "relation" => Item::Register(Content::Relation(serde_json::from_value(value).ok()?)),
        _ => {
            let record: PlanningRecord = serde_json::from_value(value).ok()?;
            if record.kind().as_str() != kind {
                return None;
            }
            Item::Planning(record)
        }
    };
    Some(item)
}

/// True when `kept`, what a type writes, has every member that `read` has. A member without a value says
/// nothing, so it is no member.
fn has_all(read: &Value, kept: &Value) -> bool {
    match (read, kept) {
        (Value::Object(read), Value::Object(kept)) => read
            .iter()
            .filter(|(_, value)| !value.is_null())
            .all(|(key, value)| kept.get(key).is_some_and(|other| has_all(value, other))),
        (Value::Array(read), Value::Array(kept)) => {
            read.len() == kept.len() && read.iter().zip(kept).all(|(a, b)| has_all(a, b))
        }
        _ => true,
    }
}

/// A file that is not taken in, with the id of the item that is in it when that can be read.
pub(crate) struct Fault {
    pub code: &'static str,
    pub id: Option<RegisterItemId>,
}

/// Reads the file at `path`.
// spec: ordin-desktop/components/RegisterService#RGS-GS-8
// spec: ordin-desktop/components/RegisterService#RGS_FILE_UNREADABLE
// spec: ordin-desktop/components/RegisterService#RGS_FILE_NAME
pub(crate) fn read_item(path: &str, bytes: &[u8]) -> Result<Item, Fault> {
    let unreadable = Fault {
        code: UNREADABLE,
        id: None,
    };
    let Ok(Value::Object(mut file)) = serde_json::from_slice(bytes) else {
        return Err(unreadable);
    };
    let (Some(Value::String(kind)), Some(value)) = (file.remove("kind"), file.remove("item"))
    else {
        return Err(unreadable);
    };
    if !file.is_empty() {
        return Err(unreadable);
    }
    let Some(item) = item_of(&kind, value.clone()) else {
        return Err(unreadable);
    };
    match value_of(&item) {
        Ok(kept) if has_all(&value, &kept) => {}
        _ => return Err(unreadable),
    }
    let item = as_shared(item);
    if path_of(&item) != path {
        return Err(Fault {
            code: WRONG_NAME,
            id: Some(item.id()),
        });
    }
    Ok(item)
}

/// The item with its fields, as the checks of a register file read it.
pub(crate) fn to_check(item: Item) -> Result<FileItem, RegisterError> {
    let fields: Map<String, Value> = match exported(&item)? {
        Value::Object(fields) => fields,
        _ => return Err(RegisterError::Store),
    };
    Ok(FileItem { fields, item })
}
