//! CO-AU: the parts of an autonomous decision that are fixed code and call nothing: the text that
//! asks a member for options, the reading of its reply, and the rules that turn Ordin's judgement
//! into a choice or a question for the person. The principles' and options' text never reaches
//! these rules; only positions do.

use serde::Deserialize;

use crate::types::{AskedPersonReason, DecisionSources, Favours, MemberOption, OptionsJudgement};

/// CO-AU-2: what a member is told when its question will be decided from the principles.
// spec: ordin-desktop/components/CrewOrchestrator#CO-AU-2
pub const OPTIONS_REQUEST: &str = "Before Ordin decides, ask your question again as options. Ask it as one question whose whole text is this JSON and nothing else: {\"options\":[{\"label\":\"…\",\"recommended\":true,\"justification\":\"…\"}]}. Give 2 to 4 options. Each label at most 80 characters, each justification at most 500. Mark exactly one option as recommended.";

/// CO-AU-2: the reply with the options is cut to 4,000 characters (not CO-PQ-1's 500).
pub const MAX_OPTIONS_REPLY: usize = 4_000;

/// CO-AU-12: at most this many principles, boundaries and options reach Ordin's judgement.
pub(crate) const MAX_PRINCIPLES: usize = 20;
pub(crate) const MAX_BOUNDARIES: usize = 20;
const MAX_OPTIONS: usize = 4;
const MAX_LABEL: usize = 80;
const MAX_JUSTIFICATION: usize = 500;

#[derive(Deserialize)]
struct Reply {
    options: Vec<serde_json::Value>,
}

/// CO-AU-3: the usable options of a member's reply, at most 4. Fewer than 2 means the person is
/// asked (`TooFewOptions`); the caller decides that.
// spec: ordin-desktop/components/CrewOrchestrator#CO-AU-3
pub fn parse_options(reply: &str) -> Vec<MemberOption> {
    let Ok(reply) = serde_json::from_str::<Reply>(reply) else {
        return Vec::new();
    };
    let mut usable: Vec<MemberOption> = Vec::new();
    for item in reply.options {
        if usable.len() == MAX_OPTIONS {
            break;
        }
        let text = |key: &str| item.get(key).and_then(|v| v.as_str()).map(str::trim);
        let (Some(label), Some(justification)) = (text("label"), text("justification")) else {
            continue;
        };
        let label_len = label.chars().count();
        let justification_len = justification.chars().count();
        if !(1..=MAX_LABEL).contains(&label_len)
            || !(1..=MAX_JUSTIFICATION).contains(&justification_len)
            || usable.iter().any(|o| o.label == label)
        {
            continue;
        }
        usable.push(MemberOption {
            label: label.to_owned(),
            recommended: item
                .get("recommended")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            justification: justification.to_owned(),
        });
    }
    if usable.iter().filter(|o| o.recommended).count() != 1 {
        for option in &mut usable {
            option.recommended = false;
        }
    }
    usable
}

/// CO-AU-5, CO-DR-2: whether Ordin's judgement can be used. It must hold one verdict per option,
/// per principle and per guideline, each in order with positions 1..n, name only boundaries that
/// exist and favour only options that exist. An unusable judgement means the person is asked
/// (`JudgementUnusable`); the caller decides that.
// spec: ordin-desktop/components/CrewOrchestrator#CO-DR-2
pub fn usable(judgement: &OptionsJudgement, options: usize, sources: &DecisionSources) -> bool {
    let in_order = |positions: &mut dyn Iterator<Item = u8>, n: usize| {
        let seen: Vec<u8> = positions.collect();
        seen.len() == n
            && seen
                .iter()
                .enumerate()
                .all(|(i, p)| usize::from(*p) == i + 1)
    };
    let favours_fits = |f: Favours| match f {
        Favours::Option(k) => (1..=options).contains(&usize::from(k)),
        Favours::Tie | Favours::NotRelevant => true,
    };
    in_order(&mut judgement.options.iter().map(|v| v.option), options)
        && in_order(
            &mut judgement.principles.iter().map(|v| v.principle),
            sources.principles.len(),
        )
        && in_order(
            &mut judgement.guidelines.iter().map(|v| v.guideline),
            sources.guidelines.len(),
        )
        && judgement.options.iter().all(|v| {
            v.breaks_boundary
                .is_none_or(|b| (1..=sources.boundaries.len()).contains(&usize::from(b)))
        })
        && judgement.principles.iter().all(|v| favours_fits(v.favours))
        && judgement.guidelines.iter().all(|v| favours_fits(v.favours))
}

/// CO-AU-8, CO-AU-14: the snake-case name of a reason, as the journal and the log write it.
pub fn reason_name(reason: AskedPersonReason) -> &'static str {
    match reason {
        AskedPersonReason::TooFewOptions => "too_few_options",
        AskedPersonReason::NoOptionWithinBoundaries => "no_option_within_boundaries",
        AskedPersonReason::Tie => "tie",
        AskedPersonReason::PrinciplesConflict => "principles_conflict",
        AskedPersonReason::JudgementUnusable => "judgement_unusable",
        // spec: ordin-desktop/components/CrewOrchestrator#CO-DR-4
        AskedPersonReason::GuidelinesConflict => "guidelines_conflict",
        AskedPersonReason::Destructive => "destructive",
        AskedPersonReason::ScopeChange => "scope_change",
        AskedPersonReason::NotCoveredAndMatters => "not_covered_and_matters",
        AskedPersonReason::AnswerLimit => "answer_limit",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Guideline, GuidelineVerdict, OptionVerdict, PrincipleVerdict};

    fn option(n: u8, breaks: Option<u8>) -> OptionVerdict {
        OptionVerdict {
            option: n,
            breaks_boundary: breaks,
            destructive: false,
            widens_scope: false,
        }
    }

    fn principle(n: u8, favours: Favours) -> PrincipleVerdict {
        PrincipleVerdict {
            principle: n,
            favours,
            reason: format!("reason {n}"),
        }
    }

    fn guideline(n: u8, favours: Favours) -> GuidelineVerdict {
        GuidelineVerdict {
            guideline: n,
            favours,
            reason: format!("reason {n}"),
        }
    }

    fn judged(
        options: Vec<OptionVerdict>,
        principles: Vec<PrincipleVerdict>,
        guidelines: Vec<GuidelineVerdict>,
    ) -> OptionsJudgement {
        OptionsJudgement {
            options,
            principles,
            guidelines,
            matters: true,
            turns: 1,
        }
    }

    fn sources(principles: usize, boundaries: usize, guidelines: usize) -> DecisionSources {
        DecisionSources {
            principles: (1..=principles).map(|i| format!("P{i}")).collect(),
            boundaries: (1..=boundaries).map(|i| format!("B{i}")).collect(),
            guidelines: (1..=guidelines)
                .map(|i| Guideline {
                    id: format!("ODG-0{i}"),
                    text: format!("G{i}"),
                })
                .collect(),
        }
    }

    // spec: ordin-desktop/components/CrewOrchestrator#CO-DR-2
    #[test]
    fn a_judgement_is_usable_only_when_complete_and_in_range() {
        use Favours::{NotRelevant, Option as Opt};
        let two = || vec![option(1, None), option(2, None)];
        let g1 = || vec![guideline(1, NotRelevant)];
        // (name, judgement, options, sources, usable)
        let rows: Vec<(&str, OptionsJudgement, usize, DecisionSources, bool)> = vec![
            (
                "complete",
                judged(two(), vec![principle(1, Opt(1))], g1()),
                2,
                sources(1, 1, 1),
                true,
            ),
            (
                "an option missing",
                judged(vec![option(1, None)], vec![principle(1, Opt(1))], g1()),
                2,
                sources(1, 1, 1),
                false,
            ),
            (
                "options out of order",
                judged(
                    vec![option(2, None), option(1, None)],
                    vec![principle(1, Opt(1))],
                    g1(),
                ),
                2,
                sources(1, 1, 1),
                false,
            ),
            (
                "a principle missing",
                judged(two(), vec![principle(1, Opt(1))], g1()),
                2,
                sources(2, 1, 1),
                false,
            ),
            (
                "a guideline verdict missing",
                judged(two(), vec![principle(1, Opt(1))], vec![]),
                2,
                sources(1, 1, 1),
                false,
            ),
            (
                "guideline verdicts out of order",
                judged(
                    two(),
                    vec![],
                    vec![guideline(2, NotRelevant), guideline(1, NotRelevant)],
                ),
                2,
                sources(0, 0, 2),
                false,
            ),
            (
                "a boundary out of range",
                judged(
                    vec![option(1, Some(2)), option(2, None)],
                    vec![principle(1, Opt(2))],
                    g1(),
                ),
                2,
                sources(1, 1, 1),
                false,
            ),
            (
                "a principle favours an option out of range",
                judged(two(), vec![principle(1, Opt(3))], g1()),
                2,
                sources(1, 1, 1),
                false,
            ),
            (
                "a guideline favours an option out of range",
                judged(two(), vec![], vec![guideline(1, Opt(3))]),
                2,
                sources(0, 0, 1),
                false,
            ),
        ];
        for (name, judgement, options, sources, want) in rows {
            assert_eq!(usable(&judgement, options, &sources), want, "{name}");
        }
    }

    // spec: ordin-desktop/components/CrewOrchestrator#CO-AU-3
    #[test]
    fn the_options_are_read_as_the_spec_says() {
        let two = r#"{"options":[{"label":" Formal ","recommended":true,"justification":"Customers"},{"label":"Casual","recommended":false,"justification":"Friendly"}]}"#;
        let read = parse_options(two);
        assert_eq!(read.len(), 2);
        assert_eq!(read[0].label, "Formal");
        assert!(read[0].recommended);
        assert!(!read[1].recommended);

        assert!(parse_options("I am not sure").is_empty());

        // Two recommended: none is.
        let both = r#"{"options":[{"label":"A","recommended":true,"justification":"a"},{"label":"B","recommended":true,"justification":"b"}]}"#;
        assert!(parse_options(both).iter().all(|o| !o.recommended));

        // A repeated label, an empty one and one too long are left out; at most four are kept.
        let long = "x".repeat(81);
        let many = format!(
            r#"{{"options":[{{"label":"A","justification":"a"}},{{"label":"A","justification":"again"}},{{"label":"  ","justification":"b"}},{{"label":"{long}","justification":"c"}},{{"label":"B","justification":"b"}},{{"label":"C","justification":"c"}},{{"label":"D","justification":"d"}},{{"label":"E","justification":"e"}}]}}"#
        );
        let labels: Vec<String> = parse_options(&many).into_iter().map(|o| o.label).collect();
        assert_eq!(labels, vec!["A", "B", "C", "D"]);

        // A justification over 500 characters makes its option unusable.
        let over = format!(
            r#"{{"options":[{{"label":"A","justification":"{}"}},{{"label":"B","justification":"b"}}]}}"#,
            "j".repeat(501)
        );
        assert_eq!(parse_options(&over).len(), 1);
    }

    #[test]
    fn the_request_matches_the_spec_word_for_word() {
        assert!(OPTIONS_REQUEST
            .starts_with("Before Ordin decides, ask your question again as options."));
        assert!(OPTIONS_REQUEST.ends_with("Mark exactly one option as recommended."));
    }
}
