//! Which fields a register filter may name and which operators each takes (RegisterService.md
//! *Internal Logic* 3). Each tier turns the result into its own SQL.

use super::wire::{Filter, FilterOp};
use super::{CoreType, ExtraFieldDecl, ExtraFieldKind, RegisterRefusal};

/// `register.neighbour_row_cap`.
pub const NEIGHBOUR_ROW_CAP: usize = 500;
/// The deepest walk of `neighbours`.
pub const NEIGHBOUR_DEPTH_MAX: u8 = 3;
/// The most filters one search may carry.
pub const FILTERS_MAX: usize = 10;
const PAGE_DEFAULT: u32 = 50;
const PAGE_MAX: u32 = 200;

/// The page size a search asked for: 0 is the default, and more than the largest page is the largest.
pub fn page_size(limit: u32) -> u32 {
    match limit {
        0 => PAGE_DEFAULT,
        n => n.min(PAGE_MAX),
    }
}

/// The kind of value a filterable field holds, which decides the operators it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Text,
    Choice,
    Date,
    Number,
    Tags,
    Boolean,
}

/// Where a filterable field's value is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldRef {
    /// A core field, by its name.
    Core(&'static str),
    /// The start date of one lifecycle phase.
    LifecycleStart(String),
    /// An extra field, by its key.
    Extra(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub kind: FieldKind,
    pub field: FieldRef,
}

const CORE: &[(&str, FieldKind)] = &[
    ("id", FieldKind::Choice),
    ("name", FieldKind::Text),
    ("description", FieldKind::Text),
    ("subtype", FieldKind::Text),
    ("owner_note", FieldKind::Text),
    ("status", FieldKind::Choice),
    ("core_type", FieldKind::Choice),
    ("parent", FieldKind::Choice),
    ("tags", FieldKind::Tags),
    ("criticality", FieldKind::Choice),
    ("radar_ring", FieldKind::Choice),
    ("radar_quadrant", FieldKind::Choice),
    ("radar_note", FieldKind::Text),
    ("maturity_current", FieldKind::Choice),
    ("maturity_target", FieldKind::Choice),
    ("maturity_assessed_on", FieldKind::Date),
    ("maturity_note", FieldKind::Text),
    ("business_fit", FieldKind::Choice),
    ("technical_fit", FieldKind::Choice),
    ("fit_assessed_on", FieldKind::Date),
    ("fit_note", FieldKind::Text),
    ("start", FieldKind::Date),
    ("end", FieldKind::Date),
];

const PHASES: &[&str] = &["plan", "phase_in", "active", "phase_out", "end_of_life"];

/// Internal Logic 3: a filter's field must be a core field, `extra.<key>` declared for one of the
/// requested types (any type when none is requested), or `lifecycle.<phase>`.
pub fn resolve_field(
    field: &str,
    types: &[CoreType],
    decls: &[ExtraFieldDecl],
) -> Option<Resolved> {
    if let Some((name, kind)) = CORE.iter().find(|(name, _)| *name == field) {
        return Some(Resolved {
            kind: *kind,
            field: FieldRef::Core(name),
        });
    }
    if let Some(phase) = field.strip_prefix("lifecycle.") {
        return PHASES.contains(&phase).then(|| Resolved {
            kind: FieldKind::Date,
            field: FieldRef::LifecycleStart(phase.to_owned()),
        });
    }
    let key = field.strip_prefix("extra.")?;
    let decl = decls
        .iter()
        .find(|d| d.key.0 == key && (types.is_empty() || types.contains(&d.core_type)))?;
    Some(Resolved {
        kind: match decl.kind {
            ExtraFieldKind::String => FieldKind::Text,
            ExtraFieldKind::Enum => FieldKind::Choice,
            ExtraFieldKind::Number => FieldKind::Number,
            ExtraFieldKind::Date => FieldKind::Date,
            ExtraFieldKind::Boolean => FieldKind::Boolean,
        },
        field: FieldRef::Extra(key.to_owned()),
    })
}

/// Internal Logic 3: the operator must fit the field's kind.
pub fn operator_fits(kind: FieldKind, op: FilterOp) -> bool {
    match op {
        FilterOp::Equals | FilterOp::OneOf => kind != FieldKind::Tags || op == FilterOp::OneOf,
        FilterOp::Contains => matches!(kind, FieldKind::Text | FieldKind::Tags),
        FilterOp::Before | FilterOp::After => matches!(kind, FieldKind::Date | FieldKind::Number),
    }
}

/// Checks every filter of a request; the error names the filter's position.
pub fn check_filters(
    filters: &[Filter],
    types: &[CoreType],
    decls: &[ExtraFieldDecl],
) -> Result<Vec<Resolved>, RegisterRefusal> {
    if filters.len() > FILTERS_MAX {
        return Err(RegisterRefusal::FilterFieldUnknown {
            at: "/filters".into(),
        });
    }
    filters
        .iter()
        .enumerate()
        .map(|(n, filter)| {
            let resolved = resolve_field(&filter.field, types, decls).ok_or_else(|| {
                RegisterRefusal::FilterFieldUnknown {
                    at: format!("/filters/{n}/field"),
                }
            })?;
            if !operator_fits(resolved.kind, filter.op) {
                return Err(RegisterRefusal::FilterOperator {
                    at: format!("/filters/{n}/op"),
                });
            }
            Ok(resolved)
        })
        .collect()
}
