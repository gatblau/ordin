# Phase 5 — Generation Playbook (`shell-guest`)

> **Status:** Draft
> **derivedFromHld:** ADR-043, ADR-044, ADR-018

Each step is a sub-phase of ordin plan 35 Phase 9 and is tested on the build server before the next.

## Step 9b — Interpreter core (G0, G1, BLD)
- [ ] Crate `shell-guest/` with lexer, parser, expander, executor, builtins, glob and regex engines; native unit tests (`make guest-test`).
- [ ] `make shell-guest`, `make guest-verify` for both guests; `CHECKSUMS.txt` second line.

## Step 9c — Toolbox (G2, G3)
- [ ] Text commands, `sed`, `awk`, file commands, `tar`/`gzip`/`zip` over an in-crate deflate/inflate, local `git` with SHA-1, index, loose and packed objects.
- [ ] Unit tests per SG-ERR row and per Gherkin scenario of G2 and G3.

## Step 9d — Daemon integration (C1, C3, C11, C13, C16, main)
- [ ] `GuestKind`, `RunRequest.guest`, `AuditEntry.guest_kind`, `mint_caps_for`, `with_shell_runtime`, `GUEST_UNAVAILABLE`, header line, `shell_sandbox` tool, `PYS_SHELL_GUEST_ARTIFACT_DIGEST`.
- [ ] Controller and MCP tests for SG-C13 / SG-C16 scenarios.

## Step 9e — Acceptance and security gate (Phase 4 §4D)
- [ ] `tests/shell_guest.rs` with the real artefact; the existing `runtime`, `workdir`, `controller`, `mcp` suites still pass.

## Step 9f — `curl` (G4, SG-C11-3, SG-C12-2)
- [ ] Tag 2 in the runtime, `call_enveloped_boxed`, the guest's `curl`; G4 scenarios through a recording broker.
