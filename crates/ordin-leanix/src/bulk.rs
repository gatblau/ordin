//! Reading whole types for LeanIX Import (Internal Logic §9).

use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use crate::adapter::LeanixAdapter;
use crate::error::{code, fail, LeanixError};
use crate::graphql::{data_of, first_message, graphql, parse, text};
use crate::types::{
    BulkEnd, BulkFactSheet, BulkPage, BulkPhase, BulkRead, BulkRelation, BulkRelationList,
    FactSheetId, GraphqlName,
};
use crate::{
    MAX_BULK_IDS, MAX_BULK_LIST, MAX_BULK_PAGE, MAX_BULK_RELATIONS, MAX_BULK_RELATION_FIELDS,
    MAX_FIELDS,
};

fn invalid() -> LeanixError {
    LeanixError::of(code::RESPONSE_INVALID)
}

/// What is read of a relation list, in a page and on its own alike.
fn list_content(relation: &BulkRelation, dates: bool) -> Result<String, LeanixError> {
    if relation.fields.len() > MAX_BULK_RELATION_FIELDS {
        return fail(code::ARGUMENT_INVALID);
    }
    let mut node = String::from("id");
    for field in &relation.fields {
        node.push(' ');
        node.push_str(field.checked()?);
    }
    if dates {
        node.push_str(" activeFrom activeUntil");
    }
    Ok(format!(
        "{{ totalCount edges {{ node {{ {node} factSheet {{ id }} }} }} }}"
    ))
}

fn page_document(req: &BulkRead) -> Result<String, LeanixError> {
    if req.fields.len() > MAX_FIELDS || req.relations.len() > MAX_BULK_RELATIONS {
        return fail(code::ARGUMENT_INVALID);
    }
    let fs_type = req.fs_type.checked()?;
    let mut parts: Vec<String> = Vec::new();
    for field in &req.fields {
        parts.push(field.checked()?.to_owned());
    }
    if req.lifecycle {
        parts.push("lifecycle { phases { phase startDate } }".to_owned());
    }
    for relation in &req.relations {
        let name = relation.name.checked()?;
        parts.push(format!(
            "{name} {}",
            list_content(relation, req.relation_dates)?
        ));
    }
    let inner = if parts.is_empty() {
        String::new()
    } else {
        format!(" ... on {fs_type} {{ {} }}", parts.join(" "))
    };
    Ok(format!(
        "query BulkPage($first: Int!, $after: String, $filter: FilterInput!) {{ allFactSheets(first: $first, after: $after, filter: $filter) {{ totalCount pageInfo {{ hasNextPage endCursor }} edges {{ node {{ id name type{inner} }} }} }} }}"
    ))
}

/// A date from its first ten characters; anything else is no date.
fn date(v: Option<&Value>) -> Option<chrono::NaiveDate> {
    v?.as_str()?.get(..10)?.parse().ok()
}

/// The fields asked for, as LeanIX returned them.
fn picked(node: &Value, names: &[GraphqlName]) -> Map<String, Value> {
    names
        .iter()
        .filter_map(|n| Some((n.0.clone(), node.get(&n.0)?.clone())))
        .collect()
}

fn list_of(v: Option<&Value>, relation: &BulkRelation) -> Result<BulkRelationList, LeanixError> {
    let v = v.ok_or_else(invalid)?;
    let total = v
        .get("totalCount")
        .and_then(Value::as_u64)
        .ok_or_else(invalid)?;
    let ends = v
        .get("edges")
        .and_then(Value::as_array)
        .ok_or_else(invalid)?
        .iter()
        .map(|edge| {
            let node = edge.get("node").ok_or_else(invalid)?;
            Ok(BulkEnd {
                relation_id: text(node, "id")?,
                target: FactSheetId(text(node.get("factSheet").ok_or_else(invalid)?, "id")?),
                fields: picked(node, &relation.fields),
                active_from: date(node.get("activeFrom")),
                active_until: date(node.get("activeUntil")),
            })
        })
        .collect::<Result<_, LeanixError>>()?;
    Ok(BulkRelationList { total, ends })
}

fn phases_of(lifecycle: Option<&Value>) -> Result<Option<Vec<BulkPhase>>, LeanixError> {
    let Some(v) = lifecycle.filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let phases = match v.get("phases") {
        None | Some(Value::Null) => return Ok(Some(Vec::new())),
        Some(phases) => phases.as_array().ok_or_else(invalid)?,
    };
    phases
        .iter()
        .map(|p| {
            let phase = p.get("phase").ok_or_else(invalid)?;
            Ok(BulkPhase {
                phase: serde_json::from_value(phase.clone()).map_err(|_| invalid())?,
                start_date: date(p.get("startDate")),
            })
        })
        .collect::<Result<_, LeanixError>>()
        .map(Some)
}

fn fact_sheet_of(node: &Value, req: &BulkRead) -> Result<BulkFactSheet, LeanixError> {
    let mut relations = BTreeMap::new();
    for relation in &req.relations {
        relations.insert(
            relation.name.0.clone(),
            list_of(node.get(&relation.name.0), relation)?,
        );
    }
    Ok(BulkFactSheet {
        id: FactSheetId(text(node, "id")?),
        name: text(node, "name")?,
        fs_type: text(node, "type")?,
        fields: picked(node, &req.fields),
        lifecycle: if req.lifecycle {
            phases_of(node.get("lifecycle"))?
        } else {
            None
        },
        relations,
    })
}

impl LeanixAdapter {
    /// One page of a type with its relations. A read, held to the rules of §1 and §6.
    // spec: ordin-desktop/components/LeanixAdapter#LXA-BR-1
    // spec: ordin-desktop/components/LeanixAdapter#LXA-BR-3
    pub async fn bulk_page(&self, req: &BulkRead) -> Result<BulkPage, LeanixError> {
        let document = page_document(req)?;
        let after_ok = req
            .after
            .as_ref()
            .is_none_or(|a| (1..=1024).contains(&a.chars().count()));
        if !(1..=MAX_BULK_PAGE).contains(&req.first) || !after_ok {
            return fail(code::ARGUMENT_INVALID);
        }
        let mut filter = json!({
            "facetFilters": [{ "facetKey": "FactSheetTypes", "operator": "OR", "keys": [req.fs_type.checked()?] }]
        });
        if let Some(ids) = &req.ids {
            if ids.is_empty() || ids.len() > MAX_BULK_IDS {
                return fail(code::ARGUMENT_INVALID);
            }
            let ids = ids
                .iter()
                .map(FactSheetId::checked)
                .collect::<Result<Vec<_>, _>>()?;
            filter["ids"] = json!(ids);
        }
        let variables = json!({ "first": req.first, "after": req.after, "filter": filter });
        let body = self
            .read(graphql("bulk_page", &document, variables))
            .await?;
        let json = parse(&body)?;
        let all = data_of(&json, "allFactSheets")?;
        let total = all
            .get("totalCount")
            .and_then(Value::as_u64)
            .ok_or_else(invalid)?;
        let items = all
            .get("edges")
            .and_then(Value::as_array)
            .ok_or_else(invalid)?
            .iter()
            .map(|e| fact_sheet_of(e.get("node").ok_or_else(invalid)?, req))
            .collect::<Result<_, _>>()?;
        let page = all.get("pageInfo").ok_or_else(invalid)?;
        let next = match page.get("hasNextPage").and_then(Value::as_bool) {
            Some(true) => Some(text(page, "endCursor")?),
            Some(false) => None,
            None => return Err(invalid()),
        };
        Ok(BulkPage { items, total, next })
    }

    /// One relation list on its own, for a list that a page cut short.
    // spec: ordin-desktop/components/LeanixAdapter#LXA-BR-2
    pub async fn bulk_relation(
        &self,
        id: &FactSheetId,
        fs_type: &GraphqlName,
        relation: &BulkRelation,
        relation_dates: bool,
        first: u32,
    ) -> Result<BulkRelationList, LeanixError> {
        if !(1..=MAX_BULK_LIST).contains(&first) {
            return fail(code::ARGUMENT_INVALID);
        }
        let document = format!(
            "query BulkRelation($id: ID!, $first: Int!) {{ factSheet(id: $id) {{ ... on {} {{ {}(first: $first) {} }} }} }}",
            fs_type.checked()?,
            relation.name.checked()?,
            list_content(relation, relation_dates)?
        );
        let variables = json!({ "id": id.checked()?, "first": first });
        let body = self
            .read(graphql("bulk_relation", &document, variables))
            .await?;
        let json = parse(&body)?;
        if let Some(Value::Null) = json.get("data").and_then(|d| d.get("factSheet")) {
            return Err(LeanixError::with_detail(
                code::NOT_FOUND,
                first_message(&json),
            ));
        }
        list_of(data_of(&json, "factSheet")?.get(&relation.name.0), relation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read() -> BulkRead {
        BulkRead {
            fs_type: GraphqlName("Application".into()),
            ids: None,
            fields: vec![GraphqlName("description".into())],
            relations: vec![BulkRelation {
                name: GraphqlName("relToRequires".into()),
                fields: vec![GraphqlName("description".into())],
            }],
            lifecycle: true,
            relation_dates: true,
            first: 500,
            after: None,
        }
    }

    #[test]
    fn the_page_document_is_the_one_of_the_specification() {
        assert_eq!(
            page_document(&read()).unwrap(),
            "query BulkPage($first: Int!, $after: String, $filter: FilterInput!) { allFactSheets(first: $first, after: $after, filter: $filter) { totalCount pageInfo { hasNextPage endCursor } edges { node { id name type ... on Application { description lifecycle { phases { phase startDate } } relToRequires { totalCount edges { node { id description activeFrom activeUntil factSheet { id } } } } } } } } }"
        );
    }

    #[test]
    fn dates_lifecycle_and_the_type_are_there_only_when_asked_for() {
        let mut req = read();
        req.relation_dates = false;
        req.lifecycle = false;
        let document = page_document(&req).unwrap();
        assert!(!document.contains("activeFrom") && !document.contains("lifecycle"));
        req.fields.clear();
        req.relations.clear();
        assert!(!page_document(&req).unwrap().contains("... on"));
    }

    #[test]
    fn a_bad_name_is_never_spliced() {
        for at in 0..4 {
            let mut req = read();
            let bad = GraphqlName("x } mutation {".into());
            match at {
                0 => req.fs_type = bad,
                1 => req.fields.push(bad),
                2 => req.relations[0].name = bad,
                _ => req.relations[0].fields.push(bad),
            }
            assert_eq!(
                page_document(&req).unwrap_err().code,
                code::ARGUMENT_INVALID
            );
        }
    }
}
