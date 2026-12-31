//! The remote team modules (ServiceApi.md SVC-TS-1): their rows with the `team-workspace` switch, and
//! the refusal of a build without it.

use ordin_service_api::{accept, CallOrigin, Incoming};
use ordin_types::{BackendId, CommandRequestId, DesktopPairingId};
use serde_json::{json, Value};

/// `accept` of one command from a paired desktop, by a backend that answers `groups`.
fn sent(
    command: &str,
    input: Value,
    groups: &[&'static str],
) -> Result<&'static str, &'static str> {
    let backend = BackendId::new();
    let body = json!({
        "api_version": {"major": 1, "minor": 0},
        "request_id": CommandRequestId::new(),
        "command": command,
        "backend": backend,
        "input": input,
    })
    .to_string();
    accept(&Incoming {
        body: body.as_bytes(),
        routed_name: command,
        origin: CallOrigin::PairedDesktop {
            desktop_pairing_id: DesktopPairingId::new(),
            computer_name: "Ana".into(),
        },
        this_backend: backend,
        groups,
    })
    .map(|accepted| accepted.meta.name)
    .map_err(|refusal| refusal.code)
}

/// A desktop, a personal server, or a server without the switch: the same refusal whether or not the
/// rows are in the build.
// spec: ordin-desktop/components/ServiceApi#SVC-TS-1
#[test]
fn a_backend_without_the_groups_answers_not_in_this_version() {
    for command in [
        "team.mine",
        "team_sync.pull",
        "team_memory.search",
        "register_shared.read",
    ] {
        assert_eq!(
            sent(command, json!({}), &["service"]),
            Err("SVC_NOT_IN_THIS_VERSION"),
            "{command}"
        );
    }
    // A group no build has is still unknown.
    assert_eq!(
        sent("teams.mine", json!({}), &["service"]),
        Err("SVC_COMMAND_UNKNOWN")
    );
}

#[cfg(feature = "team-workspace")]
mod with_the_switch {
    use ordin_types::TeamId;

    use super::*;
    use ordin_service_api::{Budget, Effect, Scope, CATALOGUE};

    const GROUPS: &[&str] = &["team", "team_memory", "team_sync", "register_shared"];

    #[test]
    fn the_twenty_rows_are_served_to_paired_desktops() {
        let rows: Vec<_> = CATALOGUE
            .iter()
            .filter(|m| GROUPS.contains(&m.module))
            .collect();
        assert_eq!(rows.len(), 20);
        // The three rows of the carrier act on this desktop's own workspaces.
        let local: Vec<_> = rows
            .iter()
            .filter(|m| m.scope != Scope::Any)
            .map(|m| m.name)
            .collect();
        assert_eq!(
            local,
            ["team.carrier", "team.move", "team.open_from_server"]
        );
        let changes: Vec<_> = rows
            .iter()
            .filter(|m| m.effect == Effect::Change)
            .map(|m| m.name)
            .collect();
        assert_eq!(
            changes,
            [
                "team.move",
                "team.open_from_server",
                "team.invite",
                "team.set_role",
                "team.remove",
                "team_sync.publish",
                "team_sync.put_file",
                "team_sync.mark_moved",
                "register_shared.publish"
            ]
        );
        let transfers = rows.iter().filter(|m| m.budget == Budget::Transfer).count();
        assert_eq!(transfers, 8);
        assert_eq!(sent("team.mine", json!({}), GROUPS), Ok("team.mine"));
    }

    // spec: ordin-desktop/components/TeamKnowledgeServer#team_knowledge.add_source
    #[test]
    fn the_knowledge_rows_are_served_and_their_inputs_checked() {
        let groups: &[&str] = &["team_knowledge"];
        let team = TeamId::new();
        assert_eq!(
            sent("team_knowledge.sources", json!({"team_id": team}), groups),
            Ok("team_knowledge.sources")
        );
        let add = |source: Value| {
            sent(
                "team_knowledge.add_source",
                json!({"team_id": team, "source": source, "readable_by_every_member": true}),
                groups,
            )
        };
        let source = |url: &str| json!({"kind": "git", "url": url, "branch": "main"});
        assert_eq!(
            add(source("https://git.example.org/a.git")),
            Ok("team_knowledge.add_source")
        );
        assert_eq!(add(source("")), Err("SVC_INPUT_INVALID"));
        assert_eq!(
            add(json!({"kind": "folder", "path": "/etc"})),
            Err("SVC_INPUT_INVALID")
        );
    }

    #[test]
    fn inputs_outside_their_limits_are_refused() {
        let team = TeamId::new();
        let workspace = ordin_types::WorkspaceId::new();
        let search = |query: &str, limit: u32| {
            sent(
                "team_memory.search",
                json!({"team_id": team, "workspace_id": workspace, "query": query, "limit": limit}),
                GROUPS,
            )
        };
        assert_eq!(search("release", 50), Ok("team_memory.search"));
        assert_eq!(search("release", 51), Err("SVC_INPUT_INVALID"));
        assert_eq!(search("release", 0), Err("SVC_INPUT_INVALID"));
        assert_eq!(search("", 5), Err("SVC_INPUT_INVALID"));
        // A file's name in the store is its hash, so nothing else passes as one.
        let file = |sha256: &str| {
            sent(
                "team_sync.get_file",
                json!({"team_id": team, "sha256": sha256}),
                GROUPS,
            )
        };
        assert_eq!(file(&"a".repeat(64)), Ok("team_sync.get_file"));
        assert_eq!(file("../../ordin.lock"), Err("SVC_INPUT_INVALID"));
        assert_eq!(
            sent(
                "team_sync.pull",
                json!({"team_id": team, "since": -1}),
                GROUPS
            ),
            Err("SVC_INPUT_INVALID")
        );
        // spec: ordin-desktop/components/RegisterRuntime#RRT-TP-4
        let pull = |since: i64, until: i64| {
            let input = json!({"team_id": team, "since": since, "until": until});
            sent("register_shared.pull_planning", input, GROUPS)
        };
        assert_eq!(pull(3, 3), Ok("register_shared.pull_planning"));
        assert_eq!(pull(3, 2), Err("SVC_INPUT_INVALID"));
    }

    #[test]
    fn a_change_set_over_one_mebibyte_reaches_the_team_server() {
        let input = json!({
            "team_id": TeamId::new(),
            "change_set": {
                "id": ordin_types::id::TeamChangeSetId::new(),
                "function": "workspace",
                "workspace_id": ordin_types::WorkspaceId::new(),
                "author": "Ana",
                "agent": null,
                "changes": [{
                    "item_id": ordin_types::TeamItemId::new(),
                    "item_kind": "knowledge_page",
                    "content": {"body": "x".repeat(2 * 1024 * 1024)},
                    "base": null,
                    "file": null
                }]
            }
        });
        assert_eq!(
            sent("team_sync.publish", input, GROUPS),
            Ok("team_sync.publish")
        );
    }
}
