//! `ordin.send_message` starts Ordin's Claude Code session through the real Session Supervisor; the
//! session plays a script on the harness's adapter (plan 01, Phase 9).

mod support;

/// The Workspace Service's own fixture: the real Workspace Service, File Service and Agent Folder
/// Manager over SQLite in a temporary folder.
#[path = "../../ordin-workspaces/tests/support/mod.rs"]
mod workspaces_env;

use ordin_runtime_adapter::AdapterKind;
use ordin_types::domain::runs::RunState;
use support::*;

async fn run_state(w: &World, run_id: ordin_types::RunId) -> Option<RunState> {
    w.h.supervisor.get(run_id).await.ok().map(|v| v.run.state)
}

async fn messages(w: &World, author: &str) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT m.text FROM ordin_messages m JOIN ordin_conversations c ON c.id = m.conversation_id \
         WHERE c.workspace_id = ? AND m.author = ? ORDER BY m.rowid",
    )
    .bind(w.h.workspace.to_string())
    .bind(author)
    .fetch_all(w.h.pool())
    .await
    .unwrap()
}

#[tokio::test]
async fn a_message_starts_ordins_session_through_the_real_supervisor() {
    let w = World::new().await;
    let ordin = w.ordin();
    w.h.local.behave(move |start, _| {
        assert!(matches!(
            start.target,
            ordin_types::wire::run::RunTarget::AgentInstance { agent_instance_id } if agent_instance_id == ordin
        ));
        ordin_script(&["Hello, I am Ordin.", "Kestrel is cheapest.", "Northwind is second."])
    });
    let ws = w.h.workspace;
    let sent = w
        .host
        .send_message(ws, "Compare the Q3 quotes.".to_owned(), vec![])
        .await
        .expect("the message is accepted");
    assert!(sent.accepted);

    // One run of Ordin's own agent instance, on Claude Code's local adapter, held by the Supervisor.
    let run_id = w.host.current_run(ws).expect("Ordin has a run");
    assert_eq!(w.ordin_runs(), vec![run_id]);
    let view =
        w.h.supervisor
            .get(run_id)
            .await
            .expect("the Supervisor holds the run");
    assert_eq!(view.run.adapter, AdapterKind::ClaudeLocal);
    assert!(matches!(
        view.run.agent,
        ordin_types::common::AgentRef::AgentInstance { agent_instance_id } if agent_instance_id == ordin
    ));
    // The seed went as the session's first input, opening with the fixed instructions.
    let start = w.h.local.starts.lock().unwrap()[0].clone();
    match start.input {
        ordin_runtime_adapter::StartInput::FreeText { text } => assert!(!text.is_empty()),
        other => panic!("the seed is free text, got {other:?}"),
    }

    // The greeting answers the seed and is not shown (OH-SEED-1); the person's message is the next
    // turn, and only its answer is stored as Ordin's.
    // spec: ordin-desktop/components/OrdinHost#OH-SEED-1
    assert!(
        until(5, || w
            .turns_to(run_id)
            .iter()
            .any(|t| t.ends_with("Compare the Q3 quotes.")))
        .await
    );
    let mut stored = vec![];
    for _ in 0..250 {
        stored = messages(&w, "ordin").await;
        if !stored.is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(stored, vec!["Kestrel is cheapest."]);
    assert_eq!(messages(&w, "person").await, vec!["Compare the Q3 quotes."]);
    assert_eq!(run_state(&w, run_id).await, Some(RunState::Paused));

    // A second message goes to the same session.
    w.host
        .send_message(ws, "And the second cheapest?".to_owned(), vec![])
        .await
        .expect("the second message is accepted");
    assert!(until(5, || w.turns_to(run_id).len() == 2).await);
    assert_eq!(w.host.current_run(ws), Some(run_id));
    assert_eq!(w.ordin_runs().len(), 1, "no second session");
}

/// Every grant `agent` holds in `ws`, as (place, access).
async fn grants_of(
    env: &workspaces_env::Env,
    ws: ordin_types::WorkspaceId,
    agent: ordin_types::AgentInstanceId,
) -> Vec<(
    ordin_types::PlaceId,
    ordin_types::domain::places::FolderAccess,
)> {
    use ordin_types::domain::places::Grantee;
    env.service
        .grants(ws)
        .await
        .expect("the grants are read")
        .into_iter()
        .filter(|g| matches!(g.grantee, Grantee::AgentInstance { agent_instance_id } if agent_instance_id == agent))
        .map(|g| (g.place_id, g.access))
        .collect()
}

// Scenario: Ordin's session starts with read on the own folder and on every link, and a link added
// during the conversation is read too (OH-FIND-1), over the real Workspace Service.
// spec: ordin-desktop/components/OrdinHost#OH-FIND-1
#[tokio::test]
async fn ordins_session_reads_every_folder_of_the_workspace() {
    use ordin_types::domain::places::FolderAccess;
    use ordin_workspaces::LinkLocation;
    let env = workspaces_env::Env::new().await;
    let workspace = env.create_workspace("Casino").await;
    let documents = env
        .service
        .add_link(
            workspace.id,
            LinkLocation::LocalFolder {
                path: env.folder("documents").to_string_lossy().into_owned(),
            },
            Some("documents".to_owned()),
        )
        .await
        .expect("the folder is linked");
    let documents_place = documents.place_id.expect("a linked folder has a place");
    // The real File Service tells the link's kind, which decides read and change (OH-FIND-1).
    let w = World::with_workspaces_and_files(
        std::sync::Arc::new(ordin_host::ports::RealWorkspaces(env.service.clone())),
        std::sync::Arc::new(ordin_host::ports::RealFiles(env.files.clone())),
    )
    .await;
    let ordin = w.ordin();
    w.h.local.behave(move |_, _| {
        ordin_script(&["Hello, I am Ordin.", "Found it.", "Found that one too."])
    });
    let ws = workspace.id;
    w.host
        .send_message(
            ws,
            "Read bluestuff-approach.png in documents".to_owned(),
            vec![],
        )
        .await
        .expect("the message is accepted");
    let run_id = w.host.current_run(ws).expect("Ordin has a run");
    let held = grants_of(&env, ws, ordin).await;
    assert!(
        held.contains(&(workspace.own_folder_place_id, FolderAccess::ReadAndChange)),
        "{held:?}"
    );
    assert!(
        held.contains(&(documents_place, FolderAccess::ReadAndChange)),
        "{held:?}"
    );

    // A link added during the conversation is granted before Ordin's next turn.
    assert!(until(5, || w.turns_to(run_id).len() == 1).await);
    let added = env
        .service
        .add_link(
            workspace.id,
            LinkLocation::LocalFolder {
                path: env.folder("designs").to_string_lossy().into_owned(),
            },
            Some("designs".to_owned()),
        )
        .await
        .expect("the second folder is linked");
    let added_place = added.place_id.expect("a linked folder has a place");
    w.host
        .send_message(ws, "And in designs?".to_owned(), vec![])
        .await
        .expect("the second message is accepted");
    let mut granted = false;
    for _ in 0..250 {
        if grants_of(&env, ws, ordin)
            .await
            .contains(&(added_place, FolderAccess::ReadAndChange))
        {
            granted = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(granted, "{:?}", grants_of(&env, ws, ordin).await);
    // A grant Ordin holds is not set again, so nothing is duplicated or lowered.
    let held = grants_of(&env, ws, ordin).await;
    assert_eq!(held.len(), 3, "{held:?}");
}

// Scenario: Happy path — a file is found by name, and Edge — no match (OH-FIND-2, OH-FIND-3), over
// the real File Service's index of a linked folder in a temporary folder.
// spec: ordin-desktop/components/OrdinHost#OH-FIND-2
// spec: ordin-desktop/components/OrdinHost#OH-FIND-3
#[tokio::test]
async fn find_files_finds_a_linked_file_by_name_through_the_real_index() {
    use ordin_mcp_front::{
        CallVia, ProgressSink, ServerName, ToolCallContext, ToolCaller, ToolKey,
    };
    use ordin_workspaces::LinkLocation;
    let env = workspaces_env::Env::new().await;
    let workspace = env.create_workspace("Casino").await;
    let documents = env.folder("documents");
    std::fs::create_dir_all(documents.join("casino/docs")).expect("folders");
    std::fs::write(
        documents.join("casino/docs/bluestuff-approach.png"),
        b"\x89PNG not really",
    )
    .expect("the file is written");
    let link = env
        .service
        .add_link(
            workspace.id,
            LinkLocation::LocalFolder {
                path: documents.to_string_lossy().into_owned(),
            },
            Some("documents".to_owned()),
        )
        .await
        .expect("the folder is linked");
    let place = link.place_id.expect("a linked folder has a place");
    // The index is filled in the background; wait until it holds the file.
    let mut indexed = false;
    for _ in 0..250 {
        let found = env
            .files
            .search(
                &[workspace.own_folder_place_id, place],
                "bluestuff-approach",
                5,
            )
            .await
            .expect("the search runs");
        if found.hits.iter().any(|h| h.name_match) && found.coverage.indexed == found.coverage.total
        {
            indexed = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(indexed, "the linked folder is indexed");

    let w = World::with_workspaces_and_files(
        std::sync::Arc::new(ordin_host::ports::RealWorkspaces(env.service.clone())),
        std::sync::Arc::new(ordin_host::ports::RealFiles(env.files.clone())),
    )
    .await;
    w.h.local
        .behave(move |_, _| ordin_script(&["Hello, I am Ordin.", "Found it."]));
    let ws = workspace.id;
    w.host
        .send_message(ws, "Find bluestuff-approach".to_owned(), vec![])
        .await
        .expect("the message is accepted");
    let run_id = w.host.current_run(ws).expect("Ordin has a run");
    let call = |name: &str| {
        let provider = w.host.tool_provider();
        let ctx = ToolCallContext {
            run_id,
            workspace_id: ws,
            agent_instance_id: w.ordin(),
            caller: ToolCaller::Ordin,
            scope_id: None,
            coding_task_id: None,
            call_id: ordin_types::ToolRequestId::new(),
            correlation_id: "find-files".to_owned(),
            deadline: std::time::Instant::now() + std::time::Duration::from_secs(30),
            cancel: tokio_util::sync::CancellationToken::new(),
            progress: ProgressSink::detached(),
            only_needed_parts: false,
            via: CallVia::Harness,
        };
        let key = ToolKey {
            server: ServerName::new("ordin").unwrap(),
            tool: "find_files".to_owned(),
        };
        let args = serde_json::json!({ "name": name });
        async move { provider.call(ctx, &key, args).await }
    };
    let found = call("bluestuff-approach").await.expect("the search runs");
    assert_eq!(found.text, "documents/casino/docs/bluestuff-approach.png");
    let none = call("nothing-like-this").await.expect("the search runs");
    assert_eq!(
        none.text,
        "No file named like 'nothing-like-this' in this workspace's folders."
    );
}

/// The lines written through ordin's own log format, kept for a test to read.
#[derive(Clone, Default)]
struct Lines(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Lines {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

// Scenario: Happy path — saved where the person said (OH-SAVE-1 to OH-SAVE-6), and Edge — an unused
// folder is tidied (OH-DEST-1, OH-DEST-3), over the real Workspace Service and File Service in a
// temporary folder: the folders are made before the agent starts, the run-only grant is set back
// when the run ends, an empty folder made in the own folder is removed, and a folder made in a
// person's folder is left.
// spec: ordin-desktop/components/OrdinHost#OH-SAVE-4
// spec: ordin-desktop/components/OrdinHost#OH-SAVE-6
// spec: ordin-desktop/components/OrdinHost#OH-DEST-1
// spec: ordin-desktop/components/OrdinHost#OH-DEST-3
#[tokio::test]
async fn save_in_makes_the_folder_first_and_puts_everything_back_through_the_real_services() {
    use ordin_mcp_front::{
        CallVia, ProgressSink, ServerName, ToolCallContext, ToolCaller, ToolKey,
    };
    use ordin_types::domain::places::{FolderAccess, Grantee};
    use ordin_workspaces::LinkLocation;
    let lines = Lines::default();
    let writer = lines.clone();
    let _log = tracing::subscriber::set_default(ordin_types::log::subscriber(
        move || writer.clone(),
        tracing::Level::INFO,
    ));
    let env = workspaces_env::Env::new().await;
    let workspace = env.create_workspace("Casino").await;
    let documents = env.folder("documents");
    std::fs::create_dir_all(&documents).expect("folder");
    let link = env
        .service
        .add_link(
            workspace.id,
            LinkLocation::LocalFolder {
                path: documents.to_string_lossy().into_owned(),
            },
            Some("documents".to_owned()),
        )
        .await
        .expect("the folder is linked");
    let place = link.place_id.expect("a linked folder has a place");
    let own = workspace.own_folder_place_id;
    let own_root = env.files.place(own).await.expect("the own folder").path;

    let w = World::with_workspaces_and_files(
        std::sync::Arc::new(ordin_host::ports::RealWorkspaces(env.service.clone())),
        std::sync::Arc::new(ordin_host::ports::RealFiles(env.files.clone())),
    )
    .await;
    let writer_agent = ordin_host::testkit::agent("Writer");
    let agent_id = writer_agent.agent_instance_id;
    w.fakes.inspector.agents.lock().unwrap().push(writer_agent);
    // The agent's run ends after a moment, so its end puts back what was made for it.
    let ordin = w.ordin();
    w.h.local.behave(move |start, _| match start.target {
        ordin_types::wire::run::RunTarget::AgentInstance { agent_instance_id }
            if agent_instance_id == ordin =>
        {
            ordin_script(&["Hello, I am Ordin.", "Started."])
        }
        _ => {
            let mut plan = vec![support::orch::Act::Sleep(500)];
            plan.extend(support::orch::done("Written."));
            plan
        }
    });
    let ws = workspace.id;
    w.host
        .send_message(
            ws,
            "Write it up and save it in documents/casino/docs".to_owned(),
            vec![],
        )
        .await
        .expect("the message is accepted");
    let run_id = w.host.current_run(ws).expect("Ordin has a run");
    let call = |save_in: &str| {
        let provider = w.host.tool_provider();
        let ctx = ToolCallContext {
            run_id,
            workspace_id: ws,
            agent_instance_id: w.ordin(),
            caller: ToolCaller::Ordin,
            scope_id: None,
            coding_task_id: None,
            call_id: ordin_types::ToolRequestId::new(),
            correlation_id: "save-in".to_owned(),
            deadline: std::time::Instant::now() + std::time::Duration::from_secs(30),
            cancel: tokio_util::sync::CancellationToken::new(),
            progress: ProgressSink::detached(),
            only_needed_parts: false,
            via: CallVia::Harness,
        };
        let key = ToolKey {
            server: ServerName::new("ordin").unwrap(),
            tool: "delegate".to_owned(),
        };
        let args = serde_json::json!({
            "agent": agent_id.to_string(),
            "brief": "Write up the casino approach",
            "save_in": save_in,
        });
        async move { provider.call(ctx, &key, args).await }
    };
    let grant_on = |place_id| {
        let service = env.service.clone();
        async move {
            service
                .grants(ws)
                .await
                .expect("grants")
                .into_iter()
                .find(|g| {
                    g.place_id == place_id
                        && matches!(g.grantee, Grantee::AgentInstance { agent_instance_id } if agent_instance_id == agent_id)
                })
                .map(|g| g.access)
        }
    };

    // A person's folder: made before the agent starts, left when the run ends.
    // The agent reads and changes every local folder of the workspace (OH-FIND-5), so read and
    // change is what it holds before, and after.
    let before = Some(FolderAccess::ReadAndChange);
    let out = call("documents/casino/docs").await.expect("delegated");
    assert!(out.text.starts_with("Started:"), "{}", out.text);
    assert!(
        documents.join("casino/docs").is_dir(),
        "the folder is made first"
    );
    let mut set_back = false;
    for _ in 0..500 {
        if grant_on(place).await == before {
            set_back = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(
        set_back,
        "the run-only grant is set back: {:?}",
        grant_on(place).await
    );
    assert!(
        documents.join("casino/docs").is_dir(),
        "a person's folder is left"
    );

    // The own folder: made, then removed while empty when the run ends.
    let made = std::path::Path::new(&own_root).join("drafts/casino");
    let out = call("Casino/drafts/casino").await.expect("delegated");
    assert!(out.text.starts_with("Started:"), "{}", out.text);
    // Deepest first: "drafts" goes after "drafts/casino", so wait for both.
    let outer = std::path::Path::new(&own_root).join("drafts");
    assert!(
        until(20, || !made.exists() && !outer.exists()).await,
        "every empty folder made in the own folder is tidied"
    );

    // OH-SAVE-6: the place's kind and whether a grant was made; never the path.
    let text = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
    let saved: Vec<&str> = text
        .lines()
        .filter(|l| l.contains(r#""event":"ordin_host.save_in""#))
        .collect();
    assert_eq!(saved.len(), 2, "{text}");
    assert!(
        // The agent already holds read and change on a linked person's folder (OH-FIND-5), so no
        // grant is made for the run.
        saved[0].contains("persons_folder") && saved[0].contains(r#""granted_for_run":false"#),
        "{}",
        saved[0]
    );
    assert!(saved[1].contains("workspace_folder"), "{}", saved[1]);
    assert!(
        !text.contains("casino/docs") && !text.contains("drafts/casino"),
        "{text}"
    );
}
