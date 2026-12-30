//! `leanix-probe register-export`: what a bulk read for the architecture register needs to know.
//!
//! Reads only: two GETs of the Integration API, one of the data model, and GraphQL queries. No
//! mutation is built here. No reply is kept: each entry holds counts, sizes, statuses, verdicts and
//! LeanIX's own standard names, never a name, id or custom field of the workspace.

use std::collections::BTreeSet;

use serde_json::{json, Value};

use crate::{Probe, INTROSPECT_FIELDS, PF};

const INTEGRATION: &str = "/services/integration-api/v1";
const PAGE_SIZES: &[u32] = &[100, 250, 500, 1000];
/// The reply limit of Ordin's LeanIX client (`MAX_RESPONSE_BYTES`).
const REPLY_LIMIT: u64 = 8 * 1024 * 1024;
/// How many change logs are read, at most, in search of relation changes.
const LOGS_MAX: usize = 25;
/// Item and log times this close are the same change.
const SAME_CHANGE_MS: i64 = 2_000;

/// LeanIX's standard relation names, each with the type it is read from. Only these are asked for
/// and reported, so a workspace's own relation names never reach the report.
const RELATIONS: &[(&str, &str)] = &[
    ("Application", "relToParent"),
    ("Application", "relToRequires"),
    ("Application", "relToSuccessor"),
    ("Application", "relApplicationToBusinessCapability"),
    ("Application", "relApplicationToITComponent"),
    ("Application", "relApplicationToDataObject"),
    ("Application", "relApplicationToUserGroup"),
    ("Application", "relProviderApplicationToInterface"),
    ("Application", "relConsumerApplicationToInterface"),
    ("BusinessCapability", "relToParent"),
    ("Interface", "relInterfaceToDataObject"),
    ("ITComponent", "relITComponentToProvider"),
    ("ITComponent", "relITComponentToTechnologyStack"),
];

const RECENT: &str = "query Recent($filter: FilterInput!, $sortings: [Sorting]) { allFactSheets(first: 100, filter: $filter, sort: $sortings) { edges { node { id ... on Application { updatedAt } } } } }";
/// No user, path or value is asked for.
const LOG: &str = "query Log($id: ID!) { allLogEvents(factSheetId: $id) { edges { node { eventType createdAt } } } }";

pub fn run(p: &mut Probe) {
    integration_api(p);
    let Some(relations) = data_model(p) else { return };
    let widest = page_sizes(p, &relations);
    relation_lists(p, widest);
    relation_changes(p);
    for (check, name) in [("introspection_filter_input", "FilterInput"), ("introspection_sorting", "Sorting")] {
        let q = format!("{{ t: __type(name: \"{name}\") {{ kind {INTROSPECT_FIELDS} enumValues {{ name }} }} }}");
        p.gql(check, &q, json!({}), true);
    }
}

/// Check 1: does LeanIX let this account use the Integration API? Lists only; starts no run.
fn integration_api(p: &mut Probe) {
    for (check, path) in [("integration_api_configurations", "configurations"), ("integration_api_runs", "synchronizationRuns")] {
        p.send(check, "GET", &format!("{INTEGRATION}/{path}"), None, true);
        let verdict = access(p.last_status());
        p.replace_body(json!({ "access": verdict }));
    }
}

fn access(status: Option<u64>) -> &'static str {
    match status {
        Some(200..=299) => "allowed",
        Some(401 | 403) => "refused",
        Some(_) => "unclear",
        None => "no reply",
    }
}

/// The standard relations this workspace has, read from the data model.
fn data_model(p: &mut Probe) -> Option<Vec<(&'static str, &'static str)>> {
    let model = p.send("data_model_relations", "GET", &format!("{PF}/models/dataModel"), None, true);
    let found = model.as_ref().and_then(present_relations);
    let list = |has: bool| -> Vec<String> {
        let found = found.clone().unwrap_or_default();
        RELATIONS.iter().filter(|r| found.contains(r) == has).map(|(t, r)| format!("{t}.{r}")).collect()
    };
    p.replace_body(json!({ "read": found.is_some(), "standard_present": list(true), "standard_absent": list(false) }));
    found
}

fn present_relations(model: &Value) -> Option<Vec<(&'static str, &'static str)>> {
    let mut names = BTreeSet::new();
    for relation in model.pointer("/data/relations")?.as_object()?.values() {
        for end in ["from", "to"] {
            let text = |k: &str| relation[end][k].as_str().unwrap_or_default().to_string();
            names.insert((text("factSheetType"), text("name")));
        }
    }
    let has = |t: &str, r: &str| [t, "*"].iter().any(|t| names.contains(&(t.to_string(), r.to_string())));
    Some(RELATIONS.iter().copied().filter(|(t, r)| has(t, r)).collect())
}

fn applications() -> Value {
    json!({ "facetFilters": [{ "facetKey": "FactSheetTypes", "operator": "OR", "keys": ["Application"] }] })
}

/// Aliased (`r0`, `r1`…), so the reply is read by position.
fn page_query(relations: &[&str]) -> String {
    let rels: String = relations
        .iter()
        .enumerate()
        .map(|(n, r)| format!(" r{n}: {r} {{ edges {{ node {{ id factSheet {{ id }} }} }} }}"))
        .collect();
    format!("query Page($first: Int!, $filter: FilterInput!) {{ allFactSheets(first: $first, filter: $filter) {{ totalCount pageInfo {{ hasNextPage }} edges {{ node {{ id name type rev ... on Application {{ description updatedAt lifecycle {{ phases {{ phase startDate }} }}{rels} }} }} }} }} }}")
}

fn edges<'a>(v: &'a Value, at: &str) -> Option<&'a Vec<Value>> {
    v.pointer(at)?.get("edges")?.as_array()
}

/// The longest relation list seen: the Fact Sheet's id, the relation and the length.
type Widest = Option<(String, &'static str, usize)>;

/// Check 2: pages of applications with the fields and relations the register needs, larger each time,
/// until LeanIX refuses one, one outgrows Ordin's reply limit, or there is no more to ask for.
fn page_sizes(p: &mut Probe, relations: &[(&'static str, &'static str)]) -> Widest {
    let rels: Vec<&'static str> = relations.iter().filter(|(t, _)| *t == "Application").map(|(_, r)| *r).collect();
    let query = page_query(&rels);
    let mut best = None;
    for size in PAGE_SIZES {
        let reply = p.gql(&format!("page_of_{size}"), &query, json!({ "first": size, "filter": applications() }), true);
        let bytes = p.last_bytes();
        let nodes = reply.as_ref().and_then(|v| edges(v, "/data/allFactSheets"));
        let more = reply.as_ref().and_then(|v| v.pointer("/data/allFactSheets/pageInfo/hasNextPage")).and_then(Value::as_bool);
        p.replace_body(json!({
            "asked": size,
            "returned": nodes.map(Vec::len),
            "has_next_page": more,
            "relations_asked": rels.len(),
            "within_ordin_limit": bytes <= REPLY_LIMIT,
            "error": first_error(reply.as_ref()),
        }));
        let Some(nodes) = nodes else { break };
        let seen = widest(nodes, &rels);
        if seen.as_ref().map(|w| w.2) > best.as_ref().map(|w: &(String, &'static str, usize)| w.2) {
            best = seen;
        }
        if more != Some(true) || bytes > REPLY_LIMIT {
            break;
        }
    }
    best
}

fn widest(nodes: &[Value], rels: &[&'static str]) -> Widest {
    let mut best: Widest = None;
    for edge in nodes {
        let Some(id) = edge.pointer("/node/id").and_then(Value::as_str) else { continue };
        for (n, rel) in rels.iter().enumerate() {
            let len = edges(edge, &format!("/node/r{n}")).map_or(0, Vec::len);
            if len > best.as_ref().map_or(0, |b| b.2) {
                best = Some((id.to_string(), rel, len));
            }
        }
    }
    best
}

/// Check 3: is a long relation list cut short when no length is asked for? The longest list seen is
/// read again with a length far above it, and once with LeanIX's own count.
fn relation_lists(p: &mut Probe, widest: Widest) {
    let Some((id, rel, plain)) = widest else {
        p.entries.push(json!({ "check": "relation_list_verdict", "verdict": "no relations seen" }));
        return;
    };
    let ask = |inner: &str| format!("query List($id: ID!) {{ factSheet(id: $id) {{ ... on Application {{ r: {rel}{inner} }} }} }}");
    let long = p.gql("relation_list_asked_for_1000", &ask("(first: 1000) { edges { node { id } } }"), json!({ "id": id }), true);
    let long_len = long.as_ref().and_then(|v| edges(v, "/data/factSheet/r")).map(Vec::len);
    p.replace_body(json!({ "returned": long_len, "error": first_error(long.as_ref()) }));
    let count = p.gql("relation_list_count", &ask(" { totalCount pageInfo { hasNextPage } }"), json!({ "id": id }), true);
    let total = count.as_ref().and_then(|v| v.pointer("/data/factSheet/r/totalCount")).and_then(Value::as_u64);
    p.replace_body(json!({ "total": total, "error": first_error(count.as_ref()) }));
    let verdict = cut_short(plain, long_len, total);
    println!("\n  longest relation list: {plain}; {verdict}");
    p.entries.push(json!({ "check": "relation_list_verdict", "relation": rel, "returned_in_a_page": plain, "verdict": verdict }));
}

fn cut_short(plain: usize, long: Option<usize>, total: Option<u64>) -> &'static str {
    let most = long.into_iter().chain(total.map(|t| t as usize)).max();
    match most {
        Some(m) if m > plain => "cut short in a page",
        Some(_) => "whole in a page, up to the length seen",
        None => "unclear: neither second read answered",
    }
}

/// Check 4: does a relation change move the item's own update time? Told from the change log: only
/// items whose newest entry is a relation change can answer.
fn relation_changes(p: &mut Probe) {
    let vars = json!({ "filter": applications(), "sortings": [{ "key": "updatedAt", "order": "desc" }] });
    let recent = p.gql("recently_updated", RECENT, vars, true);
    let items: Vec<(String, String)> = recent
        .as_ref()
        .and_then(|v| edges(v, "/data/allFactSheets"))
        .into_iter()
        .flatten()
        .filter_map(|e| Some((e.pointer("/node/id")?.as_str()?.into(), e.pointer("/node/updatedAt")?.as_str()?.into())))
        .collect();
    p.replace_body(json!({ "returned": items.len(), "error": first_error(recent.as_ref()) }));
    let (mut moved, mut not_moved, mut other, mut unread) = (0, 0, 0, 0);
    let mut error = None;
    // Newest first would favour items whose time did move, so the sample is spread over the page.
    let step = items.len().div_ceil(LOGS_MAX).max(1);
    for (id, updated) in items.iter().step_by(step) {
        let log = p.gql("change_log", LOG, json!({ "id": id }), true);
        p.entries.pop(); // counted below, not kept
        match log.as_ref().and_then(|v| edges(v, "/data/allLogEvents")).and_then(|e| moved_by_relation(e, updated)) {
            Some(Newest::Relation { moved: true }) => moved += 1,
            Some(Newest::Relation { moved: false }) => not_moved += 1,
            Some(Newest::Other) => other += 1,
            None => {
                unread += 1;
                error = error.or(first_error(log.as_ref()));
            }
        }
    }
    let verdict = match (moved, not_moved) {
        (0, 0) => "unclear: no item in the sample had a relation change last",
        (_, 0) => "a relation change moves the update time",
        (0, _) => "a relation change does not move the update time",
        _ => "mixed",
    };
    println!("\n  relation changes: {verdict}");
    p.entries.push(json!({
        "check": "relation_change_verdict", "verdict": verdict, "moved": moved, "not_moved": not_moved,
        "last_change_was_not_a_relation": other, "log_not_read": unread, "error": error,
    }));
}

#[derive(Debug, PartialEq)]
enum Newest {
    Relation { moved: bool },
    Other,
}

fn moved_by_relation(log: &[Value], updated: &str) -> Option<Newest> {
    let (at, kind) = log
        .iter()
        .filter_map(|e| Some((millis(e.pointer("/node/createdAt")?.as_str()?)?, e.pointer("/node/eventType")?.as_str()?)))
        .max_by_key(|(at, _)| *at)?;
    if !kind.contains("RELATION") {
        return Some(Newest::Other);
    }
    Some(Newest::Relation { moved: millis(updated)? >= at - SAME_CHANGE_MS })
}

/// Milliseconds since 1970 of a UTC time as LeanIX writes it (`2024-12-12T15:07:59.227127386Z`).
fn millis(t: &str) -> Option<i64> {
    let (date, time) = t.strip_suffix('Z')?.split_once('T')?;
    let whole = |s: &str| -> Option<Vec<i64>> { s.split(['-', ':']).map(|n| n.parse().ok()).collect() };
    let (clock, fraction) = time.split_once('.').unwrap_or((time, "0"));
    let [y, m, d]: [i64; 3] = whole(date)?.try_into().ok()?;
    let [h, min, s]: [i64; 3] = whole(clock)?.try_into().ok()?;
    let ms: i64 = format!("{fraction:0<3}").get(..3)?.parse().ok()?;
    // Days from the civil date, counting years from March.
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d - 1 - 719_468;
    Some((((days * 24 + h) * 60 + min) * 60 + s) * 1000 + ms)
}

/// LeanIX's first error message, scrubbed with the rest of the report.
fn first_error(reply: Option<&Value>) -> Option<Value> {
    let message = reply?.pointer("/errors/0/message")?.as_str()?;
    Some(json!({ "message": message.chars().take(300).collect::<String>() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(entries: &[(&str, &str)]) -> Vec<Value> {
        entries.iter().map(|(at, kind)| json!({ "node": { "createdAt": at, "eventType": kind } })).collect()
    }

    #[test]
    fn nothing_here_can_change_leanix() {
        for q in [RECENT.to_string(), LOG.to_string(), page_query(&["relToParent"])] {
            assert!(q.starts_with("query "), "{q}");
            assert!(!q.contains("mutation"));
        }
    }

    #[test]
    fn access_is_told_from_the_status() {
        assert_eq!(access(Some(200)), "allowed");
        assert_eq!(access(Some(403)), "refused");
        assert_eq!(access(Some(401)), "refused");
        assert_eq!(access(Some(404)), "unclear");
        assert_eq!(access(None), "no reply");
    }

    #[test]
    fn only_standard_relations_are_reported() {
        let model = json!({ "data": { "relations": {
            "a": { "from": { "factSheetType": "Application", "name": "relApplicationToITComponent" }, "to": { "factSheetType": "ITComponent", "name": "relITComponentToApplication" } },
            "b": { "from": { "factSheetType": "*", "name": "relToParent" }, "to": { "factSheetType": "*", "name": "relToChild" } },
            "c": { "from": { "factSheetType": "Application", "name": "relSecretProject" }, "to": { "factSheetType": "Secret", "name": "relX" } },
        } } });
        let found = present_relations(&model).unwrap();
        assert_eq!(found, vec![("Application", "relToParent"), ("Application", "relApplicationToITComponent"), ("BusinessCapability", "relToParent")]);
        assert!(present_relations(&json!({ "data": {} })).is_none());
    }

    #[test]
    fn the_longest_relation_list_is_found() {
        let list = |n: usize| json!({ "edges": vec![json!({}); n] });
        let nodes = [
            json!({ "node": { "id": "one", "r0": list(2), "r1": list(0) } }),
            json!({ "node": { "id": "two", "r0": list(1), "r1": list(5) } }),
        ];
        assert_eq!(widest(&nodes, &["relA", "relB"]), Some(("two".into(), "relB", 5)));
        assert_eq!(widest(&nodes[..0], &["relA"]), None);
    }

    #[test]
    fn a_short_list_is_told_from_a_whole_one() {
        assert_eq!(cut_short(50, Some(80), None), "cut short in a page");
        assert_eq!(cut_short(50, None, Some(51)), "cut short in a page");
        assert!(cut_short(50, Some(50), Some(50)).starts_with("whole"));
        assert!(cut_short(50, None, None).starts_with("unclear"));
    }

    #[test]
    fn times_are_read_as_utc() {
        assert_eq!(millis("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(millis("2000-03-01T00:00:00.5Z"), Some(951_868_800_500));
        assert_eq!(millis("2024-02-29T12:30:15.123456789Z"), Some(1_709_209_815_123));
        assert_eq!(millis("yesterday"), None);
    }

    #[test]
    fn the_newest_log_entry_decides() {
        let l = log(&[("2024-01-02T00:00:00Z", "RELATION_CREATED"), ("2024-01-01T00:00:00Z", "FACT_SHEET_FIELD_UPDATED")]);
        assert_eq!(moved_by_relation(&l, "2024-01-02T00:00:00.4Z"), Some(Newest::Relation { moved: true }));
        assert_eq!(moved_by_relation(&l, "2024-01-01T00:00:00Z"), Some(Newest::Relation { moved: false }));
        let l = log(&[("2024-01-01T00:00:00Z", "RELATION_CREATED"), ("2024-01-03T00:00:00Z", "FACT_SHEET_FIELD_UPDATED")]);
        assert_eq!(moved_by_relation(&l, "2024-01-03T00:00:00Z"), Some(Newest::Other));
        assert_eq!(moved_by_relation(&[], "2024-01-03T00:00:00Z"), None);
    }

    /// A stand-in LeanIX on this machine: answers each request from its text and keeps the requests.
    fn stand_in(requests: usize) -> (String, std::thread::JoinHandle<Vec<String>>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let served = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for stream in listener.incoming().take(requests) {
                let mut stream = stream.unwrap();
                let mut got = Vec::new();
                let mut buf = [0u8; 4096];
                let text = loop {
                    let n = stream.read(&mut buf).unwrap();
                    got.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&got).to_string();
                    let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                    let length = head.to_lowercase().lines().find_map(|l| l.strip_prefix("content-length:")?.trim().parse().ok()).unwrap_or(0);
                    if n == 0 || body.len() >= length {
                        break text;
                    }
                };
                let (status, body) = answer(&text);
                let body = body.to_string();
                write!(stream, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
                seen.push(text);
            }
            seen
        });
        (base, served)
    }

    fn answer(request: &str) -> (u16, Value) {
        let list = |n: usize| json!({ "edges": vec![json!({ "node": { "id": "x" } }); n] });
        let has = |s: &str| request.contains(s);
        if has("integration-api") {
            (403, json!({ "message": "Secret Name may not" }))
        } else if has("models/dataModel") {
            (200, json!({ "data": { "relations": { "a": { "from": { "factSheetType": "Application", "name": "relApplicationToITComponent" }, "to": { "factSheetType": "ITComponent", "name": "relSecret" } } } } }))
        } else if has("query Page") {
            (200, json!({ "data": { "allFactSheets": { "totalCount": 150, "pageInfo": { "hasNextPage": has("\"first\":100") },
                "edges": [{ "node": { "id": "one", "name": "Secret Name", "r0": list(50) } }] } } }))
        } else if has("first: 1000") {
            (200, json!({ "data": { "factSheet": { "r": list(80) } } }))
        } else if has("query List") {
            (200, json!({ "errors": [{ "message": "no such field" }] }))
        } else if has("query Recent") {
            (200, json!({ "data": { "allFactSheets": { "edges": [{ "node": { "id": "one", "updatedAt": "2024-01-02T00:00:00Z" } }] } } }))
        } else if has("query Log") {
            (200, json!({ "data": { "allLogEvents": { "edges": [{ "node": { "eventType": "RELATION_CREATED", "createdAt": "2024-01-02T00:00:00Z" } }] } } }))
        } else {
            (200, json!({ "data": { "t": { "kind": "INPUT_OBJECT" } } }))
        }
    }

    #[test]
    fn a_whole_run_keeps_verdicts_and_no_reply() {
        // 2 integration, 1 model, 2 pages, 2 lists, 1 recent, 1 log, 2 introspection.
        let (base, served) = stand_in(11);
        let http = reqwest::blocking::Client::builder().no_proxy().build().unwrap();
        let mut p = Probe { http, base, cookie: "Bearer x".into(), entries: Vec::new() };
        run(&mut p);
        for request in served.join().unwrap() {
            assert!(request.starts_with("GET ") || request.contains("\"query\":\""), "{request}");
            assert!(!request.contains("mutation"), "{request}");
        }
        let of = |check: &str| p.entries.iter().find(|e| e["check"] == check).unwrap_or(&Value::Null);
        assert_eq!(of("integration_api_runs")["findings"]["access"], "refused");
        assert_eq!(of("data_model_relations")["findings"]["standard_present"], json!(["Application.relApplicationToITComponent"]));
        assert_eq!(of("page_of_250")["findings"]["has_next_page"], false);
        assert!(of("page_of_500").is_null());
        assert_eq!(of("relation_list_verdict")["verdict"], "cut short in a page");
        assert_eq!(of("relation_change_verdict")["verdict"], "a relation change moves the update time");
        assert!(p.entries.iter().all(|e| e.get("body").is_none() || e["check"].as_str().unwrap().starts_with("introspection")));
        let text = json!(p.entries).to_string();
        assert!(!text.contains("Secret") && !text.contains("\"one\""), "{text}");
    }
}
