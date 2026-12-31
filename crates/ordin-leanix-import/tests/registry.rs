//! Every code of this crate is registered under the `LXI` prefix, which it owns (EH-CI-1: 5 codes).

use ordin_types::error_registry::{lookup, owns_prefix};

const PACKAGE: &str = "ordin-leanix-import";

// spec: ordin-desktop/cross-cutting/ErrorHandling#EH-CI-1
#[test]
fn every_code_of_this_crate_is_registered_under_a_prefix_it_owns() {
    assert_eq!(ordin_leanix_import::ALL_CODES.len(), 5);
    assert!(owns_prefix(PACKAGE, "LXI"));
    for code in ordin_leanix_import::ALL_CODES {
        let entry = lookup(code).unwrap_or_else(|| panic!("{code} is not registered"));
        assert_eq!(entry.owner_crate, PACKAGE, "{code}");
        assert_eq!(entry.sentence_id, code.to_lowercase().replace('_', "-"));
        let again = matches!(*code, "LXI_BUSY" | "LXI_TIMED_OUT");
        assert_eq!(entry.retryable, again, "{code}");
    }
}
