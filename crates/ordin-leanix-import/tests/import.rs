//! Reading a LeanIX workspace into a register (LeanixImport.md LXI-1 to LXI-9): the real adapter against
//! a stand-in, and the real Register Service on SQLite. All names, texts and ids are invented.

#[path = "../../ordin-leanix/tests/support/mod.rs"]
mod leanix;
#[path = "../../ordin-register/tests/support/mod.rs"]
mod support;

use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use leanix::{jwt, Env, ADDRESS, T};
use ordin_leanix_import::{
    LeanixImport, LeanixImportError, LeanixPreview, LeanixProgress, NotBroughtWhy,
};
use ordin_register::{ConnectorPicks, Pick};
use ordin_types::domain::register::rules::linked_id;
use ordin_types::domain::register::{CoreType, RegisterAt, Tier};
use ordin_types::RegisterItemId;
use serde_json::{json, Map, Value};
use support::{rows_of, Rig, FIRST};
use wiremock::matchers::any;
use wiremock::{Mock, Request, Respond, ResponseTemplate};

const SCOPE: &str = "xx-1.leanix.net/AcmeWs";
const APP: &str = "Application";

/// An invented id, `kind` telling apart what it is of.
fn uid(kind: u32, n: usize) -> String {
    format!("{kind:08x}-0000-4000-8000-{n:012x}")
}

fn item(external: &str) -> RegisterItemId {
    linked_id("leanix", SCOPE, external)
}

/// How the stand-in behaves beside answering.
#[derive(Default)]
struct Ways {
    /// A page of more than this many is over the adapter's limit.
    page_max: Option<usize>,
    /// Relation lists in a page hold at most this many.
    list_max: Option<usize>,
    refuses_dates: bool,
    /// Fact Sheets no page holds, though they are answered by id.
    hidden: HashSet<String>,
    /// A question by id is answered with another Fact Sheet.
    answers_other: bool,
    /// The first page is answered with 429 and this `Retry-After`.
    wait_first: Option<u64>,
    refuses_pass: bool,
    delay: Duration,
}

#[derive(Default)]
struct State {
    model: Value,
    /// Type → its Fact Sheets as LeanIX answers them.
    sheets: BTreeMap<String, Vec<Value>>,
    ways: Ways,
    asked: Vec<(Instant, String, Value)>,
}

/// LeanIX, as far as the import knows it.
#[derive(Clone, Default)]
struct Stand(Arc<Mutex<State>>);

fn reply(body: &Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

impl Respond for Stand {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let mut state = self.0.lock().unwrap();
        let path = request.url.path().to_owned();
        let body: Value = serde_json::from_slice(&request.body).unwrap_or_default();
        let query = body["query"].as_str().unwrap_or_default().to_owned();
        let count = state.asked.len();
        state.asked.push((
            Instant::now(),
            format!("{path} {query}"),
            body["variables"].clone(),
        ));
        let delay = state.ways.delay;
        if path.contains("oauth2") {
            return ResponseTemplate::new(400);
        }
        if query.contains("WorkspaceCheck") {
            let check = include_str!("../../ordin-leanix/tests/fixtures/graphql-tenant-check.json");
            return leanix::json_reply(check.to_owned());
        }
        if state.ways.refuses_pass {
            return ResponseTemplate::new(401);
        }
        if path.ends_with("dataModel") {
            return reply(&state.model).set_delay(delay);
        }
        if query.contains("activeFrom") && state.ways.refuses_dates {
            return reply(
                &json!({ "data": null, "errors": [{ "message": "no field activeFrom" }] }),
            );
        }
        let variables = &body["variables"];
        if query.contains("query BulkRelation(") {
            let id = variables["id"].as_str().unwrap();
            let all = state.sheets.values().flatten();
            let sheet = all.clone().find(|s| s["id"] == id).unwrap();
            let relation = sheet.as_object().unwrap().iter();
            let mut relation = relation.filter(|(name, _)| query.contains(&format!("{name}(")));
            let (name, list) = relation.next().unwrap();
            return reply(&json!({ "data": { "factSheet": { name: list } } }));
        }
        if let Some(after) = state.ways.wait_first.take_if(|_| count > 1) {
            return ResponseTemplate::new(429).insert_header("Retry-After", after.to_string());
        }
        let fs_type = &variables["filter"]["facetFilters"][0]["keys"][0];
        let all = state.sheets.get(fs_type.as_str().unwrap());
        let all: Vec<&Value> = all.into_iter().flatten().collect();
        let id = |s: &Value| s["id"].as_str().unwrap().to_owned();
        let found: Vec<&Value> = match variables["filter"]["ids"].as_array() {
            Some(_) if state.ways.answers_other => all,
            Some(ids) => all.into_iter().filter(|s| ids.contains(&s["id"])).collect(),
            None => {
                let shown = |s: &&Value| !state.ways.hidden.contains(&id(s));
                all.into_iter().filter(shown).collect()
            }
        };
        let first = usize::try_from(variables["first"].as_u64().unwrap()).unwrap();
        if state.ways.page_max.is_some_and(|max| first > max) {
            let too_much = "x".repeat(8 * 1024 * 1024 + 1);
            return leanix::json_reply(too_much);
        }
        let after = variables["after"]
            .as_str()
            .map_or(0, |a| a.parse().unwrap());
        let end = (after + first).min(found.len());
        let list_max = state.ways.list_max.unwrap_or(usize::MAX);
        let edges: Vec<Value> = found[after..end]
            .iter()
            .map(|sheet| {
                let mut node = Map::new();
                for (key, value) in sheet.as_object().unwrap() {
                    let word = format!(" {key} ");
                    if query.contains(&word) || matches!(key.as_str(), "id" | "name" | "type") {
                        let mut value = value.clone();
                        if let Some(edges) = value.get_mut("edges").and_then(Value::as_array_mut) {
                            edges.truncate(list_max);
                        }
                        node.insert(key.clone(), value);
                    }
                }
                // A relation that was asked for and that the Fact Sheet does not have.
                for word in query.split(' ').filter(|w| w.starts_with("rel")) {
                    let none = json!({ "totalCount": 0, "edges": [] });
                    node.entry(word.to_owned()).or_insert(none);
                }
                json!({ "node": node })
            })
            .collect();
        let page = json!({ "hasNextPage": end < found.len(), "endCursor": end.to_string() });
        let all = json!({ "totalCount": found.len(), "pageInfo": page, "edges": edges });
        reply(&json!({ "data": { "allFactSheets": all } })).set_delay(delay)
    }
}

/// `(relation, from type, to type, name on the other side)`, as the data model lists them.
const RELATIONS: [(&str, &str, &str); 12] = [
    (
        "relApplicationToBusinessCapability",
        APP,
        "BusinessCapability",
    ),
    ("relApplicationToITComponent", APP, "ITComponent"),
    ("relApplicationToDataObject", APP, "DataObject"),
    ("relProviderApplicationToInterface", APP, "Interface"),
    ("relConsumerApplicationToInterface", APP, "Interface"),
    ("relToRequires", "*", "*"),
    ("relToSuccessor", "*", "*"),
    ("relToParent", "*", "*"),
    ("relInterfaceToDataObject", "Interface", "DataObject"),
    ("relITComponentToProvider", "ITComponent", "Provider"),
    (
        "relITComponentToTechnologyStack",
        "ITComponent",
        "TechnicalStack",
    ),
    ("relApplicationToPlatform", APP, "Platform"),
];

const TYPES: [(&str, CoreType); 11] = [
    (APP, CoreType::Application),
    ("BusinessCapability", CoreType::BusinessCapability),
    ("ITComponent", CoreType::ItComponent),
    ("Interface", CoreType::Interface),
    ("DataObject", CoreType::DataObject),
    ("Organization", CoreType::Organisation),
    ("Provider", CoreType::Provider),
    ("TechnicalStack", CoreType::TechnicalStack),
    ("Platform", CoreType::Platform),
    ("Initiative", CoreType::Initiative),
    ("Objective", CoreType::Objective),
];

fn model(types: &[&str]) -> Value {
    let fields = json!({ "businessCriticality": {}, "technicalSuitability": {}, "lifecycle": {} });
    let types: Map<String, Value> = types
        .iter()
        .map(|t| ((*t).to_owned(), json!({ "fields": fields })))
        .collect();
    let relations: Map<String, Value> = RELATIONS
        .iter()
        .map(|(name, from, to)| {
            let back = format!("back{name}");
            let relation = json!({ "fields": { "description": {} },
                "from": { "name": name, "factSheetType": from }, "to": { "name": back, "factSheetType": to } });
            (format!("{name}Relation"), relation)
        })
        .collect();
    json!({ "data": { "factSheets": types, "relations": relations } })
}

fn sheet(fs_type: &str, id: &str, name: &str) -> Value {
    json!({ "id": id, "name": name, "type": fs_type, "description": null })
}

fn list(ends: &[(String, String)]) -> Value {
    let edges: Vec<Value> = ends
        .iter()
        .map(|(id, to)| {
            json!({ "node": { "id": id, "description": "D", "activeFrom": "2026-01-01", "activeUntil": null, "factSheet": { "id": to } } })
        })
        .collect();
    json!({ "totalCount": edges.len(), "edges": edges })
}

fn apps(n: usize) -> Vec<Value> {
    (0..n)
        .map(|n| sheet(APP, &uid(1, n), &format!("App {n}")))
        .collect()
}

struct World {
    env: Env,
    rig: Rig,
    stand: Stand,
    import: Arc<LeanixImport>,
    at: RegisterAt,
}

impl World {
    /// LeanIX with these Fact Sheets, connected, and an empty register.
    async fn new(sheets: Vec<Value>) -> World {
        World::limited(sheets, None).await
    }

    async fn limited(sheets: Vec<Value>, limits: Option<(usize, Duration)>) -> World {
        let stand = Stand::default();
        {
            let mut state = stand.0.lock().unwrap();
            state.model = model(&TYPES.map(|(t, _)| t));
            for sheet in sheets {
                let fs_type = sheet["type"].as_str().unwrap().to_owned();
                state.sheets.entry(fs_type).or_default().push(sheet);
            }
        }
        let env = Env::new().await;
        Mock::given(any())
            .respond_with(stand.clone())
            .mount(&env.mock)
            .await;
        let passes = (jwt("pass", T + 3_600), jwt("renewal", T + 86_400));
        env.window.set_sign_in(Ok(passes));
        env.adapter.connect(ADDRESS).await.expect("connected");
        stand.0.lock().unwrap().asked.clear();
        let rig = Rig::new().await;
        let at = RegisterAt::Main {
            workspace_id: rig.workspace().await,
        };
        let register = Arc::new(rig.registers.clone());
        let mut import = LeanixImport::new(env.adapter.clone(), register);
        if let Some((rows, time)) = limits {
            import = import.with_limits_for_tests(rows, time);
        }
        World {
            env,
            rig,
            stand,
            import: Arc::new(import),
            at,
        }
    }

    fn ways(&self, change: impl FnOnce(&mut Ways)) {
        change(&mut self.stand.0.lock().unwrap().ways);
    }

    fn change(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.stand.0.lock().unwrap());
    }

    /// What was sent since the last look: when, the query, and its variables.
    fn asked(&self) -> Vec<(Instant, String, Value)> {
        std::mem::take(&mut self.stand.0.lock().unwrap().asked)
    }

    async fn read(&self, types: &[CoreType]) -> Result<LeanixPreview, LeanixImportError> {
        self.import.read(self.at, types.to_vec()).await
    }

    async fn bring(&self, types: &[CoreType]) -> LeanixPreview {
        let read = self.read(types).await.unwrap();
        let picks = ConnectorPicks::default();
        let done = self
            .rig
            .service
            .apply_change_set(read.preview.import_id, picks);
        done.await.unwrap();
        read
    }
}

fn pages(asked: &[(Instant, String, Value)]) -> usize {
    let pages = asked.iter().filter(|(_, q, _)| q.contains("BulkPage"));
    pages.count()
}

fn not_brought(preview: &LeanixPreview, why: NotBroughtWhy) -> Vec<(&str, u32)> {
    let list = preview.not_brought.iter().filter(|n| n.why == why);
    list.map(|n| (n.name.as_str(), n.count)).collect()
}

// Scenario: Happy path — a workspace is read in pages
// Scenario: Edge case — a relation that has no place
// spec: ordin-desktop/components/LeanixImport#LXI-3
// spec: ordin-desktop/components/LeanixImport#LXI-6
#[tokio::test]
async fn a_workspace_is_read_in_pages() {
    let w = World::new(apps(1_000)).await;
    let read = w.read(&[CoreType::Application]).await.unwrap();
    assert_eq!(read.preview.added, 1_000);
    let asked = w.asked();
    assert_eq!((asked.len(), pages(&asked)), (3, 2));
    // relApplicationToPlatform is only named when both of its types are read.
    assert_eq!(not_brought(&read, NotBroughtWhy::RelationHasNoPlace), []);
    let both = [CoreType::Platform, CoreType::Application];
    let read = w.read(&both).await.unwrap();
    let none = not_brought(&read, NotBroughtWhy::RelationHasNoPlace);
    assert_eq!(none, [("relApplicationToPlatform", 0)]);
    let asked = w.asked();
    let sent = asked
        .iter()
        .any(|(_, q, _)| q.contains("relApplicationToPlatform"));
    assert!(!sent);
}

// Scenario: Happy path — every row of the mapping
// Scenario: Happy path — nothing but reads
// spec: ordin-desktop/components/LeanixImport#LXI-4
// spec: ordin-desktop/components/LeanixImport#LXI-5
// spec: ordin-desktop/components/LeanixImport#LXI-6
// spec: ordin-desktop/components/LeanixImport#LXI-9
#[tokio::test]
async fn every_row_of_the_mapping() {
    // One Fact Sheet of each type, and a second one of those that are joined to their own kind.
    let id = |t: &str, n: usize| {
        let kind = TYPES.iter().position(|(name, _)| *name == t).unwrap();
        uid(u32::try_from(kind).unwrap() + 1, n)
    };
    let mut sheets: Vec<Value> = TYPES
        .iter()
        .map(|(t, _)| sheet(t, &id(t, 1), &format!("The {t}")))
        .collect();
    for t in [APP, "ITComponent", "BusinessCapability", "Organization"] {
        sheets.push(sheet(t, &id(t, 2), &format!("Second {t}")));
    }
    // Read on, relation, other end; and the row it gives.
    let rows = [
        (
            APP,
            "relApplicationToBusinessCapability",
            "BusinessCapability",
            "supports",
            true,
        ),
        (
            APP,
            "relApplicationToITComponent",
            "ITComponent",
            "uses",
            true,
        ),
        (
            APP,
            "relApplicationToDataObject",
            "DataObject",
            "accesses",
            true,
        ),
        (
            APP,
            "relProviderApplicationToInterface",
            "Interface",
            "provided_by",
            false,
        ),
        (
            APP,
            "relConsumerApplicationToInterface",
            "Interface",
            "consumed_by",
            false,
        ),
        (APP, "relToRequires", APP, "depends_on", true),
        (APP, "relToSuccessor", APP, "replaces", false),
        (
            "ITComponent",
            "relToRequires",
            "ITComponent",
            "depends_on",
            true,
        ),
        (
            "ITComponent",
            "relToSuccessor",
            "ITComponent",
            "replaces",
            false,
        ),
        (
            "Interface",
            "relInterfaceToDataObject",
            "DataObject",
            "carries",
            true,
        ),
        (
            "ITComponent",
            "relITComponentToProvider",
            "Provider",
            "provides",
            false,
        ),
        (
            "ITComponent",
            "relITComponentToTechnologyStack",
            "TechnicalStack",
            "groups",
            false,
        ),
    ];
    let mut want = Vec::new();
    for (n, (on, relation, other, kind, this_first)) in rows.into_iter().enumerate() {
        let (this, that) = (id(on, 1), id(other, if on == other { 2 } else { 1 }));
        let found = sheets
            .iter_mut()
            .find(|s| s["id"] == this.as_str())
            .unwrap();
        found[relation] = list(&[(uid(99, n), that.clone())]);
        let (from, to) = if this_first {
            (this, that)
        } else {
            (that, this)
        };
        want.push((item(&uid(99, n)), kind.to_owned(), item(&from), item(&to)));
    }
    for t in ["BusinessCapability", "Organization", APP] {
        let found = sheets.iter_mut().find(|s| s["id"] == id(t, 2).as_str());
        found.unwrap()["relToParent"] = list(&[(uid(98, 1), id(t, 1))]);
    }
    let app = &mut sheets[0];
    app["name"] = json!("  Billing  ");
    app["description"] = json!("Sends invoices.");
    app["businessCriticality"] = json!("missionCritical");
    app["technicalSuitability"] = json!("unreasonable");
    app["lifecycle"] = json!({ "phases": [{ "phase": "plan", "startDate": null }, { "phase": "phaseIn", "startDate": "2024-06-01" }] });

    let w = World::new(sheets).await;
    let choices = w.import.choices(w.at).await.unwrap();
    assert_eq!(choices.workspace.as_deref(), Some("AcmeWs"));
    let types: Vec<CoreType> = choices.types.iter().map(|t| t.core_type).collect();
    assert_eq!(types, TYPES.map(|(_, t)| t));
    let read = w.bring(&types).await;
    assert_eq!(
        (read.preview.added, read.preview.refused_total),
        (27, 0),
        "{read:?}"
    );
    let register = &w.rig.service;
    for (t, core_type) in TYPES {
        let found = register.get(Tier::Local, item(&id(t, 1))).await.unwrap();
        assert_eq!(found.element.element.core_type, core_type);
    }
    let sql = "SELECT json_array(id, rel_kind, rel_from, rel_to) FROM register_items WHERE item_kind = 'relation' ORDER BY id";
    let got: Vec<String> = sqlx::query_scalar(sql)
        .fetch_all(w.rig.store.sqlite().unwrap())
        .await
        .unwrap();
    want.sort_by_key(|(id, ..)| id.to_string());
    let want: Vec<String> = want.iter().map(|w| json!(w).to_string()).collect();
    assert_eq!(got, want);

    let app = register.get(Tier::Local, item(&id(APP, 1))).await.unwrap();
    let relation = &app.relations[0].relation;
    assert_eq!(relation.description, "D");
    assert_eq!(relation.valid_from.unwrap().to_string(), "2026-01-01");
    let app = serde_json::to_value(app.element.element).unwrap();
    assert_eq!(app["name"], "Billing");
    assert_eq!(app["criticality"], "mission_critical");
    assert_eq!(app["technical_fit"], "insufficient");
    assert_eq!(
        app["lifecycle"],
        json!([{ "phase": "phase_in", "start": "2024-06-01" }])
    );
    for t in ["BusinessCapability", "Organization"] {
        let child = register.get(Tier::Local, item(&id(t, 2))).await.unwrap();
        assert_eq!(child.element.element.parent, Some(item(&id(t, 1))));
    }
    assert_eq!(
        not_brought(&read, NotBroughtWhy::ParentHasNoPlace),
        [(APP, 1)]
    );

    // Every request was a read, and the types that are here are chosen the next time.
    for (_, sent, _) in w.asked() {
        assert!(
            !sent.contains("mutation") && !sent.contains("integration"),
            "{sent}"
        );
    }
    let again = w.read(&[CoreType::Application]).await.unwrap();
    assert_eq!((again.preview.added, again.preview.changed), (0, 0));
    assert_eq!(again.preview.gone, []);
    let choices = w.import.choices(w.at).await.unwrap();
    assert!(choices.types.iter().all(|t| t.chosen));
}

// spec: ordin-desktop/components/LeanixImport#LXI-1
#[tokio::test]
async fn the_choices_at_first_and_later() {
    let w = World::new(apps(1)).await;
    let chosen = |c: ordin_leanix_import::LeanixChoices| -> Vec<CoreType> {
        let chosen = c.types.into_iter().filter(|t| t.chosen);
        chosen.map(|t| t.core_type).collect()
    };
    let first = w.import.choices(w.at).await.unwrap();
    assert!(!first.needs_sign_in);
    assert_eq!(chosen(first).len(), 4);
    assert!(w.asked().is_empty(), "no network call");
    w.bring(&[CoreType::Application]).await;
    let later = w.import.choices(w.at).await.unwrap();
    assert_eq!(chosen(later), [CoreType::Application]);
    let access = w.env.identity.leanix_access().await.unwrap().unwrap();
    w.env.identity.sign_out(access.credential_id).await.unwrap();
    w.env.adapter.forget_session().await.unwrap();
    let away = w.import.choices(w.at).await.unwrap();
    assert_eq!((away.workspace.as_deref(), away.types.len()), (None, 11));
    let refused = w.read(&[CoreType::Application]).await.unwrap_err();
    assert_eq!(refused.code, "LEANIX_NOT_CONNECTED");
}

// Scenario: Happy path — what has no place is counted
// Scenario: Edge case — a value LeanIX was given by its owners
// spec: ordin-desktop/components/LeanixImport#LXI-4
// spec: ordin-desktop/components/LeanixImport#LXI-5
// spec: ordin-desktop/components/LeanixImport#LXI-8
#[tokio::test]
async fn what_has_no_place_is_counted() {
    let mut sheets = apps(3);
    sheets.extend((0..12).map(|n| sheet("Contract", &uid(50, n), "C")));
    sheets[0]["businessCriticality"] = json!("platinum");
    sheets[1]["name"] = json!("é".repeat(201));
    sheets[2]["relApplicationToITComponent"] = list(&[(uid(99, 1), uid(3, 7))]);
    let w = World::new(sheets).await;
    w.change(|s| s.model["data"]["factSheets"]["Contract"] = json!({ "fields": {} }));
    let types = [CoreType::Application, CoreType::Process];
    let read = w.bring(&types).await;
    assert_eq!(
        not_brought(&read, NotBroughtWhy::TypeHasNoPlace),
        [("Contract", 12)]
    );
    let unknown = not_brought(&read, NotBroughtWhy::ValueUnknown);
    assert_eq!(unknown, [("businessCriticality", 1)]);
    assert_eq!(not_brought(&read, NotBroughtWhy::Shortened), [("name", 1)]);
    let away = not_brought(&read, NotBroughtWhy::OtherEndNotHere);
    assert_eq!(away, [("relApplicationToITComponent", 1)]);
    assert_eq!((read.preview.added, read.preview.refused_total), (3, 1));
    let first = w
        .rig
        .service
        .get(Tier::Local, item(&uid(1, 0)))
        .await
        .unwrap();
    // What was not supplied is not said to differ either.
    let first = serde_json::to_value(first).unwrap();
    assert_eq!(first["element"]["element"]["criticality"], "none");
    assert_eq!(first["sources"][0]["differs"], json!([]));

    // A type this LeanIX does not have.
    w.change(|s| {
        s.model["data"]["factSheets"]
            .as_object_mut()
            .unwrap()
            .remove("Platform");
    });
    let read = w.read(&[CoreType::Platform, CoreType::Application]).await;
    let read = read.unwrap();
    let missing = not_brought(&read, NotBroughtWhy::TypeNotInLeanix);
    assert_eq!(missing, [("Platform", 0)]);
    let only = w.read(&[CoreType::Platform]).await.unwrap_err();
    assert_eq!(only.code, "LXI_NOTHING_CHOSEN");
}

// Scenario: Edge case — a page that is too large
// Scenario: Edge case — a long relation list
// Scenario: Edge case — relation dates are not known to this LeanIX
// spec: ordin-desktop/components/LeanixImport#LXI-3
#[tokio::test]
async fn a_leanix_that_answers_in_smaller_parts() {
    let mut sheets = apps(600);
    let ends: Vec<_> = (0..120).map(|n| (uid(99, n), uid(3, n))).collect();
    sheets[7]["relApplicationToITComponent"] = list(&ends);
    sheets.extend((0..120).map(|n| sheet("ITComponent", &uid(3, n), &format!("C{n}"))));
    let w = World::new(sheets).await;
    w.ways(|ways| {
        (ways.page_max, ways.list_max, ways.refuses_dates) = (Some(250), Some(100), true)
    });
    let types = [CoreType::Application, CoreType::ItComponent];
    let read = w.read(&types).await.unwrap();
    assert_eq!(read.preview.added, 600 + 120 + 120);
    let asked = w.asked();
    let sizes = |t: &str| -> Vec<(u64, bool)> {
        asked
            .iter()
            .filter(|(_, q, v)| q.contains("BulkPage") && v["filter"].to_string().contains(t))
            .map(|(_, q, v)| (v["first"].as_u64().unwrap(), q.contains("activeFrom")))
            .collect()
    };
    // Once with the dates, until LeanIX refused them, and never again.
    let app = sizes("Application");
    let part = (250, false);
    assert_eq!(app, [(500, true), (500, false), part, part, part]);
    assert!(sizes("ITComponent").iter().all(|(_, dates)| !dates));
    let lists = asked
        .iter()
        .filter(|(_, q, _)| q.contains("query BulkRelation("));
    let firsts: Vec<&Value> = lists.map(|(_, _, v)| &v["first"]).collect();
    assert_eq!(firsts, [120]);
}

// Scenario: Edge case — a Fact Sheet moves between pages
// Scenario: Edge case — the question by id is answered with something else
// spec: ordin-desktop/components/LeanixImport#LXI-7
#[tokio::test]
async fn what_is_gone_is_asked_for_by_id() {
    let w = World::new(apps(5)).await;
    let types = [CoreType::Application];
    w.bring(&types).await;
    w.ways(|ways| ways.hidden = HashSet::from([uid(1, 2)]));
    let read = w.read(&types).await.unwrap();
    assert_eq!((read.preview.gone_elements, read.preview.same), (0, 5));
    // It is really gone.
    w.change(|s| {
        s.sheets.get_mut(APP).unwrap().remove(2);
    });
    let read = w.read(&types).await.unwrap();
    assert_eq!(read.preview.gone_elements, 1);
    assert_eq!(read.preview.gone[0].id, item(&uid(1, 2)));
    w.ways(|ways| ways.answers_other = true);
    let read = w.read(&types).await.unwrap();
    assert_eq!((read.preview.gone_elements, read.preview.same), (0, 4));
    let picks = ConnectorPicks {
        delete_gone: Pick::All,
        ..Default::default()
    };
    let done = w
        .rig
        .service
        .apply_change_set(read.preview.import_id, picks);
    assert_eq!(done.await.unwrap().deleted, 0);
}

// Scenario: Edge case — the pace
// spec: ordin-desktop/components/LeanixImport#LXI-3
#[tokio::test]
async fn the_pace() {
    let w = World::new(apps(475)).await;
    w.ways(|ways| ways.page_max = Some(25));
    w.read(&[CoreType::Application]).await.unwrap();
    let asked = w.asked();
    assert!(pages(&asked) >= 20, "{}", pages(&asked));
    for two in asked.windows(2) {
        // The stand-in notes when a request arrives, which may be a little late.
        let apart = two[1].0 - two[0].0;
        assert!(apart >= Duration::from_millis(190), "{apart:?}");
    }
}

// Scenario: Error path — LeanIX asks to wait
// spec: ordin-desktop/components/LeanixImport#LXI-3
#[tokio::test]
async fn leanix_asks_to_wait() {
    let w = World::new(apps(501)).await;
    w.ways(|ways| ways.wait_first = Some(5));
    let read = w.read(&[CoreType::Application]).await.unwrap();
    assert_eq!(read.preview.added, 501);
    let asked = w.asked();
    let longest = asked.windows(2).map(|two| two[1].0 - two[0].0).max();
    assert!(longest.unwrap() >= Duration::from_secs(5), "{longest:?}");
}

// Scenario: Error path — the sign-in ends while reading
// spec: ordin-desktop/components/LeanixImport#LXI-3
#[tokio::test]
async fn the_sign_in_ends_while_reading() {
    let w = World::new(apps(5)).await;
    w.ways(|ways| ways.refuses_pass = true);
    let before = rows_of(&w.rig.store, FIRST).await;
    let ended = w.read(&[CoreType::Application]).await.unwrap_err();
    assert_eq!(ended.code, "LEANIX_SIGN_IN_NEEDED");
    assert_eq!(w.import.progress(), None);
    assert_eq!(rows_of(&w.rig.store, FIRST).await, before);
    assert!(w.import.choices(w.at).await.unwrap().needs_sign_in);
}

async fn until(w: &World, seen: impl Fn(LeanixProgress) -> bool) {
    let limit = Instant::now() + Duration::from_secs(20);
    while !w.import.progress().is_some_and(&seen) {
        assert!(Instant::now() < limit, "{:?}", w.import.progress());
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

// Scenario: Error path — stopped
// Scenario: Error path — a second read
// Scenario: Error path — no type chosen
// spec: ordin-desktop/components/LeanixImport#LXI-2
// spec: ordin-desktop/components/LeanixImport#LXI-3
#[tokio::test(flavor = "multi_thread")]
async fn stopped_a_second_read_and_no_type() {
    let w = Arc::new(World::new(apps(3_000)).await);
    let before = rows_of(&w.rig.store, FIRST).await;
    assert_eq!(w.read(&[]).await.unwrap_err().code, "LXI_NOTHING_CHOSEN");
    assert!(w.asked().is_empty());
    w.import.stop();

    let reading = tokio::spawn({
        let w = w.clone();
        async move { w.read(&[CoreType::Application]).await }
    });
    until(&w, |p| p.read >= 1_500).await;
    let progress = w.import.progress().unwrap();
    assert_eq!(
        (progress.core_type, progress.total),
        (CoreType::Application, 3_000)
    );
    let second = w.read(&[CoreType::Application]).await.unwrap_err();
    assert_eq!((second.code, second.retryable), ("LXI_BUSY", true));
    assert!(!reading.is_finished(), "the first goes on");
    w.import.stop();
    let stopped = reading.await.unwrap().unwrap_err();
    assert_eq!(stopped.code, "LXI_STOPPED");
    assert_eq!(w.import.progress(), None);
    assert_eq!(rows_of(&w.rig.store, FIRST).await, before);
    let whole = w.read(&[CoreType::Application]).await.unwrap();
    assert_eq!(whole.preview.added, 3_000);
}

// spec: ordin-desktop/components/LeanixImport#LXI-3
#[tokio::test]
async fn too_many_rows_and_too_much_time() {
    let types = [CoreType::Application];
    let w = World::limited(apps(20), Some((19, Duration::from_secs(60)))).await;
    let much = w.read(&types).await.unwrap_err();
    assert_eq!((much.code, much.retryable), ("LXI_TOO_LARGE", false));
    let w = World::limited(apps(20), Some((100, Duration::from_millis(300)))).await;
    w.ways(|ways| ways.delay = Duration::from_millis(250));
    let long = w.read(&types).await.unwrap_err();
    assert_eq!((long.code, long.retryable), ("LXI_TIMED_OUT", true));
}

// A reply without the two parts of a data model.
// spec: ordin-desktop/components/LeanixImport#LXI-2
#[tokio::test]
async fn a_data_model_that_cannot_be_read() {
    let w = World::new(apps(1)).await;
    w.change(|s| s.model = json!({ "data": { "factSheets": [] } }));
    let refused = w.read(&[CoreType::Application]).await.unwrap_err();
    assert_eq!(refused.code, "LEANIX_RESPONSE_INVALID");
}

/// Run alone: 5,000 Fact Sheets with 20,000 relations, the waiting between requests left out.
// spec: ordin-desktop/components/LeanixImport#LXI-8
#[tokio::test(flavor = "multi_thread")]
async fn a_leanix_of_the_large_register() {
    let mut sheets = apps(2_500);
    for (n, app) in sheets.iter_mut().enumerate() {
        let ends: Vec<_> = (0..8)
            .map(|m| (uid(99, n * 8 + m), uid(3, (n * 7 + m) % 2_500)))
            .collect();
        app["relApplicationToITComponent"] = list(&ends);
    }
    sheets.extend((0..2_500).map(|n| sheet("ITComponent", &uid(3, n), &format!("C{n}"))));
    let w = World::new(sheets).await;
    let start = Instant::now();
    let types = [CoreType::Application, CoreType::ItComponent];
    let read = w.read(&types).await.unwrap();
    let took = start.elapsed();
    let requests = u32::try_from(w.asked().len()).unwrap();
    println!("read and compared in {took:?} with {requests} requests");
    assert_eq!(read.preview.added, 25_000);
    let waiting = Duration::from_millis(200) * requests;
    assert!(
        took.saturating_sub(waiting) < Duration::from_secs(10),
        "{took:?}"
    );
}
