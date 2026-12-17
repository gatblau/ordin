//! Section D, steps 10 and 12: the cross-checks between the parts of one repository (port of
//! `CrossCheck`) and the ingest rules (port of the sync worker's steps). Pure: the union only.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use ordin_agent_model::{
    compare_versions, is_part_identifier, overlay_order, relation_kind, ConversationStyle,
    FixedPackEntry, PartKind, PartStatus, VocabularyAxis, VocabularySet,
};

use crate::body::strings;
use crate::context::Item;
use crate::finding::part_failure;
use crate::model::{Finding, Fix};

fn change(field: &str) -> Vec<Fix> {
    vec![Fix::ChangeItYourself {
        field: field.to_owned(),
    }]
}

fn fail(item: &Item, code: &str, field: &str, detail: String) -> Finding {
    part_failure(code, item.id(), item.name(), change(field), detail)
}

fn find<'a>(union: &'a [Item], kind: PartKind, id: &str) -> Option<&'a Item> {
    union.iter().find(|i| i.kind == kind && i.id() == id)
}

/// True when `version` satisfies `range`: empty = any, `^x.y.z` = same major and at least x.y.z,
/// otherwise the exact version.
pub(crate) fn admits(range: &str, version: &str) -> bool {
    if range.is_empty() {
        return true;
    }
    match range.strip_prefix('^') {
        Some(floor) => {
            let major = |v: &str| v.split('.').next().map(str::to_owned);
            major(floor) == major(version)
                && compare_versions(version, floor).is_ok_and(|o| o != Ordering::Less)
        }
        None => range == version,
    }
}

/// True when a part that may name the agents it applies to admits `workspace`.
fn applies_to_workspace(part: &Item, workspace: &Item) -> bool {
    match part.manifest.applies_to() {
        Ok(pins) if !pins.is_empty() => pins.iter().any(|pin| {
            pin.id == workspace.id() && admits(&pin.range, &workspace.manifest.metadata.version)
        }),
        _ => true,
    }
}

/// Control loops: a loop's modes stay inside the agent's allowed operating modes.
fn control_loops(union: &[Item], out: &mut Vec<Finding>) {
    for workspace in union
        .iter()
        .filter(|i| i.kind == PartKind::WorkspaceProfile)
    {
        let allowed = workspace.manifest.allowed_operating_modes();
        if allowed.is_empty() {
            continue;
        }
        for loop_id in strings(&workspace.manifest, "controlLoop") {
            let Some(control) = find(union, PartKind::ControlLoop, &loop_id) else {
                continue;
            };
            let Ok(Some(spec)) = control.manifest.control_loop() else {
                continue;
            };
            for mode in spec.modes.iter().filter(|m| !allowed.contains(m)) {
                out.push(fail(
                    workspace,
                    "sync_control_loop_mode_escape",
                    "allowedOperatingModes",
                    format!(
                        "control loop {loop_id} enters mode {mode}, which {} does not allow",
                        workspace.id()
                    ),
                ));
            }
        }
    }
}

/// appliesTo: each pin names a WorkspaceProfile of the repository at a version its range admits.
fn applies_to(union: &[Item], out: &mut Vec<Finding>) {
    for item in union {
        let pins = match item.manifest.applies_to() {
            Ok(pins) => pins,
            Err(error) => {
                out.push(fail(
                    item,
                    "sync_applies_to_malformed",
                    "appliesTo",
                    format!("appliesTo is malformed ({})", error.code()),
                ));
                continue;
            }
        };
        for pin in pins {
            let workspaces: Vec<&Item> = union
                .iter()
                .filter(|i| i.kind == PartKind::WorkspaceProfile && i.id() == pin.id)
                .collect();
            if workspaces.is_empty() {
                out.push(fail(
                    item,
                    "sync_applies_to_unbound",
                    "appliesTo",
                    format!("appliesTo names {}, which is not an agent here", pin.id),
                ));
            } else if !workspaces
                .iter()
                .any(|w| admits(&pin.range, &w.manifest.metadata.version))
            {
                out.push(fail(
                    item,
                    "sync_applies_to_unsatisfiable",
                    "appliesTo",
                    format!("no version of {} satisfies {:?}", pin.id, pin.range),
                ));
            }
        }
    }
}

/// The packs an agent offers by identifier: selectable, fixed and named by a required rule.
pub(crate) fn offered_pack_ids(workspace: &Item) -> Vec<String> {
    let manifest = &workspace.manifest;
    let mut ids: Vec<String> = manifest
        .selectable_practice_packs()
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.id)
        .collect();
    for entry in manifest.fixed_practice_packs().unwrap_or_default() {
        if let FixedPackEntry::Pack(id) = entry {
            ids.push(id);
        }
    }
    for rule in manifest.required_practice_packs().unwrap_or_default() {
        ids.extend(rule.ids);
    }
    ids
}

/// Profile pack offers: every offered pack admits the agent.
fn pack_offers(union: &[Item], out: &mut Vec<Finding>) {
    for workspace in union
        .iter()
        .filter(|i| i.kind == PartKind::WorkspaceProfile)
    {
        for id in offered_pack_ids(workspace) {
            if let Some(pack) = find(union, PartKind::PracticePack, &id) {
                if !applies_to_workspace(pack, workspace) {
                    out.push(fail(
                        workspace,
                        "sync_pack_not_applicable",
                        "selectablePracticePacks",
                        format!("practice pack {id} does not apply to {}", workspace.id()),
                    ));
                }
            }
        }
    }
}

/// The overlays an agent offers on each axis: (axis, available identifiers, default).
pub(crate) fn overlay_offers(workspace: &Item) -> Vec<(PartKind, Vec<String>, Option<String>)> {
    overlay_order()
        .iter()
        .filter_map(|axis| {
            workspace
                .manifest
                .overlay_offer(*axis)
                .ok()
                .flatten()
                .map(|offer| (*axis, offer.available, offer.default))
        })
        .collect()
}

/// Profile overlay offers: the default is offered, and every offered overlay admits the agent.
fn overlay_offer_checks(union: &[Item], out: &mut Vec<Finding>) {
    for workspace in union
        .iter()
        .filter(|i| i.kind == PartKind::WorkspaceProfile)
    {
        for (axis, available, default) in overlay_offers(workspace) {
            if let Some(default) = default.filter(|d| !available.contains(d)) {
                out.push(fail(
                    workspace,
                    "sync_overlay_not_applicable",
                    "governanceMetadata",
                    format!("the default overlay {default} is not among those offered"),
                ));
            }
            for id in &available {
                if let Some(overlay) = find(union, axis, id) {
                    if !applies_to_workspace(overlay, workspace) {
                        out.push(fail(
                            workspace,
                            "sync_overlay_not_applicable",
                            "governanceMetadata",
                            format!("overlay {id} does not apply to {}", workspace.id()),
                        ));
                    }
                }
            }
        }
    }
}

/// True when the Evaluation `id` is a member of the set the publish gate `gate` names: the gate
/// itself, or an identifier under it with the separator of the gate's spelling (`:` for the URN
/// spelling, `/` for the `@` spelling). A shared prefix without the separator is not membership.
fn in_gate_set(gate: &str, id: &str) -> bool {
    let separator = if gate.starts_with('@') { '/' } else { ':' };
    id == gate
        || id
            .strip_prefix(gate)
            .is_some_and(|rest| rest.starts_with(separator))
}

/// Publish gate present: a gate naming a part names a set of evaluations, and the set has at least
/// one Evaluation of the repository in it.
///
/// `repository_evaluations` holds, by the workspace's id, the Evaluation identifiers of the
/// repository the workspace was read from (Checker.md CHK-PG-1): the checks of one agent see only
/// its closure, which never holds the evaluations a publish gate names.
// spec: ordin-desktop/components/Checker#sync_publish_gate_missing
// spec: ordin-desktop/components/Checker#CHK-PG-1
fn publish_gate(
    union: &[Item],
    repository_evaluations: &BTreeMap<String, Vec<String>>,
    out: &mut Vec<Finding>,
) {
    for workspace in union
        .iter()
        .filter(|i| i.kind == PartKind::WorkspaceProfile)
    {
        if let Some(gate) = workspace.manifest.publish_gate() {
            let gate = gate.trim();
            let held = repository_evaluations
                .get(workspace.id())
                .is_some_and(|ids| ids.iter().any(|id| in_gate_set(gate, id)));
            if is_part_identifier(gate)
                && !held
                && !union
                    .iter()
                    .any(|i| i.kind == PartKind::Evaluation && in_gate_set(gate, i.id()))
            {
                out.push(fail(
                    workspace,
                    "sync_publish_gate_missing",
                    "governanceMetadata.publishGate",
                    format!("the publish gate {gate} names no evaluation here"),
                ));
            }
        }
    }
}

/// Crew references and crew (CrewProfile parts are read and checked, never offered).
// `sync_crew_empty` (a crew with no `members`), `sync_crew_member_unresolved` (a member that is not an
// agent of the repository), `sync_crew_member_direct` (a member that holds the conversation directly,
// CHK-DC-1) and `sync_crew_loop_override_invalid` (a crew `controlLoop` that is not a
// control loop of the repository).
fn crews(union: &[Item], out: &mut Vec<Finding>) {
    for crew in union.iter().filter(|i| i.kind == PartKind::CrewProfile) {
        let members = strings(&crew.manifest, "members");
        if members.is_empty() {
            out.push(fail(
                crew,
                "sync_crew_empty",
                "members",
                "the crew has no members".to_owned(),
            ));
        }
        for member in members {
            match find(union, PartKind::WorkspaceProfile, &member) {
                None => out.push(fail(
                    crew,
                    "sync_crew_member_unresolved",
                    "members",
                    format!("crew member {member} is not an agent here"),
                )),
                // spec: ordin-desktop/components/Checker#CHK-DC-1
                Some(agent)
                    if agent
                        .manifest
                        .workspace_profile()
                        .is_ok_and(|p| p.conversation == ConversationStyle::Direct) =>
                {
                    out.push(fail(
                        crew,
                        "sync_crew_member_direct",
                        "members",
                        "This agent talks to the person directly, so it can't be a crew member. \
                         Remove it from the crew or remove its direct conversation."
                            .to_owned(),
                    ))
                }
                Some(_) => {}
            }
        }
        for loop_id in strings(&crew.manifest, "controlLoop") {
            if find(union, PartKind::ControlLoop, &loop_id).is_none() {
                out.push(fail(
                    crew,
                    "sync_crew_loop_override_invalid",
                    "controlLoop",
                    format!("the crew's control loop {loop_id} is not a control loop here"),
                ));
            }
        }
    }
}

/// The resolved sub-agent identifiers a WorkspaceProfile names; empty when its keys do not read.
fn sub_agent_ids(union: &[Item], id: &str) -> Vec<String> {
    find(union, PartKind::WorkspaceProfile, id)
        .and_then(|agent| agent.manifest.workspace_profile().ok())
        .map(|profile| profile.sub_agents.into_iter().map(|s| s.id).collect())
        .unwrap_or_default()
}

/// The most levels below an agent its sub-agents may go (CHK-SA-1).
const SUB_AGENT_MAX_DEPTH: usize = 3;

/// Walks the sub-agents below `path`'s last agent, recording the deepest level reached (up to one
/// past the limit) and the first path that returns to `path[0]`.
fn walk_sub_agents(
    union: &[Item],
    path: &mut Vec<String>,
    deepest: &mut usize,
    cycle: &mut Option<Vec<String>>,
) {
    let level = path.len() - 1;
    *deepest = (*deepest).max(level);
    if level > SUB_AGENT_MAX_DEPTH || cycle.is_some() {
        return;
    }
    let Some(last) = path.last().cloned() else {
        return;
    };
    for next in sub_agent_ids(union, &last) {
        if next == path[0] {
            if cycle.is_none() {
                *cycle = Some(path.clone());
            }
            continue;
        }
        if path.contains(&next) || find(union, PartKind::WorkspaceProfile, &next).is_none() {
            continue;
        }
        path.push(next);
        walk_sub_agents(union, path, deepest, cycle);
        path.pop();
    }
}

/// Sub-agents: each one an agent of the same repository, none holding the conversation directly,
/// no loop, at most three levels deep (CHK-SA-1).
// spec: ordin-desktop/components/Checker#CHK-SA-1
fn sub_agents(union: &[Item], out: &mut Vec<Finding>) {
    for agent in union
        .iter()
        .filter(|i| i.kind == PartKind::WorkspaceProfile)
    {
        let Ok(profile) = agent.manifest.workspace_profile() else {
            continue;
        };
        if profile.sub_agents.is_empty() {
            continue;
        }
        for sub in &profile.sub_agents {
            match find(union, PartKind::WorkspaceProfile, &sub.id) {
                None => out.push(fail(
                    agent,
                    "sync_sub_agent_unresolved",
                    "subAgents",
                    format!(
                        "This agent names a sub-agent that is not in this library: {}.",
                        sub.id
                    ),
                )),
                Some(found)
                    if found
                        .manifest
                        .workspace_profile()
                        .is_ok_and(|p| p.conversation == ConversationStyle::Direct) =>
                {
                    out.push(fail(
                        agent,
                        "sync_sub_agent_direct",
                        "subAgents",
                        "A sub-agent can't hold the conversation; only the agent the person talks \
                         to can."
                            .to_owned(),
                    ))
                }
                Some(_) => {}
            }
        }
        let mut path = vec![agent.id().to_owned()];
        let mut deepest = 0;
        let mut cycle = None;
        walk_sub_agents(union, &mut path, &mut deepest, &mut cycle);
        if let Some(ids) = cycle {
            out.push(fail(
                agent,
                "sync_sub_agent_loop",
                "subAgents",
                format!(
                    "These agents name each other as sub-agents: {}.",
                    ids.join(", ")
                ),
            ));
        } else if deepest > SUB_AGENT_MAX_DEPTH {
            out.push(fail(
                agent,
                "sync_sub_agent_too_deep",
                "subAgents",
                "Sub-agents go more than three levels below this agent.".to_owned(),
            ));
        }
    }
}

/// Memory: one memory per agent.
fn memory(union: &[Item], out: &mut Vec<Finding>) {
    for workspace in union
        .iter()
        .filter(|i| i.kind == PartKind::WorkspaceProfile)
    {
        let memories = strings(&workspace.manifest, "memory");
        if memories.len() > 1 {
            out.push(fail(
                workspace,
                "memory_cardinality",
                "memory",
                format!("the agent names {} memories; at most one", memories.len()),
            ));
        }
    }
}

/// Step 10 over one tree.
pub(crate) fn cross_checks(
    union: &[Item],
    repository_evaluations: &BTreeMap<String, Vec<String>>,
) -> Vec<Finding> {
    let mut out = Vec::new();
    control_loops(union, &mut out);
    applies_to(union, &mut out);
    pack_offers(union, &mut out);
    overlay_offer_checks(union, &mut out);
    publish_gate(union, repository_evaluations, &mut out);
    crews(union, &mut out);
    sub_agents(union, &mut out);
    memory(union, &mut out);
    out
}

/// Step 12: the ingest rules.
// The Guideline's target kind is read from the body key `targetKind`.
pub(crate) fn ingest_rules(union: &[Item], vocabulary: &VocabularySet) -> Vec<Finding> {
    let mut out = Vec::new();
    for item in union {
        if let Some(target) = &item.manifest.metadata.supersedes {
            if !union.iter().any(|i| i.id() == target) {
                out.push(fail(
                    item,
                    "sync_unknown_supersedes_target",
                    "metadata.supersedes",
                    format!("metadata.supersedes names {target}, which is not a part here"),
                ));
            }
        }
    }
    let mut guidelines: BTreeMap<String, Vec<&Item>> = BTreeMap::new();
    for item in union.iter().filter(|i| i.kind == PartKind::Guideline) {
        for target in strings(&item.manifest, "targetKind") {
            guidelines.entry(target).or_default().push(item);
        }
    }
    for (target, items) in guidelines {
        for item in items.iter().skip(1) {
            out.push(fail(
                item,
                "sync_duplicate_guideline_target_kind",
                "targetKind",
                format!("a second guideline for the kind {target}"),
            ));
        }
    }
    // Stage one already checks the descriptive metadata of WorkspaceProfiles and PracticePacks.
    for item in union
        .iter()
        .filter(|i| !matches!(i.kind, PartKind::WorkspaceProfile | PartKind::PracticePack))
    {
        let metadata = &item.manifest.metadata;
        let mut cited: Vec<(VocabularyAxis, &str)> = Vec::new();
        if !metadata.category.is_empty() {
            cited.push((VocabularyAxis::Category, &metadata.category));
        }
        if !metadata.class.is_empty() {
            cited.push((VocabularyAxis::PackClass, &metadata.class));
        }
        cited.extend(
            metadata
                .audience
                .roles
                .iter()
                .map(|r| (VocabularyAxis::AudienceRole, r.as_str())),
        );
        for (axis, code) in cited {
            if !vocabulary.has(axis, code) {
                out.push(fail(
                    item,
                    "sync_unknown_vocabulary_term",
                    "metadata",
                    format!("the part cites {code:?}, which is not in the vocabulary"),
                ));
            }
        }
    }
    out
}

/// The read's reference rule over a written tree (CatalogueService.md §D7, CAT-MY-6): a reference
/// resolves to a part of the same tree only when the referring part is a draft or the referred part
/// is not. A part that is not a draft naming only draft parts here is withheld by the read with
/// BROKEN_BORROWED_REFERENCE. Run only by `Checker::check_as_ingested`: an authoring draft's union
/// mixes its draft parts with the repository's approved ones by design.
// spec: ordin-desktop/components/CatalogueService#CAT-MY-6
pub(crate) fn tree_reference_rule(union: &[Item]) -> Vec<Finding> {
    let mut out = Vec::new();
    let is_draft = |i: &Item| i.manifest.status_or_default().ok() == Some(PartStatus::Draft);
    for item in union.iter().filter(|i| !is_draft(i)) {
        for reference in item.manifest.references() {
            let kind = relation_kind(&reference.relation);
            let pool: Vec<&Item> = union
                .iter()
                .filter(|i| i.id() == reference.id && kind.map_or(true, |k| i.kind == k))
                .collect();
            if !pool.is_empty() && pool.iter().all(|i| is_draft(i)) {
                out.push(fail(
                    item,
                    "sync_reference_to_draft",
                    &reference.relation,
                    format!(
                        "it names {}, which is a draft here, and a part that is not a draft cannot use a draft",
                        reference.id
                    ),
                ));
            }
        }
    }
    out
}

/// The key a finding is compared on for "new findings only" (step 10).
pub(crate) fn finding_key(f: &Finding) -> (String, Option<String>, String) {
    (f.code.clone(), f.part_identifier.clone(), f.detail.clone())
}

#[cfg(test)]
mod publish_gate_tests {
    //! Step 10's publish-gate cross-check (Checker.md, amendment 2026-01-26). Under
    //! `testdata/publish-gate/`, `coordinator-workspace-profile.yaml` is a copy of Ordin's
    //! coordinator from the bundled agents repository; the agent maker's workspace, the
    //! ci-gate and the evaluation are small parts written for this test.

    use std::collections::BTreeMap;
    use std::path::Path;

    use ordin_agent_model::{parse_manifest, PartKind, VocabularySet};

    use super::{in_gate_set, publish_gate};
    use crate::context::Item;
    use crate::model::{Finding, Fix};

    fn item(path: &str, yaml: &str) -> Item {
        let manifest = parse_manifest(path, yaml.as_bytes())
            .expect("the fixture parses")
            .expect("the fixture is a manifest");
        let kind = manifest
            .kind(&VocabularySet::default())
            .expect("the fixture's kind is known");
        Item {
            kind,
            manifest,
            path: path.to_owned(),
            files: None,
            changed: false,
            sourced: None,
        }
    }

    fn fixture(name: &str) -> Item {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("testdata")
            .join("publish-gate")
            .join(name);
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("fixture {} cannot be read: {e}", path.display()));
        item(name, &text)
    }

    fn workspace(id: &str, gate: &str) -> Item {
        item(
            "workspace-profile.yaml",
            &format!(
                "apiVersion: ai.enterprise/v1\nkind: workspace-profile\nmetadata:\n  id: \"{id}\"\n  version: 1.0.0\ngovernanceMetadata:\n  publishGate: \"{gate}\"\n"
            ),
        )
    }

    fn evaluation(id: &str) -> Item {
        item(
            "evaluation.yaml",
            &format!(
                "apiVersion: ai.enterprise/v1\nkind: evaluation\nmetadata:\n  id: \"{id}\"\n  version: 1.0.0\n"
            ),
        )
    }

    fn check(union: &[Item]) -> Vec<Finding> {
        let mut out = Vec::new();
        publish_gate(union, &BTreeMap::new(), &mut out);
        out
    }

    const WORKSPACE: &str = "urn:ordin:default:workspaces:w";

    #[test]
    fn bundled_advisor_and_coordinator_pass_the_publish_gate() {
        let union = vec![
            fixture("advisor-workspace-profile.yaml"),
            fixture("coordinator-workspace-profile.yaml"),
            fixture("ci-gate.yaml"),
            fixture("observe-refuses-edit.yaml"),
        ];
        for ws in &union[..2] {
            assert_eq!(ws.kind, PartKind::WorkspaceProfile);
            assert_eq!(
                ws.manifest.publish_gate().as_deref(),
                Some("urn:ordin:default:evals")
            );
        }
        assert_eq!(
            union[2].kind,
            PartKind::Evaluation,
            "ci-gate is an Evaluation"
        );
        // No evaluation carries the gate's name exactly: only the set reading admits them.
        assert!(union[2..]
            .iter()
            .all(|e| e.id() != "urn:ordin:default:evals"));
        assert_eq!(check(&union), Vec::new());
    }

    #[test]
    fn a_gate_naming_a_set_is_met_by_an_evaluation_under_it() {
        let union = vec![
            workspace(WORKSPACE, "urn:ordin:default:evals"),
            evaluation("urn:ordin:default:evals:ci-gate"),
        ];
        assert_eq!(check(&union), Vec::new());
    }

    #[test]
    fn a_gate_naming_one_evaluation_exactly_is_met() {
        let union = vec![
            workspace(WORKSPACE, "urn:ordin:default:evals:ci-gate"),
            evaluation("urn:ordin:default:evals:ci-gate"),
        ];
        assert_eq!(check(&union), Vec::new());
    }

    #[test]
    fn a_gate_naming_an_empty_set_fails() {
        let union = vec![
            workspace(WORKSPACE, "urn:ordin:default:evals:ghost"),
            evaluation("urn:ordin:default:evals:ci-gate"),
        ];
        let found = check(&union);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].code, "sync_publish_gate_missing");
        assert_eq!(found[0].part_identifier.as_deref(), Some(WORKSPACE));
        assert_eq!(
            found[0].fixes,
            vec![Fix::ChangeItYourself {
                field: "governanceMetadata.publishGate".to_owned()
            }]
        );
    }

    #[test]
    fn a_shared_name_prefix_is_not_membership() {
        let union = vec![
            workspace(WORKSPACE, "urn:ordin:default:evals"),
            evaluation("urn:ordin:default:evalsuite:x"),
        ];
        let codes: Vec<_> = check(&union).into_iter().map(|f| f.code).collect();
        assert_eq!(codes, vec!["sync_publish_gate_missing".to_owned()]);
    }

    // Scenario: Happy path — a library item's gate is met by its repository's evaluation (CHK-PG-1)
    #[test]
    fn a_gate_is_met_by_an_evaluation_of_the_workspaces_repository() {
        let union = vec![workspace(WORKSPACE, "urn:ordin:default:evals")];
        let held = BTreeMap::from([(
            WORKSPACE.to_owned(),
            vec!["urn:ordin:default:evals:ci-gate".to_owned()],
        )]);
        let mut out = Vec::new();
        publish_gate(&union, &held, &mut out);
        assert_eq!(out, Vec::new());
    }

    // Scenario: Error path — the repository has no evaluation in the set (CHK-PG-1)
    #[test]
    fn a_gate_is_not_met_by_an_evaluation_outside_the_set() {
        let union = vec![workspace(WORKSPACE, "urn:ordin:default:evals")];
        let held = BTreeMap::from([(
            WORKSPACE.to_owned(),
            vec!["urn:ordin:default:other:x".to_owned()],
        )]);
        let mut out = Vec::new();
        publish_gate(&union, &held, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].code, "sync_publish_gate_missing");
    }

    // Scenario: the evaluations of another workspace's repository do not count (CHK-PG-1)
    #[test]
    fn another_workspaces_repository_does_not_count() {
        let union = vec![workspace(WORKSPACE, "urn:ordin:default:evals")];
        let held = BTreeMap::from([(
            "urn:ordin:default:workspaces:other".to_owned(),
            vec!["urn:ordin:default:evals:ci-gate".to_owned()],
        )]);
        let mut out = Vec::new();
        publish_gate(&union, &held, &mut out);
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn membership_follows_the_spelling_of_the_gate() {
        let cases = [
            ("urn:ordin:default:evals", "urn:ordin:default:evals", true),
            (
                "urn:ordin:default:evals",
                "urn:ordin:default:evals:a:b",
                true,
            ),
            ("urn:ordin:default:evals", "urn:ordin:default:evalsx", false),
            (
                "urn:ordin:default:evals",
                "urn:ordin:default:evals/a",
                false,
            ),
            ("@default/evals", "@default/evals/a", true),
            ("@default/evals", "@default/evals:a", false),
            ("@default/evals", "@default/evalsx", false),
        ];
        for (gate, id, expected) in cases {
            assert_eq!(in_gate_set(gate, id), expected, "{gate} / {id}");
        }
    }
}
