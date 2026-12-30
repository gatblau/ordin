//! The public value types (LeanixAdapter.md *Shared Context* and *Public Interface*).

use std::collections::BTreeMap;

use crate::error::{code, fail, LeanixError};
use crate::MAX_PATCH_VALUE_BYTES;

/// A LeanIX Fact Sheet identifier: a UUID in its hyphenated lower-case text form.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct FactSheetId(pub String);
/// A bookmark identifier: the same UUID text form.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct BookmarkId(pub String);
/// A GraphQL name: a Fact Sheet type, field or relation name (`GRAPHQL_NAME`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct GraphqlName(pub String);

/// `^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$`.
pub(crate) fn uuid_text_ok(id: &str) -> bool {
    let b = id.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => *c == b'-',
            _ => c.is_ascii_digit() || (b'a'..=b'f').contains(c),
        })
}

/// `GRAPHQL_NAME` = `^[_A-Za-z][_0-9A-Za-z]{0,63}$`.
pub(crate) fn graphql_name_ok(name: &str) -> bool {
    let b = name.as_bytes();
    (1..=64).contains(&b.len())
        && (b[0] == b'_' || b[0].is_ascii_alphabetic())
        && b.iter().all(|c| *c == b'_' || c.is_ascii_alphanumeric())
}

impl FactSheetId {
    pub(crate) fn checked(&self) -> Result<&str, LeanixError> {
        if uuid_text_ok(&self.0) {
            Ok(&self.0)
        } else {
            fail(code::ARGUMENT_INVALID)
        }
    }
}

impl BookmarkId {
    pub(crate) fn checked(&self) -> Result<&str, LeanixError> {
        if uuid_text_ok(&self.0) {
            Ok(&self.0)
        } else {
            fail(code::ARGUMENT_INVALID)
        }
    }
}

impl GraphqlName {
    /// The name, only once it passes `GRAPHQL_NAME`: the only text ever spliced into a document.
    pub(crate) fn checked(&self) -> Result<&str, LeanixError> {
        if graphql_name_ok(&self.0) {
            Ok(&self.0)
        } else {
            fail(code::ARGUMENT_INVALID)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct LeanixWorkspace {
    pub host: String,
    pub workspace: String,
}

/// What a check-only run answered. Never a sign that anything was saved.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CheckedChange {
    pub next_rev: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct FactSheetRead {
    pub id: FactSheetId,
    /// When Some, `fields`, `relations` and `lifecycle` are read inside `... on <type>`.
    pub fs_type: Option<GraphqlName>,
    /// 0–30
    pub fields: Vec<GraphqlName>,
    /// 0–10
    pub relations: Vec<GraphqlName>,
    pub lifecycle: bool,
}

#[derive(Debug, Clone)]
pub struct FactSheetList {
    pub fs_type: GraphqlName,
    /// Full-text search, 1–200 chars after trimming; None = all of the type.
    pub text: Option<String>,
    /// 1–100
    pub first: u32,
    /// Opaque cursor from the last page, 1–1,024 chars.
    pub after: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FactSheet {
    pub id: FactSheetId,
    pub name: String,
    pub fs_type: String,
    pub rev: i64,
    /// The requested fields as LeanIX returned them.
    pub fields: serde_json::Map<String, serde_json::Value>,
    /// Relation name → related Fact Sheets.
    pub relations: BTreeMap<String, Vec<FactSheetRef>>,
    pub lifecycle: Option<Lifecycle>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct FactSheetRef {
    pub id: FactSheetId,
    pub name: String,
    pub fs_type: String,
    pub rev: Option<i64>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FactSheetPage {
    pub items: Vec<FactSheetRef>,
    pub total: u64,
    pub next: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Lifecycle {
    pub phases: Vec<LifecyclePhase>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LifecyclePhase {
    pub phase: PhaseName,
    pub start_date: chrono::NaiveDate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PhaseName {
    Plan,
    PhaseIn,
    Active,
    PhaseOut,
    EndOfLife,
}

/// One page of a whole type, asked for by LeanIX Import only (§9).
#[derive(Debug, Clone)]
pub struct BulkRead {
    pub fs_type: GraphqlName,
    /// 1–500; `None` = all of the type.
    pub ids: Option<Vec<FactSheetId>>,
    /// 0–30
    pub fields: Vec<GraphqlName>,
    /// 0–12
    pub relations: Vec<BulkRelation>,
    pub lifecycle: bool,
    pub relation_dates: bool,
    /// 1–500
    pub first: u32,
    /// Opaque cursor from the last page, 1–1,024 chars.
    pub after: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BulkRelation {
    pub name: GraphqlName,
    /// 0–5
    pub fields: Vec<GraphqlName>,
}

#[derive(Debug, Clone)]
pub struct BulkPage {
    pub items: Vec<BulkFactSheet>,
    pub total: u64,
    pub next: Option<String>,
}

#[derive(Debug, Clone)]
pub struct BulkFactSheet {
    pub id: FactSheetId,
    pub name: String,
    pub fs_type: String,
    /// The requested fields as LeanIX returned them.
    pub fields: serde_json::Map<String, serde_json::Value>,
    pub lifecycle: Option<Vec<BulkPhase>>,
    /// Relation name → its list, one entry for each relation asked for.
    pub relations: BTreeMap<String, BulkRelationList>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BulkPhase {
    pub phase: PhaseName,
    pub start_date: Option<chrono::NaiveDate>,
}

/// `total` is LeanIX's own count; above `ends.len()` the list was cut short.
#[derive(Debug, Clone, PartialEq)]
pub struct BulkRelationList {
    pub total: u64,
    pub ends: Vec<BulkEnd>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BulkEnd {
    pub relation_id: String,
    pub target: FactSheetId,
    pub fields: serde_json::Map<String, serde_json::Value>,
    pub active_from: Option<chrono::NaiveDate>,
    pub active_until: Option<chrono::NaiveDate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BookmarkType {
    Inventory,
    Reporting,
    Visualizer,
    Dashboard,
    InventoryExport,
}

impl BookmarkType {
    pub(crate) fn wire(self) -> &'static str {
        match self {
            BookmarkType::Inventory => "INVENTORY",
            BookmarkType::Reporting => "REPORTING",
            BookmarkType::Visualizer => "VISUALIZER",
            BookmarkType::Dashboard => "DASHBOARD",
            BookmarkType::InventoryExport => "INVENTORY_EXPORT",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BookmarkSummary {
    pub id: BookmarkId,
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Patch {
    pub op: PatchOp,
    pub path: String,
    /// Absent for `remove` (SA-LX-3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PatchOp {
    Add,
    Replace,
    Remove,
}

/// `PATCH_PATH` = `^/[A-Za-z][A-Za-z0-9_]{0,63}(/[A-Za-z0-9_]{1,64}){0,3}$`.
pub(crate) fn patch_path_ok(path: &str) -> bool {
    let Some(rest) = path.strip_prefix('/') else {
        return false;
    };
    let segments: Vec<&str> = rest.split('/').collect();
    if segments.len() > 4 {
        return false;
    }
    let word = |s: &str| {
        (1..=64).contains(&s.len()) && s.bytes().all(|c| c == b'_' || c.is_ascii_alphanumeric())
    };
    segments[0]
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphabetic)
        && segments.iter().all(|s| word(s))
}

impl Patch {
    /// `value` serialised to JSON text. Path per PATCH_PATH; value ≤ 16 KiB.
    // spec: ordin-desktop/components/LeanixAdapter#SA-LX-3
    pub fn replace_json(path: &str, value: &serde_json::Value) -> Result<Patch, LeanixError> {
        let text = serde_json::to_string(value).or_else(|_| fail(code::ARGUMENT_INVALID))?;
        Patch {
            op: PatchOp::Replace,
            path: path.to_owned(),
            value: Some(text),
        }
        .checked()
    }

    /// `{"op":"remove","path":…}`, with no `value` (SA-LX-3).
    pub fn remove(path: &str) -> Result<Patch, LeanixError> {
        Patch {
            op: PatchOp::Remove,
            path: path.to_owned(),
            value: None,
        }
        .checked()
    }

    /// `{"op":"add","path":"/<relation>/new_<n>","value":"{\"factSheetId\":\"<id>\"}"}`, n ≥ 1.
    pub fn add_relation(relation: &GraphqlName, n: u32, target: &FactSheetId) -> Patch {
        Patch {
            op: PatchOp::Add,
            path: format!("/{}/new_{}", relation.0, n.max(1)),
            value: Some(serde_json::json!({ "factSheetId": target.0 }).to_string()),
        }
    }

    /// `{"op":"replace","path":"/lifecycle","value":"{\"phases\":[…]}"}`; the whole list.
    pub fn replace_lifecycle(l: &Lifecycle) -> Result<Patch, LeanixError> {
        let text = serde_json::to_string(l).or_else(|_| fail(code::ARGUMENT_INVALID))?;
        Patch {
            op: PatchOp::Replace,
            path: "/lifecycle".to_owned(),
            value: Some(text),
        }
        .checked()
    }

    /// The local checks every write repeats: path pattern, value size, no value on `remove`.
    pub(crate) fn checked(self) -> Result<Patch, LeanixError> {
        let value_ok = match (&self.op, &self.value) {
            (PatchOp::Remove, None) => true,
            (PatchOp::Remove, Some(_)) => false,
            (_, Some(v)) => v.len() <= MAX_PATCH_VALUE_BYTES,
            (_, None) => false,
        };
        if patch_path_ok(&self.path) && value_ok {
            Ok(self)
        } else {
            fail(code::ARGUMENT_INVALID)
        }
    }
}
