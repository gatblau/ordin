//! The unit tests: X1 (one test per Error Table row), X2 (one test per Gherkin scenario, same name)
//! and the behaviour around them. The scenarios on git remotes are in `remotes.rs`, those on logging
//! in `tests/`.

#[path = "../../tests/support/mod.rs"]
pub(crate) mod support;

mod acceptance;
mod check_defaults;
mod clone;
mod commit_paths;
mod error_table;
mod feature_branch;
mod helper_health;
// The host tests drive `gh` and `glab` stand-ins that are shell scripts, so they run on Unix only.
#[cfg(unix)]
mod hosts;
mod languages;
mod remotes;
mod rust_toolchain;
#[cfg(unix)]
mod standin;
mod tools;
mod tsserver;
mod workflow_branches;
