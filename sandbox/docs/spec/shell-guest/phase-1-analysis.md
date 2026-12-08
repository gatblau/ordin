# Phase 1 — Analysis & Ambiguity Resolution (`shell-guest`)

> **Status:** Draft (written 2026-12-08 for ordin plan 35 Phase 9, under the user's decision "I want everything done now")
> **derivedFromHld:** `docs/design/sandbox-host/09-decisions.md` ADR-043 (shell side), ADR-044 (`curl`), ADR-018 (supply chain), ADR-041 (working folder); RFC `docs/wip/rfc/01-agent-sandbox-features.md` feature F3 (ordin ADR-040 F3)
> **Branch:** new spec set, authored as a **delta** onto `docs/spec/sandbox-host/`. Baseline behaviour of every existing component is inherited unchanged; this set states only what the shell guest adds or changes. The JavaScript guest of ADR-043 is out of scope.

## Contents
- [1A Assumptions Register](#1a-assumptions-register)
- [1B Open Questions](#1b-open-questions)
- [1C Glossary](#1c-glossary)

## 1A Assumptions Register

Every assumption below was taken by the implementing agent under the user's 2026-12-08 decision and is reversible; each names what changes if it is wrong.

| ID | Area | Assumption | Rationale | Impact if wrong |
|---|---|---|---|---|
| SG-AS-1 | Front door (settles OQ-GU-1) | One MCP tool per guest kind: `python_sandbox` unchanged and `shell_sandbox` beside it, with the same inputs (`code`, `requestedCapabilities`, `dryRun`, `files`). The native `run` request gains an optional `guest` field (`"python"` default, `"shell"`). | ADR-043 recommends it; the tool name is the one ordin's Sandbox.md already uses; a per-kind tool gives the clearer audit RFC1-OQ-3 weighed. | One tool with a `language` input: the MCP descriptor changes, the daemon request is unchanged. |
| SG-AS-2 | Interpreter (shell side of OQ-GU-2/3) | The interpreter is **written in this repository** as a Rust crate with **no third-party dependencies**, compiled to `wasm32-wasip1`. No existing shell (busybox, dash, brush, agent-sandbox's toolbox) is ported or linked. | The user's rule "write our own code so it is all properly integrated" (RFC 01 decisions); zero dependencies makes the ADR-018 supply-chain review the source of this crate alone and makes the build reproducible without patches. | Adopting an upstream shell needs a licence review, a dependency audit and a new reproducibility check. |
| SG-AS-3 | Language subset | The guest answers to POSIX `sh` with the bash additions listed in Phase 3 G1 (`[[ ]]`, `local`, `function`, `$(( ))`, `<<<`, `&>`, `set -o pipefail`). Everything else is refused with the unsupported-feature error (SG-ERR-1). | ADR-043 "pipes, redirections, variables, loops, functions and command substitution"; ordin R-32 accepts that full-bash scripts can fail. | A wider subset is an additive change to G1. |
| SG-AS-4 | Pipelines | A pipeline's stages run **one after another** inside the single guest thread; each stage's whole output is buffered in guest memory and becomes the next stage's input. | WebAssembly here has no threads (ADR-019 `wasm_threads(false)`) and no processes. | An unbounded producer (`yes \| head`) never finishes; it is stopped by the fuel, deadline or memory limit as `RUNTIME_LIMIT` rather than by `SIGPIPE`. |
| SG-AS-5 | Toolbox | The toolbox is exactly the list in Phase 3 G2; each command is a Rust function inside the guest. A name not in the list and not a function or builtin is "command not found" (exit 127). | ADR-043 says the exact list is fixed in `/spec`; no native program can be started. | Adding a command is an additive change to G2 and a new guest digest. |
| SG-AS-6 | `git` | `git` is local-only and offers `init`, `add`, `rm`, `commit`, `status`, `log`, `diff`, `show`, `rev-parse`, `branch` (list and create), `checkout` (switch branch / restore a path), `cat-file`, `hash-object`, `config` (repository-local `user.name`/`user.email` only); `init` names the first branch `main` unless `-b` is given. It reads loose objects and version-2 pack files (with deltas) and writes loose objects only. Remote subcommands (`clone`, `fetch`, `pull`, `push`, `remote`, `submodule`, `ls-remote`) are refused with exit 128 and "remote operations are not available in the sandbox" (ADR-044). | ADR-044 "git has no network path"; agents' "small git inspections" (ADR-043 context). | Further subcommands are additive. |
| SG-AS-7 | `curl` (9f) | `curl` is a shim over the single broker import using a **new request tag `2`** inside the existing `env.broker_call` import (still one capability import, ADR-013/019). The URL's host must equal the `host` of a REST capability granted to the run; the guest learns the granted `{name, host}` pairs from a host-written header line on stdin (SG-AS-8). | ADR-044: the shim finds the capability from the URL's host among those granted; the broker re-checks everything. | A different discovery channel changes only C13's header and G4. |
| SG-AS-8 | Guest input framing | For a shell run the host writes one header line before the script on the guest's stdin: `#!shsandbox-header ` followed by compact JSON `{"v":1,"caps":[{"name":…,"host":…,"kind":"rest"\|"mcp"}]}` and `\n`. The guest reads exactly the first line as the header; the script is the rest. A missing or malformed header ends the run with exit 70 before any script runs. | The Python guest's stdin carries only code; the shell guest needs the capability hosts for `curl`. The host always writes the header, so script text cannot impersonate it. | Header format changes are internal to C13 and G1. |
| SG-AS-9 | Audit | `AuditEntry` gains `guest_kind`; the broker records the kind with each minted capability handle, so every audited call names the guest that made it. Existing minters that do not know the kind record `python`. | ADR-043 "each audit entry records which guest kind made the call". | Audit consumers need the field mapped. |
| SG-AS-10 | Supply chain | The shell guest artefact is `shell-guest/shsandbox-guest.wasm`, its digest is a second line in `CHECKSUMS.txt`, it is verified by `SandboxRuntime::new` before compilation (the same fail-closed check as Python), and `make guest-verify` rebuilds and compares **both** guests. The daemon reads the expected digest from the new optional variable `PYS_SHELL_GUEST_ARTIFACT_DIGEST`; unset means the shell guest is not offered. | ADR-018 applied to each guest (ADR-043). Optional keeps existing Python-only deployments starting unchanged. | Making it required breaks existing deployments' start-up. |
| SG-AS-11 | Limits | The shell guest runs under the same `Limits` (fuel, epoch deadline, memory, output cap) and ADR-041 `/work` rules as Python; no shell-specific limit exists except the guest-internal recursion bound of 200 nested function calls / `eval` / `source` levels (SG-ERR-4). | ADR-043 "same boundary for all three". | — |
| SG-AS-12 | Time and environment | The guest gets no host environment and no arguments (unchanged WASI subset). Inside the script, `HOME=/work`, `PWD`, `OLDPWD`, `IFS`, `PATH=/bin` (informational only) and `SHELL=/bin/sh` are pre-set by the interpreter. `date` is not in the toolbox; `sleep` waits on the WASI monotonic clock. | Deny-by-default WASI (ADR-019). | — |
| SG-AS-13 | Text encoding | Commands operate on bytes; regular expressions and `tr`/`cut -c` treat input as UTF-8 where valid and as single bytes otherwise. No locale support. | No locale data in the guest. | Locale-specific collation of `sort` differs from GNU (byte order). |

## 1B Open Questions

| ID | Question | Status |
|---|---|---|
| SG-OQ-1 | Should `curl` support `-F` multipart uploads? | Non-blocking; refused as unsupported (SG-ERR-1) in this revision. |
| SG-OQ-2 | Should `git` write pack files (`gc`, `repack`)? | Non-blocking; refused as unsupported. |
| SG-OQ-3 | The JavaScript guest of ADR-043 (OQ-GU-2 JavaScript side) | Out of this set. |

## 1C Glossary

| Term | Meaning |
|---|---|
| Guest kind | Which WebAssembly artefact runs a request: `python` (RustPython, ADR-014) or `shell` (this set). |
| Shell guest | `shsandbox-guest`, the `wasm32-wasip1` artefact built from `sandbox-host/shell-guest/`. |
| Toolbox | The fixed list of commands implemented inside the shell guest (G2, G3, G4). |
| Builtin | A command the interpreter itself implements because it changes interpreter state (`cd`, `export`, `local`, …). |
| Header line | The host-written first stdin line of a shell run (SG-AS-8). |
| Unsupported-feature error | SG-ERR-1: the run ends with exit 2 and stderr naming the feature. |
