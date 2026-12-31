//! §W: parts reach disk only through the format plug-in and this writer.

use std::collections::BTreeMap;
use std::sync::Arc;

use ordin_agent_model::{DraftModel, FieldModel, PartKind};
use ordin_format_plugins::{AgentFormat, FormatPlugins};

use super::TempDir;
use crate::writer::{format_error, read_folder, safe_relative, write_files};
use crate::*;

#[test]
fn a_rule_is_written_through_the_ordin_plugin_and_read_back() {
    let dir = TempDir::new();
    let part = FieldModel
        .scaffold(PartKind::Rule, "Tone", "urn:ordin:a:rules:tone")
        .expect("scaffold");
    let writer = PartWriter::new(Arc::new(FormatPlugins::builtin()));
    let written = writer
        .write(
            &dir.0,
            AgentFormat::Ordin,
            vec![part],
            BTreeMap::new(),
            Vec::new(),
        )
        .expect("write");
    assert!(written.paths.iter().any(|p| p == "models/@a/rules/tone.md"));
    let tree = read_folder(&dir.0).expect("read");
    assert!(tree.0.contains_key("models/@a/rules/tone.md"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.0.join("models/@a/rules/tone.md"))
            .expect("meta")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[test]
fn error_a_path_outside_the_folder_is_never_written() {
    for bad in [
        "",
        "/etc/x",
        "../x",
        "a/../b",
        "a//b",
        "a\\b",
        ".git/config",
        "./a",
    ] {
        assert!(!safe_relative(bad), "{bad:?}");
    }
    assert!(safe_relative("models/@a/rules/tone.md"));
    let dir = TempDir::new();
    let files = BTreeMap::from([("../escape.md".to_owned(), b"x".to_vec())]);
    assert_eq!(
        write_files(&dir.0, &files).unwrap_err().code(),
        "AUTHR_STORE_FAILED"
    );
    assert!(!dir.0.parent().expect("parent").join("escape.md").exists());
}

#[test]
fn error_an_import_only_format_is_not_writable() {
    // The Claude Code and Copilot plug-ins read only (ADR-094); `AgentFormat` names only the two
    // writable formats, so the refusal is checked on the plug-in directly.
    let formats = FormatPlugins::builtin();
    let refused = formats
        .get(ordin_format_plugins::FormatId::ClaudeCode)
        .write(&ordin_format_plugins::WriteRequest {
            parts: Vec::new(),
            borrowed: Vec::new(),
            bodies: BTreeMap::new(),
            package: None,
            existing: ordin_format_plugins::SourceTree(BTreeMap::new()),
            starting_vocabulary: Vec::new(),
        })
        .expect_err("read only");
    assert_eq!(refused.code(), "FMT_WRITE_UNSUPPORTED");
    assert_eq!(format_error(refused).code(), "AUTHR_FORMAT_NOT_WRITABLE");
}

// spec: ordin-desktop/components/AuthoringService#AB-PF-3
#[test]
fn a_part_the_format_refuses_is_named_not_called_a_store_fault() {
    let refused = format_error(ordin_format_plugins::FormatError::PartInvalid {
        identifier: "system-role".to_owned(),
        code: "starting_vocabulary_missing".to_owned(),
    });
    assert_eq!(refused.code(), "AUTHR_FIELDS_INVALID");
    assert!(!refused.retryable());
    let crate::error::AuthoringError::FieldsInvalidAt { at, reason } = refused else {
        panic!("not named");
    };
    assert_eq!(at, "part system-role");
    assert!(reason.contains("vocabulary"), "{reason}");
}

// spec: ordin-desktop/components/AuthoringService#AB-15c
#[test]
fn the_profile_carries_the_web_access_declared_on_the_system_role() {
    use crate::profile::{profile_part, Member};
    use ordin_agent_model::PartKind;
    let members = vec![Member {
        kind: PartKind::SystemRole,
        id: "urn:ordin:local:workspaces:probe:system-role".to_owned(),
    }];
    let role = serde_json::json!({"webSearch": true, "webReading": true});
    let part = profile_part(
        &ordin_agent_model::FieldModel,
        "Probe",
        "Searches and reads.",
        crate::types::Authority::RoutesOnly,
        &members,
        &role,
    )
    .expect("a profile");
    let spec = part.manifest.workspace_profile().expect("reads");
    assert!(spec.web_reading && spec.web_search);
    let none = profile_part(
        &ordin_agent_model::FieldModel,
        "Probe",
        "Quiet.",
        crate::types::Authority::RoutesOnly,
        &members,
        &serde_json::json!({"webSearch": "yes"}),
    )
    .expect("a profile");
    let spec = none.manifest.workspace_profile().expect("reads");
    assert!(!spec.web_reading && !spec.web_search);
}
