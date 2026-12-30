//! The `minutes` group (ServiceApi.md SVC-MIN-1 to SVC-MIN-4), one test per Gherkin scenario.
//! The build-without-the-switch scenario runs in every build without `minutes`.

use ordin_service_api::*;

// spec: ordin-desktop/components/ServiceApi#SVC-MIN-1
#[cfg(feature = "minutes")]
#[test]
fn contract_twenty_local_commands_in_a_build_with_minutes() {
    // 479 with files.move and files.show_in_folder (FileService.md FS-MV, OrdinDesktop.md DSK-SIF-1);
    // 481 with memory.merge_stance and memory.stances_not_alike (SVC-ST-1); 483 with files.run_changes and
    // runs.undo_changes (FileService.md FS-UR-8, OrdinHost.md OH-UR-3); 484 with confluence.replace_token
    // (SVC-CONF-TOKEN-2); 491 with the four folder commands and app.pick_files (SVC-FO, DSK-FO-1); 492 with
    // files.save_exports (OrdinDesktop.md DSK-EXA-1), which waits for the person, so `interactive` is unchanged.
    // 493 with workspaces.file_link (SVC-LF-1).
    // 498 with the five group commands (SVC-GR-1 to SVC-GR-5); 504 with the six clone commands (SVC-CL-7).
    // 512 with the four workflow-branch commands (SVC-CG-1); 514 with the two language-helper
    // commands (SVC-LH-1); 515 with runs.steer (SVC-CG-2); 516 with projects.coding_task (SVC-CG-5).
    // 518 after ADR-136: three run commands added, keep_attempt removed (SVC-FBR-1, SVC-FBR-2).
    // 519 after team_knowledge.start_workspace (SVC-TW-ER-1).
    // 524 with the five team workspace sync commands (SVC-TW-SY-1); 525 with dashboards.newest_report
    // (SVC-TW-SY-5); 528 with the three principles commands (SVC-AU-1); 529 with crews.choose_differently (SVC-AU-2);
    // 530 with team_knowledge.open_review (SVC-TW-SY-6); 529 once it is retired (SVC-TW-SY-7);
    // 531 with team_knowledge.minutes_shared and share_minutes (SVC-TW-SY-9).
    // Eight more with `authoring` (SVC-AB-1, SVC-AB-2, SVC-AB-5); nine with
    // authoring.save_description (SVC-AB-7).
    // Ten with authoring.add_to_my_agents (SVC-AB-8).
    // Eleven with authoring.show_run_folder (SVC-AB-10).
    // 532 with app.open_link (OrdinDesktop.md DSK-OL-1); 540 with the LeanIX group (SVC-LX-1, SVC-LX-2);
    // 542 with knowledge.link_targets and knowledge.page_headings (SVC-KOB-1); 544 with
    // files.save_picture (SVC-RG-12) and files.create_document (SVC-ND-1); 546 with workspaces.functions and
    // workspaces.set_function (SVC-FN-1, SVC-FN-2).
    let builder = if cfg!(feature = "authoring") { 11 } else { 0 };
    // 51 with `register` (SVC-RG-1 to SVC-RG-3, SVC-RG-5, SVC-RG-8, SVC-RG-13, SVC-CI-1) and 24 with `team-workspace` (SVC-TS-1, SVC-RG-4).
    let register = if cfg!(feature = "register") { 51 } else { 0 };
    let team = if cfg!(feature = "team-workspace") {
        24
    } else {
        0
    };
    assert_eq!(CATALOGUE.len(), 546 + builder + register + team);
    let rows: Vec<_> = CATALOGUE.iter().filter(|m| m.module == "minutes").collect();
    assert_eq!(rows.len(), 20);
    for meta in &rows {
        assert_eq!(meta.scope, Scope::Local, "{}", meta.name);
    }
    for name in ["minutes.import", "minutes.export"] {
        assert_eq!(
            command(name).unwrap().budget,
            Budget::WaitsForPerson,
            "{name}"
        );
    }
    let interactive = CATALOGUE
        .iter()
        .filter(|m| m.budget == Budget::Interactive)
        .count();
    // 461 with files.move and files.show_in_folder (FileService.md FS-MV, OrdinDesktop.md DSK-SIF-1);
    // 463 with memory.merge_stance and memory.stances_not_alike (SVC-ST-1); 465 with files.run_changes
    // and runs.undo_changes (FileService.md FS-UR-8, OrdinHost.md OH-UR-3); 466 with
    // confluence.replace_token (SVC-CONF-TOKEN-2); 472 with the four folder commands (SVC-FO-1 to
    // SVC-FO-3); 473 with workspaces.file_link (SVC-LF-1); 478 with the five group commands
    // (SVC-GR-1 to SVC-GR-5); 485 with projects.set_language_server_path (SVC-CG-1); 486 with projects.for_place (SVC-CG-1); 492 with the four workflow-branch commands (SVC-CG-1); 494 with
    // projects.check_language_helper and projects.install_language_helper (SVC-LH-1); 495 with runs.steer (SVC-CG-2); 496 with projects.coding_task (SVC-CG-5).
    // 498 after ADR-136: three run commands added, keep_attempt removed (SVC-FBR-1, SVC-FBR-2).
    // 499 after team_knowledge.start_workspace (SVC-TW-ER-1).
    // 504 with the five team workspace sync commands (SVC-TW-SY-1); 505 with dashboards.newest_report
    // (SVC-TW-SY-5); 508 with the three principles commands (SVC-AU-1); 509 with
    // crews.choose_differently (SVC-AU-2); 510 with team_knowledge.open_review (SVC-TW-SY-6);
    // 509 once it is retired (SVC-TW-SY-7); 511 with team_knowledge.minutes_shared and share_minutes
    // (SVC-TW-SY-9).
    // authoring.save_description waits for the person (SVC-AB-7), so it is not interactive.
    // authoring.add_to_my_agents is interactive (SVC-AB-8).
    // authoring.show_run_folder is interactive (SVC-AB-10).
    // 512 with app.open_link (OrdinDesktop.md DSK-OL-1); 518 with the six interactive LeanIX rows
    // (SVC-LX-1); 520 with knowledge.link_targets and knowledge.page_headings (SVC-KOB-1).
    // 521 with files.create_document (SVC-ND-1).
    let interactive_builder = if cfg!(feature = "authoring") { 10 } else { 0 };
    // Every register row but the sixteen that wait for the person (SVC-RG-1, SVC-RG-5, SVC-RG-8, SVC-RG-13, SVC-CI-1); every team row but the eight `Transfer` ones (SVC-TS-1).
    let interactive_team = if cfg!(feature = "register") { 35 } else { 0 }
        + if cfg!(feature = "team-workspace") {
            16
        } else {
            0
        };
    assert_eq!(interactive, 523 + interactive_builder + interactive_team);
}

// spec: ordin-desktop/components/ServiceApi#SVC-MIN-3
#[cfg(not(feature = "minutes"))]
#[test]
fn edge_a_build_without_the_switch() {
    assert!(command("minutes.status").is_none());
    let schema = serde_json::to_string(&json_schemas()).unwrap();
    assert!(!schema.contains("\"minutes."));
    assert!(!schema.contains("MinutesStatus"));
    assert!(!PERSON_ONLY_COMMANDS
        .iter()
        .any(|n| n.starts_with("minutes.")));
}

// spec: ordin-desktop/components/ServiceApi#SVC-MIN-3
#[cfg(feature = "minutes")]
#[test]
fn the_schema_of_a_build_with_minutes_lists_the_group_and_its_types() {
    let schema = serde_json::to_string(&json_schemas()).unwrap();
    assert!(schema.contains("\"minutes.status\""));
    assert!(schema.contains("MinutesStatus"));
}

// spec: ordin-desktop/components/ServiceApi#SVC-MIN-2
#[cfg(feature = "minutes")]
#[test]
fn contract_only_the_person_records() {
    for name in [
        "minutes.record",
        "minutes.give_model_consent",
        "minutes.accept_notice",
        "minutes.save_obs_password",
        "minutes.remove",
        // SVC-MIN-2 amended 2026-11-21.
        "minutes.delete_recording",
        "minutes.remove_model",
    ] {
        assert!(PERSON_ONLY_COMMANDS.contains(&name), "{name}");
    }
}

// spec: ordin-desktop/components/ServiceApi#SVC-MIN-4
#[test]
fn the_obs_download_page_is_named() {
    let page: commands::WebPage = serde_json::from_str("\"obs_download\"").unwrap();
    assert_eq!(page, commands::WebPage::ObsDownload);
}
