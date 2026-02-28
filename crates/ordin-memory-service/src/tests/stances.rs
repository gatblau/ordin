//! The scenarios and Error Table rows of the amendment "A fact reads as a sentence: stance, subject,
//! link word, value" (MemoryService.md MEM-ST-1 to MEM-ST-9), each a test of the scenario's name.

use ordin_types::{MemoryFactId, WorkspaceId};
use serde_json::{json, Value};

use super::support::*;
use crate::model::*;

fn conversation() -> Option<FactSourceInput> {
    Some(FactSourceInput::Conversation)
}

fn doc() -> Option<FactSourceInput> {
    Some(FactSourceInput::Document(FactSource {
        origin_ref: "place:p:principles.md".to_owned(),
        version: "1".to_owned(),
    }))
}

fn using() -> Value {
    json!({ "propose": {
        "label": "often using",
        "meaning": "What the subject is often done with.",
        "object": "text",
        "single_valued": false,
    } })
}

fn uses() -> Value {
    json!({ "propose": {
        "label": "uses",
        "meaning": "What the subject uses.",
        "object": "thing",
        "single_valued": false,
    } })
}

fn with_stance(stance: Option<Value>, subject: &str, predicate: Value, object: Value) -> Value {
    let mut fact =
        json!({ "subject": { "name": subject }, "predicate": predicate, "object": object });
    if let Some(stance) = stance {
        fact["stance"] = stance;
    }
    fact
}

fn propose(label: &str) -> Value {
    json!({ "propose": { "label": label } })
}

async fn remember(
    rig: &Rig,
    w: WorkspaceId,
    source: Option<FactSourceInput>,
    items: Vec<Value>,
) -> Result<RememberFactsReceipt, crate::MemoryError> {
    rig.svc
        .remember_facts(
            rig.ordin(w),
            RememberFactsInput {
                source,
                fact_class: None,
                facts: items
                    .into_iter()
                    .map(|v| serde_json::from_value(v).expect("a fact"))
                    .collect(),
            },
        )
        .await
}

async fn kept(
    rig: &Rig,
    w: WorkspaceId,
    source: Option<FactSourceInput>,
    items: Vec<Value>,
) -> Vec<MemoryFactId> {
    let receipt = remember(rig, w, source, items).await.expect("remember");
    let mut ids = Vec::new();
    for item in receipt.items {
        rig.kept(item.id).await;
        ids.push(item.id);
    }
    ids
}

async fn listed(rig: &Rig, w: WorkspaceId) -> Vec<FactView> {
    rig.svc.list_facts(w, None).await.expect("list").items
}

async fn vocabulary(rig: &Rig, w: WorkspaceId) -> VocabularyView {
    rig.svc
        .vocabulary(MemoryPlace::Workspace(w))
        .await
        .expect("vocabulary")
}

fn stance_of(fact: &FactView) -> Option<String> {
    fact.triple
        .as_ref()
        .and_then(|t| t.stance.as_ref())
        .map(|s| s.label.clone())
}

const SUBJECT: &str = "making the correct way the easy way";
const VALUE: &str = "the simplest, most boring solution";

// Scenario: Happy path — a fact with a stance
// spec: ordin-desktop/components/MemoryService#MEM-ST-1
// spec: ordin-desktop/components/MemoryService#MEM-ST-5
// spec: ordin-desktop/components/MemoryService#MEM-ST-9
#[tokio::test]
async fn happy_path_a_fact_with_a_stance() {
    let rig = Rig::desktop().await;
    let ids = kept(
        &rig,
        rig.w1,
        conversation(),
        vec![with_stance(
            Some(json!("commitTo")),
            SUBJECT,
            using(),
            json!({ "text": VALUE }),
        )],
    )
    .await;
    let facts = listed(&rig, rig.w1).await;
    let fact = facts.iter().find(|f| f.id == ids[0]).expect("the fact");
    assert_eq!(stance_of(fact).as_deref(), Some("commit to"));
    assert_eq!(
        fact.statement,
        format!("commit to · {SUBJECT} · often using · {VALUE}")
    );
    // The triple the memory component holds has no stance: its content is subject, predicate, object.
    let stored = rig.stored(ids[0]).await.expect("the component's fact");
    assert!(stored.content.get("stance").is_none(), "{}", stored.content);
    rig.stop().await;
}

// Scenario: Happy path — a fact without a stance
// spec: ordin-desktop/components/MemoryService#MEM-ST-1
#[tokio::test]
async fn happy_path_a_fact_without_a_stance() {
    let rig = Rig::desktop().await;
    let target = json!({ "propose": {
        "label": "target year", "meaning": "The year a goal is due.", "object": "number", "single_valued": true,
    } });
    let ids = kept(
        &rig,
        rig.w1,
        conversation(),
        vec![with_stance(
            None,
            "Manchester zero carbon goal",
            target,
            json!({ "number": { "value": "2038" } }),
        )],
    )
    .await;
    let facts = listed(&rig, rig.w1).await;
    let fact = facts.iter().find(|f| f.id == ids[0]).expect("the fact");
    assert_eq!(stance_of(fact), None);
    assert_eq!(
        fact.statement,
        "Manchester zero carbon goal · target year · 2038"
    );
    rig.stop().await;
}

// Scenario: Error case — "commitment" as a link word (Error Table: a stance word proposed as a link word)
// spec: ordin-desktop/components/MemoryService#MEM-ST-6
#[tokio::test]
async fn error_case_commitment_as_a_link_word() {
    let rig = Rig::desktop().await;
    let commitment = json!({ "propose": {
        "label": "commitment", "meaning": "What is committed to.", "object": "text", "single_valued": false,
    } });
    let e = remember(
        &rig,
        rig.w1,
        conversation(),
        vec![with_stance(
            None,
            SUBJECT,
            commitment,
            json!({ "text": VALUE }),
        )],
    )
    .await
    .unwrap_err();
    assert_eq!(e.code(), "MEM_TERM_PROPOSAL_INVALID");
    let text = e.tool_text();
    assert!(
        text.starts_with("facts[0].predicate.propose.label: \"commitment\" is a stated position"),
        "{text}"
    );
    assert!(text.contains("Put it in stance"), "{text}");
    rig.stop().await;
}

// Error Table: a stance word used by key as a link word (kept before MEM-ST-6).
// spec: ordin-desktop/components/MemoryService#MEM-ST-6
#[tokio::test]
async fn error_a_stance_word_kept_earlier_is_refused_when_used() {
    let rig = Rig::desktop().await;
    vocabulary(&rig, rig.w1).await;
    rig.execute(&format!(
        "INSERT INTO memory_terms (place_key, term_key, label, label_norm, meaning, object_kind, \
         single_valued, origin, agent_instance_id, merged_into, created_at, renamed_at) VALUES \
         ('ws:{}', 'policy', 'policy', 'policy', 'A policy.', 'text', 0, 'ordin', NULL, NULL, \
         '2026-01-01T00:00:00.000Z', NULL)",
        rig.w1
    ))
    .await;
    let e = remember(
        &rig,
        rig.w1,
        conversation(),
        vec![with_stance(
            None,
            SUBJECT,
            json!("policy"),
            json!({ "text": VALUE }),
        )],
    )
    .await
    .unwrap_err();
    assert_eq!(e.code(), "MEM_TERM_PROPOSAL_INVALID");
    assert!(e
        .tool_text()
        .starts_with("facts[0].predicate: \"policy\" is a stated position"));
    rig.stop().await;
}

// Scenario: Edge case — a stance in non-canonical form
// spec: ordin-desktop/components/MemoryService#MEM-ST-3
#[tokio::test]
async fn edge_case_a_stance_in_non_canonical_form() {
    let rig = Rig::desktop().await;
    let ids = kept(
        &rig,
        rig.w1,
        conversation(),
        vec![with_stance(
            Some(propose("  Prefer   To ")),
            SUBJECT,
            using(),
            json!({ "text": VALUE }),
        )],
    )
    .await;
    let facts = listed(&rig, rig.w1).await;
    let fact = facts.iter().find(|f| f.id == ids[0]).expect("the fact");
    assert_eq!(stance_of(fact).as_deref(), Some("prefer to"));
    let v = vocabulary(&rig, rig.w1).await;
    let added = v
        .stances
        .iter()
        .find(|s| s.label == "prefer to")
        .expect("the stance");
    assert_eq!(added.key, "preferTo");
    assert_eq!(added.added_by, TermOrigin::Ordin);
    rig.stop().await;
}

// Scenario: Error case — a tensed stance (Error Table: a stance proposal out of bounds or tensed)
// spec: ordin-desktop/components/MemoryService#MEM-ST-3
#[tokio::test]
async fn error_case_a_tensed_stance() {
    let rig = Rig::desktop().await;
    for label in ["committed to", "commits to", "one two three four five"] {
        let e = remember(
            &rig,
            rig.w1,
            conversation(),
            vec![with_stance(
                Some(propose(label)),
                SUBJECT,
                using(),
                json!({ "text": VALUE }),
            )],
        )
        .await
        .unwrap_err();
        assert_eq!(e.code(), "MEM_STANCE_INVALID", "{label}");
        assert_eq!(
            e.tool_text(),
            "facts[0].stance.propose.label: a stance is 1 to 4 words in base form, such as \"commit to\", not \"committed to\" or \"commits to\"."
        );
    }
    // Nothing was added.
    assert_eq!(vocabulary(&rig, rig.w1).await.stances.len(), 5);
    rig.stop().await;
}

// Scenario: Edge case — an existing stance is reused
// spec: ordin-desktop/components/MemoryService#MEM-ST-4
#[tokio::test]
async fn edge_case_an_existing_stance_is_reused() {
    let rig = Rig::desktop().await;
    let ids = kept(
        &rig,
        rig.w1,
        conversation(),
        vec![with_stance(
            Some(propose("Commit to")),
            SUBJECT,
            using(),
            json!({ "text": VALUE }),
        )],
    )
    .await;
    let v = vocabulary(&rig, rig.w1).await;
    assert_eq!(v.stances.len(), 5, "no new stance");
    let facts = listed(&rig, rig.w1).await;
    let fact = facts.iter().find(|f| f.id == ids[0]).expect("the fact");
    let stance = fact
        .triple
        .as_ref()
        .and_then(|t| t.stance.clone())
        .expect("a stance");
    assert_eq!(stance.key, "commitTo");
    rig.stop().await;
}

// Scenario: Edge case — the stance is not part of the fact's identity
// spec: ordin-desktop/components/MemoryService#MEM-ST-5
#[tokio::test]
async fn edge_case_the_stance_is_not_part_of_the_facts_identity() {
    let rig = Rig::desktop().await;
    // The word first, so both writes name it by key and differ only in their stance.
    kept(
        &rig,
        rig.w1,
        conversation(),
        vec![with_stance(
            None,
            "Z",
            uses(),
            json!({ "thing": { "name": "W" } }),
        )],
    )
    .await;
    let first = kept(
        &rig,
        rig.w1,
        doc(),
        vec![with_stance(
            Some(json!("prefer")),
            "X",
            json!("uses"),
            json!({ "thing": { "name": "Y" } }),
        )],
    )
    .await;
    let second = kept(
        &rig,
        rig.w1,
        doc(),
        vec![with_stance(
            Some(json!("commitTo")),
            "X",
            json!("uses"),
            json!({ "thing": { "name": "Y" } }),
        )],
    )
    .await;
    assert_eq!(first, second, "memory holds one fact");
    let facts: Vec<FactView> = listed(&rig, rig.w1)
        .await
        .into_iter()
        .filter(|f| f.triple.as_ref().is_some_and(|t| t.subject.name == "X"))
        .collect();
    assert_eq!(facts.len(), 1);
    assert_eq!(stance_of(&facts[0]).as_deref(), Some("commit to"));
    // A write with no stance leaves it unchanged.
    kept(
        &rig,
        rig.w1,
        doc(),
        vec![with_stance(
            None,
            "X",
            json!("uses"),
            json!({ "thing": { "name": "Y" } }),
        )],
    )
    .await;
    let again = listed(&rig, rig.w1).await;
    let x = again
        .iter()
        .find(|f| f.triple.as_ref().is_some_and(|t| t.subject.name == "X"))
        .expect("X");
    assert_eq!(stance_of(x).as_deref(), Some("commit to"));
    rig.stop().await;
}

// Scenario: Edge case — stances that look alike are suggested and merged
// spec: ordin-desktop/components/MemoryService#MEM-ST-7
#[tokio::test]
async fn edge_case_stances_that_look_alike_are_suggested_and_merged() {
    let rig = Rig::desktop().await;
    let ids = kept(
        &rig,
        rig.w1,
        conversation(),
        vec![
            with_stance(
                Some(propose("rely on")),
                "A",
                uses(),
                json!({ "thing": { "name": "B" } }),
            ),
            with_stance(
                Some(propose("relying on")),
                "C",
                json!("uses"),
                json!({ "thing": { "name": "D" } }),
            ),
        ],
    )
    .await;
    let v = vocabulary(&rig, rig.w1).await;
    assert!(
        v.alike
            .contains(&("relyOn".to_owned(), "relyingOn".to_owned())),
        "{:?}",
        v.alike
    );
    let place = MemoryPlace::Workspace(rig.w1);
    let kept_stance = rig
        .svc
        .merge_stance(place, "relyingOn".to_owned(), "relyOn".to_owned())
        .await
        .expect("merge");
    assert_eq!(kept_stance.label, "rely on");
    assert_eq!(kept_stance.fact_count, 2);
    let facts = listed(&rig, rig.w1).await;
    for id in ids {
        let fact = facts.iter().find(|f| f.id == id).expect("the fact");
        assert_eq!(stance_of(fact).as_deref(), Some("rely on"));
    }
    let v = vocabulary(&rig, rig.w1).await;
    assert!(!v.stances.iter().any(|s| s.key == "relyingOn"));
    assert!(v.alike.is_empty());
    rig.stop().await;
}

// Scenario: Edge case — a declined pair is not suggested again
// spec: ordin-desktop/components/MemoryService#MEM-ST-7
#[tokio::test]
async fn edge_case_a_declined_pair_is_not_suggested_again() {
    let rig = Rig::desktop().await;
    kept(
        &rig,
        rig.w1,
        conversation(),
        vec![
            with_stance(
                Some(propose("rely on")),
                "A",
                uses(),
                json!({ "thing": { "name": "B" } }),
            ),
            with_stance(
                Some(propose("relying on")),
                "C",
                json!("uses"),
                json!({ "thing": { "name": "D" } }),
            ),
        ],
    )
    .await;
    let place = MemoryPlace::Workspace(rig.w1);
    rig.svc
        .stances_not_alike(place, "relyingOn".to_owned(), "relyOn".to_owned())
        .await
        .expect("not alike");
    assert!(vocabulary(&rig, rig.w1).await.alike.is_empty());
    rig.stop().await;
}

// Error Table: a stance key not in the place (tool and Service API).
// spec: ordin-desktop/components/MemoryService#MEM-ST-5
#[tokio::test]
async fn error_a_stance_key_not_in_the_place() {
    let rig = Rig::desktop().await;
    let e = remember(
        &rig,
        rig.w1,
        conversation(),
        vec![with_stance(
            Some(json!("pledgeTo")),
            SUBJECT,
            using(),
            json!({ "text": VALUE }),
        )],
    )
    .await
    .unwrap_err();
    assert_eq!(e.code(), "MEM_STANCE_UNKNOWN");
    assert_eq!(
        e.tool_text(),
        "facts[0].stance: not a stance of this place. Use a listed stance or propose one."
    );
    let place = MemoryPlace::Workspace(rig.w1);
    for (key, into) in [
        ("commitTo", "commitTo"),
        ("nothing", "prefer"),
        ("prefer", "nothing"),
    ] {
        let e = rig
            .svc
            .merge_stance(place, key.to_owned(), into.to_owned())
            .await
            .unwrap_err();
        assert_eq!(e.code(), "MEM_STANCE_UNKNOWN", "{key} {into}");
    }
    let e = rig
        .svc
        .stances_not_alike(place, "nothing".to_owned(), "prefer".to_owned())
        .await
        .unwrap_err();
    assert_eq!(e.code(), "MEM_STANCE_UNKNOWN");
    rig.stop().await;
}

// Error Table: a place full at 100 stances.
// spec: ordin-desktop/components/MemoryService#MEM-ST-2
#[tokio::test]
async fn error_a_place_full_at_100_stances() {
    let rig = Rig::desktop().await;
    vocabulary(&rig, rig.w1).await;
    for n in 0..95 {
        rig.execute(&format!(
            "INSERT INTO memory_stances (place_key, stance_key, label, label_norm, origin, \
             agent_instance_id, merged_into, created_at) VALUES ('ws:{}', 'k{n}', 'stance {n}', \
             'stance {n}', 'ordin', NULL, NULL, '2026-01-01T00:00:00.000Z')",
            rig.w1
        ))
        .await;
    }
    let e = remember(
        &rig,
        rig.w1,
        conversation(),
        vec![with_stance(
            Some(propose("aim for")),
            SUBJECT,
            using(),
            json!({ "text": VALUE }),
        )],
    )
    .await
    .unwrap_err();
    assert_eq!(e.code(), "MEM_TOO_MANY_STANCES");
    assert_eq!(
        e.tool_text(),
        "This place holds 100 stances. Use a listed stance."
    );
    rig.stop().await;
}

// Error Table: a stance on a passage.
// spec: ordin-desktop/components/MemoryService#MEM-ST-5
#[tokio::test]
async fn error_a_stance_on_a_passage() {
    let rig = Rig::desktop().await;
    let e = rig
        .svc
        .remember_facts(
            rig.ordin(rig.w1),
            RememberFactsInput {
                source: conversation(),
                fact_class: Some(crate::remember::PASSAGE_CLASS.to_owned()),
                facts: vec![serde_json::from_value(with_stance(
                    Some(json!("commitTo")),
                    SUBJECT,
                    using(),
                    json!({ "text": VALUE }),
                ))
                .expect("a fact")],
            },
        )
        .await
        .unwrap_err();
    assert_eq!(e.code(), "MEM_CLASS_INVALID");
    rig.stop().await;
}

// MEM-ST-2: the five seed stances.
// spec: ordin-desktop/components/MemoryService#MEM-ST-2
#[tokio::test]
async fn the_five_seed_stances() {
    let rig = Rig::desktop().await;
    let v = vocabulary(&rig, rig.w1).await;
    let labels: Vec<&str> = v.stances.iter().map(|s| s.label.as_str()).collect();
    assert_eq!(labels, ["avoid", "commit to", "must", "must not", "prefer"]);
    assert!(v
        .stances
        .iter()
        .all(|s| s.added_by == TermOrigin::Seed && s.fact_count == 0));
    rig.stop().await;
}
