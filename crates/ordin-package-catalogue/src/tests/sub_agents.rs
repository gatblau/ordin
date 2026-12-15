//! Sub-agents with their parent (PackageCatalogue.md amendment 2026-12-15, PKG-SA-1 to PKG-SA-6):
//! one test per Gherkin scenario and per error-table row.

use ordin_types::domain::agents::AgentInstanceStatus;
use ordin_types::AgentInstanceId;

use super::support::*;
use crate::types::{BundledAgent, RemoveAgentInput};

const REVIEWER: &str = "urn:ordin:acme:workspaces:reviewer";
const HELPER: &str = "urn:ordin:acme:workspaces:helper";

fn naming(subs: &[(&str, &str)]) -> String {
    let items: String = subs
        .iter()
        .map(|(id, name)| format!("  - id: {id}\n    as: {name}\n"))
        .collect();
    format!("subAgents:\n{items}")
}

/// The analyst names `subs`; each sub-agent's file is held as given.
fn hold(fx: &Fx, identifier: &str, name: &str, extra: &str, body: &str) {
    lock(&fx.catalogue.profiles).insert(
        identifier.to_owned(),
        sourced_profile(fx.repo, identifier, name, extra, body),
    );
}

/// The analyst with the builder-reviewer shape: one sub-agent `reviewer`, marked sub-agent-only.
fn analyst_with_reviewer(fx: &Fx) {
    hold(
        fx,
        AGENT_IDENTIFIER,
        "Analyst",
        "",
        &naming(&[(REVIEWER, "reviewer")]),
    );
    hold(fx, REVIEWER, "Reviewer", "  usage: sub-agent-only\n", "");
}

async fn rows(fx: &Fx) -> Vec<(AgentInstanceId, Option<String>, Option<String>, String)> {
    use sqlx::Row;
    sqlx::query(
        "SELECT id, parent_instance_id, sub_agent_name, status FROM agent_instances ORDER BY installed_at",
    )
    .fetch_all(&fx.pool)
    .await
    .expect("select the rows")
    .iter()
    .map(|r| {
        (
            AgentInstanceId::parse(&r.get::<String, _>(0)).expect("an id"),
            r.get(1),
            r.get(2),
            r.get(3),
        )
    })
    .collect()
}

// spec: ordin-desktop/components/PackageCatalogue#PKG-SA-2
// spec: ordin-desktop/components/PackageCatalogue#PKG-SA-5
#[tokio::test]
async fn happy_path_adding_the_builder_adds_its_reviewer() {
    let fx = Fx::new().await;
    analyst_with_reviewer(&fx);
    let preview = fx.pc.preview_add(fx.input()).await.expect("a preview");
    assert_eq!(preview.sub_agents.len(), 1);
    assert_eq!(preview.sub_agents[0].name, "reviewer");
    assert_eq!(preview.sub_agents[0].display_name, "Reviewer");
    let agent = fx.add().await;
    let stored = rows(&fx).await;
    assert_eq!(stored.len(), 2);
    let reviewer = stored
        .iter()
        .find(|r| r.0 != agent.instance.id)
        .expect("the reviewer");
    assert_eq!(
        reviewer.1.as_deref(),
        Some(agent.instance.id.to_string().as_str())
    );
    assert_eq!(reviewer.2.as_deref(), Some("reviewer"));
    assert_eq!(reviewer.3, "ready");
    let listed = fx.pc.list(Some(fx.workspace)).await.expect("the list");
    assert_eq!(listed.len(), 1, "the builder only");
    assert_eq!(listed[0].instance.id, agent.instance.id);
    assert_eq!(listed[0].sub_agents.len(), 1);
    assert_eq!(listed[0].sub_agents[0].name, "reviewer");
    assert_eq!(listed[0].sub_agents[0].agent_instance_id, reviewer.0);
    assert_eq!(agent.sub_agents.len(), 1, "add returns the parent with it");
    let reviewer_agent = fx.pc.get(reviewer.0).await.expect("the reviewer");
    assert_eq!(reviewer_agent.workspaces, vec![fx.workspace]);
}

// spec: ordin-desktop/components/PackageCatalogue#PKG-SA-1
#[tokio::test]
async fn error_the_reviewer_alone() {
    let fx = Fx::new().await;
    analyst_with_reviewer(&fx);
    let reviewer = fx.second_agent(REVIEWER, "Reviewer");
    let mut input = fx.input();
    input.agent = reviewer;
    let error = fx.pc.add(input.clone()).await.expect_err("refused");
    assert_eq!(error.code, "PKG_AGENT_NOT_OFFERED");
    let error = fx.pc.preview_add(input).await.expect_err("refused");
    assert_eq!(error.code, "PKG_AGENT_NOT_OFFERED");
    assert_eq!(fx.instance_count().await, 0);
}

// spec: ordin-desktop/components/PackageCatalogue#PKG-SA-2
#[tokio::test]
async fn error_a_missing_sub_agent() {
    let fx = Fx::new().await;
    hold(
        &fx,
        AGENT_IDENTIFIER,
        "Analyst",
        "",
        &naming(&[("urn:ordin:acme:workspaces:missing", "missing")]),
    );
    let error = fx.pc.add(fx.input()).await.expect_err("refused");
    assert_eq!(error.code, "PKG_SUB_AGENT_UNAVAILABLE");
    assert!(!error.retryable);
    assert_eq!(fx.instance_count().await, 0, "nothing is installed");
}

// spec: ordin-desktop/components/PackageCatalogue#PKG-SA-2
#[tokio::test]
async fn error_a_sub_agent_loop_or_too_deep() {
    let fx = Fx::new().await;
    hold(
        &fx,
        AGENT_IDENTIFIER,
        "Analyst",
        "",
        &naming(&[(REVIEWER, "reviewer")]),
    );
    hold(
        &fx,
        REVIEWER,
        "Reviewer",
        "",
        &naming(&[(AGENT_IDENTIFIER, "back")]),
    );
    let error = fx.pc.add(fx.input()).await.expect_err("a loop");
    assert_eq!(error.code, "PKG_SUB_AGENT_UNAVAILABLE");
    let fx = Fx::new().await;
    let ids: Vec<String> = (1..=4)
        .map(|i| format!("urn:ordin:acme:workspaces:l{i}"))
        .collect();
    hold(
        &fx,
        AGENT_IDENTIFIER,
        "Analyst",
        "",
        &naming(&[(&ids[0], "l1")]),
    );
    for i in 0..3 {
        hold(
            &fx,
            &ids[i],
            "Level",
            "",
            &naming(&[(&ids[i + 1], &format!("l{}", i + 2))]),
        );
    }
    hold(&fx, &ids[3], "Level", "", "");
    let error = fx.pc.add(fx.input()).await.expect_err("too deep");
    assert_eq!(error.code, "PKG_SUB_AGENT_UNAVAILABLE");
    assert_eq!(fx.instance_count().await, 0);
}

// spec: ordin-desktop/components/PackageCatalogue#PKG-SA-3
#[tokio::test]
async fn happy_path_removing_the_parent() {
    let fx = Fx::new().await;
    analyst_with_reviewer(&fx);
    let agent = fx.add().await;
    fx.pc
        .remove(RemoveAgentInput {
            agent_instance_id: agent.instance.id,
            workspace_id: None,
        })
        .await
        .expect("removed");
    for row in rows(&fx).await {
        assert_eq!(row.3, "removed", "{row:?}");
    }
}

// spec: ordin-desktop/components/PackageCatalogue#PKG-SA-3
#[tokio::test]
async fn error_removing_a_sub_agent() {
    let fx = Fx::new().await;
    analyst_with_reviewer(&fx);
    let agent = fx.add().await;
    let reviewer = agent.sub_agents[0].agent_instance_id;
    let error = fx
        .pc
        .remove(RemoveAgentInput {
            agent_instance_id: reviewer,
            workspace_id: None,
        })
        .await
        .expect_err("refused");
    assert_eq!(error.code, "PKG_SUB_AGENT_OWNED");
    assert_eq!(
        fx.pc.get(reviewer).await.expect("kept").instance.status,
        AgentInstanceStatus::Ready
    );
}

// spec: ordin-desktop/components/PackageCatalogue#PKG-SA-4
#[tokio::test]
async fn happy_path_an_update_follows_the_new_sub_agents() {
    let fx = Fx::new().await;
    analyst_with_reviewer(&fx);
    let agent = fx.add().await;
    let reviewer = agent.sub_agents[0].agent_instance_id;
    // The new version names a helper instead of the reviewer.
    hold(
        &fx,
        AGENT_IDENTIFIER,
        "Analyst",
        "",
        &naming(&[(HELPER, "helper")]),
    );
    hold(&fx, HELPER, "Helper", "  usage: sub-agent-only\n", "");
    fx.set_plan(plan("b1", COMMIT_B, "1.3.0"));
    fx.pc.on_repository_updated(fx.repo, &[], &shutdown()).await;
    let updated = fx.pc.get(agent.instance.id).await.expect("the parent");
    assert_eq!(updated.instance.package_version, "1.3.0");
    assert_eq!(updated.sub_agents.len(), 1);
    assert_eq!(updated.sub_agents[0].name, "helper");
    assert_eq!(
        fx.pc.get(reviewer).await.expect("the row").instance.status,
        AgentInstanceStatus::Removed
    );
}

// spec: ordin-desktop/components/PackageCatalogue#PKG-SA-4
#[tokio::test]
async fn error_an_update_whose_sub_agent_is_missing_changes_nothing() {
    let fx = Fx::new().await;
    analyst_with_reviewer(&fx);
    let agent = fx.add().await;
    hold(
        &fx,
        AGENT_IDENTIFIER,
        "Analyst",
        "",
        &naming(&[("urn:ordin:acme:workspaces:missing", "missing")]),
    );
    fx.set_plan(plan("b1", COMMIT_B, "1.3.0"));
    fx.pc.on_repository_updated(fx.repo, &[], &shutdown()).await;
    let kept = fx.pc.get(agent.instance.id).await.expect("the parent");
    assert_eq!(kept.instance.package_version, "1.2.0");
    assert_eq!(kept.sub_agents.len(), 1);
    assert_eq!(kept.sub_agents[0].name, "reviewer");
}

// spec: ordin-desktop/components/PackageCatalogue#PKG-SA-6
#[test]
fn edge_the_builder_reviewer_is_not_ordins_own() {
    assert!(!crate::types::is_own_agent(
        ordin_resolver::model::BUNDLED_REPOSITORY_ID,
        "urn:ordin:default:workspaces:builder-reviewer"
    ));
    assert!(crate::types::is_own_agent(
        ordin_resolver::model::BUNDLED_REPOSITORY_ID,
        BundledAgent::AgentMaker
            .identifier()
            .expect("an identifier")
    ));
}
