//! Register Runtime against PostgreSQL 18 in a test container (RegisterRuntime.md *Acceptance Criteria*
//! and *Error Table*). A real Remote API serves over the same database, so every member joins through a
//! real invitation and pairing, and every change set goes through the Team Server.

#[path = "../../ordin-remote-api/tests/support/mod.rs"]
mod remote;

use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use ordin_register_runtime::{RegisterRuntime, RegisterRuntimeError, ALL_CODES, PULL_PAGE};
use ordin_remote_api::TEAM_MAX_PAIRED_DESKTOPS;
use ordin_service_api::CallOrigin;
use ordin_team_server::{TeamServer, TeamServerConfig};
use ordin_types::domain::register::rules::declaration_id;
use ordin_types::domain::register::wire::{
    RegisterReadAnswer, RegisterReadOf, ReportAnswer, SharedChangeSet,
};
use ordin_types::domain::register::{RegisterChange, SharedRevision, TeamFunction, TeamRole, Tier};
use ordin_types::id::RegisterChangeId;
use ordin_types::{DesktopPairingId, RegisterItemId, TeamId};
use serde_json::{json, Value};

struct Rig {
    server: Arc<TeamServer>,
    runtime: RegisterRuntime,
    remote: remote::Server,
    team: TeamId,
    ana: DesktopPairingId,
    dir: std::path::PathBuf,
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn me(pairing: DesktopPairingId) -> CallOrigin {
    CallOrigin::PairedDesktop {
        desktop_pairing_id: pairing,
        computer_name: "ANA-MBP".into(),
    }
}

type Outcome<T> = Result<T, RegisterRuntimeError>;

impl Rig {
    /// A team "Platform" with the register function on and the member Ana.
    async fn new() -> Rig {
        let dir = std::env::temp_dir().join(format!("ordin-rrt-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        let remote = remote::Server::start_built(
            remote::Server::build_full(
                None,
                TEAM_MAX_PAIRED_DESKTOPS,
                50,
                vec![TeamServer::migrations(), RegisterRuntime::migrations()],
            )
            .await,
        )
        .await;
        let config = TeamServerConfig {
            retention_days: 400,
            file_store: dir.join("team-files"),
            max_file_bytes: 1024,
        };
        let pool = remote.store.postgres().cloned();
        let server = TeamServer::open(pool.clone(), config, remote.api.clone(), true, true)
            .await
            .expect("open the team server");
        let runtime = RegisterRuntime::new(pool.unwrap(), server.clone());
        server.register_function(runtime.policy());
        let team = server.create_team("Platform").await.unwrap();
        let mut rig = Rig {
            server,
            runtime,
            remote,
            team,
            ana: DesktopPairingId::new(),
            dir,
        };
        rig.ana = rig.join(TeamRole::Member).await;
        rig
    }

    async fn join(&self, role: TeamRole) -> DesktopPairingId {
        let invitation = self
            .server
            .invite(self.team, &CallOrigin::LocalScreens, role)
            .await
            .unwrap();
        let line = invitation.pairing_line.expect("a pairing line");
        let (status, body) = self
            .remote
            .pair_raw(line.rsplit(':').next().unwrap(), "Ana")
            .await;
        assert_eq!(status, 200, "{body}");
        DesktopPairingId::parse(body["result"]["desktop_pairing_id"].as_str().unwrap()).unwrap()
    }

    async fn publish_as(&self, by: DesktopPairingId, changes: Vec<Value>) -> Outcome<i64> {
        self.runtime
            .publish(
                self.team,
                &me(by),
                SharedChangeSet {
                    id: RegisterChangeId::new(),
                    author: "Ana (ANA-MBP)".into(),
                    agent: None,
                    message: "Quarterly review".into(),
                    changes,
                },
            )
            .await
            .map(|revision| revision.0)
    }

    async fn publish(&self, changes: Vec<Value>) -> Outcome<i64> {
        self.publish_as(self.ana, changes).await
    }

    async fn read(&self, request: Value) -> Outcome<RegisterReadAnswer> {
        let request = serde_json::from_value(request).expect("a register read");
        self.runtime.read(self.team, &me(self.ana), request).await
    }

    async fn report(&self, key: &str, params: Value) -> Outcome<ReportAnswer> {
        let request = json!({ "report": { "tier": "shared", "key": key, "params": params } });
        match self.read(request).await?.answer {
            RegisterReadOf::Report(answer) => Ok(answer),
            other => panic!("{other:?}"),
        }
    }

    /// The names a search finds, in the order of their ids.
    async fn search(&self, narrowed: Value) -> Outcome<Vec<String>> {
        let mut request = json!({ "tier": "shared", "limit": 0 });
        request
            .as_object_mut()
            .unwrap()
            .extend(narrowed.as_object().unwrap().clone());
        match self.read(json!({ "search": request })).await?.answer {
            RegisterReadOf::Search(page) => {
                Ok(page.items.into_iter().map(|i| i.element.name).collect())
            }
            other => panic!("{other:?}"),
        }
    }

    async fn revision(&self) -> i64 {
        sqlx::query_scalar("SELECT revision FROM team_core.team_revisions WHERE team_id = $1")
            .bind(self.team.0)
            .fetch_one(self.server.pool())
            .await
            .unwrap()
    }

    /// Puts the team at `revision`, as if other functions had published that often.
    async fn at_revision(&self, revision: i64) {
        sqlx::query("UPDATE team_core.team_revisions SET revision = $2 WHERE team_id = $1")
            .bind(self.team.0)
            .bind(revision)
            .execute(self.server.pool())
            .await
            .unwrap();
    }

    async fn count(&self, table: &str) -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM register_runtime.{table}"
        )))
        .fetch_one(self.server.pool())
        .await
        .unwrap()
    }
}

/// An upsert of an element; answers its id beside the change.
fn element(core_type: &str, name: &str, more: Value) -> (RegisterItemId, Value) {
    let id = RegisterItemId::new();
    (id, element_at(id, core_type, name, more, None))
}

fn element_at(
    id: RegisterItemId,
    core_type: &str,
    name: &str,
    more: Value,
    base: Option<i64>,
) -> Value {
    let mut element = json!({ "id": id, "core_type": core_type, "name": name });
    element
        .as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    json!({ "op": "upsert_element", "element": element, "base": base })
}

fn relation(kind: &str, from: RegisterItemId, to: RegisterItemId) -> (RegisterItemId, Value) {
    let id = RegisterItemId::new();
    let relation = json!({ "id": id, "kind": kind, "from": from, "to": to });
    (
        id,
        json!({ "op": "upsert_relation", "relation": relation, "base": null }),
    )
}

fn figure<'a>(answer: &'a ReportAnswer, key: &str) -> &'a Value {
    let found = answer.figures.iter().find(|f| f.key == key);
    &found
        .unwrap_or_else(|| panic!("figure {key} in {:?}", answer.figures))
        .value
}

// Scenario: Happy path — publish and read back.
// spec: ordin-desktop/components/RegisterRuntime#register_shared.publish
#[tokio::test(flavor = "multi_thread")]
async fn publish_and_read_back() {
    let rig = Rig::new().await;
    rig.at_revision(40).await;
    let (a, one) = element("application", "Billing", json!({}));
    let (_, two) = element("application", "Payments", json!({}));
    let (c, three) = element("business_capability", "Invoicing", json!({}));
    let (r, link) = relation("supports", a, c);
    assert_eq!(rig.publish(vec![link, one, two, three]).await, Ok(41));

    // A search states its tier and revision, and so does each of the items.
    let all = json!({ "search": { "tier": "shared", "limit": 0 } });
    let found = rig.read(all).await.unwrap();
    assert_eq!(
        (found.tier, found.revision),
        (Tier::Shared, SharedRevision(41))
    );
    let RegisterReadOf::Search(page) = found.answer else {
        panic!()
    };
    assert_eq!(page.items.len(), 3);
    for item in &page.items {
        assert_eq!(
            (item.tier, item.revision),
            (Tier::Shared, Some(SharedRevision(41)))
        );
    }

    let answer = rig.read(json!({ "get": { "id": a } })).await.unwrap();
    assert_eq!(
        (answer.tier, answer.revision),
        (Tier::Shared, SharedRevision(41))
    );
    let RegisterReadOf::Get(detail) = answer.answer else {
        panic!()
    };
    assert_eq!(detail.element.element.name, "Billing");
    assert_eq!(detail.element.tier, Tier::Shared);
    assert_eq!(detail.element.revision, Some(SharedRevision(41)));
    assert_eq!(detail.element.meta, None);
    assert_eq!(detail.relations.len(), 1);
    assert_eq!(detail.relations[0].relation.id, r);
    assert_eq!(detail.relations[0].revision, Some(SharedRevision(41)));
    assert_eq!(
        rig.search(json!({})).await.unwrap(),
        ["Billing", "Payments", "Invoicing"]
    );
}

// Scenario: Edge case — a stale base refuses the whole change set.
// spec: ordin-desktop/components/RegisterRuntime#RRT_STALE_BASE
#[tokio::test(flavor = "multi_thread")]
async fn a_stale_base_refuses_the_whole_change_set() {
    let rig = Rig::new().await;
    rig.at_revision(39).await;
    let (e, create) = element("application", "E", json!({}));
    let (g, other) = element("application", "G", json!({}));
    assert_eq!(rig.publish(vec![create, other]).await, Ok(40));
    let theirs = element_at(
        e,
        "application",
        "E",
        json!({ "description": "Ben" }),
        Some(40),
    );
    assert_eq!(rig.publish(vec![theirs]).await, Ok(41));

    let mine = element_at(e, "application", "E mine", json!({}), Some(40));
    let (f, new) = element("application", "F", json!({}));
    let clean = element_at(g, "application", "G mine", json!({}), Some(40));
    let refused = rig.publish(vec![new, clean, mine]).await.unwrap_err();
    assert_eq!(refused.code, "RRT_STALE_BASE");
    assert!(!refused.retryable);
    assert_eq!(refused.conflicts, [e]);
    // Nothing of the set was applied.
    assert_eq!(rig.revision().await, 41);
    assert_eq!(rig.search(json!({})).await.unwrap(), ["E", "G"]);
    let missing = rig.read(json!({ "get": { "id": f } })).await.unwrap_err();
    assert_eq!(missing.code, "RRT_NOT_FOUND");

    // The other ways a base is not the shared one.
    let cases = [
        (e, element_at(e, "application", "E", json!({}), None)),
        (f, element_at(f, "application", "F", json!({}), Some(41))),
        (f, json!({ "op": "delete", "id": f, "base": 41 })),
        (g, json!({ "op": "delete", "id": g, "base": 41 })),
    ];
    for (id, change) in cases {
        let refused = rig.publish(vec![change.clone()]).await.unwrap_err();
        assert_eq!(
            (refused.code, refused.conflicts),
            ("RRT_STALE_BASE", vec![id]),
            "{change}"
        );
    }
}

/// Two change sets on the same item at the same time: one applies and one is refused.
#[tokio::test(flavor = "multi_thread")]
async fn two_publishes_of_one_item_at_once() {
    let rig = Rig::new().await;
    let (e, create) = element("application", "E", json!({}));
    assert_eq!(rig.publish(vec![create]).await, Ok(1));
    let change = |name: &str| vec![element_at(e, "application", name, json!({}), Some(1))];
    let (one, two) = tokio::join!(rig.publish(change("one")), rig.publish(change("two")));
    let (won, lost) = if one.is_ok() { (one, two) } else { (two, one) };
    assert_eq!(won, Ok(2));
    assert_eq!(lost.unwrap_err().code, "RRT_STALE_BASE");
}

// Scenario: Error path — a reader may not publish.
#[tokio::test(flavor = "multi_thread")]
async fn a_reader_reads_and_may_not_publish() {
    let rig = Rig::new().await;
    let reader = rig.join(TeamRole::Reader).await;
    let (_, change) = element("application", "Billing", json!({}));
    let refused = rig.publish_as(reader, vec![change]).await.unwrap_err();
    assert_eq!(refused.code, "TSRV_ROLE_REFUSED");
    assert_eq!(rig.count("items").await, 0);
    let page = rig
        .runtime
        .pull(rig.team, &me(reader), SharedRevision(0), None)
        .await
        .unwrap();
    assert!(page.items.is_empty());
    // Someone who is not in the team reads nothing.
    let stranger = me(DesktopPairingId::new());
    let refused = rig
        .runtime
        .pull(rig.team, &stranger, SharedRevision(0), None)
        .await
        .unwrap_err();
    assert_eq!(refused.code, "TSRV_NOT_A_MEMBER");
}

/// `setup functions off register`: publish, pull and read answer the function's own refusal.
#[tokio::test(flavor = "multi_thread")]
async fn the_function_switched_off_answers_every_command() {
    let rig = Rig::new().await;
    rig.server
        .set_function(TeamFunction::Register, false)
        .await
        .unwrap();
    let (_, change) = element("application", "Billing", json!({}));
    assert_eq!(
        rig.publish(vec![change]).await.unwrap_err().code,
        "TSRV_FUNCTION_OFF"
    );
    assert_eq!(
        rig.search(json!({})).await.unwrap_err().code,
        "TSRV_FUNCTION_OFF"
    );
    let pull = rig
        .runtime
        .pull(rig.team, &me(rig.ana), SharedRevision(0), None)
        .await;
    assert_eq!(pull.unwrap_err().code, "TSRV_FUNCTION_OFF");
}

// Scenario: Pull returns deletions.
// spec: ordin-desktop/components/RegisterRuntime#register_shared.pull
#[tokio::test(flavor = "multi_thread")]
async fn a_pull_returns_deletions_with_the_relations_they_took_along() {
    let rig = Rig::new().await;
    rig.at_revision(43).await;
    let (e, one) = element("application", "E", json!({}));
    let (f, two) = element("application", "F", json!({}));
    let (r, link) = relation("depends_on", e, f);
    assert_eq!(rig.publish(vec![one, two, link]).await, Ok(44));
    let gone = json!({ "op": "delete", "id": e, "base": 44 });
    assert_eq!(rig.publish(vec![gone]).await, Ok(45));

    let pull = |since: i64| {
        let runtime = &rig.runtime;
        let (team, ana) = (rig.team, me(rig.ana));
        async move { runtime.pull(team, &ana, SharedRevision(since), None).await }
    };
    let page = pull(44).await.unwrap();
    assert_eq!((page.revision, &page.next), (SharedRevision(45), &None));
    let mut deleted: Vec<RegisterItemId> = page
        .items
        .iter()
        .map(|item| {
            assert_eq!(item.revision, SharedRevision(45));
            match item.change {
                RegisterChange::Delete { id, base } => {
                    assert_eq!(base, SharedRevision(45));
                    id
                }
                ref other => panic!("{other:?}"),
            }
        })
        .collect();
    deleted.sort();
    let mut want = vec![e, r];
    want.sort();
    assert_eq!(deleted, want);
    assert_eq!(pull(43).await.unwrap().items.len(), 3);
    assert!(pull(45).await.unwrap().items.is_empty());

    // A deleted item is in no read, and is published again on top of its deletion.
    assert_eq!(rig.search(json!({})).await.unwrap(), ["F"]);
    for request in [
        json!({ "get": { "id": e } }),
        json!({ "history": { "id": e } }),
        json!({ "neighbours": { "tier": "shared", "id": e, "direction": "both", "depth": 1 } }),
    ] {
        assert_eq!(
            rig.read(request.clone()).await.unwrap_err().code,
            "RRT_NOT_FOUND",
            "{request}"
        );
    }
    let back = element_at(e, "application", "E again", json!({}), Some(45));
    assert_eq!(rig.publish(vec![back]).await, Ok(46));
    assert_eq!(rig.search(json!({})).await.unwrap(), ["E again", "F"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pull_of_more_than_one_page_has_every_item_once() {
    let rig = Rig::new().await;
    let count = PULL_PAGE * 2 + 7;
    let changes: Vec<Value> = (0..count)
        .map(|n| element("application", &format!("A{n}"), json!({})).1)
        .collect();
    assert_eq!(rig.publish(changes).await, Ok(1));
    let mut seen = std::collections::HashSet::new();
    let (mut cursor, mut pages) = (None, Vec::new());
    loop {
        let page = rig
            .runtime
            .pull(rig.team, &me(rig.ana), SharedRevision(0), cursor.as_deref())
            .await
            .unwrap();
        pages.push(page.items.len());
        for item in &page.items {
            let RegisterChange::UpsertElement { element, base } = &item.change else {
                panic!()
            };
            assert_eq!(*base, Some(SharedRevision(1)));
            assert!(seen.insert(element.id));
        }
        cursor = page.next;
        if cursor.is_none() {
            break;
        }
    }
    assert_eq!(pages, [PULL_PAGE, PULL_PAGE, 7]);
    assert_eq!(seen.len(), count);
    let refused = rig
        .runtime
        .pull(rig.team, &me(rig.ana), SharedRevision(0), Some("next"))
        .await;
    assert_eq!(refused.unwrap_err().code, "SVC_INPUT_INVALID");
}

// Scenario: The dependency impact report runs on the shared tier.
#[tokio::test(flavor = "multi_thread")]
async fn the_dependency_impact_report_runs_on_the_shared_tier() {
    let rig = Rig::new().await;
    let (a, one) = element(
        "application",
        "A",
        json!({ "criticality": "mission_critical" }),
    );
    let (b, two) = element("application", "B", json!({}));
    let (_, link) = relation("depends_on", a, b);
    assert_eq!(rig.publish(vec![one, two, link]).await, Ok(1));
    let report = rig
        .report("dependency_impact", json!({ "id": a }))
        .await
        .unwrap();
    assert_eq!(
        (report.tier, report.revision),
        (Tier::Shared, Some(SharedRevision(1)))
    );
    let downstream = &figure(&report, "downstream")["rows"];
    assert_eq!(downstream[0]["id"], json!(b));
    assert_eq!(downstream[0]["single_point_of_failure"], json!(true));
    let points = &figure(&report, "single_points_of_failure")["rows"];
    assert_eq!(
        (&points[0]["id"], &points[0]["via"]),
        (&json!(b), &json!(a))
    );
    let unknown = RegisterItemId::new();
    for (params, code) in [
        (json!({ "id": unknown }), "RRT_NOT_FOUND"),
        (json!({ "id": a, "steps": 7 }), "RGS_REPORT_PARAM"),
    ] {
        let refused = rig.report("dependency_impact", params).await;
        assert_eq!(refused.unwrap_err().code, code);
    }
}

/// The twelve reports of the local tier, each at the tier `shared` with the revision it was read at; the
/// radar and the portfolio for a past date show the elements as they were.
// spec: ordin-desktop/components/RegisterRuntime#register_shared.read
#[tokio::test(flavor = "multi_thread")]
async fn the_twelve_reports_answer_at_the_shared_revision() {
    let rig = Rig::new().await;
    let radar = |ring: &str| json!({ "radar_ring": ring, "radar_quadrant": "tools", "criticality": "high" });
    let (x, component) = element("it_component", "X", radar("trial"));
    let (cap, capability) = element(
        "business_capability",
        "Invoicing",
        json!({ "maturity_current": "L2", "maturity_target": "L4", "maturity_assessed_on": "2026-01-10" }),
    );
    let (app, billing) = element(
        "application",
        "Billing",
        json!({ "lifecycle": [{ "phase": "active", "start": "2020-01-01" }], "business_fit": "adequate", "technical_fit": "poor" }),
    );
    let (app2, ledger) = element("application", "Ledger", json!({}));
    let (goal, objective) = element("objective", "Grow", json!({}));
    let (work, initiative) = element(
        "initiative",
        "Renew",
        json!({ "start": "2026-02-01", "end": "2026-09-30" }),
    );
    let links = [
        relation("supports", app, cap).1,
        relation("supports", app2, cap).1,
        relation("uses", app, x).1,
        relation("contributes_to", work, goal).1,
        relation("changes", work, app).1,
    ];
    let mut set = vec![
        component, capability, billing, ledger, objective, initiative,
    ];
    set.extend(links);
    assert_eq!(rig.publish(set).await, Ok(1));
    // The first revision was written ten days ago; today the component moved in.
    let past: DateTime<Utc> = Utc::now() - Duration::days(10);
    sqlx::query("UPDATE register_runtime.items SET at = $1")
        .bind(past)
        .execute(rig.server.pool())
        .await
        .unwrap();
    let moved = element_at(x, "it_component", "X", radar("adopt"), Some(1));
    let renewed = element_at(
        app,
        "application",
        "Billing",
        json!({ "business_fit": "adequate", "technical_fit": "excellent" }),
        Some(1),
    );
    assert_eq!(rig.publish(vec![moved, renewed]).await, Ok(2));

    let day = |ago: i64| (Utc::now() - Duration::days(ago)).date_naive().to_string();
    let year = json!({ "from": "2026-01-01", "to": "2026-12-31" });
    let answers = [
        ("inventory", json!({})),
        ("completeness", json!({})),
        ("landscape", json!({})),
        ("changes", json!({ "from": 1, "to": 2 })),
        ("lifecycle_horizon", json!({ "months": 12 })),
        ("radar", json!({})),
        ("roadmap", year),
        ("maturity_gap", json!({})),
        ("dependency_impact", json!({ "id": app })),
        ("duplication", json!({})),
        ("technology_overlap", json!({})),
        ("portfolio", json!({})),
        (
            "matrix",
            json!({ "rows": "application", "columns": "business_capability" }),
        ),
    ];
    let mut reports = std::collections::HashMap::new();
    for (key, params) in answers {
        let report = rig
            .report(key, params)
            .await
            .unwrap_or_else(|e| panic!("{key}: {e:?}"));
        assert_eq!(
            (report.tier, report.revision),
            (Tier::Shared, Some(SharedRevision(2))),
            "{key}"
        );
        assert!(!report.figures.is_empty(), "{key}");
        for figure in &report.figures {
            assert_eq!(figure.drill_down.tier, Tier::Shared, "{key} {}", figure.key);
        }
        reports.insert(key, report);
    }
    assert_eq!(figure(&reports["changes"], "edited")["count"], json!(2));
    let invest = &figure(&reports["portfolio"], "invest")["rows"];
    assert_eq!(
        (&invest[0]["id"], &invest[0]["capabilities"]),
        (&json!(app), &json!(1))
    );
    assert_eq!(
        figure(&reports["portfolio"], "not_assessed")["count"],
        json!(1)
    );
    assert_eq!(figure(&reports["matrix"], "cells")["count"], json!(2));
    assert_eq!(reports["duplication"].figures[0].key, cap.to_string());
    // The list behind a capability is its own applications, on this tier too.
    let behind = &reports["duplication"].figures[0].drill_down.filters;
    assert_eq!((behind.len(), behind[0].field.as_str()), (1, "id"));
    assert!(reports["roadmap"]
        .figures
        .iter()
        .any(|f| f.key == goal.to_string()));
    assert!(reports["radar"]
        .figures
        .iter()
        .any(|f| f.key == "tools.adopt"));

    // A past date: the component stood in its earlier ring; before the first publish, nowhere.
    let past = rig
        .report("radar", json!({ "as_of": day(5) }))
        .await
        .unwrap();
    assert_eq!(
        (past.tier, past.revision),
        (Tier::Shared, Some(SharedRevision(2)))
    );
    assert!(past.figures.iter().any(|f| f.key == "tools.trial"));
    assert!(!past.figures.iter().any(|f| f.key == "tools.adopt"));
    let portfolio = rig
        .report("portfolio", json!({ "as_of": day(5) }))
        .await
        .unwrap();
    let migrate = &figure(&portfolio, "migrate")["rows"];
    assert_eq!(
        (&migrate[0]["id"], &migrate[0]["capabilities"]),
        (&json!(app), &json!(1))
    );
    let earlier = rig
        .report("radar", json!({ "as_of": day(20) }))
        .await
        .unwrap();
    assert!(!earlier.figures.iter().any(|f| f.key.starts_with("tools.")));
    let compared = rig
        .report("radar", json!({ "compare_to": day(5) }))
        .await
        .unwrap();
    assert_eq!(
        figure(&compared, "tools.adopt")[0]["movement"],
        json!("moved_in")
    );

    let refused = rig.report("changes", json!({ "from": 2, "to": 1 })).await;
    assert_eq!(refused.unwrap_err().code, "RGS_REPORT_PARAM");
}

// Scenario Outline: The runtime checks relations against the same catalogue.
#[tokio::test(flavor = "multi_thread")]
async fn relations_are_checked_against_the_catalogue() {
    let rig = Rig::new().await;
    let cases = [
        ("supports", "application", "process", true),
        ("provides", "provider", "it_component", true),
        ("groups", "technical_stack", "it_component", true),
        ("carries", "interface", "data_object", true),
        ("owns", "application", "organisation", false),
    ];
    for (kind, from, to, accepted) in cases {
        let before = rig.revision().await;
        let (a, one) = element(from, "From", json!({}));
        let (b, two) = element(to, "To", json!({}));
        let (r, link) = relation(kind, a, b);
        let outcome = rig.publish(vec![one, two, link]).await;
        if accepted {
            assert_eq!(outcome, Ok(before + 1), "{kind}");
        } else {
            let refused = outcome.unwrap_err();
            assert_eq!(refused.code, "RRT_INVALID", "{kind}");
            assert_eq!(refused.items, [(r, "RGS_RELATION_NOT_ALLOWED")]);
            assert_eq!(rig.revision().await, before);
        }
    }
}

// Scenario: Error path — an invalid value refuses the change set; and every other rule of the model.
// spec: ordin-desktop/components/RegisterRuntime#RRT_INVALID
#[tokio::test(flavor = "multi_thread")]
async fn a_broken_rule_refuses_the_change_set_and_names_the_item() {
    let rig = Rig::new().await;
    let (a, one) = element("application", "A", json!({}));
    let (b, two) = element("application", "B", json!({}));
    let (parent, three) = element("business_capability", "Parent", json!({}));
    let (child, four) = element("business_capability", "Child", json!({ "parent": parent }));
    assert_eq!(rig.publish(vec![one, two, three, four]).await, Ok(1));
    let revision = 1;

    let id = RegisterItemId::new();
    let new = |core_type: &str, more: Value| element_at(id, core_type, "New", more, None);
    let cases = [
        (
            new("business_capability", json!({ "maturity_current": "L6" })),
            "RGS_CORE_FIELD_VALUE",
        ),
        (
            new("application", json!({ "business_fit": "good" })),
            "RGS_CORE_FIELD_VALUE",
        ),
        (new("spaceship", json!({})), "RGS_UNKNOWN_TYPE"),
        (
            new("application", json!({ "colour": "red" })),
            "RGS_UNKNOWN_FIELD",
        ),
        (
            new(
                "application",
                json!({ "extra": { "colour": { "kind": "string", "value": "red" } } }),
            ),
            "RGS_UNKNOWN_FIELD",
        ),
        (
            new("application", json!({ "radar_ring": "adopt" })),
            "RGS_CORE_FIELD_NOT_FOR_TYPE",
        ),
        (
            new(
                "initiative",
                json!({ "start": "2026-02-01", "end": "2026-01-01" }),
            ),
            "RGS_DATE_RANGE",
        ),
        (
            new("application", json!({ "parent": a })),
            "RGS_PARENT_NOT_ALLOWED",
        ),
        (
            new("organisation", json!({ "parent": parent })),
            "RGS_PARENT_NOT_ALLOWED",
        ),
        (
            new("organisation", json!({ "parent": id })),
            "RGS_PARENT_LOOP",
        ),
        (
            json!({ "op": "upsert_relation", "relation": { "id": id, "kind": "depends_on", "from": a, "to": a }, "base": null }),
            "RGS_RELATION_CARDINALITY",
        ),
        (
            json!({ "op": "upsert_relation", "relation": { "id": id, "kind": "depends_on", "from": a, "to": b, "valid_from": "2026-02-01", "valid_to": "2026-01-01" }, "base": null }),
            "RGS_VALIDITY",
        ),
    ];
    for (change, reason) in cases {
        let (_, fine) = element("application", "Fine", json!({}));
        let refused = rig.publish(vec![fine, change.clone()]).await.unwrap_err();
        assert_eq!(refused.code, "RRT_INVALID", "{change}");
        assert_eq!(refused.items, [(id, reason)], "{change}");
    }
    // A loop over two items, and an element that would change its type.
    let loops = element_at(
        parent,
        "business_capability",
        "Parent",
        json!({ "parent": child }),
        Some(revision),
    );
    let refused = rig.publish(vec![loops]).await.unwrap_err();
    assert_eq!(refused.items, [(parent, "RGS_PARENT_LOOP")]);
    let retyped = element_at(a, "process", "A", json!({}), Some(revision));
    let refused = rig.publish(vec![retyped]).await.unwrap_err();
    assert_eq!(refused.items, [(a, "RGS_CORE_FIELD_NOT_FOR_TYPE")]);
    assert_eq!(rig.revision().await, revision);
}

// spec: ordin-desktop/components/RegisterRuntime#RRT_RELATION_END_MISSING
#[tokio::test(flavor = "multi_thread")]
async fn a_relation_needs_both_ends_shared_or_in_the_set() {
    let rig = Rig::new().await;
    let (a, one) = element("application", "A", json!({}));
    assert_eq!(rig.publish(vec![one]).await, Ok(1));
    let (r, link) = relation("depends_on", a, RegisterItemId::new());
    let refused = rig.publish(vec![link]).await.unwrap_err();
    assert_eq!(refused.code, "RRT_RELATION_END_MISSING");
    assert_eq!(refused.items, [(r, "RGS_NOT_FOUND")]);
    // An end deleted by the same set is missing too.
    let (b, two) = element("application", "B", json!({}));
    let (r, link) = relation("depends_on", b, a);
    let gone = json!({ "op": "delete", "id": a, "base": 1 });
    let refused = rig.publish(vec![two, link, gone]).await.unwrap_err();
    assert_eq!(refused.items, [(r, "RGS_NOT_FOUND")]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_declared_field_may_be_used_from_its_own_change_set_on() {
    let rig = Rig::new().await;
    let decl = |label: &str, base: Option<i64>| {
        json!({ "op": "declare_field", "base": base, "decl": {
            "core_type": "application", "key": "seats", "label": label, "kind": "number", "enum_values": []
        }})
    };
    let seats = |n: u32| json!({ "extra": { "seats": { "kind": "number", "value": n } } });
    let (_, small) = element("application", "Small", seats(5));
    let (_, large) = element("application", "Large", seats(500));
    assert_eq!(
        rig.publish(vec![small, large, decl("Seats", None)]).await,
        Ok(1)
    );
    let over = |op: &str| json!({ "types": ["application"], "filters": [{ "field": "extra.seats", "op": op, "value": 100 }] });
    assert_eq!(rig.search(over("after")).await.unwrap(), ["Large"]);
    assert_eq!(rig.search(over("before")).await.unwrap(), ["Small"]);
    // One field has one id, so a second declaration of it meets the first.
    let refused = rig.publish(vec![decl("Users", None)]).await.unwrap_err();
    assert_eq!(refused.code, "RRT_STALE_BASE");
    assert_eq!(refused.conflicts, [declaration_id("application", "seats")]);
    assert_eq!(rig.publish(vec![decl("Users", Some(1))]).await, Ok(2));
    let mut wrong = decl("Users", Some(2));
    wrong["decl"]["kind"] = json!("enum");
    let refused = rig.publish(vec![wrong]).await.unwrap_err();
    assert_eq!(refused.code, "RRT_INVALID");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_that_names_no_item_or_one_twice_is_unreadable() {
    let rig = Rig::new().await;
    let (a, one) = element("application", "A", json!({}));
    let again = element_at(a, "application", "B", json!({}), None);
    for changes in [
        vec![one, again],
        vec![json!({ "op": "rename", "id": a })],
        vec![json!({ "op": "delete", "id": "x", "base": 1 })],
        vec![json!({ "op": "upsert_element", "element": { "name": "no id" } })],
    ] {
        let refused = rig.publish(changes.clone()).await.unwrap_err();
        assert_eq!(refused.code, "SVC_INPUT_INVALID", "{changes:?}");
    }
    assert_eq!(rig.revision().await, 0);
}

// Scenario: Error path — a relation written over an element.
// spec: ordin-desktop/components/RegisterRuntime#RRT-WR-6
#[tokio::test(flavor = "multi_thread")]
async fn an_item_keeps_its_kind() {
    let rig = Rig::new().await;
    let (a, one) = element("application", "Billing", json!({}));
    let (b, two) = element("it_component", "Queue", json!({}));
    // An element under the id a declaration would have.
    let decl =
        json!({ "core_type": "application", "key": "tier", "kind": "string", "label": "Tier" });
    let taken = ordin_types::domain::register::rules::declaration_id("application", "tier");
    let three = element_at(taken, "application", "Payroll", json!({}), None);
    let (r, link) = relation("uses", a, b);
    let at = rig.publish(vec![one, two, three, link]).await.unwrap();

    let over = |id: RegisterItemId| {
        json!({ "op": "upsert_relation", "base": at,
                "relation": { "id": id, "kind": "uses", "from": a, "to": b } })
    };
    let declared = json!({ "op": "declare_field", "decl": decl, "base": at });
    let element_over = element_at(r, "application", "Billing", json!({}), Some(at));
    for change in [over(b), declared, element_over] {
        let refused = rig.publish(vec![change.clone()]).await.unwrap_err();
        assert_eq!(refused.code, "RRT_INVALID", "{change}");
    }
    assert_eq!(rig.revision().await, at);
}

#[tokio::test(flavor = "multi_thread")]
async fn search_narrows_as_on_the_local_tier() {
    let rig = Rig::new().await;
    let (a, one) = element(
        "application",
        "Billing engine",
        json!({ "description": "Sends invoices", "tags": ["finance", "core"], "criticality": "high",
                "lifecycle": [{ "phase": "active", "start": "2020-01-01" }, { "phase": "phase_out", "start": "2099-01-01" }] }),
    );
    let (_, two) = element(
        "application",
        "Payroll",
        json!({ "tags": ["people"], "status": "archived" }),
    );
    let (_, three) = element("it_component", "Queue", json!({ "radar_ring": "hold" }));
    assert_eq!(rig.publish(vec![one, two, three]).await, Ok(1));
    let f = |field: &str, op: &str, value: Value| json!({ "types": ["application"], "filters": [{ "field": field, "op": op, "value": value }] });
    let cases: [(Value, &[&str]); 14] = [
        (json!({ "text": "invoices" }), &["Billing engine"]),
        (json!({ "text": "engine billing" }), &[]),
        (json!({ "types": ["it_component"] }), &["Queue"]),
        (json!({ "tag": "people" }), &["Payroll"]),
        (json!({ "phase": "active" }), &["Billing engine"]),
        (json!({ "status": "archived" }), &["Payroll"]),
        (json!({ "states": ["new"] }), &[]),
        (f("name", "equals", json!("Payroll")), &["Payroll"]),
        (f("name", "contains", json!("engine")), &["Billing engine"]),
        (
            f("criticality", "one_of", json!(["high", "low"])),
            &["Billing engine"],
        ),
        (f("tags", "contains", json!("core")), &["Billing engine"]),
        (f("tags", "one_of", json!(["people", "x"])), &["Payroll"]),
        (
            f("lifecycle.phase_out", "after", json!("2098-01-01")),
            &["Billing engine"],
        ),
        // Text of a statement is a value like any other.
        (f("name", "equals", json!("x' OR '1'='1")), &[]),
    ];
    for (narrowed, want) in cases {
        let got = rig.search(narrowed.clone()).await;
        assert_eq!(
            got.unwrap_or_else(|e| panic!("{narrowed}: {e:?}")),
            want,
            "{narrowed}"
        );
    }
    let refused = rig.search(f("colour", "equals", json!("red"))).await;
    assert_eq!(refused.unwrap_err().code, "RGS_FILTER_FIELD_UNKNOWN");
    let refused = rig.search(f("name", "before", json!("x"))).await;
    assert_eq!(refused.unwrap_err().code, "RGS_FILTER_OPERATOR");

    // Page by page.
    let page = |cursor: Value| {
        let search = json!({ "search": { "tier": "shared", "limit": 2, "cursor": cursor } });
        let rig = &rig;
        async move {
            match rig.read(search).await.unwrap().answer {
                RegisterReadOf::Search(page) => page,
                other => panic!("{other:?}"),
            }
        }
    };
    let first = page(Value::Null).await;
    assert_eq!(first.items.len(), 2);
    let second = page(json!(first.next_cursor.unwrap())).await;
    assert_eq!(second.items.len(), 1);
    assert_eq!(second.next_cursor, None);

    // The history of an edited item, by the revision that wrote each version.
    let edited = element_at(a, "application", "Billing", json!({}), Some(1));
    assert_eq!(rig.publish(vec![edited]).await, Ok(2));
    let RegisterReadOf::History(history) = rig
        .read(json!({ "history": { "id": a } }))
        .await
        .unwrap()
        .answer
    else {
        panic!()
    };
    let versions: Vec<(u32, &Value)> = history
        .versions
        .iter()
        .map(|v| (v.version, &v.body["name"]))
        .collect();
    assert_eq!(
        versions,
        [(1, &json!("Billing engine")), (2, &json!("Billing"))]
    );
    assert_eq!(
        history.versions[0].recorded_to,
        Some(history.versions[1].recorded_at)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn neighbours_stop_at_500_rows() {
    let rig = Rig::new().await;
    let (hub, one) = element("application", "Hub", json!({}));
    let mut changes = vec![one];
    for n in 0..501 {
        let (id, change) = element("it_component", &format!("C{n}"), json!({}));
        changes.push(change);
        changes.push(relation("uses", hub, id).1);
    }
    assert_eq!(rig.publish(changes).await, Ok(1));
    let neighbours = |direction: &str, depth: u8| json!({ "neighbours": { "tier": "shared", "id": hub, "direction": direction, "depth": depth, "kinds": ["uses"] } });
    let RegisterReadOf::Neighbours(answer) = rig.read(neighbours("out", 1)).await.unwrap().answer
    else {
        panic!()
    };
    assert_eq!((answer.relations.len(), answer.truncated), (500, true));
    assert_eq!(answer.elements.len(), 500);
    assert_eq!(answer.revision, Some(SharedRevision(1)));
    let RegisterReadOf::Neighbours(answer) = rig.read(neighbours("in", 3)).await.unwrap().answer
    else {
        panic!()
    };
    assert!(answer.relations.is_empty() && !answer.truncated);
    let refused = rig.read(neighbours("both", 4)).await.unwrap_err();
    assert_eq!(refused.code, "RGS_FILTER_OPERATOR");
}

/// The Team Server's daily retention: replaced versions older than the limit go, current rows and
/// tombstones stay.
// spec: ordin-desktop/components/RegisterRuntime#item_versions
#[tokio::test(flavor = "multi_thread")]
async fn retention_removes_only_old_replaced_versions() {
    let rig = Rig::new().await;
    let (a, one) = element("application", "A", json!({}));
    let (b, two) = element("application", "B", json!({}));
    assert_eq!(rig.publish(vec![one, two]).await, Ok(1));
    let edited = element_at(a, "application", "A2", json!({}), Some(1));
    let gone = json!({ "op": "delete", "id": b, "base": 1 });
    assert_eq!(rig.publish(vec![edited, gone]).await, Ok(2));
    let again = element_at(a, "application", "A3", json!({}), Some(2));
    assert_eq!(rig.publish(vec![again]).await, Ok(3));
    assert_eq!(
        (rig.count("items").await, rig.count("item_versions").await),
        (2, 3)
    );
    sqlx::query("UPDATE register_runtime.item_versions SET replaced_at = replaced_at - interval '401 days' WHERE revision = 1")
        .execute(rig.server.pool())
        .await
        .unwrap();
    rig.server.retention(Utc::now()).await.unwrap();
    assert_eq!(
        (rig.count("items").await, rig.count("item_versions").await),
        (2, 1)
    );
    let page = rig
        .runtime
        .pull(rig.team, &me(rig.ana), SharedRevision(1), None)
        .await
        .unwrap();
    assert_eq!(page.items.len(), 2);
}

#[test]
fn every_code_is_registered_to_this_crate() {
    for code in ALL_CODES {
        let entry = ordin_types::error_registry::lookup(code).unwrap_or_else(|| panic!("{code}"));
        assert_eq!(entry.owner_crate, "ordin-register-runtime");
        assert!(!entry.retryable, "{code}");
    }
    assert!(ordin_types::error_registry::owns_prefix(
        "ordin-register-runtime",
        "RRT"
    ));
}
