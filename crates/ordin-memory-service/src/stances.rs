//! A fact's stance (MemoryService.md amendment 2026-02-18, MEM-ST-1 to MEM-ST-9): how a statement is
//! held ("commit to", "prefer"), kept beside the fact in `memory_fact_refs.stance_key` and the place's
//! own `memory_stances`, never in the triple the memory component holds, so it is never part of a
//! fact's identity.

use std::collections::{HashMap, HashSet};

use memory::types::ports::PiiDetector;
use ordin_types::time::Timestamp;
use ordin_types::{AgentInstanceId, MemoryFactId};
use serde_json::json;

use crate::db::q;
use crate::error::MemoryError;
use crate::model::{
    MemoryCaller, MemoryPlace, StanceInput, StanceProposal, StanceRef, StanceView, TermOrigin,
};
use crate::service::{Inner, MemoryService};
use crate::store;

/// A place's most stances, merged ones included (MEM-ST-2).
pub(crate) const STANCES_MAX: u64 = 100;
/// A stance label's most characters and words (MEM-ST-1, MEM-ST-3).
const STANCE_MAX_CHARS: usize = 40;
const STANCE_MAX_WORDS: usize = 4;
/// The most pairs `alike` lists (MEM-ST-9).
const ALIKE_MAX: usize = 20;

/// The seed stances of a place (MEM-ST-2): key and label.
// spec: ordin-desktop/components/MemoryService#MEM-ST-2
pub const SEED_STANCES: [(&str, &str); 5] = [
    ("commitTo", "commit to"),
    ("prefer", "prefer"),
    ("avoid", "avoid"),
    ("must", "must"),
    ("mustNot", "must not"),
];

/// MEM-ST-6: the words that name a kind of stated position, refused as link words.
const STANCE_WORDS: [&str; 10] = [
    "commitment",
    "preference",
    "rule",
    "principle",
    "policy",
    "stance",
    "belief",
    "decision",
    "guideline",
    "requirement",
];

/// MEM-ST-6: the label, normalised as MEM-TR-13 (c) normalises, names a stated position, in the
/// singular or with a final `s`.
// spec: ordin-desktop/components/MemoryService#MEM-ST-6
pub(crate) fn is_stance_word(label: &str) -> bool {
    let spaced: String = label
        .chars()
        .map(|c| if c == '_' || c == '-' { ' ' } else { c })
        .collect();
    let norm = memory::text::normalise_name(&spaced);
    STANCE_WORDS
        .iter()
        .any(|w| norm == *w || norm.strip_suffix('s') == Some(*w))
}

/// MEM-ST-3: the canonical form of a proposed label (trimmed, lower case, one space between words),
/// or `None` when it is out of bounds, holds another character, or starts with a tensed word.
// spec: ordin-desktop/components/MemoryService#MEM-ST-3
pub(crate) fn canonical_stance(label: &str) -> Option<String> {
    let words: Vec<String> = label.split_whitespace().map(str::to_lowercase).collect();
    let canonical = words.join(" ");
    let chars = canonical.chars().count();
    if chars == 0 || chars > STANCE_MAX_CHARS || words.len() > STANCE_MAX_WORDS {
        return None;
    }
    if !canonical
        .chars()
        .all(|c| c.is_alphabetic() || c == ' ' || c == '-' || c == '\'')
    {
        return None;
    }
    let first = words.first()?;
    let tensed = first.ends_with("ed")
        || (first.ends_with('s')
            && !first.ends_with("ss")
            && !first.ends_with("us")
            && !first.ends_with("is"));
    (!tensed).then_some(canonical)
}

/// The Levenshtein distance of two labels, by character.
fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            let next = (row[j + 1] + 1).min(row[j] + 1).min(prev + cost);
            prev = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

/// MEM-ST-7: two canonical labels look alike when they differ only in one word that is the other's
/// with `ing` or `e` added or removed, or when they are 1 or 2 edits apart and both are longer than
/// 4 characters.
// spec: ordin-desktop/components/MemoryService#MEM-ST-7
pub(crate) fn looks_alike(a: &str, b: &str) -> bool {
    if a == b {
        return false;
    }
    let wa: Vec<&str> = a.split(' ').collect();
    let wb: Vec<&str> = b.split(' ').collect();
    if wa.len() == wb.len() {
        let differing: Vec<(&&str, &&str)> =
            wa.iter().zip(wb.iter()).filter(|(x, y)| x != y).collect();
        if let [(x, y)] = differing.as_slice() {
            let added = |long: &str, short: &str| {
                long.strip_suffix("ing") == Some(short) || long.strip_suffix('e') == Some(short)
            };
            if added(x, y) || added(y, x) {
                return true;
            }
        }
    }
    let d = levenshtein(a, b);
    (1..=2).contains(&d) && a.chars().count() > 4 && b.chars().count() > 4
}

/// One stored stance (`memory_stances`).
#[derive(Debug, Clone)]
pub(crate) struct Stance {
    pub(crate) key: String,
    pub(crate) label: String,
    pub(crate) origin: String,
    pub(crate) agent_instance_id: Option<AgentInstanceId>,
    pub(crate) merged_into: Option<String>,
}

const STANCE_COLUMNS: &str = "stance_key, label, origin, agent_instance_id, merged_into";

fn stance_of(row: &crate::db::R) -> Result<Stance, MemoryError> {
    Ok(Stance {
        key: row.text("stance_key")?,
        label: row.text("label")?,
        origin: row.text("origin")?,
        agent_instance_id: row.opt_uuid("agent_instance_id")?.map(AgentInstanceId),
        merged_into: row.opt_text("merged_into")?,
    })
}

impl Stance {
    pub(crate) fn view(&self, fact_count: u32) -> StanceView {
        let added_by = match (self.origin.as_str(), self.agent_instance_id) {
            ("seed", _) => TermOrigin::Seed,
            ("agent", Some(agent_instance_id)) => TermOrigin::Agent { agent_instance_id },
            ("hosted_agent", _) => TermOrigin::HostedAgent,
            ("team", _) => TermOrigin::Team,
            ("person", _) => TermOrigin::Person,
            _ => TermOrigin::Ordin,
        };
        StanceView {
            key: self.key.clone(),
            label: self.label.clone(),
            added_by,
            fact_count,
        }
    }
}

fn unknown_stance() -> MemoryError {
    MemoryError::NotFound {
        code: "MEM_STANCE_UNKNOWN",
    }
}

impl Inner {
    /// MEM-ST-2: the five seed stances, written the first time a place's vocabulary is read or a fact
    /// is remembered there.
    // spec: ordin-desktop/components/MemoryService#MEM-ST-2
    pub(crate) async fn seed_stances(&self, place: MemoryPlace) -> Result<(), MemoryError> {
        let place_key = store::scope_key(place);
        let seeded = store::count(
            &self.db,
            q("SELECT COUNT(*) AS n FROM memory_stances WHERE place_key = $1 AND origin = 'seed'")
                .text(place_key.clone()),
        )
        .await?;
        if seeded >= SEED_STANCES.len() as u64 {
            return Ok(());
        }
        let mut tx = self.db.begin().await?;
        let now = Timestamp::now();
        for (key, label) in SEED_STANCES {
            tx.exec(
                q(
                    "INSERT INTO memory_stances (place_key, stance_key, label, label_norm, origin, \
                     agent_instance_id, merged_into, created_at) \
                     VALUES ($1, $2, $3, $4, 'seed', NULL, NULL, $5) ON CONFLICT DO NOTHING",
                )
                .text(place_key.clone())
                .text(key)
                .text(label)
                .text(memory::text::normalise_name(label))
                .ts(now),
            )
            .await?;
        }
        tx.commit().await
    }

    pub(crate) async fn stance(
        &self,
        place: MemoryPlace,
        key: &str,
    ) -> Result<Option<Stance>, MemoryError> {
        let row = self
            .db
            .first(
                q(format!(
                    "SELECT {STANCE_COLUMNS} FROM memory_stances WHERE place_key = $1 AND stance_key = $2"
                ))
                .text(store::scope_key(place))
                .text(key),
            )
            .await?;
        row.as_ref().map(stance_of).transpose()
    }

    /// A key → the place's stance, `merged_into` followed once (MEM-ST-5).
    pub(crate) async fn live_stance(
        &self,
        place: MemoryPlace,
        key: &str,
    ) -> Result<Option<Stance>, MemoryError> {
        match self.stance(place, key).await? {
            Some(s) => match &s.merged_into {
                Some(into) => Ok(self
                    .stance(place, into)
                    .await?
                    .filter(|t| t.merged_into.is_none())),
                None => Ok(Some(s)),
            },
            None => Ok(None),
        }
    }

    async fn stance_by_label(
        &self,
        place: MemoryPlace,
        label: &str,
    ) -> Result<Option<Stance>, MemoryError> {
        let row = self
            .db
            .first(
                q(format!(
                    "SELECT {STANCE_COLUMNS} FROM memory_stances WHERE place_key = $1 \
                     AND label_norm = $2 AND merged_into IS NULL"
                ))
                .text(store::scope_key(place))
                .text(memory::text::normalise_name(label)),
            )
            .await?;
        row.as_ref().map(stance_of).transpose()
    }

    pub(crate) async fn live_stances(
        &self,
        place: MemoryPlace,
    ) -> Result<Vec<Stance>, MemoryError> {
        let rows = self
            .db
            .all(
                q(format!(
                    "SELECT {STANCE_COLUMNS} FROM memory_stances WHERE place_key = $1 \
                     AND merged_into IS NULL ORDER BY label_norm, stance_key"
                ))
                .text(store::scope_key(place)),
            )
            .await?;
        rows.iter().map(stance_of).collect()
    }

    /// MEM-TR-11's two checks on `{"label": <label>}` (MEM-ST-2).
    async fn stance_is_clean(&self, label: &str) -> Result<bool, MemoryError> {
        let screened = json!({ "label": label });
        let spans = memory::providers::LocalPiiDetector::new()
            .scan(&screened)
            .await
            .map_err(|_| MemoryError::internal())?;
        if !spans.is_empty() {
            return Ok(false);
        }
        Ok(!memory::write_pipeline::instruction_likelihood(&screened).is_instruction_like)
    }

    /// MEM-ST-5: the `index`th fact's stance — a key (a merged one followed), or a proposal checked
    /// by MEM-ST-3, reused by MEM-ST-4, or added to `pending`.
    // spec: ordin-desktop/components/MemoryService#MEM-ST-4
    // spec: ordin-desktop/components/MemoryService#MEM-ST-5
    pub(crate) async fn resolve_stance(
        &self,
        place: MemoryPlace,
        index: usize,
        input: &StanceInput,
        who: &MemoryCaller,
        pending: &mut Vec<Stance>,
    ) -> Result<Stance, MemoryError> {
        let proposal: &StanceProposal =
            match input {
                StanceInput::Key(key) => {
                    if let Some(s) = self.live_stance(place, key).await? {
                        return Ok(s);
                    }
                    return pending.iter().find(|s| &s.key == key).cloned().ok_or(
                        MemoryError::Fact {
                            code: "MEM_STANCE_UNKNOWN",
                            index,
                            field: "stance",
                        },
                    );
                }
                StanceInput::Propose { propose } => propose,
            };
        let canonical = canonical_stance(&proposal.label).ok_or(MemoryError::Fact {
            code: "MEM_STANCE_INVALID",
            index,
            field: "stance.propose.label",
        })?;
        if let Some(s) = self.stance_by_label(place, &canonical).await? {
            return Ok(s);
        }
        let norm = memory::text::normalise_name(&canonical);
        if let Some(s) = pending
            .iter()
            .find(|s| memory::text::normalise_name(&s.label) == norm)
        {
            return Ok(s.clone());
        }
        if !self.stance_is_clean(&canonical).await? {
            return Err(MemoryError::Refused {
                code: "MEM_TERM_PROPOSAL_REFUSED",
            });
        }
        let count = store::count(
            &self.db,
            q("SELECT COUNT(*) AS n FROM memory_stances WHERE place_key = $1")
                .text(store::scope_key(place)),
        )
        .await?;
        if count + pending.len() as u64 >= STANCES_MAX {
            return Err(MemoryError::Refused {
                code: "MEM_TOO_MANY_STANCES",
            });
        }
        let base = crate::triples::key_of_label(&canonical);
        let taken: HashSet<&str> = pending.iter().map(|s| s.key.as_str()).collect();
        let mut key = None;
        for candidate in std::iter::once(base.clone()).chain((2..=99).map(|n| format!("{base}{n}")))
        {
            if !taken.contains(candidate.as_str())
                && self.stance(place, &candidate).await?.is_none()
            {
                key = Some(candidate);
                break;
            }
        }
        let key = key.ok_or(MemoryError::Refused {
            code: "MEM_TOO_MANY_STANCES",
        })?;
        let (origin, agent) = match who {
            MemoryCaller::CrewMember {
                agent_instance_id, ..
            }
            | MemoryCaller::Agent {
                agent_instance_id, ..
            } => ("agent", Some(*agent_instance_id)),
            MemoryCaller::HostedAgent { .. } => ("hosted_agent", None),
            _ => ("ordin", None),
        };
        let stance = Stance {
            key,
            label: canonical,
            origin: origin.to_owned(),
            agent_instance_id: agent,
            merged_into: None,
        };
        pending.push(stance.clone());
        Ok(stance)
    }

    /// The new stances of a call, after every check passed (MEM-ST-5).
    pub(crate) async fn insert_stances(
        &self,
        place: MemoryPlace,
        pending: &[Stance],
    ) -> Result<(), MemoryError> {
        if pending.is_empty() {
            return Ok(());
        }
        let mut tx = self.db.begin().await?;
        for s in pending {
            tx.exec(
                q(
                    "INSERT INTO memory_stances (place_key, stance_key, label, label_norm, origin, \
                     agent_instance_id, merged_into, created_at) \
                     VALUES ($1, $2, $3, $4, $5, $6, NULL, $7)",
                )
                .text(store::scope_key(place))
                .text(s.key.clone())
                .text(s.label.clone())
                .text(memory::text::normalise_name(&s.label))
                .text(s.origin.clone())
                .opt_uuid(s.agent_instance_id.map(|a| a.0))
                .ts(Timestamp::now()),
            )
            .await?;
        }
        tx.commit().await?;
        for s in pending {
            tracing::info!(target: "ordin::memory", stance_key_len = s.key.len(), origin = s.origin.as_str(), "memory.stance_added");
        }
        Ok(())
    }

    /// MEM-ST-5: a kept fact's row takes the newest write's stance.
    pub(crate) async fn set_stance(
        &self,
        row: MemoryFactId,
        stance_key: &str,
    ) -> Result<(), MemoryError> {
        self.db
            .exec(
                q("UPDATE memory_fact_refs SET stance_key = $1 WHERE id = $2")
                    .text(stance_key)
                    .uuid(row.0),
            )
            .await
            .map(|_| ())
    }

    /// MEM-ST-9: the stance of a component fact, by its row, the label after `merged_into`.
    // spec: ordin-desktop/components/MemoryService#MEM-ST-9
    pub(crate) async fn stance_of_fact(
        &self,
        memory_fact_id: &str,
    ) -> Result<Option<StanceRef>, MemoryError> {
        let row = self
            .db
            .first(
                q("SELECT scope_key, stance_key FROM memory_fact_refs WHERE memory_fact_id = $1")
                    .text(memory_fact_id),
            )
            .await?;
        let Some(row) = row else { return Ok(None) };
        let Some(key) = row.opt_text("stance_key")? else {
            return Ok(None);
        };
        let place_key = row.text("scope_key")?;
        let mut key = key;
        for _ in 0..2 {
            let found = self
                .db
                .first(
                    q(format!(
                        "SELECT {STANCE_COLUMNS} FROM memory_stances WHERE place_key = $1 AND stance_key = $2"
                    ))
                    .text(place_key.clone())
                    .text(key.clone()),
                )
                .await?;
            let Some(found) = found else { break };
            let s = stance_of(&found)?;
            match s.merged_into {
                Some(into) => key = into,
                None => {
                    return Ok(Some(StanceRef {
                        key: s.key,
                        label: s.label,
                    }))
                }
            }
        }
        Ok(Some(StanceRef {
            label: key.clone(),
            key,
        }))
    }

    /// MEM-ST-9: live `kept` rows per stance key of the place.
    async fn stance_counts(&self, place: MemoryPlace) -> Result<HashMap<String, u32>, MemoryError> {
        self.db
            .all(
                q(
                    "SELECT stance_key, COUNT(*) AS n FROM memory_fact_refs WHERE scope_key = $1 \
                     AND state = 'kept' AND stance_key IS NOT NULL GROUP BY stance_key",
                )
                .text(store::scope_key(place)),
            )
            .await?
            .iter()
            .map(|r| Ok((r.text("stance_key")?, r.int("n")? as u32)))
            .collect()
    }

    /// MEM-ST-7, MEM-ST-9: the place's live stances with their fact counts, and the pairs that look
    /// alike and were not declined.
    pub(crate) async fn stances_and_alike(
        &self,
        place: MemoryPlace,
    ) -> Result<(Vec<StanceView>, Vec<(String, String)>), MemoryError> {
        self.seed_stances(place).await?;
        let counts = self.stance_counts(place).await?;
        let live = self.live_stances(place).await?;
        let declined: HashSet<(String, String)> = self
            .db
            .all(
                q("SELECT a, b FROM memory_stance_pairs_declined WHERE place_key = $1")
                    .text(store::scope_key(place)),
            )
            .await?
            .iter()
            .map(|r| Ok((r.text("a")?, r.text("b")?)))
            .collect::<Result<_, MemoryError>>()?;
        let mut alike = Vec::new();
        'outer: for (i, a) in live.iter().enumerate() {
            for b in &live[i + 1..] {
                if alike.len() >= ALIKE_MAX {
                    break 'outer;
                }
                if !looks_alike(&a.label, &b.label) {
                    continue;
                }
                let pair = if a.key.as_bytes() < b.key.as_bytes() {
                    (a.key.clone(), b.key.clone())
                } else {
                    (b.key.clone(), a.key.clone())
                };
                if !declined.contains(&pair) {
                    alike.push(pair);
                }
            }
        }
        let stances = live
            .iter()
            .map(|s| s.view(counts.get(&s.key).copied().unwrap_or(0)))
            .collect();
        Ok((stances, alike))
    }

    async fn live_or_unknown(&self, place: MemoryPlace, key: &str) -> Result<Stance, MemoryError> {
        self.stance(place, key)
            .await?
            .filter(|s| s.merged_into.is_none())
            .ok_or_else(unknown_stance)
    }
}

impl MemoryService {
    /// MEM-ST-7 `memory.merge_stance` (person only): `key` is merged into `into`, and every fact that
    /// carried `key` carries `into`, in one transaction.
    // spec: ordin-desktop/components/MemoryService#MEM-ST-7
    pub async fn merge_stance(
        &self,
        place: MemoryPlace,
        key: String,
        into: String,
    ) -> Result<StanceView, MemoryError> {
        let inner = &self.inner;
        inner.gate()?;
        if key == into {
            return Err(unknown_stance());
        }
        inner.seed_stances(place).await?;
        inner.live_or_unknown(place, &key).await?;
        let kept = inner.live_or_unknown(place, &into).await?;
        let place_key = store::scope_key(place);
        let mut tx = inner.db.begin().await?;
        tx.exec(
            q("UPDATE memory_stances SET merged_into = $1 WHERE place_key = $2 AND stance_key = $3")
                .text(into.clone())
                .text(place_key.clone())
                .text(key.clone()),
        )
        .await?;
        tx.exec(
            q("UPDATE memory_fact_refs SET stance_key = $1 WHERE scope_key = $2 AND stance_key = $3")
                .text(into.clone())
                .text(place_key.clone())
                .text(key.clone()),
        )
        .await?;
        tx.commit().await?;
        tracing::info!(target: "ordin::memory", stance_key_len = key.len(), into_len = into.len(), "memory.stance_merged");
        let count = inner.stance_counts(place).await?;
        Ok(kept.view(count.get(&into).copied().unwrap_or(0)))
    }

    /// MEM-ST-7 `memory.stances_not_alike` (person only): the pair is not suggested again.
    // spec: ordin-desktop/components/MemoryService#MEM-ST-7
    pub async fn stances_not_alike(
        &self,
        place: MemoryPlace,
        a: String,
        b: String,
    ) -> Result<(), MemoryError> {
        let inner = &self.inner;
        inner.gate()?;
        if a == b {
            return Err(unknown_stance());
        }
        inner.seed_stances(place).await?;
        inner.live_or_unknown(place, &a).await?;
        inner.live_or_unknown(place, &b).await?;
        let (a, b) = if a.as_bytes() < b.as_bytes() {
            (a, b)
        } else {
            (b, a)
        };
        inner
            .db
            .exec(
                q(
                    "INSERT INTO memory_stance_pairs_declined (place_key, a, b, declined_at) \
                     VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
                )
                .text(store::scope_key(place))
                .text(a)
                .text(b)
                .ts(Timestamp::now()),
            )
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod unit {
    use super::*;

    // spec: ordin-desktop/components/MemoryService#MEM-ST-3
    #[test]
    fn a_stance_is_canonical_and_never_tensed() {
        assert_eq!(
            canonical_stance("  Prefer   To ").as_deref(),
            Some("prefer to")
        );
        assert_eq!(canonical_stance("commit to").as_deref(), Some("commit to"));
        assert_eq!(canonical_stance("focus on").as_deref(), Some("focus on"));
        assert_eq!(canonical_stance("must not").as_deref(), Some("must not"));
        for bad in [
            "committed to",
            "commits to",
            "prefers",
            "",
            "   ",
            "one two three four five",
            "commit to 2026",
            &"a".repeat(41),
        ] {
            assert_eq!(canonical_stance(bad), None, "{bad}");
        }
    }

    // spec: ordin-desktop/components/MemoryService#MEM-ST-6
    #[test]
    fn stance_words_are_named_in_the_singular_and_plural() {
        for w in [
            "commitment",
            "Preferences",
            "rule",
            "policy",
            "requirements",
            "stance",
        ] {
            assert!(is_stance_word(w), "{w}");
        }
        assert!(!is_stance_word("often using"));
        assert!(!is_stance_word("decision date"));
    }

    // spec: ordin-desktop/components/MemoryService#MEM-ST-7
    #[test]
    fn stances_that_look_alike() {
        assert!(looks_alike("rely on", "relying on"));
        assert!(looks_alike("prioritise", "prioritize"));
        assert!(!looks_alike("prefer", "avoid"));
        assert!(!looks_alike("must", "must not"));
        assert!(!looks_alike("rely on", "rely on"));
    }
}
