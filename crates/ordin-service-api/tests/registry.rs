//! X4, and the catalogue's own invariants (Internal Logic 1; ADR-114 groups; PERSON_ONLY_COMMANDS).

use std::collections::BTreeSet;

use ordin_service_api::*;
use ordin_types::error_registry::{lookup, owns_prefix};

/// 452 rows (451, then setup.choose_harness, SVC-CHO-1), 453 with memory.thing rows, 455 with
/// memory.count_everything and memory.forget_everything (SVC-FE-1), 457 with workspaces.working_copy_item_at
/// and push.send_back (SVC-SB-1), 459 with files.move and files.show_in_folder (FileService.md FS-MV,
/// OrdinDesktop.md DSK-SIF-1); 479 with the twenty `minutes` rows (SVC-MIN-1, SVC-MIN-3).
// 491 with files.create_folder, files.rename, files.move_folder_to_bin,
// files.restore_folder_from_bin and app.pick_files (SVC-FO-1 to SVC-FO-3, DSK-FO-1).
// 492 with files.save_exports (DSK-EXA-1); 493 with workspaces.file_link (SVC-LF-1).
// 498 with the five group commands (SVC-GR-1 to SVC-GR-5).
// +3 −1 after ADR-136 (SVC-FBR-1, SVC-FBR-2).
// +1 after team_knowledge.start_workspace (SVC-TW-ER-1).
// +5 after the five team workspace sync commands (SVC-TW-SY-1).
// +1 after dashboards.newest_report (SVC-TW-SY-5).
// +3 after the principles commands (SVC-AU-1).
// +1 after crews.choose_differently (SVC-AU-2).
// +1 after team_knowledge.open_review (SVC-TW-SY-6), -1 when it was retired (SVC-TW-SY-7).
// Two more with team_knowledge.minutes_shared and share_minutes (SVC-TW-SY-9).
// Eight more with `authoring` (the six builder rows, ordin.return_to_ordin and ordin.held_conversation,
// SVC-AB-1, SVC-AB-2, SVC-AB-5).
// Nine with `authoring`: eight (SVC-AB-1, SVC-AB-2, SVC-AB-5) and authoring.save_description (SVC-AB-7).
// Ten with authoring.add_to_my_agents (SVC-AB-8); eleven with authoring.show_run_folder (SVC-AB-10).
// +1 after app.open_link (OrdinDesktop.md DSK-OL-1).
// +8 with the LeanIX group (SVC-LX-1, SVC-LX-2).
// +2 with knowledge.link_targets and knowledge.page_headings (SVC-KOB-1).
const ROWS: usize = (if cfg!(feature = "minutes") { 546 } else { 526 })
    + if cfg!(feature = "authoring") { 11 } else { 0 }
    // The register rows (SVC-RG-1), the eight of SVC-RG-13 and the five of SVC-CI-1 among them, and the remote team modules' rows (SVC-TS-1).
    + if cfg!(feature = "register") { 51 } else { 0 }
    + if cfg!(feature = "team-workspace") { 24 } else { 0 };

#[test]
fn every_code_is_registered_under_this_crate() {
    for code in ALL_CODES {
        assert!(lookup(code).is_some(), "{code} registered");
        let prefix = code.split('_').next().unwrap();
        assert!(
            owns_prefix("ordin-service-api", prefix),
            "{prefix} owned by ordin-service-api"
        );
    }
}

#[test]
fn catalogue_rows_are_derived_mechanically() {
    assert_eq!(CATALOGUE.len(), ROWS);
    let mut names = BTreeSet::new();
    for meta in CATALOGUE {
        assert!(names.insert(meta.name), "{} once", meta.name);
        let (module, verb) = meta.name.split_once('.').unwrap();
        assert_eq!((module, verb), (meta.module, meta.verb));
        for part in [module, verb] {
            assert!(
                (1..=31).contains(&part.len())
                    && part.starts_with(|c: char| c.is_ascii_lowercase())
            );
            assert!(part
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'));
        }
        assert_eq!(meta.ipc_name, meta.name.replace('.', "_"));
        assert_eq!(meta.rest_path, format!("/v1/{module}/{verb}"));
        assert_eq!(meta.since, ServiceApiVersion::CURRENT);
        assert!(std::ptr::eq(command(meta.name).unwrap(), meta));
    }
}

#[test]
fn budgets_follow_the_notes() {
    for name in [
        "search.query",
        "files.search",
        "catalogue.search",
        "catalogue.facets",
    ] {
        assert_eq!(command(name).unwrap().budget, Budget::Search, "{name}");
    }
    assert_eq!(command("files.download").unwrap().budget, Budget::Transfer);
    for name in [
        "setup.run_guided",
        "setup.sign_in_harness",
        "identity.sign_in_wait",
        // SVC-R1-8: the commands that open the operating system's own dialog.
        "app.pick_folder",
        "files.save_export",
        "files.save_exports",
        // spec: ordin-desktop/components/ServiceApi#SVC-RG-12
        "files.save_picture",
        "identity.import_client_certificate",
        // SVC-R1-10: the two other commands that open the save dialog.
        "files.save_copy",
        "diagnostics.support_export",
        // SVC-DBX-1: a dashboard saved, or added to a presentation the person picks.
        "dashboards.export",
        "dashboards.add_to_presentation",
        // SVC-KEX-1: a knowledge page saved as a PDF or Word document.
        "knowledge.export",
        // SVC-LX-2: the LeanIX sign-in window waits up to 10 minutes for the person.
        "leanix.connect",
        "leanix.sign_in_again",
    ] {
        assert_eq!(
            command(name).unwrap().budget,
            Budget::WaitsForPerson,
            "{name}"
        );
    }
    #[cfg(feature = "register")]
    for (name, budget) in [
        // spec: ordin-desktop/components/ServiceApi#SVC-RG-5
        ("register.export", Budget::WaitsForPerson),
        ("register.read_import", Budget::WaitsForPerson),
        ("register.apply_import", Budget::WaitsForPerson),
        ("register.delete_many", Budget::WaitsForPerson),
        ("register.save_pdf", Budget::WaitsForPerson),
        ("register.count_deletion", Budget::Interactive),
        ("register.field_use", Budget::Interactive),
        ("register.remove_field", Budget::Interactive),
        // spec: ordin-desktop/components/ServiceApi#SVC-RG-8
        ("register.delete_register", Budget::WaitsForPerson),
        ("register.copy", Budget::Interactive),
        // spec: ordin-desktop/components/ServiceApi#SVC-CI-1
        ("register.leanix_choices", Budget::Interactive),
        ("register.leanix_read", Budget::WaitsForPerson),
        ("register.leanix_progress", Budget::Interactive),
        ("register.leanix_stop", Budget::Interactive),
        ("register.leanix_apply", Budget::WaitsForPerson),
    ] {
        assert_eq!(command(name).unwrap().budget, budget, "{name}");
    }
    let others = CATALOGUE
        .iter()
        .filter(|m| m.budget == Budget::Interactive)
        .count();
    // 422 after SVC-R1-10 moved two rows and SVC-LOG-1 added diagnostics.clear_logs; 423 with
    // app.open_web_page (SVC-WEB-1); 426 with identity.save_github_token (SVC-GH-PAT-1); 427 with agents.installed_file (SM-NS-11); 429 with
    // app.agent_settings and app.change_agent_setting (SVC-AGM-1); 433 with the four SSH key commands
    // (SVC-SSH-1); 435 with confluence.connect_token and confluence.connect_with_jira (SVC-CONF-TOKEN-1).
    // 453 with the eighteen interactive minutes rows (SVC-MIN-1). One more with setup.choose_harness
    // (SVC-CHO-1), and two with app.install_place and app.move_to_applications (SVC-MOVE-1). One fewer
    // without ordin.prepare_start_fresh (SVC-NKP-1). Two more with memory.count_everything and
    // memory.forget_everything (SVC-FE-1). Two more with workspaces.working_copy_item_at and push.send_back
    // (SVC-SB-1). Two more with files.move and files.show_in_folder (FileService.md FS-MV, OrdinDesktop.md
    // DSK-SIF-1).
    // Two more with memory.merge_stance and memory.stances_not_alike (SVC-ST-1).
    // Two more with files.run_changes and runs.undo_changes (FileService.md FS-UR-8, OrdinHost.md OH-UR-3).
    // One more with confluence.replace_token (SVC-CONF-TOKEN-2).
    // Four more with files.create_folder, files.rename, files.move_folder_to_bin and
    // files.restore_folder_from_bin (SVC-FO-1 to SVC-FO-3). One more with workspaces.file_link
    // (SVC-LF-1). Five more with the group commands (SVC-GR-1 to SVC-GR-5). Six more with the clone
    // commands (SVC-CL-7 of the clone amendment). One more with projects.set_language_server_path
    // (SVC-CG-1). Four more with the workflow-branch commands (SVC-CG-1). Two more with
    // projects.check_language_helper and projects.install_language_helper (SVC-LH-1). One more
    // with runs.steer (SVC-CG-2). One more with projects.coding_task (SVC-CG-5). One more with
    // team_knowledge.start_workspace (SVC-TW-ER-1).
    // Five more with the team workspace sync commands (SVC-TW-SY-1).
    // One more with dashboards.newest_report (SVC-TW-SY-5).
    // Three more with the principles commands (SVC-AU-1). One more with crews.choose_differently
    // (SVC-AU-2). team_knowledge.open_review came (SVC-TW-SY-6) and went (SVC-TW-SY-7). Two more
    // with team_knowledge.minutes_shared and share_minutes (SVC-TW-SY-9).
    // Eight more with the agent builder's rows (SVC-AB-1, SVC-AB-2, SVC-AB-5); nine with
    // authoring.add_to_my_agents (SVC-AB-8); ten with authoring.show_run_folder (SVC-AB-10).
    // One more with app.open_link (OrdinDesktop.md DSK-OL-1).
    // Six more with the LeanIX rows that do not wait for the person (SVC-LX-1).
    // One more with files.create_document (SVC-ND-1).
    // Two more with knowledge.link_targets and knowledge.page_headings (SVC-KOB-1).
    // Two more with workspaces.functions and workspaces.set_function (SVC-FN-1, SVC-FN-2).
    assert_eq!(
        others,
        (if cfg!(feature = "minutes") { 523 } else { 505 })
            + if cfg!(feature = "authoring") { 10 } else { 0 }
            // Every register row (SVC-RG-1); every team row but the eight `Transfer` ones (SVC-TS-1).
            + if cfg!(feature = "register") { 35 } else { 0 }
            + if cfg!(feature = "team-workspace") { 16 } else { 0 }
    );
}

#[test]
fn groups_by_build_switch_cover_the_catalogue() {
    let modules: BTreeSet<&str> = CATALOGUE.iter().map(|m| m.module).collect();
    let mut table: Vec<&str> = ALWAYS_ANSWERED_GROUPS.to_vec();
    table.extend(GROUPS_BY_SWITCH.iter().map(|(_, group)| *group));
    assert_eq!(ALWAYS_ANSWERED_GROUPS.len(), 39);
    // 12 with `leanix` (SVC-LX-1) and register (SVC-RG-1); 16 with team, team_sync, team_memory and
    // register_shared (SVC-TS-1).
    assert_eq!(GROUPS_BY_SWITCH.len(), 16);
    let mut table: BTreeSet<&str> = table.into_iter().collect();
    // 55 names; a build without `minutes`, `register` or `team-workspace` has no row of its groups. The
    // `leanix` rows are in every build's catalogue.
    assert_eq!(table.len(), 55);
    if !cfg!(feature = "minutes") {
        table.remove("minutes");
    }
    if !cfg!(feature = "register") {
        table.remove("register");
    }
    if !cfg!(feature = "team-workspace") {
        for group in ["team", "team_sync", "team_memory", "register_shared"] {
            table.remove(group);
        }
    }
    assert_eq!(table, modules);
}

#[test]
fn person_only_commands_are_catalogue_commands() {
    // 26 with diagnostics.clear_logs (SVC-LOG-1); 27 with app.open_web_page (SVC-WEB-1); 30 with
    // app.create_ssh_key and app.choose_ssh_key (SVC-SSH-1); 32 with confluence.connect_token and
    // confluence.connect_with_jira (SVC-CONF-TOKEN-1).
    // 37 with the five minutes commands (SVC-MIN-2); 39 with minutes.delete_recording and
    // minutes.remove_model (SVC-MIN-2 amended 2026-11-21). One more with setup.choose_harness
    // (SVC-CHO-1), and one more with app.move_to_applications (SVC-MOVE-1). Two more with
    // memory.merge_stance and memory.stances_not_alike (SVC-ST-1). One more with confluence.replace_token
    // (SVC-CONF-TOKEN-2). One more with workspaces.file_link (SVC-LF-3). Four more with the group
    // commands that change groups (SVC-GR-7). One more with workspaces.set_workflow_commit (SVC-CG-4). Three more with projects.bring_in_branch,
    // projects.push_branch and projects.remove_branch (SVC-CG-4). One more with
    // projects.install_language_helper (SVC-LH-1). One more with runs.steer (SVC-CG-4). One more
    // with team_knowledge.start_workspace (SVC-TW-ER-1).
    assert_eq!(
        PERSON_ONLY_COMMANDS.len(),
        // Three more with resume_sync, keep_in_step and copy_folder (SVC-TW-SY-3).
        // Two more with workspaces.set_principles and workspaces.set_autonomy (SVC-AU-PO-1).
        // team_knowledge.open_review came (SVC-TW-SY-6) and went (SVC-TW-SY-7).
        // One more with team_knowledge.share_minutes (SVC-TW-SY-9).
        // Three more with ordin.return_to_ordin, authoring.waive and authoring.accept_proposal
        // (SVC-AB-2, AB-18, AB-20); four with authoring.add_to_my_agents (SVC-AB-8).
        // One more with app.open_link (OrdinDesktop.md DSK-OL-1).
        // Five more with the LeanIX commands only the person sends (SVC-LX-3).
        // One more with workspaces.set_function (SVC-FN-2).
        (if cfg!(feature = "minutes") { 69 } else { 62 })
            + if cfg!(feature = "authoring") { 4 } else { 0 }
            // The eight commands of a register shared through a repository (SVC-RG-13) and the
            // five of the import from LeanIX (SVC-CI-1).
            + if cfg!(feature = "register") { 13 } else { 0 }
            // team.move and team.open_from_server (ScreensModule.md SM-TSV-2, SM-TSV-3).
            + if cfg!(feature = "team-workspace") { 2 } else { 0 }
    );
    for name in PERSON_ONLY_COMMANDS {
        let meta = command(name).unwrap_or_else(|| panic!("{name} in the catalogue"));
        // These read with the person's own sign-in.
        // spec: ordin-desktop/components/ServiceApi#SVC-RG-13
        let reads = [
            "register.look_at_folder",
            "register.check_shared",
            "register.left_out",
            // spec: ordin-desktop/components/ServiceApi#SVC-CI-1
            "register.leanix_choices",
            "register.leanix_progress",
        ];
        let effect = match reads.contains(name) {
            true => Effect::Read,
            false => Effect::Change,
        };
        assert_eq!(meta.effect, effect, "{name}");
    }
}

#[test]
fn schema_lists_every_command_and_event() {
    let schema = json_schemas();
    assert_eq!(schema["x-ordin-commands"].as_array().unwrap().len(), ROWS);
    // 22, and `ordin_turn_changed` (SVC-WK-1); 25 with `place_changed` (SVC-FO-7); 26 with
    // `conversation_held_changed` (SVC-AB-3); 27 with `memory_alert` (SVC-MW-1); 28 with
    // `team_revision` (SC-TS-3).
    assert_eq!(schema["x-ordin-events"].as_array().unwrap().len(), 28);
    for name in [
        "Block",
        "ServiceEvent",
        "PairRequest",
        "PairReply",
        "ServiceError",
    ] {
        assert!(schema["$defs"].get(name).is_some(), "{name}");
    }
}

/// The window keeps its own list of the commands it never times out (`WAITS_FOR_PERSON` in
/// `apps/desktop/ui/src/lib/backend/backend.ts`); it must name exactly the `WaitsForPerson` rows, or the
/// window gives up on a dialog the backend still waits for (plan 04: the folder picker, SVC-R1-8).
// spec: ordin-desktop/components/ServiceApi#SVC-R1-8
#[test]
fn the_window_never_times_out_exactly_the_commands_that_wait_for_the_person() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/desktop/ui/src/lib/backend/backend.ts"
    );
    let text = std::fs::read_to_string(file).expect("backend.ts");
    let start = text.find("WAITS_FOR_PERSON").expect("WAITS_FOR_PERSON");
    let list = &text[start..start + text[start..].find("]);").expect("end of the list")];
    // The window names the two `minutes` rows in every build; only a build with the switch has them.
    let mut window: Vec<&str> = list
        .split('\'')
        .skip(1)
        .step_by(2)
        .filter(|name| cfg!(feature = "minutes") || !name.starts_with("minutes."))
        // SVC-AB-7: authoring.save_description is answered only by a build with `authoring`.
        .filter(|name| cfg!(feature = "authoring") || *name != "authoring.save_description")
        // SVC-RG-5: the register's rows only in a build with `register`.
        .filter(|name| cfg!(feature = "register") || !name.starts_with("register."))
        // SVC-RG-13: a team's register is accepted only in such a build too.
        .filter(|name| cfg!(feature = "register") || *name != "team_knowledge.accept_register")
        .collect();
    window.sort_unstable();
    let mut rows: Vec<&str> = CATALOGUE
        .iter()
        .filter(|m| m.budget == Budget::WaitsForPerson)
        .map(|m| m.name)
        .collect();
    rows.sort_unstable();
    assert_eq!(window, rows);
}

// ServiceApi.md SVC-FO-1 to SVC-FO-3 and OrdinDesktop.md DSK-FO-1: the five new rows.
// spec: ordin-desktop/components/ServiceApi#SVC-FO-3
#[test]
fn folder_commands_are_local_changes_and_pick_files_reads() {
    for name in [
        "files.create_folder",
        // spec: ordin-desktop/components/ServiceApi#SVC-ND-1
        "files.create_document",
        "files.rename",
        "files.move_folder_to_bin",
        "files.restore_folder_from_bin",
    ] {
        let meta = command(name).unwrap_or_else(|| panic!("{name} in the catalogue"));
        assert_eq!(meta.scope, Scope::Local, "{name}");
        assert_eq!(meta.effect, Effect::Change, "{name}");
    }
    let pick = command("app.pick_files").expect("app.pick_files");
    assert_eq!(pick.scope, Scope::Local);
    assert_eq!(pick.effect, Effect::Read);
}

// ServiceApi.md SVC-LF-1 and SVC-LF-3: workspaces.file_link is a local change only a person sends.
// spec: ordin-desktop/components/ServiceApi#SVC-LF-1
// spec: ordin-desktop/components/ServiceApi#SVC-LF-3
#[test]
fn file_link_is_a_local_change_only_a_person_sends() {
    let meta = command("workspaces.file_link").expect("workspaces.file_link");
    assert_eq!(meta.scope, Scope::Local);
    assert_eq!(meta.effect, Effect::Change);
    assert!(PERSON_ONLY_COMMANDS.contains(&"workspaces.file_link"));
}

// ServiceApi.md SVC-GR-1 to SVC-GR-5 and SVC-GR-7 (scenario "Catalogue"): the five group commands
// are local; the four changes are person-only and the read workspaces.groups is not.
// spec: ordin-desktop/components/ServiceApi#SVC-GR-1
// spec: ordin-desktop/components/ServiceApi#SVC-GR-2
// spec: ordin-desktop/components/ServiceApi#SVC-GR-3
// spec: ordin-desktop/components/ServiceApi#SVC-GR-4
// spec: ordin-desktop/components/ServiceApi#SVC-GR-5
// spec: ordin-desktop/components/ServiceApi#SVC-GR-7
#[test]
fn group_commands_are_local_and_only_a_person_sends_them() {
    for (name, effect) in [
        ("workspaces.create_group", Effect::Change),
        ("workspaces.groups", Effect::Read),
        ("workspaces.rename_group", Effect::Change),
        ("workspaces.bin_group", Effect::Change),
        ("workspaces.restore_group", Effect::Change),
    ] {
        let meta = command(name).unwrap_or_else(|| panic!("{name} in the catalogue"));
        assert_eq!(meta.scope, Scope::Local, "{name}");
        assert_eq!(meta.effect, effect, "{name}");
        assert_eq!(
            PERSON_ONLY_COMMANDS.contains(&name),
            effect == Effect::Change,
            "{name} person-only only when it changes groups"
        );
    }
}
