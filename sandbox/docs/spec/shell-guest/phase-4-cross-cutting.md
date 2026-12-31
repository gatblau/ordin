# Phase 4 — Cross-cutting (`shell-guest`)

> **Status:** Draft
> **derivedFromHld:** ADR-043, ADR-044, ADR-018, ADR-019, ADR-041

## 4A Isolation (inherits ADR-013/019 unchanged)
- **SG-X-1** The shell guest receives exactly what the Python guest receives: the hardened Wasmtime engine, the same `Limits`, the WASI subset (stdin/stdout/stderr pipes, monotonic and real-time clocks, randomness), the optional `/work` preopen, and the single import `env.broker_call`. No socket, no host path outside `/work`, no environment, no arguments, no credential.
- **SG-X-2** No toolbox command can start another program; `xargs` and `find` run only builtins, functions and toolbox commands.
- **SG-X-3** `git` and `curl` are the only commands that touch a network-shaped name; `git` has no network path (SG-G3-5) and `curl` reaches only the broker (SG-G4).

## 4B Error registry additions
| Code | Where | Status |
|---|---|---|
| `GUEST_UNAVAILABLE` | C13 | 503 |
Guest-internal errors SG-ERR-1 … SG-ERR-12 are exit codes and stderr text inside a normal `RunResult`, never daemon error codes.

## 4C Logging and audit
- The daemon's start-up log names the guests it verified (`guests: python[,shell]`).
- Audit entries carry `guest_kind` (SG-C11-2). Guest stdout/stderr redaction (C13) applies to both guests unchanged.

## 4D Security test gate (RFC 01 acceptance 8–10)
The test file `sandbox-host/tests/shell_guest.rs` (feature `integration`, with the committed artefact) is the gate for this set and must pass together with the existing Python runtime and working-folder suites:
1. **Acceptance 8** — the shell artefact's digest is verified before instantiation; a one-byte change is refused with `RUNTIME_ARTIFACT_MISMATCH`.
2. **Acceptance 9** (as amended by ADR-044) — `curl` reaches only granted capabilities through the broker; a non-granted host makes no broker call; `git` refuses every remote subcommand.
3. **Acceptance 10** — the sandbox security tests run with the shell guest: no read or write outside `/work` (absolute paths, `..`, archive entries, `cd ..` above `/work`), no filesystem without `files`, no environment leakage, no native program, fuel / deadline / memory / output limits end runs as `RUNTIME_LIMIT` or truncate output, a folder filled past its bound is stopped, the folder is gone after the run, one run's deadline does not stop another shell run.
