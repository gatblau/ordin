//! `shsandbox-guest` — the shell guest of the sandbox (ADR-043; spec
//! `docs/spec/shell-guest/`). A POSIX `sh` interpreter with the bash additions of SG-G1-1
//! and a toolbox of commands implemented as functions in this crate (G2, G3, G4). It runs
//! inside the same WebAssembly room as the Python guest: no process can be started, the only
//! directory is the run's `/work` folder (ADR-041), and the only egress is the single broker
//! import (ADR-013, ADR-044).

pub mod arith;
pub mod ast;
pub mod broker;
pub mod builtins;
pub mod exec;
pub mod json;
pub mod parse;
pub mod pattern;
pub mod regex;
pub mod tools;

#[cfg(test)]
mod tests;

use exec::Cap;

/// The prefix of the host-written header line (SG-AS-8).
pub const HEADER_PREFIX: &str = "#!shsandbox-header ";

/// Parses the header line into the run's granted capabilities (SG-G0-1).
pub fn parse_header(line: &str) -> Result<Vec<Cap>, String> {
    let body = line.strip_prefix(HEADER_PREFIX).ok_or("missing header")?;
    let j = json::parse(body)?;
    if j.get("v").and_then(|v| v.as_f64()) != Some(1.0) {
        return Err("unknown header version".into());
    }
    let mut caps = Vec::new();
    for c in j
        .get("caps")
        .and_then(|c| c.as_arr())
        .ok_or("missing caps")?
    {
        let name = c.get("name").and_then(|v| v.as_str()).ok_or("cap name")?;
        let host = c.get("host").and_then(|v| v.as_str()).unwrap_or("");
        let kind = c.get("kind").and_then(|v| v.as_str()).unwrap_or("rest");
        caps.push(Cap {
            name: name.to_string(),
            host: host.to_string(),
            kind: kind.to_string(),
        });
    }
    Ok(caps)
}
