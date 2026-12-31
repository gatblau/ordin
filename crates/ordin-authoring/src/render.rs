//! AB-12: the description rendered by fixed code as Markdown.

use crate::types::{InterviewState, SectionKey};

/// The description as Markdown: the title, then one `##` heading per required section and per
/// optional section that holds an item, each current item prefixed by its `EvidenceRef`.
// spec: ordin-desktop/components/AuthoringService#AB-12
pub fn render(state: &InterviewState) -> String {
    let required = state.kind.required();
    let mut out = format!("# {}\n", state.title);
    for key in SectionKey::ALL {
        let Some(section) = state.section(key) else {
            continue;
        };
        let current: Vec<_> = section
            .items
            .iter()
            .filter(|i| i.superseded_by.is_none())
            .collect();
        if !required.contains(&key) && current.is_empty() {
            continue;
        }
        out.push_str(&format!("\n## {}\n\n", key.heading()));
        for item in current {
            let mut lines = item.text.lines();
            let first = lines.next().unwrap_or_default();
            out.push_str(&format!("- [{}] {first}\n", item.evidence));
            for line in lines {
                out.push_str(&format!("  {line}\n"));
            }
        }
    }
    out
}

/// The number of lines `render` produces.
pub fn line_count(text: &str) -> u32 {
    u32::try_from(text.lines().count()).unwrap_or(u32::MAX)
}

/// The current items of the `references` section.
pub fn reference_count(state: &InterviewState) -> u32 {
    state
        .section(SectionKey::References)
        .map(|s| s.items.iter().filter(|i| i.superseded_by.is_none()).count())
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(0)
}

/// The file name of AB-12. Characters a file name cannot hold become `-`.
// spec: ordin-desktop/components/AuthoringService#AB-12b
pub fn file_name(state: &InterviewState) -> String {
    let title: String = state
        .title
        .chars()
        .map(|c| {
            if c == '/' || c == '\\' || c == ':' || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect();
    format!("{}.{}", title.trim(), state.kind.file_suffix())
}
