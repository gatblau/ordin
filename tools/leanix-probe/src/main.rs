//! LeanIX probe — plan 45 Phase 1 spike (docs/wip/plan/45-leanix-agent-tool.md).
//!
//! Runs read-only requests against the person's LeanIX workspace on their own
//! browser sign-in cookie, plus change requests that LeanIX must reject before
//! acting (an unknown argument fails GraphQL validation, which precedes
//! execution; an unparseable body cannot create anything). Every reply is
//! scrubbed of names, ids, emails, hosts and sign-in values before one report
//! file is written. The cookie is held in memory only.
//!
//! One word after the command chooses other checks: `introspect`, `check-only`, or
//! `register-export` (reads only: what a bulk read for the architecture register needs to know).

use std::collections::HashMap;
use std::io::{self, Write};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine;
use serde_json::{json, Map, Value};

mod register_export;

const PF: &str = "/services/pathfinder/v1";
const ZERO_ID: &str = "00000000-0000-0000-0000-000000000000";
/// Every mutation document must carry this token, so GraphQL validation
/// rejects it before execution. Checked before sending.
const NO_EXEC: &str = "ordinProbeUnknownArgument";
const ARRAY_KEEP: usize = 3;
const REPORT: &str = "leanix-probe-report.json";

/// Keys whose string values are vocabulary (types, phases, operators), not content.
const KEEP_KEYS: &[&str] = &[
    "type", "phase", "bookmarkType", "__typename", "status", "operator", "facetKey", "op",
    "kind", "category", "message", "code", "classification", "errorType", "dataType",
];

const TENANT_CHECK: &str = "query TenantCheck { allFactSheets(first: 1) { totalCount } }";
const ALL_THREE: &str = "{ allFactSheets(first: 3) { totalCount pageInfo { hasNextPage endCursor } edges { node { id name type rev } } } }";
// LeanixAdapter.md §4.3, verbatim.
const FACT_SHEETS: &str = "query FactSheets($first: Int!, $after: String, $filter: FilterInput!) { allFactSheets(first: $first, after: $after, filter: $filter) { totalCount pageInfo { hasNextPage endCursor } edges { node { id name type rev } } } }";
// LeanixAdapter.md Example, verbatim.
const FACT_SHEET: &str = "query FactSheet($id: ID!) { factSheet(id: $id) { id name type rev ... on BusinessCapability { description relToParent { edges { node { factSheet { id name type } } } } lifecycle { phases { phase startDate } } } } }";
// LeanIX allows one `__type` per request ("introspection in good faith"), so one query each.
const INTROSPECT_FIELDS: &str = "inputFields { name type { name kind ofType { name kind ofType { name kind } } } }";
const INTROSPECT_TYPES: &[(&str, &str)] = &[
    ("introspection_patch", "Patch"),
    ("introspection_base_input", "BaseFactSheetInput"),
    ("introspection_patch_operation", "PatchOperation"),
    ("introspection_fact_sheet_type", "FactSheetType"),
];
const INTROSPECT_MUTATIONS: &str = "{ mutation: __schema { mutationType { fields { name args { name type { name kind ofType { name kind ofType { name kind } } } } type { name kind } } } } }";
/// The one live write-shape check the user allowed (plan 45 Phase 1, 2026-12-18):
/// `validateOnly: true` is a literal in the document, so it cannot be dropped.
const CHECK_ONLY: &str = "mutation ProbeCheckOnly($id: ID!, $rev: Long, $patches: [Patch]!) { updateFactSheet(id: $id, rev: $rev, patches: $patches, validateOnly: true) { factSheet { id rev } } }";
const READ_FOR_CHECK: &str = "query CheckRead($id: ID!) { factSheet(id: $id) { id rev ... on BusinessCapability { description } } }";
const MUT_UPDATE: &str = "mutation ProbeUpdate { updateFactSheet(id: \"00000000-0000-0000-0000-000000000000\", patches: [], ordinProbeUnknownArgument: true) { factSheet { id } } }";
const MUT_CREATE: &str = "mutation ProbeCreate { createFactSheet(input: {name: \"probe\", type: \"Application\"}, patches: [], ordinProbeUnknownArgument: true) { factSheet { id } } }";

struct Probe {
    http: reqwest::blocking::Client,
    base: String,
    cookie: String,
    entries: Vec<Value>,
}

impl Probe {
    fn send(&mut self, name: &str, method: &str, path: &str, body: Option<String>, with_cookie: bool) -> Option<Value> {
        if let Some(b) = &body {
            let query = serde_json::from_str::<Value>(b).ok().and_then(|v| v["query"].as_str().map(str::to_string));
            if let Some(q) = query {
                if q.trim_start().starts_with("mutation") {
                    assert!(
                        q.contains(NO_EXEC) || q == CHECK_ONLY,
                        "refusing to send an executable mutation"
                    );
                }
            }
        }
        let url = format!("{}{}", self.base, path);
        let mut req = match method {
            "POST" => self.http.post(&url),
            _ => self.http.get(&url),
        }
        .header("Accept", "application/json");
        if with_cookie {
            req = if self.cookie.starts_with("Bearer ") {
                req.header("Authorization", &self.cookie)
            } else {
                req.header("Cookie", &self.cookie)
            };
        }
        if let Some(b) = body {
            req = req.header("Content-Type", "application/json").body(b);
        }
        let started = Instant::now();
        let mut entry = Map::new();
        entry.insert("check".into(), json!(name));
        entry.insert("request".into(), json!(format!("{method} {path}")));
        entry.insert("with_sign_in".into(), json!(with_cookie));
        let parsed = match req.send() {
            Err(e) => {
                entry.insert("error".into(), json!(transport_error(&e)));
                None
            }
            Ok(resp) => {
                entry.insert("status".into(), json!(resp.status().as_u16()));
                let ct = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
                entry.insert("content_type".into(), json!(ct));
                let text = resp.text().unwrap_or_default();
                entry.insert("body_bytes".into(), json!(text.len()));
                match serde_json::from_str::<Value>(&text) {
                    Ok(v) => Some(v),
                    Err(_) => {
                        entry.insert("body_note".into(), json!(if ct.contains("html") { "html page (sign-in redirect?)" } else { "not JSON" }));
                        None
                    }
                }
            }
        };
        entry.insert("duration_ms".into(), json!(started.elapsed().as_millis() as u64));
        let status = entry.get("status").and_then(Value::as_u64).map(|s| s.to_string()).unwrap_or_else(|| "no reply".into());
        println!("  {name:<32} {status}");
        if let Some(v) = &parsed {
            entry.insert("body".into(), v.clone()); // scrubbed later, as a whole
        }
        self.entries.push(Value::Object(entry));
        parsed
    }

    fn last_status(&self) -> Option<u64> {
        self.entries.last()?.get("status")?.as_u64()
    }

    fn last_bytes(&self) -> u64 {
        self.entries.last().and_then(|e| e.get("body_bytes")?.as_u64()).unwrap_or(0)
    }

    /// Puts findings in place of the last reply, so the reply itself never reaches the report.
    fn replace_body(&mut self, findings: Value) {
        if let Some(entry) = self.entries.last_mut().and_then(Value::as_object_mut) {
            entry.remove("body");
            entry.insert("findings".into(), findings);
        }
    }

    fn gql(&mut self, name: &str, query: &str, vars: Value, with_cookie: bool) -> Option<Value> {
        let body = json!({ "query": query, "variables": vars }).to_string();
        self.send(name, "POST", &format!("{PF}/graphql"), Some(body), with_cookie)
    }
}

/// Sends one `updateFactSheet` with `validateOnly: true` changing only the
/// description, then reads the Fact Sheet again and records whether its `rev`
/// and description are unchanged (booleans only, never the text).
fn run_check_only(p: &mut Probe) {
    let id = prompt("\nId of one Business Capability to check against (from its page address): ");
    if !is_uuid(&id) {
        println!("That is not a Fact Sheet id; stopping.");
        return;
    }
    let before = p.gql("check_only_read_before", READ_FOR_CHECK, json!({"id": id}), true);
    let rev = before.as_ref().and_then(|v| v.pointer("/data/factSheet/rev")).cloned().unwrap_or(Value::Null);
    let patches = json!([{"op": "replace", "path": "/description", "value": "ordin check-only probe; must not be saved"}]);
    p.gql("check_only_update", CHECK_ONLY, json!({"id": id, "rev": rev, "patches": patches}), true);
    let after = p.gql("check_only_read_after", READ_FOR_CHECK, json!({"id": id}), true);
    let pick = |v: &Option<Value>, k: &str| v.as_ref().and_then(|x| x.pointer(&format!("/data/factSheet/{k}")).cloned());
    let same_rev = pick(&before, "rev").is_some() && pick(&before, "rev") == pick(&after, "rev");
    let same_text = pick(&before, "description") == pick(&after, "description");
    println!("\n  rev unchanged: {same_rev}   description unchanged: {same_text}");
    p.entries.push(json!({"check": "check_only_verdict", "rev_unchanged": same_rev, "description_unchanged": same_text}));
}

fn introspect(p: &mut Probe) {
    for (check, name) in INTROSPECT_TYPES {
        let q = format!("{{ t: __type(name: \"{name}\") {{ kind {INTROSPECT_FIELDS} enumValues {{ name }} }} }}");
        p.gql(check, &q, json!({}), true);
    }
    p.gql("introspection_mutations", INTROSPECT_MUTATIONS, json!({}), true);
}

fn transport_error(e: &reqwest::Error) -> &'static str {
    if e.is_timeout() {
        "timeout"
    } else if e.is_connect() {
        "could not connect (blocked, proxy or DNS)"
    } else {
        "request failed"
    }
}

fn prompt(label: &str) -> String {
    print!("{label}");
    io::stdout().flush().ok();
    let mut s = String::new();
    io::stdin().read_line(&mut s).ok();
    s.trim().to_string()
}

fn clean_host(raw: &str) -> Option<String> {
    let h = raw.trim().to_lowercase();
    let h = h.strip_prefix("https://").unwrap_or(&h);
    let h = h.split('/').next().unwrap_or("").to_string();
    let ok = h.ends_with(".leanix.net") && h.len() > ".leanix.net".len()
        && h.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
    ok.then_some(h)
}

/// Accepts a cookie value, or an `authorization` header value (`Bearer eyJ…`,
/// with or without the header name or the word Bearer).
/// The first path segment of a LeanIX page address is the workspace name.
fn workspace_name(raw: &str) -> Option<String> {
    let t = raw.trim();
    let t = t.strip_prefix("https://").unwrap_or(t);
    let seg = t.split('/').nth(1)?.split(['?', '#']).next()?.to_string();
    (!seg.is_empty()).then_some(seg)
}

fn clean_cookie(raw: &str) -> String {
    let c = raw.trim();
    let lower = c.to_lowercase();
    let c = ["cookie:", "authorization:"]
        .iter()
        .find_map(|p| lower.starts_with(p).then(|| &c[p.len()..]))
        .unwrap_or(c);
    let c = c.trim().trim_matches('\'').trim_matches('"').trim();
    if c.to_lowercase().starts_with("bearer ") {
        format!("Bearer {}", c[7..].trim())
    } else if c.starts_with("eyJ") && c.matches('.').count() == 2 && !c.contains('=') {
        format!("Bearer {c}")
    } else {
        c.to_string()
    }
}

/// The secret parts of the sign-in, for the report's last leak check.
fn secret_parts(cookie: &str) -> Vec<String> {
    if let Some(t) = cookie.strip_prefix("Bearer ") {
        return vec![t.to_string()];
    }
    cookie.split(';').filter_map(|kv| kv.split_once('=').map(|(_, v)| v.trim().to_string())).collect()
}

/// Reads JWT-looking cookie values and records each cookie's name and remaining
/// life, never its value.
fn cookie_lifetimes(cookie: &str) -> Value {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let mut out = Vec::new();
    let pairs: Vec<String> = match cookie.strip_prefix("Bearer ") {
        Some(t) => vec![format!("authorization={t}")],
        None => cookie.split(';').map(str::to_string).collect(),
    };
    for pair in &pairs {
        let Some((name, value)) = pair.trim().split_once('=') else { continue };
        let mut row = Map::new();
        row.insert("cookie_name".into(), json!(name));
        row.insert("value_bytes".into(), json!(value.len()));
        if let Some(claims) = jwt_claims(value) {
            let exp = claims.get("exp").and_then(Value::as_i64);
            let iat = claims.get("iat").and_then(Value::as_i64);
            if let Some(exp) = exp {
                row.insert("seconds_left".into(), json!(exp - now));
            }
            if let (Some(exp), Some(iat)) = (exp, iat) {
                row.insert("lifetime_s".into(), json!(exp - iat));
            }
            let mut keys: Vec<&String> = claims.as_object().map(|m| m.keys().collect()).unwrap_or_default();
            keys.sort();
            row.insert("jwt_claim_names".into(), json!(keys));
        }
        out.push(Value::Object(row));
    }
    Value::Array(out)
}

fn jwt_claims(value: &str) -> Option<Value> {
    let v = value.trim_start_matches("Bearer%20").trim_start_matches("Bearer ");
    let parts: Vec<&str> = v.split('.').collect();
    if parts.len() != 3 || !parts[0].starts_with("eyJ") {
        return None;
    }
    let raw = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(parts[1].trim_end_matches('=')).ok()?;
    serde_json::from_slice(&raw).ok()
}

/// Replaces every value that could identify the workspace, keeping keys and shape.
struct Scrubber {
    host: String,
    /// Workspace-identifying words: the host's first label and the workspace path name.
    names: Vec<String>,
    ids: HashMap<String, String>,
}

impl Scrubber {
    fn new(host: &str, workspace: Option<&str>) -> Self {
        let mut names = vec![host.split('.').next().unwrap_or("").to_lowercase()];
        names.extend(workspace.map(str::to_lowercase));
        names.retain(|n| n.len() >= 3);
        Scrubber { host: host.to_string(), names, ids: HashMap::new() }
    }

    fn fake_id(&mut self, real: &str) -> String {
        let n = self.ids.len() + 1;
        self.ids.entry(real.to_lowercase()).or_insert_with(|| format!("00000000-0000-4000-8000-{n:012}")).clone()
    }

    /// Text kept as vocabulary still loses hosts, emails, uuids and the tenant name.
    fn words(&mut self, s: &str) -> String {
        let mut t = s.replace(&self.host, "example.leanix.net");
        let mut out = String::new();
        let chars: Vec<char> = t.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if i + 36 <= chars.len() {
                let w: String = chars[i..i + 36].iter().collect();
                if is_uuid(&w) {
                    out.push_str(&self.fake_id(&w));
                    i += 36;
                    continue;
                }
            }
            out.push(chars[i]);
            i += 1;
        }
        t = out
            .split_inclusive(|c: char| c.is_whitespace() || "\"'<>(),;".contains(c))
            .map(|tok| {
                let core = tok.trim_end_matches(|c: char| c.is_whitespace() || "\"'<>(),;".contains(c));
                if core.contains('@') && core.contains('.') {
                    tok.replacen(core, "person@example.com", 1)
                } else {
                    tok.to_string()
                }
            })
            .collect();
        for n in self.names.clone() {
            t = replace_ci(&t, &n, "example");
        }
        t
    }

    fn value(&mut self, key: Option<&str>, v: &Value, keep_text: bool) -> Value {
        match v {
            Value::Object(m) => {
                let mut o = Map::new();
                for (k, val) in m {
                    let nk = if is_uuid(k) { self.fake_id(k) } else { self.words(k) };
                    let nv = self.value(Some(k), val, keep_text);
                    o.insert(nk, nv);
                }
                Value::Object(o)
            }
            Value::Array(a) => {
                let kept: Vec<Value> = a.iter().take(ARRAY_KEEP).map(|x| self.value(key, x, keep_text)).collect();
                Value::Array(kept)
            }
            Value::String(s) => Value::String(self.string(key, s, keep_text)),
            other => other.clone(),
        }
    }

    fn string(&mut self, key: Option<&str>, s: &str, keep_text: bool) -> String {
        if is_uuid(s) {
            return self.fake_id(s);
        }
        if s.starts_with("eyJ") && s.matches('.').count() == 2 {
            return "<jwt>".into();
        }
        if s.contains('@') && !s.contains(' ') {
            return "person@example.com".into();
        }
        if looks_like_date(s) {
            return if s.len() > 10 { "2030-01-01T00:00:00Z".into() } else { "2030-01-01".into() };
        }
        if keep_text || key.is_some_and(|k| KEEP_KEYS.contains(&k)) {
            return self.words(s);
        }
        format!("<text {} chars>", s.chars().count())
    }
}

fn replace_ci(hay: &str, needle: &str, with: &str) -> String {
    let lower = hay.to_lowercase();
    let n = needle.to_lowercase();
    if lower.len() != hay.len() {
        return hay.to_string(); // non-ASCII case folding changed lengths; leave as is
    }
    let mut out = String::new();
    let mut i = 0;
    while let Some(p) = lower[i..].find(&n) {
        out.push_str(&hay[i..i + p]);
        out.push_str(with);
        i += p + n.len();
    }
    out.push_str(&hay[i..]);
    out
}

fn is_uuid(s: &str) -> bool {
    s.len() == 36
        && s.char_indices().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { c == '-' } else { c.is_ascii_hexdigit() })
}

fn looks_like_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 10 && b[..4].iter().all(u8::is_ascii_digit) && b[4] == b'-' && b[5..7].iter().all(u8::is_ascii_digit) && b[7] == b'-'
}

/// Which checks are vendor schema (kept as text, still scrubbed for hosts/ids).
fn is_schema(check: &str) -> bool {
    check.starts_with("introspection") || check.starts_with("refused_")
}

fn first_id(v: &Value) -> Option<String> {
    let list = v.get("data").filter(|d| d.is_array()).unwrap_or(v);
    list.as_array()?.iter().find_map(|e| e.get("id")?.as_str().map(str::to_string))
}

fn main() {
    println!("LeanIX probe (read only; change requests are ones LeanIX must reject).\n");
    let (host, workspace) = loop {
        let raw = prompt("LeanIX page address from the browser, e.g. https://xx-1.leanix.net/MyWorkspace/dashboard: ");
        match clean_host(&raw) {
            Some(h) => break (h, workspace_name(&raw)),
            None => println!("That doesn't look like a leanix.net address; try again."),
        }
    };
    println!("Paste the sign-in (Network tab › a graphql request › Request Headers › authorization, or cookie › Copy value).");
    let cookie = clean_cookie(&rpassword::prompt_password("Sign-in value (hidden): ").unwrap_or_default());
    if cookie.is_empty() {
        eprintln!("No cookie given; stopping.");
        std::process::exit(2);
    }

    let http = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(30))
        .connect_timeout(Duration::from_secs(10))
        .user_agent("ordin-leanix-probe/0.1")
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("http client");
    let mut p = Probe { http, base: format!("https://{host}"), cookie: cookie.clone(), entries: Vec::new() };

    println!("\nRunning checks:");
    p.gql("reach_without_sign_in", TENANT_CHECK, json!({}), false);
    let tc = p.gql("sign_in_outside_browser", TENANT_CHECK, json!({}), true);
    let signed_in = tc.as_ref().and_then(|v| v.pointer("/data/allFactSheets/totalCount")).is_some();
    let only_introspect = std::env::args().any(|a| a == "introspect");
    let check_only = std::env::args().any(|a| a == "check-only");
    let register_export = std::env::args().any(|a| a == "register-export");
    if signed_in && register_export {
        register_export::run(&mut p);
    } else if signed_in && check_only {
        run_check_only(&mut p);
    } else if signed_in && only_introspect {
        introspect(&mut p);
    } else if !signed_in {
        println!("\nThe sign-in cookie was not accepted outside the browser. Writing the report so far.");
    } else {
        p.send("data_model", "GET", &format!("{PF}/models/dataModel"), None, true);
        let bms = p.send("bookmarks_reporting", "GET", &format!("{PF}/bookmarks?bookmarkType=REPORTING"), None, true);
        if let Some(id) = bms.as_ref().and_then(first_id) {
            p.send("bookmark_one", "GET", &format!("{PF}/bookmarks/{id}"), None, true);
        }
        p.send("bookmark_missing", "GET", &format!("{PF}/bookmarks/{ZERO_ID}"), None, true);
        p.gql("all_fact_sheets_three", ALL_THREE, json!({}), true);
        let filter = json!({"facetFilters": [{"facetKey": "FactSheetTypes", "operator": "OR", "keys": ["BusinessCapability"]}]});
        let list = p.gql("fact_sheets_filtered", FACT_SHEETS, json!({"first": 20, "after": null, "filter": filter}), true);
        let ids: Vec<String> = list
            .as_ref()
            .and_then(|v| v.pointer("/data/allFactSheets/edges")?.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|e| e.pointer("/node/id")?.as_str().map(str::to_string))
            .collect();
        // Find one Business Capability with a parent; only that read is kept.
        let mut kept = false;
        for id in &ids {
            let before = p.entries.len();
            let r = p.gql("fact_sheet_with_parent", FACT_SHEET, json!({"id": id}), true);
            let has_parent = r
                .as_ref()
                .and_then(|v| v.pointer("/data/factSheet/relToParent/edges")?.as_array().map(|a| !a.is_empty()))
                .unwrap_or(false);
            if has_parent {
                kept = true;
                break;
            }
            p.entries.truncate(before);
        }
        if !kept {
            if let Some(id) = ids.first() {
                p.gql("fact_sheet_no_parent_found", FACT_SHEET, json!({"id": id}), true);
            }
        }
        p.gql("fact_sheet_missing", FACT_SHEET, json!({"id": ZERO_ID}), true);
        introspect(&mut p);
        p.gql("refused_update_mutation", MUT_UPDATE, json!({}), true);
        p.gql("refused_create_mutation", MUT_CREATE, json!({}), true);
        p.send("refused_bookmark_post", "POST", &format!("{PF}/bookmarks"), Some("{".into()), true);
    }

    // Keep only the write-relevant mutation fields from introspection.
    for e in p.entries.iter_mut() {
        if e["check"] == "introspection_mutations" {
            if let Some(fields) = e.pointer_mut("/body/data/mutation/mutationType/fields").and_then(Value::as_array_mut) {
                fields.retain(|f| matches!(f["name"].as_str(), Some("createFactSheet" | "updateFactSheet")));
            }
        }
    }

    let mut s = Scrubber::new(&host, workspace.as_deref());
    let entries: Vec<Value> = std::mem::take(&mut p.entries)
        .into_iter()
        .map(|e| {
            let schema = e["check"].as_str().map(is_schema).unwrap_or(false);
            let mut o = e.as_object().cloned().unwrap_or_default();
            if let Some(Value::String(rq)) = o.get("request").cloned() {
                o.insert("request".into(), json!(s.words(&rq)));
            }
            for key in ["findings", "error"] {
                if let Some(v) = o.get(key).map(|v| s.words_value(v)) {
                    o.insert(key.into(), v);
                }
            }
            if let Some(b) = o.remove("body") {
                // Introspection is kept whole: ARRAY_KEEP would cut field lists.
                let b = if schema { s.words_value(&b) } else { s.value(None, &b, false) };
                o.insert("body".into(), b);
            }
            Value::Object(o)
        })
        .collect();
    let report = json!({
        "probe": "ordin leanix-probe 0.1",
        "note": "Names, ids, emails, hosts and sign-in values are replaced; arrays keep at most 3 items, except introspection.",
        "sign_in_cookies": cookie_lifetimes(&cookie),
        "checks": entries,
    });
    let text = serde_json::to_string_pretty(&report).expect("report");

    // Last guard: no cookie value, host or tenant name may survive.
    let leaks = secret_parts(&cookie).iter().any(|v| v.len() >= 12 && text.contains(v.as_str()))
        || text.to_lowercase().contains(&host)
        || s.names.iter().any(|n| text.to_lowercase().contains(n.as_str()));
    if leaks {
        eprintln!("\nStopped: the report still contained a sign-in value or the workspace name. Nothing was written.");
        std::process::exit(3);
    }
    std::fs::write(REPORT, text).expect("write report");
    println!("\nWrote {REPORT}. Open it and check it before moving it.");
}

impl Scrubber {
    /// Schema replies: every string kept as text, but hosts, ids and emails replaced.
    fn words_value(&mut self, v: &Value) -> Value {
        match v {
            Value::Object(m) => Value::Object(m.iter().map(|(k, x)| (self.words(k), self.words_value(x))).collect()),
            Value::Array(a) => Value::Array(a.iter().map(|x| self.words_value(x)).collect()),
            Value::String(st) => Value::String(self.words(st)),
            other => other.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_strings_lose_names_ids_and_emails() {
        let mut s = Scrubber::new("acme.leanix.net", Some("AcmeWs"));
        let v = json!({"id": "6a1f2b3c-0000-4abc-8def-0123456789ab", "name": "Customer Analytics",
            "type": "BusinessCapability", "createdBy": "jo@acme.com", "rev": 7,
            "lifecycle": {"phases": [{"phase": "active", "startDate": "2026-06-01"}]},
            "list": [1, 2, 3, 4, 5]});
        let out = s.value(None, &v, false).to_string();
        assert!(!out.contains("Customer"));
        assert!(!out.contains("6a1f2b3c"));
        assert!(!out.contains("jo@acme"));
        assert!(out.contains("BusinessCapability"));
        assert!(out.contains("\"active\""));
        assert!(out.contains("2030-01-01"));
        assert!(out.contains("[1,2,3]"));
    }

    #[test]
    fn kept_messages_lose_host_tenant_ids_and_emails() {
        let mut s = Scrubber::new("acme.leanix.net", Some("AcmeWs"));
        let m = s.words("Fact sheet 6a1f2b3c-0000-4abc-8def-0123456789ab on acme.leanix.net by \"jo@acme.com\" for ACME");
        assert!(!m.to_lowercase().contains("acme"), "{m}");
        assert!(!m.contains("6a1f2b3c"));
        assert!(m.contains("person@example.com"));
        let w = s.words("Workspace acmews not found");
        assert!(!w.to_lowercase().contains("acmews"), "{w}");
    }

    #[test]
    fn uuid_keys_are_replaced_consistently() {
        let mut s = Scrubber::new("acme.leanix.net", Some("AcmeWs"));
        let id = "6a1f2b3c-0000-4abc-8def-0123456789ab";
        let out = s.value(None, &json!({ id: {"id": id} }), false);
        let (k, inner) = out.as_object().unwrap().iter().next().unwrap();
        assert_eq!(k, inner["id"].as_str().unwrap());
    }

    #[test]
    fn cookie_input_forms_are_cleaned() {
        assert_eq!(clean_cookie("cookie: a=1; b=2"), "a=1; b=2");
        assert_eq!(clean_cookie("'a=1'"), "a=1");
        assert_eq!(clean_cookie("authorization: Bearer eyJa.b.c"), "Bearer eyJa.b.c");
        assert_eq!(clean_cookie("bearer eyJa.b.c"), "Bearer eyJa.b.c");
        assert_eq!(clean_cookie("eyJa.b.c"), "Bearer eyJa.b.c");
        assert_eq!(secret_parts("Bearer eyJa.b.c"), vec!["eyJa.b.c".to_string()]);
    }

    #[test]
    fn hosts_must_be_leanix() {
        assert_eq!(clean_host("https://Acme.leanix.net/ws/"), Some("acme.leanix.net".into()));
        assert_eq!(clean_host("evil.example.com"), None);
        assert_eq!(clean_host("https://xx-1.leanix.net/Ws/dashboard/default"), Some("xx-1.leanix.net".into()));
        assert_eq!(workspace_name("https://xx-1.leanix.net/Ws/dashboard/default"), Some("Ws".into()));
        assert_eq!(workspace_name("xx-1.leanix.net"), None);
    }

    #[test]
    fn every_mutation_document_cannot_execute() {
        for m in [MUT_UPDATE, MUT_CREATE] {
            assert!(m.contains(NO_EXEC));
        }
        assert!(CHECK_ONLY.contains("validateOnly: true"));
        assert!(!CHECK_ONLY.contains("$validateOnly"));
    }

    #[test]
    fn cookie_lifetime_reads_jwt_without_value() {
        let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(br#"{"exp":2000,"iat":1000}"#);
        let c = format!("sid=eyJhbGciOiJub25lIn0.{payload}.sig; other=x");
        let out = cookie_lifetimes(&c).to_string();
        assert!(out.contains("\"lifetime_s\":1000"));
        assert!(!out.contains(&payload));
        let bearer = cookie_lifetimes(&format!("Bearer eyJhbGciOiJub25lIn0.{payload}.sig")).to_string();
        assert!(bearer.contains("\"cookie_name\":\"authorization\""));
        assert!(bearer.contains("\"lifetime_s\":1000"));
    }
}
