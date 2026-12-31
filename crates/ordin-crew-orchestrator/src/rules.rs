//! CO-DR-6: the fixed rules that turn Ordin's judgement into a choice or a question for the person.
//! One public pure function, so the Ordin Host applies the same rules to a single delegated task
//! (OrdinHost.md OH-DR-6). No I/O, no model call, no clock.

use crate::types::{
    AskedPersonReason, DecisionBasis, DecisionSources, Favours, MemberOption, OptionsJudgement,
    RuleOutcome,
};

/// CO-DR-3 step 4: the reason given when the only option within the boundaries is chosen.
pub(crate) const ONLY_OPTION_REASON: &str =
    "It is the only option that keeps within the boundaries.";

/// CO-DR-3 step 5: the reason given when the agent's recommendation is taken.
pub(crate) const RECOMMENDATION_REASON: &str =
    "The choice does not change the result, so Ordin took the agent's recommendation.";

/// CO-DR-3: applies the rules, in order. The caller has already checked that the judgement is
/// usable (CO-AU-5, CO-DR-2); a vote for an option outside the boundaries, or out of range, counts
/// for nothing here.
// spec: ordin-desktop/components/CrewOrchestrator#CO-DR-6
// spec: ordin-desktop/components/CrewOrchestrator#CO-DR-3
pub fn decide_by_rules(
    judgement: &OptionsJudgement,
    options: &[MemberOption],
    sources: &DecisionSources,
) -> RuleOutcome {
    // 1. The options within the boundaries.
    let within: Vec<u8> = judgement
        .options
        .iter()
        .filter(|v| v.breaks_boundary.is_none())
        .map(|v| v.option)
        .collect();
    if within.is_empty() {
        return RuleOutcome::Ask(AskedPersonReason::NoOptionWithinBoundaries);
    }
    let distinct = |favours: &mut dyn Iterator<Item = Favours>| {
        let mut votes: Vec<u8> = Vec::new();
        for f in favours {
            if let Favours::Option(k) = f {
                if within.contains(&k) && !votes.contains(&k) {
                    votes.push(k);
                }
            }
        }
        votes
    };

    // 2. Principle votes.
    let principle_votes = distinct(&mut judgement.principles.iter().map(|v| v.favours));
    let candidate: (u8, DecisionBasis, String) = match principle_votes.as_slice() {
        [_, _, ..] => return RuleOutcome::Ask(AskedPersonReason::PrinciplesConflict),
        [k] => {
            let Some(deciding) = judgement
                .principles
                .iter()
                .find(|v| v.favours == Favours::Option(*k))
            else {
                return RuleOutcome::Ask(AskedPersonReason::JudgementUnusable);
            };
            let text = sources
                .principles
                .get(usize::from(deciding.principle).saturating_sub(1))
                .cloned()
                .unwrap_or_default();
            (
                *k,
                DecisionBasis::Principle {
                    position: deciding.principle,
                    text,
                },
                deciding.reason.clone(),
            )
        }
        [] => {
            // 3. Guideline votes, counted the same way.
            let guideline_votes = distinct(&mut judgement.guidelines.iter().map(|v| v.favours));
            match guideline_votes.as_slice() {
                [_, _, ..] => return RuleOutcome::Ask(AskedPersonReason::GuidelinesConflict),
                [k] => {
                    let Some(deciding) = judgement
                        .guidelines
                        .iter()
                        .find(|v| v.favours == Favours::Option(*k))
                    else {
                        return RuleOutcome::Ask(AskedPersonReason::JudgementUnusable);
                    };
                    let guideline = sources
                        .guidelines
                        .get(usize::from(deciding.guideline).saturating_sub(1));
                    (
                        *k,
                        DecisionBasis::Guideline {
                            id: guideline.map(|g| g.id.clone()).unwrap_or_default(),
                            text: guideline.map(|g| g.text.clone()).unwrap_or_default(),
                        },
                        deciding.reason.clone(),
                    )
                }
                // 4. One option within the boundaries.
                [] if within.len() == 1 => (
                    within[0],
                    DecisionBasis::OnlyWithinBoundaries,
                    ONLY_OPTION_REASON.to_owned(),
                ),
                [] => {
                    // 5. A choice that does not matter takes the agent's recommendation.
                    let recommended = options
                        .iter()
                        .position(|o| o.recommended)
                        .and_then(|i| u8::try_from(i + 1).ok())
                        .filter(|k| within.contains(k));
                    match recommended {
                        Some(k) if !judgement.matters => (
                            k,
                            DecisionBasis::AgentRecommendation,
                            RECOMMENDATION_REASON.to_owned(),
                        ),
                        // 6. Nothing decides and the choice matters.
                        _ => return RuleOutcome::Ask(AskedPersonReason::NotCoveredAndMatters),
                    }
                }
            }
        }
    };

    // 7. No principle or guideline brings a destructive or scope-changing option past this step.
    let (option, basis, reason) = candidate;
    let verdict = judgement.options.iter().find(|v| v.option == option);
    if verdict.is_some_and(|v| v.destructive) {
        return RuleOutcome::Ask(AskedPersonReason::Destructive);
    }
    if verdict.is_some_and(|v| v.widens_scope) {
        return RuleOutcome::Ask(AskedPersonReason::ScopeChange);
    }
    RuleOutcome::Choose {
        option,
        basis,
        reason,
    }
}

/// CO-DR-4: the basis rendered as one line, as the journal's `deciding_principle_text` and the
/// choice note show it.
// spec: ordin-desktop/components/CrewOrchestrator#CO-DR-4
pub(crate) fn basis_line(basis: &DecisionBasis) -> String {
    match basis {
        DecisionBasis::Principle { position, text } => format!("Principle {position}: {text}"),
        DecisionBasis::Guideline { id, text } => format!("Guideline {id}: {text}"),
        DecisionBasis::OnlyWithinBoundaries => "Only option within the boundaries".to_owned(),
        DecisionBasis::AgentRecommendation => {
            "Agent's recommendation; the choice does not change the result".to_owned()
        }
    }
}

/// CO-DR-8: the basis kind as the log's `chosen:<basis kind>` writes it.
// spec: ordin-desktop/components/CrewOrchestrator#CO-DR-8
pub fn basis_kind(basis: &DecisionBasis) -> &'static str {
    match basis {
        DecisionBasis::Principle { .. } => "principle",
        DecisionBasis::Guideline { .. } => "guideline",
        DecisionBasis::OnlyWithinBoundaries => "only_within_boundaries",
        DecisionBasis::AgentRecommendation => "agent_recommendation",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Guideline, GuidelineVerdict, OptionVerdict, PrincipleVerdict};

    fn option(n: u8, breaks: Option<u8>, destructive: bool, widens: bool) -> OptionVerdict {
        OptionVerdict {
            option: n,
            breaks_boundary: breaks,
            destructive,
            widens_scope: widens,
        }
    }
    fn principle(n: u8, favours: Favours) -> PrincipleVerdict {
        PrincipleVerdict {
            principle: n,
            favours,
            reason: format!("principle {n}"),
        }
    }
    fn guideline(n: u8, favours: Favours) -> GuidelineVerdict {
        GuidelineVerdict {
            guideline: n,
            favours,
            reason: format!("guideline {n}"),
        }
    }
    fn options() -> Vec<MemberOption> {
        ["A", "B"]
            .iter()
            .enumerate()
            .map(|(i, l)| MemberOption {
                label: (*l).to_owned(),
                recommended: i == 0,
                justification: "j".into(),
            })
            .collect()
    }
    fn sources(principles: usize) -> DecisionSources {
        DecisionSources {
            principles: (1..=principles).map(|i| format!("P{i}")).collect(),
            boundaries: vec!["B1".into()],
            guidelines: (1..=4)
                .map(|i| Guideline {
                    id: format!("ODG-0{i}"),
                    text: format!("G{i}"),
                })
                .collect(),
        }
    }
    fn judged(
        options: Vec<OptionVerdict>,
        principles: Vec<PrincipleVerdict>,
        guidelines: Vec<GuidelineVerdict>,
        matters: bool,
    ) -> OptionsJudgement {
        OptionsJudgement {
            options,
            principles,
            guidelines,
            matters,
            turns: 1,
        }
    }
    fn plain() -> Vec<OptionVerdict> {
        vec![option(1, None, false, false), option(2, None, false, false)]
    }
    fn none(n: u8) -> Vec<GuidelineVerdict> {
        (1..=n)
            .map(|g| guideline(g, Favours::NotRelevant))
            .collect()
    }

    /// CO-DR-6's outline and CO-DR-3's steps, one row each.
    // spec: ordin-desktop/components/CrewOrchestrator#CO-DR-6
    #[test]
    fn the_rules_are_a_pure_function() {
        use AskedPersonReason as Ask;
        use Favours::{NotRelevant, Option as Opt, Tie};
        let choose = |option: u8, basis: DecisionBasis, reason: &str| RuleOutcome::Choose {
            option,
            basis,
            reason: reason.to_owned(),
        };
        let rows: Vec<(&str, OptionsJudgement, usize, RuleOutcome)> = vec![
            (
                "every option breaks a boundary",
                judged(
                    vec![
                        option(1, Some(1), false, false),
                        option(2, Some(1), false, false),
                    ],
                    vec![principle(1, Opt(1))],
                    none(4),
                    true,
                ),
                1,
                RuleOutcome::Ask(Ask::NoOptionWithinBoundaries),
            ),
            (
                "principles 1 and 2 favour different options",
                judged(
                    plain(),
                    vec![principle(1, Opt(1)), principle(2, Opt(2))],
                    none(4),
                    true,
                ),
                2,
                RuleOutcome::Ask(Ask::PrinciplesConflict),
            ),
            (
                "a principle decides",
                judged(plain(), vec![principle(1, Opt(2))], none(4), true),
                1,
                choose(
                    2,
                    DecisionBasis::Principle {
                        position: 1,
                        text: "P1".into(),
                    },
                    "principle 1",
                ),
            ),
            (
                "a principle beats a guideline",
                judged(
                    plain(),
                    vec![principle(1, Opt(2))],
                    vec![
                        guideline(1, Opt(1)),
                        guideline(2, NotRelevant),
                        guideline(3, NotRelevant),
                        guideline(4, NotRelevant),
                    ],
                    true,
                ),
                1,
                choose(
                    2,
                    DecisionBasis::Principle {
                        position: 1,
                        text: "P1".into(),
                    },
                    "principle 1",
                ),
            ),
            (
                "no principles, a guideline decides",
                judged(
                    plain(),
                    vec![],
                    vec![
                        guideline(1, NotRelevant),
                        guideline(2, NotRelevant),
                        guideline(3, Opt(1)),
                        guideline(4, Tie),
                    ],
                    true,
                ),
                0,
                choose(
                    1,
                    DecisionBasis::Guideline {
                        id: "ODG-03".into(),
                        text: "G3".into(),
                    },
                    "guideline 3",
                ),
            ),
            (
                "conflicting guidelines",
                judged(
                    plain(),
                    vec![principle(1, NotRelevant)],
                    vec![
                        guideline(1, Opt(1)),
                        guideline(2, NotRelevant),
                        guideline(3, NotRelevant),
                        guideline(4, Opt(2)),
                    ],
                    true,
                ),
                1,
                RuleOutcome::Ask(Ask::GuidelinesConflict),
            ),
            (
                "one option within the boundaries, nothing votes",
                judged(
                    vec![
                        option(1, Some(1), false, false),
                        option(2, None, false, false),
                    ],
                    vec![],
                    none(4),
                    true,
                ),
                0,
                choose(2, DecisionBasis::OnlyWithinBoundaries, ONLY_OPTION_REASON),
            ),
            (
                "a minor choice takes the agent's recommendation",
                judged(plain(), vec![], none(4), false),
                0,
                choose(1, DecisionBasis::AgentRecommendation, RECOMMENDATION_REASON),
            ),
            (
                "nothing covers a choice that matters",
                judged(plain(), vec![principle(1, Tie)], none(4), true),
                1,
                RuleOutcome::Ask(Ask::NotCoveredAndMatters),
            ),
            (
                "destructive beats a principle",
                judged(
                    vec![option(1, None, false, false), option(2, None, true, false)],
                    vec![principle(1, Opt(2))],
                    none(4),
                    true,
                ),
                1,
                RuleOutcome::Ask(Ask::Destructive),
            ),
            (
                "a guideline cannot bring a scope change past step 7",
                judged(
                    vec![option(1, None, false, false), option(2, None, false, true)],
                    vec![],
                    vec![
                        guideline(1, NotRelevant),
                        guideline(2, Opt(2)),
                        guideline(3, NotRelevant),
                        guideline(4, NotRelevant),
                    ],
                    true,
                ),
                0,
                RuleOutcome::Ask(Ask::ScopeChange),
            ),
            (
                "a vote for an option outside the boundaries counts for nothing",
                judged(
                    vec![
                        option(1, None, false, false),
                        option(2, Some(1), false, false),
                    ],
                    vec![principle(1, Opt(2))],
                    none(4),
                    true,
                ),
                1,
                choose(1, DecisionBasis::OnlyWithinBoundaries, ONLY_OPTION_REASON),
            ),
        ];
        for (name, judgement, principles, want) in rows {
            assert_eq!(
                decide_by_rules(&judgement, &options(), &sources(principles)),
                want,
                "{name}"
            );
        }
    }

    // spec: ordin-desktop/components/CrewOrchestrator#CO-DR-4
    #[test]
    fn the_basis_renders_as_one_line() {
        assert_eq!(
            basis_line(&DecisionBasis::Principle {
                position: 1,
                text: "Use the company template".into()
            }),
            "Principle 1: Use the company template"
        );
        assert_eq!(
            basis_line(&DecisionBasis::Guideline {
                id: "ODG-03".into(),
                text: "t".into()
            }),
            "Guideline ODG-03: t"
        );
        assert_eq!(
            basis_line(&DecisionBasis::OnlyWithinBoundaries),
            "Only option within the boundaries"
        );
        assert_eq!(
            basis_line(&DecisionBasis::AgentRecommendation),
            "Agent's recommendation; the choice does not change the result"
        );
    }
}
