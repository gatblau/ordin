//! Register Runtime against PostgreSQL 18 in a test container (RegisterRuntime.md *Acceptance Criteria*
//! and *Error Table*). A real Remote API serves over the same database, so every member joins through a
//! real invitation and pairing, and every change set goes through the Team Server.

#[path = "../../ordin-remote-api/tests/support/mod.rs"]
mod remote;

use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use ordin_approval::ApprovalService;
use ordin_journal::{ApplyMode, MigrationRegistry, ModuleMigrations, MIGRATIONS};
use ordin_register_runtime::{RegisterRuntime, RegisterRuntimeError, ALL_CODES, PULL_PAGE};
use ordin_remote_api::{RemoteApi, TEAM_MAX_PAIRED_DESKTOPS};
use ordin_service_api::CallOrigin;
use ordin_team_server::{TeamServer, TeamServerConfig};
use ordin_types::domain::register::planning::PlanningKind;
use ordin_types::domain::register::rules::declaration_id;
use ordin_types::domain::register::wire::{
    PlanningDetail, RegisterReadAnswer, RegisterReadOf, ReportAnswer, SharedChangeSet,
    SharedPullPage,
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
        ("improves", "objective", "business_capability", true),
        ("changes", "initiative", "platform", true),
        ("improves", "business_capability", "objective", false),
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

// ---- planning records (RRT-TP-1 to RRT-TP-6) ----

/// An upsert of a planning record; answers its id beside the change.
fn plan(fields: Value) -> (RegisterItemId, Value) {
    let id = RegisterItemId::new();
    (id, plan_at(id, fields, None))
}

fn plan_at(id: RegisterItemId, fields: Value, base: Option<i64>) -> Value {
    let mut record = json!({ "id": id });
    record
        .as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    json!({ "op": "upsert_planning", "record": record, "base": base })
}

fn target_named(name: &str) -> Value {
    json!({ "kind": "target", "name": name, "date": "2028-12-31" })
}

fn retire(target: RegisterItemId, item: RegisterItemId) -> Value {
    json!({ "kind": "target_line", "target": target, "outcome": "retire", "item": item, "item_name": "Old" })
}

fn delete(id: RegisterItemId, base: i64) -> Value {
    json!({ "op": "delete", "id": id, "base": base })
}

impl Rig {
    async fn pull_planning(&self, since: i64, until: i64, cursor: Option<&str>) -> SharedPullPage {
        let (since, until) = (SharedRevision(since), SharedRevision(until));
        self.runtime
            .pull_planning(self.team, &me(self.ana), since, until, cursor)
            .await
            .unwrap()
    }

    /// The items a change set is refused for, with the rule each breaks.
    async fn refused(&self, changes: Vec<Value>) -> Vec<(RegisterItemId, &'static str)> {
        let before = self.revision().await;
        let shown = format!("{changes:?}");
        let refused = self.publish(changes).await.expect_err(&shown);
        assert_eq!(refused.code, "RRT_INVALID", "{shown}");
        assert_eq!(self.revision().await, before);
        refused.items
    }

    async fn planning(&self, id: RegisterItemId) -> Outcome<PlanningDetail> {
        match self
            .read(json!({ "get_planning": { "id": id } }))
            .await?
            .answer
        {
            RegisterReadOf::GetPlanning(detail) => Ok(*detail),
            other => panic!("{other:?}"),
        }
    }
}

/// Two applications and a draft target with a line on each, at revision 40.
struct Planned {
    a: RegisterItemId,
    target: RegisterItemId,
    lines: [RegisterItemId; 2],
}

async fn planned(rig: &Rig) -> Planned {
    rig.at_revision(39).await;
    let (a, one) = element("application", "Classic", json!({}));
    let (b, two) = element("application", "Billing", json!({}));
    let (target, three) = plan(target_named("One platform"));
    let (l1, four) = plan(retire(target, a));
    let (l2, five) = plan(retire(target, b));
    // The order of a set does not matter.
    assert_eq!(rig.publish(vec![five, four, three, one, two]).await, Ok(40));
    Planned {
        a,
        target,
        lines: [l1, l2],
    }
}

fn noted(p: &Planned, line: usize, item: RegisterItemId, note: &str, base: i64) -> Value {
    let mut fields = retire(p.target, item);
    fields["note"] = json!(note);
    plan_at(p.lines[line], fields, Some(base))
}

// Scenario: Happy path — two people edit two lines; Scenario: Error path — two people edit one line
// spec: ordin-desktop/components/RegisterRuntime#RRT-TP-1
#[tokio::test(flavor = "multi_thread")]
async fn two_people_edit_the_lines_of_one_target() {
    let rig = Rig::new().await;
    let p = planned(&rig).await;
    let ben = rig.join(TeamRole::Member).await;
    let b = rig.planning(p.lines[1]).await.unwrap().names[0].id;
    assert_eq!(
        rig.publish(vec![noted(&p, 0, p.a, "Ana", 40)]).await,
        Ok(41)
    );
    let his = vec![noted(&p, 1, b, "Ben", 40)];
    assert_eq!(rig.publish_as(ben, his).await, Ok(42));

    let (c, new) = element("application", "New", json!({}));
    let both = vec![new, noted(&p, 0, p.a, "Ben", 40)];
    let refused = rig.publish_as(ben, both).await.unwrap_err();
    assert_eq!(
        (refused.code, refused.conflicts),
        ("RRT_STALE_BASE", vec![p.lines[0]])
    );
    let nothing = rig.read(json!({ "get": { "id": c } })).await.unwrap_err();
    assert_eq!(nothing.code, "RRT_NOT_FOUND");

    // The history of a record, as that of an element.
    let RegisterReadOf::History(history) = rig
        .read(json!({ "history": { "id": p.lines[0] } }))
        .await
        .unwrap()
        .answer
    else {
        panic!()
    };
    let notes: Vec<(u32, &Value)> = history
        .versions
        .iter()
        .map(|v| (v.version, &v.body["note"]))
        .collect();
    assert_eq!(notes, [(40, &Value::Null), (41, &json!("Ana"))]);

    // The changes report names the record and says its kind.
    let changes = rig
        .report("changes", json!({ "from": 40, "to": 41 }))
        .await
        .unwrap();
    let text = serde_json::to_string(&changes.figures).unwrap();
    assert!(text.contains("\"item_kind\":\"target_line\""), "{text}");
    assert!(text.contains(&p.lines[0].to_string()), "{text}");

    // Retention removes what the change replaced, never the record.
    assert_eq!(rig.count("planning_versions").await, 2);
    rig.server
        .retention(Utc::now() + Duration::days(402))
        .await
        .unwrap();
    assert_eq!(
        (
            rig.count("planning").await,
            rig.count("planning_versions").await
        ),
        (3, 0)
    );
}

// Scenario: Error path — a target agreed meanwhile
// spec: ordin-desktop/components/RegisterRuntime#RRT-TP-3
#[tokio::test(flavor = "multi_thread")]
async fn an_agreed_target_is_fixed_on_the_server_too() {
    let rig = Rig::new().await;
    let p = planned(&rig).await;
    let mut agreed = target_named("One platform");
    agreed["state"] = json!("agreed");
    assert_eq!(
        rig.publish(vec![plan_at(p.target, agreed.clone(), Some(40))])
            .await,
        Ok(41)
    );
    let (c, new) = element("application", "C", json!({}));
    let (late, line) = plan(retire(p.target, c));
    let fixed = "RGS_TARGET_AGREED";
    assert_eq!(
        rig.refused(vec![new.clone(), line.clone()]).await,
        [(late, fixed)]
    );
    let mut kept = retire(p.target, p.a);
    kept["outcome"] = json!("keep");
    let kept = plan_at(p.lines[0], kept, Some(40));
    assert_eq!(rig.refused(vec![kept]).await, [(p.lines[0], fixed)]);
    let gone = delete(p.lines[1], 40);
    assert_eq!(rig.refused(vec![gone]).await, [(p.lines[1], fixed)]);
    // What an agreement leaves open, and a set that changes the target as well.
    assert_eq!(rig.publish(vec![noted(&p, 0, p.a, "n", 40)]).await, Ok(42));
    agreed["state"] = json!("superseded");
    let reopened = plan_at(p.target, agreed, Some(41));
    assert_eq!(rig.publish(vec![reopened, new, line]).await, Ok(43));
}

// Scenario: Happy path — a pattern with its connections
// spec: ordin-desktop/components/RegisterRuntime#RRT-TP-7
#[tokio::test(flavor = "multi_thread")]
async fn a_pattern_travels_with_its_connections() {
    let rig = Rig::new().await;
    let (pattern, one) = plan(json!({ "kind": "pattern", "name": "Web service" }));
    let role = |name: &str| {
        plan(
            json!({ "kind": "pattern_role", "pattern": pattern, "name": name, "required": true, "expects": "it_component" }),
        )
    };
    let ((cache, two), (queue, three)) = (role("Cache"), role("Queue"));
    let link = |from: Option<RegisterItemId>, to: Option<RegisterItemId>| {
        plan(
            json!({ "kind": "pattern_link", "pattern": pattern, "from": from, "to": to, "link": "calls" }),
        )
    };
    let (calls, four) = link(Some(cache), Some(queue));
    assert_eq!(rig.publish(vec![four, three, two, one]).await, Ok(1));
    let page = rig.pull_planning(0, 1, None).await;
    assert_eq!(page.items.len(), 4);
    let detail = rig.planning(pattern).await.unwrap();
    assert!(detail.children.iter().any(|c| c.record.id() == calls));

    let (id, again) = link(Some(cache), Some(queue));
    assert_eq!(
        rig.refused(vec![again]).await,
        [(id, "RGS_PLANNING_DUPLICATE")]
    );
    let (id, nowhere) = link(None, Some(RegisterItemId::new()));
    assert_eq!(
        rig.refused(vec![nowhere]).await,
        [(id, "RGS_PLANNING_REFERENCE")]
    );
    // A role does not leave a connection to it behind.
    let left = rig.refused(vec![delete(queue, 1)]).await;
    assert_eq!(left, [(calls, "RGS_PLANNING_REFERENCE")]);
    assert_eq!(
        rig.publish(vec![delete(queue, 1), delete(calls, 1)]).await,
        Ok(2)
    );
}

// Scenario: Error path — two halves of a circle
// spec: ordin-desktop/components/RegisterRuntime#RRT-TP-7
#[tokio::test(flavor = "multi_thread")]
async fn two_halves_of_a_circle() {
    let rig = Rig::new().await;
    let ((a, one), (b, two)) = (
        element(
            "initiative",
            "A",
            json!({ "start": "2027-01-01", "end": "2027-06-30" }),
        ),
        element(
            "initiative",
            "B",
            json!({ "start": "2027-04-01", "end": "2027-12-31" }),
        ),
    );
    rig.publish(vec![one, two]).await.unwrap();
    let ((ana, first), (ben, second)) = (relation("waits_for", b, a), relation("waits_for", a, b));
    assert_eq!(rig.publish(vec![first]).await, Ok(2));
    assert_eq!(
        rig.refused(vec![second.clone()]).await,
        [(ben, "RGS_WAITS_LOOP")]
    );
    let range = json!({ "from": "2027-01-01", "to": "2027-12-31" });
    let roadmap = rig.report("roadmap", range).await.unwrap();
    let drawn = figure(&roadmap, "no_objective")["initiatives"].clone();
    let waiting = drawn
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == json!(b))
        .unwrap();
    assert_eq!(waiting["waits_for"][0]["clash"], "starts_early");
    // The other way round, once the first is gone in the same set.
    assert_eq!(rig.publish(vec![delete(ana, 2), second]).await, Ok(3));
}

// Scenario: Edge case — an item comes back
// spec: ordin-desktop/components/RegisterRuntime#RRT-TP-8
#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_item_comes_back_on_its_last_revision() {
    let rig = Rig::new().await;
    let (id, new) = element("application", "CRM", json!({}));
    let (target, goal) = plan(target_named("T"));
    assert_eq!(rig.publish(vec![new, goal]).await, Ok(1));
    assert_eq!(
        rig.publish(vec![delete(id, 1), delete(target, 1)]).await,
        Ok(2)
    );
    let back = |base: Option<i64>| {
        let element =
            json!({ "id": id, "core_type": "application", "name": "CRM", "status": "active" });
        let element = json!({ "op": "upsert_element", "element": element, "base": base });
        vec![element, plan_at(target, target_named("T"), base)]
    };
    for base in [None, Some(1)] {
        assert_eq!(
            rig.publish(back(base)).await.unwrap_err().code,
            "RRT_STALE_BASE"
        );
    }
    assert_eq!(rig.publish(back(Some(2))).await, Ok(3));
    assert_eq!(rig.search(json!({})).await.unwrap(), ["CRM"]);
    let view = rig
        .report("target_view", json!({ "target": target }))
        .await
        .unwrap();
    assert_eq!(figure(&view, "nodes"), &json!([]));
}

// spec: ordin-desktop/components/RegisterRuntime#RRT-TP-2
#[tokio::test(flavor = "multi_thread")]
async fn the_rules_of_planning_records_hold_over_the_register_and_the_set() {
    let rig = Rig::new().await;
    let p = planned(&rig).await;
    let (pattern, one) = plan(json!({ "kind": "pattern", "name": "Web service" }));
    let (role, two) = plan(
        json!({ "kind": "pattern_role", "pattern": pattern, "name": "Cache", "required": true, "expects": "it_component" }),
    );
    let (following, three) =
        plan(json!({ "kind": "pattern_following", "pattern": pattern, "application": p.a }));
    let (exception, four) = plan(
        json!({ "kind": "pattern_exception", "following": following, "role": role, "reason": "r", "ends_on": "2027-12-31" }),
    );
    assert_eq!(rig.publish(vec![four, three, two, one]).await, Ok(41));

    let reference = "RGS_PLANNING_REFERENCE";
    let staged =
        |date: &str| json!({ "kind": "target", "name": "S", "date": date, "leads_to": p.target });
    let unknown = RegisterItemId::new();
    for (fields, reason) in [
        (retire(p.target, unknown), reference),
        (retire(unknown, p.a), reference),
        (retire(p.target, p.a), "RGS_PLANNING_DUPLICATE"),
        (
            json!({ "kind": "target_line", "target": p.target, "outcome": "retire" }),
            "RGS_PLANNING_OUTCOME",
        ),
        (staged("2029-01-01"), "RGS_STAGE_DATE"),
        (
            json!({ "kind": "pattern", "name": "" }),
            "RGS_CORE_FIELD_VALUE",
        ),
        (
            json!({ "kind": "pattern", "name": "P", "colour": "red" }),
            "RGS_UNKNOWN_FIELD",
        ),
    ] {
        let (id, change) = plan(fields);
        assert_eq!(
            rig.refused(vec![change.clone()]).await,
            [(id, reason)],
            "{change}"
        );
    }
    // Two targets of one set that lead to each other.
    let (x, y) = (RegisterItemId::new(), RegisterItemId::new());
    let to = |id, next, date: &str| {
        plan_at(
            id,
            json!({ "kind": "target", "name": "S", "date": date, "leads_to": next }),
            None,
        )
    };
    let looped = rig
        .refused(vec![to(x, y, "2027-01-01"), to(y, x, "2027-06-01")])
        .await;
    assert!(
        looped.iter().all(|(_, reason)| *reason == "RGS_STAGE_LOOP"),
        "{looped:?}"
    );
    assert_eq!(looped.len(), 2);

    // A deletion that leaves a record behind names what is left.
    assert_eq!(
        rig.refused(vec![delete(role, 41)]).await,
        [(exception, reference)]
    );
    let mut left = rig.refused(vec![delete(p.target, 40)]).await;
    left.sort_unstable();
    let mut lines = p.lines.map(|line| (line, reference));
    lines.sort_unstable();
    assert_eq!(left, lines);

    // An element deleted meanwhile is still one a line may name.
    assert_eq!(rig.publish(vec![delete(p.a, 40)]).await, Ok(42));
    assert_eq!(
        rig.publish(vec![noted(&p, 0, p.a, "gone", 40)]).await,
        Ok(43)
    );
    let detail = rig.planning(p.target).await.unwrap();
    let gone = detail.names.iter().find(|n| n.id == p.a).unwrap();
    assert_eq!((gone.gone, gone.name.as_str()), (true, "Old"));

    // The whole target goes with its lines.
    let whole = vec![
        delete(p.target, 40),
        delete(p.lines[0], 43),
        delete(p.lines[1], 40),
    ];
    assert_eq!(rig.publish(whole).await, Ok(44));
    assert_eq!(
        rig.planning(p.target).await.unwrap_err().code,
        "RRT_NOT_FOUND"
    );
    let tombstones = rig.pull_planning(43, 44, None).await.items;
    assert_eq!(tombstones.len(), 3);
    assert!(tombstones.iter().all(|item| item.deleted()));
}

/// A planning record over another item, and the reverse.
// spec: ordin-desktop/components/RegisterRuntime#RRT-TP-1
#[tokio::test(flavor = "multi_thread")]
async fn a_planning_record_keeps_its_kind() {
    let rig = Rig::new().await;
    let p = planned(&rig).await;
    let pattern = json!({ "kind": "pattern", "name": "P" });
    for (id, change) in [
        (p.a, plan_at(p.a, pattern.clone(), Some(40))),
        (p.target, plan_at(p.target, pattern, Some(40))),
        (
            p.target,
            element_at(p.target, "application", "A", json!({}), Some(40)),
        ),
        (
            p.target,
            json!({ "op": "upsert_relation", "base": 40, "relation": { "id": p.target, "kind": "depends_on", "from": p.a, "to": p.a } }),
        ),
    ] {
        let refused = rig.refused(vec![change.clone()]).await;
        assert_eq!(refused[0], (id, "RGS_NOT_FOUND"), "{change}");
    }
}

// Scenario: Edge case — an older desktop pulls; Scenario: A reader cannot publish a target
// spec: ordin-desktop/components/RegisterRuntime#RRT-TP-5
#[tokio::test(flavor = "multi_thread")]
async fn an_older_desktop_pulls_everything_else() {
    let rig = Rig::new().await;
    let p = planned(&rig).await;
    let old = rig
        .runtime
        .pull(rig.team, &me(rig.ana), SharedRevision(0), None)
        .await
        .unwrap();
    assert_eq!((old.items.len(), old.revision), (2, SharedRevision(40)));
    assert!(old
        .items
        .iter()
        .all(|i| matches!(i.change, RegisterChange::UpsertElement { .. })));
    assert_eq!(rig.search(json!({})).await.unwrap().len(), 2);

    assert_eq!(rig.pull_planning(0, 40, None).await.items.len(), 3);
    assert!(rig.pull_planning(40, 40, None).await.items.is_empty());
    assert_eq!(rig.publish(vec![noted(&p, 0, p.a, "n", 40)]).await, Ok(41));
    assert!(
        rig.pull_planning(39, 40, None).await.items.len() == 2,
        "up to `until` only"
    );

    let reader = rig.join(TeamRole::Reader).await;
    let (_, change) = plan(target_named("T"));
    let refused = rig.publish_as(reader, vec![change]).await.unwrap_err();
    assert_eq!(refused.code, "TSRV_ROLE_REFUSED");
    let read = rig
        .runtime
        .pull_planning(
            rig.team,
            &me(reader),
            SharedRevision(0),
            SharedRevision(41),
            None,
        )
        .await;
    assert_eq!(read.unwrap().items.len(), 3);
    let stranger = me(DesktopPairingId::new());
    let refused = rig
        .runtime
        .pull_planning(
            rig.team,
            &stranger,
            SharedRevision(0),
            SharedRevision(41),
            None,
        )
        .await;
    assert_eq!(refused.unwrap_err().code, "TSRV_NOT_A_MEMBER");
}

// Scenario: Edge case — a page of long records
// spec: ordin-desktop/components/RegisterRuntime#RRT-TP-4
#[tokio::test(flavor = "multi_thread")]
async fn a_page_of_long_records_stays_under_its_size() {
    let rig = Rig::new().await;
    // 200 patterns is the limit of one register, so half the records are targets, and the text is
    // longer in bytes than in characters.
    let long = "é".repeat(20_000);
    let changes: Vec<Value> = (0..400)
        .map(|n| {
            let kind = ["pattern", "target"][n % 2];
            let mut fields = json!({ "kind": kind, "name": format!("P{n}"), "description": long });
            if kind == "target" {
                fields["date"] = json!("2028-12-31");
            }
            plan(fields).1
        })
        .collect();
    for (n, some) in changes.chunks(100).enumerate() {
        assert_eq!(rig.publish(some.to_vec()).await, Ok(n as i64 + 1));
    }
    let mut found = std::collections::HashSet::new();
    let (mut cursor, mut pages) = (None::<String>, 0);
    loop {
        let page = rig.pull_planning(0, 4, cursor.as_deref()).await;
        let bytes: usize = page
            .items
            .iter()
            .map(|item| match &item.change {
                RegisterChange::UpsertPlanning { record, .. } => {
                    found.insert(record.id());
                    serde_json::to_vec(record).unwrap().len()
                }
                other => panic!("{other:?}"),
            })
            .sum();
        assert!(bytes <= 4 * 1024 * 1024, "{bytes}");
        pages += 1;
        cursor = page.next;
        if cursor.is_none() {
            break;
        }
    }
    assert_eq!(found.len(), 400);
    assert!(pages > 1);
    // The limit of a register is the server's rule too.
    let (over, change) = plan(json!({ "kind": "pattern", "name": "One more" }));
    assert_eq!(
        rig.refused(vec![change]).await,
        [(over, "RGS_PLANNING_LIMIT")]
    );
}

// spec: ordin-desktop/components/RegisterRuntime#RRT-TP-6
#[tokio::test(flavor = "multi_thread")]
async fn planning_records_are_read_as_on_the_local_tier() {
    let rig = Rig::new().await;
    let p = planned(&rig).await;
    let list = |more: Value| {
        let mut request = json!({ "tier": "shared", "kind": "target_line" });
        request
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let rig = &rig;
        async move {
            match rig.read(json!({ "list_planning": request })).await?.answer {
                RegisterReadOf::ListPlanning(page) => Ok::<_, RegisterRuntimeError>(page),
                other => panic!("{other:?}"),
            }
        }
    };
    let first = list(json!({ "parent": p.target, "limit": 1 }))
        .await
        .unwrap();
    assert_eq!(first.items.len(), 1);
    assert_eq!(first.items[0].meta, None);
    assert_eq!(
        (first.items[0].tier, first.items[0].revision),
        (Tier::Shared, Some(SharedRevision(40)))
    );
    let second = list(json!({ "limit": 1, "cursor": first.next_cursor.unwrap() }))
        .await
        .unwrap();
    assert_eq!((second.items.len(), second.next_cursor), (1, None));
    let none = list(json!({ "parent": RegisterItemId::new() }))
        .await
        .unwrap();
    assert!(none.items.is_empty());
    let active = list(json!({ "kind": "target", "status": "active" }))
        .await
        .unwrap();
    assert_eq!(active.items.len(), 1);
    let refused = list(json!({ "status": "active" })).await.unwrap_err();
    assert_eq!(refused.code, "RGS_FILTER_FIELD_UNKNOWN");
    let refused = list(json!({ "cursor": "x" })).await.unwrap_err();
    assert_eq!(refused.code, "RGS_FILTER_OPERATOR");

    let detail = rig.planning(p.target).await.unwrap();
    assert_eq!((detail.children.len(), detail.names.len()), (2, 2));
    assert!(detail.conflict.is_none());
    assert_eq!(rig.planning(p.a).await.unwrap_err().code, "RRT_NOT_FOUND");

    let params = json!({ "target": p.target });
    let gap = rig.report("target_gap", params.clone()).await.unwrap();
    assert_eq!(figure(&gap, "summary")["total"], 2);
    let roadmap = json!({ "target": p.target, "from": "2027-01-01", "to": "2028-12-31" });
    let roadmap = rig.report("roadmap", roadmap).await.unwrap();
    assert_eq!(figure(&roadmap, "target")["name"], "One platform");
    assert!(rig.report("pattern_check", json!({})).await.is_ok());
    assert!(rig.report("principle_check", json!({})).await.is_ok());
    let unknown = json!({ "target": RegisterItemId::new() });
    let refused = rig.report("target_gap", unknown).await.unwrap_err();
    assert_eq!(refused.code, "RRT_NOT_FOUND");
}

/// Every step of every module over a server's store.
async fn migrate(server: &remote::Server) {
    let mut registry = MigrationRegistry::new();
    for module in [
        MIGRATIONS,
        ApprovalService::migrations(),
        ModuleMigrations {
            module: ordin_organisation_profile::MODULE_NAME,
            sqlite: ordin_organisation_profile::SQLITE_MIGRATIONS,
            postgres: ordin_organisation_profile::POSTGRES_MIGRATIONS,
        },
        RemoteApi::migrations(),
        TeamServer::migrations(),
        RegisterRuntime::migrations(),
    ] {
        registry.register(module).unwrap();
    }
    registry
        .apply(&server.store, ApplyMode::ApplyPending)
        .await
        .unwrap();
}

/// Migration 2 over a register that holds rows: every earlier row stays as it was.
#[tokio::test(flavor = "multi_thread")]
async fn migration_2_keeps_every_earlier_row() {
    let first = ModuleMigrations {
        postgres: &RegisterRuntime::migrations().postgres[..1],
        ..RegisterRuntime::migrations()
    };
    let server =
        remote::Server::build_full(None, 4, 50, vec![TeamServer::migrations(), first]).await;
    let pool = server.store.postgres().unwrap();
    let team = uuid::Uuid::now_v7();
    for (n, sql) in [
        "INSERT INTO register_runtime.items (team_id, id, item_kind, core_type, body, search, revision, author, at) \
         VALUES ($1, $2, 'element', 'application', '{\"name\":\"A\"}', to_tsvector('simple','A'), 3, 'Ana', now())",
        "INSERT INTO register_runtime.item_versions (team_id, id, revision, body, deleted, recorded_at, replaced_at) \
         VALUES ($1, $2, 2, '{\"name\":\"Before\"}', FALSE, now(), now())",
    ]
    .into_iter()
    .enumerate()
    {
        let id = uuid::Uuid::from_u128(n as u128 + 1);
        sqlx::query(sql).bind(team).bind(id).execute(pool).await.unwrap();
    }
    let rows = || async {
        let sql = "SELECT (SELECT json_agg(i)::text FROM register_runtime.items i) || \
                   (SELECT json_agg(v)::text FROM register_runtime.item_versions v) || \
                   (SELECT string_agg(checksum, ',') FROM schema_migrations WHERE module = 'register_runtime' AND version = 1)";
        sqlx::query_scalar::<_, String>(sql)
            .fetch_one(pool)
            .await
            .unwrap()
    };
    let before = rows().await;
    migrate(&server).await;
    assert_eq!(rows().await, before);
    let planning: i64 = sqlx::query_scalar("SELECT count(*) FROM register_runtime.planning")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(planning, 0);
}

// Scenario: Migration 3 keeps everything
// spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-5
#[tokio::test(flavor = "multi_thread")]
async fn migration_3_keeps_everything() {
    let version =
        "SELECT max(version)::bigint FROM schema_migrations WHERE module = 'register_runtime'";
    let two = ModuleMigrations {
        postgres: &RegisterRuntime::migrations().postgres[..2],
        ..RegisterRuntime::migrations()
    };
    let filled = remote::Server::build_full(None, 4, 50, vec![TeamServer::migrations(), two]).await;
    let pool = filled.store.postgres().unwrap();
    // Each of the seven kinds, a deleted one among them, in three teams, with an earlier version of each.
    for team in 1..=3u128 {
        for (n, kind) in PlanningKind::ALL[..7].iter().enumerate() {
            let root = matches!(kind, PlanningKind::Target | PlanningKind::Pattern);
            sqlx::query(
                "INSERT INTO register_runtime.planning (team_id, id, record_kind, parent_id, subject_id, body, revision, deleted, author, agent, at) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'Ana', 'helper', '2026-12-01T00:00:00Z')",
            )
            .bind(uuid::Uuid::from_u128(team))
            .bind(uuid::Uuid::from_u128(n as u128 + 1))
            .bind(kind.as_str())
            .bind((!root).then(|| uuid::Uuid::from_u128(1)))
            .bind((!root).then(|| uuid::Uuid::from_u128(99)))
            .bind(json!({ "name": kind.as_str(), "team": team.to_string() }))
            .bind(n as i64 + 2)
            .bind(n == 6)
            .execute(pool)
            .await
            .unwrap();
        }
    }
    sqlx::query(
        "INSERT INTO register_runtime.planning_versions SELECT team_id, id, revision - 1, body, FALSE, at, now() FROM register_runtime.planning",
    )
    .execute(pool)
    .await
    .unwrap();
    let rows = || async {
        let sql = "SELECT (SELECT json_agg(p ORDER BY team_id, id)::text FROM register_runtime.planning p) || \
                   (SELECT json_agg(v ORDER BY team_id, id)::text FROM register_runtime.planning_versions v) || \
                   (SELECT string_agg(checksum, ',' ORDER BY version) FROM schema_migrations WHERE module = 'register_runtime' AND version < 3)";
        sqlx::query_scalar::<_, String>(sql)
            .fetch_one(pool)
            .await
            .unwrap()
    };
    let count = "SELECT (SELECT count(*) FROM register_runtime.planning) + (SELECT count(*) FROM register_runtime.planning_versions)";
    let before = rows().await;
    assert_eq!(
        sqlx::query_scalar::<_, i64>(count)
            .fetch_one(pool)
            .await
            .unwrap(),
        42
    );
    migrate(&filled).await;
    assert_eq!(rows().await, before);

    // An empty one reaches the same step, and both take the new kinds by the same rule.
    let empty = remote::Server::build_full(
        None,
        4,
        50,
        vec![TeamServer::migrations(), RegisterRuntime::migrations()],
    )
    .await;
    for server in [&filled, &empty] {
        let pool = server.store.postgres().unwrap();
        let reached: i64 = sqlx::query_scalar(version).fetch_one(pool).await.unwrap();
        assert_eq!(reached, 3);
        let add = |kind: &'static str, parent: Option<uuid::Uuid>| {
            sqlx::query(
                "INSERT INTO register_runtime.planning (team_id, id, record_kind, parent_id, body, revision, author, at) \
                 VALUES ($1, $2, $3, $4, '{}', 1, 'Ana', now())",
            )
            .bind(uuid::Uuid::from_u128(9))
            .bind(uuid::Uuid::now_v7())
            .bind(kind)
            .bind(parent)
            .execute(pool)
        };
        let parent = Some(uuid::Uuid::from_u128(1));
        assert!(add("principle", None).await.is_ok());
        assert!(add("principle", parent).await.is_err());
        for kind in ["principle_assessment", "principle_exception"] {
            assert!(add(kind, parent).await.is_ok(), "{kind}");
            assert!(add(kind, None).await.is_err(), "{kind}");
        }
        assert!(add("other", None).await.is_err());
    }
}

fn principle_named(name: &str, more: Value) -> Value {
    let mut fields = json!({ "kind": "principle", "name": name, "statement": "We buy.", "rationale": "r", "test": "t",
        "applies_to": { "types": ["application"] }, "state": "agreed", "agreed_at": "2027-01-01T00:00:00.000Z" });
    let more = more.as_object().unwrap().clone();
    fields.as_object_mut().unwrap().extend(more);
    fields
}

fn assessed(principle: RegisterItemId, element: RegisterItemId, result: &str) -> Value {
    json!({ "kind": "principle_assessment", "principle": principle, "element": element, "element_name": "Classic",
        "result": result, "note": "n", "made_at": "2027-01-02T00:00:00.000Z", "made_by": "agent" })
}

// Scenario: Edge case — agreed again before publishing
// spec: ordin-desktop/components/RegisterRuntime#RRT-AP-2
#[tokio::test(flavor = "multi_thread")]
async fn agreed_wording_changes_only_with_a_later_agreement() {
    let rig = Rig::new().await;
    let named = |more: Value| principle_named("Buy before build", more);
    let (id, change) = plan(named(json!({})));
    assert_eq!(rig.publish(vec![change]).await, Ok(1));
    let at = |more: Value| plan_at(id, named(more), Some(1));
    for wording in [
        json!({ "statement": "We build." }),
        json!({ "test": "Another." }),
        json!({ "strength": "should" }),
        json!({ "applies_to": { "types": ["application"], "tags": ["core"] } }),
    ] {
        let refused = rig.refused(vec![at(wording)]).await;
        assert_eq!(refused, [(id, "RGS_PRINCIPLE_AGREED")]);
    }
    for (more, reason) in [
        (json!({ "agreed_at": null }), "RGS_CORE_FIELD_VALUE"),
        (json!({ "rationale": null }), "RGS_PRINCIPLE_INCOMPLETE"),
    ] {
        assert_eq!(rig.refused(vec![at(more)]).await, [(id, reason)]);
    }
    // Any other field changes, and so does the wording with a later agreement or in a draft.
    assert_eq!(
        rig.publish(vec![at(json!({ "code": "P-04" }))]).await,
        Ok(2)
    );
    let later = json!({ "statement": "We build.", "agreed_at": "2027-02-01T00:00:00.000Z" });
    let later = plan_at(id, named(later), Some(2));
    assert_eq!(rig.publish(vec![later]).await, Ok(3));
    let draft = json!({ "statement": "We rent.", "state": "draft", "agreed_at": "2027-02-01T00:00:00.000Z" });
    let draft = plan_at(id, named(draft), Some(3));
    assert_eq!(rig.publish(vec![draft]).await, Ok(4));
}

// Scenario: Error path — two assessments of one element
// spec: ordin-desktop/components/RegisterRuntime#RRT-AP-2
// spec: ordin-desktop/components/RegisterRuntime#RRT-AP-3
#[tokio::test(flavor = "multi_thread")]
async fn a_second_assessment_is_refused_and_nothing_is_written() {
    let rig = Rig::new().await;
    let p = planned(&rig).await;
    let (principle, one) = plan(principle_named("Buy before build", json!({})));
    let (first, two) = plan(assessed(principle, p.a, "departs"));
    assert_eq!(rig.publish(vec![two, one]).await, Ok(41));
    let ben = rig.join(TeamRole::Member).await;
    let (second, again) = plan(assessed(principle, p.a, "follows"));
    let (_, beside) = plan(json!({ "kind": "pattern", "name": "Web application" }));
    let count = rig.count("planning").await;
    let refused = rig.publish_as(ben, vec![beside, again]).await.unwrap_err();
    assert_eq!(refused.code, "RRT_INVALID");
    assert_eq!(refused.items, [(second, "RGS_PLANNING_DUPLICATE")]);
    assert_eq!(
        (rig.revision().await, rig.count("planning").await),
        (41, count)
    );

    let mut bare = assessed(principle, p.a, "departs");
    bare["note"] = json!(" ");
    let bare = plan_at(first, bare, Some(41));
    let refused = rig.refused(vec![bare]).await;
    assert_eq!(refused, [(first, "RGS_ASSESSMENT_NOTE")]);
    // Who made it is stored as received, and an exception beside a should principle is not refused.
    let should = json!({ "strength": "should", "agreed_at": "2027-02-01T00:00:00.000Z" });
    let should = plan_at(
        principle,
        principle_named("Buy before build", should),
        Some(41),
    );
    let (_, exception) = plan(
        json!({ "kind": "principle_exception", "principle": principle, "element": p.a, "reason": "r", "ends_on": "2028-12-31" }),
    );
    assert_eq!(rig.publish(vec![should, exception]).await, Ok(42));
    let made = serde_json::to_value(rig.planning(first).await.unwrap().record.record).unwrap();
    assert_eq!(
        (&made["made_by"], &made["made_at"]),
        (&json!("agent"), &json!("2027-01-02T00:00:00.000Z"))
    );

    // A principle does not go without what is under it.
    let left = rig.refused(vec![delete(principle, 42)]).await;
    assert_eq!(left.len(), 2);
    assert!(left
        .iter()
        .all(|(_, reason)| *reason == "RGS_PLANNING_REFERENCE"));
}

// spec: ordin-desktop/components/RegisterRuntime#RRT-AP-1
#[tokio::test(flavor = "multi_thread")]
async fn a_principle_is_read_without_its_assessments() {
    let rig = Rig::new().await;
    let p = planned(&rig).await;
    let (pattern, one) = plan(json!({ "kind": "pattern", "name": "Web application" }));
    let (reuse, two) =
        plan(json!({ "kind": "principle", "name": "Reuse first", "statement": "We reuse." }));
    let clash = json!({ "patterns": [pattern], "clashes": [{ "principle": reuse, "note": "Reuse wins." }] });
    let (buy, three) = plan(principle_named("Buy before build", clash));
    let (judged, four) = plan(assessed(buy, p.a, "departs"));
    let (excepted, five) = plan(
        json!({ "kind": "principle_exception", "principle": buy, "element": p.a, "element_name": "Classic", "reason": "r", "ends_on": "2028-12-31" }),
    );
    assert_eq!(rig.publish(vec![one, two, three, four, five]).await, Ok(41));
    let named = |detail: &PlanningDetail| -> Vec<_> {
        let names = detail.names.iter();
        names
            .map(|n| (n.id, n.name.clone(), n.planning_kind, n.gone))
            .collect()
    };
    let detail = rig.planning(buy).await.unwrap();
    let children: Vec<_> = detail.children.iter().map(|c| c.record.id()).collect();
    assert_eq!(children, [excepted]);
    let principle = Some(PlanningKind::Principle);
    let classic = (p.a, "Classic".to_owned(), None, false);
    assert_eq!(
        named(&detail),
        [
            classic.clone(),
            (
                pattern,
                "Web application".to_owned(),
                Some(PlanningKind::Pattern),
                false
            ),
            (reuse, "Reuse first".to_owned(), principle, false),
        ]
    );
    assert!(detail.clashed_by.is_empty());
    let detail = rig.planning(reuse).await.unwrap();
    let clashed: Vec<_> = detail
        .clashed_by
        .iter()
        .map(|c| (c.id, c.name.as_str(), c.note.as_str()))
        .collect();
    assert_eq!(clashed, [(buy, "Buy before build", "Reuse wins.")]);
    let detail = rig.planning(judged).await.unwrap();
    assert!(detail.children.is_empty());
    assert_eq!(
        named(&detail),
        [
            classic,
            (buy, "Buy before build".to_owned(), principle, false)
        ]
    );

    // A deleted one is still named, as gone.
    assert_eq!(rig.publish(vec![delete(reuse, 41)]).await, Ok(42));
    let detail = rig.planning(buy).await.unwrap();
    assert!(named(&detail).iter().any(|n| (n.0, n.3) == (reuse, true)));
}

/// Run alone: 20 principles over 5,000 elements, with 20,000 assessments.
// spec: ordin-desktop/components/RegisterRuntime#RRT-AP-4
#[tokio::test(flavor = "multi_thread")]
async fn principle_check_over_the_large_register() {
    let rig = Rig::new().await;
    let made: Vec<(RegisterItemId, Value)> = (0..5_000)
        .map(|n| element("application", &format!("E{n}"), json!({})))
        .collect();
    let principles: Vec<(RegisterItemId, Value)> = (0..20)
        .map(|n| plan(principle_named(&format!("P{n}"), json!({}))))
        .collect();
    let judged = (0..20_000).map(|n| {
        let result = ["follows", "departs"][n % 2];
        plan(assessed(principles[n / 1_000].0, made[n % 1_000].0, result)).1
    });
    let changes: Vec<Value> = made
        .iter()
        .chain(&principles)
        .map(|(_, change)| change.clone())
        .chain(judged)
        .collect();
    for some in changes.chunks(2_000) {
        rig.publish(some.to_vec()).await.unwrap();
    }
    let answer = rig.report("principle_check", json!({})).await.unwrap();
    let summary = figure(&answer, "summary").as_array().unwrap();
    assert_eq!(summary.len(), 20);
    for of in summary {
        let counts = (
            &of["total"],
            &of["follows"],
            &of["departs"],
            &of["not_assessed"],
        );
        assert_eq!(
            counts,
            (&json!(5_000), &json!(500), &json!(500), &json!(4_000))
        );
    }
    let mut times = Vec::new();
    for _ in 0..20 {
        let started = std::time::Instant::now();
        rig.report("principle_check", json!({})).await.unwrap();
        times.push(started.elapsed().as_millis());
    }
    times.sort_unstable();
    println!("principle_check: {times:?} ms");
    assert!(times[18] < 2_000, "p95 {} ms", times[18]);
}

/// Run alone: a target of 500 lines over 5,000 elements and 20,000 relations.
#[tokio::test(flavor = "multi_thread")]
async fn target_gap_over_the_large_register() {
    let rig = Rig::new().await;
    let ids: Vec<RegisterItemId> = (0..5_000).map(|_| RegisterItemId::new()).collect();
    let mut changes: Vec<Value> = ids
        .iter()
        .enumerate()
        .map(|(n, id)| {
            let core_type = ["application", "it_component"][n % 2];
            let dates = json!({ "lifecycle": [{ "phase": "active", "start": "2026-01-01" }] });
            element_at(*id, core_type, &format!("E{n}"), dates, None)
        })
        .collect();
    // Every application uses 8 components.
    changes.extend((0..20_000usize).map(|n| {
        let (from, to) = (
            ids[(n % 2_500) * 2],
            ids[((n * 7 + n / 2_500) % 2_500) * 2 + 1],
        );
        relation("uses", from, to).1
    }));
    for some in changes.chunks(2_000) {
        rig.publish(some.to_vec()).await.unwrap();
    }
    let (target, one) = plan(target_named("T"));
    let mut lines = vec![one];
    lines.extend(
        ids.iter()
            .skip(1)
            .step_by(2)
            .take(500)
            .map(|id| plan(retire(target, *id)).1),
    );
    rig.publish(lines).await.unwrap();
    let mut times = Vec::new();
    for _ in 0..20 {
        let started = std::time::Instant::now();
        rig.report("target_gap", json!({ "target": target }))
            .await
            .unwrap();
        times.push(started.elapsed().as_millis());
    }
    times.sort_unstable();
    println!("target_gap: {times:?} ms");
    assert!(times[18] < 1_000, "p95 {} ms", times[18]);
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
