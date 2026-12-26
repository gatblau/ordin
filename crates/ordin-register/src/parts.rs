//! Which changes go first when there are more than one change set holds (RegisterService.md RGS-IO-5).
//!
//! The changes are put in units that the team's register can only take whole, and the units in an order
//! in which each needs only what came before it. So whatever is sent first is accepted on its own.

use std::collections::{BTreeMap, HashMap, HashSet};

use ordin_types::domain::register::{DraftState, WAITS_FOR};
use ordin_types::RegisterItemId;
use serde_json::Value;

use crate::error::RegisterError;
use crate::planning::PlanningRow;
use crate::store::{ItemRow, Stored};

const DELETED: Stored = Stored::Draft(DraftState::Deleted);

/// The ids of the first `most` changes: additions and changes first, then deletions.
// spec: ordin-desktop/components/RegisterService#RGS-IO-5
pub(crate) fn first(
    rows: &[ItemRow],
    planning: &[PlanningRow],
    most: usize,
) -> Result<HashSet<RegisterItemId>, RegisterError> {
    let mut units: Vec<Vec<RegisterItemId>> = Vec::new();
    let of_kind = |kind: &'static str, deleted: bool| {
        rows.iter()
            .filter(move |r| r.item_kind == kind && (r.state == DELETED) == deleted)
    };
    let alone = |r: &ItemRow| vec![r.id];
    units.extend(of_kind("field_decl", false).map(alone));
    units.extend(parents_first(of_kind("element", false))?);
    let (written, gone) = relations(rows);
    units.extend(written);
    let (written, gone_planning) = records(planning);
    units.extend(written);
    units.extend(gone_planning);
    units.extend(gone);
    units.extend(of_kind("element", true).map(alone));
    units.extend(of_kind("field_decl", true).map(alone));

    let mut sent = HashSet::new();
    for unit in units {
        if sent.len() + unit.len() <= most {
            sent.extend(unit);
            continue;
        }
        if sent.is_empty() {
            // More than one change set holds, whichever way: its parts follow in their own order.
            sent.extend(unit.into_iter().take(most));
        }
        break;
    }
    Ok(sent)
}

/// The written elements, each after its parent when that is written too.
fn parents_first<'r>(
    rows: impl Iterator<Item = &'r ItemRow>,
) -> Result<Vec<Vec<RegisterItemId>>, RegisterError> {
    let mut parents: BTreeMap<RegisterItemId, Option<RegisterItemId>> = BTreeMap::new();
    for row in rows {
        let body: Value = serde_json::from_str(&row.body)?;
        let parent = body.get("parent").and_then(Value::as_str);
        parents.insert(row.id, parent.and_then(|p| RegisterItemId::parse(p).ok()));
    }
    let depth = |id: RegisterItemId| {
        let mut depth = 0;
        let mut at = parents.get(&id).copied().flatten();
        while let Some(parent) = at.filter(|_| depth <= parents.len()) {
            depth += 1;
            at = parents.get(&parent).copied().flatten();
        }
        depth
    };
    let mut order: Vec<(usize, RegisterItemId)> =
        parents.keys().map(|id| (depth(*id), *id)).collect();
    order.sort_unstable();
    Ok(order.into_iter().map(|(_, id)| vec![id]).collect())
}

/// The relations with one that is written, and the deleted ones. A written relation may take the place
/// of a deleted one, so the changes of one kind from one element go together; the whole order of
/// initiatives does.
fn relations(rows: &[ItemRow]) -> (Vec<Vec<RegisterItemId>>, Vec<Vec<RegisterItemId>>) {
    let mut units: BTreeMap<(Option<&str>, Option<&str>), Vec<&ItemRow>> = BTreeMap::new();
    for row in rows.iter().filter(|r| r.item_kind == "relation") {
        let kind = row.rel_kind.as_deref();
        let from = row.rel_from.as_deref().filter(|_| kind != Some(WAITS_FOR));
        units.entry((kind, from)).or_default().push(row);
    }
    let (mut written, mut gone) = (Vec::new(), Vec::new());
    for unit in units.into_values() {
        if unit.iter().any(|r| r.state != DELETED) {
            written.push(unit.iter().map(|r| r.id).collect());
        } else {
            gone.extend(unit.iter().map(|r| vec![r.id]));
        }
    }
    (written, gone)
}

/// The planning records joined with those they name, in a unit each: a target's lines are fixed once
/// it is agreed, so they go with it. Written records come parents first, deleted ones children first.
fn records(rows: &[PlanningRow]) -> (Vec<Vec<RegisterItemId>>, Vec<Vec<RegisterItemId>>) {
    let mut joined: HashMap<RegisterItemId, RegisterItemId> = HashMap::new();
    fn root(
        joined: &HashMap<RegisterItemId, RegisterItemId>,
        id: RegisterItemId,
    ) -> RegisterItemId {
        let mut at = id;
        while let Some(next) = joined.get(&at) {
            at = *next;
        }
        at
    }
    for row in rows {
        for (_, named) in row.record.records() {
            let (a, b) = (root(&joined, row.record.id()), root(&joined, named));
            if a != b {
                joined.insert(a, b);
            }
        }
    }
    let mut units: BTreeMap<RegisterItemId, Vec<&PlanningRow>> = BTreeMap::new();
    for row in rows {
        let unit = root(&joined, row.record.id());
        units.entry(unit).or_default().push(row);
    }
    let (mut written, mut gone) = (Vec::new(), Vec::new());
    for mut unit in units.into_values() {
        unit.sort_by_key(|r| {
            let depth = i16::from(r.record.kind().depth());
            let deleted = r.state == DELETED;
            (deleted, if deleted { -depth } else { depth }, r.record.id())
        });
        let all_gone = unit.iter().all(|r| r.state == DELETED);
        let unit = unit.iter().map(|r| r.record.id()).collect();
        if all_gone {
            gone.push(unit);
        } else {
            written.push(unit);
        }
    }
    (written, gone)
}
