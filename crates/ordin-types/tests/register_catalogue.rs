//! Plan 47 Phase 1: the relation catalogue and its checks (SharedTypes.md ST-TS-1; RegisterService.md
//! *Shared Context*, *Acceptance Criteria*).

use ordin_types::domain::register::{
    check_relation, is_dependency_kind, relation_allowed, CoreType, LiveRelation, RelationEnd,
    RelationRefusal, DEPENDENCY_KINDS, RELATION_CATALOGUE,
};
use CoreType::*;

fn end(id: u32, core_type: CoreType) -> RelationEnd<u32> {
    RelationEnd { id, core_type }
}

fn check(
    kind: &str,
    from: RelationEnd<u32>,
    to: RelationEnd<u32>,
    live: &[(&'static str, u32, u32)],
) -> Result<(), RelationRefusal> {
    check_relation(
        kind,
        from,
        to,
        live.iter().map(|(kind, from, to)| LiveRelation {
            kind,
            from: *from,
            to: *to,
        }),
    )
}

/// The Gherkin table "Every row of the relation catalogue is accepted", in its order.
const ROWS: [(&str, CoreType, CoreType); 31] = [
    ("supports", Application, BusinessCapability),
    ("uses", Application, ItComponent),
    ("provided_by", Interface, Application),
    ("consumed_by", Interface, Application),
    ("owns", Organisation, Application),
    ("changes", Initiative, Application),
    ("changes", Initiative, ItComponent),
    ("contributes_to", Initiative, Objective),
    ("replaces", Application, Application),
    ("replaces", ItComponent, ItComponent),
    ("depends_on", Application, Application),
    ("depends_on", ItComponent, ItComponent),
    ("owns", Organisation, ItComponent),
    ("owns", Organisation, Process),
    ("owns", Organisation, DataObject),
    ("owns", Organisation, Initiative),
    ("provides", Provider, ItComponent),
    ("provides", Provider, Application),
    ("groups", TechnicalStack, ItComponent),
    ("groups", Platform, Application),
    ("supports", Application, Process),
    ("accesses", Application, DataObject),
    ("creates", Application, DataObject),
    ("carries", Interface, DataObject),
    ("changes", Initiative, BusinessCapability),
    ("changes", Initiative, Process),
    ("improves", Objective, BusinessCapability),
    ("changes", Initiative, Interface),
    ("changes", Initiative, DataObject),
    ("changes", Initiative, Platform),
    ("waits_for", Initiative, Initiative),
];

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
// spec: ordin-desktop/components/SharedTypes#ST-TP-2
// spec: ordin-desktop/components/SharedTypes#ST-TP-4
#[test]
fn the_catalogue_is_the_31_rows_in_order() {
    assert_eq!(RELATION_CATALOGUE, &ROWS[..]);
}

/// The desktop's screens keep a copy of the catalogue, for what the relation form offers.
// spec: ordin-desktop/components/ScreensModule#SM-RG-19
#[test]
fn the_screens_list_the_same_rows_in_the_same_order() {
    let model = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/desktop/ui/src/lib/views/register/register-model.ts"
    ))
    .expect("the screens' relation list");
    let (_, list) = model
        .split_once("export const RELATIONS")
        .expect("RELATIONS is in the file");
    let (list, _) = list.split_once("];").expect("the list ends");
    let shown: Vec<String> = list
        .lines()
        .skip(1)
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect();
    let expected: Vec<String> = RELATION_CATALOGUE
        .iter()
        .map(|(kind, from, to)| format!("['{kind}', '{}', '{}'],", from.as_str(), to.as_str()))
        .collect();
    assert_eq!(shown, expected);
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[test]
fn every_catalogue_row_is_accepted() {
    for (n, (kind, from, to)) in ROWS.iter().enumerate() {
        assert_eq!(
            check(kind, end(1, *from), end(2, *to), &[]),
            Ok(()),
            "row {}",
            n + 1
        );
    }
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[test]
fn every_core_type_appears_in_the_catalogue() {
    for t in CoreType::ALL {
        assert!(
            RELATION_CATALOGUE
                .iter()
                .any(|(_, f, to)| *f == t || *to == t),
            "{t:?}"
        );
    }
}

/// One refused pair per core type, as `from`: the catalogue has no row for it.
// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[test]
fn one_refused_pair_per_core_type() {
    let refused: [(&str, CoreType, CoreType); 12] = [
        ("owns", Application, Organisation),
        ("uses", ItComponent, Application),
        ("supports", BusinessCapability, Application),
        ("uses", Process, DataObject),
        ("supports", Organisation, Process),
        ("carries", DataObject, Interface),
        ("provided_by", Interface, ItComponent),
        ("supports", Provider, Process),
        ("groups", TechnicalStack, Application),
        ("contributes_to", Initiative, BusinessCapability),
        ("changes", Objective, Application),
        ("groups", Platform, ItComponent),
    ];
    for (kind, from, to) in refused {
        assert!(
            !relation_allowed(kind, from, to),
            "{kind} {from:?} → {to:?}"
        );
        assert_eq!(
            check(kind, end(1, from), end(2, to), &[]),
            Err(RelationRefusal::NotAllowed)
        );
    }
    // The other Gherkin rows of "pairs the catalogue does not allow".
    for (kind, from, to) in [
        ("replaces", Application, ItComponent),
        ("provides", Application, Provider),
        ("groups", Application, Platform),
        ("made_up", Application, Application),
        ("improves", BusinessCapability, Objective),
        ("changes", Interface, Initiative),
        ("changes", DataObject, Initiative),
        ("changes", Platform, Initiative),
    ] {
        assert_eq!(
            check(kind, end(1, from), end(2, to), &[]),
            Err(RelationRefusal::NotAllowed),
            "{kind}"
        );
    }
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[test]
fn a_second_provider_of_an_interface_is_refused() {
    let live = [("provided_by", 1, 2)];
    assert_eq!(
        check("provided_by", end(1, Interface), end(3, Application), &live),
        Err(RelationRefusal::Cardinality)
    );
    // Many consumers stay allowed.
    let live = [("consumed_by", 1, 2)];
    assert_eq!(
        check("consumed_by", end(1, Interface), end(3, Application), &live),
        Ok(())
    );
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[test]
fn a_duplicate_live_relation_is_refused() {
    let live = [("depends_on", 1, 2)];
    assert_eq!(
        check(
            "depends_on",
            end(1, Application),
            end(2, Application),
            &live
        ),
        Err(RelationRefusal::Cardinality)
    );
    assert_eq!(
        check(
            "depends_on",
            end(1, Application),
            end(3, Application),
            &live
        ),
        Ok(())
    );
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[test]
fn replaces_itself_is_refused() {
    assert_eq!(
        check("replaces", end(1, Application), end(1, Application), &[]),
        Err(RelationRefusal::Cardinality)
    );
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[test]
fn depends_on_itself_is_refused() {
    assert_eq!(
        check("depends_on", end(1, Application), end(1, Application), &[]),
        Err(RelationRefusal::Cardinality)
    );
}

// spec: ordin-desktop/components/SharedTypes#ST-TS-1
#[test]
fn the_dependency_kinds_are_three() {
    assert_eq!(DEPENDENCY_KINDS, &["depends_on", "uses", "consumed_by"]);
    assert!(is_dependency_kind("consumed_by"));
    assert!(!is_dependency_kind("supports"));
}

#[test]
fn refusal_codes_are_registered_to_the_register_service() {
    for r in [RelationRefusal::NotAllowed, RelationRefusal::Cardinality] {
        let entry = ordin_types::error_registry::lookup(r.code()).expect("registered");
        assert_eq!(entry.owner_crate, "ordin-register");
        assert_eq!(entry.http_status, Some(400));
    }
}

#[test]
fn core_types_use_their_wire_names() {
    for t in CoreType::ALL {
        assert_eq!(
            serde_json::to_string(&t).unwrap(),
            format!("\"{}\"", t.as_str())
        );
    }
    assert!(serde_json::from_str::<CoreType>("\"service\"").is_err());
}
