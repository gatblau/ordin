//! The four reports on targets, patterns and principles, and the roadmap of one target (RegisterService.md
//! RGS-TP-9 to RGS-TP-12, RGS-TP-17 and RGS-AP-8 to RGS-AP-10). A line's status, a role's result and how an
//! element stands against a principle are computed when the report is asked for and stored nowhere.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::planning::{
    Assessed, MadeBy, Outcome, Pattern, PatternException, PatternFollowing, PatternRole,
    PlanningRecord, Principle, PrincipleArea, PrincipleAssessment, PrincipleException,
    PrincipleState, ProposedElement, Strength, Target, TargetLine, TargetState,
};
use super::reports::{element_ref, figure, in_force, ReportInputs, REPORT_ROWS};
use super::wire::Figure;
use super::{
    is_dependency_kind, CoreType, Element, ElementStatus, LifecyclePhaseName, RegisterRefusal,
    Relation,
};
use crate::time::Timestamp;
use crate::RegisterItemId;

/// The most items, and the most links, of a target's picture.
const VIEW_NODES: usize = 150;
const VIEW_LINKS: usize = 400;
/// The relation kinds a target's picture draws.
const VIEW_KINDS: [&str; 9] = [
    "supports",
    "uses",
    "provided_by",
    "consumed_by",
    "depends_on",
    "accesses",
    "creates",
    "carries",
    "groups",
];

/// One item of a target's picture. A proposed one has no id.
struct Node<'i> {
    id: Option<RegisterItemId>,
    name: &'i str,
    core_type: CoreType,
    /// None for an item that no line names.
    line: Option<(&'i TargetLine, Status)>,
    today: bool,
    target: bool,
}

/// The most suggestions of one line.
const SUGGESTIONS_MAX: usize = 10;

fn start_of(e: &Element, phase: LifecyclePhaseName) -> Option<NaiveDate> {
    e.lifecycle
        .iter()
        .find(|p| p.phase == phase)
        .map(|p| p.start)
}

fn by_name(elements: &mut [&Element]) {
    elements.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
}

/// The status of a line, best last, which is also the order the report lists them in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Status {
    NotPlanned,
    Planned,
    Met,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Status::NotPlanned => "not_planned",
            Status::Planned => "planned",
            Status::Met => "met",
        }
    }
}

/// The register as the planning reports read it, indexed once for each report.
struct Landscape<'i> {
    today: NaiveDate,
    /// Every element that is not deleted, archived ones included.
    elements: HashMap<RegisterItemId, &'i Element>,
    relations: HashMap<RegisterItemId, &'i Relation>,
    /// The live elements that depend directly on each element, by a relation in force.
    dependents: HashMap<RegisterItemId, BTreeSet<RegisterItemId>>,
    /// The live initiatives that change each element.
    changed_by: HashMap<RegisterItemId, BTreeSet<RegisterItemId>>,
    targets: BTreeMap<RegisterItemId, &'i Target>,
    lines: HashMap<RegisterItemId, Vec<&'i TargetLine>>,
}

impl<'i> Landscape<'i> {
    fn new(inputs: &'i ReportInputs) -> Landscape<'i> {
        let mut land = Landscape {
            today: inputs.today,
            elements: inputs.elements.iter().map(|e| (e.id, e)).collect(),
            relations: inputs.relations.iter().map(|r| (r.id, r)).collect(),
            dependents: HashMap::new(),
            changed_by: HashMap::new(),
            targets: BTreeMap::new(),
            lines: HashMap::new(),
        };
        for r in &inputs.relations {
            let changes = r.kind.0 == "changes";
            if !changes && !(is_dependency_kind(&r.kind.0) && in_force(r, inputs.today)) {
                continue;
            }
            let (one, other) = if r.kind.0 == "consumed_by" {
                (r.to, r.from)
            } else {
                (r.from, r.to)
            };
            if land.live(one).is_none() || one == other {
                continue;
            }
            let into = if changes {
                &mut land.changed_by
            } else {
                &mut land.dependents
            };
            into.entry(other).or_default().insert(one);
        }
        for record in &inputs.planning {
            match record {
                PlanningRecord::Target(t) => {
                    land.targets.insert(t.id, t);
                }
                PlanningRecord::TargetLine(l) => land.lines.entry(l.target).or_default().push(l),
                _ => {}
            }
        }
        land
    }

    fn live(&self, id: RegisterItemId) -> Option<&'i Element> {
        self.elements
            .get(&id)
            .copied()
            .filter(|e| e.status != ElementStatus::Archived)
    }

    fn live_initiative(&self, id: RegisterItemId) -> Option<&'i Element> {
        self.live(id)
            .filter(|e| e.core_type == CoreType::Initiative)
    }

    fn reached(&self, e: &Element, phase: LifecyclePhaseName) -> bool {
        start_of(e, phase).is_some_and(|start| start <= self.today)
    }

    fn lines_of(&self, target: RegisterItemId) -> &[&'i TargetLine] {
        self.lines.get(&target).map_or(&[], Vec::as_slice)
    }

    /// Every target that leads to this one, directly or through another, by date.
    fn stages_of(&self, target: RegisterItemId) -> Vec<&'i Target> {
        let mut found: BTreeMap<RegisterItemId, &'i Target> = BTreeMap::new();
        let mut wanted = vec![target];
        while let Some(id) = wanted.pop() {
            for stage in self.targets.values() {
                if stage.leads_to == Some(id)
                    && stage.id != target
                    && found.insert(stage.id, stage).is_none()
                {
                    wanted.push(stage.id);
                }
            }
        }
        let mut stages: Vec<&Target> = found.into_values().collect();
        stages.sort_by_key(|t| (t.date, t.id));
        stages
    }

    /// Whether the line is met today, and why not where the register cannot tell or the item is gone.
    // spec: ordin-desktop/components/RegisterService#RGS-TP-9
    fn met(&self, line: &TargetLine) -> (bool, Option<&'static str>) {
        use LifecyclePhaseName::{Active, EndOfLife};
        let element = line.item.and_then(|id| self.elements.get(&id).copied());
        let relation = line.item.and_then(|id| self.relations.get(&id).copied());
        let archived = |e: &Element| e.status == ElementStatus::Archived;
        let why = |e: &Element| e.lifecycle.is_empty().then_some("no_dates");
        let because = |met: bool, reason: Option<&'static str>| (met, reason.filter(|_| !met));
        let over = |e: &Element| archived(e) || self.reached(e, EndOfLife);
        if let Some(r) = relation {
            return match line.outcome {
                Outcome::Retire => (r.valid_to.is_some_and(|to| to < self.today), None),
                _ => (in_force(r, self.today), None),
            };
        }
        match (line.outcome, element) {
            (Outcome::Introduce, None) if line.proposed.is_some() => (false, None),
            (Outcome::Retire, None) => (true, None),
            (Outcome::Replace, old) => {
                if let Some(old) = old.filter(|old| !over(old)) {
                    return (false, why(old));
                }
                match (
                    line.replacement,
                    line.replacement.map(|id| self.elements.get(&id)),
                ) {
                    (Some(_), Some(Some(new))) => {
                        because(!archived(new) && self.reached(new, Active), why(new))
                    }
                    (Some(_), _) => (false, Some("gone")),
                    (None, _) => (false, None),
                }
            }
            (_, None) => (false, Some("gone")),
            (Outcome::Keep, Some(e)) => (!over(e), None),
            (Outcome::Introduce, Some(e)) => because(!over(e) && self.reached(e, Active), why(e)),
            (Outcome::Change, Some(e)) => match line.wanted_maturity {
                Some(wanted) => (
                    !archived(e)
                        && e.maturity_current
                            .is_some_and(|now| now.score() >= wanted.score()),
                    None,
                ),
                None => (line.done.is_some(), None),
            },
            (Outcome::Retire, Some(e)) => because(over(e), why(e)),
        }
    }

    fn status(&self, line: &TargetLine) -> (Status, Option<&'static str>) {
        match self.met(line) {
            (true, _) => (Status::Met, None),
            (false, reason) => {
                let planned = line
                    .initiatives
                    .iter()
                    .any(|i| self.live_initiative(*i).is_some());
                let status = if planned {
                    Status::Planned
                } else {
                    Status::NotPlanned
                };
                (status, reason)
            }
        }
    }

    /// The live initiatives that change what a line is about and are not confirmed for it, by name.
    fn suggestions(&self, line: &TargetLine) -> Vec<Value> {
        let mut about: Vec<RegisterItemId> =
            line.item.into_iter().chain(line.replacement).collect();
        if let Some(r) = line.item.and_then(|id| self.relations.get(&id)) {
            about.extend([r.from, r.to]);
        }
        let found: BTreeSet<RegisterItemId> = about
            .iter()
            .filter_map(|id| self.changed_by.get(id))
            .flatten()
            .filter(|i| !line.initiatives.contains(i))
            .copied()
            .collect();
        let mut found: Vec<&Element> = found
            .into_iter()
            .filter_map(|i| self.live_initiative(i))
            .collect();
        by_name(&mut found);
        found
            .into_iter()
            .take(SUGGESTIONS_MAX)
            .map(element_ref)
            .collect()
    }

    /// An item as a row shows it: by the name it has now, or the one kept when it is gone.
    fn item(&self, id: RegisterItemId, kept: &str) -> Value {
        if let Some(e) = self.elements.get(&id) {
            return element_ref(e);
        }
        json!({ "id": id, "name": kept, "core_type": null, "gone": !self.relations.contains_key(&id) })
    }

    // spec: ordin-desktop/components/RegisterService#RGS-TP-10
    fn timing(
        &self,
        target: &Target,
        line: &TargetLine,
        leaving: &HashSet<RegisterItemId>,
    ) -> Vec<Value> {
        use LifecyclePhaseName::{Active, EndOfLife};
        let mut rows = Vec::new();
        let mut row = |problem: &str, other: Value| {
            rows.push(
                json!({ "line": line.id, "name": line.item_name, "problem": problem, "other": other }),
            );
        };
        for initiative in line
            .initiatives
            .iter()
            .filter_map(|i| self.live_initiative(*i))
        {
            if initiative.start.is_none() || initiative.end.is_none() {
                row("initiative_undated", element_ref(initiative));
            }
            if initiative.end.is_some_and(|end| end > target.date) {
                row("initiative_late", element_ref(initiative));
            }
        }
        if let (Outcome::Retire, Some(item)) = (line.outcome, line.item) {
            let mut left: Vec<&Element> = self
                .dependents
                .get(&item)
                .into_iter()
                .flatten()
                .filter(|id| !leaving.contains(id))
                .filter_map(|id| self.live(*id))
                .filter(|e| start_of(e, EndOfLife).is_none_or(|end| end > target.date))
                .collect();
            by_name(&mut left);
            for dependent in left {
                row("dependent_left", element_ref(dependent));
            }
        }
        if line.outcome == Outcome::Replace {
            let old = line.item.and_then(|id| self.elements.get(&id));
            if let Some(end) = old.and_then(|old| start_of(old, EndOfLife)) {
                let ready = line
                    .replacement
                    .and_then(|id| self.elements.get(&id))
                    .and_then(|new| start_of(new, Active));
                if ready.is_none_or(|ready| ready > end) {
                    let new = match (line.replacement, &line.proposed_replacement) {
                        (Some(id), _) => self.item(id, ""),
                        (None, proposed) => proposal(proposed.as_ref()),
                    };
                    row("replacement_gap", new);
                }
            }
        }
        rows
    }
}

fn proposed_node<'i>(
    proposed: &'i ProposedElement,
    line: &'i TargetLine,
    status: Status,
    today: bool,
) -> Node<'i> {
    Node {
        id: None,
        name: &proposed.name,
        core_type: proposed.core_type,
        line: Some((line, status)),
        today,
        target: true,
    }
}

fn proposal(proposed: Option<&ProposedElement>) -> Value {
    json!(proposed.map(|p| json!({ "id": null, "name": p.name, "core_type": p.core_type })))
}

/// At most [`REPORT_ROWS`] of a figure's rows, and whether some were left out.
fn capped(mut rows: Vec<Value>, truncated: &mut bool) -> Value {
    if rows.len() > REPORT_ROWS {
        rows.truncate(REPORT_ROWS);
        *truncated = true;
    }
    json!(rows)
}

fn ids_in(rows: &[Value], at: &str) -> BTreeSet<RegisterItemId> {
    rows.iter()
        .filter_map(|row| serde_json::from_value(row.pointer(at)?.clone()).ok())
        .collect()
}

/// The patterns, their roles and who follows them, indexed once for each report.
struct Patterns<'i> {
    today: NaiveDate,
    live: HashMap<RegisterItemId, &'i Element>,
    patterns: HashMap<RegisterItemId, &'i Pattern>,
    /// The roles of each pattern: the required ones first, then by name.
    roles: HashMap<RegisterItemId, Vec<&'i PatternRole>>,
    /// By pattern and application.
    followings: BTreeMap<(RegisterItemId, RegisterItemId), &'i PatternFollowing>,
    /// By following and role.
    exceptions: HashMap<(RegisterItemId, RegisterItemId), &'i PatternException>,
    /// The live elements each application is linked to, by the kind of relation.
    linked: HashMap<(RegisterItemId, &'i str), Vec<&'i Element>>,
    /// A family and a live element it groups.
    grouped: HashSet<(RegisterItemId, RegisterItemId)>,
}

impl<'i> Patterns<'i> {
    fn new(inputs: &'i ReportInputs) -> Patterns<'i> {
        let mut read = Patterns {
            today: inputs.today,
            live: inputs
                .elements
                .iter()
                .filter(|e| e.status != ElementStatus::Archived)
                .map(|e| (e.id, e))
                .collect(),
            patterns: HashMap::new(),
            roles: HashMap::new(),
            followings: BTreeMap::new(),
            exceptions: HashMap::new(),
            linked: HashMap::new(),
            grouped: HashSet::new(),
        };
        // Of two that a pull brought side by side, the one with the lower id is read (RGS-TP-13).
        for record in &inputs.planning {
            match record {
                PlanningRecord::Pattern(p) => {
                    read.patterns.insert(p.id, p);
                }
                PlanningRecord::PatternRole(r) => read.roles.entry(r.pattern).or_default().push(r),
                PlanningRecord::PatternFollowing(f) => {
                    let key = (f.pattern, f.application);
                    let held = read.followings.entry(key).or_insert(f);
                    if f.id < held.id {
                        *held = f;
                    }
                }
                PlanningRecord::PatternException(e) => {
                    let held = read.exceptions.entry((e.following, e.role)).or_insert(e);
                    if e.id < held.id {
                        *held = e;
                    }
                }
                _ => {}
            }
        }
        for of_pattern in read.roles.values_mut() {
            of_pattern
                .sort_by(|a, b| (!a.required, &a.name, a.id).cmp(&(!b.required, &b.name, b.id)));
        }
        for r in inputs.relations.iter().filter(|r| in_force(r, read.today)) {
            match (r.kind.0.as_str(), read.live.get(&r.to)) {
                (kind @ ("uses" | "depends_on"), Some(to)) => {
                    read.linked.entry((r.from, kind)).or_default().push(to);
                }
                ("groups", Some(_)) => {
                    read.grouped.insert((r.from, r.to));
                }
                _ => {}
            }
        }
        read
    }

    fn roles_of(&self, pattern: RegisterItemId) -> &[&'i PatternRole] {
        self.roles.get(&pattern).map_or(&[], Vec::as_slice)
    }

    /// The live applications that follow a pattern.
    fn followed(&self, pattern: RegisterItemId) -> Vec<(&'i Element, &'i PatternFollowing)> {
        self.followings
            .range((pattern, RegisterItemId(uuid::Uuid::nil()))..)
            .take_while(|((of, _), _)| *of == pattern)
            .filter_map(|((_, app), f)| Some((*self.live.get(app)?, *f)))
            .collect()
    }

    /// How an application fills a role, the elements that say so, and the exception that counts.
    // spec: ordin-desktop/components/RegisterService#RGS-TP-12
    fn result(
        &self,
        app: &Element,
        following: &PatternFollowing,
        role: &PatternRole,
    ) -> (&'static str, Vec<&'i Element>, Option<&'i PatternException>) {
        let mut to: Vec<&Element> = self
            .linked
            .get(&(app.id, role.expects.relation()))
            .into_iter()
            .flatten()
            .copied()
            .filter(|e| e.core_type == role.expects.core_type())
            .collect();
        by_name(&mut to);
        to.dedup_by_key(|e| e.id);
        let (approved, others): (Vec<&Element>, Vec<&Element>) =
            to.into_iter().partition(|e| role.approved.contains(&e.id));
        if !approved.is_empty() {
            return ("met", approved, None);
        }
        let family: Vec<&Element> = others
            .into_iter()
            .filter(|e| {
                role.family
                    .is_some_and(|f| self.grouped.contains(&(f, e.id)))
            })
            .collect();
        let exception = self
            .exceptions
            .get(&(following.id, role.id))
            .copied()
            .filter(|e| e.ends_on >= self.today);
        if exception.is_some() {
            ("exception", family, exception)
        } else if !family.is_empty() {
            ("not_approved", family, None)
        } else if role.required {
            ("missing", Vec::new(), None)
        } else {
            ("not_used", Vec::new(), None)
        }
    }

    /// The live applications that have met for every required role of an active pattern that has one.
    fn fully_met(&self, pattern: &Pattern) -> HashSet<RegisterItemId> {
        let mut required = self.roles_of(pattern.id).iter().filter(|r| r.required);
        if pattern.status != ElementStatus::Active || required.next().is_none() {
            return HashSet::new();
        }
        self.followed(pattern.id)
            .into_iter()
            .filter(|(app, following)| {
                let mut required = self.roles_of(pattern.id).iter().filter(|r| r.required);
                required.all(|role| self.result(app, following, role).0 == "met")
            })
            .map(|(app, _)| app.id)
            .collect()
    }
}

/// The elements a principle check keeps.
// spec: ordin-desktop/components/RegisterService#RGS-AP-10
#[derive(Debug, Clone, Copy)]
pub(super) enum Within {
    Everything,
    Element(RegisterItemId),
    Target(RegisterItemId),
    Initiative(RegisterItemId),
}

/// How an element stands against a principle, in the order the rows are listed in.
// spec: ordin-desktop/components/RegisterService#RGS-AP-9
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Standing {
    Departs,
    DepartsExplained,
    Accepted,
    NotAssessed,
    NotRelevant,
    Follows,
}

impl Standing {
    // spec: ordin-desktop/components/RegisterService#RGS-AP-8
    fn of(
        strength: Strength,
        assessed: Option<Assessed>,
        exception: Option<&PrincipleException>,
        today: NaiveDate,
    ) -> Standing {
        let departs = assessed == Some(Assessed::Departs);
        match (assessed, strength) {
            (Some(Assessed::Follows), _) => Standing::Follows,
            (Some(Assessed::NotRelevant), _) => Standing::NotRelevant,
            (_, Strength::Must) => match exception {
                Some(e) if e.ends_on >= today => Standing::Accepted,
                Some(_) => Standing::Departs,
                None if departs => Standing::Departs,
                None => Standing::NotAssessed,
            },
            (_, Strength::Should) if departs => Standing::DepartsExplained,
            (_, Strength::Should) => Standing::NotAssessed,
        }
    }
}

/// One principle and one element it applies to.
struct Pair<'i> {
    element: &'i Element,
    standing: Standing,
    assessment: Option<&'i PrincipleAssessment>,
    second: Option<RegisterItemId>,
    exception: Option<&'i PrincipleException>,
    suggestion: Option<&'i Pattern>,
}

impl Pair<'_> {
    fn earlier_wording(&self, principle: &Principle) -> bool {
        let made = self.assessment.map(|a| a.made_at.0);
        made.zip(principle.agreed_at)
            .is_some_and(|(made, agreed)| made < agreed.0)
    }
}

/// The records of one kind by principle and element. Of two, the published one comes first, and
/// between two alike the one with the lower id.
// spec: ordin-desktop/components/RegisterService#RGS-AP-7
fn by_pair<'i, T>(
    records: impl Iterator<Item = &'i T>,
    key: impl Fn(&T) -> (RegisterItemId, RegisterItemId),
    rank: impl Fn(&T) -> (bool, RegisterItemId),
) -> HashMap<(RegisterItemId, RegisterItemId), Vec<&'i T>> {
    let mut found: HashMap<_, Vec<&T>> = HashMap::new();
    for record in records {
        found.entry(key(record)).or_default().push(record);
    }
    for of_pair in found.values_mut().filter(|v| v.len() > 1) {
        of_pair.sort_by_key(|record| rank(record));
    }
    found
}

impl ReportInputs {
    fn target(&self, id: RegisterItemId) -> Result<&Target, RegisterRefusal> {
        self.planning
            .iter()
            .find_map(|r| match r {
                PlanningRecord::Target(t) if t.id == id => Some(t),
                _ => None,
            })
            .ok_or(RegisterRefusal::NotFound)
    }

    /// The `target_gap` report.
    // spec: ordin-desktop/components/RegisterService#RGS-TP-9
    // spec: ordin-desktop/components/RegisterService#RGS-TP-10
    pub(super) fn target_gap(
        &self,
        id: RegisterItemId,
    ) -> Result<(Vec<Figure>, bool), RegisterRefusal> {
        let target = self.target(id)?;
        let land = Landscape::new(self);
        let mut truncated = false;
        let is_element = |id: &RegisterItemId| land.elements.contains_key(id);

        let stages = land.stages_of(id);
        let leaving: HashSet<RegisterItemId> = std::iter::once(id)
            .chain(stages.iter().map(|s| s.id))
            .flat_map(|t| land.lines_of(t))
            .filter(|l| matches!(l.outcome, Outcome::Retire | Outcome::Replace))
            .filter_map(|l| l.item)
            .collect();

        let mut lines: Vec<(Status, Option<&str>, &TargetLine)> = land
            .lines_of(id)
            .iter()
            .map(|line| {
                let (status, reason) = land.status(line);
                (status, reason, *line)
            })
            .collect();
        let shown = |line: &TargetLine| match line.item.and_then(|id| land.elements.get(&id)) {
            Some(e) => e.name.clone(),
            None => line.item_name.clone(),
        };
        lines.sort_by_cached_key(|(status, _, line)| (*status, shown(line), line.id));

        let count = |wanted: Status| lines.iter().filter(|(s, ..)| *s == wanted).count();
        let summary = json!({ "met": count(Status::Met), "planned": count(Status::Planned),
            "not_planned": count(Status::NotPlanned), "total": lines.len() });
        let mut timing = Vec::new();
        let mut rows = Vec::with_capacity(lines.len());
        for (status, reason, line) in &lines {
            if *status != Status::Met {
                timing.extend(land.timing(target, line, &leaving));
            }
            let confirmed: Vec<Value> = line
                .initiatives
                .iter()
                .map(|i| match land.live_initiative(*i) {
                    Some(e) => {
                        let mut v = element_ref(e);
                        v["start"] = json!(e.start);
                        v["end"] = json!(e.end);
                        v
                    }
                    None => json!({ "id": i, "name": "", "core_type": null, "gone": true }),
                })
                .collect();
            rows.push(json!({
                "line": line.id,
                "name": shown(line),
                "outcome": line.outcome,
                "item": line.item.map(|id| land.item(id, &line.item_name)),
                "proposed": line.proposed,
                "replacement": line.replacement.map(|id| land.item(id, "")),
                "proposed_replacement": line.proposed_replacement,
                "status": status.as_str(),
                "reason": reason,
                "initiatives": confirmed,
                "suggestions": if *status == Status::NotPlanned { land.suggestions(line) } else { Vec::new() },
            }));
        }
        let of_lines: BTreeSet<RegisterItemId> = lines
            .iter()
            .filter_map(|(.., l)| l.item)
            .filter(is_element)
            .collect();

        let mut of_stages = BTreeSet::new();
        let stages: Vec<Value> = stages
            .iter()
            .map(|stage| {
                let lines = land.lines_of(stage.id);
                of_stages.extend(lines.iter().filter_map(|l| l.item).filter(is_element));
                json!({ "id": stage.id, "name": stage.name, "date": stage.date,
                    "met": lines.iter().filter(|l| land.met(l).0).count(), "total": lines.len() })
            })
            .collect();

        let confirmed: HashSet<RegisterItemId> = land
            .targets
            .values()
            .filter(|t| t.state == TargetState::Agreed)
            .flat_map(|t| land.lines_of(t.id))
            .flat_map(|l| l.initiatives.iter().copied())
            .collect();
        let mut free: Vec<&Element> = self
            .elements
            .iter()
            .filter(|e| land.live_initiative(e.id).is_some() && !confirmed.contains(&e.id))
            .collect();
        by_name(&mut free);
        let unassigned: Vec<Value> = free.into_iter().map(element_ref).collect();

        let of_timing = ids_in(&timing, "/other/id");
        let of_unassigned = ids_in(&unassigned, "/id");
        let figures = vec![
            figure("summary", "Lines", summary, self.drill_ids(&of_lines)),
            figure(
                "lines",
                "Each line",
                capped(rows, &mut truncated),
                self.drill_ids(&of_lines),
            ),
            figure(
                "stages",
                "Stages",
                capped(stages, &mut truncated),
                self.drill_ids(&of_stages),
            ),
            figure(
                "timing",
                "Timing",
                capped(timing, &mut truncated),
                self.drill_ids(&of_timing),
            ),
            figure(
                "unassigned",
                "Initiatives of no agreed target",
                capped(unassigned, &mut truncated),
                self.drill_ids(&of_unassigned),
            ),
        ];
        Ok((figures, truncated))
    }

    /// The `target_view` report: the items of a target with their links, today and on its date.
    // spec: ordin-desktop/components/RegisterService#RGS-TP-17
    pub(super) fn target_view(
        &self,
        id: RegisterItemId,
        context: bool,
    ) -> Result<(Vec<Figure>, bool), RegisterRefusal> {
        use LifecyclePhaseName::{Active, EndOfLife};
        let target = self.target(id)?;
        let land = Landscape::new(self);
        let lines = land.lines_of(id);
        let here = |e: &Element| land.live(e.id).is_some();
        let mut nodes: BTreeMap<String, Node<'_>> = BTreeMap::new();
        // Each replaced element, with the key of what takes its place.
        let mut replaced: BTreeMap<RegisterItemId, String> = BTreeMap::new();

        for line in lines {
            let (status, _) = land.status(line);
            let element = line.item.and_then(|id| land.elements.get(&id).copied());
            let Some(e) = element else { continue };
            let stays = here(e) && !land.reached(e, EndOfLife);
            let (today, in_target) = match line.outcome {
                Outcome::Keep | Outcome::Change => (here(e), true),
                Outcome::Introduce => (status == Status::Met, true),
                Outcome::Replace | Outcome::Retire => (stays, false),
            };
            nodes.insert(
                e.id.to_string(),
                Node {
                    id: Some(e.id),
                    name: &e.name,
                    core_type: e.core_type,
                    line: Some((line, status)),
                    today,
                    target: in_target,
                },
            );
        }
        for line in lines {
            let (status, _) = land.status(line);
            if let (Outcome::Introduce, Some(p)) = (line.outcome, &line.proposed) {
                nodes.insert(
                    format!("line:{}", line.id),
                    proposed_node(p, line, status, status == Status::Met),
                );
            }
            if line.outcome != Outcome::Replace {
                continue;
            }
            let new = line.replacement.and_then(|id| land.elements.get(&id));
            let key = match (new, &line.proposed_replacement) {
                (Some(e), _) => {
                    // An element that is the item of a line of its own keeps that line.
                    nodes.entry(e.id.to_string()).or_insert_with(|| Node {
                        id: Some(e.id),
                        name: &e.name,
                        core_type: e.core_type,
                        line: Some((line, status)),
                        today: here(e) && land.reached(e, Active),
                        target: true,
                    });
                    e.id.to_string()
                }
                (None, Some(p)) => {
                    let key = format!("line:{}:with", line.id);
                    nodes.insert(key.clone(), proposed_node(p, line, status, false));
                    key
                }
                (None, None) => continue,
            };
            replaced.extend(line.item.map(|old| (old, key)));
        }

        // The ends of the relations that lines name, and what the target's elements are linked to.
        let shown = |r: &Relation| {
            VIEW_KINDS.contains(&r.kind.0.as_str())
                && (in_force(r, self.today) || in_force(r, target.date))
        };
        let of_lines: HashSet<RegisterItemId> = nodes.values().filter_map(|n| n.id).collect();
        let named: HashSet<RegisterItemId> = lines.iter().filter_map(|l| l.item).collect();
        let mut around: BTreeSet<RegisterItemId> = BTreeSet::new();
        for r in &self.relations {
            let linked = context && shown(r);
            if named.contains(&r.id) || linked && of_lines.contains(&r.from) {
                around.insert(r.to);
            }
            if named.contains(&r.id) || linked && of_lines.contains(&r.to) {
                around.insert(r.from);
            }
        }
        for e in around.into_iter().filter_map(|id| land.live(id)) {
            nodes.entry(e.id.to_string()).or_insert_with(|| Node {
                id: Some(e.id),
                name: &e.name,
                core_type: e.core_type,
                line: None,
                today: true,
                target: true,
            });
        }

        let mut order: Vec<(&String, &Node<'_>)> = nodes.iter().collect();
        order.sort_by(|a, b| {
            (a.1.line.is_none(), a.1.name, a.0).cmp(&(b.1.line.is_none(), b.1.name, b.0))
        });
        let mut truncated = order.len() > VIEW_NODES;
        order.truncate(VIEW_NODES);
        let kept: HashMap<&str, &Node<'_>> = order.iter().map(|(k, n)| (k.as_str(), *n)).collect();

        let retired: HashSet<RegisterItemId> = lines
            .iter()
            .filter(|l| l.outcome == Outcome::Retire)
            .filter_map(|l| l.item)
            .collect();
        let mut links: Vec<Value> = Vec::new();
        // The links of the target that the register holds, so that none is taken over twice.
        let mut held: HashSet<(String, String, &str)> = HashSet::new();
        let mut leaving: Vec<(&Relation, String, String)> = Vec::new();
        for r in self.relations.iter().filter(|r| shown(r)) {
            let (from, to) = (r.from.to_string(), r.to.to_string());
            let (Some(a), Some(b)) = (nodes.get(&from), nodes.get(&to)) else {
                continue;
            };
            let today = in_force(r, self.today) && a.today && b.today;
            let in_target =
                a.target && b.target && in_force(r, target.date) && !retired.contains(&r.id);
            if today || in_target {
                links.push(
                    json!({ "from": from, "to": to, "kind": r.kind, "relation": r.id,
                    "today": today, "target": in_target, "assumed": false }),
                );
            }
            if today && (replaced.contains_key(&r.from) || replaced.contains_key(&r.to)) {
                leaving.push((r, from.clone(), to.clone()));
            }
            if in_target {
                held.insert((from, to, r.kind.0.as_str()));
            }
        }
        for (r, from, to) in leaving {
            // A replaced end gives way to its replacement; any other has to be in the target itself.
            let end = |id: &RegisterItemId, key: String| match replaced.get(id) {
                Some(new) => Some(new.clone()),
                None => nodes.get(&key).is_some_and(|n| n.target).then_some(key),
            };
            let (Some(from), Some(to)) = (end(&r.from, from), end(&r.to, to)) else {
                continue;
            };
            if from != to && held.insert((from.clone(), to.clone(), r.kind.0.as_str())) {
                links.push(
                    json!({ "from": from, "to": to, "kind": r.kind, "relation": null,
                    "today": false, "target": true, "assumed": true }),
                );
            }
        }
        links.retain(|l| {
            let kept = |end: &str| l[end].as_str().is_some_and(|key| kept.contains_key(key));
            kept("from") && kept("to")
        });
        truncated |= links.len() > VIEW_LINKS;
        links.truncate(VIEW_LINKS);

        let drill: BTreeSet<RegisterItemId> = order.iter().filter_map(|(_, n)| n.id).collect();
        let rows: Vec<Value> = order
            .iter()
            .map(|(key, n)| {
                json!({ "key": key, "id": n.id, "name": n.name, "core_type": n.core_type,
                    "line": n.line.map(|(l, _)| l.id), "outcome": n.line.map(|(l, _)| l.outcome),
                    "status": n.line.map(|(_, s)| s.as_str()),
                    "today": n.today, "target": n.target, "context": n.line.is_none() })
            })
            .collect();
        let drill = self.drill_ids(&drill);
        Ok((
            vec![
                figure("nodes", "Items", json!(rows), drill.clone()),
                figure("links", "Links", json!(links), drill),
            ],
            truncated,
        ))
    }

    /// What the roadmap of one target needs: the initiatives confirmed for its lines and its stages'
    /// lines, and the figure `target`.
    // spec: ordin-desktop/components/RegisterService#RGS-TP-11
    pub(super) fn target_roadmap(
        &self,
        id: RegisterItemId,
    ) -> Result<(HashSet<RegisterItemId>, Figure), RegisterRefusal> {
        let target = self.target(id)?;
        let land = Landscape::new(self);
        let stages = land.stages_of(id);
        let confirmed: HashSet<RegisterItemId> = std::iter::once(id)
            .chain(stages.iter().map(|s| s.id))
            .flat_map(|t| land.lines_of(t))
            .flat_map(|l| l.initiatives.iter().copied())
            .collect();
        let stages: Vec<Value> = stages
            .iter()
            .map(|s| json!({ "id": s.id, "name": s.name, "date": s.date }))
            .collect();
        let drill = self.drill_ids(&confirmed);
        let value = json!({ "id": id, "name": target.name, "date": target.date, "stages": stages });
        Ok((confirmed, figure("target", "Target", value, drill)))
    }

    /// The `pattern_check` report.
    // spec: ordin-desktop/components/RegisterService#RGS-TP-12
    pub(super) fn pattern_check(
        &self,
        pattern: Option<RegisterItemId>,
        application: Option<RegisterItemId>,
    ) -> Result<(Vec<Figure>, bool), RegisterRefusal> {
        let read = Patterns::new(self);
        if pattern.is_some_and(|id| !read.patterns.contains_key(&id))
            || application.is_some_and(|id| {
                read.live
                    .get(&id)
                    .is_none_or(|e| e.core_type != CoreType::Application)
            })
        {
            return Err(RegisterRefusal::NotFound);
        }
        let mut patterns: Vec<&Pattern> = read.patterns.values().copied().collect();
        patterns.retain(|p| {
            p.status == ElementStatus::Active && pattern.is_none_or(|wanted| p.id == wanted)
        });
        patterns.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));

        let mut truncated = false;
        let mut counts: BTreeMap<&str, usize> =
            ["met", "exception", "not_approved", "missing", "not_used"]
                .map(|result| (result, 0))
                .into();
        let mut rows = Vec::new();
        let mut applications = BTreeSet::new();
        for p in patterns {
            let mut followed = read.followed(p.id);
            followed.retain(|(app, _)| application.is_none_or(|wanted| app.id == wanted));
            followed.sort_by(|a, b| (&a.0.name, a.0.id).cmp(&(&b.0.name, b.0.id)));
            for (app, following) in followed {
                for role in read.roles_of(p.id) {
                    let (result, named, exception) = read.result(app, following, role);
                    *counts.entry(result).or_default() += 1;
                    applications.insert(app.id);
                    rows.push(json!({
                        "pattern": { "id": p.id, "name": p.name },
                        "application": element_ref(app),
                        "following": following.id,
                        "role": { "id": role.id, "name": role.name, "required": role.required,
                            "expects": role.expects },
                        "result": result,
                        "elements": named.into_iter().map(element_ref).collect::<Vec<_>>(),
                        "exception": exception
                            .map(|e| json!({ "id": e.id, "reason": e.reason, "ends_on": e.ends_on })),
                    }));
                }
            }
        }
        let drill = self.drill_ids(&applications);
        Ok((
            vec![
                figure(
                    "rows",
                    "Each role",
                    capped(rows, &mut truncated),
                    drill.clone(),
                ),
                figure("summary", "Results", json!(counts), drill),
            ],
            truncated,
        ))
    }
    /// The ids of the elements a check keeps; None keeps every one.
    // spec: ordin-desktop/components/RegisterService#RGS-AP-10
    fn kept_by(&self, within: Within) -> Result<Option<HashSet<RegisterItemId>>, RegisterRefusal> {
        let live = |id: RegisterItemId| {
            let mut live = self
                .elements
                .iter()
                .filter(|e| e.status != ElementStatus::Archived);
            live.find(|e| e.id == id).ok_or(RegisterRefusal::NotFound)
        };
        Ok(Some(match within {
            Within::Everything => return Ok(None),
            Within::Element(id) => HashSet::from([live(id)?.id]),
            Within::Target(id) => {
                let target = self.target(id)?.id;
                self.planning
                    .iter()
                    .filter_map(|r| match r {
                        PlanningRecord::TargetLine(l) if l.target == target => Some(l),
                        _ => None,
                    })
                    .flat_map(|l| l.item.into_iter().chain(l.replacement))
                    .collect()
            }
            Within::Initiative(id) => {
                if live(id)?.core_type != CoreType::Initiative {
                    return Err(RegisterRefusal::NotFound);
                }
                let over = |r: &Relation| r.valid_to.is_some_and(|to| to < self.today);
                self.relations
                    .iter()
                    .filter(|r| r.kind.0 == "changes" && r.from == id && !over(r))
                    .map(|r| r.to)
                    .collect()
            }
        }))
    }

    /// The `principle_check` report.
    // spec: ordin-desktop/components/RegisterService#RGS-AP-8
    // spec: ordin-desktop/components/RegisterService#RGS-AP-9
    pub(super) fn principle_check(
        &self,
        principle: Option<RegisterItemId>,
        area: Option<PrincipleArea>,
        within: Within,
        results: Option<&[Standing]>,
    ) -> Result<(Vec<Figure>, bool), RegisterRefusal> {
        let kept = self.kept_by(within)?;
        let mut principles: Vec<&Principle> = Vec::new();
        let mut known = false;
        for record in &self.planning {
            let PlanningRecord::Principle(p) = record else {
                continue;
            };
            known |= principle == Some(p.id);
            if p.state == PrincipleState::Agreed
                && !p.applies_to.types.is_empty()
                && principle.is_none_or(|wanted| p.id == wanted)
                && area.is_none_or(|wanted| p.area == wanted)
            {
                principles.push(p);
            }
        }
        if principle.is_some() && !known {
            return Err(RegisterRefusal::NotFound);
        }
        // The areas are declared in the order they are listed in.
        principles
            .sort_by(|a, b| (a.area as u8, &a.name, a.id).cmp(&(b.area as u8, &b.name, b.id)));
        let rank = |id: RegisterItemId| (self.unpublished.contains(&id), id);
        let assessments = by_pair(
            self.planning.iter().filter_map(|r| match r {
                PlanningRecord::PrincipleAssessment(a) => Some(a),
                _ => None,
            }),
            |a| (a.principle, a.element),
            |a| rank(a.id),
        );
        let exceptions = by_pair(
            self.planning.iter().filter_map(|r| match r {
                PlanningRecord::PrincipleException(e) => Some(e),
                _ => None,
            }),
            |e| (e.principle, e.element),
            |e| rank(e.id),
        );
        let elements: Vec<&Element> = self
            .elements
            .iter()
            .filter(|e| e.status != ElementStatus::Archived)
            .filter(|e| kept.as_ref().is_none_or(|kept| kept.contains(&e.id)))
            .collect();
        let patterns = Patterns::new(self);
        let mut met: HashMap<RegisterItemId, HashSet<RegisterItemId>> = HashMap::new();

        let mut truncated = false;
        let mut summary = Vec::with_capacity(principles.len());
        let mut rows = Vec::new();
        let (mut counted, mut shown) = (BTreeSet::new(), BTreeSet::new());
        for p in principles {
            let mut named: Vec<&Pattern> = p
                .patterns
                .iter()
                .filter_map(|id| patterns.patterns.get(id).copied())
                .collect();
            named.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
            for pattern in &named {
                met.entry(pattern.id)
                    .or_insert_with(|| patterns.fully_met(pattern));
            }
            let mut pairs: Vec<Pair<'_>> = Vec::new();
            for element in elements.iter().copied().filter(|e| {
                p.applies_to.types.contains(&e.core_type)
                    && (p.applies_to.tags.is_empty()
                        || e.tags.iter().any(|tag| p.applies_to.tags.contains(tag)))
            }) {
                let key = (p.id, element.id);
                let mut made = assessments.get(&key).into_iter().flatten().copied();
                let (assessment, second) = (made.next(), made.next().map(|a| a.id));
                let exception = exceptions.get(&key).and_then(|e| e.first()).copied();
                let assessed = assessment.map(|a| a.result);
                let standing = Standing::of(p.strength, assessed, exception, self.today);
                let suggestion = (standing == Standing::NotAssessed)
                    .then(|| named.iter().find(|n| met[&n.id].contains(&element.id)))
                    .flatten()
                    .copied();
                pairs.push(Pair {
                    element,
                    standing,
                    assessment,
                    second,
                    exception,
                    suggestion,
                });
            }
            let count = |keep: &dyn Fn(&Pair<'_>) -> bool| pairs.iter().filter(|x| keep(x)).count();
            let of = |standing: Standing| count(&|x| x.standing == standing);
            summary.push(json!({
                "principle": { "id": p.id, "name": p.name, "code": p.code, "area": p.area, "strength": p.strength },
                "follows": of(Standing::Follows),
                "not_relevant": of(Standing::NotRelevant),
                "accepted": of(Standing::Accepted),
                "departs": of(Standing::Departs),
                "departs_explained": of(Standing::DepartsExplained),
                "not_assessed": of(Standing::NotAssessed),
                "total": pairs.len(),
                "by_agent": count(&|x| x.assessment.is_some_and(|a| a.made_by == MadeBy::Agent)),
                "earlier_wording": count(&|x| x.earlier_wording(p)),
                "suggested": count(&|x| x.suggestion.is_some()),
            }));
            counted.extend(pairs.iter().map(|x| x.element.id));
            pairs.retain(|x| results.is_none_or(|wanted| wanted.contains(&x.standing)));
            pairs.sort_by(|a, b| {
                (a.standing, &a.element.name, a.element.id).cmp(&(
                    b.standing,
                    &b.element.name,
                    b.element.id,
                ))
            });
            let room = REPORT_ROWS - rows.len();
            truncated |= pairs.len() > room;
            for x in pairs.iter().take(room) {
                shown.insert(x.element.id);
                rows.push(json!({
                    "principle": { "id": p.id, "name": p.name },
                    "element": element_ref(x.element),
                    "result": x.standing,
                    "assessment": x.assessment.map(|a| json!({ "id": a.id, "result": a.result, "note": a.note,
                        "made_at": a.made_at, "made_by": a.made_by, "earlier_wording": x.earlier_wording(p) })),
                    "exception": x.exception.map(|e| json!({ "id": e.id, "reason": e.reason, "ends_on": e.ends_on,
                        "ended": e.ends_on < self.today, "initiative": e.initiative })),
                    "element_changed_at": self.changed_at.get(&x.element.id).map(|at| Timestamp(*at)),
                    "suggestion": x.suggestion.map(|s| json!({ "pattern": { "id": s.id, "name": s.name } })),
                    "second": x.second,
                }));
            }
        }
        Ok((
            vec![
                figure(
                    "summary",
                    "Principles",
                    json!(summary),
                    self.drill_ids(&counted),
                ),
                figure("rows", "Each element", json!(rows), self.drill_ids(&shown)),
            ],
            truncated,
        ))
    }
}
