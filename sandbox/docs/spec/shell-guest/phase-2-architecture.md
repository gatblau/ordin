# Phase 2 — Architecture (`shell-guest`)

> **Status:** Draft
> **derivedFromHld:** ADR-043, ADR-044, ADR-018, ADR-041 (`docs/design/sandbox-host/09-decisions.md`)

## 2A Component map

| ID | Component | Location | New / changed |
|---|---|---|---|
| G1 | Shell interpreter (lexer, parser, expander, executor, builtins) | `sandbox-host/shell-guest/src/{lex,parse,ast,expand,exec,builtins,pattern}.rs` | New |
| G2 | Toolbox — text, file and archive commands | `sandbox-host/shell-guest/src/tools/{text,files,sed,awk,archive,deflate}.rs` | New |
| G3 | Toolbox — local `git` | `sandbox-host/shell-guest/src/tools/git.rs`, `src/sha1.rs` | New |
| G4 | Toolbox — `curl` shim (ADR-044) | `sandbox-host/shell-guest/src/tools/curl.rs` | New (sub-phase 9f) |
| G0 | Guest entry (header line, broker import, exit) | `sandbox-host/shell-guest/src/main.rs`, `src/lib.rs` | New |
| C1 | Config | `src/config.rs` | Changed: optional `PYS_SHELL_GUEST_ARTIFACT_DIGEST` |
| C11 | IdentityBroker | `src/broker.rs` | Changed: guest kind per handle; audit field; tag-2 request |
| C12 | SandboxRuntime | `src/runtime.rs` | Changed: tag `2` in the one import (9f); otherwise unchanged (guest-agnostic) |
| C13 | SandboxController | `src/controller.rs` | Changed: per-run guest choice, header line, `GUEST_UNAVAILABLE` |
| C16 | MCP front door | `src/mcp.rs` | Changed: `shell_sandbox` tool |
| C3 | AuditLogger / `AuditEntry` | `src/types.rs` | Changed: `guest_kind` |
| BLD | Build and supply chain | `Makefile`, `CHECKSUMS.txt`, `shell-guest/Cargo.toml` | Changed / new |

## 2B Build order (DAG)

G0/G1 → G2 → G3 → (C3, C11, C1) → C12 → C13 → C16 → G4 + C11 tag 2.
G4 is last and separable: removing it leaves G1–G3 and every daemon change intact (the `curl` name then answers "command not found").

## 2C Shared types (Rust, `src/types.rs`)

```rust
/// Which guest runs a request (ADR-043). Wire values "python" / "shell".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GuestKind {
    #[default]
    Python,
    Shell,
}
impl GuestKind { pub fn as_str(&self) -> &'static str; } // "python" | "shell"

pub struct RunRequest {
    // … existing fields unchanged …
    /// The guest that runs `code` (ADR-043). Absent → Python.
    #[serde(default)]
    pub guest: GuestKind,
}

pub struct AuditEntry {
    // … existing fields unchanged …
    /// The guest kind whose code made the call (ADR-043).
    pub guest_kind: GuestKind,
}
```

## 2D Configuration

| Variable | Type | Default | Required | Owner |
|---|---|---|---|---|
| `PYS_SHELL_GUEST_ARTIFACT_DIGEST` | lowercase hex SHA-256 (64 chars) | unset | no | C1 → bootstrap (`main.rs`) |

Unset: the daemon starts with the Python guest only and logs `shell guest not configured`; a `shell` request is refused with `GUEST_UNAVAILABLE`. Set but not equal to the digest of the bundled shell artefact: start-up fails closed with `RUNTIME_ARTIFACT_MISMATCH`, as for Python.

## 2E Guest ABI (both guests share it)

- WASI command (`_start`), no arguments, no environment, stdin/stdout/stderr pipes, optional preopen `/work`.
- One capability import `env.broker_call(kind, api_ptr, api_len, a_ptr, a_len, b_ptr, b_len, out_ptr, out_cap) -> i32`. Tags: `0` REST (`a` verb, `b` path; returns body), `1` MCP (`a` tool, `b` arguments JSON; returns envelope JSON), `2` REST with request envelope (`a` verb, `b` request JSON; returns response envelope JSON) — tag 2 is added by 9f (C12, G4).
- The shell guest exits with the script's exit status (0–255), with 70 on a header failure, with 2 on SG-ERR-1/2.
