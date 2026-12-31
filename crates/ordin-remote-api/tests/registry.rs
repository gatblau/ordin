//! X4: every code this crate exports in `ALL_CODES` is registered and owned by this crate, and the
//! error type's retry flag matches the registry.

use ordin_remote_api::{RemoteApiError, ALL_CODES};
use ordin_types::error_registry::{lookup, owns_prefix};
use ordin_types::CodedError;

const PACKAGE: &str = "ordin-remote-api";

#[test]
fn every_code_of_this_crate_is_registered_and_owned_by_it() {
    assert_eq!(ALL_CODES.len(), 18);
    for code in ALL_CODES {
        let entry = lookup(code).unwrap_or_else(|| panic!("{code} is not registered"));
        assert_eq!(entry.owner_crate, PACKAGE, "{code}");
        let (prefix, _) = code.split_once('_').expect("a code has a prefix");
        // `SVC_` belongs to the Service API; the Remote API answers three of its codes.
        if prefix != "SVC" {
            assert!(
                owns_prefix(PACKAGE, prefix),
                "{PACKAGE} does not own {prefix}_"
            );
        }
    }
}

#[test]
fn the_error_type_matches_the_registry() {
    for error in [
        RemoteApiError::AddressNotPrivate,
        RemoteApiError::PortInvalid,
        RemoteApiError::ListeningForbidden,
        RemoteApiError::SecretStore,
        RemoteApiError::TlsMaterialInvalid,
        RemoteApiError::BindFailed,
        RemoteApiError::TooManyDesktops,
        RemoteApiError::UnknownPairing,
        RemoteApiError::Datastore,
    ] {
        let entry = lookup(error.code()).expect("registered");
        assert_eq!(entry.retryable, error.retryable(), "{}", error.code());
        assert!(ALL_CODES.contains(&error.code()));
    }
}
