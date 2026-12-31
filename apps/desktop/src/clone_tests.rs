//! The clone commands over the real Project Service and Workspace Service (ServiceApi.md SVC-CL-1 to
//! SVC-CL-5 of the 2026-02-28 clone amendment). No test reaches github.com.

use std::sync::Arc;

use ordin_service_api::{command, dispatch};
use serde_json::{json, Value};

use crate::service_api::{ApiModules, DesktopErrorSentences, DesktopServiceApi};
use crate::test_support::TempDir;
use crate::wiring::ModuleRunner;
use crate::wiring_tests::context;

async fn api(dir: &TempDir) -> (DesktopServiceApi, ModuleRunner) {
    let runner = crate::wiring_tests::wire_all(dir).await;
    let m = &runner.modules;
    let sentences = Arc::new(DesktopErrorSentences {
        localisation: m.localisation.clone().expect("localisation"),
    });
    let api = DesktopServiceApi::new(
        ApiModules {
            backend: m.backend,
            journal: m.journal.clone(),
            localisation: m.localisation.clone(),
            files: m.files.clone(),
            workspaces: m.workspaces.clone(),
            projects: m.projects.clone(),
            ..ApiModules::default()
        },
        sentences,
    );
    (api, runner)
}

// Scenario: Error — deleting a copy another workspace still links (SVC-CL-5)
// Scenario: Facts of a non-repository link (SVC-CL-4)
// spec: ordin-desktop/components/ServiceApi#SVC-CL-4
// spec: ordin-desktop/components/ServiceApi#SVC-CL-5
#[tokio::test]
async fn a_copy_linked_by_another_workspace_is_kept() {
    let dir = TempDir::new("clone-still-linked");
    let (api, _runner) = api(&dir).await;
    let ctx = context();
    let call = |name: &'static str, input: Value| {
        let api = &api;
        let ctx = &ctx;
        async move { dispatch(api, ctx, command(name).expect("row"), input).await }
    };
    let copy = dir.path().join("code").join("portal");
    std::fs::create_dir_all(copy.join(".git")).unwrap();
    std::fs::write(copy.join("readme.md"), "portal\n").unwrap();
    let path = copy.to_string_lossy().into_owned();

    let mut links = Vec::new();
    for name in ["A", "B"] {
        let workspace = call("workspaces.create", json!({ "name": name }))
            .await
            .expect("created");
        let link = call(
            "workspaces.add_link",
            json!({ "workspace_id": workspace["id"], "location": { "kind": "git_repository_folder", "path": path }, "display_name": null }),
        )
        .await
        .expect("linked");
        links.push(link);
    }
    // A link Ordin did not download answers every fact false or 0.
    let facts = call(
        "projects.clone_removal_facts",
        json!({ "source_link_id": links[0]["id"] }),
    )
    .await
    .expect("facts");
    assert_eq!(
        facts,
        json!({ "downloaded_by_ordin": false, "uncommitted_files": 0, "unpushed_commits": 0, "stashes": 0 })
    );
    call(
        "workspaces.remove_link",
        json!({ "source_link_id": links[0]["id"] }),
    )
    .await
    .expect("removed");
    let kept = call("projects.delete_downloaded_copy", json!({ "path": path }))
        .await
        .unwrap_err();
    assert_eq!(kept.code, "PROJ_CLONE_STILL_LINKED");
    assert_eq!(
        kept.message,
        "Another workspace still uses this folder, so it was kept."
    );
    assert!(copy.join("readme.md").exists());

    // Unlinked everywhere, a folder Ordin did not download is still never deleted.
    call(
        "workspaces.remove_link",
        json!({ "source_link_id": links[1]["id"] }),
    )
    .await
    .expect("removed");
    let refused = call("projects.delete_downloaded_copy", json!({ "path": path }))
        .await
        .unwrap_err();
    assert_eq!(refused.code, "PROJ_CLONE_NOT_DOWNLOADED");
    assert!(copy.join("readme.md").exists());

    let unknown = call(
        "projects.clone_removal_facts",
        json!({ "source_link_id": "0192a1d0-1111-7222-8333-444455556666" }),
    )
    .await
    .unwrap_err();
    assert_eq!(unknown.code, "WS_LINK_NOT_FOUND");
}

// spec: ordin-desktop/components/ServiceApi#SVC-CL-1
// spec: ordin-desktop/components/ServiceApi#SVC-CL-3
#[tokio::test]
async fn owner_refusals_pass_through_with_their_sentence() {
    let dir = TempDir::new("clone-refusals");
    let (api, _runner) = api(&dir).await;
    let ctx = context();
    let call = |name: &'static str, input: Value| {
        let api = &api;
        let ctx = &ctx;
        async move { dispatch(api, ctx, command(name).expect("row"), input).await }
    };
    let invalid = call(
        "projects.remote_branches",
        json!({ "address": "https://gitlab.com/acme/portal" }),
    )
    .await
    .unwrap_err();
    assert_eq!(invalid.code, "PROJ_CLONE_ADDRESS_INVALID");
    assert!(
        invalid.message.contains("github.com"),
        "{}",
        invalid.message
    );
    let id = json!({ "clone_id": "0192a1d0-1111-7222-8333-444455556666" });
    let unknown = call("projects.clone_progress", id.clone())
        .await
        .unwrap_err();
    assert_eq!(unknown.code, "PROJ_CLONE_UNKNOWN");
    let unknown = call("projects.cancel_clone", id).await.unwrap_err();
    assert_eq!(unknown.code, "PROJ_CLONE_UNKNOWN");
    // An empty address is refused by the input check, which runs before the command is dispatched.
    let mut empty = ordin_service_api::commands::projects::ProjectsRemoteBranchesInput {
        address: String::new(),
    };
    let refused = ordin_service_api::CommandInput::check(&mut empty).unwrap_err();
    assert_eq!(
        (refused.code, refused.at.as_str()),
        ("SVC_INPUT_INVALID", "/input/address")
    );
}

// Smoke test 2026-12-06: a repository added to a workspace showed "That project wasn't found" under
// Code, and its files could not be edited, because nothing opened it as a project. The program opens
// it when the link becomes active (ProjectService.md *Who calls what*), so `projects.for_place`
// finds it (PRJ-CG-1); a second workspace linking the same folder finds the same project.
// spec: ordin-desktop/components/ProjectService#PRJ-CG-1
// spec: ordin-desktop/components/ProjectService#PRJ-CG-10
// spec: ordin-desktop/components/ProjectService#PRJ-CG-11
#[tokio::test]
async fn a_linked_repository_is_open_as_a_project() {
    let dir = TempDir::new("linked-repo-project");
    let (api, _runner) = api(&dir).await;
    let ctx = context();
    let call = |name: &'static str, input: Value| {
        let api = &api;
        let ctx = &ctx;
        async move { dispatch(api, ctx, command(name).expect("row"), input).await }
    };
    let copy = dir.path().join("code").join("portal");
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::write(copy.join("readme.md"), "portal\n").unwrap();
    let init = std::process::Command::new("git")
        .args(["init", "-q", "-b", "main"])
        .current_dir(&copy)
        .status()
        .expect("git runs");
    assert!(init.success());
    let path = copy.to_string_lossy().into_owned();

    let mut found = Vec::new();
    for name in ["A", "B"] {
        let workspace = call("workspaces.create", json!({ "name": name }))
            .await
            .expect("created");
        let link = call(
            "workspaces.add_link",
            json!({ "workspace_id": workspace["id"], "location": { "kind": "git_repository_folder", "path": path }, "display_name": null }),
        )
        .await
        .expect("linked");
        let project = call(
            "projects.for_place",
            json!({ "place_id": link["place_id"] }),
        )
        .await
        .expect("read");
        assert!(
            project.is_object(),
            "{name}: the linked repository is open as a project"
        );
        found.push((
            project["id"].clone(),
            link["id"].clone(),
            link["place_id"].clone(),
        ));
    }
    assert_eq!(found[0].0, found[1].0, "one project per folder");

    // PRJ-CG-10: a project closed since (as one linked before the program opened it on linking) is
    // open again after a start.
    call("projects.close", json!({ "project_id": found[0].0 }))
        .await
        .expect("closed");
    let place = found[0].2.clone();
    let none = call("projects.for_place", json!({ "place_id": place }))
        .await
        .expect("read");
    assert!(none.is_null(), "closed before the start");
    api.open_linked_repositories().await;
    let again = call("projects.for_place", json!({ "place_id": place }))
        .await
        .expect("read");
    assert!(again.is_object(), "open again after the start");

    // PRJ-CG-11: removing one of two links keeps the project; removing the last closes it.
    call(
        "workspaces.remove_link",
        json!({ "source_link_id": found[0].1 }),
    )
    .await
    .expect("removed");
    let kept = call("projects.for_place", json!({ "place_id": place }))
        .await
        .expect("read");
    assert!(kept.is_object(), "another workspace still links it");
    call(
        "workspaces.remove_link",
        json!({ "source_link_id": found[1].1 }),
    )
    .await
    .expect("removed");
    let closed = call("projects.for_place", json!({ "place_id": place }))
        .await
        .expect("read");
    assert!(closed.is_null(), "the last link removed closes the project");
}
