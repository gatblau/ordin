//! ErrorHandling.md EH-RG-7: the codes of a register shared through a repository.

use std::collections::BTreeSet;

use ordin_types::error_registry::lookup;

use crate::catalogue::{bundled_text, entries_by_id};
use crate::service::error_message_id;

/// Code, HTTP status, retryable: the table of EH-RG-7, in its order.
const ROWS: [(&str, u16, bool); 17] = [
    ("RGS_SHARED_ADDRESS", 400, false),
    ("RGS_SHARED_SIGN_IN", 401, false),
    ("RGS_SHARED_NO_ACCESS", 403, false),
    ("RGS_SHARED_READ_ONLY", 403, false),
    ("RGS_SHARED_UNREACHABLE", 503, true),
    ("RGS_SHARED_BUSY", 409, true),
    ("RGS_SHARED_REFUSED", 403, false),
    ("RGS_SHARED_UNKNOWN", 503, true),
    ("RGS_SHARED_TOO_NEW", 409, false),
    ("RGS_SHARED_UNREADABLE", 422, false),
    ("RGS_SHARED_GONE", 404, false),
    ("RGS_SHARED_TOO_LARGE", 413, false),
    ("RGS_SHARED_LEFT_OUT", 409, false),
    ("RGS_FOLDER_TAKEN", 409, false),
    ("RGS_FILE_UNREADABLE", 422, false),
    ("RGS_FILE_TOO_LARGE", 413, false),
    ("RGS_FILE_NAME", 422, false),
];

// Scenario: Happy path — every code has its sentence
// Scenario: Edge case — the retryable ones
// spec: ordin-desktop/cross-cutting/ErrorHandling#EH-RG-7
#[test]
fn every_code_of_a_shared_register_has_a_row_and_four_sentences() {
    for (code, status, retryable) in ROWS {
        let row = lookup(code).unwrap_or_else(|| panic!("{code} has no row"));
        assert_eq!(row.owner_crate, "ordin-register", "{code}");
        assert_eq!(
            (row.http_status, row.retryable),
            (Some(status), retryable),
            "{code}"
        );
    }
    for tag in ["en-GB", "de-DE", "es-ES", "fr-FR"] {
        let held = entries_by_id(bundled_text(tag).unwrap());
        let mut texts = BTreeSet::new();
        for (code, ..) in ROWS {
            let sentence = held.get(&error_message_id(code));
            let sentence = sentence.unwrap_or_else(|| panic!("{tag} has no sentence for {code}"));
            let (_, text) = sentence.split_once('=').unwrap();
            // The one that names a register takes its name.
            assert_eq!(
                text.contains("{ $name }"),
                code == "RGS_FOLDER_TAKEN",
                "{tag} {code}"
            );
            texts.insert(text.trim().to_owned());
        }
        assert_eq!(texts.len(), ROWS.len(), "{tag}: two codes share a sentence");
    }
}
