//! Plan 47 Phase 2: the local tier of the Register Service, through its public interface and the
//! `register` tool (RegisterService.md *Acceptance Criteria*).

mod support;

use ordin_journal::{
    ApplyMode, Datastore, DatastoreConfig, MigrationRegistry, ModuleMigrations, MIGRATIONS,
};
use ordin_register::{
    Choice, Direction, FieldChoice, Filter, FilterOp, ImportBatch, ImportItem, ImportRow,
    NeighboursRequest, RegisterAccess, RegisterService, ReportKey, SearchRequest,
};
use ordin_types::domain::register::{
    ConnectorName, CoreType, DraftState, ExtraFieldDecl, ExtraFieldKind, FieldKey, FitLevel,
    RelationKind, Tier,
};
use serde_json::{json, Value};
use support::{figure, Rig, TempDir};

fn connector() -> ConnectorName {
    ConnectorName("fixture".into())
}

// ---- the model ----

// spec: ordin-desktop/components/RegisterService#RGS_CORE_FIELD_VALUE
#[tokio::test]
async fn every_core_type_round_trips_with_every_field() {
    let rig = Rig::new().await;
    for t in CoreType::ALL {
        for (kind, key, value) in [
            (
                ExtraFieldKind::String,
                "s",
                json!({"kind": "string", "value": "text"}),
            ),
            (
                ExtraFieldKind::Enum,
                "e",
                json!({"kind": "enum", "value": "b"}),
            ),
            (
                ExtraFieldKind::Number,
                "n",
                json!({"kind": "number", "value": 2.5}),
            ),
            (
                ExtraFieldKind::Date,
                "d",
                json!({"kind": "date", "value": "2027-01-02"}),
            ),
            (
                ExtraFieldKind::Boolean,
                "b",
                json!({"kind": "boolean", "value": true}),
            ),
        ] {
            let _ = value;
            rig.service
                .declare_field(ExtraFieldDecl {
                    core_type: t,
                    key: FieldKey(key.into()),
                    kind,
                    label: key.into(),
                    enum_values: if kind == ExtraFieldKind::Enum {
                        vec!["a".into(), "b".into()]
                    } else {
                        vec![]
                    },
                })
                .await
                .expect("declared");
        }
    }
    for t in CoreType::ALL {
        let mut fields = json!({
            "core_type": t, "name": format!("{} one", t.as_str()), "description": "d", "status": "active",
            "lifecycle": [{"phase": "active", "start": "2026-01-01"}], "tags": ["x"], "subtype": "s", "owner_note": "o",
            "criticality": "high",
            "extra": { "s": {"kind": "string", "value": "text"}, "e": {"kind": "enum", "value": "b"},
                       "n": {"kind": "number", "value": 2.5}, "d": {"kind": "date", "value": "2027-01-02"},
                       "b": {"kind": "boolean", "value": true} }
        });
        if t == CoreType::ItComponent {
            fields["radar_ring"] = json!("trial");
            fields["radar_quadrant"] = json!("tools");
            fields["radar_note"] = json!("note");
        }
        if t == CoreType::BusinessCapability {
            fields["maturity_current"] = json!("L2");
            fields["maturity_target"] = json!("L4");
            fields["maturity_assessed_on"] = json!("2026-12-01");
            fields["maturity_note"] = json!("note");
        }
        if t == CoreType::Application {
            fields["business_fit"] = json!("adequate");
            fields["technical_fit"] = json!("poor");
            fields["fit_assessed_on"] = json!("2026-12-01");
            fields["fit_note"] = json!("note");
        }
        if matches!(t, CoreType::Initiative | CoreType::Objective) {
            fields["start"] = json!("2027-01-01");
            fields["end"] = json!("2027-06-30");
        }
        let written = rig.element(fields.clone()).await.expect("written");
        let read = rig
            .service
            .get(Tier::Local, written.element.id)
            .await
            .expect("read");
        assert_eq!(read.element.element, written.element, "{t:?}");
        assert_eq!(read.element.tier, Tier::Local);
        let wire = serde_json::to_value(&read.element.element).unwrap();
        for (key, value) in fields.as_object().unwrap() {
            assert_eq!(&wire[key], value, "{t:?} {key}");
        }
    }
}

#[tokio::test]
async fn core_field_values_and_dates_the_model_refuses() {
    let rig = Rig::new().await;
    let cases = [
        (
            json!({"core_type": "application", "name": "a", "criticality": "critical"}),
            "RGS_CORE_FIELD_VALUE",
        ),
        (
            json!({"core_type": "it_component", "name": "a", "radar_ring": "watch"}),
            "RGS_CORE_FIELD_VALUE",
        ),
        (
            json!({"core_type": "it_component", "name": "a", "radar_quadrant": "data"}),
            "RGS_CORE_FIELD_VALUE",
        ),
        (
            json!({"core_type": "business_capability", "name": "a", "maturity_current": "L6"}),
            "RGS_CORE_FIELD_VALUE",
        ),
        (
            json!({"core_type": "application", "name": "a", "radar_ring": "adopt"}),
            "RGS_CORE_FIELD_NOT_FOR_TYPE",
        ),
        (
            json!({"core_type": "it_component", "name": "a", "maturity_target": "L3"}),
            "RGS_CORE_FIELD_NOT_FOR_TYPE",
        ),
        (
            json!({"core_type": "initiative", "name": "a", "start": "2027-03-02", "end": "2027-03-01"}),
            "RGS_DATE_RANGE",
        ),
        (
            json!({"core_type": "application", "name": "a", "extra": {"unknown_key": {"kind": "string", "value": "x"}}}),
            "RGS_UNKNOWN_FIELD",
        ),
        (
            json!({"core_type": "service", "name": "a"}),
            "RGS_UNKNOWN_TYPE",
        ),
    ];
    for (fields, code) in cases {
        let error = rig.element(fields.clone()).await.expect_err("refused");
        assert_eq!(error.code(), code, "{fields}");
    }
    assert_eq!(
        rig.count("SELECT count(*) FROM register_items").await,
        0,
        "no row is written"
    );
}

#[tokio::test]
async fn an_initiative_ending_on_its_start_day_is_accepted() {
    let rig = Rig::new().await;
    rig.element(
        json!({"core_type": "initiative", "name": "i", "start": "2027-03-01", "end": "2027-03-01"}),
    )
    .await
    .expect("saved");
}

#[tokio::test]
async fn l0_is_a_score_and_empty_is_not() {
    let rig = Rig::new().await;
    let a = rig
        .element(json!({"core_type": "business_capability", "name": "A", "maturity_current": "L0"}))
        .await
        .unwrap()
        .element
        .id;
    let b = rig.el("business_capability", "B").await;
    let read_a = rig.service.get(Tier::Local, a).await.unwrap();
    let read_b = rig.service.get(Tier::Local, b).await.unwrap();
    assert_eq!(
        serde_json::to_value(read_a.element.element.maturity_current).unwrap(),
        json!("L0")
    );
    assert!(read_b.element.element.maturity_current.is_none());
    let report = rig.report(ReportKey::MaturityGap, json!({})).await.unwrap();
    assert!(report.figures.iter().any(|f| f.key == a.to_string()));
    let unassessed = figure(&report, "not_assessed").as_array().unwrap();
    assert_eq!(unassessed.len(), 1);
    assert_eq!(unassessed[0]["id"], json!(b));
}

#[tokio::test]
async fn parents_are_for_capabilities_and_organisations_of_the_same_type() {
    let rig = Rig::new().await;
    let app = rig.el("application", "app").await;
    let cap = rig.el("business_capability", "cap").await;
    let child = rig
        .element(json!({"core_type": "business_capability", "name": "child", "parent": cap}))
        .await
        .unwrap()
        .element
        .id;
    // Read back with its parent, as is an organisation's.
    let unit = rig.el("organisation", "unit").await;
    let team = json!({"core_type": "organisation", "name": "team", "parent": unit});
    let team = rig.element(team).await.unwrap().element.id;
    for (id, parent) in [(child, cap), (team, unit)] {
        let read = rig.service.get(Tier::Local, id).await.unwrap();
        assert_eq!(read.element.element.parent, Some(parent));
    }
    let error = rig
        .element(json!({"core_type": "application", "name": "a2", "parent": app}))
        .await
        .unwrap_err();
    assert_eq!(error.code(), "RGS_PARENT_NOT_ALLOWED");
    let error = rig
        .element(json!({"core_type": "organisation", "name": "o", "parent": cap}))
        .await
        .unwrap_err();
    assert_eq!(error.code(), "RGS_PARENT_NOT_ALLOWED");
    let error = rig
        .edit(
            cap,
            json!({"core_type": "business_capability", "name": "cap", "parent": child}),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code(), "RGS_PARENT_LOOP");
}

// ---- relations ----

#[tokio::test]
async fn the_dr8_relation_kinds_are_allowed_between_their_types_only() {
    let rig = Rig::new().await;
    let a1 = rig.el("application", "a1").await;
    let a2 = rig.el("application", "a2").await;
    let c1 = rig.el("it_component", "c1").await;
    let c2 = rig.el("it_component", "c2").await;
    let i = rig.el("initiative", "i").await;
    let o = rig.el("objective", "o").await;
    rig.relate("replaces", a1, a2).await.expect("replaces");
    rig.relate("depends_on", c1, c2).await.expect("depends_on");
    rig.relate("contributes_to", i, o)
        .await
        .expect("contributes_to");
    rig.relate("changes", i, c1).await.expect("changes");
    assert_eq!(
        rig.relate("replaces", a1, c1).await.unwrap_err().code(),
        "RGS_RELATION_NOT_ALLOWED"
    );
    let p = rig.el("provider", "p").await;
    let pr = rig.el("process", "pr").await;
    assert_eq!(
        rig.relate("supports", p, pr).await.unwrap_err().code(),
        "RGS_RELATION_NOT_ALLOWED"
    );
}

#[tokio::test]
async fn every_row_of_the_catalogue_is_saved_and_found() {
    let rig = Rig::new().await;
    for (kind, from, to) in ordin_types::domain::register::RELATION_CATALOGUE {
        let a = rig.el(from.as_str(), "from").await;
        let b = rig.el(to.as_str(), "to").await;
        let saved = rig
            .relate(kind, a, b)
            .await
            .unwrap_or_else(|e| panic!("{kind}: {e:?}"));
        let answer = rig
            .service
            .neighbours(NeighboursRequest {
                tier: Tier::Local,
                id: a,
                kinds: vec![],
                direction: Direction::Out,
                depth: 1,
            })
            .await
            .unwrap();
        assert_eq!(answer.relations.len(), 1, "{kind}");
        assert_eq!(answer.relations[0].relation.id, saved.relation.id);
    }
}

#[tokio::test]
async fn pairs_the_catalogue_does_not_allow() {
    let rig = Rig::new().await;
    for (kind, from, to) in [
        ("owns", "application", "organisation"),
        ("replaces", "application", "it_component"),
        ("provides", "application", "provider"),
        ("groups", "application", "platform"),
        ("uses", "process", "data_object"),
        ("made_up", "application", "application"),
    ] {
        let a = rig.el(from, "a").await;
        let b = rig.el(to, "b").await;
        assert_eq!(
            rig.relate(kind, a, b).await.unwrap_err().code(),
            "RGS_RELATION_NOT_ALLOWED",
            "{kind}"
        );
    }
    assert_eq!(
        rig.count("SELECT count(*) FROM register_items WHERE item_kind = 'relation'")
            .await,
        0
    );
}

#[tokio::test]
async fn allowed_pairs_that_break_a_cardinality_rule() {
    let rig = Rig::new().await;
    let i = rig.el("interface", "i").await;
    let p = rig.el("application", "p").await;
    let q = rig.el("application", "q").await;
    rig.relate("provided_by", i, p).await.unwrap();
    assert_eq!(
        rig.relate("provided_by", i, q).await.unwrap_err().code(),
        "RGS_RELATION_CARDINALITY"
    );
    rig.relate("depends_on", p, q).await.unwrap();
    assert_eq!(
        rig.relate("depends_on", p, q).await.unwrap_err().code(),
        "RGS_RELATION_CARDINALITY"
    );
    assert_eq!(
        rig.relate("replaces", p, p).await.unwrap_err().code(),
        "RGS_RELATION_CARDINALITY"
    );
    assert_eq!(
        rig.relate("depends_on", p, p).await.unwrap_err().code(),
        "RGS_RELATION_CARDINALITY"
    );
}

#[tokio::test]
async fn neighbours_by_depth() {
    let rig = Rig::new().await;
    let ids = [
        rig.el("application", "A").await,
        rig.el("application", "B").await,
        rig.el("application", "C").await,
        rig.el("application", "D").await,
    ];
    for w in ids.windows(2) {
        rig.relate("depends_on", w[0], w[1]).await.unwrap();
    }
    for (depth, count) in [(1, 1), (2, 2), (3, 3)] {
        let answer = rig
            .service
            .neighbours(NeighboursRequest {
                tier: Tier::Local,
                id: ids[0],
                kinds: vec![RelationKind("depends_on".into())],
                direction: Direction::Out,
                depth,
            })
            .await
            .unwrap();
        assert_eq!(answer.relations.len(), count, "depth {depth}");
        assert!(!answer.truncated);
    }
}

#[tokio::test]
async fn the_500_row_cap() {
    let rig = Rig::new().await;
    let app = rig.el("application", "app").await;
    for n in 0..600 {
        let c = rig.el("it_component", &format!("c{n}")).await;
        rig.relate("uses", app, c).await.unwrap();
    }
    let answer = rig
        .service
        .neighbours(NeighboursRequest {
            tier: Tier::Local,
            id: app,
            kinds: vec![],
            direction: Direction::Out,
            depth: 1,
        })
        .await
        .unwrap();
    assert_eq!(answer.relations.len(), 500);
    assert!(answer.truncated);
}

#[tokio::test]
async fn relation_validity_period_in_order() {
    let rig = Rig::new().await;
    let a = rig.el("application", "a").await;
    let b = rig.el("application", "b").await;
    let mut fields = serde_json::Map::new();
    fields.insert("kind".into(), json!("replaces"));
    fields.insert("from".into(), json!(a));
    fields.insert("to".into(), json!(b));
    fields.insert("valid_from".into(), json!("2027-02-01"));
    fields.insert("valid_to".into(), json!("2027-01-01"));
    let error = rig
        .service
        .upsert_relation(
            ordin_register::RelationInput { id: None, fields },
            None,
            Default::default(),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code(), "RGS_VALIDITY");
}

// ---- history, search and draft states ----

#[tokio::test]
async fn history_has_three_contiguous_versions() {
    let rig = Rig::new().await;
    let id = rig.el("application", "v1").await;
    rig.edit(id, json!({"core_type": "application", "name": "v2"}))
        .await
        .unwrap();
    rig.edit(id, json!({"core_type": "application", "name": "v3"}))
        .await
        .unwrap();
    let history = rig
        .service
        .history(Tier::Local, id, None, None)
        .await
        .unwrap();
    assert_eq!(history.versions.len(), 3);
    for w in history.versions.windows(2) {
        assert_eq!(w[0].recorded_to, Some(w[1].recorded_at));
    }
    assert_eq!(history.versions[2].recorded_to, None);
}

#[tokio::test]
async fn sql_text_in_a_filter_value_is_matched_literally() {
    let rig = Rig::new().await;
    let name = "x'); DROP TABLE register_items; --";
    let id = rig.el("application", name).await;
    rig.el("application", "other").await;
    let mut search = SearchRequest::all(Tier::Local);
    search.filters = vec![Filter {
        field: "name".into(),
        op: FilterOp::Equals,
        value: json!(name),
    }];
    let page = rig.service.search(search).await.unwrap();
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.items[0].element.id, id);
    assert_eq!(
        rig.count("SELECT count(*) FROM sqlite_master WHERE name = 'register_items'")
            .await,
        1
    );
    // The same text as a search phrase is quoted as an FTS5 string.
    let mut search = SearchRequest::all(Tier::Local);
    search.text = Some(name.into());
    rig.service
        .search(search)
        .await
        .expect("a phrase, not a query");
}

#[tokio::test]
async fn search_filters_are_checked_against_the_model() {
    let rig = Rig::new().await;
    let mut search = SearchRequest::all(Tier::Local);
    search.filters = vec![Filter {
        field: "hosting".into(),
        op: FilterOp::Equals,
        value: json!("x"),
    }];
    assert_eq!(
        rig.service.search(search).await.unwrap_err().code(),
        "RGS_FILTER_FIELD_UNKNOWN"
    );
    let mut search = SearchRequest::all(Tier::Local);
    search.filters = vec![Filter {
        field: "criticality".into(),
        op: FilterOp::Contains,
        value: json!("hi"),
    }];
    assert_eq!(
        rig.service.search(search).await.unwrap_err().code(),
        "RGS_FILTER_OPERATOR"
    );
    let mut search = SearchRequest::all(Tier::Local);
    search.tier = Tier::Shared;
    assert_eq!(
        rig.service.search(search).await.unwrap_err().code(),
        "RGS_NOT_CONNECTED"
    );
}

#[tokio::test]
async fn search_by_text_type_tag_filter_and_page() {
    let rig = Rig::new().await;
    rig.service
        .declare_field(ExtraFieldDecl {
            core_type: CoreType::Application,
            key: FieldKey("hosting".into()),
            kind: ExtraFieldKind::Enum,
            label: "Hosting".into(),
            enum_values: vec!["cloud".into(), "on_premises".into()],
        })
        .await
        .unwrap();
    for n in 0..5 {
        rig.element(json!({"core_type": "application", "name": format!("Payments {n}"), "tags": ["finance"], "criticality": "high",
                           "extra": {"hosting": {"kind": "enum", "value": if n % 2 == 0 { "cloud" } else { "on_premises" }}}}))
            .await
            .unwrap();
    }
    rig.el("it_component", "Payments engine").await;
    let mut search = SearchRequest::all(Tier::Local);
    search.text = Some("payments".into());
    assert_eq!(
        rig.service
            .search(search.clone())
            .await
            .unwrap()
            .items
            .len(),
        6
    );
    search.types = vec![CoreType::Application];
    search.tag = Some("finance".into());
    search.filters = vec![Filter {
        field: "extra.hosting".into(),
        op: FilterOp::Equals,
        value: json!("cloud"),
    }];
    assert_eq!(
        rig.service
            .search(search.clone())
            .await
            .unwrap()
            .items
            .len(),
        3
    );
    search.filters = vec![];
    search.limit = 2;
    let first = rig.service.search(search.clone()).await.unwrap();
    assert_eq!(first.items.len(), 2);
    search.cursor = Some(
        serde_json::to_value(first.next_cursor.unwrap())
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned(),
    );
    let second = rig.service.search(search).await.unwrap();
    assert_eq!(second.items.len(), 2);
    assert_ne!(first.items[0].element.id, second.items[0].element.id);
}

#[tokio::test]
async fn draft_state_table() {
    let rig = Rig::new().await;
    let id = rig.el("application", "a").await;
    let state = |o: &ordin_register::ElementOut| o.meta.unwrap().state;
    let read = rig.service.get(Tier::Local, id).await.unwrap();
    assert_eq!(state(&read.element), DraftState::New);
    let edited = rig
        .edit(id, json!({"core_type": "application", "name": "b"}))
        .await
        .unwrap();
    assert_eq!(state(&edited), DraftState::New, "new stays new");
    rig.service.delete(id).await.unwrap();
    assert_eq!(
        rig.service.get(Tier::Local, id).await.unwrap_err().code(),
        "RGS_NOT_FOUND",
        "a new item is removed at once"
    );
    // A stale local base refuses the write.
    let id = rig.el("application", "c").await;
    let error = rig
        .service
        .upsert_element(
            ordin_register::ElementInput {
                id: Some(id),
                fields: json!({"core_type": "application", "name": "d"})
                    .as_object()
                    .unwrap()
                    .clone(),
            },
            Some(7),
            Default::default(),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code(), "RGS_VERSION_STALE");
    let status = rig.service.status().await.unwrap();
    assert_eq!((status.changes, status.conflicts), (1, 0));
}

/// The desktop's modules share one file: a write of the register goes through while another module
/// writes too.
#[tokio::test(flavor = "multi_thread")]
async fn a_write_goes_through_beside_another_modules_writes() {
    let rig = Rig::new().await;
    let id = rig.el("application", "a").await;
    let pool = rig.store.sqlite().expect("sqlite").clone();
    sqlx::query("CREATE TABLE other_module (n INTEGER)")
        .execute(&pool)
        .await
        .unwrap();
    let writer = tokio::spawn(async move {
        loop {
            sqlx::query("INSERT INTO other_module VALUES (1)")
                .execute(&pool)
                .await
                .expect("the other module's write");
            tokio::time::sleep(std::time::Duration::from_micros(200)).await;
        }
    });
    for n in 0..200 {
        rig.edit(
            id,
            json!({"core_type": "application", "name": format!("a{n}")}),
        )
        .await
        .unwrap_or_else(|e| panic!("edit {n}: {e:?}"));
    }
    writer.abort();
}

// ---- permissions through the tool ----

mod tool {
    use super::*;
    use ordin_mcp_front::{
        CallVia, ProgressSink, ServerName, ToolCallContext, ToolCaller, ToolKey,
    };
    use ordin_types::{AgentInstanceId, RunId, ToolRequestId, WorkspaceId};

    fn ctx(caller: ToolCaller, ws: WorkspaceId, agent: AgentInstanceId) -> ToolCallContext {
        ToolCallContext {
            run_id: RunId::new(),
            workspace_id: ws,
            agent_instance_id: agent,
            caller,
            scope_id: None,
            coding_task_id: None,
            call_id: ToolRequestId::new(),
            correlation_id: "c".into(),
            deadline: std::time::Instant::now() + std::time::Duration::from_secs(30),
            cancel: tokio_util::sync::CancellationToken::new(),
            progress: ProgressSink::detached(),
            only_needed_parts: false,
            via: CallVia::Harness,
        }
    }

    fn key() -> ToolKey {
        ToolKey {
            server: ServerName::new("register").unwrap(),
            tool: "register".into(),
        }
    }

    fn grant(
        caller: ToolCaller,
        ws: WorkspaceId,
        agent: AgentInstanceId,
    ) -> ordin_mcp_front::SessionGrant {
        serde_json::from_value(json!({
            "run_id": RunId::new(), "workspace_id": ws, "agent_instance_id": agent,
            "harness": "claude_code", "profile": "desktop", "caller": caller
        }))
        .expect("a grant")
    }

    #[tokio::test]
    async fn permissions_per_action_and_level() {
        let rig = Rig::new().await;
        let provider = rig.registers.tool_provider();
        let ws = rig.workspace().await;
        let agent = AgentInstanceId::new();
        let args = |action: &str, app: ordin_types::RegisterItemId| match action {
            "search" => json!({"action": "search"}),
            "get" | "history" => json!({"action": action, "id": app}),
            "neighbours" => {
                json!({"action": "neighbours", "id": app, "direction": "out", "depth": 1})
            }
            "report" => json!({"action": "report", "key": "inventory"}),
            "status" => json!({"action": "status"}),
            "upsert" => {
                json!({"action": "upsert", "element": {"core_type": "application", "name": "n"}})
            }
            "delete" => json!({"action": "delete", "id": app}),
            _ => json!({"action": action, "message": "m"}),
        };
        let actions = [
            "search",
            "get",
            "neighbours",
            "history",
            "report",
            "status",
            "upsert",
            "pull",
            "publish",
            "delete",
        ];
        for level in [
            None,
            Some(RegisterAccess::Read),
            Some(RegisterAccess::ReadAndEdit),
            Some(RegisterAccess::ReadEditAndAskToPublish),
        ] {
            rig.registers.set_access(ws, agent, level).await.unwrap();
            assert_eq!(
                rig.registers.access(ws, agent).await.unwrap(),
                level.unwrap_or(RegisterAccess::None)
            );
            let offered = provider
                .offer(&grant(ToolCaller::Agent, ws, agent))
                .await
                .unwrap();
            assert_eq!(
                offered.is_empty(),
                level.is_none(),
                "{level:?}: offered only above none"
            );
            let have = level.unwrap_or(RegisterAccess::None);
            let app = rig.el("application", "a").await;
            for action in actions {
                let outcome = provider
                    .call(ctx(ToolCaller::Agent, ws, agent), &key(), args(action, app))
                    .await;
                let needed = match action {
                    "upsert" | "delete" | "pull" => RegisterAccess::ReadAndEdit,
                    "publish" => RegisterAccess::ReadEditAndAskToPublish,
                    _ => RegisterAccess::Read,
                };
                match outcome {
                    Err(f) if f.code == "RGS_PERMISSION" => {
                        assert!(have < needed, "{level:?} {action}: refused but allowed")
                    }
                    Ok(_) => assert!(
                        have >= needed,
                        "{level:?} {action}: answered but not allowed"
                    ),
                    // The shared tier is not connected in this rig: publish and pull answer so.
                    Err(f) => {
                        assert!(have >= needed, "{level:?} {action}: {}", f.code);
                        assert_eq!(f.code, "RGS_NOT_CONNECTED", "{action}");
                    }
                }
            }
        }
        // Ordin always has the top level.
        assert_eq!(
            provider
                .offer(&grant(ToolCaller::Ordin, ws, agent))
                .await
                .unwrap()
                .len(),
            1
        );
    }

    // ---- an agent's write changes what it sends ----

    /// One call of the tool by Ordin: the structured answer, or the refusal's code.
    async fn ask(rig: &Rig, arguments: Value) -> Result<Value, String> {
        let provider = rig.registers.tool_provider();
        provider
            .check_arguments(&key(), &arguments)
            .expect("arguments");
        provider
            .call(
                ctx(
                    ToolCaller::Ordin,
                    rig.workspace().await,
                    AgentInstanceId::new(),
                ),
                &key(),
                arguments,
            )
            .await
            .map(|out| out.structured.expect("structured"))
            .map_err(|f| f.code)
    }

    /// A string field `site` and a choice `hosting` on a core type.
    async fn declare(rig: &Rig, core_type: CoreType) {
        for (key, kind, enum_values) in [
            ("site", ExtraFieldKind::String, vec![]),
            (
                "hosting",
                ExtraFieldKind::Enum,
                vec!["cloud".to_owned(), "own".to_owned()],
            ),
        ] {
            rig.service
                .declare_field(ExtraFieldDecl {
                    core_type,
                    key: FieldKey(key.into()),
                    kind,
                    label: key.into(),
                    enum_values,
                })
                .await
                .expect("declared");
        }
    }

    /// Every field an element of the type may carry, with a value.
    fn full(t: CoreType) -> Value {
        let mut fields = json!({
            "core_type": t, "name": "Payroll", "description": "old", "status": "archived",
            "lifecycle": [{"phase": "active", "start": "2026-01-01"}], "tags": ["a", "b"],
            "subtype": "s", "owner_note": "o", "criticality": "high",
            "extra": { "hosting": {"kind": "enum", "value": "cloud"},
                       "site": {"kind": "string", "value": "Leeds"} }
        });
        let own = match t {
            CoreType::ItComponent => {
                json!({"radar_ring": "trial", "radar_quadrant": "tools", "radar_note": "n"})
            }
            CoreType::BusinessCapability => {
                json!({"maturity_current": "L2", "maturity_target": "L4",
                       "maturity_assessed_on": "2026-12-01", "maturity_note": "n"})
            }
            CoreType::Application => {
                json!({"business_fit": "adequate", "technical_fit": "poor",
                       "fit_assessed_on": "2026-12-01", "fit_note": "n"})
            }
            CoreType::Initiative | CoreType::Objective => {
                json!({"start": "2027-06-01", "end": "2027-12-31"})
            }
            _ => json!({}),
        };
        for (key, value) in own.as_object().unwrap() {
            fields[key] = value.clone();
        }
        fields
    }

    async fn stored(rig: &Rig, id: ordin_types::RegisterItemId) -> Value {
        ask(rig, json!({"action": "get", "id": id})).await.unwrap()["element"].clone()
    }

    // Scenario Outline: Happy path — the rest of an element stays
    // spec: ordin-desktop/components/RegisterService#RGS-PU-1
    #[tokio::test]
    async fn an_agent_changes_one_field_of_an_element_and_the_rest_stays() {
        let rig = Rig::new().await;
        for t in CoreType::ALL {
            declare(&rig, t).await;
            let mut fields = full(t);
            if matches!(t, CoreType::BusinessCapability | CoreType::Organisation) {
                fields["parent"] = json!(rig.el(t.as_str(), "above").await);
            }
            let id = rig.element(fields).await.expect("written").element.id;
            let before = stored(&rig, id).await;
            ask(
                &rig,
                json!({"action": "upsert", "element": {"id": id, "description": "new"}}),
            )
            .await
            .unwrap_or_else(|code| panic!("{t:?}: {code}"));

            let mut expected = before.clone();
            expected["element"]["description"] = json!("new");
            expected["meta"]["version"] = json!(before["meta"]["version"].as_u64().unwrap() + 1);
            assert_eq!(stored(&rig, id).await, expected, "{t:?}");
            let history = ask(&rig, json!({"action": "history", "id": id}))
                .await
                .unwrap();
            let versions = history["versions"].as_array().unwrap();
            assert_eq!(versions.len(), 2, "{t:?}");
            assert!(history.to_string().contains("\"old\""), "{t:?}");
        }
    }

    // The silent loss this rule ends: a write that was accepted and cleared what it left out.
    // spec: ordin-desktop/components/RegisterService#RGS-PU-1
    #[tokio::test]
    async fn an_agent_that_sends_type_and_name_loses_nothing_else() {
        let rig = Rig::new().await;
        let id = rig
            .element(
                json!({"core_type": "application", "name": "a", "tags": ["t"], "owner_note": "o"}),
            )
            .await
            .unwrap()
            .element
            .id;
        ask(
            &rig,
            json!({"action": "upsert", "element":
                {"id": id, "core_type": "application", "name": "a", "description": "new"}}),
        )
        .await
        .unwrap();
        let read = stored(&rig, id).await;
        assert_eq!(read["element"]["description"], "new");
        assert_eq!(read["element"]["tags"], json!(["t"]));
        assert_eq!(read["element"]["owner_note"], "o");
    }

    // Scenario: Happy path — a relation
    // spec: ordin-desktop/components/RegisterService#RGS-PU-1
    #[tokio::test]
    async fn an_agent_changes_one_field_of_a_relation_and_the_rest_stays() {
        let rig = Rig::new().await;
        let from = rig.el("application", "a").await;
        let to = rig.el("application", "b").await;
        let written = ask(
            &rig,
            json!({"action": "upsert", "relation": {
                "kind": "replaces", "from": from, "to": to, "description": "why",
                "valid_from": "2027-01-01", "valid_to": "2027-06-30",
                "extra": {"cost": {"kind": "number", "value": 2.5}}
            }}),
        )
        .await
        .unwrap();
        let id = written["relation"]["id"].clone();
        let changed = ask(
            &rig,
            json!({"action": "upsert", "relation": {"id": id, "valid_to": "2027-09-30"}}),
        )
        .await
        .unwrap();
        let mut expected = written["relation"].clone();
        expected["valid_to"] = json!("2027-09-30");
        assert_eq!(changed["relation"], expected);

        for (fields, code) in [
            (json!({"kind": null}), "RGS_RELATION_NOT_ALLOWED"),
            (json!({"from": null}), "RGS_NOT_FOUND"),
            (json!({"valid_to": "2026-01-01"}), "RGS_VALIDITY"),
        ] {
            let mut relation = fields.clone();
            relation["id"] = id.clone();
            assert_eq!(
                ask(&rig, json!({"action": "upsert", "relation": relation})).await,
                Err(code.to_owned()),
                "{fields}"
            );
        }
        let cleared = ask(
            &rig,
            json!({"action": "upsert", "relation": {"id": id, "description": null, "valid_from": null, "extra": null}}),
        )
        .await
        .unwrap()["relation"]
            .clone();
        assert_eq!(cleared["description"], "");
        assert!(cleared["valid_from"].is_null());
        assert_eq!(cleared["extra"], json!({}));
        assert_eq!(cleared["valid_to"], "2027-09-30");
    }

    // Scenarios: Happy path — clearing; Edge case — a list is replaced whole
    // spec: ordin-desktop/components/RegisterService#RGS-PU-2
    // spec: ordin-desktop/components/RegisterService#RGS-PU-3
    #[tokio::test]
    async fn an_agent_clears_with_null_and_replaces_a_list_whole() {
        let rig = Rig::new().await;
        declare(&rig, CoreType::Application).await;
        let id = rig
            .element(full(CoreType::Application))
            .await
            .unwrap()
            .element
            .id;
        let change = |mut fields: Value| {
            fields["id"] = json!(id);
            ask(&rig, json!({"action": "upsert", "element": fields}))
        };
        let read = change(json!({"tags": ["c"]})).await.unwrap()["element"].clone();
        assert_eq!(read["tags"], json!(["c"]));

        let read = change(json!({"extra": {"hosting": {"kind": "enum", "value": "own"}}}))
            .await
            .unwrap()["element"]
            .clone();
        assert_eq!(read["extra"]["hosting"]["value"], "own");
        assert_eq!(read["extra"]["site"]["value"], "Leeds");

        let read = change(json!({
            "owner_note": null, "tags": null, "status": null, "criticality": null, "extra": {"site": null}
        }))
        .await
        .unwrap()["element"]
            .clone();
        assert!(read["owner_note"].is_null());
        assert_eq!(read["tags"], json!([]));
        assert_eq!(read["status"], "active");
        assert_eq!(read["criticality"], "none");
        assert_eq!(
            read["extra"],
            json!({"hosting": {"kind": "enum", "value": "own"}})
        );
        assert_eq!(read["business_fit"], "adequate");

        // A key without a value stays without one, and the whole of `extra` can go.
        change(json!({"extra": {"site": null}})).await.unwrap();
        let read = change(json!({"extra": null})).await.unwrap()["element"].clone();
        assert_eq!(read["extra"], json!({}));
    }

    // Scenario: Edge case — a parent that is gone
    // spec: ordin-desktop/components/RegisterService#RGS-PU-4
    #[tokio::test]
    async fn an_agent_edits_an_element_whose_parent_was_deleted() {
        let rig = Rig::new().await;
        let above = rig.el("business_capability", "above").await;
        let id = rig
            .element(json!({"core_type": "business_capability", "name": "a", "parent": above}))
            .await
            .unwrap()
            .element
            .id;
        ask(&rig, json!({"action": "delete", "id": above}))
            .await
            .unwrap();
        let read = ask(
            &rig,
            json!({"action": "upsert", "element": {"id": id, "description": "new"}}),
        )
        .await
        .unwrap();
        assert_eq!(read["element"]["parent"], json!(above));
        assert_eq!(read["element"]["description"], "new");
        // Naming it is a choice of parent, and it is checked.
        assert_eq!(
            ask(
                &rig,
                json!({"action": "upsert", "element": {"id": id, "parent": above}}),
            )
            .await,
            Err("RGS_PARENT_NOT_ALLOWED".into())
        );
    }

    // Scenario: Edge case — two agents, two fields
    // spec: ordin-desktop/components/RegisterService#RGS-PU-1
    #[tokio::test]
    async fn two_agents_that_change_two_fields_both_hold() {
        let rig = Rig::new().await;
        let id = rig.el("application", "a").await;
        let (one, two) = tokio::join!(
            ask(
                &rig,
                json!({"action": "upsert", "element": {"id": id, "description": "d"}}),
            ),
            ask(
                &rig,
                json!({"action": "upsert", "element": {"id": id, "tags": ["t"]}}),
            ),
        );
        one.unwrap();
        two.unwrap();
        let read = stored(&rig, id).await;
        assert_eq!(read["element"]["description"], "d");
        assert_eq!(read["element"]["tags"], json!(["t"]));
    }

    // Scenario: Edge case — the person's form
    // spec: ordin-desktop/components/RegisterService#RGS-PU-6
    #[tokio::test]
    async fn a_field_the_persons_form_leaves_out_is_cleared() {
        let rig = Rig::new().await;
        let id = rig
            .element(
                json!({"core_type": "application", "name": "a", "tags": ["t"], "description": "d"}),
            )
            .await
            .unwrap()
            .element
            .id;
        rig.edit(id, json!({"core_type": "application", "name": "a"}))
            .await
            .unwrap();
        let read = stored(&rig, id).await;
        assert_eq!(read["element"]["tags"], json!([]));
        assert_eq!(read["element"]["description"], "");
    }

    // Scenario Outline: Error path — refused, and nothing is written
    // spec: ordin-desktop/components/RegisterService#RGS-PU-4
    // spec: ordin-desktop/components/RegisterService#RGS-PU-5
    #[tokio::test]
    async fn an_agents_refused_change_writes_nothing() {
        let rig = Rig::new().await;
        declare(&rig, CoreType::Application).await;
        let app = rig
            .element(full(CoreType::Application))
            .await
            .unwrap()
            .element
            .id;
        rig.edit(app, full(CoreType::Application)).await.unwrap();
        let initiative = rig
            .element(json!({"core_type": "initiative", "name": "i", "start": "2027-06-01"}))
            .await
            .unwrap()
            .element
            .id;
        for (id, base, fields, code) in [
            (app, None, json!({"name": null}), "RGS_CORE_FIELD_VALUE"),
            (app, None, json!({"core_type": null}), "RGS_UNKNOWN_TYPE"),
            (
                app,
                None,
                json!({"core_type": "provider"}),
                "RGS_CORE_FIELD_NOT_FOR_TYPE",
            ),
            (app, None, json!({"nope": null}), "RGS_UNKNOWN_FIELD"),
            (
                app,
                None,
                json!({"extra": {"nope": {"kind": "string", "value": "x"}}}),
                "RGS_UNKNOWN_FIELD",
            ),
            (
                app,
                Some(1),
                json!({"description": "new"}),
                "RGS_VERSION_STALE",
            ),
            (
                initiative,
                None,
                json!({"end": "2027-01-01"}),
                "RGS_DATE_RANGE",
            ),
        ] {
            let before = stored(&rig, id).await;
            let mut arguments = json!({"action": "upsert", "element": fields.clone()});
            arguments["element"]["id"] = json!(id);
            if let Some(base) = base {
                arguments["base"] = json!(base);
            }
            assert_eq!(ask(&rig, arguments).await, Err(code.to_owned()), "{fields}");
            assert_eq!(stored(&rig, id).await, before, "{fields}");
        }
        let items = rig.count("SELECT count(*) FROM register_items").await;
        for (element, code) in [
            (json!({"core_type": "application"}), "RGS_CORE_FIELD_VALUE"),
            (
                json!({"id": ordin_types::RegisterItemId::new(), "description": "d"}),
                "RGS_UNKNOWN_TYPE",
            ),
        ] {
            assert_eq!(
                ask(&rig, json!({"action": "upsert", "element": element})).await,
                Err(code.to_owned())
            );
        }
        assert_eq!(
            rig.count("SELECT count(*) FROM register_items").await,
            items
        );
    }

    async fn plan_of(rig: &Rig, id: ordin_types::RegisterItemId) -> Value {
        ask(rig, json!({"action": "get_planning", "id": id}))
            .await
            .unwrap()["record"]
            .clone()
    }

    async fn plan_change(
        rig: &Rig,
        id: ordin_types::RegisterItemId,
        mut fields: Value,
    ) -> Result<Value, String> {
        fields["id"] = json!(id);
        ask(rig, json!({"action": "upsert_planning", "record": fields})).await
    }

    // Scenario Outline: Happy path — each kind of planning record an agent may change
    // spec: ordin-desktop/components/RegisterService#RGS-PU-1
    #[tokio::test]
    async fn an_agent_changes_one_field_of_a_planning_record_and_the_rest_stays() {
        let rig = Rig::new().await;
        let app = rig.el("application", "A").await;
        let other = rig.el("application", "B").await;
        let component = rig.el("it_component", "C").await;
        let family = rig.el("technical_stack", "F").await;
        let objective = rig.el("objective", "O").await;
        let end = rig.target("End", "2030-12-31").await;
        let target = rig
            .planned(json!({"kind": "target", "name": "T", "description": "old", "scope": "s",
                "date": "2028-12-31", "status": "archived", "objectives": [objective], "leads_to": end,
                "owner_note": "o", "review_on": "2027-06-01"}))
            .await;
        let line = rig
            .planned(
                json!({"kind": "target_line", "target": end, "outcome": "replace", "item": app,
                "replacement": other, "note": "old"}),
            )
            .await;
        let pattern = rig
            .planned(json!({"kind": "pattern", "name": "P", "description": "old", "status": "active",
                "owner_note": "o", "review_on": "2027-06-01", "application_place": {"column": 1, "row": 2}}))
            .await;
        let role = rig
            .planned(json!({"kind": "pattern_role", "pattern": pattern, "name": "R", "description": "old",
                "required": true, "expects": "it_component", "approved": [component], "family": family,
                "block": "queue", "place": {"column": 2, "row": 1}}))
            .await;
        let following = rig
            .planned(json!({"kind": "pattern_following", "pattern": pattern, "application": app}))
            .await;
        let link = rig
            .planned(
                json!({"kind": "pattern_link", "pattern": pattern, "from": role, "link": "calls",
                "label": "old"}),
            )
            .await;
        for (id, field, value) in [
            (target, "description", json!("new")),
            (line, "note", json!("new")),
            (pattern, "description", json!("new")),
            (role, "description", json!("new")),
            (following, "application", json!(other)),
            (link, "label", json!("new")),
        ] {
            let before = plan_of(&rig, id).await;
            let mut fields = json!({});
            fields[field] = value.clone();
            plan_change(&rig, id, fields)
                .await
                .unwrap_or_else(|code| panic!("{before}: {code}"));
            let mut expected = before.clone();
            expected["record"][field] = value;
            expected["meta"]["version"] = json!(before["meta"]["version"].as_u64().unwrap() + 1);
            assert_eq!(plan_of(&rig, id).await, expected);
        }

        // An object and a list are replaced whole, and `null` clears each.
        let read = plan_change(
            &rig,
            role,
            json!({"approved": null, "family": null, "block": null, "place": {"column": 3, "row": 3}}),
        )
        .await
        .unwrap()["record"]
            .clone();
        assert_eq!(read["approved"], json!([]));
        assert!(read["family"].is_null());
        assert_eq!(read["block"], "service");
        assert_eq!(read["place"], json!({"column": 3, "row": 3}));
        assert_eq!(read["description"], "new");
    }

    // Scenario: Edge case — a line a person has confirmed; Scenario Outline: Error path
    // spec: ordin-desktop/components/RegisterService#RGS-PU-4
    #[tokio::test]
    async fn an_agent_edits_a_line_a_person_confirmed_and_cannot_undo_it() {
        let rig = Rig::new().await;
        let capability = rig.el("business_capability", "Pay").await;
        let app = rig.el("application", "A").await;
        let work = rig.el("initiative", "I").await;
        let target = rig.target("T", "2028-12-31").await;
        let line = rig
            .planned(
                json!({"kind": "target_line", "target": target, "outcome": "change", "item": app,
                "initiatives": [work], "done": {"on": "2026-12-01", "note": "n"}}),
            )
            .await;
        let raise = rig
            .planned(
                json!({"kind": "target_line", "target": target, "outcome": "change", "item": capability,
                "wanted_maturity": "L4"}),
            )
            .await;
        let before = plan_of(&rig, line).await;
        plan_change(&rig, line, json!({"note": "new"}))
            .await
            .unwrap();
        let mut expected = before.clone();
        expected["record"]["note"] = json!("new");
        expected["meta"]["version"] = json!(before["meta"]["version"].as_u64().unwrap() + 1);
        assert_eq!(plan_of(&rig, line).await, expected);

        for (fields, code) in [
            (json!({"initiatives": null}), "RGS_PERSON_ONLY"),
            (json!({"done": null}), "RGS_PERSON_ONLY"),
            (json!({"outcome": null}), "RGS_CORE_FIELD_VALUE"),
            (json!({"kind": "pattern"}), "RGS_NOT_FOUND"),
            (json!({"nope": 1}), "RGS_UNKNOWN_FIELD"),
        ] {
            assert_eq!(
                plan_change(&rig, line, fields.clone()).await,
                Err(code.to_owned()),
                "{fields}"
            );
            assert_eq!(plan_of(&rig, line).await, expected, "{fields}");
        }
        assert_eq!(
            plan_change(&rig, raise, json!({"outcome": "keep"})).await,
            Err("RGS_PLANNING_OUTCOME".into())
        );
        plan_change(
            &rig,
            raise,
            json!({"outcome": "keep", "wanted_maturity": null}),
        )
        .await
        .unwrap();

        // An exception stays the person's, and so does what an agreement fixes.
        let pattern = rig.planned(json!({"kind": "pattern", "name": "P"})).await;
        let role = rig
            .planned(json!({"kind": "pattern_role", "pattern": pattern, "name": "R", "required": true, "expects": "it_component"}))
            .await;
        let following = rig
            .planned(json!({"kind": "pattern_following", "pattern": pattern, "application": app}))
            .await;
        let exception = rig
            .planned(json!({"kind": "pattern_exception", "following": following, "role": role, "reason": "r", "ends_on": "2027-12-31"}))
            .await;
        assert_eq!(
            plan_change(&rig, exception, json!({"reason": "new"})).await,
            Err("RGS_PERSON_ONLY".into())
        );
        rig.planned(json!({"id": target, "kind": "target", "name": "T", "date": "2028-12-31", "state": "agreed"}))
            .await;
        assert_eq!(
            plan_change(&rig, target, json!({"date": "2029-12-31"})).await,
            Err("RGS_TARGET_AGREED".into())
        );
        assert_eq!(
            plan_change(&rig, target, json!({"state": null})).await,
            Err("RGS_PERSON_ONLY".into())
        );
    }

    // Scenario Outline: Error path — what an agent may not do; Scenario: An agent's levels
    // spec: ordin-desktop/components/RegisterService#RGS-TP-6
    #[tokio::test]
    async fn an_agent_reaches_targets_within_its_level_and_never_decides() {
        let rig = Rig::new().await;
        let provider = rig.registers.tool_provider();
        let (ws, agent) = (rig.workspace().await, AgentInstanceId::new());
        let call = |arguments: Value| {
            let provider = provider.clone();
            async move {
                provider.check_arguments(&key(), &arguments).unwrap();
                provider
                    .call(ctx(ToolCaller::Agent, ws, agent), &key(), arguments)
                    .await
                    .map(|out| out.structured.unwrap())
                    .map_err(|f| f.code)
            }
        };
        let app = rig.el("application", "A").await;
        let work = rig.el("initiative", "I").await;
        let target = rig.target("One platform", "2028-12-31").await;
        let line = rig
            .planned(
                json!({"kind": "target_line", "target": target, "outcome": "change", "item": app}),
            )
            .await;
        let pattern = rig.planned(json!({"kind": "pattern", "name": "P"})).await;
        let role = rig
            .planned(json!({"kind": "pattern_role", "pattern": pattern, "name": "R", "required": true, "expects": "it_component"}))
            .await;
        let following = rig
            .planned(json!({"kind": "pattern_following", "pattern": pattern, "application": app}))
            .await;
        let draft = json!({"action": "upsert_planning", "record": {"kind": "target", "name": "Drafted", "date": "2028-12-31"}});

        let read = Some(RegisterAccess::Read);
        rig.registers.set_access(ws, agent, read).await.unwrap();
        let listed = call(json!({"action": "list_planning", "kind": "target"}))
            .await
            .unwrap();
        assert_eq!(listed["items"][0]["record"]["name"], "One platform");
        let got = call(json!({"action": "get_planning", "id": target}))
            .await
            .unwrap();
        assert_eq!(got["children"][0]["record"]["item_name"], "A");
        let gap = json!({"action": "report", "key": "target_gap", "params": {"target": target}});
        assert_eq!(
            call(gap).await.unwrap()["figures"]
                .as_array()
                .unwrap()
                .len(),
            5
        );
        assert_eq!(call(draft.clone()).await.unwrap_err(), "RGS_PERMISSION");

        let top = Some(RegisterAccess::ReadEditAndAskToPublish);
        rig.registers.set_access(ws, agent, top).await.unwrap();
        let drafted = call(draft).await.unwrap();
        assert_eq!(drafted["record"]["state"], "draft");
        let base = json!({"id": line, "kind": "target_line", "target": target, "outcome": "change", "item": app});
        let with = |field: &str, value: Value| {
            let mut record = base.clone();
            record[field] = value;
            record
        };
        for record in [
            json!({"id": target, "kind": "target", "name": "One platform", "date": "2028-12-31", "state": "agreed"}),
            with("initiatives", json!([work])),
            with("done", json!({"on": "2027-01-01", "note": "n"})),
            json!({"kind": "pattern_exception", "following": following, "role": role, "reason": "r", "ends_on": "2027-12-31"}),
        ] {
            let refused = call(json!({"action": "upsert_planning", "record": record})).await;
            assert_eq!(refused.unwrap_err(), "RGS_PERSON_ONLY", "{record}");
        }
        rig.planned(json!({"id": target, "kind": "target", "name": "One platform", "date": "2028-12-31", "state": "agreed"}))
            .await;
        let exception = rig
            .planned(json!({"kind": "pattern_exception", "following": following, "role": role, "reason": "r", "ends_on": "2027-12-31"}))
            .await;
        for id in [target, exception, following] {
            let refused = call(json!({"action": "delete", "id": id})).await;
            assert_eq!(refused.unwrap_err(), "RGS_PERSON_ONLY");
        }
        call(json!({"action": "delete", "id": drafted["record"]["id"]}))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn the_report_action_answers_the_portfolio_and_the_matrix() {
        let rig = Rig::new().await;
        let provider = rig.registers.tool_provider();
        for (key_name, params, figures) in [
            ("portfolio", json!({}), 5),
            (
                "matrix",
                json!({"rows": "application", "columns": "business_capability"}),
                3,
            ),
        ] {
            let arguments = json!({"action": "report", "key": key_name, "params": params});
            provider.check_arguments(&key(), &arguments).unwrap();
            let answer = provider
                .call(
                    ctx(
                        ToolCaller::Ordin,
                        rig.workspace().await,
                        AgentInstanceId::new(),
                    ),
                    &key(),
                    arguments,
                )
                .await
                .unwrap_or_else(|f| panic!("{key_name}: {}", f.code))
                .structured
                .unwrap();
            let answer = answer.get("report").unwrap_or(&answer);
            assert_eq!(answer["figures"].as_array().unwrap().len(), figures);
        }
    }

    #[tokio::test]
    async fn the_argument_check_names_an_unknown_filter_field() {
        let rig = Rig::new().await;
        let provider = rig.registers.tool_provider();
        let problem = provider
            .check_arguments(&key(), &json!({"action": "search", "filters": [{"field": "nope", "op": "equals", "value": 1}]}))
            .unwrap_err();
        assert_eq!(problem.at, "/filters/0/field");
        assert_eq!(problem.reason, "RGS_FILTER_FIELD_UNKNOWN");
        assert!(provider
            .check_arguments(&key(), &json!({"action": "neighbours", "depth": 4}))
            .is_err());
        assert!(provider
            .check_arguments(&key(), &json!({"action": "search", "limit": 201}))
            .is_err());
        provider.check_arguments(&key(), &json!({"action": "search", "filters": [{"field": "lifecycle.phase_out", "op": "before", "value": "2027-01-01"}]})).unwrap();
    }
}

// ---- the connector boundary ----

#[tokio::test]
async fn connector_import_manifest_and_provenance() {
    let rig = Rig::new().await;
    let element = |scope: &str, id: &str, core_type: &str, name: &str| ImportRow {
        scope: scope.into(),
        external_id: id.into(),
        external_revision: Some("r1".into()),
        item: ImportItem::Element {
            fields: json!({"core_type": core_type, "name": name})
                .as_object()
                .unwrap()
                .clone(),
        },
    };
    let first = rig
        .service
        .import_change_set(
            connector(),
            ImportBatch {
                rows: vec![element("s", "linked", "application", "L")],
            },
        )
        .await
        .unwrap();
    assert_eq!(first.created, 1);
    let linked = rig
        .service
        .search(SearchRequest::all(Tier::Local))
        .await
        .unwrap()
        .items[0]
        .element
        .clone();
    assert_eq!(
        serde_json::to_value(&linked.provenance).unwrap(),
        json!({"source": "connector", "name": "fixture"})
    );
    assert_eq!(linked.external_links.len(), 1);
    let manifest = rig
        .service
        .import_change_set(
            connector(),
            ImportBatch {
                rows: vec![
                    element("s", "linked", "application", "L updated"),
                    element("s", "fresh", "application", "F"),
                    element("s", "odd", "service", "X"),
                    ImportRow {
                        scope: "s".into(),
                        external_id: "rel".into(),
                        external_revision: None,
                        item: ImportItem::Relation {
                            kind: "owns".into(),
                            from_external_id: "linked".into(),
                            to_external_id: "fresh".into(),
                        },
                    },
                ],
            },
        )
        .await
        .unwrap();
    assert_eq!((manifest.created, manifest.updated), (1, 1));
    assert_eq!(manifest.rejected.len(), 2);
    assert_eq!(manifest.rejected[0].index, 2);
    assert_eq!(manifest.rejected[0].reason, "RGS_UNKNOWN_TYPE");
    assert_eq!(manifest.rejected[1].reason, "RGS_RELATION_NOT_ALLOWED");
    let read = rig.service.get(Tier::Local, linked.id).await.unwrap();
    assert_eq!(read.element.element.name, "L updated");
    // A person's edit keeps the item's own provenance local.
    let edited = rig
        .edit(
            linked.id,
            json!({"core_type": "application", "name": "mine"}),
        )
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(&edited.element.provenance).unwrap(),
        json!({"source": "local"})
    );
    // Export returns the link and the values last exchanged.
    let exported = rig
        .service
        .export_selection(connector(), vec![linked.id])
        .await
        .unwrap();
    assert_eq!(exported[0].links.len(), 1);
    assert_eq!(
        exported[0].last_exchanged.as_ref().unwrap()["name"],
        json!("L updated")
    );
}

#[tokio::test]
async fn a_proposed_deletion_waits_for_the_person() {
    let rig = Rig::new().await;
    let id = rig.el("application", "a").await;
    let proposal = rig
        .service
        .propose_deletion(connector(), id, "gone upstream".into())
        .await
        .unwrap();
    assert!(
        rig.service.get(Tier::Local, id).await.is_ok(),
        "unchanged until confirmed"
    );
    rig.service.confirm_deletion(proposal, true).await.unwrap();
    assert_eq!(
        rig.service.get(Tier::Local, id).await.unwrap_err().code(),
        "RGS_NOT_FOUND"
    );
    assert_eq!(
        rig.service
            .confirm_deletion(proposal, true)
            .await
            .unwrap_err()
            .code(),
        "RGS_STATE_TRANSITION"
    );
    let other = rig.el("application", "b").await;
    let declined = rig
        .service
        .propose_deletion(connector(), other, "r".into())
        .await
        .unwrap();
    rig.service.confirm_deletion(declined, false).await.unwrap();
    assert!(rig.service.get(Tier::Local, other).await.is_ok());
}

#[tokio::test]
async fn resolve_needs_every_conflicting_field() {
    // `resolve` on an item that is not conflicting is a transition the table refuses.
    let rig = Rig::new().await;
    let id = rig.el("application", "a").await;
    let error = rig
        .service
        .resolve(
            id,
            vec![FieldChoice {
                field: "name".into(),
                choice: Choice::KeepMine,
            }],
        )
        .await
        .unwrap_err();
    assert_eq!(error.code(), "RGS_STATE_TRANSITION");
}

// ---- the application's fit ----

// spec: ordin-desktop/phase-1-analysis#SA-RG-18
#[tokio::test]
async fn a_fit_outside_its_values_or_on_another_type_is_refused() {
    let rig = Rig::new().await;
    let long = "x".repeat(2_001);
    for (fields, code, at) in [
        (
            json!({"core_type": "it_component", "name": "a", "business_fit": "adequate"}),
            "RGS_CORE_FIELD_NOT_FOR_TYPE",
            "business_fit",
        ),
        (
            json!({"core_type": "business_capability", "name": "a", "fit_note": "n"}),
            "RGS_CORE_FIELD_NOT_FOR_TYPE",
            "fit_note",
        ),
        (
            json!({"core_type": "application", "name": "a", "technical_fit": "good"}),
            "RGS_CORE_FIELD_VALUE",
            "technical_fit",
        ),
        (
            json!({"core_type": "application", "name": "a", "fit_assessed_on": "soon"}),
            "RGS_CORE_FIELD_VALUE",
            "fit_assessed_on",
        ),
        (
            json!({"core_type": "application", "name": "a", "fit_note": long}),
            "RGS_CORE_FIELD_VALUE",
            "fit_note",
        ),
    ] {
        let error = rig.element(fields.clone()).await.expect_err("refused");
        assert_eq!((error.code(), error.at()), (code, Some(at)), "{fields}");
    }
    assert_eq!(rig.count("SELECT count(*) FROM register_items").await, 0);
}

// spec: ordin-desktop/phase-1-analysis#SA-RG-19
#[tokio::test]
async fn a_fit_is_kept_in_the_item_its_columns_and_its_history() {
    let rig = Rig::new().await;
    let app = |business: Value| json!({"core_type": "application", "name": "A", "business_fit": business});
    let id = rig
        .element(app(json!("adequate")))
        .await
        .unwrap()
        .element
        .id;
    let read = rig.service.get(Tier::Local, id).await.unwrap();
    assert_eq!(read.element.element.business_fit, Some(FitLevel::Adequate));
    assert_eq!(
        read.element.element.technical_fit, None,
        "one fit does not set the other"
    );
    rig.edit(id, app(json!("excellent"))).await.unwrap();
    let history = rig
        .service
        .history(Tier::Local, id, None, None)
        .await
        .unwrap();
    let fits: Vec<&Value> = history
        .versions
        .iter()
        .map(|v| &v.body["business_fit"])
        .collect();
    assert_eq!(fits, [&json!("adequate"), &json!("excellent")]);
    assert_eq!(
        rig.count("SELECT count(*) FROM register_items WHERE business_fit = 'excellent' AND technical_fit IS NULL")
            .await,
        1
    );
    // A filter finds it by its fit, and clearing the fit clears the column.
    let mut search = SearchRequest::all(Tier::Local);
    search.types = vec![CoreType::Application];
    search.filters = vec![Filter {
        field: "business_fit".into(),
        op: FilterOp::OneOf,
        value: json!(["adequate", "excellent"]),
    }];
    let found = rig.service.search(search.clone()).await.unwrap().items;
    assert_eq!(found.len(), 1);
    rig.edit(id, app(Value::Null)).await.unwrap();
    assert!(rig.service.search(search).await.unwrap().items.is_empty());
    assert_eq!(
        rig.count("SELECT count(*) FROM register_items WHERE business_fit IS NOT NULL")
            .await,
        0
    );
}

/// A register made before the portfolio existed gains the two columns and keeps its rows.
// spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-1
#[tokio::test]
async fn migration_2_over_a_register_at_migration_1() {
    let dir = TempDir::new();
    let store = Datastore::open(DatastoreConfig::Sqlite {
        path: dir.0.join("journal.db"),
        backup_dir: dir.0.join("backups"),
    })
    .await
    .unwrap();
    let pool = store.sqlite().unwrap().clone();
    let all = RegisterService::migrations();
    let first = ModuleMigrations {
        module: all.module,
        sqlite: &all.sqlite[..1],
        postgres: all.postgres,
    };
    let apply = |register: ModuleMigrations| {
        let store = store.clone();
        async move {
            let mut registry = MigrationRegistry::new();
            registry.register(MIGRATIONS).unwrap();
            registry.register(register).unwrap();
            registry
                .apply(&store, ApplyMode::ApplyPending)
                .await
                .unwrap();
        }
    };
    let steps = || async {
        sqlx::query_as::<_, (i64, String)>(
            "SELECT version, checksum FROM schema_migrations WHERE module = 'register' ORDER BY version",
        )
        .fetch_all(&pool)
        .await
        .unwrap()
    };
    apply(first).await;
    let before = steps().await;
    assert_eq!(before.len(), 1);
    sqlx::query(
        "INSERT INTO register_items (id, item_kind, core_type, body, state, version, provenance, updated_at, criticality) \
         VALUES ('a', 'element', 'application', '{\"name\":\"A\"}', 'new', 1, 'local', '2026-12-01T00:00:00Z', 'high')",
    )
    .execute(&pool)
    .await
    .unwrap();
    apply(all).await;
    let after = steps().await;
    assert_eq!(
        after.iter().map(|s| s.0).collect::<Vec<_>>(),
        [1, 2, 3, 4, 5, 6]
    );
    assert_eq!(after[0], before[0], "migration 1 is as it was");
    let row: (String, Option<String>, Option<String>) = sqlx::query_as(
        "SELECT criticality, business_fit, technical_fit FROM register_items WHERE id = 'a'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(row, ("high".to_owned(), None, None));
}

// ---- reports ----

#[tokio::test]
async fn radar_marks_movements_between_two_dates() {
    let rig = Rig::new().await;
    rig.set_today("2027-01-01");
    let comp = |name: &str, ring: &str| json!({"core_type": "it_component", "name": name, "radar_ring": ring, "radar_quadrant": "tools"});
    let x = rig.element(comp("X", "trial")).await.unwrap().element.id;
    let y = rig.element(comp("Y", "adopt")).await.unwrap().element.id;
    let z = rig.element(comp("Z", "none")).await.unwrap().element.id;
    let w = rig.element(comp("W", "assess")).await.unwrap().element.id;
    rig.element(comp("V", "none")).await.unwrap();
    rig.set_today("2027-06-01");
    rig.edit(x, comp("X", "adopt")).await.unwrap();
    rig.edit(y, comp("Y", "hold")).await.unwrap();
    rig.edit(z, comp("Z", "assess")).await.unwrap();
    rig.edit(w, comp("W", "assess")).await.unwrap();
    let report = rig
        .report(
            ReportKey::Radar,
            json!({"as_of": "2027-06-01", "compare_to": "2027-01-01"}),
        )
        .await
        .unwrap();
    let movement = |id| {
        report
            .figures
            .iter()
            .filter_map(|f| f.value.as_array())
            .flatten()
            .find(|row| row["id"] == json!(id))
            .map(|row| (row["movement"].clone(), row.clone()))
            .expect("placed")
    };
    assert_eq!(movement(x).0, json!("moved_in"));
    assert_eq!(movement(y).0, json!("moved_out"));
    assert_eq!(movement(z).0, json!("new"));
    assert_eq!(movement(w).0, json!("unchanged"));
    // Each is placed by its quadrant and ring.
    for (id, place) in [
        (x, "tools.adopt"),
        (y, "tools.hold"),
        (z, "tools.assess"),
        (w, "tools.assess"),
    ] {
        let placed = figure(&report, place).as_array().unwrap();
        assert!(placed.iter().any(|row| row["id"] == json!(id)), "{place}");
    }
    assert_eq!(figure(&report, "ring_none"), &json!(1));
    assert_eq!(
        rig.report(
            ReportKey::Radar,
            json!({"as_of": "2027-01-01", "compare_to": "2027-06-01"})
        )
        .await
        .unwrap_err()
        .code(),
        "RGS_REPORT_PARAM"
    );
}

// spec: ordin-desktop/components/RegisterService#RGS-TP-1
#[tokio::test]
async fn the_roadmap_lists_a_changed_interface_data_object_and_platform() {
    let rig = Rig::new().await;
    let i = rig.element(json!({"core_type": "initiative", "name": "I", "start": "2027-02-01", "end": "2027-09-30"})).await.unwrap().element.id;
    let mut changed = Vec::new();
    for core_type in ["interface", "data_object", "platform"] {
        let to = rig.el(core_type, core_type).await;
        rig.relate("changes", i, to).await.unwrap();
        assert_eq!(
            rig.relate("changes", to, i).await.unwrap_err().code(),
            "RGS_RELATION_NOT_ALLOWED"
        );
        changed.push(json!(to));
    }
    let (o, c) = (
        rig.el("objective", "O").await,
        rig.el("business_capability", "C").await,
    );
    rig.relate("improves", o, c).await.unwrap();
    let report = rig
        .report(
            ReportKey::Roadmap,
            json!({"from": "2027-01-01", "to": "2027-12-31"}),
        )
        .await
        .unwrap();
    let elements = figure(&report, "no_objective")["initiatives"][0]["elements"]
        .as_array()
        .unwrap();
    assert_eq!(elements.len(), 3);
    for id in changed {
        assert!(elements.iter().any(|e| e["id"] == id));
    }
}

#[tokio::test]
async fn roadmap_draws_initiatives_and_replacements() {
    let rig = Rig::new().await;
    let o = rig.el("objective", "O").await;
    let i = rig.element(json!({"core_type": "initiative", "name": "I", "start": "2027-02-01", "end": "2027-09-30"})).await.unwrap().element.id;
    let old = rig.element(json!({"core_type": "application", "name": "OLD", "lifecycle": [{"phase": "active", "start": "2020-01-01"}, {"phase": "phase_out", "start": "2027-06-01"}]})).await.unwrap().element.id;
    let new = rig.element(json!({"core_type": "application", "name": "NEW", "lifecycle": [{"phase": "phase_in", "start": "2027-03-01"}]})).await.unwrap().element.id;
    rig.relate("contributes_to", i, o).await.unwrap();
    rig.relate("changes", i, old).await.unwrap();
    rig.relate("changes", i, new).await.unwrap();
    rig.relate("replaces", new, old).await.unwrap();
    rig.el("initiative", "undated").await;
    let report = rig
        .report(
            ReportKey::Roadmap,
            json!({"from": "2027-01-01", "to": "2027-12-31"}),
        )
        .await
        .unwrap();
    let group = figure(&report, &o.to_string());
    let initiative = &group["initiatives"][0];
    assert_eq!(initiative["id"], json!(i));
    assert_eq!(initiative["start"], json!("2027-02-01"));
    assert_eq!(initiative["end"], json!("2027-09-30"));
    let elements = initiative["elements"].as_array().unwrap();
    assert_eq!(elements.len(), 2);
    for (id, phases) in [
        (
            old,
            json!([{"phase": "active", "start": "2020-01-01"}, {"phase": "phase_out", "start": "2027-06-01"}]),
        ),
        (new, json!([{"phase": "phase_in", "start": "2027-03-01"}])),
    ] {
        let listed = elements.iter().find(|e| e["id"] == json!(id)).unwrap();
        assert_eq!(listed["lifecycle"], phases);
    }
    assert_eq!(
        initiative["replaces"][0]["old_phase_out"],
        json!("2027-06-01")
    );
    assert_eq!(
        initiative["replaces"][0]["new_phase_in"],
        json!("2027-03-01")
    );
    assert_eq!(figure(&report, "undated").as_array().unwrap().len(), 1);
    assert_eq!(
        rig.report(
            ReportKey::Roadmap,
            json!({"from": "2027-12-31", "to": "2027-01-01"})
        )
        .await
        .unwrap_err()
        .code(),
        "RGS_REPORT_PARAM"
    );
}

#[tokio::test]
async fn maturity_gap_with_a_trend() {
    let rig = Rig::new().await;
    let cap = |level: &str| json!({"core_type": "business_capability", "name": "K", "maturity_current": level, "maturity_target": "L4"});
    rig.set_today("2027-01-10");
    let k = rig.element(cap("L1")).await.unwrap().element.id;
    rig.set_today("2027-03-10");
    rig.edit(k, cap("L2")).await.unwrap();
    rig.set_today("2027-05-10");
    rig.edit(k, cap("L2")).await.unwrap();
    let report = rig.report(ReportKey::MaturityGap, json!({})).await.unwrap();
    let row = figure(&report, &k.to_string());
    assert_eq!(row["maturity_current"], json!("L2"));
    assert_eq!(row["maturity_target"], json!("L4"));
    assert_eq!(row["gap"], json!(2));
    let trend = row["trend"].as_array().unwrap();
    assert_eq!(trend.len(), 2);
    assert_eq!(trend[0]["maturity"], json!("L1"));
    assert_eq!(trend[1]["maturity"], json!("L2"));
    assert_eq!(figure(&report, "levels")[0]["average_current"], json!(2.0));
}

fn rows<'a>(report: &'a ordin_register::ReportAnswer, key: &str) -> Vec<&'a Value> {
    figure(report, key)["rows"]
        .as_array()
        .unwrap()
        .iter()
        .collect()
}

fn has(rows: &[&Value], id: ordin_types::RegisterItemId) -> bool {
    rows.iter().any(|r| r["id"] == json!(id))
}

#[tokio::test]
async fn dependency_impact_follows_only_the_dependency_kinds() {
    let rig = Rig::new().await;
    let a = rig.el("application", "A").await;
    let b = rig.el("application", "B").await;
    let c = rig.el("it_component", "C").await;
    let k = rig.el("business_capability", "K").await;
    rig.relate("depends_on", a, b).await.unwrap();
    rig.relate("uses", a, c).await.unwrap();
    rig.relate("supports", a, k).await.unwrap();
    let report = rig
        .report(ReportKey::DependencyImpact, json!({"id": a}))
        .await
        .unwrap();
    let down = rows(&report, "downstream");
    assert!(has(&down, b) && has(&down, c));
    assert!(!has(&down, k) && !has(&rows(&report, "upstream"), k));
}

#[tokio::test]
async fn a_consumed_interface_is_a_dependency_of_its_consumer() {
    let rig = Rig::new().await;
    let i = rig.el("interface", "I").await;
    let a = rig.el("application", "A").await;
    let p = rig.el("application", "P").await;
    rig.relate("consumed_by", i, a).await.unwrap();
    rig.relate("provided_by", i, p).await.unwrap();
    let report = rig
        .report(ReportKey::DependencyImpact, json!({"id": a}))
        .await
        .unwrap();
    assert!(has(&rows(&report, "downstream"), i));
    assert!(!has(&rows(&report, "downstream"), p));
    let report = rig
        .report(ReportKey::DependencyImpact, json!({"id": i}))
        .await
        .unwrap();
    assert!(has(&rows(&report, "upstream"), a));
}

#[tokio::test]
async fn dependency_impact_stops_at_6_steps_and_refuses_7() {
    let rig = Rig::new().await;
    let mut chain = Vec::new();
    for n in 0..8 {
        chain.push(rig.el("application", &format!("a{n}")).await);
    }
    for w in chain.windows(2) {
        rig.relate("depends_on", w[0], w[1]).await.unwrap();
    }
    let report = rig
        .report(ReportKey::DependencyImpact, json!({"id": chain[0]}))
        .await
        .unwrap();
    let down = rows(&report, "downstream");
    assert_eq!(down.len(), 6);
    for (n, row) in down.iter().enumerate() {
        assert_eq!(row["distance"], json!(n + 1));
    }
    assert!(!has(&down, chain[7]));
    let error = rig
        .report(
            ReportKey::DependencyImpact,
            json!({"id": chain[0], "steps": 7}),
        )
        .await
        .unwrap_err();
    assert_eq!(
        (error.code(), error.at()),
        ("RGS_REPORT_PARAM", Some("steps"))
    );
}

#[tokio::test]
async fn dependency_impact_stops_at_2000_rows() {
    let rig = Rig::new().await;
    let root = rig.el("application", "root").await;
    for n in 0..2_500 {
        let a = rig.el("application", &format!("d{n}")).await;
        rig.relate("depends_on", root, a).await.unwrap();
    }
    let report = rig
        .report(ReportKey::DependencyImpact, json!({"id": root}))
        .await
        .unwrap();
    assert_eq!(rows(&report, "downstream").len(), 2_000);
    assert!(report.truncated);
}

#[tokio::test]
async fn a_single_point_of_failure() {
    for (criticality, two_paths_to_e, marked) in [
        ("mission_critical", false, true),
        ("high", false, true),
        ("medium", false, false),
        ("mission_critical", true, false),
    ] {
        let rig = Rig::new().await;
        let c = rig
            .element(json!({"core_type": "application", "name": "C", "criticality": criticality}))
            .await
            .unwrap()
            .element
            .id;
        let e = rig.el("application", "E").await;
        let f = rig.el("application", "F").await;
        let m1 = rig.el("application", "M1").await;
        let m2 = rig.el("application", "M2").await;
        // F by two paths: C → M1 → F and C → M2 → F.
        rig.relate("depends_on", c, m1).await.unwrap();
        rig.relate("depends_on", c, m2).await.unwrap();
        rig.relate("depends_on", m1, f).await.unwrap();
        rig.relate("depends_on", m2, f).await.unwrap();
        rig.relate("depends_on", m1, e).await.unwrap();
        if two_paths_to_e {
            rig.relate("depends_on", m2, e).await.unwrap();
        }
        let report = rig
            .report(ReportKey::DependencyImpact, json!({"id": c}))
            .await
            .unwrap();
        let points = rows(&report, "single_points_of_failure");
        assert_eq!(
            has(&points, e),
            marked,
            "{criticality} two paths {two_paths_to_e}"
        );
        assert!(!has(&points, f));
    }
}

#[tokio::test]
async fn landscape_map_measures() {
    let rig = Rig::new().await;
    let k = rig.el("business_capability", "K").await;
    let a1 = rig.el("application", "A1").await;
    let a2 = rig.el("application", "A2").await;
    let t1 = rig.el("it_component", "T1").await;
    let t2 = rig.el("it_component", "T2").await;
    rig.relate("supports", a1, k).await.unwrap();
    rig.relate("supports", a2, k).await.unwrap();
    rig.relate("uses", a1, t1).await.unwrap();
    rig.relate("uses", a1, t2).await.unwrap();
    rig.relate("uses", a2, t2).await.unwrap();
    let report = rig
        .report(
            ReportKey::Landscape,
            json!({"colour_by": "application_count"}),
        )
        .await
        .unwrap();
    assert_eq!(figure(&report, &k.to_string())["value"], json!(2));
    let report = rig
        .report(
            ReportKey::Landscape,
            json!({"colour_by": "it_component_count"}),
        )
        .await
        .unwrap();
    assert_eq!(figure(&report, &k.to_string())["value"], json!(2));
    assert_eq!(
        rig.report(ReportKey::Landscape, json!({"colour_by": "field:nope"}))
            .await
            .unwrap_err()
            .code(),
        "RGS_REPORT_PARAM"
    );
}

#[tokio::test]
async fn duplication_ignores_a_single_supporting_application() {
    let rig = Rig::new().await;
    let k1 = rig.el("business_capability", "K1").await;
    let k2 = rig.el("business_capability", "K2").await;
    let one = rig.el("application", "one").await;
    rig.relate("supports", one, k1).await.unwrap();
    for n in 0..3 {
        let a = rig.el("application", &format!("a{n}")).await;
        rig.relate("supports", a, k2).await.unwrap();
    }
    let report = rig.report(ReportKey::Duplication, json!({})).await.unwrap();
    assert_eq!(report.figures.len(), 1);
    assert_eq!(report.figures[0].key, k2.to_string());
    let applications = report.figures[0].value["applications"].as_array().unwrap();
    let mut names: Vec<_> = applications.iter().map(|a| a["name"].clone()).collect();
    names.sort_by_key(ToString::to_string);
    assert_eq!(names, [json!("a0"), json!("a1"), json!("a2")]);
}

/// The names a figure's drill-down lists.
async fn behind(rig: &Rig, report: &ordin_register::ReportAnswer, key: &str) -> Vec<String> {
    let drill = report
        .figures
        .iter()
        .find(|f| f.key == key)
        .expect("figure")
        .drill_down
        .clone();
    let page = rig.service.search(drill).await.unwrap();
    let mut names: Vec<String> = page.items.into_iter().map(|i| i.element.name).collect();
    names.sort();
    names
}

// spec: ordin-desktop/components/RegisterService#RGS-RV-4
#[tokio::test]
async fn a_capability_lists_only_what_its_number_counts() {
    let rig = Rig::new().await;
    let k = rig.el("business_capability", "K").await;
    let empty = rig.el("business_capability", "Empty").await;
    let a = rig.el("application", "A").await;
    let other = rig.el("application", "Other").await;
    let t = rig.el("it_component", "T").await;
    let unused = rig.el("it_component", "Unused").await;
    rig.relate("supports", a, k).await.unwrap();
    rig.relate("uses", a, t).await.unwrap();
    rig.relate("uses", other, unused).await.unwrap();
    let ask = |by: &str| rig.report(ReportKey::Landscape, json!({ "colour_by": by }));
    let apps = ask("application_count").await.unwrap();
    assert_eq!(behind(&rig, &apps, &k.to_string()).await, ["A"]);
    assert!(behind(&rig, &apps, &empty.to_string()).await.is_empty());
    let components = ask("it_component_count").await.unwrap();
    assert_eq!(behind(&rig, &components, &k.to_string()).await, ["T"]);
}

// spec: ordin-desktop/components/RegisterService#RGS-RV-1
#[tokio::test]
async fn a_radar_of_one_family_marks_what_is_not_in_use() {
    let rig = Rig::new().await;
    let comp = |name: &str| json!({"core_type": "it_component", "name": name, "radar_ring": "assess", "radar_quadrant": "tools"});
    let used = rig.element(comp("Used")).await.unwrap().element.id;
    let assessed = rig.element(comp("Assessed")).await.unwrap().element.id;
    let elsewhere = rig.element(comp("Elsewhere")).await.unwrap().element.id;
    let app = rig.el("application", "App").await;
    rig.relate("uses", app, used).await.unwrap();
    let data = rig.el("technical_stack", "Data").await;
    rig.relate("groups", data, used).await.unwrap();
    rig.relate("groups", data, assessed).await.unwrap();

    let all = rig.report(ReportKey::Radar, json!({})).await.unwrap();
    assert_eq!(figure(&all, "tools.assess").as_array().unwrap().len(), 3);
    let families = figure(&all, "families").as_array().unwrap();
    assert_eq!(
        (&families[0]["name"], &families[0]["count"]),
        (&json!("Data"), &json!(2))
    );

    let one = rig
        .report(ReportKey::Radar, json!({ "family": data }))
        .await
        .unwrap();
    let placed: Vec<&Value> = figure(&one, "tools.assess")
        .as_array()
        .unwrap()
        .iter()
        .collect();
    assert!(!has(&placed, elsewhere));
    let in_use = |id| placed.iter().find(|r| r["id"] == json!(id)).unwrap()["in_use"].clone();
    assert_eq!(
        (in_use(used), in_use(assessed)),
        (json!(true), json!(false))
    );
    // A family that is not a technical stack is refused.
    assert!(rig
        .report(ReportKey::Radar, json!({ "family": app }))
        .await
        .is_err());
}

// spec: ordin-desktop/components/RegisterService#RGS-RV-2
#[tokio::test]
async fn the_dependency_map_names_its_links_and_chooses_a_start() {
    let rig = Rig::new().await;
    let none = rig
        .report(ReportKey::DependencyImpact, json!({}))
        .await
        .unwrap();
    assert!(none.figures.is_empty());
    let a = rig.el("application", "A").await;
    let b = rig.el("application", "B").await;
    let shared = rig.el("it_component", "Shared").await;
    let apart = rig.el("application", "Apart").await;
    let far = rig.el("it_component", "Far").await;
    rig.relate("uses", a, shared).await.unwrap();
    rig.relate("uses", b, shared).await.unwrap();
    rig.relate("depends_on", a, b).await.unwrap();
    rig.relate("uses", apart, far).await.unwrap();
    let report = rig
        .report(ReportKey::DependencyImpact, json!({}))
        .await
        .unwrap();
    assert_eq!(figure(&report, "start")["id"], json!(shared));
    let links = figure(&report, "links")["links"].as_array().unwrap();
    assert_eq!(links.len(), 3);
    assert!(links.contains(&json!({ "from": a, "to": b, "kind": "depends_on" })));
    assert!(!links.iter().any(|l| l["to"] == json!(far)));
}

// spec: ordin-desktop/components/RegisterService#RGS-RV-3
#[tokio::test]
async fn technology_overlap_counts_components_of_one_family_per_capability() {
    let rig = Rig::new().await;
    let k = rig.el("business_capability", "K").await;
    let a = rig.el("application", "A").await;
    let b = rig.el("application", "B").await;
    let db1 = rig.el("it_component", "DB1").await;
    let db2 = rig.el("it_component", "DB2").await;
    let loose = rig.el("it_component", "Loose").await;
    let data = rig.el("technical_stack", "Data").await;
    for app in [a, b] {
        rig.relate("supports", app, k).await.unwrap();
        rig.relate("uses", app, db1).await.unwrap();
    }
    rig.relate("uses", b, db2).await.unwrap();
    rig.relate("uses", b, loose).await.unwrap();
    rig.relate("groups", data, db1).await.unwrap();
    rig.relate("groups", data, db2).await.unwrap();
    let report = rig
        .report(ReportKey::TechnologyOverlap, json!({}))
        .await
        .unwrap();
    let cells = figure(&report, "cells")["cells"].as_array().unwrap();
    let count = |column: Value| {
        cells
            .iter()
            .find(|c| c["row"] == json!(k) && c["column"] == column)
            .map(|c| c["count"].clone())
    };
    // One component two applications share is counted once.
    assert_eq!(count(json!(data)), Some(json!(2)));
    assert_eq!(count(Value::Null), Some(json!(1)));
    assert_eq!(figure(&report, "columns")["no_family"], json!(true));
}

#[tokio::test]
async fn inventory_completeness_and_horizon() {
    let rig = Rig::new().await;
    rig.set_today("2027-01-01");
    rig.element(json!({"core_type": "application", "name": "a", "description": "d", "lifecycle": [{"phase": "phase_out", "start": "2027-03-01"}]})).await.unwrap();
    rig.element(json!({"core_type": "application", "name": "b", "status": "archived"}))
        .await
        .unwrap();
    let inventory = rig.report(ReportKey::Inventory, json!({})).await.unwrap();
    assert_eq!(figure(&inventory, "application.active"), &json!(1));
    assert_eq!(figure(&inventory, "application.archived"), &json!(1));
    let completeness = rig
        .report(ReportKey::Completeness, json!({}))
        .await
        .unwrap();
    assert_eq!(
        figure(&completeness, "application.description"),
        &json!(1.0)
    );
    let horizon = rig
        .report(ReportKey::LifecycleHorizon, json!({"months": 6}))
        .await
        .unwrap();
    assert_eq!(figure(&horizon, "phase_out")["count"], json!(1));
    assert_eq!(
        rig.report(ReportKey::LifecycleHorizon, json!({"months": 61}))
            .await
            .unwrap_err()
            .code(),
        "RGS_REPORT_PARAM"
    );
    assert_eq!(
        rig.report(ReportKey::Inventory, json!({"x": 1}))
            .await
            .unwrap_err()
            .at(),
        Some("x")
    );
    let mut shared = ordin_register::ReportRequest {
        tier: Tier::Shared,
        key: ReportKey::Inventory,
        params: Default::default(),
    };
    assert_eq!(
        rig.service.report(shared.clone()).await.unwrap_err().code(),
        "RGS_NOT_CONNECTED"
    );
    shared.tier = Tier::Local;
    rig.service.report(shared).await.unwrap();
}

#[test]
fn every_code_is_registered_to_this_crate() {
    for code in ordin_register::ALL_CODES {
        let entry = ordin_types::error_registry::lookup(code).unwrap_or_else(|| panic!("{code}"));
        assert_eq!(entry.owner_crate, "ordin-register");
        assert!(ordin_types::error_registry::owns_prefix(
            "ordin-register",
            "RGS"
        ));
    }
}

// ---- the application portfolio ----

fn app(name: &str, business: &str, technical: &str) -> Value {
    json!({"core_type": "application", "name": name, "business_fit": business, "technical_fit": technical})
}

// spec: ordin-desktop/phase-1-analysis#SA-RG-20
#[tokio::test]
async fn portfolio_places_an_application_in_its_quadrant() {
    let rig = Rig::new().await;
    let fits = ["poor", "insufficient", "adequate", "excellent"];
    for business in fits {
        for technical in fits {
            rig.element(app(&format!("{business}-{technical}"), business, technical))
                .await
                .unwrap();
        }
    }
    let report = rig.report(ReportKey::Portfolio, json!({})).await.unwrap();
    assert!(!report.truncated);
    let keys: Vec<&str> = report.figures.iter().map(|f| f.key.as_str()).collect();
    assert_eq!(
        keys,
        ["invest", "migrate", "tolerate", "eliminate", "not_assessed"]
    );
    for (name, quadrant) in [
        ("excellent-adequate", "invest"),
        ("adequate-insufficient", "migrate"),
        ("poor-excellent", "tolerate"),
        ("insufficient-poor", "eliminate"),
    ] {
        let named: Vec<&Value> = rows(&report, quadrant).iter().map(|r| &r["name"]).collect();
        assert!(named.contains(&&json!(name)), "{name} in {quadrant}");
    }
    // Four in each, by name, and each figure's search lists the same applications.
    for figure in report.figures.iter().filter(|f| f.key != "not_assessed") {
        assert_eq!(figure.value["count"], json!(4), "{}", figure.key);
        let listed: Vec<&str> = figure.value["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["name"].as_str().unwrap())
            .collect();
        assert!(listed.is_sorted(), "{listed:?}");
        let mut found: Vec<String> = rig
            .service
            .search(figure.drill_down.clone())
            .await
            .unwrap()
            .items
            .into_iter()
            .map(|e| e.element.name)
            .collect();
        found.sort();
        assert_eq!(found, listed, "{}", figure.key);
    }
}

// spec: ordin-desktop/phase-1-analysis#SA-RG-19
#[tokio::test]
async fn portfolio_lists_an_application_with_one_fit_as_not_assessed() {
    let rig = Rig::new().await;
    let a = rig
        .element(json!({"core_type": "application", "name": "A", "business_fit": "adequate"}))
        .await
        .unwrap()
        .element
        .id;
    let mut archived = app("Old", "poor", "poor");
    archived["status"] = json!("archived");
    rig.element(archived).await.unwrap();
    let report = rig.report(ReportKey::Portfolio, json!({})).await.unwrap();
    assert_eq!(figure(&report, "not_assessed")["count"], json!(1));
    let listed = rows(&report, "not_assessed");
    assert_eq!(listed[0]["id"], json!(a));
    assert_eq!(listed[0]["business_fit"], json!("adequate"));
    assert_eq!(listed[0]["technical_fit"], Value::Null);
    assert_eq!(
        figure(&report, "eliminate")["count"],
        json!(0),
        "an archived application is left out"
    );
}

#[tokio::test]
async fn portfolio_as_of_an_earlier_date_reads_history() {
    let rig = Rig::new().await;
    rig.set_today("2026-01-10");
    let mut first = app("A", "adequate", "poor");
    first["criticality"] = json!("mission_critical");
    first["fit_assessed_on"] = json!("2026-01-09");
    let a = rig.element(first).await.unwrap().element.id;
    let k1 = rig.el("business_capability", "K1").await;
    let k2 = rig.el("business_capability", "K2").await;
    rig.relate("supports", a, k1).await.unwrap();
    rig.set_today("2026-06-01");
    rig.edit(a, app("A", "adequate", "excellent"))
        .await
        .unwrap();
    rig.relate("supports", a, k2).await.unwrap();

    let then = rig
        .report(ReportKey::Portfolio, json!({"as_of": "2026-03-01"}))
        .await
        .unwrap();
    let row = rows(&then, "migrate")[0];
    assert_eq!(row["id"], json!(a));
    assert_eq!(row["criticality"], json!("mission_critical"));
    assert_eq!(row["fit_assessed_on"], json!("2026-01-09"));
    assert_eq!(row["capabilities"], json!(1), "only K1 was supported then");
    let now = rig.report(ReportKey::Portfolio, json!({})).await.unwrap();
    assert_eq!(rows(&now, "invest")[0]["capabilities"], json!(2));
    let before = rig
        .report(ReportKey::Portfolio, json!({"as_of": "2025-12-31"}))
        .await
        .unwrap();
    assert!(before.figures.iter().all(|f| f.value["count"] == json!(0)));
    for params in [json!({"as_of": "soon"}), json!({"at": "2026-03-01"})] {
        let error = rig.report(ReportKey::Portfolio, params).await.unwrap_err();
        assert_eq!(error.code(), "RGS_REPORT_PARAM");
    }
}

// ---- the matrix ----

fn cells(report: &ordin_register::ReportAnswer) -> &Vec<Value> {
    figure(report, "cells")["cells"].as_array().unwrap()
}

fn cell(
    report: &ordin_register::ReportAnswer,
    row: ordin_types::RegisterItemId,
    column: ordin_types::RegisterItemId,
) -> Option<&Value> {
    cells(report)
        .iter()
        .find(|c| c["row"] == json!(row) && c["column"] == json!(column))
}

// spec: ordin-desktop/phase-1-analysis#SA-RG-21
#[tokio::test]
async fn matrix_cells_name_the_joining_relations() {
    let rig = Rig::new().await;
    let a2 = rig.el("application", "A2").await;
    let a1 = rig.el("application", "A1").await;
    let k1 = rig.el("business_capability", "K1").await;
    let k2 = rig.el("business_capability", "K2").await;
    let first = rig.relate("supports", a1, k1).await.unwrap().relation.id;
    rig.relate("supports", a2, k1).await.unwrap();
    rig.relate("supports", a2, k2).await.unwrap();
    let report = rig
        .report(
            ReportKey::Matrix,
            json!({"rows": "application", "columns": "business_capability"}),
        )
        .await
        .unwrap();
    let names: Vec<&Value> = figure(&report, "rows")["elements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| &e["name"])
        .collect();
    assert_eq!(names, [&json!("A1"), &json!("A2")], "by name");
    assert_eq!(figure(&report, "columns")["count"], json!(2));
    assert_eq!(figure(&report, "cells")["count"], json!(3));
    assert!(!report.truncated);
    assert!(cell(&report, a1, k2).is_none());
    let joined = cell(&report, a1, k1).unwrap();
    assert_eq!(joined["kinds"], json!(["supports"]));
    assert_eq!(joined["relations"], json!([first]));
    assert!(joined.get("value").is_none(), "no field was asked for");
    // The other way round: a relation from the column to the row joins them too.
    let turned = rig
        .report(
            ReportKey::Matrix,
            json!({"rows": "business_capability", "columns": "application", "kinds": ["supports"]}),
        )
        .await
        .unwrap();
    assert!(cell(&turned, k1, a1).is_some());
}

#[tokio::test]
async fn matrix_names_several_kinds_in_catalogue_order() {
    let rig = Rig::new().await;
    let a = rig.el("application", "A").await;
    let d = rig.el("data_object", "D").await;
    rig.relate("creates", a, d).await.unwrap();
    rig.relate("accesses", a, d).await.unwrap();
    let ask = |params: Value| rig.report(ReportKey::Matrix, params);
    let both = ask(json!({"rows": "application", "columns": "data_object"}))
        .await
        .unwrap();
    let joined = cell(&both, a, d).unwrap();
    assert_eq!(joined["kinds"], json!(["accesses", "creates"]));
    assert_eq!(joined["relations"].as_array().unwrap().len(), 2);
    let one = ask(json!({"rows": "application", "columns": "data_object", "kinds": ["creates"]}))
        .await
        .unwrap();
    assert_eq!(cell(&one, a, d).unwrap()["kinds"], json!(["creates"]));
    assert_eq!(
        figure(&one, "cells")["kinds"],
        json!(["accesses", "creates"]),
        "the kinds a reader may choose are all still named"
    );
}

#[tokio::test]
async fn matrix_cell_shows_a_field_of_the_column_element() {
    let rig = Rig::new().await;
    let a = rig.el("application", "A").await;
    let t = rig
        .element(json!({"core_type": "it_component", "name": "T", "radar_ring": "hold"}))
        .await
        .unwrap()
        .element
        .id;
    rig.relate("uses", a, t).await.unwrap();
    rig.service
        .declare_field(ExtraFieldDecl {
            core_type: CoreType::ItComponent,
            key: FieldKey("region".into()),
            kind: ExtraFieldKind::String,
            label: "Region".into(),
            enum_values: vec![],
        })
        .await
        .unwrap();
    for (field, value) in [
        ("radar_ring", json!("hold")),
        ("subtype", Value::Null),
        ("extra.region", Value::Null),
    ] {
        let report = rig
            .report(
                ReportKey::Matrix,
                json!({"rows": "application", "columns": "it_component", "cell": format!("field:{field}")}),
            )
            .await
            .unwrap();
        assert_eq!(cell(&report, a, t).unwrap().get("value"), Some(&value));
        assert_eq!(
            figure(&report, "columns")["extra_fields"],
            json!([{"key": "region", "label": "Region"}])
        );
    }
}

#[tokio::test]
async fn matrix_of_one_type_reads_in_one_direction() {
    let rig = Rig::new().await;
    let a = rig.el("application", "A").await;
    let b = rig.el("application", "B").await;
    rig.relate("depends_on", a, b).await.unwrap();
    let report = rig
        .report(
            ReportKey::Matrix,
            json!({"rows": "application", "columns": "application", "kinds": ["depends_on"]}),
        )
        .await
        .unwrap();
    assert!(cell(&report, a, b).is_some());
    assert!(cell(&report, b, a).is_none());
}

// spec: ordin-desktop/phase-1-analysis#SA-RG-22
#[tokio::test]
async fn matrix_stops_at_its_limits() {
    let rig = Rig::new().await;
    let mut apps = Vec::new();
    for n in 0..250 {
        apps.push(rig.el("application", &format!("a{n:03}")).await);
    }
    let mut caps = Vec::new();
    for n in 0..10 {
        caps.push(rig.el("business_capability", &format!("k{n}")).await);
    }
    let ask = || async {
        rig.report(
            ReportKey::Matrix,
            json!({"rows": "application", "columns": "business_capability"}),
        )
        .await
        .unwrap()
    };
    let report = ask().await;
    assert!(report.truncated);
    assert_eq!(figure(&report, "rows")["count"], json!(200));
    assert_eq!(figure(&report, "columns")["count"], json!(10));
    assert_eq!(figure(&report, "cells")["truncated"], json!(false));
    // 21 rows of 100 cells: the first 20 are whole and the last is left out.
    for n in 10..100 {
        caps.push(rig.el("business_capability", &format!("k{n}")).await);
    }
    for a in &apps[..21] {
        for k in &caps {
            rig.relate("supports", *a, *k).await.unwrap();
        }
    }
    let report = ask().await;
    assert!(report.truncated);
    assert_eq!(figure(&report, "rows")["count"], json!(20));
    assert_eq!(figure(&report, "cells")["count"], json!(2_000));
    assert_eq!(figure(&report, "cells")["truncated"], json!(true));
}

#[tokio::test]
async fn a_matrix_parameter_is_refused() {
    let rig = Rig::new().await;
    for (params, at) in [
        (json!({"columns": "business_capability"}), "rows"),
        (json!({"rows": "application"}), "columns"),
        (
            json!({"rows": "service", "columns": "business_capability"}),
            "rows",
        ),
        (
            json!({"rows": "application", "columns": "business_capability", "kinds": ["uses"]}),
            "kinds",
        ),
        (
            json!({"rows": "application", "columns": "business_capability", "cell": "field:fit"}),
            "cell",
        ),
        (
            json!({"rows": "application", "columns": "business_capability", "cell": "field:radar_ring"}),
            "cell",
        ),
        (
            json!({"rows": "business_capability", "columns": "application", "cell": "field:parent"}),
            "cell",
        ),
        (
            json!({"rows": "application", "columns": "business_capability", "cell": "count"}),
            "cell",
        ),
        (
            json!({"rows": "application", "columns": "business_capability", "limit": 5}),
            "limit",
        ),
    ] {
        let error = rig
            .report(ReportKey::Matrix, params.clone())
            .await
            .unwrap_err();
        assert_eq!(
            (error.code(), error.at()),
            ("RGS_REPORT_PARAM", Some(at)),
            "{params}"
        );
    }
}

/// RegisterService.md *Performance*: each report over 5,000 elements and 20,000 relations under 1 s p95.
#[tokio::test]
async fn portfolio_and_matrix_over_the_large_register() {
    let rig = Rig::new().await;
    let pool = rig.store.sqlite().unwrap();
    let mut tx = pool.begin().await.unwrap();
    let at = support::at("2026-12-01").to_wire();
    let ids: Vec<String> = (0..5_000)
        .map(|_| ordin_types::RegisterItemId::new().to_string())
        .collect();
    // Half are applications with both fits, half are capabilities; each application supports eight.
    let mut items = Vec::new();
    for (n, id) in ids.iter().enumerate() {
        let core_type = ["application", "business_capability"][n % 2];
        let mut body =
            json!({"id": id, "core_type": core_type, "name": format!("e{n}"), "status": "active"});
        if n % 2 == 0 {
            body["business_fit"] = json!(["poor", "excellent"][n / 2 % 2]);
            body["technical_fit"] = json!(["adequate", "insufficient"][n / 4 % 2]);
        }
        items.push((id.clone(), "element", Some(core_type), None, body));
        if n % 2 == 0 {
            for step in 0..8 {
                let to = &ids[(n + 1 + step * 2) % 5_000];
                let relation = ordin_types::RegisterItemId::new().to_string();
                let body = json!({"id": relation, "kind": "supports", "from": id, "to": to});
                items.push((
                    relation,
                    "relation",
                    None,
                    Some((id.clone(), to.clone())),
                    body,
                ));
            }
        }
    }
    items.sort_by_key(|i| i.1);
    for (id, item_kind, core_type, ends, body) in &items {
        let body = body.to_string();
        sqlx::query(
            "INSERT INTO register_items (register_id, id, item_kind, core_type, rel_kind, rel_from, rel_to, body, state, version, provenance, updated_at) \
             VALUES (?,?,?,?,?,?,?,?,'new',1,'local',?)",
        )
        .bind(support::FIRST)
        .bind(id)
        .bind(item_kind)
        .bind(core_type)
        .bind(ends.as_ref().map(|_| "supports"))
        .bind(ends.as_ref().map(|e| &e.0))
        .bind(ends.as_ref().map(|e| &e.1))
        .bind(&body)
        .bind(&at)
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO register_versions (register_id, item_id, version, body, recorded_at) VALUES (?,?,1,?,?)",
        )
        .bind(support::FIRST)
        .bind(id)
        .bind(&body)
        .bind(&at)
        .execute(&mut *tx)
        .await
        .unwrap();
    }
    tx.commit().await.unwrap();
    support::four_more(&rig.store).await;
    assert_eq!(items.len(), 25_000);
    for (key, params) in [
        (ReportKey::Portfolio, json!({})),
        (
            ReportKey::Matrix,
            json!({"rows": "application", "columns": "business_capability"}),
        ),
    ] {
        let mut elapsed = Vec::new();
        for _ in 0..20 {
            let started = std::time::Instant::now();
            let report = rig.report(key, params.clone()).await.unwrap();
            elapsed.push(started.elapsed());
            assert!(report.truncated);
        }
        elapsed.sort();
        println!("{key:?}: p50 {:?}, p95 {:?}", elapsed[9], elapsed[18]);
        assert!(elapsed[18].as_millis() < 1_000, "{key:?} {:?}", elapsed[18]);
    }
    // A hundred elements at once, into the register of 5,000.
    // spec: ordin-desktop/components/RegisterService#RGS-OR-4
    let beside = ordin_types::RegisterId::parse("00000000-0000-7000-8000-000000000002").unwrap();
    let workspace = rig.workspace().await;
    let some: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM register_items WHERE register_id = ? AND item_kind = 'element' LIMIT 100",
    )
    .bind(beside.to_string())
    .fetch_all(rig.store.sqlite().unwrap())
    .await
    .unwrap();
    let some = some
        .iter()
        .map(|id| ordin_types::RegisterItemId::parse(id).unwrap());
    let some: Vec<_> = some.map(ordin_register::CopyWhat::Element).collect();
    let mut elapsed = Vec::new();
    for _ in 0..20 {
        let started = std::time::Instant::now();
        let copied = rig.registers.copy(workspace, beside, some.clone()).await;
        elapsed.push(started.elapsed());
        assert_eq!(copied.unwrap().ids.len(), 100);
    }
    elapsed.sort();
    println!("100 copied: p50 {:?}, p95 {:?}", elapsed[9], elapsed[18]);
    assert!(elapsed[18].as_millis() < 2_000, "{:?}", elapsed[18]);
}
