//! Turning `changes` into patches and card lines (LeanixService.md Internal Logic §5).

use chrono::NaiveDate;
use ordin_leanix::{FactSheetId, GraphqlName, Lifecycle, LifecyclePhase, Patch, PhaseName};
use serde_json::Value;

use crate::error::{code, cut_chars, LeanixServiceError};

/// One item of `changes`, tagged by "kind".
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    SetField {
        field: GraphqlName,
        value: Value,
    },
    ClearField {
        field: GraphqlName,
    },
    AddRelation {
        relation: GraphqlName,
        target_id: FactSheetId,
    },
    /// 0–5 phases; the whole list that remains.
    ReplaceLifecycle {
        phases: Vec<PhaseIn>,
    },
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhaseIn {
    pub phase: PhaseName,
    /// YYYY-MM-DD
    pub start_date: String,
}

/// Change values: at most 16 KiB serialised.
const MAX_VALUE_BYTES: usize = 16 * 1024;
/// Relation targets per call.
const MAX_RELATIONS: usize = 20;
/// The card's `changes` text. LeanixService.md says 4,000 characters, but the Approval Service
/// refuses more than 1,000 (`APPR_CHANGES_INVALID`); the owner's limit wins (plan 45 FU-008).
const MAX_CHANGES_TEXT: usize = 1000;

/// `YYYY-MM-DD` and a real calendar date.
pub(crate) fn date_of(raw: &str) -> Option<NaiveDate> {
    if raw.len() != 10 {
        return None;
    }
    NaiveDate::parse_from_str(raw, "%Y-%m-%d").ok()
}

/// §5 step 1: the checks made before any read.
pub(crate) fn check(changes: &[Change]) -> Result<(), LeanixServiceError> {
    let lifecycles: Vec<&Vec<PhaseIn>> = changes
        .iter()
        .filter_map(|c| match c {
            Change::ReplaceLifecycle { phases } => Some(phases),
            _ => None,
        })
        .collect();
    if lifecycles.len() > 1 {
        return Err(LeanixServiceError::refused(code::CHANGE_INVALID));
    }
    if let Some(phases) = lifecycles.first() {
        let mut seen = Vec::new();
        for p in phases.iter() {
            if seen.contains(&p.phase) {
                return Err(LeanixServiceError::refused(code::LIFECYCLE_INVALID));
            }
            seen.push(p.phase);
        }
    }
    for c in changes {
        if let Change::SetField { value, .. } = c {
            if serde_json::to_string(value).map_or(usize::MAX, |t| t.len()) > MAX_VALUE_BYTES {
                return Err(LeanixServiceError::refused(code::CHANGE_INVALID));
            }
        }
    }
    let relations = changes
        .iter()
        .filter(|c| matches!(c, Change::AddRelation { .. }))
        .count();
    if relations > MAX_RELATIONS {
        return Err(LeanixServiceError::refused(code::CHANGE_INVALID));
    }
    Ok(())
}

/// The lifecycle a `ReplaceLifecycle` asks for, sorted by start date, ties in the order given.
pub(crate) fn lifecycle_of(phases: &[PhaseIn]) -> Result<Lifecycle, LeanixServiceError> {
    let mut out = phases
        .iter()
        .map(|p| {
            Ok(LifecyclePhase {
                phase: p.phase,
                start_date: date_of(&p.start_date)
                    .ok_or_else(|| LeanixServiceError::refused(code::LIFECYCLE_INVALID))?,
            })
        })
        .collect::<Result<Vec<_>, LeanixServiceError>>()?;
    out.sort_by_key(|p| p.start_date);
    Ok(Lifecycle { phases: out })
}

/// §5 step 2: the patches, in the order given.
pub(crate) fn patches(changes: &[Change]) -> Result<Vec<Patch>, LeanixServiceError> {
    let invalid = |_| LeanixServiceError::refused(code::CHANGE_INVALID);
    let mut counts: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
    changes
        .iter()
        .map(|c| match c {
            Change::SetField { field, value } => {
                Patch::replace_json(&format!("/{}", field.0), value).map_err(invalid)
            }
            Change::ClearField { field } => {
                Patch::remove(&format!("/{}", field.0)).map_err(invalid)
            }
            Change::AddRelation {
                relation,
                target_id,
            } => {
                let n = counts.entry(relation.0.clone()).or_insert(0);
                *n += 1;
                Ok(Patch::add_relation(relation, *n, target_id))
            }
            Change::ReplaceLifecycle { phases } => {
                Patch::replace_lifecycle(&lifecycle_of(phases)?).map_err(invalid)
            }
        })
        .collect()
}

/// The changes a stored list of patches came from (for **Try again**, §7 step 6).
pub(crate) fn changes_from_patches(patches: &[Value]) -> Option<Vec<Change>> {
    patches
        .iter()
        .map(|p| {
            let path = p.get("path")?.as_str()?;
            let op = p.get("op")?.as_str()?;
            let value = p.get("value").and_then(Value::as_str);
            let segments: Vec<&str> = path.trim_start_matches('/').split('/').collect();
            Some(match (op, segments.as_slice(), value) {
                ("replace", ["lifecycle"], Some(v)) => {
                    let l: Lifecycle = serde_json::from_str(v).ok()?;
                    Change::ReplaceLifecycle {
                        phases: l
                            .phases
                            .into_iter()
                            .map(|p| PhaseIn {
                                phase: p.phase,
                                start_date: p.start_date.format("%Y-%m-%d").to_string(),
                            })
                            .collect(),
                    }
                }
                ("replace", [field], Some(v)) => Change::SetField {
                    field: GraphqlName((*field).to_owned()),
                    value: serde_json::from_str(v).ok()?,
                },
                ("remove", [field], None) => Change::ClearField {
                    field: GraphqlName((*field).to_owned()),
                },
                ("add", [relation, _], Some(v)) => {
                    let target: Value = serde_json::from_str(v).ok()?;
                    Change::AddRelation {
                        relation: GraphqlName((*relation).to_owned()),
                        target_id: FactSheetId(target.get("factSheetId")?.as_str()?.to_owned()),
                    }
                }
                _ => return None,
            })
        })
        .collect()
}

pub(crate) fn phase_word(p: PhaseName) -> &'static str {
    match p {
        PhaseName::Plan => "Plan",
        PhaseName::PhaseIn => "Phase in",
        PhaseName::Active => "Active",
        PhaseName::PhaseOut => "Phase out",
        PhaseName::EndOfLife => "End of life",
    }
}

/// "1 June 2026".
pub(crate) fn date_words(d: NaiveDate) -> String {
    d.format("%-d %B %Y").to_string()
}

/// A value as JSON text cut to 80 characters with "…".
fn value_text(v: &Value) -> String {
    cut_chars(&v.to_string(), 80)
}

/// "BusinessCapability" → "Business Capability"; "ITComponent" → "IT Component".
pub(crate) fn type_words(fs_type: &str) -> String {
    let chars: Vec<char> = fs_type.chars().collect();
    let mut out = String::new();
    for (i, c) in chars.iter().enumerate() {
        if i > 0 && c.is_uppercase() {
            let prev_lower = chars[i - 1].is_lowercase();
            let next_lower = chars.get(i + 1).is_some_and(|n| n.is_lowercase());
            if prev_lower || (chars[i - 1].is_uppercase() && next_lower) {
                out.push(' ');
            }
        }
        out.push(*c);
    }
    out
}

/// §5 step 5: the card lines of the changes, before the last "Drafted by" line.
/// `targets` holds each relation target's name in the order of the `AddRelation` items.
pub(crate) fn lines(
    changes: &[Change],
    targets: &[String],
    current: Option<&Lifecycle>,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut target = targets.iter();
    for c in changes {
        match c {
            Change::SetField { field, value } => {
                out.push(format!("Sets {} to {}", field.0, value_text(value)))
            }
            Change::ClearField { field } => out.push(format!("Clears {}", field.0)),
            Change::AddRelation { relation, .. } => out.push(format!(
                "Links it to {} ({})",
                target.next().map_or("a Fact Sheet", String::as_str),
                relation.0
            )),
            Change::ReplaceLifecycle { phases } => {
                let Ok(new) = lifecycle_of(phases) else {
                    continue;
                };
                if new.phases.is_empty() {
                    out.push("Lifecycle after the change: no phases".to_owned());
                } else {
                    let list: Vec<String> = new
                        .phases
                        .iter()
                        .map(|p| {
                            format!("{} from {}", phase_word(p.phase), date_words(p.start_date))
                        })
                        .collect();
                    out.push(format!("Lifecycle after the change: {}", list.join(", ")));
                }
                for old in current.map(|l| l.phases.as_slice()).unwrap_or_default() {
                    match new.phases.iter().find(|p| p.phase == old.phase) {
                        None => out.push(format!(
                            "Removes the phase {} (from {})",
                            phase_word(old.phase),
                            date_words(old.start_date)
                        )),
                        Some(p) if p.start_date != old.start_date => out.push(format!(
                            "Moves {} from {} to {}",
                            phase_word(old.phase),
                            date_words(old.start_date),
                            date_words(p.start_date)
                        )),
                        Some(_) => {}
                    }
                }
            }
        }
    }
    out
}

/// The card's `changes` text: one line per change, at most 1,000 characters, the last line kept;
/// beyond, the line before it reads "and N more changes".
pub(crate) fn changes_text(lines: &[String], last: &str) -> String {
    let full: Vec<&str> = lines.iter().map(String::as_str).chain([last]).collect();
    let joined = full.join("\n");
    if joined.chars().count() <= MAX_CHANGES_TEXT {
        return joined;
    }
    let mut kept: Vec<&str> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let more = format!("and {} more changes", lines.len() - i - 1);
        let candidate: Vec<&str> = kept
            .iter()
            .copied()
            .chain([line.as_str(), more.as_str(), last])
            .collect();
        if candidate.join("\n").chars().count() > MAX_CHANGES_TEXT {
            break;
        }
        kept.push(line);
    }
    let more = format!("and {} more changes", lines.len() - kept.len());
    kept.iter()
        .copied()
        .chain([more.as_str(), last])
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_words_split_camel_case() {
        assert_eq!(type_words("BusinessCapability"), "Business Capability");
        assert_eq!(type_words("ITComponent"), "IT Component");
        assert_eq!(type_words("Application"), "Application");
    }

    #[test]
    fn dates_read_as_words() {
        assert_eq!(date_words(date_of("2027-03-01").unwrap()), "1 March 2027");
        assert!(date_of("2026-02-30").is_none());
        assert!(date_of("2026-2-3").is_none());
    }

    #[test]
    fn the_changes_text_is_capped_and_keeps_its_last_line() {
        let lines: Vec<String> = (0..200)
            .map(|i| format!("Sets field{i} to \"{}\"", "x".repeat(40)))
            .collect();
        let text = changes_text(&lines, "Drafted by Architect");
        assert!(text.chars().count() <= 1000);
        assert!(text.ends_with("Drafted by Architect"));
        assert!(text.contains("more changes"));
    }

    #[test]
    fn stored_patches_give_back_their_changes() {
        let changes: Vec<Change> = serde_json::from_value(serde_json::json!([
            {"kind": "set_field", "field": "description", "value": "x"},
            {"kind": "clear_field", "field": "alias"},
            {"kind": "add_relation", "relation": "relToParent", "target_id": "00000000-0000-4000-8000-000000000015"},
            {"kind": "replace_lifecycle", "phases": [{"phase": "active", "start_date": "2026-06-01"}]}
        ]))
        .unwrap();
        let patches = patches(&changes).unwrap();
        let stored: Vec<Value> = patches
            .iter()
            .map(|p| serde_json::to_value(p).unwrap())
            .collect();
        let again = changes_from_patches(&stored).unwrap();
        let replayed = super::patches(&again).unwrap();
        assert_eq!(replayed, patches);
    }
}
