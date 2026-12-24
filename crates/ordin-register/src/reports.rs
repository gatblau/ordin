//! The ten reports (RegisterService.md *Public Interface* report table and *Internal Logic* 15).
//!
//! Each report reads one snapshot of the tier: the live elements (not deleted, not archived) and
//! live relations, either as they are now or as of the end of a date.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{Months, NaiveDate};
use ordin_types::domain::register::{
    is_dependency_kind, CoreType, Criticality, Element, ElementStatus, LifecyclePhaseName,
    MaturityLevel, RadarRing, Relation, Tier,
};
use ordin_types::time::Timestamp;
use ordin_types::RegisterItemId;
use serde_json::{json, Map, Value};

use crate::error::RegisterError;
use crate::model::{
    end_of, Figure, Filter, FilterOp, ReportAnswer, ReportKey, ReportRequest, SearchRequest,
};
use crate::service::{tier_local, RegisterService};
use crate::store;
use crate::validate;

/// The row limit of every report that has one.
pub(crate) const REPORT_ROWS: usize = 2_000;
/// Whether an element has a value for one field.
type IsFilled = Box<dyn Fn(&Element) -> bool>;
const MAX_STEPS: i64 = 6;

/// The live elements and relations of one moment.
pub(crate) struct Snapshot {
    pub elements: BTreeMap<RegisterItemId, Element>,
    pub relations: Vec<Relation>,
}

impl Snapshot {
    fn of_type(&self, t: CoreType) -> impl Iterator<Item = &Element> {
        self.elements.values().filter(move |e| e.core_type == t)
    }
    fn relations_of<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a Relation> + 'a {
        self.relations.iter().filter(move |r| {
            r.kind.0 == kind
                && self.elements.contains_key(&r.from)
                && self.elements.contains_key(&r.to)
        })
    }
}

fn drill(types: &[CoreType]) -> SearchRequest {
    let mut search = SearchRequest::all(Tier::Local);
    search.types = types.to_vec();
    search
}

/// The search request has no filter by id, so a drill-down to a set of elements lists their type.
fn drill_ids(types: &[CoreType], _ids: &[RegisterItemId]) -> SearchRequest {
    drill(types)
}

fn figure(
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

fn element_ref(e: &Element) -> Value {
    json!({ "id": e.id, "name": e.name, "core_type": e.core_type })
}

/// The parameters a report takes; anything else is `RGS_REPORT_PARAM` at its name.
fn only(params: &Map<String, Value>, allowed: &[&str]) -> Result<(), RegisterError> {
    match params.keys().find(|k| !allowed.contains(&k.as_str())) {
        Some(unknown) => Err(RegisterError::param(unknown)),
        None => Ok(()),
    }
}

fn date_param(params: &Map<String, Value>, name: &str) -> Result<Option<NaiveDate>, RegisterError> {
    match params.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => serde_json::from_value(v.clone())
            .map(Some)
            .map_err(|_| RegisterError::param(name)),
    }
}

fn int_param(
    params: &Map<String, Value>,
    name: &str,
    range: std::ops::RangeInclusive<i64>,
) -> Result<Option<i64>, RegisterError> {
    match params.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_i64()
            .filter(|n| range.contains(n))
            .map(Some)
            .ok_or_else(|| RegisterError::param(name)),
    }
}

fn round1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

impl RegisterService {
    /// Internal Logic 15.
    pub async fn report(&self, req: ReportRequest) -> Result<ReportAnswer, RegisterError> {
        tier_local(req.tier)?;
        let p = &req.params;
        let (figures, truncated) = match req.key {
            ReportKey::Inventory => {
                only(p, &[])?;
                (self.inventory().await?, false)
            }
            ReportKey::Completeness => {
                only(p, &[])?;
                (self.completeness().await?, false)
            }
            ReportKey::Changes => {
                // The changes between two shared revisions exist only on the shared tier.
                only(p, &["from", "to"])?;
                return Err(RegisterError::param("tier"));
            }
            ReportKey::LifecycleHorizon => {
                only(p, &["months"])?;
                let months = int_param(p, "months", 1..=60)?
                    .ok_or_else(|| RegisterError::param("months"))?;
                (self.lifecycle_horizon(months).await?, false)
            }
            ReportKey::Landscape => {
                only(p, &["colour_by"])?;
                self.landscape(p.get("colour_by")).await?
            }
            ReportKey::Radar => {
                only(p, &["as_of", "compare_to"])?;
                let as_of = date_param(p, "as_of")?.unwrap_or_else(|| self.today());
                let compare_to = date_param(p, "compare_to")?;
                if compare_to.is_some_and(|c| c >= as_of) {
                    return Err(RegisterError::param("compare_to"));
                }
                self.radar(as_of, compare_to).await?
            }
            ReportKey::Roadmap => {
                only(p, &["from", "to", "objectives"])?;
                let from = date_param(p, "from")?.ok_or_else(|| RegisterError::param("from"))?;
                let to = date_param(p, "to")?.ok_or_else(|| RegisterError::param("to"))?;
                if from > to {
                    return Err(RegisterError::param("to"));
                }
                let objectives: Option<Vec<RegisterItemId>> = match p.get("objectives") {
                    None | Some(Value::Null) => None,
                    Some(v) => Some(
                        serde_json::from_value(v.clone())
                            .map_err(|_| RegisterError::param("objectives"))?,
                    ),
                };
                self.roadmap(from, to, objectives).await?
            }
            ReportKey::MaturityGap => {
                only(p, &[])?;
                self.maturity_gap().await?
            }
            ReportKey::DependencyImpact => {
                only(p, &["id", "steps"])?;
                let id: RegisterItemId = match p.get("id") {
                    Some(v) => {
                        serde_json::from_value(v.clone()).map_err(|_| RegisterError::param("id"))?
                    }
                    None => return Err(RegisterError::param("id")),
                };
                let steps = int_param(p, "steps", 1..=MAX_STEPS)?.unwrap_or(MAX_STEPS);
                self.dependency_impact(id, steps as usize).await?
            }
            ReportKey::Duplication => {
                only(p, &[])?;
                self.duplication().await?
            }
        };
        tracing::info!(
            register.action = "report",
            register.tier = "local",
            "register.read"
        );
        Ok(ReportAnswer {
            tier: Tier::Local,
            revision: None,
            figures,
            truncated,
        })
    }

    /// The live, non-archived elements and the live relations between them, now.
    pub(crate) async fn snapshot_now(&self) -> Result<Snapshot, RegisterError> {
        let rows = store::load_many(&self.inner.pool, "item_kind IN ('element','relation') AND state NOT IN ('deleted','removed') ORDER BY id", &[]).await?;
        let mut elements = BTreeMap::new();
        let mut relations = Vec::new();
        for row in rows {
            if row.item_kind == "element" {
                let e: Element = serde_json::from_str(&row.body)?;
                if e.status != ElementStatus::Archived {
                    elements.insert(e.id, e);
                }
            } else {
                relations.push(serde_json::from_str::<Relation>(&row.body)?);
            }
        }
        Ok(Snapshot {
            elements,
            relations,
        })
    }

    /// The elements of `core_type` as of the end of `date`: each item's version whose recorded
    /// interval contains that instant. An item deleted now is left out.
    async fn elements_as_of(
        &self,
        core_type: CoreType,
        date: NaiveDate,
    ) -> Result<HashMap<RegisterItemId, Element>, RegisterError> {
        let at = Timestamp(end_of(date)).to_wire();
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT v.body FROM register_versions v JOIN register_items i ON i.id = v.item_id \
             WHERE i.item_kind = 'element' AND i.core_type = ? AND i.state NOT IN ('deleted','removed') \
             AND v.recorded_at <= ? AND (v.recorded_to IS NULL OR v.recorded_to > ?)",
        )
        .bind(core_type.as_str())
        .bind(&at)
        .bind(&at)
        .fetch_all(&self.inner.pool)
        .await?;
        let mut out = HashMap::new();
        for (body,) in rows {
            let e: Element = serde_json::from_str(&body)?;
            if e.status != ElementStatus::Archived {
                out.insert(e.id, e);
            }
        }
        Ok(out)
    }

    async fn inventory(&self) -> Result<Vec<Figure>, RegisterError> {
        let rows = store::load_many(
            &self.inner.pool,
            "item_kind = 'element' AND state NOT IN ('deleted','removed')",
            &[],
        )
        .await?;
        let mut counts: BTreeMap<(String, String), u64> = BTreeMap::new();
        for row in rows {
            let e: Element = serde_json::from_str(&row.body)?;
            let status = if e.status == ElementStatus::Active {
                "active"
            } else {
                "archived"
            };
            *counts
                .entry((e.core_type.as_str().to_owned(), status.to_owned()))
                .or_default() += 1;
        }
        Ok(CoreType::ALL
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
                let mut search = drill(&[t]);
                search.status = Some(status);
                figure(
                    format!("{}.{s}", t.as_str()),
                    format!("{} {s}", t.as_str()),
                    json!(n),
                    search,
                )
            })
            .collect())
    }

    async fn completeness(&self) -> Result<Vec<Figure>, RegisterError> {
        let snapshot = self.snapshot_now().await?;
        let decls = self.declarations().await?;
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
            if validate::may_have_parent(t) {
                fields.push(("parent", Box::new(|e: &Element| e.parent.is_some())));
            }
            if validate::has_radar(t) {
                fields.push((
                    "radar_ring",
                    Box::new(|e: &Element| e.radar_ring.is_some_and(|r| r != RadarRing::None)),
                ));
                fields.push((
                    "radar_quadrant",
                    Box::new(|e: &Element| {
                        e.radar_quadrant.is_some_and(|q| {
                            q != ordin_types::domain::register::RadarQuadrant::None
                        })
                    }),
                ));
            }
            if validate::has_maturity(t) {
                fields.push((
                    "maturity_current",
                    Box::new(|e: &Element| e.maturity_current.is_some()),
                ));
                fields.push((
                    "maturity_target",
                    Box::new(|e: &Element| e.maturity_target.is_some()),
                ));
            }
            if validate::has_dates(t) {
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
                    drill(&[t]),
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
                    drill(&[t]),
                ));
            }
        }
        Ok(figures)
    }

    async fn lifecycle_horizon(&self, months: i64) -> Result<Vec<Figure>, RegisterError> {
        let today = self.today();
        let horizon = today
            .checked_add_months(Months::new(months as u32))
            .unwrap_or(today);
        let snapshot = self.snapshot_now().await?;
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
            let mut search = SearchRequest::all(Tier::Local);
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
        Ok(figures)
    }

    async fn landscape(
        &self,
        colour_by: Option<&Value>,
    ) -> Result<(Vec<Figure>, bool), RegisterError> {
        let colour_by = match colour_by {
            None | Some(Value::Null) => "field:criticality".to_owned(),
            Some(Value::String(s)) => s.clone(),
            Some(_) => return Err(RegisterError::param("colour_by")),
        };
        let decls = self.declarations().await?;
        if let Some(field) = colour_by.strip_prefix("field:") {
            let core = validate::CORE_FIELDS.iter().any(|(name, _)| *name == field);
            let extra = field.strip_prefix("extra.").is_some_and(|k| {
                decls
                    .iter()
                    .any(|d| d.core_type == CoreType::BusinessCapability && d.key.0 == k)
            });
            if !core && !extra {
                return Err(RegisterError::param("colour_by"));
            }
        } else if !matches!(
            colour_by.as_str(),
            "application_count" | "it_component_count" | "maturity_gap"
        ) {
            return Err(RegisterError::param("colour_by"));
        }
        let snapshot = self.snapshot_now().await?;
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
            let value = match colour_by.as_str() {
                "application_count" => json!(apps.len()),
                "it_component_count" => {
                    let comps: HashSet<&RegisterItemId> =
                        apps.iter().filter_map(|a| uses.get(a)).flatten().collect();
                    json!(comps.len())
                }
                "maturity_gap" => gap(cap).map_or(Value::Null, |g| json!(g)),
                field => {
                    let field = field.trim_start_matches("field:");
                    let body = serde_json::to_value(cap)?;
                    match field.strip_prefix("extra.") {
                        Some(key) => body["extra"]
                            .get(key)
                            .map_or(Value::Null, |v| v["value"].clone()),
                        None => body.get(field).cloned().unwrap_or(Value::Null),
                    }
                }
            };
            let applications: Vec<Value> = apps
                .iter()
                .filter_map(|a| snapshot.elements.get(a))
                .map(element_ref)
                .collect();
            figures.push(figure(
                cap.id.to_string(),
                cap.name.clone(),
                json!({ "parent": cap.parent, "level": levels.get(&cap.id), "applications": applications, "value": value }),
                drill_ids(&[CoreType::Application], &apps),
            ));
        }
        Ok((figures, truncated))
    }

    async fn radar(
        &self,
        as_of: NaiveDate,
        compare_to: Option<NaiveDate>,
    ) -> Result<(Vec<Figure>, bool), RegisterError> {
        let now = self.elements_as_of(CoreType::ItComponent, as_of).await?;
        let before = match compare_to {
            Some(date) => Some(self.elements_as_of(CoreType::ItComponent, date).await?),
            None => None,
        };
        let mut placed: BTreeMap<(String, String), Vec<Value>> = BTreeMap::new();
        let mut ring_none = 0u64;
        let mut count = 0usize;
        let mut truncated = false;
        let mut sorted: Vec<&Element> = now.values().collect();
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
                let mut search = drill(&[CoreType::ItComponent]);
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
        let mut search = drill(&[CoreType::ItComponent]);
        search.filters = vec![Filter {
            field: "radar_ring".into(),
            op: FilterOp::Equals,
            value: json!("none"),
        }];
        figures.push(figure("ring_none", "ring none", json!(ring_none), search));
        Ok((figures, truncated))
    }

    async fn roadmap(
        &self,
        from: NaiveDate,
        to: NaiveDate,
        objectives: Option<Vec<RegisterItemId>>,
    ) -> Result<(Vec<Figure>, bool), RegisterError> {
        let snapshot = self.snapshot_now().await?;
        let mut under: BTreeMap<Option<RegisterItemId>, Vec<&Element>> = BTreeMap::new();
        let mut undated = Vec::new();
        let mut rows = 0usize;
        let mut truncated = false;
        for initiative in snapshot.of_type(CoreType::Initiative) {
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
        let mut figures = Vec::new();
        for (objective, initiatives) in under {
            if let Some(wanted) = &objectives {
                if !objective.is_some_and(|o| wanted.contains(&o)) {
                    continue;
                }
            }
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
                    .filter_map(|r| snapshot.elements.get(&r.to))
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
                drill(&[CoreType::Initiative]),
            ));
        }
        figures.push(figure(
            "undated",
            "Undated",
            json!(undated),
            drill(&[CoreType::Initiative]),
        ));
        Ok((figures, truncated))
    }

    async fn maturity_gap(&self) -> Result<(Vec<Figure>, bool), RegisterError> {
        let snapshot = self.snapshot_now().await?;
        let caps: Vec<&Element> = snapshot.of_type(CoreType::BusinessCapability).collect();
        let levels = levels(&caps);
        let mut figures = Vec::new();
        let mut not_assessed = Vec::new();
        let mut per_level: BTreeMap<usize, (Vec<f64>, Vec<f64>)> = BTreeMap::new();
        let mut truncated = false;
        for cap in &caps {
            let Some(current) = cap.maturity_current else {
                not_assessed.push(element_ref(cap));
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
            let trend = self.maturity_trend(cap.id).await?;
            figures.push(figure(
                cap.id.to_string(),
                cap.name.clone(),
                json!({ "maturity_current": current, "maturity_target": cap.maturity_target, "gap": g,
                        "maturity_assessed_on": cap.maturity_assessed_on, "level": level, "trend": trend }),
                drill(&[CoreType::BusinessCapability]),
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
            drill(&[CoreType::BusinessCapability]),
        ));
        let mut search = drill(&[CoreType::BusinessCapability]);
        search.filters.clear();
        figures.push(figure(
            "not_assessed",
            "Not assessed",
            json!(not_assessed),
            search,
        ));
        Ok((figures, truncated))
    }

    /// One point per version whose `maturity_current` is set and differs from the previous version's.
    async fn maturity_trend(&self, id: RegisterItemId) -> Result<Vec<Value>, RegisterError> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT body, recorded_at FROM register_versions WHERE item_id = ? ORDER BY version",
        )
        .bind(id.to_string())
        .fetch_all(&self.inner.pool)
        .await?;
        let mut points = Vec::new();
        let mut previous: Option<MaturityLevel> = None;
        for (body, at) in rows {
            let e: Element = serde_json::from_str(&body)?;
            if let Some(level) = e.maturity_current {
                if previous != Some(level) {
                    let date = at.get(..10).unwrap_or(&at).to_owned();
                    points.push(json!({ "date": date, "maturity": level }));
                }
            }
            previous = e.maturity_current;
        }
        Ok(points)
    }

    async fn dependency_impact(
        &self,
        id: RegisterItemId,
        steps: usize,
    ) -> Result<(Vec<Figure>, bool), RegisterError> {
        let mut conn = self.inner.pool.acquire().await?;
        store::load(&mut conn, id)
            .await?
            .filter(|r| r.state.live() && r.item_kind == "element")
            .ok_or(RegisterError::NotFound)?;
        drop(conn);
        let snapshot = self.snapshot_now().await?;
        // (dependent, dependency) for every relation of a dependency kind.
        let mut depends: HashMap<RegisterItemId, Vec<RegisterItemId>> = HashMap::new();
        let mut depended: HashMap<RegisterItemId, Vec<RegisterItemId>> = HashMap::new();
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
            }
        }
        for list in depends.values_mut().chain(depended.values_mut()) {
            list.sort();
            list.dedup();
        }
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
        let all = SearchRequest::all(Tier::Local);
        Ok((
            vec![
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

    async fn duplication(&self) -> Result<(Vec<Figure>, bool), RegisterError> {
        let snapshot = self.snapshot_now().await?;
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
        let mut ranked: Vec<(&Element, Vec<RegisterItemId>)> = supporting
            .into_iter()
            .filter(|(_, apps)| apps.len() >= 2)
            .filter_map(|(cap, apps)| snapshot.elements.get(&cap).map(|c| (c, apps)))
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
                    .filter_map(|a| snapshot.elements.get(a))
                    .map(element_ref)
                    .collect();
                figure(
                    cap.id.to_string(),
                    cap.name.clone(),
                    json!({ "count": apps.len(), "applications": applications }),
                    drill_ids(&[CoreType::Application], &apps),
                )
            })
            .collect();
        Ok((figures, truncated))
    }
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
