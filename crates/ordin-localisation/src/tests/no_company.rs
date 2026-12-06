//! Localisation.md LOC-NC-1 (UX-A100): no bundled sentence names or implies a company.

use crate::catalogue::{bundled_text, entries_by_id};

/// The words LOC-NC-1 keeps out of each bundled catalogue, compared in lower case.
const WORDS: &[(&str, &[&str])] = &[
    ("en-GB", &["company", "companies"]),
    (
        "es-ES",
        &["empresa", "empresas", "corporativa", "corporativo"],
    ),
    ("fr-FR", &["entreprise", "entreprises"]),
    ("de-DE", &["firma", "unternehmen"]),
];

// spec: ordin-desktop/components/Localisation#LOC-NC-1
#[test]
fn no_bundled_sentence_names_a_company() {
    let mut found = Vec::new();
    for (tag, words) in WORDS {
        let text = bundled_text(tag).unwrap_or_else(|| panic!("{tag} is bundled"));
        for (id, source) in entries_by_id(text) {
            let message = source.split_once('=').map_or(source.as_str(), |(_, t)| t);
            for word in message.split(|c: char| !c.is_alphanumeric()) {
                if words.contains(&word.to_lowercase().as_str()) {
                    found.push(format!("{tag} {id}: {word}"));
                }
            }
        }
    }
    assert!(found.is_empty(), "company words in sentences: {found:?}");
}
