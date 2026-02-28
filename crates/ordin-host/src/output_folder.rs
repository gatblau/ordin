//! OH-OUT-1 to OH-OUT-3: where a task that is not a coding task saves its files — the workspace's
//! own folder, under `<kind>/<title> <YYYY-MM-DD>/`.

/// OH-OUT-2: the eight kinds, in the order the `delegate` enum lists them.
pub(crate) const OUTPUT_KINDS: [&str; 8] = [
    "designs",
    "specs",
    "plans",
    "reports",
    "summaries",
    "minutes",
    "drafts",
    "other",
];

/// OH-OUT-3: the refusal of a `kind` outside the eight.
pub(crate) const KIND_INVALID: &str =
    "kind must be one of designs, specs, plans, reports, summaries, minutes, drafts, other.";

/// OH-OUT-1 step 3: a free-text task's title is its first line, cut to this many characters.
const FREE_TEXT_TITLE_MAX_CHARS: usize = 60;

/// OH-OUT-1 step 3: the highest ` (n)` tried before the task id is used.
pub(crate) const MAX_NUMBERED: u32 = 99;

/// OH-OUT-2 rule 2: the words, matched in order, first match wins.
const KIND_WORDS: [(&[&str], &str); 7] = [
    (&["design"], "designs"),
    (&["spec"], "specs"),
    (&["plan", "breakdown", "rfc", "roadmap"], "plans"),
    (
        &[
            "rca", "report", "review", "audit", "check", "compare", "analys",
        ],
        "reports",
    ),
    (&["summar"], "summaries"),
    (&["minutes"], "minutes"),
    (&["draft", "write", "docs", "letter", "note"], "drafts"),
];

/// The schema of `delegate`'s `kind`: one of the eight (OH-OUT-3).
// spec: ordin-desktop/components/OrdinHost#OH-OUT-3
pub(crate) fn kind_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({ "type": "string", "enum": OUTPUT_KINDS })
}

/// OH-OUT-2: Ordin's kind when it is one of the eight; else the first kind whose word is in the
/// lower-cased `text` (the command's bare stem and the title); else `other`.
// spec: ordin-desktop/components/OrdinHost#OH-OUT-2
pub(crate) fn kind_of(given: Option<&str>, text: &str) -> &'static str {
    if let Some(k) = given.and_then(|g| OUTPUT_KINDS.iter().find(|k| **k == g)) {
        return k;
    }
    let lower = text.to_lowercase();
    KIND_WORDS
        .iter()
        .find(|(words, _)| words.iter().any(|w| lower.contains(w)))
        .map(|(_, kind)| *kind)
        .unwrap_or("other")
}

/// OH-OUT-1 step 3: a free-text task's title — the first line of its brief, cut to 60 characters
/// at the last space within them.
// spec: ordin-desktop/components/OrdinHost#OH-OUT-1
pub(crate) fn free_text_title(brief: &str) -> String {
    let line = brief.lines().next().unwrap_or("").trim();
    if line.chars().count() <= FREE_TEXT_TITLE_MAX_CHARS {
        return line.to_owned();
    }
    let cut: String = line.chars().take(FREE_TEXT_TITLE_MAX_CHARS).collect();
    match cut.rfind(' ') {
        Some(at) if at > 0 => cut[..at].to_owned(),
        _ => cut,
    }
}

/// OH-OUT-1 step 3: `<title> <date>` with `/ \ : * ? " < > |` and control characters as `-`, its
/// leading and trailing spaces and dots removed; an empty title is `Task`.
// spec: ordin-desktop/components/OrdinHost#OH-OUT-1
pub(crate) fn folder_name(title: &str, date: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '-'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches(|c: char| c == ' ' || c == '.');
    let title = if trimmed.is_empty() { "Task" } else { trimmed };
    format!("{title} {date}")
}

/// OH-OUT-1 step 5: what the agent is told.
// spec: ordin-desktop/components/OrdinHost#OH-OUT-1
pub(crate) fn output_sentence(root: &str, kind: &str, name: &str) -> String {
    let root = root.trim_end_matches('/');
    format!(
        "Save the files this task makes in {root}/{kind}/{name}/. Create that folder if it is missing. Do not change other files in {root}."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_table() {
        let cases = [
            (None, "design Design", "designs"),
            (None, "write-spec Write the spec", "specs"),
            (None, "breakdown Break it down", "plans"),
            (None, "rca Root cause", "reports"),
            (None, "compare-quotes Compare the quotes", "reports"),
            (None, "summarise-document Summarise", "summaries"),
            (None, "Minutes of the meeting", "minutes"),
            (None, "Write a letter", "drafts"),
            (None, "Tidy the folder", "other"),
            (Some("drafts"), "Design", "drafts"),
            (Some("pictures"), "Design", "designs"),
        ];
        for (given, text, want) in cases {
            assert_eq!(kind_of(given, text), want, "{text}");
        }
    }

    #[test]
    fn names_are_cleaned() {
        assert_eq!(folder_name("Design", "2026-02-17"), "Design 2026-02-17");
        assert_eq!(folder_name(" a/b:c. ", "2026-02-17"), "a-b-c 2026-02-17");
        assert_eq!(folder_name(" .. ", "2026-02-17"), "Task 2026-02-17");
    }

    #[test]
    fn free_text_titles_are_cut_at_a_space() {
        assert_eq!(free_text_title("Short\nsecond line"), "Short");
        let long = "word ".repeat(20);
        let t = free_text_title(&long);
        assert!(t.chars().count() <= 60 && !t.ends_with(' '));
        assert_eq!(t, "word ".repeat(12).trim_end());
    }
}
