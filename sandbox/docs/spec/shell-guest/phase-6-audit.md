# Phase 6 — Self-Audit (`shell-guest`)

> **Status:** Draft — to be promoted by the user after review
> **derivedFromHld:** ADR-043, ADR-044, ADR-018

```
[x] Every new type has a definition: GuestKind, RunRequest.guest, AuditEntry.guest_kind (2C).
[x] Every action has inputs, outputs and errors: G0–G4, C1, C11, C12, C13, C16 (Phase 3).
[x] Every component has an error table or names the inherited one: G1, G2, C11, C13 carry tables; G0/G3/G4 state exit codes inline.
[x] Gherkin per component: G1 4, G2 3, G3 3, G4 3, C13 3.
[x] Build order is a DAG with curl last and separable (2B).
[x] Configuration: one new optional variable with type, default, owner (2D).
[x] Assumptions explicit and reversible (1A, SG-AS-1 … SG-AS-13).
[x] No identifier is used that is neither in the existing source nor defined in this set.
```

Notes:
- RFC 01 acceptance 9 originally said "`curl` is absent from the toolbox"; ADR-044 (accepted later) reverses that, so §4D tests the brokered form.
- The JavaScript guest of ADR-043 stays unimplemented; ADR-043's status line should read "shell guest implemented (spec `docs/spec/shell-guest/`); JavaScript guest not implemented" once this set's playbook has run.
