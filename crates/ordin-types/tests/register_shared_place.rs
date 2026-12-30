//! The places of a shared register (SharedTypes.md ST-RG-3).

use ordin_types::domain::register::{
    FolderPlace, LeftOutItem, PublishProblem, SharedAccess, SharedPlace,
};
use ordin_types::RegisterItemId;
use serde_json::{json, Value};

fn place() -> Value {
    json!({ "host": "github.com", "repository": "acme/architecture", "branch": "main", "folder": "architecture-register" })
}

/// `place()` with `key` set to `value`.
fn with(key: &str, value: &str) -> Result<FolderPlace, serde_json::Error> {
    let mut raw = place();
    raw[key] = json!(value);
    serde_json::from_value(raw)
}

// Scenario: Happy path — a status round-trips
// spec: ordin-desktop/components/SharedTypes#ST-RG-3
#[test]
fn a_shared_place_round_trips() {
    let raw = json!({
        "place": place(), "label": "acme/architecture › architecture-register", "access": "read_only",
        "as_of": "2026-12-28T14:05:00.000Z", "newer": true, "left_out": 2, "confirming": true,
        "in_step": true, "held": 1, "trouble": "RGS_SHARED_UNREACHABLE",
    });
    let read: SharedPlace = serde_json::from_value(raw.clone()).unwrap();
    assert_eq!(read.access, SharedAccess::ReadOnly);
    assert_eq!(serde_json::to_value(&read).unwrap(), raw);

    let id = RegisterItemId::new();
    let problem = json!({ "id": id, "name": "Billing uses Ledger", "code": "RGS_NOT_FOUND" });
    let read: PublishProblem = serde_json::from_value(problem.clone()).unwrap();
    assert_eq!(serde_json::to_value(read).unwrap(), problem);
    let left = json!({ "path": "elements/21/x.json", "name": null, "code": "RGS_FILE_NAME" });
    let read: LeftOutItem = serde_json::from_value(left.clone()).unwrap();
    assert_eq!(serde_json::to_value(read).unwrap(), left);

    let mut unknown = raw;
    unknown["access"] = json!("owner");
    assert!(serde_json::from_value::<SharedPlace>(unknown).is_err());
}

// Scenario: Error path — a folder that leaves the repository
// spec: ordin-desktop/components/SharedTypes#ST-RG-3
#[test]
fn a_place_keeps_its_limits() {
    let long = "a".repeat(1_024);
    for good in ["architecture-register", "docs/a b/ünï", "..a/b..", &long] {
        assert_eq!(with("folder", good).unwrap().folder, good);
    }
    let longer = "a".repeat(1_025);
    for bad in [
        "a/../b", "..", ".", "a/./b", "", "/a", "a/", "a//b", "a\nb", &longer,
    ] {
        assert!(with("folder", bad).is_err(), "{bad:?}");
    }
    let host = "a".repeat(256);
    let repository = format!("a/{}", "b".repeat(254));
    for (key, bad) in [
        ("host", ""),
        ("host", "GitHub.com"),
        ("host", &host),
        ("repository", "architecture"),
        ("repository", "acme/"),
        ("repository", "acme/../x"),
        ("repository", &repository),
        ("branch", ""),
        ("branch", &host),
    ] {
        assert!(with(key, bad).is_err(), "{key} {bad:?}");
    }
    assert!(with("repository", "group/part/architecture").is_ok());
}

// spec: ordin-desktop/components/SharedTypes#ST-RG-3
#[test]
fn a_repository_is_the_same_in_either_case_and_a_folder_is_not() {
    let one: FolderPlace = serde_json::from_value(place()).unwrap();
    assert_eq!(one, with("repository", "Acme/Architecture").unwrap());
    assert_ne!(one, with("repository", "acme/other").unwrap());
    assert_ne!(one, with("folder", "Architecture-register").unwrap());
    assert_ne!(one, with("branch", "Main").unwrap());
}
