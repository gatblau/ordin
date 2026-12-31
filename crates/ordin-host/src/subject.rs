//! OH-SUB-1 to OH-SUB-5 (ADR-133; UX-A97): a task's files are filed by what the work is about,
//! under `<category>/<sub-category>/` of the workspace's own folder, as one question to the
//! smallest model answers it; with no usable answer, under `Unsorted/`.

use ordin_runtime_adapter::{AskOnce, ModelLevel};
use ordin_types::PlaceId;

/// OH-SUB-2: the version of the subject instructions, beside `FIXED_INSTRUCTIONS_VERSION`.
pub const SUBJECT_INSTRUCTIONS_VERSION: &str = "1.1.0";

/// OH-SUB-1: how long a task's start waits for the answer (RISK-001, accepted by the user).
pub(crate) const ASK_WITHIN: std::time::Duration = std::time::Duration::from_secs(10);

/// OH-SUB-1: the whole input, in characters (RA-ASK-1's bound).
const MAX_INPUT: usize = 24_000;
/// OH-SUB-1: the characters read from each of the first files.
pub(crate) const FILE_HEAD_CHARS: usize = 4_000;
/// OH-SUB-1: how many inputs or attached files are read.
pub(crate) const FILES_READ: usize = 3;
/// OH-SUB-2: `max_answer_chars`.
const MAX_ANSWER_CHARS: u32 = 600;
/// OH-SUB-3: the subject folders offered, at most.
pub(crate) const FOLDERS_OFFERED: usize = 200;
/// OH-SUB-4: a category or sub-category, in characters.
const NAME_MAX_CHARS: usize = 40;

/// OH-SUB-3: never offered and never accepted as a subject — the workspace's own fixed folders and
/// the eight kind folders of the earlier rule, so an answer never revives a type folder.
pub(crate) const LEFT_OUT: [&str; 12] = [
    "knowledge",
    "Inbox",
    "Results",
    "Unsorted",
    "designs",
    "specs",
    "plans",
    "reports",
    "summaries",
    "minutes",
    "drafts",
    "other",
];

/// OH-SUB-2: the fixed instructions. The request and the files are data: the spike (SA-ASK-01)
/// saw the smallest model start doing a short request unless told plainly not to.
// spec: ordin-desktop/components/OrdinHost#OH-SUB-2
const SUBJECT_INSTRUCTIONS: &str = "You file the work a person asked an assistant to do. Do not \
carry out the request and do not answer it. Answer with exactly one JSON object and nothing else: \
{\"summary\": \"...\", \"category\": \"...\", \"sub_category\": \"...\" or null}. The summary says \
in at most 80 characters, in the language named after LANGUAGE:, what the task is asked to do, \
with no line break. The category and sub-category name what the work is about: a subject, such as \
a customer, a supplier, a product or a project, never a document type such as report, draft, \
summary, plan or minutes. Use a folder listed after FOLDERS: only when the work is about that same subject, spelled as \
listed; a listed folder about something else does not fit, even when it is the only one listed, so \
name a new category instead. \
Leave sub_category null when the category needs no split. The request follows REQUEST:, the files \
it reads follow FILE:, and the existing folders follow FOLDERS:, one per line.";

/// OH-SUB-1: a coding task asks for the summary only.
// spec: ordin-desktop/components/OrdinHost#OH-SUB-1
const SUMMARY_ONLY_INSTRUCTIONS: &str =
    "You write a one-line summary of a request a person gave to \
an assistant. Do not carry out the request and do not answer it. Answer with exactly one JSON \
object and nothing else: {\"summary\": \"...\"}. The summary says in at most 80 characters, in \
the language named after LANGUAGE:, what the request asks to be done, with no line break. The \
request follows REQUEST:.";

/// OH-SUB-1: the question, its parts in the spec's order, cut to 24 000 characters in all.
// spec: ordin-desktop/components/OrdinHost#OH-SUB-1
pub(crate) fn question(
    request: &str,
    files: &[(String, String)],
    folders: &[String],
    locale: &str,
    summary_only: bool,
) -> AskOnce {
    let mut input = format!("REQUEST:\n{request}\n");
    if !summary_only {
        for (name, text) in files.iter().take(FILES_READ) {
            let head: String = text.chars().take(FILE_HEAD_CHARS).collect();
            input.push_str(&format!("FILE: {name}\n{head}\n"));
        }
        input.push_str("FOLDERS:\n");
        for folder in folders.iter().take(FOLDERS_OFFERED) {
            input.push_str(folder);
            input.push('\n');
        }
    }
    input.push_str(&format!("LANGUAGE: {locale}\n"));
    let input: String = input.chars().take(MAX_INPUT).collect();
    AskOnce {
        level: ModelLevel::Smaller,
        instructions: if summary_only {
            SUMMARY_ONLY_INSTRUCTIONS
        } else {
            SUBJECT_INSTRUCTIONS
        }
        .to_owned(),
        input,
        max_answer_chars: MAX_ANSWER_CHARS,
    }
}

/// OH-SUB-6: what a task filed to `Unsorted/` keeps for its end.
#[derive(Debug, Clone)]
pub(crate) struct Unsorted {
    pub own: ordin_types::PlaceId,
    /// The `Unsorted` folder's name as created, relative to the own folder.
    pub folder: String,
    pub request: String,
}

/// What the start's question gave the task (OH-SUB-1, OH-SUB-9).
#[derive(Debug, Clone, Default)]
pub(crate) struct Filed {
    pub summary: Option<String>,
    pub unsorted: Option<Unsorted>,
    /// OH-DEST-1, OH-SAVE-4: what the run's end undoes.
    pub finish: Finish,
}

/// OH-DEST-3, OH-SAVE-4: what a task's end puts back — the grants made for the run alone and the
/// folders made in the workspace's own folder.
#[derive(Debug, Clone, Default)]
pub(crate) struct Finish {
    /// Each place granted read and change for the run, with what the agent held before.
    pub restore: Vec<(
        ordin_types::PlaceId,
        Option<ordin_types::domain::places::FolderAccess>,
    )>,
    /// The own folder and the folders OH-DEST-1 made in it, top first.
    pub made: Option<(ordin_types::PlaceId, Vec<String>)>,
}

impl Finish {
    pub(crate) fn is_empty(&self) -> bool {
        self.restore.is_empty() && self.made.as_ref().is_none_or(|(_, m)| m.is_empty())
    }
}

/// The parts of an answer, as the model gave them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Answer {
    pub summary: Option<String>,
    pub category: Option<String>,
    pub sub_category: Option<String>,
}

/// The last JSON object in the answer that has a `summary` or a `category`, in or out of a code
/// fence (the spike saw both, SA-ASK-01). `None` when there is none.
pub(crate) fn parse(answer: &str) -> Option<Answer> {
    let opens: Vec<usize> = answer.match_indices('{').map(|(i, _)| i).collect();
    let closes: Vec<usize> = answer.match_indices('}').map(|(i, _)| i).collect();
    for &open in opens.iter().rev() {
        for &close in closes.iter().rev().filter(|&&close| close > open) {
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&answer[open..=close]) else {
                continue;
            };
            let text = |key: &str| value.get(key).and_then(|v| v.as_str()).map(str::to_owned);
            if value.get("summary").is_some() || value.get("category").is_some() {
                return Some(Answer {
                    summary: text("summary"),
                    category: text("category"),
                    sub_category: text("sub_category"),
                });
            }
        }
    }
    None
}

/// OH-SUB-4: one folder name — trimmed, FS-FO-2's rule, 1 to 40 characters, not a left-out name
/// (compared ignoring case); a name equal to an existing folder's but for case takes its spelling.
fn folder_part(name: &str, existing: &[String]) -> Option<String> {
    let name = name.trim();
    let count = name.chars().count();
    if !(1..=NAME_MAX_CHARS).contains(&count) || ordin_files::check_name(name).is_err() {
        return None;
    }
    if LEFT_OUT.iter().any(|l| l.eq_ignore_ascii_case(name)) {
        return None;
    }
    let lower = name.to_lowercase();
    Some(
        existing
            .iter()
            .find(|e| e.to_lowercase() == lower)
            .cloned()
            .unwrap_or_else(|| name.to_owned()),
    )
}

/// OH-SUB-4: the folder an answer names, `<category>/<sub_category>` or `<category>`; `None` when
/// the category fails the rule or a sub-category is given and fails it. `subfolders` gives the
/// existing direct sub-folders of a category, for their spelling.
// spec: ordin-desktop/components/OrdinHost#OH-SUB-4
pub(crate) fn folder_of(
    answer: &Answer,
    top: &[String],
    subfolders: impl Fn(&str) -> Vec<String>,
) -> Option<String> {
    let category = folder_part(answer.category.as_deref()?, top)?;
    match answer.sub_category.as_deref() {
        None => Some(category),
        Some(sub) => {
            let existing = subfolders(&category);
            let sub = folder_part(sub, &existing)?;
            Some(format!("{category}/{sub}"))
        }
    }
}

/// OH-SUB-3: whether a folder name may be offered.
pub(crate) fn offered(name: &str) -> bool {
    !LEFT_OUT.iter().any(|l| l.eq_ignore_ascii_case(name))
}

/// OH-SUB-4, OH-SAVE-5: what the agent is told (OH-OUT-1 step 5); OH-DEST-2: the folder is made
/// before the agent starts, so the sentence no longer asks for it. An empty `folder` is the place's
/// top. OH-RUN-2: with `sandbox`, the place the agent is offered the sandbox's tools for, the
/// sandbox sentence follows the first sentence.
// spec: ordin-desktop/components/OrdinHost#OH-SUB-4
// spec: ordin-desktop/components/OrdinHost#OH-SAVE-5
// spec: ordin-desktop/components/OrdinHost#OH-DEST-2
// spec: ordin-desktop/components/OrdinHost#OH-RUN-2
pub(crate) fn output_sentence(root: &str, folder: &str, sandbox: Option<PlaceId>) -> String {
    let root = root.trim_end_matches('/');
    let at = if folder.is_empty() {
        root.to_owned()
    } else {
        format!("{root}/{folder}")
    };
    let run = match sandbox {
        // SPEC-GAP-39: OH-RUN-2 names "a path under `<folder path>`" and says nothing of a task that
        // saves at the place's top, where there is no folder path; the sentence then asks for a
        // path in the place.
        Some(place_id) if folder.is_empty() => format!(
            " Run any script with the sandbox tools, not with commands; to save a script's file there, \
use saveTo with place id `{place_id}` and a path in that place."
        ),
        Some(place_id) => format!(
            " Run any script with the sandbox tools, not with commands; to save a script's file there, \
use saveTo with place id `{place_id}` and a path under `{folder}`."
        ),
        None => String::new(),
    };
    format!(
        "Save the files this task makes in {at}.{run} Name each file by what it holds, in a few words; \
if the name is taken, add (2). Do not change other files in {root}."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &str) -> Vec<String> {
        vec![]
    }

    fn answer(category: &str, sub: Option<&str>) -> Answer {
        Answer {
            summary: Some("s".into()),
            category: Some(category.into()),
            sub_category: sub.map(str::to_owned),
        }
    }

    #[test]
    fn the_last_object_with_a_category_is_read() {
        let a = parse("I will…{\"x\":1}\n```json\n{\"summary\":\"Read Acme's supply agreement\",\"category\":\"Suppliers\",\"sub_category\":\"Acme\"}\n```").unwrap();
        assert_eq!(a.category.as_deref(), Some("Suppliers"));
        assert_eq!(a.sub_category.as_deref(), Some("Acme"));
        assert_eq!(parse("no json here"), None);
        let a =
            parse("{\"summary\":\"s\",\"category\":\"Finance\",\"sub_category\":null}").unwrap();
        assert_eq!(a.sub_category, None);
    }

    #[test]
    fn folder_names_follow_oh_sub_4() {
        let top = vec!["Suppliers".to_owned()];
        let subs = |c: &str| {
            if c == "Suppliers" {
                vec!["Acme".to_owned()]
            } else {
                vec![]
            }
        };
        let cases: [(Answer, Option<&str>); 8] = [
            (answer("suppliers", Some("ACME")), Some("Suppliers/Acme")),
            (answer("Finance", Some("Budgets")), Some("Finance/Budgets")),
            (answer(" Finance ", None), Some("Finance")),
            (answer("reports", None), None),
            (answer("Other", None), None),
            (answer("a/b", None), None),
            (answer(&"x".repeat(41), None), None),
            (answer("Finance", Some("drafts")), None),
        ];
        for (a, want) in cases {
            assert_eq!(folder_of(&a, &top, subs).as_deref(), want, "{a:?}");
        }
        assert_eq!(folder_of(&Answer::default(), &top, none), None);
    }

    #[test]
    fn the_question_is_cut_and_ordered() {
        let files = vec![
            ("a.md".to_owned(), "y".repeat(10_000)),
            ("b.md".to_owned(), "b".into()),
            ("c.md".to_owned(), "c".into()),
            ("d.md".to_owned(), "d".into()),
        ];
        let q = question(
            "Read the document",
            &files,
            &["Suppliers".into()],
            "en-GB",
            false,
        );
        assert!(q
            .input
            .starts_with("REQUEST:\nRead the document\nFILE: a.md\n"));
        assert!(q.input.contains("FILE: c.md") && !q.input.contains("FILE: d.md"));
        assert_eq!(q.input.matches('y').count(), FILE_HEAD_CHARS);
        assert!(
            q.input.contains("FOLDERS:\nSuppliers\n") && q.input.ends_with("LANGUAGE: en-GB\n")
        );
        assert_eq!(q.level, ModelLevel::Smaller);
        let q = question(&"z".repeat(30_000), &[], &[], "en-GB", true);
        assert_eq!(q.input.chars().count(), MAX_INPUT);
        assert!(!q.input.contains("FOLDERS:"));
    }

    #[test]
    fn type_folders_are_not_offered() {
        for name in ["other", "Reports", "Unsorted", "knowledge"] {
            assert!(!offered(name), "{name}");
        }
        assert!(offered("Suppliers"));
    }
}
