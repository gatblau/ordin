//! Every code in `ALL_CODES` is registered, owned by this crate under the `LEANIX` prefix
//! (ErrorHandling.md EH-LX-1 as amended by EH-LX-2: 17 codes).

use ordin_types::error_registry::{lookup, owns_prefix};

const PACKAGE: &str = "ordin-leanix";

// spec: ordin-desktop/cross-cutting/ErrorHandling#EH-LX-2
#[test]
fn every_code_of_this_crate_is_registered_under_a_prefix_it_owns() {
    assert_eq!(ordin_leanix::ALL_CODES.len(), 17);
    assert!(owns_prefix(PACKAGE, "LEANIX"));
    for code in ordin_leanix::ALL_CODES {
        let entry = lookup(code).unwrap_or_else(|| panic!("{code} is not registered"));
        assert_eq!(entry.owner_crate, PACKAGE, "{code}");
        assert!(code.starts_with("LEANIX_"), "{code}");
        assert_eq!(entry.sentence_id, code.to_lowercase().replace('_', "-"));
    }
}

#[test]
fn the_withdrawn_token_code_is_not_registered() {
    assert!(lookup("LEANIX_TOKEN_REFUSED").is_none());
}
