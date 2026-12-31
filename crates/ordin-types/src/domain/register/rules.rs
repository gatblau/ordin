//! Field checks of an element or relation before it is written (RegisterService.md *Internal Logic*
//! 5 and 6; RegisterRuntime.md *Internal Logic* 2). Values arrive as JSON so each refusal can name its
//! field. The Register Service and the Register Runtime both check with these functions.

use std::collections::{BTreeMap, HashMap};

use super::{
    CoreType, Criticality, Element, ElementStatus, ExtraFieldDecl, ExtraFieldKind, ExtraValue,
    FieldKey, FitLevel, LifecyclePhase, MaturityLevel, Provenance, RadarQuadrant, RadarRing,
    Relation, RelationKind,
};
use chrono::NaiveDate;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use super::RegisterRefusal;
use crate::RegisterItemId;

const NOTE_MAX: usize = 2_000;

/// The element fields each core type has beyond the shared ones.
pub fn has_radar(t: CoreType) -> bool {
    t == CoreType::ItComponent
}
pub fn has_maturity(t: CoreType) -> bool {
    t == CoreType::BusinessCapability
}
// spec: ordin-desktop/phase-1-analysis#SA-RG-18
pub fn has_fit(t: CoreType) -> bool {
    t == CoreType::Application
}
pub fn has_dates(t: CoreType) -> bool {
    matches!(t, CoreType::Initiative | CoreType::Objective)
}
pub fn may_have_parent(t: CoreType) -> bool {
    matches!(t, CoreType::BusinessCapability | CoreType::Organisation)
}

/// Whether a core type has a field.
type HasField = fn(CoreType) -> bool;

/// Every core field name an element may carry, with the types that have it (None = every type).
pub const CORE_FIELDS: &[(&str, Option<HasField>)] = &[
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
    ("business_fit", Some(has_fit)),
    ("technical_fit", Some(has_fit)),
    ("fit_assessed_on", Some(has_fit)),
    ("fit_note", Some(has_fit)),
    ("start", Some(has_dates)),
    ("end", Some(has_dates)),
];

fn chars(s: &str) -> usize {
    s.chars().count()
}

fn take<T: DeserializeOwned>(
    fields: &Map<String, Value>,
    key: &str,
) -> Result<Option<T>, RegisterRefusal> {
    match fields.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => serde_json::from_value(value.clone())
            .map(Some)
            .map_err(|_| RegisterRefusal::core_value(key)),
    }
}

fn text(
    fields: &Map<String, Value>,
    key: &str,
    min: usize,
    max: usize,
) -> Result<Option<String>, RegisterRefusal> {
    let value: Option<String> = take(fields, key)?;
    match value {
        Some(v) if !(min..=max).contains(&chars(&v)) => Err(RegisterRefusal::core_value(key)),
        other => Ok(other),
    }
}

/// Parses the core type alone, so an unknown one is `RGS_UNKNOWN_TYPE` wherever it comes from.
pub fn core_type_of(fields: &Map<String, Value>) -> Result<CoreType, RegisterRefusal> {
    fields
        .get("core_type")
        .and_then(|v| serde_json::from_value::<CoreType>(v.clone()).ok())
        .ok_or(RegisterRefusal::UnknownType)
}

/// Builds an element from its input fields, checking every core field and extra field.
/// `parent` is checked against the store by the caller (it needs the parent's type and chain).
// spec: ordin-desktop/components/RegisterService#RGS_CORE_FIELD_VALUE
pub fn element(
    id: RegisterItemId,
    fields: &Map<String, Value>,
    decls: &[ExtraFieldDecl],
    provenance: Provenance,
) -> Result<Element, RegisterRefusal> {
    let core_type = core_type_of(fields)?;
    for key in fields.keys() {
        if matches!(
            key.as_str(),
            "core_type" | "id" | "lifecycle" | "tags" | "extra" | "external_links" | "provenance"
        ) {
            continue;
        }
        match CORE_FIELDS.iter().find(|(name, _)| name == key) {
            None => return Err(RegisterRefusal::UnknownField { at: key.clone() }),
            Some((_, Some(has))) if !has(core_type) && !fields[key].is_null() => {
                return Err(RegisterRefusal::not_for_type(key))
            }
            Some(_) => {}
        }
    }
    let name = text(fields, "name", 1, 200)?.ok_or_else(|| RegisterRefusal::core_value("name"))?;
    let description = text(fields, "description", 0, 20_000)?.unwrap_or_default();
    let status: ElementStatus = take(fields, "status")?.unwrap_or(ElementStatus::Active);
    let lifecycle: Vec<LifecyclePhase> = take(fields, "lifecycle")?.unwrap_or_default();
    let tags: Vec<String> = take(fields, "tags")?.unwrap_or_default();
    if tags.len() > 30 || tags.iter().any(|t| !(1..=40).contains(&chars(t))) {
        return Err(RegisterRefusal::core_value("tags"));
    }
    let criticality: Criticality = take(fields, "criticality")?.unwrap_or_default();
    let radar = has_radar(core_type);
    let maturity = has_maturity(core_type);
    let fit = has_fit(core_type);
    let dates = has_dates(core_type);
    let start: Option<NaiveDate> = if dates { take(fields, "start")? } else { None };
    let end: Option<NaiveDate> = if dates { take(fields, "end")? } else { None };
    if let (Some(start), Some(end)) = (start, end) {
        if end < start {
            return Err(RegisterRefusal::DateRange);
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
        business_fit: if fit {
            take::<FitLevel>(fields, "business_fit")?
        } else {
            None
        },
        technical_fit: if fit {
            take::<FitLevel>(fields, "technical_fit")?
        } else {
            None
        },
        fit_assessed_on: if fit {
            take(fields, "fit_assessed_on")?
        } else {
            None
        },
        fit_note: if fit {
            text(fields, "fit_note", 0, NOTE_MAX)?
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
// No declaration covers a relation's extra fields, because a declaration names a core type: they are checked for
// a well-formed key and value only.
// spec: ordin-desktop/components/RegisterService#RGS-WR-4
fn extra(
    fields: &Map<String, Value>,
    declared: Option<(CoreType, &[ExtraFieldDecl])>,
) -> Result<BTreeMap<FieldKey, ExtraValue>, RegisterRefusal> {
    let Some(raw) = fields.get("extra") else {
        return Ok(BTreeMap::new());
    };
    let Value::Object(map) = raw else {
        return Err(RegisterRefusal::FieldKind { at: "extra".into() });
    };
    let mut out = BTreeMap::new();
    for (key, value) in map {
        let at = format!("extra.{key}");
        let field_key = FieldKey::try_from(key.clone())
            .map_err(|_| RegisterRefusal::UnknownField { at: at.clone() })?;
        let value: ExtraValue = serde_json::from_value(value.clone())
            .map_err(|_| RegisterRefusal::FieldKind { at: at.clone() })?;
        match &value {
            ExtraValue::String(s) if chars(s) > NOTE_MAX => {
                return Err(RegisterRefusal::FieldKind { at })
            }
            ExtraValue::Number(n) if !n.is_finite() => {
                return Err(RegisterRefusal::FieldKind { at })
            }
            _ => {}
        }
        if let Some((core_type, decls)) = declared {
            let decl = decls
                .iter()
                .find(|d| d.core_type == core_type && d.key == field_key)
                .ok_or_else(|| RegisterRefusal::UnknownField { at: at.clone() })?;
            if !fits(decl, &value) {
                return Err(RegisterRefusal::FieldKind { at });
            }
        }
        out.insert(field_key, value);
    }
    Ok(out)
}

/// True when `decl` allows `value`: it is of the declared kind and, for a choice, one of its values.
pub fn fits(decl: &ExtraFieldDecl, value: &ExtraValue) -> bool {
    decl.kind == value.kind()
        && !matches!(value, ExtraValue::Enum(choice) if !decl.enum_values.contains(choice))
}

/// Builds a relation from its input fields: `kind`, `from`, `to`, `description`, `valid_from`,
/// `valid_to`, `extra`. The catalogue check needs both ends' types and is the caller's.
pub fn relation(
    id: RegisterItemId,
    fields: &Map<String, Value>,
    provenance: Provenance,
) -> Result<Relation, RegisterRefusal> {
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
            return Err(RegisterRefusal::UnknownField { at: key.clone() });
        }
    }
    let kind: String = take(fields, "kind")?.ok_or(RegisterRefusal::RelationNotAllowed)?;
    let from: RegisterItemId = take(fields, "from")?.ok_or(RegisterRefusal::NotFound)?;
    let to: RegisterItemId = take(fields, "to")?.ok_or(RegisterRefusal::NotFound)?;
    let valid_from: Option<NaiveDate> = take(fields, "valid_from")?;
    let valid_to: Option<NaiveDate> = take(fields, "valid_to")?;
    if let (Some(a), Some(b)) = (valid_from, valid_to) {
        if b < a {
            return Err(RegisterRefusal::Validity);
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
pub fn declaration(decl: &ExtraFieldDecl) -> Result<(), RegisterRefusal> {
    if !(1..=80).contains(&chars(&decl.label)) {
        return Err(RegisterRefusal::core_value("label"));
    }
    let enum_ok = match decl.kind {
        ExtraFieldKind::Enum => (1..=50).contains(&decl.enum_values.len()),
        _ => decl.enum_values.is_empty(),
    };
    if enum_ok {
        Ok(())
    } else {
        Err(RegisterRefusal::FieldKind {
            at: "enum_values".into(),
        })
    }
}

/// Checks an element's parent (RegisterService.md *Internal Logic* 5): the type may have one, the
/// parent is a live element of the same type, and the chain above it does not come back to the element.
/// `parents` holds the live elements of `core_type` with each one's own parent.
// spec: ordin-desktop/components/RegisterService#RGS_PARENT_LOOP
pub fn parent(
    id: RegisterItemId,
    core_type: CoreType,
    parent: Option<RegisterItemId>,
    parents: &HashMap<RegisterItemId, Option<RegisterItemId>>,
) -> Result<(), RegisterRefusal> {
    let Some(parent) = parent else {
        return Ok(());
    };
    if !may_have_parent(core_type) {
        return Err(RegisterRefusal::ParentNotAllowed);
    }
    if parent != id && !parents.contains_key(&parent) {
        return Err(RegisterRefusal::ParentNotAllowed);
    }
    let mut at = Some(parent);
    for _ in 0..=parents.len() {
        match at {
            None => return Ok(()),
            Some(next) if next == id => return Err(RegisterRefusal::ParentLoop),
            Some(next) => at = parents.get(&next).copied().flatten(),
        }
    }
    Err(RegisterRefusal::ParentLoop)
}

/// Checks that initiative `from`, waiting for `to`, would not come to wait for itself. `waited_for`
/// gives what an initiative waits for by the tier's live `waits_for` relations.
// spec: ordin-desktop/components/RegisterService#RGS-TP-16
// spec: ordin-desktop/components/RegisterService#RGS_WAITS_LOOP
pub fn waits(
    from: RegisterItemId,
    to: RegisterItemId,
    waited_for: impl Fn(RegisterItemId) -> Vec<RegisterItemId>,
) -> Result<(), RegisterRefusal> {
    let mut seen = std::collections::HashSet::new();
    let mut next = vec![to];
    while let Some(id) = next.pop() {
        if id == from {
            return Err(RegisterRefusal::WaitsLoop);
        }
        if seen.insert(id) {
            next.extend(waited_for(id));
        }
    }
    Ok(())
}

/// The id a field declaration has in the shared register, always the same for one core type and key.
// The id of a declaration is made from the core type and the key, so two desktops that declare the same field
// name the same item, and the second one's publish is refused as stale.
// spec: ordin-desktop/components/RegisterService#RGS-WR-4
pub fn declaration_id(core_type: &str, key: &str) -> RegisterItemId {
    worked_out_id(&format!("register-field:{core_type}:{key}"))
}

/// The id of an item an import makes, always the same for one item of one place in another tool, so two
/// people who import it into a register they share make the same item.
// spec: ordin-desktop/components/RegisterService#RGS-CI-1
pub fn linked_id(connector: &str, scope: &str, external_id: &str) -> RegisterItemId {
    worked_out_id(&format!("register-link:{connector}:{scope}:{external_id}"))
}

fn worked_out_id(of: &str) -> RegisterItemId {
    use sha2::{Digest, Sha256};

    let digest = Sha256::digest(of);
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    RegisterItemId(
        uuid::Builder::from_bytes(bytes)
            .with_variant(uuid::Variant::RFC4122)
            .with_version(uuid::Version::SortRand)
            .into_uuid(),
    )
}
