//! The functions of a workspace in the program, over the real modules (OrdinDesktop.md DSK-FN-1, DSK-FN-2;
//! ServiceApi.md SVC-FN-1, SVC-FN-2).

use std::sync::Arc;
use std::time::{Duration, Instant};

use ordin_mcp_front::{ProgramProfile, SessionGrant, ToolCaller};
use ordin_service_api::{command, dispatch};
use ordin_types::WorkspaceId;
use ordin_workspaces::WorkspaceFunction::{Agents, Architecture, Dashboards, Knowledge, Minutes};
use serde_json::{json, Value};

use crate::core::{Core, QuitReason};
use crate::test_support::TempDir;
use crate::wiring_tests::{context, wire_all};

async fn started(dir: &TempDir) -> Arc<Core> {
    Core::from_runner(wire_all(dir).await)
        .await
        .expect("a start")
}

async fn call(core: &Core, name: &str, input: Value) -> Result<Value, String> {
    let api = core.modules.service_api.clone().unwrap();
    dispatch(&*api, &context(), command(name).expect("row"), input)
        .await
        .map_err(|e| e.code)
}

async fn set(core: &Core, id: WorkspaceId, function: &str, on: bool) -> Result<Value, String> {
    let input = json!({ "workspace_id": id, "function": function, "on": on });
    call(core, "workspaces.set_function", input).await
}

/// As a computer from before the choice: no workspace has a value.
async fn forget(core: &Core) {
    let journal = core.modules.journal.clone().unwrap();
    let pool = journal.datastore().sqlite().unwrap();
    for sql in [
        "DELETE FROM workspace_functions",
        "INSERT INTO workspace_functions_undecided SELECT id FROM workspaces",
    ] {
        sqlx::query(sql).execute(pool).await.unwrap();
    }
}

fn old_switch(core: &Core, on: bool) {
    let mut file = serde_json::to_value(crate::prefs::DesktopPreferences::default()).unwrap();
    file["register"]["enabled"] = json!(on);
    std::fs::write(&core.paths.preferences, file.to_string()).unwrap();
}

// Scenario: Happy path — the update hides nothing that is used; Edge case — the register was switched off for
// the computer
// spec: ordin-desktop/components/OrdinDesktop#DSK-FN-1
#[tokio::test]
async fn the_first_start_shows_what_each_workspace_uses() {
    let dir = TempDir::new("functions-first");
    let core = started(&dir).await;
    let workspaces = core.modules.workspaces.clone().unwrap();
    let used = workspaces.create("Used".into()).await.unwrap().id;
    let empty = workspaces.create("Empty".into()).await.unwrap().id;
    let registers = core.modules.register.clone().unwrap();
    registers.create("Mine".into(), Some(used)).await.unwrap();
    let journal = core.modules.journal.clone().unwrap();
    let kept = ordin_journal::NewMinutes {
        workspace_id: used,
        title: "Weekly".into(),
        source: ordin_types::wire::minutes::MinutesSource::AudioFile,
        source_name: "weekly.m4a".into(),
        body: "Said.".into(),
        recording: None,
        run_id: None,
    };
    journal.keep_minutes(kept).await.unwrap();
    // Neither has more than what is always there at first.
    for id in [used, empty] {
        assert_eq!(
            workspaces.functions(id).await.unwrap(),
            [Agents, Dashboards, Knowledge]
        );
    }
    // One program at a time has the sockets of a folder.
    drop((workspaces, registers, journal));
    let _ = core.quit(QuitReason::PersonQuit).await;
    drop(core);
    for (before, first) in [
        (
            true,
            vec![Agents, Architecture, Dashboards, Minutes, Knowledge],
        ),
        (false, vec![Agents, Dashboards, Minutes, Knowledge]),
    ] {
        let core = started_again(&dir, before).await;
        let workspaces = core.modules.workspaces.clone().unwrap();
        assert_eq!(workspaces.functions(used).await.unwrap(), first);
        assert_eq!(
            workspaces.functions(empty).await.unwrap(),
            [Agents, Dashboards, Knowledge]
        );
        let registers = core.modules.register.clone().unwrap();
        assert_eq!(registers.enabled_in(used), before);
        assert!(!registers.enabled_in(empty));
        assert!(registers.workspace(used).await.unwrap().main.is_some());
        let _ = core.quit(QuitReason::PersonQuit).await;
    }
}

/// Makes the store as it was before the choice and starts over it.
async fn started_again(dir: &TempDir, register_on: bool) -> Arc<Core> {
    let core = started(dir).await;
    forget(&core).await;
    old_switch(&core, register_on);
    let _ = core.quit(QuitReason::PersonQuit).await;
    drop(core);
    started(dir).await
}

// Scenario: Happy path — no restart
// spec: ordin-desktop/components/OrdinDesktop#DSK-FN-2
// spec: ordin-desktop/components/ServiceApi#SVC-FN-1
// spec: ordin-desktop/components/ServiceApi#SVC-FN-2
#[tokio::test]
async fn an_open_session_has_and_loses_the_tool_of_its_workspace() {
    let dir = TempDir::new("functions-session");
    let core = started(&dir).await;
    let workspaces = core.modules.workspaces.clone().unwrap();
    let here = workspaces.create("Here".into()).await.unwrap().id;
    let there = workspaces.create("There".into()).await.unwrap().id;
    let registers = core.modules.register.clone().unwrap();
    registers.create("Mine".into(), Some(here)).await.unwrap();
    let agent = ordin_types::AgentInstanceId::new();
    let read = Some(ordin_register::RegisterAccess::Read);
    registers.set_access(here, agent, read).await.unwrap();
    let front = core.modules.mcp_front.clone().unwrap();
    let run = ordin_types::RunId::new();
    // Opened while Architecture is not shown: it has the tool once it is.
    // spec: ordin-desktop/components/McpFront#MCP-LS-4
    let opened = front
        .open_session(SessionGrant {
            run_id: run,
            workspace_id: here,
            agent_instance_id: agent,
            harness: ordin_types::domain::HarnessKind::ClaudeCode,
            profile: ProgramProfile::Desktop,
            caller: ToolCaller::Agent,
            scope_id: None,
            coding_task_id: None,
            only_servers: None,
        })
        .await
        .unwrap();
    assert!(opened.servers.iter().any(|s| s.name.as_str() == "register"));
    let offered = || {
        let tools = front.offered_tools(run).unwrap();
        tools.iter().any(|t| t.server.as_str() == "register")
    };
    assert!(!offered());
    for on in [true, false, true] {
        let view = set(&core, here, "architecture", on).await.unwrap();
        assert_eq!(
            view,
            json!({ "function": "architecture", "shown": on, "in_use": false })
        );
        assert_eq!(registers.enabled_in(here), on);
        assert!(!registers.enabled_in(there));
        let until = Instant::now() + Duration::from_secs(5);
        while offered() != on {
            assert!(Instant::now() < until, "the session follows {on}");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
    let input = json!({ "workspace_id": here });
    let views = call(&core, "workspaces.functions", input).await.unwrap();
    assert_eq!(
        views[0],
        json!({ "function": "agents", "shown": true, "in_use": false })
    );
    assert_eq!(
        views[1],
        json!({ "function": "architecture", "shown": true, "in_use": false })
    );
    let _ = core.quit(QuitReason::PersonQuit).await;
}

// Scenario: Error path — in use; Edge case — a function the build does not have
// spec: ordin-desktop/components/OrdinDesktop#DSK-FN-2
// spec: ordin-desktop/components/ServiceApi#SVC-FN-2
// spec: ordin-desktop/cross-cutting/ErrorHandling#EH-FN-1
#[tokio::test]
async fn what_is_worked_on_cannot_be_hidden() {
    let dir = TempDir::new("functions-in-use");
    let core = started(&dir).await;
    let workspaces = core.modules.workspaces.clone().unwrap();
    let id = workspaces.create("Here".into()).await.unwrap().id;
    set(&core, id, "minutes", true).await.unwrap();
    let minutes = core.modules.minutes.clone().unwrap();
    let file = dir.path().join("weekly.vtt");
    std::fs::write(&file, "WEBVTT\n\n00:00.000 --> 00:02.000\nHello.\n").unwrap();
    let job = minutes.import(id, file).await.unwrap();
    let refused = set(&core, id, "minutes", false).await;
    assert_eq!(refused.unwrap_err(), "WS_FUNCTION_IN_USE");
    assert_eq!(
        workspaces.functions(id).await.unwrap(),
        [Agents, Dashboards, Minutes, Knowledge]
    );
    minutes.cancel_job(job.id).await.unwrap();
    set(&core, id, "minutes", false).await.unwrap();
    assert_eq!(
        workspaces.functions(id).await.unwrap(),
        [Agents, Dashboards, Knowledge]
    );

    // A mailbox that is linked is in use, in a build that reads mail.
    let journal = core.modules.journal.clone().unwrap();
    sqlx::query("INSERT INTO email_links VALUES ('01890000-0000-7000-8000-000000000001', ?1, 'folder_or_label', 'Work', '[]', '[]', 'Work', 'active', '2026-12-01T00:00:00.000Z')")
        .bind(id.to_string())
        .execute(journal.datastore().sqlite().unwrap())
        .await
        .unwrap();
    let hidden = set(&core, id, "email", false).await.unwrap_err();
    if crate::groups::switch_on("mail") {
        assert_eq!(hidden, "WS_FUNCTION_IN_USE");
    } else {
        assert_eq!(hidden, "SVC_INPUT_INVALID");
    }
    let _ = core.quit(QuitReason::PersonQuit).await;
}

// Scenarios: Happy path — Architecture is ready once it is shown; Edge case — hidden and shown again
// spec: ordin-desktop/components/OrdinDesktop#DSK-RG-17
#[tokio::test]
async fn showing_architecture_makes_the_first_register_of_the_workspace() {
    let dir = TempDir::new("functions-first-register");
    let core = started(&dir).await;
    let workspaces = core.modules.workspaces.clone().unwrap();
    let id = workspaces.create("Payments".into()).await.unwrap().id;
    let registers = core.modules.register.clone().unwrap();
    assert!(registers.workspace(id).await.unwrap().main.is_none());
    for on in [true, false, true] {
        set(&core, id, "architecture", on).await.unwrap();
    }
    let used = registers.workspace(id).await.unwrap().main.unwrap();
    assert_eq!(used.name, "Payments");
    assert_eq!(registers.list().await.unwrap().len(), 1);
    let _ = core.quit(QuitReason::PersonQuit).await;
}
