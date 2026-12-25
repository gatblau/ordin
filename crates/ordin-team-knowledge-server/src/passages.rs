//! A document as passages, with no model (TKN-BD-4): a page in the Open Knowledge Format by its sections,
//! any other document split at its headings, every passage word for word.

use chrono::{DateTime, Utc};
use ordin_knowledge::okf;
use ordin_types::wire::knowledge_query::{KnowledgeHitKind, PageStatus, PageTier};

pub(crate) const PASSAGE_CHARS: usize = 2_000;
const NAME_CHARS: usize = 200;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Passage {
    pub heading: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Document {
    pub title: String,
    pub kind: KnowledgeHitKind,
    pub tier: Option<PageTier>,
    pub status: PageStatus,
    pub stale_after: Option<DateTime<Utc>>,
    pub passages: Vec<Passage>,
}

/// A path this server reads.
pub(crate) fn is_text(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    [".md", ".markdown", ".txt"]
        .iter()
        .any(|end| name.len() > end.len() && name.ends_with(end))
}

fn short(text: &str) -> String {
    text.trim().chars().take(NAME_CHARS).collect()
}

/// At most [`PASSAGE_CHARS`] each, cut at a blank line, else a line end, else a space.
fn pieces(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text.trim();
    while !rest.is_empty() {
        let end = match rest.char_indices().nth(PASSAGE_CHARS) {
            None => rest.len(),
            Some((limit, _)) => {
                let head = &rest[..limit];
                ["\n\n", "\n", " "]
                    .iter()
                    .find_map(|at| head.rfind(at).filter(|i| *i > 0))
                    .unwrap_or(limit)
            }
        };
        let piece = rest[..end].trim();
        if !piece.is_empty() {
            out.push(piece.to_owned());
        }
        rest = rest[end..].trim_start();
    }
    out
}

fn add(out: &mut Vec<Passage>, heading: &str, text: &str) {
    out.extend(pieces(text).into_iter().map(|body| Passage {
        heading: short(heading),
        body,
    }));
}

/// A heading line outside a code block: its text.
fn heading(line: &str) -> Option<&str> {
    let rest = line.trim_start_matches('#');
    let level = line.len() - rest.len();
    ((1..=6).contains(&level) && rest.starts_with([' ', '\t']))
        .then(|| rest.trim().trim_end_matches('#').trim_end())
}

pub(crate) fn split(text: &str) -> Vec<Passage> {
    let mut out = Vec::new();
    let (mut title, mut body, mut fenced) = (String::new(), String::new(), false);
    for line in text.lines() {
        let start = line.trim_start();
        if start.starts_with("```") || start.starts_with("~~~") {
            fenced = !fenced;
        }
        match heading(line).filter(|_| !fenced) {
            Some(next) => {
                add(&mut out, &title, &body);
                title = next.to_owned();
                body.clear();
            }
            None => {
                body.push_str(line);
                body.push('\n');
            }
        }
    }
    add(&mut out, &title, &body);
    out
}

/// `None` for bytes that are not text.
// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-4
pub(crate) fn read(path: &str, bytes: &[u8]) -> Option<Document> {
    let text = std::str::from_utf8(bytes).ok()?;
    if text.contains('\0') {
        return None;
    }
    let text = text.trim_start_matches('\u{feff}');
    if path.to_ascii_lowercase().ends_with(".md") {
        if let Ok(c) = okf::parse_concept(path, text) {
            if c.type_.is_some() || c.ordin_page {
                let mut passages = Vec::new();
                add(&mut passages, "", c.description.as_deref().unwrap_or(""));
                for section in &c.sections {
                    add(&mut passages, &section.heading, &section.text);
                }
                return Some(Document {
                    title: short(&c.title),
                    kind: KnowledgeHitKind::Page,
                    tier: Some(okf::trust_tier(&c)),
                    status: okf::effective_status(&c),
                    stale_after: c.stale_after.map(|t| t.0),
                    passages,
                });
            }
        }
    }
    let name = path.rsplit('/').next().unwrap_or(path);
    Some(plain(
        name.rsplit_once('.').map_or(name, |(stem, _)| stem),
        text,
    ))
}

pub(crate) fn plain(title: &str, text: &str) -> Document {
    Document {
        title: short(title),
        kind: KnowledgeHitKind::Document,
        tier: None,
        status: PageStatus::Stable,
        stale_after: None,
        passages: split(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_document_is_split_at_its_headings_and_kept_word_for_word() {
        let got = split(
            "Intro line.\n\n# Backups #\nEvery night.\n```\n# not a heading\n```\n## Restore\n",
        );
        assert_eq!(
            got,
            [
                Passage {
                    heading: String::new(),
                    body: "Intro line.".to_owned()
                },
                Passage {
                    heading: "Backups".to_owned(),
                    body: "Every night.\n```\n# not a heading\n```".to_owned()
                },
            ]
        );
    }

    #[test]
    fn a_long_section_becomes_several_passages_and_loses_no_word() {
        let text = (0..900)
            .map(|n| format!("wörd{n}"))
            .collect::<Vec<_>>()
            .join(" ");
        let got = pieces(&text);
        assert!(got.len() > 1);
        assert!(got.iter().all(|p| p.chars().count() <= PASSAGE_CHARS));
        assert_eq!(got.join(" "), text);
        // One word longer than a passage is cut, not dropped.
        let long = "é".repeat(PASSAGE_CHARS + 5);
        assert_eq!(pieces(&long).concat(), long);
    }

    #[test]
    fn a_page_is_read_by_its_sections_and_other_bytes_are_not_read() {
        let page = read(
            "a/backup.md",
            b"---\ntype: Guide\ntitle: Backups\n---\n\n# When\n\nEvery night.\n",
        )
        .expect("a page");
        assert_eq!(page.kind, KnowledgeHitKind::Page);
        assert_eq!(page.title, "Backups");
        assert!(page
            .passages
            .iter()
            .any(|p| p.body.contains("Every night.")));
        let plain = read("a/notes.txt", b"Some notes.").expect("a document");
        assert_eq!(
            (plain.kind, plain.title.as_str()),
            (KnowledgeHitKind::Document, "notes")
        );
        assert!(read("a/notes.txt", &[0xff, 0xfe]).is_none());
        assert!(read("a/notes.txt", b"a\0b").is_none());
        assert!(is_text("x/README.MD") && !is_text("x/.md") && !is_text("x/a.png"));
    }
}
