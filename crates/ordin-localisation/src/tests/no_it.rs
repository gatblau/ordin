//! OrdinDesktop.md DSK-IT-1 and SetupAssistant.md SET-R1-9: no sentence of the program sends the person
//! to IT, and the start sentences say what the person can do themselves.

use crate::catalogue::english;

/// The text of an en-GB entry, without its id.
fn text_of(id: &str) -> String {
    let source = english().entries.get(id).unwrap_or_else(|| panic!("{id}"));
    source
        .split_once('=')
        .map_or(source.as_str(), |(_, t)| t)
        .trim()
        .to_owned()
}

// spec: ordin-desktop/components/OrdinDesktop#DSK-IT-1
// spec: ordin-desktop/components/SetupAssistant#SET-R1-9
#[test]
fn no_english_sentence_sends_the_person_to_it() {
    let found: Vec<&String> = english()
        .entries
        .iter()
        .filter(|(_, source)| {
            let text = source.split_once('=').map_or(source.as_str(), |(_, t)| t);
            text.split(|c: char| !c.is_alphanumeric())
                .any(|w| w == "IT")
        })
        .map(|(id, _)| id)
        .collect();
    assert!(found.is_empty(), "sentences naming IT: {found:?}");
}

// spec: ordin-desktop/components/OrdinDesktop#DSK-IT-1
#[test]
fn the_start_sentences_say_what_the_person_can_do() {
    assert_eq!(
        text_of("error-dsk-start-failed"),
        "ordin couldn't start. Close any other ordin window, then try again; if it keeps happening, reinstall ordin."
    );
    assert_eq!(
        text_of("error-dsk-writes-not-attributed"),
        "ordin couldn't start because it can't record who made changes. Reinstall ordin."
    );
}
