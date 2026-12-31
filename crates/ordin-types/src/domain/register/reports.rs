//! The seventeen reports (RegisterService.md *Public Interface* report table and *Internal Logic* 15).
//!
//! Each report is a fixed function over one tier's items: the live elements (not deleted, not
//! archived) and live relations, either as they are now or as of the end of a date. A tier loads its
//! items and calls [`ReportPlan::run`], so both tiers answer the same figures for the same register.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use chrono::{DateTime, Months, NaiveDate, Utc};
use serde_json::{json, Map, Value};

use super::planning::{
    link_name, own_name, principle_title, PlanningKind, PlanningRecord, PrincipleArea,
};
use super::planning_reports::{Standing, Within};
use super::wire::{end_of, Figure, Filter, FilterOp, ReportKey, ReportRequest, SearchRequest};
use super::{
    is_dependency_kind, relation_allowed, rules, CoreType, Criticality, Element, ElementStatus,
    ExtraFieldDecl, FitLevel, LifecyclePhaseName, MaturityLevel, PortfolioQuadrant, RadarRing,
    RegisterRefusal, Relation, SharedRevision, Tier, RELATION_CATALOGUE, WAITS_FOR,
};
use crate::RegisterItemId;

/// The row limit of every report that has one.
pub const REPORT_ROWS: usize = 2_000;
/// The most rows, and the most columns, of the `matrix` report.
pub const MATRIX_SIDE: usize = 200;
/// The most cells of the `matrix` report.
pub const MATRIX_CELLS: usize = 2_000;
/// Whether an element has a value for one field.
type IsFilled = Box<dyn Fn(&Element) -> bool>;
const MAX_STEPS: i64 = 6;

/// The live elements and relations of one moment.
struct Snapshot<'i> {
    elements: BTreeMap<RegisterItemId, &'i Element>,
    relations: &'i [Relation],
}

impl<'i> Snapshot<'i> {
    fn of_type(&self, t: CoreType) -> impl Iterator<Item = &'i Element> + '_ {
        self.elements
            .values()
            .copied()
            .filter(move |e| e.core_type == t)
    }
    fn relations_of<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'i Relation> + 'a {
        self.relations.iter().filter(move |r| {
            r.kind.0 == kind
                && self.elements.contains_key(&r.from)
                && self.elements.contains_key(&r.to)
        })
    }
}

pub(super) fn figure(
    key: impl Into<String>,
    label: impl Into<String>,
    value: Value,
    drill_down: SearchRequest,
) -> Figure {
    Figure {
        key: key.into(),
        label: label.into(),
        value,
        drill_down,
    }
}

/// True when the relation's validity holds `on`.
pub(super) fn in_force(r: &Relation, on: NaiveDate) -> bool {
    r.valid_from.is_none_or(|from| from <= on) && r.valid_to.is_none_or(|to| to >= on)
}

pub(super) fn element_ref(e: &Element) -> Value {
    json!({ "id": e.id, "name": e.name, "core_type": e.core_type })
}

/// An element's value of a core field, or of a declared one named `extra.<key>`; null when it has none.
fn field_value(e: &Element, field: &str) -> Value {
    let body = serde_json::to_value(e).unwrap_or(Value::Null);
    match field.strip_prefix("extra.") {
        Some(key) => body.pointer(&format!("/extra/{key}/value")),
        None => body.get(field),
    }
    .cloned()
    .unwrap_or(Value::Null)
}

/// The parameters a report takes; anything else is `RGS_REPORT_PARAM` at its name.
fn only(params: &Map<String, Value>, allowed: &[&str]) -> Result<(), RegisterRefusal> {
    match params.keys().find(|k| !allowed.contains(&k.as_str())) {
        Some(unknown) => Err(RegisterRefusal::param(unknown)),
        None => Ok(()),
    }
}

fn date_param(
    params: &Map<String, Value>,
    name: &str,
) -> Result<Option<NaiveDate>, RegisterRefusal> {
    match params.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => serde_json::from_value(v.clone())
            .map(Some)
            .map_err(|_| RegisterRefusal::param(name)),
    }
}

fn id_param(
    params: &Map<String, Value>,
    name: &str,
) -> Result<Option<RegisterItemId>, RegisterRefusal> {
    match params.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => serde_json::from_value(v.clone())
            .map(Some)
            .map_err(|_| RegisterRefusal::param(name)),
    }
}

/// A parameter of a fixed set of words, or a list of them.
fn word_param<T: serde::de::DeserializeOwned>(
    params: &Map<String, Value>,
    name: &str,
) -> Result<Option<T>, RegisterRefusal> {
    match params.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => serde_json::from_value(v.clone())
            .map(Some)
            .map_err(|_| RegisterRefusal::param(name)),
    }
}

fn int_param(
    params: &Map<String, Value>,
    name: &str,
    range: std::ops::RangeInclusive<i64>,
) -> Result<Option<i64>, RegisterRefusal> {
    match params.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_i64()
            .filter(|n| range.contains(n))
            .map(Some)
            .ok_or_else(|| RegisterRefusal::param(name)),
    }
}

fn round1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

/// One recorded version of an element, with the interval it was current in.
#[derive(Debug, Clone)]
pub struct RecordedVersion {
    pub element: Element,
    pub recorded_at: DateTime<Utc>,
    /// None for the current version.
    pub recorded_to: Option<DateTime<Utc>>,
}

/// One recorded version of a relation, with the interval it was current in.
#[derive(Debug, Clone)]
pub struct RecordedRelation {
    pub relation: Relation,
    pub recorded_at: DateTime<Utc>,
    /// None for the current version.
    pub recorded_to: Option<DateTime<Utc>>,
}

/// True when a version recorded from `from` to `to` was the current one at `at`.
fn current_at(from: DateTime<Utc>, to: Option<DateTime<Utc>>, at: DateTime<Utc>) -> bool {
    from <= at && to.is_none_or(|to| to > at)
}

/// One element or relation that differs between two shared revisions: its body at each of them, `None`
/// where it did not exist or was deleted.
#[derive(Debug, Clone)]
pub struct ItemDifference {
    pub id: RegisterItemId,
    pub item_kind: String,
    pub before: Option<Value>,
    pub after: Option<Value>,
}

/// What a report reads. The tier fills what [`ReportPlan`] asks for.
#[derive(Debug, Clone)]
pub struct ReportInputs {
    pub tier: Tier,
    pub today: NaiveDate,
    /// Every element that is not deleted, archived ones included.
    pub elements: Vec<Element>,
    /// Every relation that is not deleted.
    pub relations: Vec<Relation>,
    pub declarations: Vec<ExtraFieldDecl>,
    /// Every version of the elements of [`ReportPlan::versions_of`], ordered by `recorded_at`.
    pub versions: Vec<RecordedVersion>,
    /// Every version of the relations of [`ReportPlan::relation_versions_of`].
    pub relation_versions: Vec<RecordedRelation>,
    /// The items of [`ReportPlan::changes_between`].
    pub differences: Vec<ItemDifference>,
    /// Every live planning record, when [`ReportPlan::reads_planning`] says so; of the assessments and
    /// exceptions of principles, those of [`ReportPlan::assessments`].
    pub planning: Vec<PlanningRecord>,
    /// The planning records of this tier that were never published; none on the shared tier.
    pub unpublished: HashSet<RegisterItemId>,
    /// When each element's newest version was written, when [`ReportPlan::reads_changed_at`] says so.
    pub changed_at: HashMap<RegisterItemId, DateTime<Utc>>,
}

/// The assessments and exceptions of principles a report reads. They may be thousands, so a tier loads
/// no others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Assessments {
    None,
    Of(RegisterItemId),
    All,
}

/// A report whose parameters have been checked.
#[derive(Debug, Clone)]
pub struct ReportPlan(Plan);

#[derive(Debug, Clone)]
enum Plan {
    Inventory,
    Completeness,
    Changes {
        from: SharedRevision,
        to: SharedRevision,
    },
    LifecycleHorizon {
        months: i64,
    },
    Landscape {
        colour_by: Option<Value>,
    },
    Radar {
        as_of: NaiveDate,
        compare_to: Option<NaiveDate>,
        /// A technical stack: only the components it groups.
        family: Option<RegisterItemId>,
    },
    Roadmap {
        from: NaiveDate,
        to: NaiveDate,
        objectives: Option<Vec<RegisterItemId>>,
        target: Option<RegisterItemId>,
    },
    MaturityGap,
    DependencyImpact {
        /// None starts from the element most others depend on.
        id: Option<RegisterItemId>,
        steps: usize,
    },
    Duplication,
    TechnologyOverlap,
    Portfolio {
        as_of: NaiveDate,
    },
    Matrix {
        rows: CoreType,
        columns: CoreType,
        /// In catalogue order.
        kinds: Vec<&'static str>,
        cell: Option<Value>,
    },
    TargetGap {
        target: RegisterItemId,
    },
    PatternCheck {
        pattern: Option<RegisterItemId>,
        application: Option<RegisterItemId>,
    },
    TargetView {
        target: RegisterItemId,
        /// With what the target's items are linked to.
        context: bool,
    },
    PrincipleCheck {
        principle: Option<RegisterItemId>,
        area: Option<PrincipleArea>,
        within: Within,
        results: Option<Vec<Standing>>,
    },
}

/// The kinds a matrix may show, in catalogue order: those from a row to a column and, between two
/// types, those from a column to a row.
fn matrix_kinds(rows: CoreType, columns: CoreType) -> Vec<&'static str> {
    let mut kinds: Vec<&'static str> = Vec::new();
    for (kind, _, _) in RELATION_CATALOGUE {
        let joins = relation_allowed(kind, rows, columns) || relation_allowed(kind, columns, rows);
        if joins && !kinds.contains(kind) {
            kinds.push(kind);
        }
    }
    kinds
}

impl ReportPlan {
    /// Checks the parameters against the report table; one it does not take is `RGS_REPORT_PARAM`.
    // spec: ordin-desktop/components/RegisterService#RGS_REPORT_PARAM
    pub fn parse(req: &ReportRequest, today: NaiveDate) -> Result<ReportPlan, RegisterRefusal> {
        let p = &req.params;
        Ok(ReportPlan(match req.key {
            ReportKey::Inventory => {
                only(p, &[])?;
                Plan::Inventory
            }
            ReportKey::Completeness => {
                only(p, &[])?;
                Plan::Completeness
            }
            ReportKey::Changes => {
                only(p, &["from", "to"])?;
                // The changes between two shared revisions exist only on the shared tier.
                if req.tier == Tier::Local {
                    return Err(RegisterRefusal::param("tier"));
                }
                let revision = |name: &str| {
                    int_param(p, name, 0..=i64::MAX)?.ok_or_else(|| RegisterRefusal::param(name))
                };
                let (from, to) = (revision("from")?, revision("to")?);
                if from >= to {
                    return Err(RegisterRefusal::param("to"));
                }
                Plan::Changes {
                    from: SharedRevision(from),
                    to: SharedRevision(to),
                }
            }
            ReportKey::LifecycleHorizon => {
                only(p, &["months"])?;
                Plan::LifecycleHorizon {
                    months: int_param(p, "months", 1..=60)?
                        .ok_or_else(|| RegisterRefusal::param("months"))?,
                }
            }
            ReportKey::Landscape => {
                only(p, &["colour_by"])?;
                Plan::Landscape {
                    colour_by: p.get("colour_by").cloned(),
                }
            }
            ReportKey::Radar => {
                only(p, &["as_of", "compare_to", "family"])?;
                let as_of = date_param(p, "as_of")?.unwrap_or(today);
                let compare_to = date_param(p, "compare_to")?;
                if compare_to.is_some_and(|c| c >= as_of) {
                    return Err(RegisterRefusal::param("compare_to"));
                }
                Plan::Radar {
                    as_of,
                    compare_to,
                    family: id_param(p, "family")?,
                }
            }
            ReportKey::Roadmap => {
                only(p, &["from", "to", "objectives", "target"])?;
                let from = date_param(p, "from")?.ok_or_else(|| RegisterRefusal::param("from"))?;
                let to = date_param(p, "to")?.ok_or_else(|| RegisterRefusal::param("to"))?;
                if from > to {
                    return Err(RegisterRefusal::param("to"));
                }
                let objectives = match p.get("objectives") {
                    None | Some(Value::Null) => None,
                    Some(v) => Some(
                        serde_json::from_value(v.clone())
                            .map_err(|_| RegisterRefusal::param("objectives"))?,
                    ),
                };
                Plan::Roadmap {
                    from,
                    to,
                    objectives,
                    target: id_param(p, "target")?,
                }
            }
            ReportKey::MaturityGap => {
                only(p, &[])?;
                Plan::MaturityGap
            }
            ReportKey::DependencyImpact => {
                only(p, &["id", "steps"])?;
                Plan::DependencyImpact {
                    id: id_param(p, "id")?,
                    steps: int_param(p, "steps", 1..=MAX_STEPS)?.unwrap_or(MAX_STEPS) as usize,
                }
            }
            ReportKey::Duplication => {
                only(p, &[])?;
                Plan::Duplication
            }
            ReportKey::TechnologyOverlap => {
                only(p, &[])?;
                Plan::TechnologyOverlap
            }
            ReportKey::Portfolio => {
                only(p, &["as_of"])?;
                Plan::Portfolio {
                    as_of: date_param(p, "as_of")?.unwrap_or(today),
                }
            }
            // spec: ordin-desktop/phase-1-analysis#SA-RG-21
            ReportKey::Matrix => {
                only(p, &["rows", "columns", "kinds", "cell"])?;
                let side = |name: &str| {
                    p.get(name)
                        .and_then(|v| serde_json::from_value::<CoreType>(v.clone()).ok())
                        .ok_or_else(|| RegisterRefusal::param(name))
                };
                let (rows, columns) = (side("rows")?, side("columns")?);
                let mut kinds = matrix_kinds(rows, columns);
                let chosen: Vec<String> = match p.get("kinds") {
                    None | Some(Value::Null) => Vec::new(),
                    Some(v) => serde_json::from_value(v.clone())
                        .map_err(|_| RegisterRefusal::param("kinds"))?,
                };
                if chosen.iter().any(|k| !kinds.contains(&k.as_str())) {
                    return Err(RegisterRefusal::param("kinds"));
                }
                // None chosen is every kind, as in `neighbours`.
                if !chosen.is_empty() {
                    kinds.retain(|k| chosen.iter().any(|c| c == k));
                }
                Plan::Matrix {
                    rows,
                    columns,
                    kinds,
                    cell: p.get("cell").cloned(),
                }
            }
            ReportKey::TargetGap => {
                only(p, &["target"])?;
                Plan::TargetGap {
                    target: id_param(p, "target")?
                        .ok_or_else(|| RegisterRefusal::param("target"))?,
                }
            }
            ReportKey::PatternCheck => {
                only(p, &["pattern", "application"])?;
                Plan::PatternCheck {
                    pattern: id_param(p, "pattern")?,
                    application: id_param(p, "application")?,
                }
            }
            ReportKey::TargetView => {
                only(p, &["target", "context"])?;
                Plan::TargetView {
                    target: id_param(p, "target")?
                        .ok_or_else(|| RegisterRefusal::param("target"))?,
                    context: match p.get("context") {
                        None | Some(Value::Null) => true,
                        Some(Value::Bool(context)) => *context,
                        Some(_) => return Err(RegisterRefusal::param("context")),
                    },
                }
            }
            // spec: ordin-desktop/components/RegisterService#RGS-AP-8
            ReportKey::PrincipleCheck => {
                only(
                    p,
                    &[
                        "principle",
                        "area",
                        "element",
                        "target",
                        "initiative",
                        "results",
                    ],
                )?;
                let mut within = Within::Everything;
                for (name, of) in [
                    ("element", Within::Element as fn(RegisterItemId) -> Within),
                    ("target", Within::Target),
                    ("initiative", Within::Initiative),
                ] {
                    let Some(id) = id_param(p, name)? else {
                        continue;
                    };
                    if !matches!(within, Within::Everything) {
                        return Err(RegisterRefusal::param(name));
                    }
                    within = of(id);
                }
                Plan::PrincipleCheck {
                    principle: id_param(p, "principle")?,
                    area: word_param(p, "area")?,
                    within,
                    results: word_param(p, "results")?,
                }
            }
        }))
    }

    /// The core types whose recorded versions the report reads, if it reads any.
    pub fn versions_of(&self) -> &'static [CoreType] {
        match self.0 {
            Plan::Radar { .. } => &[CoreType::ItComponent],
            Plan::MaturityGap => &[CoreType::BusinessCapability],
            Plan::Portfolio { .. } => &[CoreType::Application, CoreType::BusinessCapability],
            _ => &[],
        }
    }

    /// The relation kind whose recorded versions the report reads, if it reads any.
    pub fn relation_versions_of(&self) -> Option<&'static str> {
        match self.0 {
            Plan::Portfolio { .. } => Some("supports"),
            Plan::Radar { .. } => Some("uses"),
            _ => None,
        }
    }

    /// True when the report reads the planning records.
    pub fn reads_planning(&self) -> bool {
        matches!(
            self.0,
            Plan::TargetGap { .. }
                | Plan::TargetView { .. }
                | Plan::PatternCheck { .. }
                | Plan::PrincipleCheck { .. }
                | Plan::Changes { .. }
                | Plan::Roadmap {
                    target: Some(_),
                    ..
                }
        )
    }

    /// The assessments and exceptions of principles the report reads.
    pub fn assessments(&self) -> Assessments {
        match self.0 {
            Plan::PrincipleCheck {
                within: Within::Element(id),
                ..
            } => Assessments::Of(id),
            Plan::PrincipleCheck { .. } | Plan::Changes { .. } => Assessments::All,
            _ => Assessments::None,
        }
    }

    /// True when the report says when each element last changed.
    pub fn reads_changed_at(&self) -> bool {
        matches!(self.0, Plan::PrincipleCheck { .. })
    }

    /// The two revisions the `changes` report compares.
    pub fn changes_between(&self) -> Option<(SharedRevision, SharedRevision)> {
        match self.0 {
            Plan::Changes { from, to } => Some((from, to)),
            _ => None,
        }
    }

    /// The report's figures, and whether it stopped at its row limit.
    pub fn run(&self, inputs: &ReportInputs) -> Result<(Vec<Figure>, bool), RegisterRefusal> {
        match &self.0 {
            Plan::Inventory => Ok((inputs.inventory(), false)),
            Plan::Completeness => Ok((inputs.completeness(), false)),
            Plan::Changes { .. } => Ok(inputs.changes()),
            Plan::LifecycleHorizon { months } => Ok((inputs.lifecycle_horizon(*months), false)),
            Plan::Landscape { colour_by } => inputs.landscape(colour_by.as_ref()),
            Plan::Radar {
                as_of,
                compare_to,
                family,
            } => inputs.radar(*as_of, *compare_to, *family),
            Plan::Roadmap {
                from,
                to,
                objectives,
                target,
            } => {
                let target = target.map(|id| inputs.target_roadmap(id)).transpose()?;
                let only = target.as_ref().map(|(initiatives, _)| initiatives);
                let (mut figures, truncated) =
                    inputs.roadmap(*from, *to, objectives.as_deref(), only);
                figures.extend(target.map(|(_, figure)| figure));
                Ok((figures, truncated))
            }
            Plan::MaturityGap => Ok(inputs.maturity_gap()),
            Plan::DependencyImpact { id, steps } => inputs.dependency_impact(*id, *steps),
            Plan::Duplication => Ok(inputs.duplication()),
            Plan::TechnologyOverlap => Ok(inputs.technology_overlap()),
            Plan::Portfolio { as_of } => Ok(inputs.portfolio(*as_of)),
            Plan::Matrix {
                rows,
                columns,
                kinds,
                cell,
            } => inputs.matrix(*rows, *columns, kinds, cell.as_ref()),
            Plan::TargetGap { target } => inputs.target_gap(*target),
            Plan::PatternCheck {
                pattern,
                application,
            } => inputs.pattern_check(*pattern, *application),
            Plan::TargetView { target, context } => inputs.target_view(*target, *context),
            Plan::PrincipleCheck {
                principle,
                area,
                within,
                results,
            } => inputs.principle_check(*principle, *area, *within, results.as_deref()),
        }
    }
}

impl ReportInputs {
    /// The live, non-archived elements and the live relations between them.
    fn snapshot(&self) -> Snapshot<'_> {
        Snapshot {
            elements: self
                .elements
                .iter()
                .filter(|e| e.status != ElementStatus::Archived)
                .map(|e| (e.id, e))
                .collect(),
            relations: &self.relations,
        }
    }

    /// The elements as of the end of `date`: each one's version whose recorded interval contains that
    /// instant. An item deleted now is left out.
    fn elements_as_of(&self, date: NaiveDate) -> HashMap<RegisterItemId, &Element> {
        let at = end_of(date);
        self.versions
            .iter()
            .filter(|v| current_at(v.recorded_at, v.recorded_to, at))
            .map(|v| &v.element)
            .filter(|e| e.status != ElementStatus::Archived)
            .map(|e| (e.id, e))
            .collect()
    }

    fn drill(&self, types: &[CoreType]) -> SearchRequest {
        let mut search = SearchRequest::all(self.tier);
        search.types = types.to_vec();
        search
    }

    /// A search for exactly these elements.
    pub(super) fn drill_ids<'a>(
        &self,
        ids: impl IntoIterator<Item = &'a RegisterItemId>,
    ) -> SearchRequest {
        let mut search = SearchRequest::all(self.tier);
        let ids: Vec<_> = ids.into_iter().collect();
        // `one_of` takes at least one value, so no element is asked for as an id no element has.
        let (op, value) = if ids.is_empty() {
            (FilterOp::Equals, json!(""))
        } else {
            (FilterOp::OneOf, json!(ids))
        };
        search.filters = vec![Filter {
            field: "id".into(),
            op,
            value,
        }];
        search
    }

    /// The applications that support each capability, each once, in the relations' order.
    fn supporting(snapshot: &Snapshot<'_>) -> HashMap<RegisterItemId, Vec<RegisterItemId>> {
        let mut supporting: HashMap<RegisterItemId, Vec<RegisterItemId>> = HashMap::new();
        for r in snapshot.relations_of("supports") {
            if snapshot.elements[&r.from].core_type == CoreType::Application
                && snapshot.elements[&r.to].core_type == CoreType::BusinessCapability
            {
                let apps = supporting.entry(r.to).or_default();
                if !apps.contains(&r.from) {
                    apps.push(r.from);
                }
            }
        }
        supporting
    }

    /// The `changes` report.
    // Three figures, `added`, `edited` and `deleted`, each with its count and its items; an item is an element
    // or a relation. A field declaration is left out: it has no name or page to open. A planning record is an
    // item too, under its own kind.
    // spec: ordin-desktop/components/RegisterService#RGS-WR-11
    fn changes(&self) -> (Vec<Figure>, bool) {
        let mut rows: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
        let mut truncated = false;
        for (n, d) in self.differences.iter().enumerate() {
            if n >= REPORT_ROWS {
                truncated = true;
                break;
            }
            let what = match (&d.before, &d.after) {
                (None, Some(_)) => "added",
                (Some(before), Some(after)) if before != after => "edited",
                (Some(_), None) => "deleted",
                _ => continue,
            };
            let body = d.after.as_ref().or(d.before.as_ref());
            let field = |name: &str| body.and_then(|b| b.get(name)).cloned();
            let mut row = json!({ "id": d.id, "item_kind": d.item_kind });
            let planning = body
                .filter(|_| PlanningKind::parse(&d.item_kind).is_some())
                .and_then(|b| serde_json::from_value::<PlanningRecord>(b.clone()).ok());
            let fields: &[&str] = match &planning {
                Some(record) => {
                    row["name"] = json!(self.planning_name(record));
                    &["outcome"]
                }
                None => &["name", "core_type", "kind", "from", "to"],
            };
            for name in fields {
                if let Some(value) = field(name) {
                    row[*name] = value;
                }
            }
            rows.entry(what).or_default().push(row);
        }
        let figures = [
            ("added", "Added"),
            ("edited", "Edited"),
            ("deleted", "Deleted"),
        ]
        .into_iter()
        .map(|(key, label)| {
            let rows = rows.remove(key).unwrap_or_default();
            figure(
                key,
                label,
                json!({ "count": rows.len(), "rows": rows }),
                self.drill(&[]),
            )
        })
        .collect();
        (figures, truncated)
    }

    /// The name of a principle, one deleted between the two revisions included.
    fn principle_name(&self, id: RegisterItemId) -> Option<String> {
        let live = self.planning.iter().find(|r| r.id() == id);
        let live = live.and_then(own_name).map(str::to_owned);
        live.or_else(|| {
            let gone = self.differences.iter().find(|d| d.id == id)?;
            let name = gone.before.as_ref()?.get("name")?;
            name.as_str().map(str::to_owned)
        })
    }

    /// A planning record's name: its own, or the name of what it is about.
    fn planning_name(&self, record: &PlanningRecord) -> String {
        if let PlanningRecord::PatternLink(link) = record {
            let named = |id| self.planning.iter().find(|r| r.id() == id);
            return link_name(link, |id| named(id).and_then(own_name).map(str::to_owned));
        }
        // spec: ordin-desktop/components/RegisterService#RGS-AP-11
        if let Some(name) = principle_title(record, |id| self.principle_name(id)) {
            return name;
        }
        if let Some(name) = own_name(record) {
            return name.to_owned();
        }
        let about = record.subject();
        let element = self.elements.iter().find(|e| Some(e.id) == about);
        let role = self.planning.iter().find(|r| Some(r.id()) == about);
        element
            .map(|e| e.name.as_str())
            .or_else(|| role.and_then(own_name))
            .unwrap_or_default()
            .to_owned()
    }

    fn inventory(&self) -> Vec<Figure> {
        let mut counts: BTreeMap<(String, String), u64> = BTreeMap::new();
        for e in &self.elements {
            let status = if e.status == ElementStatus::Active {
                "active"
            } else {
                "archived"
            };
            *counts
                .entry((e.core_type.as_str().to_owned(), status.to_owned()))
                .or_default() += 1;
        }
        CoreType::ALL
            .iter()
            .flat_map(|t| {
                [ElementStatus::Active, ElementStatus::Archived]
                    .into_iter()
                    .map(move |status| (*t, status))
            })
            .map(|(t, status)| {
                let s = if status == ElementStatus::Active {
                    "active"
                } else {
                    "archived"
                };
                let n = counts
                    .get(&(t.as_str().to_owned(), s.to_owned()))
                    .copied()
                    .unwrap_or(0);
                let mut search = self.drill(&[t]);
                search.status = Some(status);
                figure(
                    format!("{}.{s}", t.as_str()),
                    format!("{} {s}", t.as_str()),
                    json!(n),
                    search,
                )
            })
            .collect()
    }

    fn completeness(&self) -> Vec<Figure> {
        let snapshot = self.snapshot();
        let decls = &self.declarations;
        let mut figures = Vec::new();
        for t in CoreType::ALL {
            let elements: Vec<&Element> = snapshot.of_type(t).collect();
            let mut fields: Vec<(&str, IsFilled)> = vec![
                (
                    "description",
                    Box::new(|e: &Element| !e.description.is_empty()),
                ),
                ("lifecycle", Box::new(|e: &Element| !e.lifecycle.is_empty())),
                ("tags", Box::new(|e: &Element| !e.tags.is_empty())),
                ("subtype", Box::new(|e: &Element| e.subtype.is_some())),
                ("owner_note", Box::new(|e: &Element| e.owner_note.is_some())),
                (
                    "criticality",
                    Box::new(|e: &Element| e.criticality != Criticality::None),
                ),
            ];
            if rules::may_have_parent(t) {
                fields.push(("parent", Box::new(|e: &Element| e.parent.is_some())));
            }
            if rules::has_radar(t) {
                fields.push((
                    "radar_ring",
                    Box::new(|e: &Element| e.radar_ring.is_some_and(|r| r != RadarRing::None)),
                ));
                fields.push((
                    "radar_quadrant",
                    Box::new(|e: &Element| {
                        e.radar_quadrant
                            .is_some_and(|q| q != super::RadarQuadrant::None)
                    }),
                ));
            }
            if rules::has_maturity(t) {
                fields.push((
                    "maturity_current",
                    Box::new(|e: &Element| e.maturity_current.is_some()),
                ));
                fields.push((
                    "maturity_target",
                    Box::new(|e: &Element| e.maturity_target.is_some()),
                ));
            }
            if rules::has_fit(t) {
                fields.push((
                    "business_fit",
                    Box::new(|e: &Element| e.business_fit.is_some()),
                ));
                fields.push((
                    "technical_fit",
                    Box::new(|e: &Element| e.technical_fit.is_some()),
                ));
            }
            if rules::has_dates(t) {
                fields.push(("start", Box::new(|e: &Element| e.start.is_some())));
                fields.push(("end", Box::new(|e: &Element| e.end.is_some())));
            }
            for decl in decls.iter().filter(|d| d.core_type == t) {
                let key = decl.key.clone();
                fields.push((
                    "extra",
                    Box::new(move |e: &Element| e.extra.contains_key(&key)),
                ));
                let set = elements
                    .iter()
                    .filter(|e| e.extra.contains_key(&decl.key))
                    .count();
                let share = if elements.is_empty() {
                    0.0
                } else {
                    set as f64 / elements.len() as f64
                };
                figures.push(figure(
                    format!("{}.extra.{}", t.as_str(), decl.key.0),
                    decl.label.clone(),
                    json!(round2(share)),
                    self.drill(&[t]),
                ));
            }
            for (name, has) in fields.iter().filter(|(n, _)| *n != "extra") {
                let set = elements.iter().filter(|e| has(e)).count();
                let share = if elements.is_empty() {
                    0.0
                } else {
                    set as f64 / elements.len() as f64
                };
                figures.push(figure(
                    format!("{}.{name}", t.as_str()),
                    format!("{} {name}", t.as_str()),
                    json!(round2(share)),
                    self.drill(&[t]),
                ));
            }
        }
        figures
    }

    fn lifecycle_horizon(&self, months: i64) -> Vec<Figure> {
        let today = self.today;
        let horizon = today
            .checked_add_months(Months::new(months as u32))
            .unwrap_or(today);
        let snapshot = self.snapshot();
        let mut figures = Vec::new();
        for phase in [LifecyclePhaseName::PhaseOut, LifecyclePhaseName::EndOfLife] {
            let rows: Vec<Value> = snapshot
                .elements
                .values()
                .filter_map(|e| {
                    e.lifecycle
                        .iter()
                        .find(|p| p.phase == phase && p.start >= today && p.start <= horizon)
                        .map(|p| {
                            let mut v = element_ref(e);
                            v["start"] = json!(p.start);
                            v
                        })
                })
                .collect();
            let mut search = SearchRequest::all(self.tier);
            search.filters = vec![
                Filter {
                    field: format!("lifecycle.{}", phase.as_str()),
                    op: FilterOp::After,
                    value: json!(today.pred_opt().unwrap_or(today)),
                },
                Filter {
                    field: format!("lifecycle.{}", phase.as_str()),
                    op: FilterOp::Before,
                    value: json!(horizon.succ_opt().unwrap_or(horizon)),
                },
            ];
            figures.push(figure(
                phase.as_str(),
                phase.as_str(),
                json!({ "count": rows.len(), "elements": rows }),
                search,
            ));
        }
        figures
    }

    fn landscape(&self, colour_by: Option<&Value>) -> Result<(Vec<Figure>, bool), RegisterRefusal> {
        let colour_by = match colour_by {
            None | Some(Value::Null) => "field:criticality".to_owned(),
            Some(Value::String(s)) => s.clone(),
            Some(_) => return Err(RegisterRefusal::param("colour_by")),
        };
        let decls = &self.declarations;
        if let Some(field) = colour_by.strip_prefix("field:") {
            let core = rules::CORE_FIELDS.iter().any(|(name, _)| *name == field);
            let extra = field.strip_prefix("extra.").is_some_and(|k| {
                decls
                    .iter()
                    .any(|d| d.core_type == CoreType::BusinessCapability && d.key.0 == k)
            });
            if !core && !extra {
                return Err(RegisterRefusal::param("colour_by"));
            }
        } else if !matches!(
            colour_by.as_str(),
            "application_count" | "it_component_count" | "maturity_gap"
        ) {
            return Err(RegisterRefusal::param("colour_by"));
        }
        let snapshot = self.snapshot();
        let supporting = Self::supporting(&snapshot);
        let mut uses: HashMap<RegisterItemId, HashSet<RegisterItemId>> = HashMap::new();
        for r in snapshot.relations_of("uses") {
            uses.entry(r.from).or_default().insert(r.to);
        }
        let caps: Vec<&Element> = snapshot.of_type(CoreType::BusinessCapability).collect();
        let levels = levels(&caps);
        let mut figures = Vec::new();
        let mut truncated = false;
        for cap in caps {
            if figures.len() >= REPORT_ROWS {
                truncated = true;
                break;
            }
            let apps = supporting.get(&cap.id).cloned().unwrap_or_default();
            let mut behind = self.drill_ids(&apps);
            let value = match colour_by.as_str() {
                "application_count" => json!(apps.len()),
                "it_component_count" => {
                    let comps: BTreeSet<&RegisterItemId> =
                        apps.iter().filter_map(|a| uses.get(a)).flatten().collect();
                    behind = self.drill_ids(comps.iter().copied());
                    json!(comps.len())
                }
                "maturity_gap" => gap(cap).map_or(Value::Null, |g| json!(g)),
                field => field_value(cap, field.trim_start_matches("field:")),
            };
            let applications: Vec<Value> = apps
                .iter()
                .filter_map(|a| snapshot.elements.get(a).copied())
                .map(element_ref)
                .collect();
            figures.push(figure(
                cap.id.to_string(),
                cap.name.clone(),
                json!({ "parent": cap.parent, "level": levels.get(&cap.id), "applications": applications, "value": value }),
                behind,
            ));
        }
        Ok((figures, truncated))
    }

    /// The `radar` report: every component, or those one technical stack groups today. A component no
    /// application used at `as_of` is marked, so one still being assessed can be told from one in use.
    // spec: ordin-desktop/components/RegisterService#RGS-RV-1
    fn radar(
        &self,
        as_of: NaiveDate,
        compare_to: Option<NaiveDate>,
        family: Option<RegisterItemId>,
    ) -> Result<(Vec<Figure>, bool), RegisterRefusal> {
        let snapshot = self.snapshot();
        let mut families: Vec<&Element> = snapshot.of_type(CoreType::TechnicalStack).collect();
        by_name(&mut families);
        if family.is_some_and(|f| !families.iter().any(|e| e.id == f)) {
            return Err(RegisterRefusal::NotFound);
        }
        let members = |stack: RegisterItemId| -> HashSet<RegisterItemId> {
            snapshot
                .relations_of("groups")
                .filter(|r| r.from == stack)
                .map(|r| r.to)
                .collect()
        };
        let inside = family.map(members);
        let at = end_of(as_of);
        let in_use: HashSet<RegisterItemId> = self
            .relation_versions
            .iter()
            .filter(|v| current_at(v.recorded_at, v.recorded_to, at))
            .filter(|v| v.relation.kind.0 == "uses")
            .map(|v| v.relation.to)
            .collect();
        let now = self.elements_as_of(as_of);
        let before = compare_to.map(|date| self.elements_as_of(date));
        let mut placed: BTreeMap<(String, String), Vec<Value>> = BTreeMap::new();
        let mut ring_none = 0u64;
        let mut count = 0usize;
        let mut truncated = false;
        let mut sorted: Vec<&Element> = now
            .values()
            .copied()
            .filter(|e| inside.as_ref().is_none_or(|ids| ids.contains(&e.id)))
            .collect();
        sorted.sort_by_key(|e| e.id);
        for e in sorted {
            let ring = e.radar_ring.unwrap_or_default();
            let Some(distance) = ring.distance() else {
                ring_none += 1;
                continue;
            };
            if count >= REPORT_ROWS {
                truncated = true;
                continue;
            }
            count += 1;
            let quadrant = e.radar_quadrant.unwrap_or_default();
            let mut row = element_ref(e);
            row["in_use"] = json!(in_use.contains(&e.id));
            if let Some(before) = &before {
                let earlier = before
                    .get(&e.id)
                    .and_then(|b| b.radar_ring.unwrap_or_default().distance());
                row["movement"] = json!(match earlier {
                    None => "new",
                    Some(d) if distance < d => "moved_in",
                    Some(d) if distance > d => "moved_out",
                    Some(_) => "unchanged",
                });
            }
            placed
                .entry((quadrant.as_str().to_owned(), ring.as_str().to_owned()))
                .or_default()
                .push(row);
        }
        let mut figures: Vec<Figure> = placed
            .into_iter()
            .map(|((quadrant, ring), rows)| {
                let mut search = self.drill(&[CoreType::ItComponent]);
                search.filters = vec![
                    Filter {
                        field: "radar_quadrant".into(),
                        op: FilterOp::Equals,
                        value: json!(quadrant),
                    },
                    Filter {
                        field: "radar_ring".into(),
                        op: FilterOp::Equals,
                        value: json!(ring),
                    },
                ];
                figure(
                    format!("{quadrant}.{ring}"),
                    format!("{quadrant} {ring}"),
                    json!(rows),
                    search,
                )
            })
            .collect();
        let mut search = self.drill(&[CoreType::ItComponent]);
        search.filters = vec![Filter {
            field: "radar_ring".into(),
            op: FilterOp::Equals,
            value: json!("none"),
        }];
        figures.push(figure("ring_none", "ring none", json!(ring_none), search));
        let listed: Vec<Value> = families
            .iter()
            .map(|f| {
                let mut v = element_ref(f);
                v["count"] = json!(members(f.id).len());
                v
            })
            .collect();
        figures.push(figure(
            "families",
            "Technology families",
            json!(listed),
            self.drill(&[CoreType::TechnicalStack]),
        ));
        Ok((figures, truncated))
    }

    /// What an initiative of the roadmap waits for, by name.
    // spec: ordin-desktop/components/RegisterService#RGS-TP-16
    fn waits_for(
        &self,
        snapshot: &Snapshot<'_>,
        initiative: &Element,
        drawn: &HashSet<RegisterItemId>,
    ) -> Vec<Value> {
        let mut others: Vec<(&Element, RegisterItemId)> = snapshot
            .relations_of(WAITS_FOR)
            .filter(|r| r.from == initiative.id && in_force(r, self.today))
            .map(|r| (snapshot.elements[&r.to], r.id))
            .collect();
        others.sort_by(|a, b| (&a.0.name, a.0.id).cmp(&(&b.0.name, b.0.id)));
        others
            .into_iter()
            .map(|(other, relation)| {
                let clash = match (initiative.start, other.end) {
                    (_, None) => Some("undated"),
                    (Some(start), Some(end)) if start < end => Some("starts_early"),
                    _ => None,
                };
                json!({ "relation": relation, "id": other.id, "name": other.name, "start": other.start,
                    "end": other.end, "drawn": drawn.contains(&other.id), "clash": clash })
            })
            .collect()
    }

    fn roadmap(
        &self,
        from: NaiveDate,
        to: NaiveDate,
        objectives: Option<&[RegisterItemId]>,
        only: Option<&HashSet<RegisterItemId>>,
    ) -> (Vec<Figure>, bool) {
        let snapshot = self.snapshot();
        let mut under: BTreeMap<Option<RegisterItemId>, Vec<&Element>> = BTreeMap::new();
        let mut undated = Vec::new();
        let mut rows = 0usize;
        let mut truncated = false;
        for initiative in snapshot.of_type(CoreType::Initiative) {
            if only.is_some_and(|only| !only.contains(&initiative.id)) {
                continue;
            }
            let (Some(start), Some(end)) = (initiative.start, initiative.end) else {
                undated.push(element_ref(initiative));
                continue;
            };
            if start > to || end < from {
                continue;
            }
            let goals: Vec<RegisterItemId> = snapshot
                .relations_of("contributes_to")
                .filter(|r| {
                    r.from == initiative.id
                        && snapshot.elements[&r.to].core_type == CoreType::Objective
                })
                .map(|r| r.to)
                .collect();
            if goals.is_empty() {
                under.entry(None).or_default().push(initiative);
            }
            for goal in goals {
                under.entry(Some(goal)).or_default().push(initiative);
            }
        }
        if let Some(wanted) = objectives {
            under.retain(|objective, _| objective.is_some_and(|o| wanted.contains(&o)));
        }
        let drawn: HashSet<RegisterItemId> = under
            .values()
            .flatten()
            .take(REPORT_ROWS)
            .map(|i| i.id)
            .collect();
        let mut figures = Vec::new();
        for (objective, initiatives) in under {
            let mut listed = Vec::new();
            for initiative in initiatives {
                if rows >= REPORT_ROWS {
                    truncated = true;
                    break;
                }
                rows += 1;
                let changed: Vec<&Element> = snapshot
                    .relations_of("changes")
                    .filter(|r| r.from == initiative.id)
                    .filter_map(|r| snapshot.elements.get(&r.to).copied())
                    .collect();
                let ids: HashSet<RegisterItemId> = changed.iter().map(|e| e.id).collect();
                let phase_start = |e: &Element, phase: LifecyclePhaseName| {
                    e.lifecycle
                        .iter()
                        .find(|p| p.phase == phase)
                        .map(|p| p.start)
                };
                let replaces: Vec<Value> = snapshot
                    .relations_of("replaces")
                    .filter(|r| ids.contains(&r.from) && ids.contains(&r.to))
                    .map(|r| {
                        let new = &snapshot.elements[&r.from];
                        let old = &snapshot.elements[&r.to];
                        json!({ "relation": r.id, "new": new.id, "old": old.id,
                                "old_phase_out": phase_start(old, LifecyclePhaseName::PhaseOut),
                                "new_phase_in": phase_start(new, LifecyclePhaseName::PhaseIn) })
                    })
                    .collect();
                let elements: Vec<Value> = changed
                    .iter()
                    .map(|e| {
                        let mut v = element_ref(e);
                        v["lifecycle"] = json!(e.lifecycle);
                        v
                    })
                    .collect();
                let mut v = element_ref(initiative);
                v["start"] = json!(initiative.start);
                v["end"] = json!(initiative.end);
                v["elements"] = json!(elements);
                v["replaces"] = json!(replaces);
                v["waits_for"] = json!(self.waits_for(&snapshot, initiative, &drawn));
                listed.push(v);
            }
            let (key, label) = match objective {
                Some(o) => (
                    o.to_string(),
                    snapshot
                        .elements
                        .get(&o)
                        .map_or_else(String::new, |e| e.name.clone()),
                ),
                None => ("no_objective".to_owned(), "No objective".to_owned()),
            };
            figures.push(figure(
                key,
                label,
                json!({ "objective": objective, "initiatives": listed }),
                self.drill(&[CoreType::Initiative]),
            ));
        }
        figures.push(figure(
            "undated",
            "Undated",
            json!(undated),
            self.drill(&[CoreType::Initiative]),
        ));
        (figures, truncated)
    }

    fn maturity_gap(&self) -> (Vec<Figure>, bool) {
        let snapshot = self.snapshot();
        let caps: Vec<&Element> = snapshot.of_type(CoreType::BusinessCapability).collect();
        let levels = levels(&caps);
        let mut figures = Vec::new();
        let mut not_assessed = Vec::new();
        let mut per_level: BTreeMap<usize, (Vec<f64>, Vec<f64>)> = BTreeMap::new();
        let mut truncated = false;
        for cap in &caps {
            let Some(current) = cap.maturity_current else {
                let mut v = element_ref(cap);
                v["parent"] = json!(cap.parent);
                v["level"] = json!(levels.get(&cap.id));
                not_assessed.push(v);
                continue;
            };
            if figures.len() >= REPORT_ROWS {
                truncated = true;
                continue;
            }
            let level = levels.get(&cap.id).copied().unwrap_or(0);
            let entry = per_level.entry(level).or_default();
            entry.0.push(f64::from(current.score()));
            let g = gap(cap);
            if let Some(g) = g {
                entry.1.push(f64::from(g));
            }
            let trend = self.maturity_trend(cap.id);
            figures.push(figure(
                cap.id.to_string(),
                cap.name.clone(),
                json!({ "maturity_current": current, "maturity_target": cap.maturity_target, "gap": g,
                        "maturity_assessed_on": cap.maturity_assessed_on, "level": level, "parent": cap.parent,
                        "trend": trend }),
                self.drill(&[CoreType::BusinessCapability]),
            ));
        }
        let max_level = levels.values().copied().max().unwrap_or(0);
        let averages: Vec<Value> = (0..=max_level)
            .map(|level| {
                let (current, gaps) = per_level.get(&level).cloned().unwrap_or_default();
                let avg = |xs: &[f64]| if xs.is_empty() { Value::Null } else { json!(round1(xs.iter().sum::<f64>() / xs.len() as f64)) };
                json!({ "level": level, "average_current": avg(&current), "average_gap": avg(&gaps) })
            })
            .collect();
        figures.push(figure(
            "levels",
            "Averages per level",
            json!(averages),
            self.drill(&[CoreType::BusinessCapability]),
        ));
        let mut search = self.drill(&[CoreType::BusinessCapability]);
        search.filters.clear();
        figures.push(figure(
            "not_assessed",
            "Not assessed",
            json!(not_assessed),
            search,
        ));
        (figures, truncated)
    }

    /// One point per version whose `maturity_current` is set and differs from the previous version's.
    fn maturity_trend(&self, id: RegisterItemId) -> Vec<Value> {
        let mut points = Vec::new();
        let mut previous: Option<MaturityLevel> = None;
        for version in self.versions.iter().filter(|v| v.element.id == id) {
            let level = version.element.maturity_current;
            if level.is_some() && previous != level {
                points.push(json!({ "date": version.recorded_at.date_naive(), "maturity": level }));
            }
            previous = level;
        }
        points
    }

    fn dependency_impact(
        &self,
        id: Option<RegisterItemId>,
        steps: usize,
    ) -> Result<(Vec<Figure>, bool), RegisterRefusal> {
        if id.is_some_and(|id| !self.elements.iter().any(|e| e.id == id)) {
            return Err(RegisterRefusal::NotFound);
        }
        let snapshot = self.snapshot();
        // (dependent, dependency) for every relation of a dependency kind.
        let mut depends: HashMap<RegisterItemId, Vec<RegisterItemId>> = HashMap::new();
        let mut depended: HashMap<RegisterItemId, Vec<RegisterItemId>> = HashMap::new();
        let mut links: BTreeSet<(RegisterItemId, RegisterItemId, &str)> = BTreeSet::new();
        for r in snapshot
            .relations
            .iter()
            .filter(|r| is_dependency_kind(&r.kind.0))
        {
            let (dependent, dependency) = if r.kind.0 == "consumed_by" {
                (r.to, r.from)
            } else {
                (r.from, r.to)
            };
            if snapshot.elements.contains_key(&dependent)
                && snapshot.elements.contains_key(&dependency)
            {
                depends.entry(dependent).or_default().push(dependency);
                depended.entry(dependency).or_default().push(dependent);
                links.insert((dependent, dependency, r.kind.0.as_str()));
            }
        }
        for list in depends.values_mut().chain(depended.values_mut()) {
            list.sort();
            list.dedup();
        }
        // With no element named, the one most others depend on, then the lowest id.
        let start = id.or_else(|| {
            depended
                .iter()
                .max_by(|a, b| a.1.len().cmp(&b.1.len()).then(b.0.cmp(a.0)))
                .map(|(e, _)| *e)
        });
        let Some(id) = start else {
            return Ok((Vec::new(), false));
        };
        let mut truncated = false;
        let mut budget = REPORT_ROWS;
        let downstream = bfs(id, &depends, steps, &mut budget, &mut truncated);
        let upstream = bfs(id, &depended, steps, &mut budget, &mut truncated);
        let mut listed: HashSet<RegisterItemId> = downstream
            .iter()
            .chain(upstream.iter())
            .map(|(e, _)| *e)
            .collect();
        listed.insert(id);
        // Single points of failure: reached downstream from a critical listed element by exactly one
        // path of at most 6 steps inside the listed elements.
        let mut spof: BTreeMap<RegisterItemId, RegisterItemId> = BTreeMap::new();
        let mut critical: Vec<RegisterItemId> = listed
            .iter()
            .copied()
            .filter(|e| {
                snapshot.elements.get(e).is_some_and(|el| {
                    matches!(
                        el.criticality,
                        Criticality::MissionCritical | Criticality::High
                    )
                })
            })
            .collect();
        critical.sort();
        for c in critical {
            for (e, paths) in path_counts(c, &depends, &listed, MAX_STEPS as usize) {
                if paths == 1 && e != c {
                    spof.entry(e).or_insert(c);
                }
            }
        }
        let row = |(e, distance): &(RegisterItemId, usize), direction: &str| {
            let el = &snapshot.elements[e];
            let mut v = element_ref(el);
            v["distance"] = json!(distance);
            v["direction"] = json!(direction);
            v["criticality"] = json!(el.criticality);
            v["single_point_of_failure"] = json!(spof.contains_key(e));
            v
        };
        let down: Vec<Value> = downstream.iter().map(|r| row(r, "downstream")).collect();
        let up: Vec<Value> = upstream.iter().map(|r| row(r, "upstream")).collect();
        let points: Vec<Value> = spof
            .iter()
            .filter_map(|(e, c)| snapshot.elements.get(e).map(|el| (el, c)))
            .map(|(el, c)| {
                let mut v = element_ref(el);
                v["via"] = json!(c);
                v
            })
            .collect();
        links.retain(|(from, to, _)| listed.contains(from) && listed.contains(to));
        truncated |= links.len() > MATRIX_CELLS;
        let drawn: Vec<Value> = links
            .iter()
            .take(MATRIX_CELLS)
            .map(|(from, to, kind)| json!({ "from": from, "to": to, "kind": kind }))
            .collect();
        // An archived element can be asked for by id, and then has nothing on either side.
        let begin = self.elements.iter().find(|e| e.id == id).map(|e| {
            let mut v = element_ref(e);
            v["criticality"] = json!(e.criticality);
            v["single_point_of_failure"] = json!(spof.contains_key(&id));
            v
        });
        let all = SearchRequest::all(self.tier);
        Ok((
            vec![
                figure("start", "Start", json!(begin), self.drill_ids([&id])),
                figure(
                    "links",
                    "Links",
                    json!({ "count": drawn.len(), "links": drawn }),
                    all.clone(),
                ),
                figure(
                    "downstream",
                    "Depends on",
                    json!({ "count": down.len(), "rows": down }),
                    all.clone(),
                ),
                figure(
                    "upstream",
                    "Depended on by",
                    json!({ "count": up.len(), "rows": up }),
                    all.clone(),
                ),
                figure(
                    "single_points_of_failure",
                    "Single points of failure",
                    json!({ "count": points.len(), "rows": points }),
                    all,
                ),
            ],
            truncated,
        ))
    }

    fn duplication(&self) -> (Vec<Figure>, bool) {
        let snapshot = self.snapshot();
        let supporting = Self::supporting(&snapshot);
        let mut ranked: Vec<(&Element, Vec<RegisterItemId>)> = supporting
            .into_iter()
            .filter(|(_, apps)| apps.len() >= 2)
            .filter_map(|(cap, apps)| snapshot.elements.get(&cap).map(|c| (*c, apps)))
            .collect();
        ranked.sort_by(|a, b| {
            b.1.len()
                .cmp(&a.1.len())
                .then_with(|| a.0.name.cmp(&b.0.name))
        });
        let truncated = ranked.len() > REPORT_ROWS;
        ranked.truncate(REPORT_ROWS);
        let figures = ranked
            .into_iter()
            .map(|(cap, apps)| {
                let applications: Vec<Value> = apps
                    .iter()
                    .filter_map(|a| snapshot.elements.get(a).copied())
                    .map(element_ref)
                    .collect();
                figure(
                    cap.id.to_string(),
                    cap.name.clone(),
                    json!({ "count": apps.len(), "applications": applications }),
                    self.drill_ids(&apps),
                )
            })
            .collect();
        (figures, truncated)
    }

    /// The `technology_overlap` report: per capability and technology family, the distinct components of
    /// that family used by the applications supporting the capability. Two or more is an overlap. A
    /// component no technical stack groups counts under the family `none`; one in several, in each.
    // spec: ordin-desktop/components/RegisterService#RGS-RV-3
    fn technology_overlap(&self) -> (Vec<Figure>, bool) {
        let snapshot = self.snapshot();
        let supporting = Self::supporting(&snapshot);
        let mut uses: HashMap<RegisterItemId, BTreeSet<RegisterItemId>> = HashMap::new();
        for r in snapshot.relations_of("uses") {
            uses.entry(r.from).or_default().insert(r.to);
        }
        let mut stacks: HashMap<RegisterItemId, BTreeSet<RegisterItemId>> = HashMap::new();
        for r in snapshot.relations_of("groups") {
            if snapshot.elements[&r.from].core_type == CoreType::TechnicalStack {
                stacks.entry(r.to).or_default().insert(r.from);
            }
        }
        let mut rows: Vec<&Element> = snapshot.of_type(CoreType::BusinessCapability).collect();
        by_name(&mut rows);
        let mut columns: Vec<&Element> = snapshot.of_type(CoreType::TechnicalStack).collect();
        by_name(&mut columns);
        let mut truncated = rows.len() > MATRIX_SIDE || columns.len() > MATRIX_SIDE;
        rows.truncate(MATRIX_SIDE);
        columns.truncate(MATRIX_SIDE);
        let mut cells: Vec<Value> = Vec::new();
        let mut no_family = false;
        'rows: for cap in &rows {
            let components: BTreeSet<RegisterItemId> = supporting
                .get(&cap.id)
                .into_iter()
                .flatten()
                .filter_map(|app| uses.get(app))
                .flatten()
                .copied()
                .collect();
            let mut by_family: BTreeMap<Option<RegisterItemId>, Vec<RegisterItemId>> =
                BTreeMap::new();
            for c in components {
                match stacks.get(&c) {
                    Some(own) => {
                        for stack in own {
                            by_family.entry(Some(*stack)).or_default().push(c);
                        }
                    }
                    None => by_family.entry(None).or_default().push(c),
                }
            }
            for (family, components) in by_family {
                if family.is_some_and(|f| !columns.iter().any(|c| c.id == f)) {
                    continue;
                }
                if cells.len() >= MATRIX_CELLS {
                    truncated = true;
                    break 'rows;
                }
                no_family |= family.is_none();
                let named: Vec<Value> = components
                    .iter()
                    .filter_map(|c| snapshot.elements.get(c).copied())
                    .map(element_ref)
                    .collect();
                cells.push(
                    json!({ "row": cap.id, "column": family, "count": named.len(),
                                   "components": named }),
                );
            }
        }
        let list = |elements: &[&Element]| -> Vec<Value> {
            elements
                .iter()
                .map(|e| {
                    let mut v = element_ref(e);
                    v["parent"] = json!(e.parent);
                    v
                })
                .collect()
        };
        (
            vec![
                figure(
                    "rows",
                    "Capabilities",
                    json!({ "count": rows.len(), "elements": list(&rows) }),
                    self.drill(&[CoreType::BusinessCapability]),
                ),
                figure(
                    "columns",
                    "Technology families",
                    json!({ "count": columns.len(), "elements": list(&columns), "no_family": no_family }),
                    self.drill(&[CoreType::TechnicalStack]),
                ),
                figure(
                    "cells",
                    "Cells",
                    json!({ "count": cells.len(), "cells": cells }),
                    self.drill(&[CoreType::ItComponent]),
                ),
            ],
            truncated,
        )
    }

    /// The `portfolio` report: the four quadrants in order, then the applications not assessed.
    // spec: ordin-desktop/phase-1-analysis#SA-RG-20
    fn portfolio(&self, as_of: NaiveDate) -> (Vec<Figure>, bool) {
        let elements = self.elements_as_of(as_of);
        let at = end_of(as_of);
        let is =
            |id: &RegisterItemId, t: CoreType| elements.get(id).is_some_and(|e| e.core_type == t);
        let mut supports: HashMap<RegisterItemId, HashSet<RegisterItemId>> = HashMap::new();
        for r in self
            .relation_versions
            .iter()
            .filter(|v| current_at(v.recorded_at, v.recorded_to, at))
            .map(|v| &v.relation)
        {
            if r.kind.0 == "supports"
                && is(&r.from, CoreType::Application)
                && is(&r.to, CoreType::BusinessCapability)
            {
                supports.entry(r.from).or_default().insert(r.to);
            }
        }
        let mut placed: BTreeMap<PortfolioQuadrant, Vec<&Element>> = BTreeMap::new();
        let mut not_assessed = Vec::new();
        for e in elements
            .values()
            .copied()
            .filter(|e| e.core_type == CoreType::Application)
        {
            match (e.business_fit, e.technical_fit) {
                (Some(business), Some(technical)) => placed
                    .entry(PortfolioQuadrant::of(business, technical))
                    .or_default()
                    .push(e),
                _ => not_assessed.push(e),
            }
        }
        let row = |e: &Element| {
            let mut v = element_ref(e);
            v["business_fit"] = json!(e.business_fit);
            v["technical_fit"] = json!(e.technical_fit);
            v["criticality"] = json!(e.criticality);
            v["fit_assessed_on"] = json!(e.fit_assessed_on);
            v["capabilities"] = json!(supports.get(&e.id).map_or(0, HashSet::len));
            v
        };
        let mut left = REPORT_ROWS;
        let mut truncated = false;
        // Each count is of every application; the rows stop at the report's limit.
        let mut listed = |mut applications: Vec<&Element>| {
            by_name(&mut applications);
            let count = applications.len();
            truncated |= count > left;
            applications.truncate(left);
            left -= applications.len();
            let rows: Vec<Value> = applications.into_iter().map(row).collect();
            json!({ "count": count, "rows": rows })
        };
        let mut figures = Vec::new();
        for quadrant in PortfolioQuadrant::ALL {
            let value = listed(placed.remove(&quadrant).unwrap_or_default());
            let fits = |high: bool| {
                let levels: Vec<FitLevel> = FitLevel::ALL
                    .into_iter()
                    .filter(|f| f.is_high() == high)
                    .collect();
                json!(levels)
            };
            use PortfolioQuadrant::{Invest, Migrate, Tolerate};
            let mut search = self.drill(&[CoreType::Application]);
            search.filters = vec![
                Filter {
                    field: "business_fit".into(),
                    op: FilterOp::OneOf,
                    value: fits(matches!(quadrant, Invest | Migrate)),
                },
                Filter {
                    field: "technical_fit".into(),
                    op: FilterOp::OneOf,
                    value: fits(matches!(quadrant, Invest | Tolerate)),
                },
            ];
            figures.push(figure(quadrant.as_str(), quadrant.as_str(), value, search));
        }
        figures.push(figure(
            "not_assessed",
            "Not assessed",
            listed(not_assessed),
            self.drill(&[CoreType::Application]),
        ));
        (figures, truncated)
    }

    /// The `matrix` report: its rows, its columns and the cells between them.
    // spec: ordin-desktop/phase-1-analysis#SA-RG-21
    // spec: ordin-desktop/phase-1-analysis#SA-RG-22
    fn matrix(
        &self,
        rows: CoreType,
        columns: CoreType,
        kinds: &[&'static str],
        cell: Option<&Value>,
    ) -> Result<(Vec<Figure>, bool), RegisterRefusal> {
        let field = match cell {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) if s == "relation" => None,
            Some(Value::String(s)) => Some(
                s.strip_prefix("field:")
                    .filter(|field| self.has_field(columns, field))
                    .ok_or_else(|| RegisterRefusal::param("cell"))?,
            ),
            Some(_) => return Err(RegisterRefusal::param("cell")),
        };
        let snapshot = self.snapshot();
        let mut truncated = false;
        let mut side = |t: CoreType| {
            let mut elements: Vec<&Element> = snapshot.of_type(t).collect();
            by_name(&mut elements);
            truncated |= elements.len() > MATRIX_SIDE;
            elements.truncate(MATRIX_SIDE);
            elements
        };
        let (mut row_elements, column_elements) = (side(rows), side(columns));
        let place = |elements: &[&Element]| -> HashMap<RegisterItemId, usize> {
            elements
                .iter()
                .enumerate()
                .map(|(n, e)| (e.id, n))
                .collect()
        };
        let (row_at, column_at) = (place(&row_elements), place(&column_elements));
        // (row, column) → (position of the kind, relation id), so a cell reads in catalogue order.
        let mut joined: BTreeMap<(usize, usize), Vec<(usize, RegisterItemId)>> = BTreeMap::new();
        for r in snapshot.relations {
            let Some(kind) = kinds.iter().position(|k| *k == r.kind.0) else {
                continue;
            };
            let from_row = row_at.get(&r.from).zip(column_at.get(&r.to));
            // Within one type only the row's own relations count, so the matrix reads in one direction.
            let from_column = (rows != columns)
                .then(|| row_at.get(&r.to).zip(column_at.get(&r.from)))
                .flatten();
            if let Some((row, column)) = from_row.or(from_column) {
                joined
                    .entry((*row, *column))
                    .or_default()
                    .push((kind, r.id));
            }
        }
        // The rows filled before the limit are kept whole. A row that was not reached is left out, since
        // its empty cells would read as "not related".
        let cells_cut = joined.len() > MATRIX_CELLS;
        if let Some((first_unfilled, _)) = joined.keys().nth(MATRIX_CELLS).copied() {
            row_elements.truncate(first_unfilled);
            joined.retain(|(row, _), _| *row < first_unfilled);
        }
        let cells: Vec<Value> = joined
            .into_iter()
            .map(|((row, column), mut relations)| {
                relations.sort();
                let ids: Vec<RegisterItemId> = relations.iter().map(|(_, id)| *id).collect();
                let mut names: Vec<&str> = relations.iter().map(|(kind, _)| kinds[*kind]).collect();
                names.dedup();
                let mut v = json!({
                    "row": row_elements[row].id,
                    "column": column_elements[column].id,
                    "kinds": names,
                    "relations": ids,
                });
                if let Some(field) = field {
                    v["value"] = field_value(column_elements[column], field);
                }
                v
            })
            .collect();
        let list = |elements: &[&Element]| {
            let listed: Vec<Value> = elements.iter().map(|e| element_ref(e)).collect();
            json!({ "count": listed.len(), "elements": listed })
        };
        // The choices a reader has beside the chosen ones: the declared fields of the columns' type here,
        // and every kind the catalogue allows between the two types with the cells.
        let mut column_list = list(&column_elements);
        column_list["extra_fields"] = self
            .declarations
            .iter()
            .filter(|d| d.core_type == columns)
            .map(|d| json!({ "key": d.key, "label": d.label }))
            .collect();
        Ok((
            vec![
                figure("rows", "Rows", list(&row_elements), self.drill(&[rows])),
                figure("columns", "Columns", column_list, self.drill(&[columns])),
                figure(
                    "cells",
                    "Cells",
                    json!({ "count": cells.len(), "cells": cells, "truncated": cells_cut,
                            "kinds": matrix_kinds(rows, columns) }),
                    self.drill(&[rows]),
                ),
            ],
            truncated || cells_cut,
        ))
    }

    /// Whether elements of type `t` have the core field, or a declared one named `extra.<key>`.
    fn has_field(&self, t: CoreType, field: &str) -> bool {
        match field.strip_prefix("extra.") {
            Some(key) => self
                .declarations
                .iter()
                .any(|d| d.core_type == t && d.key.0 == key),
            None if field == "parent" => rules::may_have_parent(t),
            None => rules::CORE_FIELDS
                .iter()
                .any(|(name, has)| *name == field && has.is_none_or(|has| has(t))),
        }
    }
}

/// By name, then by id.
fn by_name(elements: &mut [&Element]) {
    elements.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// The gap: target minus current when both are set and the target is higher; 0 when both are set
/// and it is not; none when either is absent.
fn gap(cap: &Element) -> Option<u8> {
    match (cap.maturity_current, cap.maturity_target) {
        (Some(current), Some(target)) => Some(target.score().saturating_sub(current.score())),
        _ => None,
    }
}

/// Level 0 is a capability with no parent (or a parent outside the snapshot), level 1 its children.
fn levels(caps: &[&Element]) -> HashMap<RegisterItemId, usize> {
    let parent: HashMap<RegisterItemId, Option<RegisterItemId>> =
        caps.iter().map(|c| (c.id, c.parent)).collect();
    caps.iter()
        .map(|c| {
            let mut level = 0;
            let mut at = c.parent;
            while let Some(p) = at.filter(|p| parent.contains_key(p)) {
                level += 1;
                if level > caps.len() {
                    break;
                }
                at = parent[&p];
            }
            (c.id, level)
        })
        .collect()
}

/// Breadth-first from `start` along `edges`, each element once at its shortest distance, nearest
/// first then by id, stopping when the shared row budget runs out.
fn bfs(
    start: RegisterItemId,
    edges: &HashMap<RegisterItemId, Vec<RegisterItemId>>,
    steps: usize,
    budget: &mut usize,
    truncated: &mut bool,
) -> Vec<(RegisterItemId, usize)> {
    let mut seen: HashSet<RegisterItemId> = HashSet::from([start]);
    let mut out = Vec::new();
    let mut frontier = vec![start];
    for distance in 1..=steps {
        let mut next: Vec<RegisterItemId> = frontier
            .iter()
            .filter_map(|n| edges.get(n))
            .flatten()
            .copied()
            .filter(|e| !seen.contains(e))
            .collect();
        next.sort();
        next.dedup();
        for e in &next {
            if *budget == 0 {
                *truncated = true;
                return out;
            }
            *budget -= 1;
            seen.insert(*e);
            out.push((*e, distance));
        }
        if next.is_empty() {
            break;
        }
        frontier = next;
    }
    out
}

/// The number of paths (saturating at 2) of 1 to `steps` steps from `from` to each element, along
/// `edges`, inside `inside`.
fn path_counts(
    from: RegisterItemId,
    edges: &HashMap<RegisterItemId, Vec<RegisterItemId>>,
    inside: &HashSet<RegisterItemId>,
    steps: usize,
) -> HashMap<RegisterItemId, u8> {
    let mut total: HashMap<RegisterItemId, u8> = HashMap::new();
    let mut ways: HashMap<RegisterItemId, u8> = HashMap::from([(from, 1)]);
    for _ in 0..steps {
        let mut next: HashMap<RegisterItemId, u8> = HashMap::new();
        for (node, n) in &ways {
            for e in edges
                .get(node)
                .into_iter()
                .flatten()
                .filter(|e| inside.contains(e))
            {
                let slot = next.entry(*e).or_default();
                *slot = slot.saturating_add(*n).min(2);
            }
        }
        for (e, n) in &next {
            let slot = total.entry(*e).or_default();
            *slot = slot.saturating_add(*n).min(2);
        }
        if next.is_empty() {
            break;
        }
        ways = next;
    }
    total
}
