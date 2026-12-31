//! `check_as_ingested`: the checks a repository read runs over a written tree, without a source.

use std::collections::BTreeMap;

use ordin_agent_model::{read_tree, ModelPart, VocabularySet};

use crate::{Checker, Severity};

const PROFILE: &str = "apiVersion: ai.enterprise/v1\nkind: workspace-profile\nmetadata:\n  id: urn:ordin:deep-research:workspaces:deep-research\n  name: Deep Research\n  version: 1.0.0\n  owner: deep-research\n  description: \"A research agent.\"\nallowedOperatingModes:\n  - urn:ordin:deep-research:modes:work\ncontrolLoop: urn:ordin:deep-research:loops:research\ndefaultMode: urn:ordin:deep-research:modes:work\n";

const MODE: &str = "---\napiVersion: ai.enterprise/v1\nkind: operating-mode\nmetadata:\n  id: urn:ordin:deep-research:modes:work\n  name: Work\n  version: 1.0.0\n  owner: deep-research\n  description: \"The one working mode.\"\n---\n# Work mode\n\n1. Read the request.\n";

const STRATEGIES: &str = "apiVersion: ai.enterprise/v1\nkind: vocabulary\nmetadata:\n  id: urn:ordin:default:vocabulary:loop-strategy\n  name: Loop strategies\n  version: 1.0.0\n  owner: ordin\naxis: loop-strategy\nterms:\n  - code: reactive\n    label: Reactive\n";

fn control_loop(mode: &str) -> String {
    format!("---\napiVersion: ai.enterprise/v1\nkind: control-loop\nmetadata:\n  id: urn:ordin:deep-research:loops:research\n  name: Deep Research control loop\n  version: 1.0.0\n  owner: deep-research\n  description: \"One research run.\"\nmodes:\n  - {mode}\nstrategy: reactive\ntrigger: human-pulled\n---\n# Control loop\n")
}

fn parts(files: &[(&str, String)]) -> Vec<ModelPart> {
    let tree: BTreeMap<String, Vec<u8>> = files
        .iter()
        .map(|(path, text)| ((*path).to_owned(), text.clone().into_bytes()))
        .collect();
    let reading = read_tree(&tree, &VocabularySet::default());
    assert!(reading.refused.is_empty(), "{:?}", reading.refused.len());
    reading.parts
}

fn failing(parts: &[ModelPart]) -> Vec<String> {
    Checker::check_as_ingested(parts)
        .into_iter()
        .filter(|f| f.severity == Severity::Failure)
        .map(|f| f.code)
        .collect()
}

// The failure of 2026-12-17: a loop strategy with no loop-strategy vocabulary in the tree, and a
// loop mode named `work` where the profile allows only the mode's identifier.
#[test]
fn a_tree_without_the_strategy_vocabulary_and_a_short_mode_name_fails_as_an_ingest_does() {
    let found = failing(&parts(&[
        (
            "models/@deep-research/workspaces/deep-research/workspace-profile.yaml",
            PROFILE.to_owned(),
        ),
        ("models/@deep-research/modes/work.md", MODE.to_owned()),
        (
            "models/@deep-research/loops/control-loop-research.md",
            control_loop("work"),
        ),
    ]));
    assert!(
        found.iter().any(|c| c == "sync_unknown_loop_strategy"),
        "{found:?}"
    );
    assert!(
        found.iter().any(|c| c == "sync_control_loop_mode_escape"),
        "{found:?}"
    );
}

#[test]
fn a_tree_with_the_vocabulary_and_the_modes_identifier_has_neither_finding() {
    let found = failing(&parts(&[
        (
            "models/@deep-research/workspaces/deep-research/workspace-profile.yaml",
            PROFILE.to_owned(),
        ),
        ("models/@deep-research/modes/work.md", MODE.to_owned()),
        (
            "models/@deep-research/loops/control-loop-research.md",
            control_loop("urn:ordin:deep-research:modes:work"),
        ),
        (
            "models/@default/vocabulary/loop-strategy.yaml",
            STRATEGIES.to_owned(),
        ),
    ]));
    assert!(
        !found.iter().any(|c| c == "sync_unknown_loop_strategy"),
        "{found:?}"
    );
    assert!(
        !found.iter().any(|c| c == "sync_control_loop_mode_escape"),
        "{found:?}"
    );
}

/// The `models/` folder of the passed Deep Research run of 2026-12-17 (`testdata/builder/`).
fn deep_research() -> Vec<(String, String)> {
    fn walk(root: &std::path::Path, dir: &std::path::Path, out: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(dir).expect("the fixture folder") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let relative = path.strip_prefix(root).expect("inside").to_string_lossy();
                out.push((
                    relative.replace('\\', "/"),
                    std::fs::read_to_string(&path).expect("text"),
                ));
            }
        }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/builder/deep-research");
    let mut out = Vec::new();
    walk(&root, &root, &mut out);
    assert!(
        !out.is_empty(),
        "the fixture folder {} is empty",
        root.display()
    );
    out
}

fn tree(files: &[(String, String)]) -> Vec<ModelPart> {
    let borrowed: Vec<(&str, String)> =
        files.iter().map(|(p, t)| (p.as_str(), t.clone())).collect();
    parts(&borrowed)
}

// The failure of 2026-12-17: a passed run whose parts are all drafts, read as *My agents* reads it,
// has no failure, so it installs.
// spec: ordin-desktop/components/CatalogueService#CAT-MY-6
#[test]
fn the_deep_research_run_of_draft_parts_has_no_failure() {
    let found = failing(&tree(&deep_research()));
    assert!(found.is_empty(), "{found:?}");
}

// A part that is not a draft naming a draft of the tree is withheld by the read, so the check
// fails it first.
// spec: ordin-desktop/components/CatalogueService#CAT-MY-6
#[test]
fn a_part_that_is_not_a_draft_using_a_draft_fails() {
    let files: Vec<(String, String)> = deep_research()
        .into_iter()
        .map(|(path, text)| {
            if path.ends_with("workspace-profile.yaml") {
                (path, text.replace("  status: draft\n", ""))
            } else {
                (path, text)
            }
        })
        .collect();
    let found = failing(&tree(&files));
    assert!(
        found.iter().any(|c| c == "sync_reference_to_draft"),
        "{found:?}"
    );
}
