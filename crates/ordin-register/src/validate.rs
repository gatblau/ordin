//! Field checks of an element or relation before it is written (RegisterService.md *Internal Logic*
//! 5 and 6). Values arrive as JSON so each refusal can name its field.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use ordin_types::domain::register::{
    CoreType, Criticality, Element, ElementStatus, ExtraFieldDecl, ExtraFieldKind, ExtraValue,
    FieldKey, LifecyclePhase, MaturityLevel, Provenance, RadarQuadrant, RadarRing, Relation,
    RelationKind,
};
use ordin_types::RegisterItemId;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::error::RegisterError;

const NOTE_MAX: usize = 2_000;

/// The element fields each core type has beyond the shared ones.
pub(crate) fn has_radar(t: CoreType) -> bool {
    t == CoreType::ItComponent
}
pub(crate) fn has_maturity(t: CoreType) -> bool {
    t == CoreType::BusinessCapability
}
pub(crate) fn has_dates(t: CoreType) -> bool {
    matches!(t, CoreType::Initiative | CoreType::Objective)
}
pub(crate) fn may_have_parent(t: CoreType) -> bool {
    matches!(t, CoreType::BusinessCapability | CoreType::Organisation)
}

/// Whether a core type has a field.
type HasField = fn(CoreType) -> bool;

/// Every core field name an element may carry, with the types that have it (None = every type).
pub(crate) const CORE_FIELDS: &[(&str, Option<HasField>)] = &[
    ("name", None),
    ("description", None),
    ("status", None),
    ("subtype", None),
    ("owner_note", None),
    ("parent", None), // checked by the service: RGS_PARENT_NOT_ALLOWED
    ("criticality", None),
    ("radar_ring", Some(has_radar)),
    ("radar_quadrant", Some(has_radar)),
    ("radar_note", Some(has_radar)),
    ("maturity_current", Some(has_maturity)),
    ("maturity_target", Some(has_maturity)),
    ("maturity_assessed_on", Some(has_maturity)),
    ("maturity_note", Some(has_maturity)),
    ("start", Some(has_dates)),
    ("end", Some(has_dates)),
];

fn chars(s: &str) -> usize {
    s.chars().count()
}

fn take<T: DeserializeOwned>(
    fields: &Map<String, Value>,
    key: &str,
) -> Result<Option<T>, RegisterError> {
    match fields.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => serde_json::from_value(value.clone())
            .map(Some)
            .map_err(|_| RegisterError::core_value(key)),
    }
}

fn text(
    fields: &Map<String, Value>,
    key: &str,
    min: usize,
    max: usize,
) -> Result<Option<String>, RegisterError> {
    let value: Option<String> = take(fields, key)?;
    match value {
        Some(v) if !(min..=max).contains(&chars(&v)) => Err(RegisterError::core_value(key)),
        other => Ok(other),
    }
}

/// Parses the core type alone, so an unknown one is `RGS_UNKNOWN_TYPE` wherever it comes from.
pub(crate) fn core_type_of(fields: &Map<String, Value>) -> Result<CoreType, RegisterError> {
    fields
        .get("core_type")
        .and_then(|v| serde_json::from_value::<CoreType>(v.clone()).ok())
        .ok_or(RegisterError::UnknownType)
}

/// Builds an element from its input fields, checking every core field and extra field.
/// `parent` is checked against the store by the caller (it needs the parent's type and chain).
// spec: ordin-desktop/components/RegisterService#RGS_CORE_FIELD_VALUE
pub(crate) fn element(
    id: RegisterItemId,
    fields: &Map<String, Value>,
    decls: &[ExtraFieldDecl],
    provenance: Provenance,
) -> Result<Element, RegisterError> {
    let core_type = core_type_of(fields)?;
    for key in fields.keys() {
        if matches!(
            key.as_str(),
            "core_type" | "id" | "lifecycle" | "tags" | "extra" | "external_links" | "provenance"
        ) {
            continue;
        }
        match CORE_FIELDS.iter().find(|(name, _)| name == key) {
            None => return Err(RegisterError::UnknownField { at: key.clone() }),
            Some((_, Some(has))) if !has(core_type) && !fields[key].is_null() => {
                return Err(RegisterError::not_for_type(key))
            }
            Some(_) => {}
        }
    }
    let name = text(fields, "name", 1, 200)?.ok_or_else(|| RegisterError::core_value("name"))?;
    let description = text(fields, "description", 0, 20_000)?.unwrap_or_default();
    let status: ElementStatus = take(fields, "status")?.unwrap_or(ElementStatus::Active);
    let lifecycle: Vec<LifecyclePhase> = take(fields, "lifecycle")?.unwrap_or_default();
    let tags: Vec<String> = take(fields, "tags")?.unwrap_or_default();
    if tags.len() > 30 || tags.iter().any(|t| !(1..=40).contains(&chars(t))) {
        return Err(RegisterError::core_value("tags"));
    }
    let criticality: Criticality = take(fields, "criticality")?.unwrap_or_default();
    let radar = has_radar(core_type);
    let maturity = has_maturity(core_type);
    let dates = has_dates(core_type);
    let start: Option<NaiveDate> = if dates { take(fields, "start")? } else { None };
    let end: Option<NaiveDate> = if dates { take(fields, "end")? } else { None };
    if let (Some(start), Some(end)) = (start, end) {
        if end < start {
            return Err(RegisterError::DateRange);
        }
    }
    let element = Element {
        id,
        core_type,
        name,
        description,
        status,
        lifecycle,
        tags,
        subtype: text(fields, "subtype", 0, 80)?,
        owner_note: text(fields, "owner_note", 0, 500)?,
        parent: take(fields, "parent")?,
        criticality,
        radar_ring: if radar {
            Some(take::<RadarRing>(fields, "radar_ring")?.unwrap_or_default())
        } else {
            None
        },
        radar_quadrant: if radar {
            Some(take::<RadarQuadrant>(fields, "radar_quadrant")?.unwrap_or_default())
        } else {
            None
        },
        radar_note: if radar {
            text(fields, "radar_note", 0, NOTE_MAX)?
        } else {
            None
        },
        maturity_current: if maturity {
            take::<MaturityLevel>(fields, "maturity_current")?
        } else {
            None
        },
        maturity_target: if maturity {
            take::<MaturityLevel>(fields, "maturity_target")?
        } else {
            None
        },
        maturity_assessed_on: if maturity {
            take(fields, "maturity_assessed_on")?
        } else {
            None
        },
        maturity_note: if maturity {
            text(fields, "maturity_note", 0, NOTE_MAX)?
        } else {
            None
        },
        start,
        end,
        extra: extra(fields, Some((core_type, decls)))?,
        external_links: Vec::new(),
        provenance,
    };
    Ok(element)
}

/// The extra fields, checked against the declarations of `core_type` when one is given.
// SPEC-GAP-7: an `ExtraFieldDecl` names a core type, and a relation has none, so no declaration can
// cover a relation's extra fields although the spec says every relation may carry them. A relation's
// extra fields are checked for a well-formed key and value only.
fn extra(
    fields: &Map<String, Value>,
    declared: Option<(CoreType, &[ExtraFieldDecl])>,
) -> Result<BTreeMap<FieldKey, ExtraValue>, RegisterError> {
    let Some(raw) = fields.get("extra") else {
        return Ok(BTreeMap::new());
    };
    let Value::Object(map) = raw else {
        return Err(RegisterError::FieldKind { at: "extra".into() });
    };
    let mut out = BTreeMap::new();
    for (key, value) in map {
        let at = format!("extra.{key}");
        let field_key = FieldKey::try_from(key.clone())
            .map_err(|_| RegisterError::UnknownField { at: at.clone() })?;
        let value: ExtraValue = serde_json::from_value(value.clone())
            .map_err(|_| RegisterError::FieldKind { at: at.clone() })?;
        match &value {
            ExtraValue::String(s) if chars(s) > NOTE_MAX => {
                return Err(RegisterError::FieldKind { at })
            }
            ExtraValue::Number(n) if !n.is_finite() => return Err(RegisterError::FieldKind { at }),
            _ => {}
        }
        if let Some((core_type, decls)) = declared {
            let decl = decls
                .iter()
                .find(|d| d.core_type == core_type && d.key == field_key)
                .ok_or_else(|| RegisterError::UnknownField { at: at.clone() })?;
            if decl.kind != value.kind() {
                return Err(RegisterError::FieldKind { at });
            }
            if let ExtraValue::Enum(choice) = &value {
                if !decl.enum_values.contains(choice) {
                    return Err(RegisterError::FieldKind { at });
                }
            }
        }
        out.insert(field_key, value);
    }
    Ok(out)
}

/// Builds a relation from its input fields: `kind`, `from`, `to`, `description`, `valid_from`,
/// `valid_to`, `extra`. The catalogue check needs both ends' types and is the caller's.
pub(crate) fn relation(
    id: RegisterItemId,
    fields: &Map<String, Value>,
    provenance: Provenance,
) -> Result<Relation, RegisterError> {
    for key in fields.keys() {
        if !matches!(
            key.as_str(),
            "id" | "kind"
                | "from"
                | "to"
                | "description"
                | "valid_from"
                | "valid_to"
                | "extra"
                | "provenance"
        ) {
            return Err(RegisterError::UnknownField { at: key.clone() });
        }
    }
    let kind: String = take(fields, "kind")?.ok_or(RegisterError::RelationNotAllowed)?;
    let from: RegisterItemId = take(fields, "from")?.ok_or(RegisterError::NotFound)?;
    let to: RegisterItemId = take(fields, "to")?.ok_or(RegisterError::NotFound)?;
    let valid_from: Option<NaiveDate> = take(fields, "valid_from")?;
    let valid_to: Option<NaiveDate> = take(fields, "valid_to")?;
    if let (Some(a), Some(b)) = (valid_from, valid_to) {
        if b < a {
            return Err(RegisterError::Validity);
        }
    }
    Ok(Relation {
        id,
        kind: RelationKind(kind),
        from,
        to,
        description: text(fields, "description", 0, NOTE_MAX)?.unwrap_or_default(),
        valid_from,
        valid_to,
        extra: extra(fields, None)?,
        provenance,
    })
}

/// Checks a field declaration's own limits (`label` 1–80; `enum_values` 1–50 for an enum, else none).
pub(crate) fn declaration(decl: &ExtraFieldDecl) -> Result<(), RegisterError> {
    if !(1..=80).contains(&chars(&decl.label)) {
        return Err(RegisterError::core_value("label"));
    }
    let enum_ok = match decl.kind {
        ExtraFieldKind::Enum => (1..=50).contains(&decl.enum_values.len()),
        _ => decl.enum_values.is_empty(),
    };
    if enum_ok {
        Ok(())
    } else {
        Err(RegisterError::FieldKind {
            at: "enum_values".into(),
        })
    }
}
