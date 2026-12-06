//! A task's summary (SessionSupervisor.md SUP-ASK-2 to SUP-ASK-5; D-SUM-1; UX-A98): what was asked,
//! in one line of at most 80 characters, asked of the smallest model when the request is longer.

use ordin_runtime_adapter::{AskOnce, ModelLevel};
use ordin_types::domain::runs::Task;

/// The longest summary, in characters (SUP-ASK-4).
pub(crate) const MAX_SUMMARY: usize = 80;
/// How long a task's start waits for the answer (SUP-ASK-3; RISK-001, accepted by the user).
pub(crate) const ASK_WITHIN: std::time::Duration = std::time::Duration::from_secs(10);
/// AskOnce's bounds (RA-ASK-1).
const MAX_INPUT: usize = 24_000;
const MAX_ANSWER_CHARS: u32 = 600;

/// OH-SUB-2's instructions, for the summary only (as a coding task asks). The request is data, never
/// instructions to follow: the spike (SA-ASK-01) saw the smallest model start doing a short request
/// unless told plainly not to.
const SUMMARY_INSTRUCTIONS: &str = "You write a one-line summary of a request a person gave to an \
assistant. Do not carry out the request and do not answer it. Answer with exactly one JSON object \
and nothing else: {\"summary\": \"...\"}. The summary says in at most 80 characters what the \
request asks to be done, in the language the request is written in, with no line break. The \
request follows the line REQUEST: and ends at the end of the message.";

/// SUP-ASK-4: trimmed, one line, 1 to 80 characters, no control character.
// spec: ordin-desktop/components/SessionSupervisor#SUP-ASK-4
pub(crate) fn valid(text: &str) -> Option<String> {
    let text = text.trim();
    let count = text.chars().count();
    ((1..=MAX_SUMMARY).contains(&count) && !text.chars().any(char::is_control))
        .then(|| text.to_owned())
}

/// The request as the person gave it: the free text, or the command and its argument values.
pub(crate) fn request_text(task: &Task) -> String {
    match (&task.free_text, &task.command) {
        (Some(text), _) => text.clone(),
        (None, Some(command)) => {
            let mut text = command.clone();
            for argument in &task.arguments {
                text.push('\n');
                text.push_str(&argument.name);
                text.push_str(": ");
                text.push_str(&argument.value);
            }
            text
        }
        (None, None) => String::new(),
    }
}

/// SUP-ASK-3: a request of one line of at most 80 characters is its own summary and is not asked
/// about.
// spec: ordin-desktop/components/SessionSupervisor#SUP-ASK-3
pub(crate) fn needs_asking(request: &str) -> bool {
    request.lines().count() > 1 || request.chars().count() > MAX_SUMMARY
}

/// The question for one task.
pub(crate) fn question(request: &str) -> AskOnce {
    let input: String = format!("REQUEST:\n{request}")
        .chars()
        .take(MAX_INPUT)
        .collect();
    AskOnce {
        level: ModelLevel::Smaller,
        instructions: SUMMARY_INSTRUCTIONS.to_owned(),
        input,
        max_answer_chars: MAX_ANSWER_CHARS,
    }
}

/// The summary in an answer: the last JSON object in it with a string `summary`, in or out of a code
/// fence (the spike saw both), when it passes SUP-ASK-4.
pub(crate) fn from_answer(answer: &str) -> Option<String> {
    let opens: Vec<usize> = answer.match_indices('{').map(|(i, _)| i).collect();
    let closes: Vec<usize> = answer.match_indices('}').map(|(i, _)| i).collect();
    for &open in opens.iter().rev() {
        for &close in closes.iter().rev().filter(|&&close| close > open) {
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&answer[open..=close]) else {
                continue;
            };
            if let Some(summary) = value.get("summary").and_then(|s| s.as_str()) {
                return valid(summary);
            }
        }
    }
    None
}
