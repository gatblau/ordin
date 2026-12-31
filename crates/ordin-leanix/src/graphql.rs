//! Fact Sheets through GraphQL (Internal Logic §6). Every document is a constant; only names that
//! passed `GRAPHQL_NAME` are spliced in, and values travel as variables.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::adapter::LeanixAdapter;
use crate::error::{code, cut, fail, LeanixError, WriteError};
use crate::http::Request;
use crate::types::{
    CheckedChange, FactSheet, FactSheetId, FactSheetList, FactSheetPage, FactSheetRead,
    FactSheetRef, GraphqlName, Lifecycle, Patch,
};
use crate::{MAX_FIELDS, MAX_PATCHES, MAX_RELATIONS};

pub(crate) const WORKSPACE_CHECK: &str =
    "query WorkspaceCheck { allFactSheets(first: 1) { totalCount } }";

const FACT_SHEETS: &str = "query FactSheets($first: Int!, $after: String, $filter: FilterInput!) { allFactSheets(first: $first, after: $after, filter: $filter) { totalCount pageInfo { hasNextPage endCursor } edges { node { id name type rev } } } }";

/// Apply documents: neither names `validateOnly`.
const CREATE: &str = "mutation CreateFactSheet($input: BaseFactSheetInput!, $patches: [Patch]) { createFactSheet(input: $input, patches: $patches) { factSheet { id name type rev } } }";
const UPDATE: &str = "mutation UpdateFactSheet($id: ID!, $rev: Long, $patches: [Patch]!) { updateFactSheet(id: $id, rev: $rev, patches: $patches) { factSheet { id name type rev } } }";

/// Check-only documents: the only two that carry `validateOnly: true` (ADR-149).
const CHECK_CREATE: &str = "mutation CheckCreateFactSheet($input: BaseFactSheetInput!, $patches: [Patch]) { createFactSheet(input: $input, patches: $patches, validateOnly: true) { factSheet { id rev } } }";
const CHECK_UPDATE: &str = "mutation CheckUpdateFactSheet($id: ID!, $rev: Long, $patches: [Patch]!) { updateFactSheet(id: $id, rev: $rev, patches: $patches, validateOnly: true) { factSheet { id rev } } }";

pub(crate) fn graphql(op: &'static str, query: &str, variables: Value) -> Request {
    Request::post(
        op,
        "graphql",
        json!({ "query": query, "variables": variables }),
    )
}

pub(crate) fn parse(body: &[u8]) -> Result<Value, LeanixError> {
    serde_json::from_slice(body).or_else(|_| fail(code::RESPONSE_INVALID))
}

/// LeanIX's first GraphQL message, cut to 300 characters.
pub(crate) fn first_message(json: &Value) -> Option<String> {
    json.get("errors")?
        .as_array()?
        .first()?
        .get("message")?
        .as_str()
        .map(cut)
}

fn has_errors(json: &Value) -> bool {
    json.get("errors")
        .and_then(Value::as_array)
        .is_some_and(|e| !e.is_empty())
}

/// §6.8: `data.<field>` when usable; `errors` with no usable data → LEANIX_GRAPHQL_ERROR.
pub(crate) fn data_of<'a>(json: &'a Value, field: &str) -> Result<&'a Value, LeanixError> {
    match json.get("data").and_then(|d| d.get(field)) {
        Some(v) if !v.is_null() => Ok(v),
        _ if has_errors(json) => Err(LeanixError::with_detail(
            code::GRAPHQL_ERROR,
            first_message(json),
        )),
        _ => fail(code::RESPONSE_INVALID),
    }
}

pub(crate) fn text(v: &Value, key: &str) -> Result<String, LeanixError> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| LeanixError::of(code::RESPONSE_INVALID))
}

fn reference(v: &Value) -> Result<FactSheetRef, LeanixError> {
    Ok(FactSheetRef {
        id: FactSheetId(text(v, "id")?),
        name: text(v, "name")?,
        fs_type: text(v, "type")?,
        rev: v.get("rev").and_then(Value::as_i64),
    })
}

/// §6.7: 1–`MAX_PATCHES` patches for an update, 0–`MAX_PATCHES` for a create, each passing the
/// path and value checks.
fn patches_ok(patches: &[Patch], least: usize) -> Result<Value, LeanixError> {
    if patches.len() < least || patches.len() > MAX_PATCHES {
        return fail(code::ARGUMENT_INVALID);
    }
    let checked = patches
        .iter()
        .map(|p| p.clone().checked())
        .collect::<Result<Vec<_>, _>>()?;
    serde_json::to_value(checked).or_else(|_| fail(code::ARGUMENT_INVALID))
}

/// §6.4: `name` 1–255 chars with no control character.
fn name_ok(name: &str) -> Result<(), LeanixError> {
    let chars = name.chars().count();
    if (1..=255).contains(&chars) && !name.chars().any(char::is_control) {
        Ok(())
    } else {
        fail(code::ARGUMENT_INVALID)
    }
}

fn create_variables(
    fs_type: &GraphqlName,
    name: &str,
    patches: &[Patch],
) -> Result<Value, LeanixError> {
    let fs_type = fs_type.checked()?;
    name_ok(name)?;
    // A create may name only its type and name (plan 45 FU-007).
    let patches = patches_ok(patches, 0)?;
    // The type travels only as a variable, never as a literal (SA-LX-11).
    Ok(json!({ "input": { "name": name, "type": fs_type }, "patches": patches }))
}

fn update_variables(
    id: &FactSheetId,
    rev: Option<i64>,
    patches: &[Patch],
) -> Result<Value, LeanixError> {
    let id = id.checked()?;
    let patches = patches_ok(patches, 1)?;
    Ok(json!({ "id": id, "rev": rev, "patches": patches }))
}

/// The `fact_sheet` document (LeanixAdapter.md *Example*).
fn fact_sheet_document(req: &FactSheetRead) -> Result<String, LeanixError> {
    if req.fields.len() > MAX_FIELDS || req.relations.len() > MAX_RELATIONS {
        return fail(code::ARGUMENT_INVALID);
    }
    let wants_more = !req.fields.is_empty() || !req.relations.is_empty() || req.lifecycle;
    let mut inner = String::new();
    match &req.fs_type {
        None if wants_more => return fail(code::ARGUMENT_INVALID),
        None => {}
        Some(fs_type) => {
            let fs_type = fs_type.checked()?;
            if wants_more {
                let mut parts: Vec<String> = Vec::new();
                for field in &req.fields {
                    parts.push(field.checked()?.to_owned());
                }
                for relation in &req.relations {
                    parts.push(format!(
                        "{} {{ edges {{ node {{ factSheet {{ id name type }} }} }} }}",
                        relation.checked()?
                    ));
                }
                if req.lifecycle {
                    parts.push("lifecycle { phases { phase startDate } }".to_owned());
                }
                inner = format!(" ... on {fs_type} {{ {} }}", parts.join(" "));
            }
        }
    }
    Ok(format!(
        "query FactSheet($id: ID!) {{ factSheet(id: $id) {{ id name type rev{inner} }} }}"
    ))
}

impl LeanixAdapter {
    /// §6.2.
    // spec: ordin-desktop/components/LeanixAdapter#SA-LX-6
    pub async fn fact_sheet(&self, req: &FactSheetRead) -> Result<FactSheet, LeanixError> {
        let id = req.id.checked()?;
        let document = fact_sheet_document(req)?;
        let body = self
            .read(graphql("fact_sheet", &document, json!({ "id": id })))
            .await?;
        let json = parse(&body)?;
        // The NOT_FOUND rule wins over §6.8 (SA-LX-6).
        if let Some(Value::Null) = json.get("data").and_then(|d| d.get("factSheet")) {
            return Err(LeanixError::with_detail(
                code::NOT_FOUND,
                first_message(&json),
            ));
        }
        let fs = data_of(&json, "factSheet")?;
        let rev = fs
            .get("rev")
            .and_then(Value::as_i64)
            .ok_or_else(|| LeanixError::of(code::RESPONSE_INVALID))?;
        let mut fields = serde_json::Map::new();
        for field in &req.fields {
            if let Some(value) = fs.get(&field.0) {
                fields.insert(field.0.clone(), value.clone());
            }
        }
        let mut relations = BTreeMap::new();
        for relation in &req.relations {
            let edges = fs
                .get(&relation.0)
                .and_then(|r| r.get("edges"))
                .and_then(Value::as_array)
                .ok_or_else(|| LeanixError::of(code::RESPONSE_INVALID))?;
            let items = edges
                .iter()
                .map(|e| {
                    e.pointer("/node/factSheet")
                        .ok_or_else(|| LeanixError::of(code::RESPONSE_INVALID))
                        .and_then(reference)
                })
                .collect::<Result<Vec<_>, _>>()?;
            relations.insert(relation.0.clone(), items);
        }
        let lifecycle = match fs.get("lifecycle") {
            Some(v) if req.lifecycle && !v.is_null() => Some(
                serde_json::from_value::<Lifecycle>(v.clone())
                    .or_else(|_| fail(code::RESPONSE_INVALID))?,
            ),
            _ => None,
        };
        Ok(FactSheet {
            id: FactSheetId(text(fs, "id")?),
            name: text(fs, "name")?,
            fs_type: text(fs, "type")?,
            rev,
            fields,
            relations,
            lifecycle,
        })
    }

    /// §6.3: one page of Fact Sheets of a type.
    pub async fn fact_sheets(&self, req: &FactSheetList) -> Result<FactSheetPage, LeanixError> {
        let fs_type = req.fs_type.checked()?;
        if !(1..=100).contains(&req.first) {
            return fail(code::ARGUMENT_INVALID);
        }
        let mut filter = json!({
            "facetFilters": [{ "facetKey": "FactSheetTypes", "operator": "OR", "keys": [fs_type] }]
        });
        if let Some(t) = &req.text {
            let t = t.trim();
            if !(1..=200).contains(&t.chars().count()) {
                return fail(code::ARGUMENT_INVALID);
            }
            filter["fullTextSearch"] = json!(t);
        }
        if let Some(after) = &req.after {
            if !(1..=1024).contains(&after.chars().count()) {
                return fail(code::ARGUMENT_INVALID);
            }
        }
        let variables = json!({ "first": req.first, "after": req.after, "filter": filter });
        let body = self
            .read(graphql("fact_sheets", FACT_SHEETS, variables))
            .await?;
        let json = parse(&body)?;
        let all = data_of(&json, "allFactSheets")?;
        let invalid = || LeanixError::of(code::RESPONSE_INVALID);
        let total = all
            .get("totalCount")
            .and_then(Value::as_u64)
            .ok_or_else(invalid)?;
        let items = all
            .get("edges")
            .and_then(Value::as_array)
            .ok_or_else(invalid)?
            .iter()
            .map(|e| e.get("node").ok_or_else(invalid).and_then(reference))
            .collect::<Result<Vec<_>, _>>()?;
        let page = all.get("pageInfo").ok_or_else(invalid)?;
        let more = page
            .get("hasNextPage")
            .and_then(Value::as_bool)
            .ok_or_else(invalid)?;
        let next = if more {
            Some(text(page, "endCursor")?)
        } else {
            None
        };
        Ok(FactSheetPage { items, total, next })
    }

    /// §6.6: a check-only create. LeanIX checks it and saves nothing.
    pub async fn check_create_fact_sheet(
        &self,
        fs_type: &GraphqlName,
        name: &str,
        patches: &[Patch],
    ) -> Result<CheckedChange, LeanixError> {
        let variables = create_variables(fs_type, name, patches)?;
        let body = self
            .read(graphql("check_create_fact_sheet", CHECK_CREATE, variables))
            .await?;
        checked(&parse(&body)?, "createFactSheet")
    }

    /// §6.6: a check-only update.
    // spec: ordin-desktop/components/LeanixAdapter#SA-LX-11
    pub async fn check_update_fact_sheet(
        &self,
        id: &FactSheetId,
        rev: Option<i64>,
        patches: &[Patch],
    ) -> Result<CheckedChange, LeanixError> {
        let variables = update_variables(id, rev, patches)?;
        let body = self
            .read(graphql("check_update_fact_sheet", CHECK_UPDATE, variables))
            .await?;
        checked(&parse(&body)?, "updateFactSheet")
    }

    /// §6.4: an applying create, sent once without the check-only flag.
    pub async fn create_fact_sheet(
        &self,
        fs_type: &GraphqlName,
        name: &str,
        patches: &[Patch],
    ) -> Result<FactSheetRef, WriteError> {
        let variables = create_variables(fs_type, name, patches).map_err(WriteError::Refused)?;
        let body = self
            .write(graphql("create_fact_sheet", CREATE, variables))
            .await?;
        applied(&body, "createFactSheet")
    }

    /// §6.5: an applying update, sent once without the check-only flag.
    pub async fn update_fact_sheet(
        &self,
        id: &FactSheetId,
        rev: Option<i64>,
        patches: &[Patch],
    ) -> Result<FactSheetRef, WriteError> {
        let variables = update_variables(id, rev, patches).map_err(WriteError::Refused)?;
        let body = self
            .write(graphql("update_fact_sheet", UPDATE, variables))
            .await?;
        applied(&body, "updateFactSheet")
    }
}

/// §6.6: a check reply is never read as applied.
fn checked(json: &Value, mutation: &str) -> Result<CheckedChange, LeanixError> {
    let data = json.get("data");
    if data.is_none_or(Value::is_null) {
        return if has_errors(json) {
            Err(LeanixError::with_detail(
                code::GRAPHQL_ERROR,
                first_message(json),
            ))
        } else {
            fail(code::RESPONSE_INVALID)
        };
    }
    match data
        .and_then(|d| d.get(mutation))
        .and_then(|m| m.get("factSheet"))
    {
        Some(fs) if fs.is_object() => Ok(CheckedChange {
            next_rev: fs.get("rev").and_then(Value::as_i64),
        }),
        _ => fail(code::RESPONSE_INVALID),
    }
}

/// §1.5 and §6.7: the reply of an applying write.
fn applied(body: &[u8], mutation: &str) -> Result<FactSheetRef, WriteError> {
    let Ok(json) = serde_json::from_slice::<Value>(body) else {
        return Err(WriteError::UnknownOutcome);
    };
    let data = json.get("data");
    if data.is_none_or(Value::is_null) {
        return if has_errors(&json) {
            Err(WriteError::Refused(LeanixError::with_detail(
                code::GRAPHQL_ERROR,
                first_message(&json),
            )))
        } else {
            Err(WriteError::UnknownOutcome)
        };
    }
    if has_errors(&json) {
        let count = json
            .get("errors")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        tracing::warn!(target: "ordin_leanix", count = count, "leanix.graphql_warning");
    }
    data.and_then(|d| d.get(mutation))
        .and_then(|m| m.get("factSheet"))
        .ok_or(WriteError::UnknownOutcome)
        .and_then(|fs| reference(fs).map_err(|_| WriteError::UnknownOutcome))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_example_document_is_built_exactly() {
        let req = FactSheetRead {
            id: FactSheetId("00000000-0000-4000-8000-000000000016".into()),
            fs_type: Some(GraphqlName("BusinessCapability".into())),
            fields: vec![GraphqlName("description".into())],
            relations: vec![GraphqlName("relToParent".into())],
            lifecycle: true,
        };
        assert_eq!(
            fact_sheet_document(&req).unwrap(),
            "query FactSheet($id: ID!) { factSheet(id: $id) { id name type rev ... on BusinessCapability { description relToParent { edges { node { factSheet { id name type } } } } lifecycle { phases { phase startDate } } } } }"
        );
    }

    #[test]
    fn only_check_documents_name_validate_only() {
        for doc in [CREATE, UPDATE, FACT_SHEETS, WORKSPACE_CHECK] {
            assert!(!doc.contains("validateOnly"));
        }
        for doc in [CHECK_CREATE, CHECK_UPDATE] {
            assert!(doc.contains("validateOnly: true"));
        }
    }

    #[test]
    fn a_bad_name_is_never_spliced() {
        let req = FactSheetRead {
            id: FactSheetId("00000000-0000-4000-8000-000000000016".into()),
            fs_type: Some(GraphqlName("X } mutation {".into())),
            fields: vec![GraphqlName("description".into())],
            relations: vec![],
            lifecycle: false,
        };
        assert_eq!(
            fact_sheet_document(&req).unwrap_err().code,
            code::ARGUMENT_INVALID
        );
        let no_type = FactSheetRead {
            fs_type: None,
            ..req
        };
        assert_eq!(
            fact_sheet_document(&no_type).unwrap_err().code,
            code::ARGUMENT_INVALID
        );
    }
}
