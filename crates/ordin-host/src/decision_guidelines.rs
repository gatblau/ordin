//! OH-DR-2: Ordin's decision guidelines, a fixed list compiled into the Ordin Host. A list that
//! breaks the rules below fails this module's unit test, never the running app.

use std::sync::OnceLock;

use ordin_crew_orchestrator::Guideline;
use serde::Deserialize;

/// The list, as `decision_guidelines.yaml` holds it.
const SOURCE: &str = include_str!("decision_guidelines.yaml");
/// At most this many guidelines.
const MAX_GUIDELINES: usize = 30;
/// Each guideline's text is 1–300 characters.
const MAX_TEXT: usize = 300;
/// The file is small; this bounds the restricted YAML reader.
const MAX_BYTES: usize = 64 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Item {
    id: String,
    text: String,
}

/// OH-DR-2: reads the list and checks it: 1–30 items, ids "ODG-nn" unique and in order (ODG-01,
/// ODG-02, …), text 1–300 characters. `Err` names the first rule broken.
// spec: ordin-desktop/components/OrdinHost#OH-DR-2
fn read(source: &str) -> Result<Vec<Guideline>, String> {
    let items: Vec<Item> = ordin_types::yaml::read_restricted(source, MAX_BYTES)
        .map_err(|e| format!("the guideline list does not read: {e}"))?;
    if items.is_empty() || items.len() > MAX_GUIDELINES {
        return Err(format!(
            "the list has {} guidelines; it must have 1 to {MAX_GUIDELINES}",
            items.len()
        ));
    }
    for (i, item) in items.iter().enumerate() {
        let want = format!("ODG-{:02}", i + 1);
        if item.id != want {
            return Err(format!(
                "guideline {} has id {}; expected {want}",
                i + 1,
                item.id
            ));
        }
        let len = item.text.trim().chars().count();
        if !(1..=MAX_TEXT).contains(&len) {
            return Err(format!(
                "{} has {len} characters of text; it must have 1 to {MAX_TEXT}",
                item.id
            ));
        }
    }
    Ok(items
        .into_iter()
        .map(|i| Guideline {
            id: i.id,
            text: i.text.trim().to_owned(),
        })
        .collect())
}

/// OH-DR-2, OH-DR-3: the guidelines, in list order. The unit test below guarantees the compiled
/// list is valid, so the empty fallback is never reached in a built app.
// spec: ordin-desktop/components/OrdinHost#OH-DR-2
pub(crate) fn guidelines() -> &'static [Guideline] {
    static LIST: OnceLock<Vec<Guideline>> = OnceLock::new();
    LIST.get_or_init(|| read(SOURCE).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    // spec: ordin-desktop/components/OrdinHost#OH-DR-2
    #[test]
    fn decision_guidelines_the_list_is_valid() {
        let list = read(SOURCE).expect("the compiled guideline list is valid");
        assert_eq!(list.len(), 10);
        assert_eq!(list[0].id, "ODG-01");
        assert_eq!(
            list[0].text,
            "Prefer the option that does what the person asked, and no more."
        );
        assert_eq!(list[9].id, "ODG-10");
        assert_eq!(guidelines(), list.as_slice());
    }

    // spec: ordin-desktop/components/OrdinHost#OH-DR-2
    #[test]
    fn decision_guidelines_refuse_a_broken_list() {
        let rows: [(&str, &str); 5] = [
            ("empty", "[]"),
            (
                "out of order",
                "- id: ODG-02\n  text: a\n- id: ODG-01\n  text: b\n",
            ),
            (
                "a repeated id",
                "- id: ODG-01\n  text: a\n- id: ODG-01\n  text: b\n",
            ),
            ("empty text", "- id: ODG-01\n  text: \"  \"\n"),
            ("an unknown field", "- id: ODG-01\n  text: a\n  note: b\n"),
        ];
        for (name, source) in rows {
            assert!(read(source).is_err(), "{name}");
        }
        let long = format!("- id: ODG-01\n  text: \"{}\"\n", "x".repeat(301));
        assert!(read(&long).is_err(), "text over 300 characters");
        let many: String = (1..=31)
            .map(|i| format!("- id: ODG-{i:02}\n  text: t\n"))
            .collect();
        assert!(read(&many).is_err(), "31 guidelines");
    }
}
