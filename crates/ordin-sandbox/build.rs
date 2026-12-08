//! Compiles in the SHA-256 digests of the Python and shell guests (Sandbox.md *Internal Logic*
//! A.4, SBX-SAVE-4), so the runtime refuses a guest whose bytes differ from the ones this build
//! was made with.

use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::path::PathBuf;

fn digest_of(path: &PathBuf, what: &str) -> String {
    println!("cargo:rerun-if-changed={}", path.display());
    let bytes = std::fs::read(path).unwrap_or_else(|_| panic!("the {what} guest is committed"));
    let mut hex = String::with_capacity(64);
    for b in Sha256::digest(&bytes) {
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let host = manifest_dir.join("../../sandbox/sandbox-host");
    let py = digest_of(&host.join("guest/pysandbox-guest.wasm"), "Python");
    println!("cargo:rustc-env=ORDIN_SANDBOX_PY_DIGEST={py}");
    let shell = digest_of(&host.join("shell-guest/shsandbox-guest.wasm"), "shell");
    println!("cargo:rustc-env=ORDIN_SANDBOX_SHELL_DIGEST={shell}");
}
