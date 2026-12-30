//! From LeanIX to the register: which types, fields and relations have a place there, and the rows a
//! reply gives (LXI-4 to LXI-6). No network, clock or database.

use std::collections::{BTreeMap, HashSet};

use ordin_leanix::{BulkFactSheet, BulkPhase, PhaseName};
use ordin_register::{ConnectorItem, ConnectorRow, Supplied};
use ordin_types::domain::register::{CoreType, RelationKind};
use serde_json::{json, Map, Value};

use crate::{NotBrought, NotBroughtWhy};
use CoreType::{
    Application, BusinessCapability, DataObject, Initiative, Interface, ItComponent, Objective,
    Organisation, Platform, Provider, TechnicalStack,
};

const NAME_MAX: usize = 200;
const DESCRIPTION_MAX: usize = 20_000;
const RELATION_DESCRIPTION_MAX: usize = 2_000;
/// The name of what was not brought in has at most this many characters, and the list this many lines.
const LABEL_MAX: usize = 64;
const NOT_BROUGHT_MAX: usize = 100;

pub(crate) const PARENT: &str = "relToParent";

/// The types of LeanIX that have a place in the register, in the order they are read.
// spec: ordin-desktop/components/LeanixImport#LXI-4
pub(crate) const TYPES: [(CoreType, &str); 11] = [
    (Application, "Application"),
    (BusinessCapability, "BusinessCapability"),
    (ItComponent, "ITComponent"),
    (Interface, "Interface"),
    (DataObject, "DataObject"),
    (Organisation, "Organization"),
    (Provider, "Provider"),
    (TechnicalStack, "TechnicalStack"),
    (Platform, "Platform"),
    (Initiative, "Initiative"),
    (Objective, "Objective"),
];

/// A row of the relation catalogue, and which of its ends is the Fact Sheet it is read on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Place {
    pub kind: &'static str,
    pub from: CoreType,
    pub to: CoreType,
    read_on_from: bool,
}

const fn out(kind: &'static str, from: CoreType, to: CoreType) -> Place {
    Place {
        kind,
        from,
        to,
        read_on_from: true,
    }
}

const fn into(kind: &'static str, from: CoreType, to: CoreType) -> Place {
    Place {
        kind,
        from,
        to,
        read_on_from: false,
    }
}

/// The relations that have a place, by the type they are read on. Each is read from one side only.
// spec: ordin-desktop/components/LeanixImport#LXI-6
const RELATIONS: [(CoreType, &str, Place); 12] = [
    (
        Application,
        "relApplicationToBusinessCapability",
        out("supports", Application, BusinessCapability),
    ),
    (
        Application,
        "relApplicationToITComponent",
        out("uses", Application, ItComponent),
    ),
    (
        Application,
        "relApplicationToDataObject",
        out("accesses", Application, DataObject),
    ),
    (
        Application,
        "relProviderApplicationToInterface",
        into("provided_by", Interface, Application),
    ),
    (
        Application,
        "relConsumerApplicationToInterface",
        into("consumed_by", Interface, Application),
    ),
    (
        Application,
        "relToRequires",
        out("depends_on", Application, Application),
    ),
    (
        Application,
        "relToSuccessor",
        into("replaces", Application, Application),
    ),
    (
        ItComponent,
        "relToRequires",
        out("depends_on", ItComponent, ItComponent),
    ),
    (
        ItComponent,
        "relToSuccessor",
        into("replaces", ItComponent, ItComponent),
    ),
    (
        Interface,
        "relInterfaceToDataObject",
        out("carries", Interface, DataObject),
    ),
    (
        ItComponent,
        "relITComponentToProvider",
        into("provides", Provider, ItComponent),
    ),
    (
        ItComponent,
        "relITComponentToTechnologyStack",
        into("groups", TechnicalStack, ItComponent),
    ),
];

fn place(core_type: CoreType, relation: &str) -> Option<Place> {
    RELATIONS
        .iter()
        .find(|(t, name, _)| *t == core_type && *name == relation)
        .map(|(_, _, place)| *place)
}

fn has_parent(core_type: CoreType) -> bool {
    matches!(core_type, BusinessCapability | Organisation)
}

/// What is asked for of one type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TypePlan {
    pub core_type: CoreType,
    pub leanix: &'static str,
    /// Beside the description, which every type has.
    pub fields: Vec<&'static str>,
    pub lifecycle: bool,
    /// The relation, and whether it has a description.
    pub relations: Vec<(&'static str, bool)>,
}

impl TypePlan {
    /// The rows of the relation catalogue that reading this type covers.
    pub fn covers(&self) -> impl Iterator<Item = (RelationKind, CoreType, CoreType)> + '_ {
        self.relations.iter().filter_map(|(name, _)| {
            let place = place(self.core_type, name)?;
            Some((RelationKind(place.kind.to_owned()), place.from, place.to))
        })
    }
}

fn end<'a>(relation: &'a Value, side: &str) -> Option<(&'a str, &'a str)> {
    let end = relation.get(side)?;
    Some((
        end.get("name")?.as_str()?,
        end.get("factSheetType")?.as_str()?,
    ))
}

/// What to ask for of `core_type`, from the data model's own lists. `None` when this LeanIX has no
/// such type.
// spec: ordin-desktop/components/LeanixImport#LXI-3
pub(crate) fn plan(
    fact_sheets: &Map<String, Value>,
    relations: &Map<String, Value>,
    core_type: CoreType,
) -> Option<TypePlan> {
    let (_, leanix) = TYPES.into_iter().find(|(t, _)| *t == core_type)?;
    let listed = |field: &str| {
        let fields = fact_sheets.get(leanix)?.get("fields")?;
        fields.get(field)
    };
    fact_sheets.get(leanix)?;
    let mut fields = Vec::new();
    if listed("businessCriticality").is_some() {
        fields.push("businessCriticality");
    }
    if core_type == Application && listed("technicalSuitability").is_some() {
        fields.push("technicalSuitability");
    }
    let of_type = RELATIONS.iter().filter(|(t, ..)| *t == core_type);
    let asked = of_type.map(|(_, name, _)| *name).chain([PARENT]);
    let relations = asked
        .filter_map(|name| {
            let relation = relations.values().find(|r| {
                ["from", "to"].iter().any(|side| {
                    end(r, side).is_some_and(|(n, t)| n == name && (t == leanix || t == "*"))
                })
            })?;
            let described = relation.get("fields").and_then(|f| f.get("description"));
            Some((name, described.is_some()))
        })
        .collect();
    Some(TypePlan {
        core_type,
        leanix,
        fields,
        lifecycle: listed("lifecycle").is_some(),
        relations,
    })
}

/// The relations between two types that are read which have no place in the register, by the name on
/// their first end.
// spec: ordin-desktop/components/LeanixImport#LXI-6
pub(crate) fn relations_without_place<'a>(
    relations: &'a Map<String, Value>,
    plans: &[TypePlan],
) -> Vec<&'a str> {
    let read = |t: &str| t == "*" || plans.iter().any(|p| p.leanix == t);
    let known = |name: &str| name == PARENT || RELATIONS.iter().any(|(_, n, _)| *n == name);
    let mut names: Vec<&str> = relations
        .values()
        .filter_map(|r| Some((end(r, "from")?, end(r, "to")?)))
        .filter(|((_, from), (_, to))| read(from) && read(to))
        .filter(|((a, _), (b, _))| !known(a) && !known(b))
        .map(|((name, _), _)| name)
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// What is not brought in, equal reasons and names added up.
#[derive(Debug, Default)]
pub(crate) struct Counted(BTreeMap<(NotBroughtWhy, String), u32>);

impl Counted {
    pub fn add(&mut self, why: NotBroughtWhy, name: &str, count: usize) {
        let name = name.chars().take(LABEL_MAX).collect();
        let count = u32::try_from(count).unwrap_or(u32::MAX);
        let held = self.0.entry((why, name)).or_default();
        *held = held.saturating_add(count);
    }

    pub fn list(self) -> Vec<NotBrought> {
        self.0
            .into_iter()
            .take(NOT_BROUGHT_MAX)
            .map(|((why, name), count)| NotBrought { why, name, count })
            .collect()
    }
}

/// The rows of an import, and what had no place among them.
#[derive(Debug, Default)]
pub(crate) struct Rows {
    pub rows: Vec<ConnectorRow>,
    pub counted: Counted,
    taken: HashSet<String>,
    /// The other end of each relation, with the relation's name.
    ends: Vec<(String, &'static str)>,
}

impl Rows {
    fn push(&mut self, external_id: &str, item: ConnectorItem) {
        if self.taken.insert(external_id.to_owned()) {
            self.rows.push(ConnectorRow {
                external_id: external_id.to_owned(),
                item,
            });
        }
    }

    /// Counts the relations whose other end is in no row and not in `linked`.
    // spec: ordin-desktop/components/LeanixImport#LXI-8
    pub fn count_missing_ends(&mut self, linked: &HashSet<String>) {
        for (end, relation) in std::mem::take(&mut self.ends) {
            if !self.taken.contains(&end) && !linked.contains(&end) {
                let why = NotBroughtWhy::OtherEndNotHere;
                self.counted.add(why, relation, 1);
            }
        }
    }

    fn cut(&mut self, text: &str, max: usize, field: &str) -> String {
        match text.char_indices().nth(max) {
            None => text.to_owned(),
            Some((at, _)) => {
                self.counted.add(NotBroughtWhy::Shortened, field, 1);
                text[..at].to_owned()
            }
        }
    }

    /// Adds the rows of Fact Sheets of one type. `dates` says that the relations' dates were read.
    // spec: ordin-desktop/components/LeanixImport#LXI-5
    // spec: ordin-desktop/components/LeanixImport#LXI-6
    pub fn add(&mut self, plan: &TypePlan, sheets: &[BulkFactSheet], dates: bool) {
        for sheet in sheets {
            let supplied = self.fields(plan, sheet);
            let mut parent = Supplied::No;
            for (name, described) in &plan.relations {
                let Some(list) = sheet.relations.get(*name) else {
                    continue;
                };
                if *name == PARENT {
                    if has_parent(plan.core_type) {
                        parent = match list.ends.first() {
                            Some(end) => {
                                self.ends.push((end.target.0.clone(), PARENT));
                                Supplied::Is(end.target.0.clone())
                            }
                            None => Supplied::Empty,
                        };
                    } else if !list.ends.is_empty() {
                        let why = NotBroughtWhy::ParentHasNoPlace;
                        self.counted.add(why, plan.leanix, list.ends.len());
                    }
                    continue;
                }
                let Some(place) = place(plan.core_type, name) else {
                    continue;
                };
                for end in &list.ends {
                    let mut details = Map::new();
                    if *described {
                        let text = end.fields.get("description").and_then(Value::as_str);
                        let text = text.unwrap_or_default();
                        let text = self.cut(text, RELATION_DESCRIPTION_MAX, name);
                        details.insert("description".into(), json!(text));
                    }
                    if dates {
                        details.insert("valid_from".into(), json!(end.active_from));
                        details.insert("valid_to".into(), json!(end.active_until));
                    }
                    let (this, other) = (sheet.id.0.clone(), end.target.0.clone());
                    self.ends.push((other.clone(), name));
                    let (from, to) = if place.read_on_from {
                        (this, other)
                    } else {
                        (other, this)
                    };
                    let item = ConnectorItem::Relation {
                        kind: RelationKind(place.kind.to_owned()),
                        from,
                        to,
                        supplied: details,
                    };
                    self.push(&end.relation_id, item);
                }
            }
            let item = ConnectorItem::Element {
                core_type: plan.core_type,
                supplied,
                parent,
            };
            self.push(&sheet.id.0, item);
        }
    }

    fn fields(&mut self, plan: &TypePlan, sheet: &BulkFactSheet) -> Map<String, Value> {
        let mut supplied = Map::new();
        let name = self.cut(sheet.name.trim(), NAME_MAX, "name");
        supplied.insert("name".into(), json!(name));
        let text = |field: &str| sheet.fields.get(field).filter(|v| !v.is_null());
        match text("description") {
            None => supplied.insert("description".into(), json!("")),
            Some(Value::String(s)) => {
                let s = self.cut(s, DESCRIPTION_MAX, "description");
                supplied.insert("description".into(), json!(s))
            }
            Some(_) => {
                let why = NotBroughtWhy::ValueUnknown;
                self.counted.add(why, "description", 1);
                None
            }
        };
        if plan.lifecycle {
            let phases = sheet.lifecycle.as_deref().unwrap_or_default();
            supplied.insert("lifecycle".into(), lifecycle(phases));
        }
        for field in &plan.fields {
            let (own, values) = match *field {
                "businessCriticality" => ("criticality", CRITICALITY),
                _ => ("technical_fit", TECHNICAL_FIT),
            };
            let value = match text(field) {
                None => Some(Value::Null),
                Some(theirs) => values
                    .iter()
                    .find(|(name, _)| theirs.as_str() == Some(name))
                    .map(|(_, value)| json!(value)),
            };
            match value {
                Some(value) => {
                    supplied.insert(own.into(), value);
                }
                None => self.counted.add(NotBroughtWhy::ValueUnknown, field, 1),
            }
        }
        supplied
    }
}

const CRITICALITY: [(&str, &str); 4] = [
    ("missionCritical", "mission_critical"),
    ("businessCritical", "high"),
    ("businessOperational", "medium"),
    ("administrativeService", "low"),
];
const TECHNICAL_FIT: [(&str, &str); 4] = [
    ("inappropriate", "poor"),
    ("unreasonable", "insufficient"),
    ("adequate", "adequate"),
    ("fullyAppropriate", "excellent"),
];

fn lifecycle(phases: &[BulkPhase]) -> Value {
    phases
        .iter()
        .filter_map(|p| {
            let phase = match p.phase {
                PhaseName::Plan => "plan",
                PhaseName::PhaseIn => "phase_in",
                PhaseName::Active => "active",
                PhaseName::PhaseOut => "phase_out",
                PhaseName::EndOfLife => "end_of_life",
            };
            Some(json!({ "phase": phase, "start": p.start_date? }))
        })
        .collect()
}
