//! AB-15's package output: the built agent's WorkspaceProfile, composed by fixed code from the
//! parts a build run wrote. The agent builder never drafts it; it lists every written part under the
//! relation key the Agent Model gives its kind, so the folder is a package the Checker can install.

use ordin_agent_model::{mint_identifier, profile_relation, DraftModel, ModelPart, PartKind, Urn};
use serde_json::{json, Map, Value};

use crate::error::AuthoringError;
use crate::types::{Authority, LoopStrategy};

/// Longest `metadata.description` the Agent Model's form accepts.
const DESCRIPTION_MAX: usize = 2_000;

/// The commands a built agent never runs itself (AB-R-51: shared changes are proposed, never made).
/// An agent whose authority is `ChangesSystems` may commit in its own working copy; no built agent
/// pushes, tags or merges.
// spec: ordin-desktop/components/AuthoringService#AB-15b
pub(crate) fn prohibited(authority: Authority) -> Vec<&'static str> {
    let mut out = Vec::new();
    if authority != Authority::ChangesSystems {
        out.push("git.commit");
    }
    out.extend(["git.push", "git.tag", "git.merge"]);
    out
}

/// Every part the Checker installs names its owner (`metadata.owner`). Fixed code sets it, when the
/// builder's fields leave it out or empty, to the publisher of the part's identifier
/// (`urn:ordin:<publisher>:…`), `local` when the identifier has none.
// spec: ordin-desktop/components/AuthoringService#AB-15a
pub(crate) fn fill_owner(fields: &mut Value) {
    let Some(metadata) = fields.get_mut("metadata").and_then(Value::as_object_mut) else {
        return;
    };
    let named = metadata
        .get("owner")
        .and_then(Value::as_str)
        .is_some_and(|o| !o.trim().is_empty());
    if named {
        return;
    }
    let publisher = metadata
        .get("id")
        .and_then(Value::as_str)
        .and_then(Urn::parse)
        .map(|u| u.publisher)
        .unwrap_or_else(|| "local".to_owned());
    metadata.insert("owner".into(), json!(publisher));
}

/// The `loop-strategy` vocabulary term of the run's loop strategy (AB-14).
pub(crate) fn strategy_term(strategy: LoopStrategy) -> &'static str {
    match strategy {
        LoopStrategy::SinglePass => "reactive",
        LoopStrategy::StepUntilDone => "tool-iterative",
        LoopStrategy::IterateUntilMet => "goal-evaluated",
        LoopStrategy::WorkThroughPlan => "plan-then-execute",
    }
}

/// The control loop carries the strategy fixed code chose (AB-14), whatever the builder wrote: the
/// builder cannot change it. A loop with no `trigger` is started by the person (`human-pulled`).
// spec: ordin-desktop/components/AuthoringService#AB-15a
pub(crate) fn fill_strategy(fields: &mut Value, strategy: LoopStrategy) {
    if !fields.get("spec").is_some_and(Value::is_object) {
        fields["spec"] = json!({});
    }
    fields["spec"]["strategy"] = json!(strategy_term(strategy));
    let triggered = fields["spec"]["trigger"]
        .as_str()
        .is_some_and(|t| !t.trim().is_empty());
    if !triggered {
        fields["spec"]["trigger"] = json!("human-pulled");
    }
}

/// A control loop names the working modes it enters by their identifiers, as the profile's
/// `allowedOperatingModes` does. Fixed code replaces each mode the builder wrote by a short name
/// (`work`) with the identifier of the run's one working mode whose identifier ends in that name,
/// compared without case; a name no working mode or several match is left for the checks to report.
// spec: ordin-desktop/components/AuthoringService#AB-15e
pub(crate) fn fill_modes(fields: &mut Value, modes: &[String]) {
    let Some(entries) = fields
        .get_mut("spec")
        .and_then(|spec| spec.get_mut("modes"))
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    for entry in entries.iter_mut() {
        let Some(name) = entry.as_str().map(str::trim) else {
            continue;
        };
        if name.is_empty() || name.starts_with("urn:") {
            continue;
        }
        let matching: Vec<&String> = modes
            .iter()
            .filter(|id| {
                id.rsplit(':')
                    .next()
                    .is_some_and(|last| last.eq_ignore_ascii_case(name))
            })
            .collect();
        if let [only] = matching.as_slice() {
            *entry = json!(only);
        }
    }
}

/// One written part, as the profile lists it.
pub(crate) struct Member {
    pub kind: PartKind,
    pub id: String,
}

/// The profile's identifier: the workspace the system role sits in
/// (`urn:ordin:<publisher>:workspaces:<slug>:system-role` → `urn:ordin:<publisher>:workspaces:<slug>`),
/// else one minted from the name under the system role's publisher (`local` without one).
fn profile_id(role: Option<&str>, name: &str) -> Result<String, AuthoringError> {
    let urn = role.and_then(Urn::parse);
    if let Some(urn) = &urn {
        if urn.kind_dir == "workspaces" && urn.slug == "system-role" && urn.categories.len() == 1 {
            return Ok(format!(
                "urn:ordin:{}:workspaces:{}",
                urn.publisher, urn.categories[0]
            ));
        }
    }
    let publisher = urn
        .map(|u| u.publisher)
        .unwrap_or_else(|| "local".to_owned());
    mint_identifier(PartKind::WorkspaceProfile, &publisher, None, name)
        .map_err(|_| AuthoringError::FieldsInvalid { field: "parts" })
}

/// AB-15: the WorkspaceProfile of a built agent. `members` are the latest written parts, in plan
/// order; a kind the profile does not list (Evaluation) is left out. The first working mode is the
/// default mode. `category` and `audience` are taken from the system role's metadata, where the
/// builder drafts them.
// spec: ordin-desktop/components/AuthoringService#AB-15a
// spec: ordin-desktop/components/AuthoringService#AB-15b
pub(crate) fn profile_part(
    model: &dyn DraftModel,
    name: &str,
    purpose: &str,
    authority: Authority,
    members: &[Member],
    role_metadata: &Value,
) -> Result<ModelPart, AuthoringError> {
    let invalid = |_| AuthoringError::FieldsInvalid { field: "parts" };
    let role = members
        .iter()
        .find(|m| m.kind == PartKind::SystemRole)
        .map(|m| m.id.as_str());
    let id = profile_id(role, name)?;
    let mut spec = Map::new();
    if let Some(role) = role {
        spec.insert("systemRole".into(), json!(role));
    }
    for member in members {
        let Some((key, single)) = profile_relation(member.kind) else {
            continue;
        };
        if single {
            spec.entry(key).or_insert_with(|| json!(member.id));
            continue;
        }
        let list = spec.entry(key).or_insert_with(|| json!([]));
        if let Value::Array(items) = list {
            if !items.iter().any(|v| v == &json!(member.id)) {
                items.push(json!(member.id));
            }
        }
    }
    if let Some(first) = members.iter().find(|m| m.kind == PartKind::OperatingMode) {
        spec.insert("defaultMode".into(), json!(first.id));
    }
    spec.insert(
        "toolPermissions".into(),
        json!({
            "inheritedFrom": "capabilities",
            "workspaceOverrides": { "prohibited": prohibited(authority) },
        }),
    );
    // AB-15c: the web access the builder declares on the system role (ADR-144, ADR-146); only a
    // `true` is carried, so an agent that does not declare it gets none.
    // spec: ordin-desktop/components/AuthoringService#AB-15c
    for key in ["webReading", "webSearch"] {
        if role_metadata.get(key) == Some(&json!(true)) {
            spec.insert(key.into(), json!(true));
        }
    }
    let description: String = purpose.trim().chars().take(DESCRIPTION_MAX).collect();
    let mut fields = json!({
        "metadata": {
            "id": id,
            "name": name.trim(),
            "version": "1.0.0",
            "status": "draft",
            "description": description,
        },
        "spec": Value::Object(spec),
        "text": null,
    });
    for key in ["category", "audience"] {
        if let Some(value) = role_metadata.get(key).filter(|v| !v.is_null()) {
            fields["metadata"][key] = value.clone();
        }
    }
    fill_owner(&mut fields);
    model
        .part_from_fields(PartKind::WorkspaceProfile, &fields)
        .map_err(invalid)
}
