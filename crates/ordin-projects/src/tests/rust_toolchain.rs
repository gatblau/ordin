//! PRJ-LSF-10: a folder whose pinned Rust version lacks rust-analyzer is said plainly.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::lsp::toolchain_lacks_helper;

/// A folder of its own under the system temp folder, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "ordin-rust-toolchain-{}",
            uuid::Uuid::now_v7().simple()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn script(dir: &Path, body: &str) -> PathBuf {
    let path = dir.join("rust-analyzer");
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

// Scenario: Error path — the folder's toolchain lacks the component
// spec: ordin-desktop/components/ProjectService#PRJ-LSF-10
#[tokio::test]
async fn rustups_refusal_in_the_folder_is_recognised() {
    let dir = TempDir::new();
    let program = script(
        dir.path(),
        "echo \"error: Unknown binary 'rust-analyzer' in official toolchain '1.96.0-x86_64-unknown-linux-gnu'.\" >&2; exit 1",
    );
    assert!(toolchain_lacks_helper(&program, &[], dir.path()).await);
}

// Scenario: Happy path — the folder's toolchain has the component
// spec: ordin-desktop/components/ProjectService#PRJ-LSF-10
#[tokio::test]
async fn a_helper_that_answers_its_version_starts_as_before() {
    let dir = TempDir::new();
    let program = script(dir.path(), "echo 'rust-analyzer 1.96.0'; exit 0");
    assert!(!toolchain_lacks_helper(&program, &[], dir.path()).await);
}

// Any other failure lets the start go on; the instance's own failure is reported as before.
// spec: ordin-desktop/components/ProjectService#PRJ-LSF-10
#[tokio::test]
async fn another_failure_is_not_taken_for_a_missing_component() {
    let dir = TempDir::new();
    let program = script(dir.path(), "echo 'something else' >&2; exit 1");
    assert!(!toolchain_lacks_helper(&program, &[], dir.path()).await);
}
