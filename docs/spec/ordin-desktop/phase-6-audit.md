# Phase 6 — Self-Audit

> **Spec set:** `ordin-desktop` · **Phase:** 6 — Self-Audit (twenty-sixth run, first after the January 2026 amendment *Meeting minutes*) · **Status:** **Passed** on the second run, 2026-01-31, after the user approved the HLD delta (revision 0.69.0, ADR-122); the first run failed on items 20 and *HLD consistency* only · **Mode:** greenfield
> **derivedFromHld:** 0.92.0 · **Date:** 2026-01-31 · **Supersedes:** the twenty-fifth audit of January 2026 (Passed, for the set amended by ADR-117) and every earlier run (see *Earlier audits*)
> **Checklist:** `.claude/skills/specgen/references/audit-checklist.md` (every item binary).
> **Scope:** new — `components/TranscriptionService.md`, `components/ObsRecorderAdapter.md`, `components/MinutesService.md`; amended (amended January 2026; user decision; Approved by the user January 2026) — `components/DictationService.md` (DICT-TRX-1), `components/IdentityAndCredentials.md` (ID-OBS-1), `components/JournalAndArtefactStore.md` (JA-MIN-1 to JA-MIN-3), `components/OrdinHost.md` (OH-MIN-1 to OH-MIN-3), `components/ServiceApi.md` (SVC-MIN-1 to SVC-MIN-4), `components/OrdinDesktop.md` (DSK-MIN-1 to DSK-MIN-5), `components/ScreensModule.md` (SM-MIN-1 to SM-MIN-10), `cross-cutting/ErrorHandling.md` (43 codes, four prefixes), `cross-cutting/Configuration.md` (minutes settings), `phase-1-analysis.md` (SA-MIN-01 to SA-MIN-12, C-108 to C-111, four glossary terms), `phase-2-architecture.md` (three inventory rows), `phase-2c-shared-types-wire.md` (§23), `phase-5-playbook.md` (Steps 80–82, §7.8 rows, §7.15, §9 item 1). Every other file: unchanged.

Paths are relative to `docs/spec/ordin-desktop/` unless they start with `docs/` or `.claude/`.

## Verdict

**Passed (second run, 2026-01-31).** Every item of the checklist and every additional check passes. The first run failed on item 20 and on *HLD consistency*, both waiting on the HLD delta; the user approved it ("yes, approve and run breakdown"), it was applied as HLD revision 0.69.0 with ADR-122 and one changelog line, and every file in *Scope* now reads `derivedFromHld: 0.69.0`.

## Checklist

| # | Item | Result |
|---|---|---|
| 1 | Complete data models | Pass — `minutes` table (both engines), `Transcript`, settings file, recording and transcript files |
| 2 | Actions: inputs, outputs, steps, errors | Pass — each new public method and each of the twenty commands |
| 3 | No banned phrases | Pass — added text scanned case-sensitively |
| 4 | At least three Gherkin scenarios per component, including an error path | Pass — Transcription 9, OBS 6, Minutes 8; amendments: Identity 4, Journal 4, Ordin Host 4, Service API 4, Desktop 4, Screens 7 (DICT-TRX-1 changes no behaviour) |
| 5 | Error table of at least two rows | Pass |
| 6 | Every emitted code in the registry with its retryability | Pass — enumerated from the new specs' Error Tables and enums (no source emits them yet): 13 `TRX_`, 12 `OBS_`, 12 `MIN_`, 3 `MINUTES_`, 3 `OH_MINUTES_*`; each owner named; the `CRED_`, `DSK_`, `JRNL_`, `SVC_` codes reused are already registered |
| 7 | Cross-component interactions on both sides | Pass — Minutes ↔ Transcription, OBS, Journal (JA-MIN-2), Ordin Host (`MinutesWriter` ↔ OH-MIN-1), Identity (ID-OBS-1 ↔ OBS §B2), Service API ↔ Desktop ↔ Screens; Dictation ↔ Transcription (DICT-TRX-1) |
| 8 | Phase 2B is a DAG | Pass — Transcription 3 → Localisation 2; OBS 3 → Identity 1, Localisation 2; Minutes 4 → 3, 3, 2, 1; no edge to the Ordin Host |
| 9 | Configuration values listed | Pass — Configuration.md *Minutes settings*; no environment variable or profile key added |
| 10 | Self-contained specs | Pass — shared types and interfaces copied into each new spec |
| 11 | Assumptions complete; open questions blocking only | Pass — SA-MIN-01 to SA-MIN-12 resolve the six non-blocking questions; no blocking question |
| 12 | Example input and output | Pass |
| 13 | Shared types once in 2C, copied | Pass — §23 |
| 14 | Security for every entry point | Pass — twenty `Local` rows, five person-only, the password never echoed or logged, loopback-only WebSocket, transcript text as content in the minutes run |
| 15 | Performance targets | Pass — SA-MIN-03 budgets, command latencies, memory ceiling |
| 16 | en-GB | Pass |
| 17 | Rollback for destructive schema changes | Pass — migration step 4 only adds a table and an index |
| 18 | `derivedFromHld` on new and amended specs | Pass |
| 19 | No ADR-shaped paragraph in a spec | Pass — the trade-off is drafted as ADR-122 in the held delta, not in a spec |
| 20 | Spec glossary terms in the HLD glossary | Pass — *Minutes*, *Transcript*, *Speech model*, *Recording indicator* added to `docs/design/ordin-desktop/00-overview.md` (first run: Fail, closed by H-3) |
| 21 | Every `derivedFromHld` matches the HLD revision | Pass — the eighteen files in *Scope* read 0.69.0; the other files keep their earlier value and change nothing derived from ADR-122 (their move to 0.69.0 rides with their next amendment) |
| 22 | Revision bumps have changelog lines | Pass — 0.69.0 has its line in `99-changelog.md` |

### Additional checks

- **HLD consistency — Pass (first run: Fail).** Closed by ADR-122, which amends ADR-078 for meeting recordings only. HLD 09 ADR-078 ("Dictation uses macOS's own on-device speech recognition only; it is off on Windows and needs no bundled model") and ADR-043's amendment state there is no speech model. The new Transcription Service downloads one, with consent, for meeting recordings only. The specs keep dictation unchanged (DICT-TRX-1), recorded in the HLD as item H-1 (ADR-122).
- **Identifiers.** Every existing identifier cited was read in this run: `apps/desktop/Cargo.toml:19-32`; `crates/ordin-dictation/{Cargo.toml,src/lib.rs}`; `crates/ordin-identity/src/{accounts.rs,secret.rs,error.rs}` (`CRED_KEYCHAIN_UNAVAILABLE`); `crates/ordin-host/src/{crews.rs,types.rs,task_form.rs,conversation.rs}`; `crates/ordin-journal/src/sql/` (version 3); `crates/ordin-service-api/src/commands/mod.rs` (`WebPage`); `crates/ordin-types/src/id.rs` (`WorkspaceId`, `RunId`, `DashboardId`); `crates/ordin-craft-toolkit/src/definitions.rs`; `deny.toml` (`MPL-2.0` allowed); `Cargo.lock` (`tokio-tungstenite`, `zip`, `quick-xml`, `sha2`, `reqwest` present; `symphonia`, `whisper-rs`, `rubato` absent). New identifiers are spec intent.
- **Counts.** Catalogue 451 → 471 rows, `Interactive` 435 → 453, groups 48 → 49 (10 behind a switch). Registry header 2118 → 2161 and owners 79 → 82.

### Open items (not failures)

- **O-MIN-1** The registry header count was already eight below the registry's rows before this amendment (2118 stated, 2126 rows at `HEAD`, 2128 with the in-flight Confluence rows); this run adds 43 rows and 43 to the header, and leaves the earlier difference for a recount.
- **O-MIN-2** The OBS sentences quote OBS's own menu labels ("Tools › WebSocket Server Settings", "Server Password"), which hold a word EH-SEN-2 lists. EH-SEN-1 binds codes of crates built with no switch on; the `OBS_` crate is behind `minutes`, so the rule does not bind them, and the quotation is what the person must find on screen.
- **O-MIN-3** SA-MIN-09 places **Record** on the workspace's Minutes screen because the request's "team view" names no screen of this spec set.

## HLD-impact-pass — approved by the user and applied, 2026-01-31 (revision 0.69.0)

Applied to `docs/design/ordin-desktop/` (`README.md` revision 0.68.0 → 0.69.0; 00, 01, 02, 03, 05, 06, 09, 99).

- **H-1 `09-decisions.md` — ADR-122 (new): Meeting minutes are made on the computer from transcripts and recordings; OBS records; Ordin writes.** *Decision:* Ordin makes minutes from `.vtt`, `.docx` and `.txt` transcripts and from `.m4a`, `.mp3` and `.wav` recordings; recordings are turned into text on the computer by a downloaded whisper.cpp-class speech model (larger, about 1.5 GB, by default; smaller, about 470 MB, by setting), downloaded only after the person agrees and checked by checksum; Ordin records meetings by controlling the person's own OBS over its local WebSocket; Ordin's agent writes the minutes, sending the transcript text — never audio — to the AI service the person's agents already use, after a one-time notice. *Context:* meeting outcomes are lost or written by hand; meeting-tool integrations need company consent. *Consequences:* ADR-078's "no speech model" stays true for dictation and gains an exception for meeting recordings; a new build switch `minutes`; the person is reminded to tell participants each time they record. *Alternatives:* cloud transcription (breaks local-only), meeting-tool integrations (need company consent), operating-system recognisers (none usable on Windows; macOS's is for live dictation). Status: decided by the user, January 2026.
- **H-2 `02-architecture.md`** — three components: Transcription Service (in the dictation module), OBS Recorder Adapter, Minutes Service, with their arrows (Minutes → Transcription, OBS, Journal; Minutes → Ordin Host through the program).
- **H-3 `00-overview.md` glossary** — *Minutes*, *Transcript*, *Speech model*, *Recording indicator* (definitions as Phase 1C).
- **H-4 `05-tech-stack.md`** — `symphonia` (audio decoding, MPL-2.0), whisper.cpp through `whisper-rs` (speech recognition, MIT; binding licence per C-108).
- **H-5 `01-context.md`** — OBS (a recording program the person installs, reached on this computer only) and the speech-model download address as neighbouring systems.
- **H-6 `03-sequences.md`** — "Record a meeting": Record → reminder → OBS StartRecord → indicator → Stop → StopRecord → move file → transcribe → notice (first time) → Ordin writes → minutes under **Minutes**.
- **H-7 `06-regulatory.md`** — recording consent: the person is responsible for telling participants; Ordin reminds on every Record and shows a constant indicator; recordings stay on the computer until deleted.
- **Changelog line (`99-changelog.md`):** "January 2026 — user decision: meeting minutes from transcripts and recordings, made on the computer with a downloaded speech model after consent; recording through the person's own OBS; Ordin writes the minutes after a one-time notice (ADR-122; 00, 01, 02, 03, 05, 06, 09)."

## What happens next

`/breakdown` has planned §7.15 in a working plan kept outside the repository; `/apply` runs it one phase at a time.

## Decisions needed from you

None outstanding for the spec set. The plan's own open assumptions (confirmation items C-108 to C-111) are settled by its phases.

## Earlier audits

- **Twenty-fifth audit (January 2026): Passed** for the set before this amendment (icons, ADR-117, decision 99); the user promoted it to *Approved* on 2026-01-28.
- **Twenty-fourth audit (January 2026): Passed** for the set before this amendment (the look of the screens, ADR-116, decision 98), after two failing runs (eleven, then seven defects); the user promoted the set to *Approved*.
- **Twenty-third audit (January 2026): Passed** for the set before this amendment (per-document read access for knowledge agents, ADR-115, decision 94); the user promoted the set to *Approved*.
- **Twenty-second audit (January 2026): Passed** for the set before this amendment (releases and updates, ADR-114, decision 93); the user promoted the set to *Approved*.
- **Twenty-first audit (January 2026): Passed** for the set before this amendment (knowledge agents and the Open Knowledge Format, ADR-112 and ADR-113); the user promoted the set to *Approved*. Its open items O-3…O-24 and advisories A-17…A-48 are carried below.
- **Twentieth audit (January 2026): Passed** for the set before this amendment (agentic memory as a core capability, ADR-111); the amended specs waited for the user's promotion and are covered again by this run.
- **Nineteenth audit (January 2026): Passed** for the set before this amendment (reading other teams' knowledge, ADR-110); the user promoted the set to *Approved*.
- **Eighteenth audit (January 2026): Passed** for the set before this amendment (Ordin's language and language files, ADR-109); the user promoted the set to *Approved*.
- **Seventeenth audit (January 2026): Passed** for the set before this amendment (continuing an earlier conversation, ADR-108); the user promoted the set to *Approved*.
- **Sixteenth audit (January 2026): Passed** for the set before this amendment (every run done by ordin, ADR-107); the user promoted the set to *Approved*.
- **Fifteenth audit (January 2026): Passed** for the set before this amendment (Jira issues and handovers, ADR-106); the user promoted the set to *Approved*.
- **Fourteenth audit (January 2026): Passed** for the set before the Jira amendment (page links, ADR-104); the user promoted the set to *Approved*.
- **Thirteenth audit (January 2026): Passed** for the set before the page-links amendment (team-knowledge fixes J-1…J-4 verified); the user promoted the set to *Approved*.
- **Twelfth audit (January 2026): Failed**, J-1…J-4 — fixed.
- **Eleventh audit (January 2026): Passed** for the set before the team-knowledge amendment.
- **Tenth audit: Failed**, H-1…H-4 and advisory A-26 — fixed.
- **Ninth audit: Failed**, G-1, G-2 — fixed.
- **Eighth audit: Failed**, F-1…F-4 — fixed.
- **Seventh audit (first after the Slack amendment): Failed**, D-1…D-5 — fixed.
- **Sixth audit (January 2026): Passed** for the set before the Slack amendment. Earlier runs: every defect fixed and still fixed.

## Amendment audit, 2026-01-31 — Ordin's minutes and transcription tools (approved)

> **Scope:** amended — `components/OrdinHost.md` (OH-MIN-4 to OH-MIN-11; OH-MIN-1 step 4), `components/MinutesService.md` (MIN-TR-1 to MIN-TR-5), `components/TranscriptionService.md` (TRX-ORD-1, TRX-ORD-2), `components/ServiceApi.md` (SVC-MIN-2 amended, SVC-MIN-5), `components/ScreensModule.md` (SM-MIN-11), `components/OrdinDesktop.md` (DSK-MIN-6), `components/McpFront.md` (SA-MCP-SRV-01), `components/SessionSupervisor.md` (SUP-SRV-1), `components/ClaudeLocalAdapter.md` and `components/CopilotLocalAdapter.md` (the copy into `SessionGrant`), `cross-cutting/ErrorHandling.md` (6 codes), `phase-2c-shared-types-wire.md` (WIRE-MIN-7, WIRE-RUN-SRV-1), `phase-5-playbook.md` (PB-MIN-4). HLD: `09-decisions.md` ADR-122 amended, revision 0.70.0. **Status:** self-audit passed; Approved by the user, 2026-01-31 ("approve as written").

| # | Item | Result |
|---|---|---|
| 1 | Complete data models | Pass — `MinutesJobPurpose`, `TranscriptReady`, `LocalFile`, `MinutesExportFormat`, `only_servers`, every tool's argument type with bounds |
| 2 | Every action has trigger, inputs, outputs, side effects, errors | Pass — eleven tools (OH-MIN-7 answers 1–9), `transcribe`, `transcription` |
| 3 | Error table per changed component | Pass — OrdinHost (5 rows + owners' codes), MinutesService (1 row) |
| 4 | Codes registered | Pass — ErrorHandling.md rows and counts (`OH_` 58, `MIN_` 13, total 2,167) |
| 5 | Gherkin per behaviour | Pass — OrdinHost 9 scenarios, MinutesService 4, McpFront 1 |
| 6 | No unverified identifier | Pass — ports, types, crates and ids read in this run (Evidence lines) |
| 7 | No banned phrase | Pass — after one fix in OH-MIN-8 |
| 8 | Security for every entry point | Pass — tools offered to Ordin only; person-only set widened (SVC-MIN-2); paths confined to the folder after link resolution; export never replaces a file; a minutes run limited to server `ordin` in the MCP Front, closing the 2026-01-31 finding |
| 9 | Long work never holds a tool call | Pass — transcription is a job (MIN-TR-1); tool calls stay within McpFront.md's 300 s |
| 10 | Build switch | Pass — every tool and type behind `minutes`; `only_servers` in every build, unused without it |
| 11 | Playbook | Pass — PB-MIN-4 names the steps and the gate |
| 12 | HLD consistency | Pass — the ADR-122 delta approved by the user |
| 13 | Spec anchors | Pass — `make doc-ref-check`: 0 dangling |

### Assumptions chosen here (the user may change any)

- **A-1** Transcription for Ordin runs as a minutes job the person sees and can cancel, not inside the tool call (a call is stopped at 300 s).
- **A-2** Ordin needs no folder grant for the minutes file tools: grants limit agents, and these tools are offered only to Ordin, acting for the person.
- **A-3** Deleting a recording and removing the speech model join the person-only commands.
- **A-4** The minutes-run fix sits in the MCP Front (one rule for every provider, present and future), with the host's own offer kept as a second check.
- **A-5** A recording turned into text for Ordin passes the one-time notice, because Ordin sends the text to the AI service when it reads it.
- **A-6** Ordin gets no tool to stop a recording.

## Amendment audit, 2026-02-01 — The speech model chosen by the machine (approved)

> **Scope:** amended — `components/TranscriptionService.md` (TRX-MACH-1 to TRX-MACH-4), `components/MinutesService.md` (MIN-MACH-1 to MIN-MACH-4), `components/ScreensModule.md` (SM-MIN-12), `phase-2c-shared-types-wire.md` (WIRE-MIN-8), `phase-1-analysis.md` (SA-MIN-01, SA-MIN-03, C-110), `phase-5-playbook.md` (PB-MIN-5). HLD: `09-decisions.md` ADR-122 and the `00-overview.md` glossary amended, revision 0.71.0. **Status:** self-audit passed; Approved by the user, 2026-02-01 ("approve as written").

| # | Item | Result |
|---|---|---|
| 1 | Complete data models | Pass — `MachineFacts` (four fields with their sources and fallbacks), `SpeechModelSetting`, `MinutesStatus.recommended_model` |
| 2 | Every action has trigger, inputs, outputs, side effects, errors | Pass — `machine_facts`, `recommend`, `recommended_model`; the model in use at B3, C1, C4 and status |
| 3 | Error table per changed component | Pass — no new code; unreadable facts fall to Smaller; `MIN_SETTING_INVALID` covers a bad value |
| 4 | Codes registered | Pass — none added |
| 5 | Gherkin per behaviour | Pass — TranscriptionService 1 outline (8 rows) + 1, MinutesService 4, ScreensModule 2 |
| 6 | No unverified identifier | Pass — `sysctlbyname` (libc 0.2.191), `GlobalMemoryStatusEx` (windows-sys 0.61.2, `Win32/System/SystemInformation`), `available_parallelism` and `is_x86_feature_detected!` (std), `SpeechModelChoice`, `MinutesSettings`, `MinutesSettingsChange`, `MinutesStatus` (crates/ordin-types/src/wire/minutes.rs) |
| 7 | No banned phrase | Pass |
| 8 | Security for every entry point | Pass — no new entry point; the facts are read locally and logged without personal data |
| 9 | Long work never holds a tool call | Pass — the facts are read once per process, within 100 ms |
| 10 | Build switch | Pass — all behind `transcription` / `minutes` |
| 11 | Playbook | Pass — PB-MIN-5 names the steps and the gate |
| 12 | HLD consistency | Pass — ADR-122 and the glossary amended in the same draft |
| 13 | Spec anchors | Not run — `make doc-ref-check` runs on the server once the draft is approved and committed |

### Assumptions chosen here (the user may change any)

- **A-1** The thresholds: Apple silicon with 16 GB, or x86 with AVX2, 8 or more logical processors and 16 GB, gets the larger model; any other computer the smaller one. Basis: 45.7 s per 60 s on 8 x86 processors is at SA-MIN-03's x86 budget.
- **A-2** The recommendation is worked out again on every start, so moving to another computer changes it; the person's own choice is never overwritten.
- **A-3** A settings file written before this amendment keeps its value as the person's choice.
- **A-4** Choosing the larger model on a computer it does not suit is allowed, with a one-line warning, not refused.

## Amendment audit, 2026-02-02 — The Copilot CLI is the person's own install (approved)

> **Scope:** amended — `components/SetupAssistant.md` (SET-CPX-1 to SET-CPX-6), `components/CopilotLocalAdapter.md` (CPA-CPX-1 to CPA-CPX-5), `components/OrdinDesktop.md` (DSK-CPX-1 to DSK-CPX-5), `components/OrdinServer.md` (SRV-CPX-1), `components/ScreensModule.md` (SM-CPX-1), `phase-1-analysis.md` (C-112), `phase-2-architecture.md` (diagram node and external-programs line), `cross-cutting/LicenceCheck.md` (*Internal Logic* 6), `phase-5-playbook.md` (§7.5). Source: HLD ADR-123, revision 0.73.0.

| # | Item | Result |
|---|---|---|
| 1 | Complete data models | Pass — `CopilotCliSource`, `CopilotCli { path, version }`; `CopilotAdapterConfig` without `cli_path`, `cli_version`; `DesktopPaths` without `copilot_cli` |
| 2 | Every action has trigger, inputs, outputs, side effects, errors | Pass — `find_copilot_cli`, the probe's `locate`, `CopilotCliSource::current`, `start` step 3, the probe calls |
| 3 | Error table per changed component | Pass — SetupAssistant (3 rows), CopilotLocalAdapter (3 rows), OrdinDesktop (row narrowed to `ordin-hook`) |
| 4 | Codes registered | Pass — none added: `SETUP_HARNESS_MISSING`, `SETUP_HARNESS_UNTESTED`, `SETUP_HARNESS_CHECK_FAILED`, `CPA_SERVER_START_FAILED`, `CPA_PROBE_FAILED`, `CPA_HARNESS_UNTESTED`, `DSK_SIDECAR_MISSING` exist |
| 5 | Gherkin per behaviour | Pass — SetupAssistant 7, CopilotLocalAdapter 4 (plus the amended background), OrdinDesktop 2 plus the rewritten sidecar scenario, ScreensModule 2 |
| 6 | No unverified identifier | Pass — every type and code above is visible in the amended specs or the existing ones (`HarnessLocation { path, version }` SetupAssistant.md `:335`; `not_found` OrdinDesktop.md `:3119`; `find_claude_code` `crates/ordin-setup/src/process.rs:225`). The install folders are bound to C-112, sourced from GitHub's install documentation |
| 7 | No banned phrase | Pass |
| 8 | Security for every entry point | Pass — no new entry point; `COPILOT_GITHUB_TOKEN`, `GH_TOKEN`, `GITHUB_TOKEN` stay out of the CLI's environment (2D-1c); ordin reads no Copilot credential (ADR-044) |
| 9 | Long work never holds a tool call | Pass — `copilot --version` runs with a 10 s limit, as Claude Code's |
| 10 | Build switch | Pass — the probe and `CopilotCliSource` exist only with `copilot`; a build without it is unchanged (DSK-UP-5) |
| 11 | Playbook | Pass — §7.5 amended; Step 47's gate is unchanged (the adapter is tested against its doubles) |
| 12 | HLD consistency | Pass — ADR-123 amends ADR-001; 02, 05, 08 and 10 amended in the same review; revision 0.73.0 |
| 13 | Spec anchors | Not run — `make doc-ref-check` runs on the server once the draft is approved and committed |

### Assumptions chosen here (the user may change any)

- **A-1** The CLI is asked for at every session start (`CopilotCliSource`), so installing Copilot needs no restart; Claude Code keeps its path fixed at start (OrdinDesktop.md OQ-REC-4 (b)), unchanged here.
- **A-2** A missing CLI at session start reuses `CPA_SERVER_START_FAILED`; no new code.
- **A-3** No install button for Copilot, matching what Claude Code had before SM-FS-9 (ADR-123).
- **A-4** The personal server keeps the operator's install at the profile's pinned path (SRV-CPX-1).

### Open question — resolved

- **OQ-CPX-1** *Resolved 2026-02-02 by the user ("allow Copilot without a company profile"), option (b):* with no company profile, every harness with a registered probe is checked, Claude Code first (SetupAssistant.md SET-CPX-6).

### Verdict

Passed. Approved by the user 2026-02-02 ("approve, and allow Copilot without a company profile"), with the HLD changes of revision 0.73.0.

## Amendment audit, 2026-02-04 — Copilot receives ordin's own tools as declared tools (approved)

> **Scope:** amended — `components/CopilotLocalAdapter.md` (CPA-HT-1 to CPA-HT-7), `components/McpFront.md` (SA-MCP-HT-1 to SA-MCP-HT-4). `components/OrdinDesktop.md` is unchanged: the adapter already receives the `McpFront` it needs (CPA-CPX-2), and nothing new is wired. Source: HLD ADR-124, revision 0.74.0.

| # | Item | Result |
|---|---|---|
| 1 | Complete data models | Pass — `HostTool`, `HostToolAnswer`, `HostToolHandler`, `SessionOptions` fields; `ToolDispatch::harness_tools`, `dispatch_harness` |
| 2 | Every action has trigger, inputs, outputs, side effects, errors | Pass — declaration at `start` and `resume`, answering a call, cancel |
| 3 | Error table per changed component | Pass — no new rows: every outcome maps to existing `MCP_` and `CPA_` codes (CPA-HT-7, SA-MCP-HT-4) |
| 4 | Codes registered | Pass — none added |
| 5 | Gherkin per behaviour | Pass — CopilotLocalAdapter 5, McpFront 3 |
| 6 | No unverified identifier | Pass — `ToolDispatch`, `ToolSpec`, `ToolCallResult`, `CallVia` (`crates/ordin-mcp-front/src/provider.rs:35-56`, `:202`; `crates/ordin-mcp-front/src/types.rs:172`); the CLI wire names `tools`, `external_tool.requested`, `session.tools.handlePendingToolCall`, `textResultForLlm`, `resultType` were read from the published `github-copilot-sdk` 1.0.35 crate (its session and types modules) and confirmed against CLI 1.0.115 by `crates/ordin-copilot-adapter/tests/harness.rs` `host_probe_a_tool_ordin_declares_reaches_ordin` |
| 7 | No banned phrase | Pass |
| 8 | Security for every entry point | Pass — the new entry is the CLI connection ordin already owns; every call is decided by the Rules Engine in the pipeline (ADR-037 enforcement at the server kept); arguments and outputs are never logged (step 21) |
| 9 | Long work never holds a tool call | Pass — the pipeline's `call_timeout` and cancel apply unchanged |
| 10 | Build switch | Pass — behind `copilot`, as the adapter |
| 11 | Playbook | Pass — no new step; plan 08 gains a build phase before Phase 11 |
| 12 | HLD consistency | Pass — ADR-124 amends ADR-037 for Copilot; 02, 08, 10 amended; revision 0.74.0 |
| 13 | Spec anchors | Not run — `make doc-ref-check` runs on the server once approved and committed |

### Assumptions chosen here (the user may change any)

- **A-1** Host tool names are `mcp__<server>__<tool>`, the name the Rules Engine and the Hook Relay already match, so one rule covers both harnesses (the user's decision of 2026-02-04). A name over 64 characters is skipped and logged. The 64-character limit is the common model-API function-name limit, assumed for the CLI.
- **A-2** Tools added mid-session reach the next session. Withdrawn ones are refused by the pipeline (the user's decision of 2026-02-04). Whether the CLI can replace declared tools during a session is unverified.
- **A-3** Progress reaches the journal and screens only (the user's decision of 2026-02-04).
- **A-4** If the CLI asks permission for a declared tool, the existing classification as `OrdinMcpFront` answers it (the user's decision of 2026-02-04). The proof run records whether it asks.

### Verdict

Passed. Approved by the user 2026-02-04 ("proceed with recommendations"), with the HLD changes of revision 0.74.0.


## Amendment audit, 2026-02-04 — The assistant chosen at first start (approved)

> **Scope:** amended — `components/SetupAssistant.md` (SET-CHO-1 to SET-CHO-7), `components/OrdinDesktop.md` (DSK-CHO-1 to DSK-CHO-4; DSK-AGM-1 *Harness* sentence replaced), `components/ServiceApi.md` (SVC-CHO-1), `components/ScreensModule.md` (SM-FS-10 to SM-FS-12). Source: HLD ADR-125, UX-A88, revision 0.75.0. Licence detection (an assistant signed in without a licence) is out of this audit by the user's decision of 2026-02-04 and follow as a separate amendment.

| # | Item | Result |
|---|---|---|
| 1 | Complete data models | Pass — `HarnessChoice`, `ChoiceError`, `CheckKind::HarnessChoice`, `ChooseHarness`, `ChooseHarnessResult`, `QuitReason::HarnessChosen`; no attachment state added (offered = `ready` or `needs_sign_in`) |
| 2 | Every action has trigger, inputs, outputs, side effects, errors | Pass — the question (SET-CHO-3), `choose_harness` (SET-CHO-4), `setup.choose_harness` and the restart (DSK-CHO-2), the screen (SM-FS-10, SM-FS-11) |
| 3 | Error table per changed component | Pass — three rows in SetupAssistant and OrdinDesktop; Screens draw them (SM-FS-11) |
| 4 | Codes registered | Pass — `SETUP_NO_CHOICE_PENDING`, `SETUP_HARNESS_NOT_OFFERED`, `SETUP_CHOICE_NOT_SAVED`, each with its message id in SM-FS-12 |
| 5 | Gherkin per behaviour | Pass — SetupAssistant 10, OrdinDesktop 6, ServiceApi 2, ScreensModule 5; each behaviour of ADR-125 has a scenario |
| 6 | No unverified identifier | Pass — existing names read this session: `listed_harnesses`, `ready_harness`, `guided_harness` (`crates/ordin-setup/src/assistant.rs:416`, `:498`; `checks.rs:497`), `CheckKind`, `CheckTrigger`, `ProgressStep` (`crates/ordin-setup/src/types.rs:60`, `:261`, `:369`), `HarnessAttachmentState` (`crates/ordin-types/src/domain/identity.rs:117`), `in_this_version`, `harness_to_use` (`apps/desktop/src/agent_settings.rs:139`, `:146`), `QuitReason`, `AfterQuit` (`apps/desktop/src/core.rs:29`, `:54`), `PERSON_ONLY_COMMANDS` (ServiceApi SVC-MIN-2), the catalogue count 471 (ServiceApi SVC-MIN-5). New names are marked as introduced by these amendments |
| 7 | No banned phrase | Pass |
| 8 | Security for every entry point | Pass — `setup.choose_harness` is `Local` and person-only, its input is a closed enum with `deny_unknown_fields`, and it writes only the person's own preference |
| 9 | Backward compatibility | Pass — a company profile, one assistant found, or an existing choice gives the earlier behaviour (SET-CHO-2, SET-CHO-3, SET-CHO-5); `preferences.json` keeps `format` 1 |
| 10 | Build switch | Pass — a build without `copilot` registers no Copilot probe, so the question is never asked, and a stored Copilot choice reads `not_in_this_version` (DSK-CHO-1) |
| 11 | UX (UX-A88) | Pass — one main action whose words say what happens (11 §3, §4); no preselection; the layout stays inside the first-start frame (SM-FS-2); no icon-only button, so UX-A14 is not engaged |
| 12 | Playbook | Pass — no new component; plan 08 gains the build phases through `/breakdown` |
| 13 | HLD consistency | Pass — ADR-125, 03 *First start* note, 11 §5.1 UX-A88, changelog line; revision 0.75.0; every amendment carries `derivedFromHld: 0.75.0` |
| 14 | Spec anchors | Not run — `make doc-ref-check` runs on the server once the amendments are approved and committed |

### Assumptions chosen here (the user may change any)

- **A-1** An installed but signed-out assistant is offered and marked "You'll sign in next" (the user's decision of 2026-02-04).
- **A-2** An assistant reporting no access is not offered (SA-CHO-02).
- **A-3** The restart follows only a first-start answer that changes the assistant in use; Settings keeps "next start".
- **A-4** The question's words (SM-FS-12) are drafts for the user's approval.

### Verdict

Passed. Approved by the user 2026-02-04 ("approve as written"), with the HLD changes of revision 0.75.0.

## Re-run 2026-02-24 — Self improvement (ADR-127)

Scope: SelfImprovement.md (new); amendments PKG-SI-1 to PKG-SI-3, PRJ-SI-1, OH-SI-1, OH-SI-2, SVC-SI-1, SM-SI-1; inventory row; playbook §7.16.

| Item | Result |
|---|---|
| Every component has purpose, interface, logic, data model, error table, Gherkin | Pass (14 error rows, 11 scenarios) |
| Every error-table row has a scenario or a stated outcome | Pass |
| Gaps empty in every changed spec | Pass |
| No banned phrases | Pass |
| No RFC citations in specs; no private vendors named | Pass |
| derivedFromHld matches the HLD revision (0.77.0) | Pass |
| Every new component is in the inventory and the Playbook | Pass |
| HLD changelog line present for revision 0.77.0 | Pass |
| `scripts/check-doc-refs.sh` | Pass (0 dangling) |

Verdict: **passed**.

## Re-run 2026-02-26 — Autonomous decisions (ADR-128)

Scope: amendments RA-TELL-1 to RA-TELL-5, CLA-TELL-1 to CLA-TELL-5, CPA-TELL-1 to CPA-TELL-5, SUP-TELL-1 to SUP-TELL-4, WS-PR-1 to WS-PR-7, CO-AU-1 to CO-AU-14, OH-AU-1 to OH-AU-9, SVC-AU-1 to SVC-AU-6, DSK-AU-1 to DSK-AU-4, SM-AU-1 to SM-AU-10; phase-2c W-AU-1 to W-AU-4; phase-1 SA-AU-01 to SA-AU-08, C-114, C-115, three glossary terms; phase-2 note; playbook §7.17.

| Item | Result |
|---|---|
| Every amendment has its rules, data, error table and Gherkin | Pass (10 amendments; 46 error rows; 52 scenarios) |
| Every error-table row has a scenario or a stated outcome | Pass |
| Every identifier cited as existing was read in this session (evidence lines in each amendment) | Pass |
| Gaps empty in every changed spec | Pass |
| No banned phrases | Pass |
| No RFC citations in specs; no private vendors named | Pass |
| RFC acceptance criteria 1–17 each traced: 1 DSK-AU-1; 2 SM-AU-2; 3 SM-AU-3; 4 WS-PR-3/4; 5 WS-PR-4/5, SM-AU-3; 6 CO-AU-1; 7 CO-AU-5 step 4; 8 CO-AU-5 step 1; 9 CO-AU-5 steps 3, 6; 10 CO-AU-3; 11 OH-AU-4, OH-AU-8, SM-AU-7; 12 CO-AU-7, SM-AU-5; 13 CO-AU-9/10, SM-AU-6 (changed: told, else redone — user decision 2026-02-26); 14 CO-AU-8; 15 CO-AU-1, OH-AU-9; 16 OH-AU-3, CO-AU-5; 17 SM-AU-10 | Pass |
| Safety design unchanged: approvals, the Rules Engine's *ask*, actions that leave the company, `ask_person`, guardrails | Pass (CO-AU-1, RA-TELL-4, OH-AU-9) |
| Migration additive and forward-only, existing steps untouched | Pass (WS-PR-2) |
| derivedFromHld matches the HLD revision (0.78.0) | Pass |
| HLD changelog line present for revision 0.78.0 | Pass |
| UX check: §4 menus and one main action; UX-A14 | Pass (SM-AU-2, SM-AU-3) |
| Spikes are their own plan phases ahead of the steps they gate | Pass (PB-AU-1) |
| `scripts/check-doc-refs.sh` | Not run — runs on the server once approved |

### Verdict

**Passed.** Approved by the user 2026-02-26 ("approve all, go with your recommendations"), with the HLD changes of revision 0.78.0. SA-AU-04 confirmed: principles that point to different options ask the person.

## Re-run 2026-02-28 — First-class folders under Documents and Knowledge

Scope: amendments FS-FO-1 to FS-FO-9, SVC-FO-1 to SVC-FO-7, KS-FO-1 to KS-FO-6, SM-FO-1 to SM-FO-13, DSK-FO-1, EH-FO-1; phase-2c W-FO-1 to W-FO-4.

| Item | Result |
|---|---|
| Every amendment has its rules, data, error table and Gherkin | Pass (5 component amendments; 30 error rows; 40 scenarios) |
| Every error-table row has a scenario or a stated outcome | Pass |
| Every new client-visible code is in the registry with its retryability (enumerated from the amendments: `FILE_NAME_INVALID`, `FILE_FOLDER_PLACE_REFUSED`, `FILE_FOLDER_TOO_DEEP`, `FILE_FOLDER_TOO_LARGE`, `FILE_FOLDER_KEPT`, `KNOW_FOLDER_INVALID`; reused: `FILE_MOVE_NAME_TAKEN`, `FILE_MOVE_IN_USE`, `FILE_BIN_UNAVAILABLE`, `FILE_RESTORE_TARGET_EXISTS`, `FILE_VERSION_COPY_MISSING`, `FILE_WRITE_FAILED`, `FILE_PLACE_NOT_FOUND`, `KNOW_FILE_UNAVAILABLE`, `DSK_PICKER_UNAVAILABLE`, each read in `crates/ordin-files/src/error.rs` or ErrorHandling.md) | Pass (EH-FO-1) |
| Every cross-component interaction documented on both sides | Pass (each amendment names its counterparts; FS↔SVC↔SM, KS↔SVC↔SM, DSK↔SM) |
| Every identifier cited as existing was read in this session (evidence lines in each amendment) | Pass |
| Gaps empty in every changed spec | Pass |
| No banned phrases | Pass (one "manages" replaced) |
| No RFC citations in specs; no private vendors named | Pass |
| Security for every entry point | Pass (FS-FO-3 path confinement, SVC-FO-4 workspace check, person-only commands; logs carry counts only) |
| Performance targets for latency-sensitive paths | Pass (FS-FO perf line, SVC-FO-7 coalescing, SM-FO perf line) |
| Schema | Pass (no schema change) |
| Shared types defined once in 2C | Pass (W-FO-1 to W-FO-4) |
| Assumptions recorded | Pass (SA-FO-01) |
| derivedFromHld matches the HLD revision (0.78.1) | Pass |
| HLD changelog line present for revision 0.78.1 | Pass |
| UX check: §4 menus and one main action; UX-A14 | Pass (SM-FO header; every dialog one main action) |
| Request acceptance criteria 1–18 each traced: 1 FS-FO-5, SM-FO-3; 2 FS-FO-5; 3 FS-FO-2, FS-FO-3; 4 FS-FO-6, SM-FO-4; 5 FS-FO-6 (FS-MV-4); 6 FS-FO-7/8, SM-FO-5 (**narrowed**: the file count is shown after binning, in the Undo line, not in the question, since no command counts a folder's files before binning); 7 FS-FO-1, SVC-FO-4, SM-FO-1; 8 SM-MV-4 and FS-MV-2 (existing); 9 SM-MV-2 (existing), SM-FO-10; 10 SM-FO-2; 11 SM-FO-6, SM-FO-7, DSK-FO-1; 12 KS-FO-1, SM-FO-9; 13 SA-KLINK-06 (existing) with KS-FO-1; 14 KS-FO-5, KS-FO-6; 15 SM-FO-12; 16 FS-FO-9, SVC-FO-7, SM-FO-11; 17 SVC-FO-7, SM-FO-11 performance; 18 SM-FO-13 and each error table | Pass |
| `scripts/check-doc-refs.sh` | Pass for these amendments (1 dangling reference, pre-existing in CopilotLocalAdapter.md, a path of the Copilot SDK's own repository, no longer written as a local path (2026-02-28, plan 26)) |

### Verdict

**Passed.** Approved by the user 2026-02-28 ("approve all, go with your recommendations"), with the HLD changes of revision 0.78.1. SA-FO-01 confirmed (5 000 files).

## Re-run 2026-02-28 — A code repository from GitHub

Scope: amendments PRJ-CL-1 to PRJ-CL-9, SVC-CL-1 to SVC-CL-7, SM-CL-1 to SM-CL-9, EH-CL-1; phase-2c W-CL-1 to W-CL-3. The Workspace Service is unchanged: a downloaded copy is linked as an ordinary `git_repository_folder`.

| Item | Result |
|---|---|
| Every amendment has its rules, data, error table and Gherkin | Pass (3 component amendments; 23 error rows; 35 scenarios) |
| Every error-table row has a scenario or a stated outcome | Pass |
| Every new client-visible code is in the registry with its retryability (12 new `PROJ_CLONE_*` codes; reused `PROJ_SIGN_IN_NEEDED`, `PROJ_REMOTE_UNREACHABLE`, `PROJ_RATE_LIMITED`, `PROJ_GIT_FAILED`, `WS_LINK_NOT_FOUND`, each read in ProjectService.md or WorkspaceService.md) | Pass (EH-CL-1) |
| Every cross-component interaction documented on both sides | Pass (PRJ↔SVC↔SM; SVC reads WS `list` and `source_links`) |
| Every identifier cited as existing was read in this session (evidence lines in each amendment) | Pass |
| Gaps empty in every changed spec | Pass |
| No banned phrases | Pass |
| No RFC citations in specs; no private vendors named | Pass |
| Security for every entry point | Pass (token only in the credentials callback, HTTPS `origin`, no names in logs, person-only local commands, delete only of recorded copies, to the bin) |
| Performance targets for latency-sensitive paths | Pass (PRJ-CL perf line, SM-CL-9) |
| Schema | Pass (Project Service step 4 adds `downloaded_repositories`; additive, not destructive; forward-only with the SQLite backup) |
| Shared types defined once in 2C | Pass (W-CL-1 to W-CL-3) |
| Assumptions recorded | Pass (SA-CL-01 to SA-CL-05, SA-SVC-CL-01, SA-SM-CL-01) |
| derivedFromHld matches the HLD revision (0.79.0) | Pass
| HLD changelog line present for revision 0.79.0 | Pass
| UX check: §4 menus and one main action; UX-A14 | Pass (each step of *From GitHub* has one primary button) |
| Request acceptance criteria traced: entry shown locally only SM-CL-1; branches and address forms PRJ-CL-4, SM-CL-2/3; branch checked out and linked PRJ-CL-5, SM-CL-5; opens with the branch (existing `open_project`); sign-in PRJ-CL-4, SM-CL-6; distinct errors PRJ-CL error table; no partial folder PRJ-CL-5; no duplicate PRJ-CL-5 step 3 and SA-CL-03; token never stored PRJ-CL security line; default folder and override PRJ-CL-2, SM-CL-3; keep-or-delete PRJ-CL-8/9, SVC-CL-5, SM-CL-7; `make check` is the build gate | Pass |

### Verdict

**Passed.** Approved by the user 2026-02-28 ("approve all, go with your recommendations"), with the HLD changes of revision 0.79.0 (ADR-129). Assumptions SA-CL-01 to SA-CL-05, SA-SVC-CL-01 and SA-SM-CL-01 accepted as recommended.

## Re-run 2026-02-28 — Workflows as the prototype draws them

Scope: amendment SM-WF-1 to SM-WF-14 of ScreensModule.md; SM-NS-5 item 4 and G-CU-4 amended; playbook §7.18 (PB-WF-1, PB-WF-2). No other component changes: every command used (`workflows.list`, `get`, `check`, `save`, `run`, `import`, `list_in_repositories`, `add_from_repository`, `share`, `send_back`, `use_newer`, `keep_as_own`) is served, read in `crates/ordin-host/src/workflows.rs` and `commands.gen.ts`.

| Item | Result |
|---|---|
| The amendment has its rules, data, error table and Gherkin | Pass (14 rules; 6 error rows; 20 scenarios) |
| Every error-table row has a scenario or a stated outcome | Pass |
| Every identifier cited as existing was read in this session (the amendment's evidence line) | Pass (word keys checked against `screens-fixed.ftl`; 76 new keys, none colliding) |
| Identifiers chosen here are marked as such | Pass (the screen `workflows-found:<workspace id>`, the colour tokens `--wf-*`, the new word keys) |
| No invented command or field | Pass (the newer outline is not drawn, SA-SM-WF-02, because no command returns it) |
| Gaps empty in the changed spec | Pass (G-CU-4 keeps only the lifecycle half, outside this change) |
| No banned phrases | Pass |
| No RFC citations in specs; no private vendors named | Pass |
| Security for every entry point | Pass (file read in the WebView, no path to the core; every send to a repository through an approval card) |
| Performance targets | Pass (SM-WF-14: diagram within 100 ms for 50 steps; no list read while folded away) |
| Schema | Pass (none) |
| Assumptions recorded | Pass (SA-SM-WF-01 to SA-SM-WF-05) |
| derivedFromHld matches the HLD revision (0.79.1) | Pass |
| HLD changelog line present for revision 0.79.1 | Pass |
| UX check: §4 menus and one main action; UX-A14 | Pass (**Run…** is a workflow row's main action; the group row unfolds like Knowledge) |
| Request acceptance criteria traced: rows and count SM-WF-1/2; keyboard SM-WF-1; opens screen SM-WF-2; row menu SM-WF-3; group menu SM-WF-4; tree keeps up SM-WF-2; diagram SM-WF-8/9; seven shapes and contrast SM-WF-9; blocks round-trip SM-WF-6 and scenario; Add… and block problems SM-WF-7; shared bands SM-WF-10; Share… SM-WF-10.3/11; linked repositories SM-WF-12; spec gap closed (G-CU-4); gate PB-WF-2 | Pass, with one narrowing: **See what changed** is not drawn (SA-SM-WF-02) |

### Verdict

**Passed.** Approved by the user 2026-02-28 ("approve all, go with your recommendations"), with the HLD changelog line of revision 0.79.1. Assumptions SA-SM-WF-01 to SA-SM-WF-05 accepted as recommended.


## Audit 2026-02-28 — Documents as one filing tree (WS-LF, SVC-LF, SM-LF, W-LF)

Scope: WorkspaceService.md WS-LF-1 to WS-LF-9, ServiceApi.md SVC-LF-1 to SVC-LF-6, ScreensModule.md SM-LF-1 to SM-LF-10 (replacing SM-OF-1), phase 2C W-LF-1 to W-LF-3; HLD revision 0.80.0 (04 *Source link*, changelog).

| Item | Result |
|---|---|
| Every identifier traced to the repo or an Approved spec | Pass (`source_links` columns and migration steps 1 to 4 read in `sqlite_v3.sql` and `lib.rs`; `own_folder_place_id`; `list_folder`; FS-FO-7 to FS-FO-9; `move-to`, `move-verb`, `tree-own-folder`, `tree-documents` read in `screens.ftl`) |
| Error table for every new path | Pass (`WS_LINK_FOLDER_NOT_FOUND` added; existing codes reused) |
| Gherkin per requirement | Pass |
| Schema change additive with rollback stated | Pass (two added columns, default `''` and null; WS-LF-9) |
| No banned phrases | Pass |
| No RFC citations in specs; no private vendors named | Pass |
| Security for every entry point | Pass (`workspaces.file_link` person-only, scope local; no path or name in logs) |
| Performance targets | Pass (refile within 50 ms) |
| Assumptions recorded | Pass (SA-SM-LF-01) |
| Open Questions | One, non-blocking (OQ-WS-LF-1, team workspaces) |
| derivedFromHld matches the HLD revision (0.80.0) | Pass |
| HLD changelog line present for revision 0.80.0 | Pass |
| UX check: §4 menus and one main action; UX-A14 | Pass (Move to… in the link menu, dragging second; Add link… in the folder menu) |
| Request acceptance criteria traced: migration WS-LF-9; filing and refusal WS-LF-2/3; rename WS-LF-4; bin and restore WS-LF-6/7, SVC-LF-5/6; removed outside WS-LF-5; catalogue and compatibility SVC-LF-1 to 3; tree drawing SM-LF-1/2; drag and Move to… SM-LF-4/5; bin question SM-LF-7; add from a folder SM-LF-6; knowledge out SM-LF-8; `make ui-contract-check` covers SM-LF requests (plan exit criterion) | Pass |

### Verdict

**Passed.** Approved by the user 2026-02-28 ("approved, run /breakdown"): WS-LF, SVC-LF, SM-LF and W-LF promoted with HLD revision 0.80.0.

## Audit 2026-02-28 — The Documents tree as groups (WS-GR, FS-GR, SVC-GR, SM-GR, W-GR, EH-GR)

Scope: WorkspaceService.md WS-GR-1 to WS-GR-13, FileService.md FS-GR-1 to FS-GR-3, ServiceApi.md SVC-GR-1 to SVC-GR-7, ScreensModule.md SM-GR-1 to SM-GR-8, phase 2C W-GR-1 to W-GR-4, ErrorHandling.md EH-GR-1; HLD revision 0.81.0 (ADR-130, 04 *Group*, glossary *Group*, changelog).

| Check | Result |
|---|---|
| Every HLD rule of ADR-130 has an assertion | Pass (1 WS-GR-1/3, 2 WS-GR-2/5/9, 3 WS-GR-6/7/8 and SVC-GR-6, 4 WS-GR-10, 5 WS-GR-11 and FS-GR-3) |
| Every new command has input, result, scope, effect | Pass (SVC-GR-1 to SVC-GR-5) |
| Every error path has a code and a test scenario | Pass (WS_GROUP_EXISTS, WS_GROUP_NOT_FOUND, FILE_FOLDER_NOT_EMPTY) |
| Schema change additive with rollback stated | Pass (one new table; WS-GR-12) |
| Identifiers cited exist or are introduced here | Pass (`create_folder`, `rename_entry`, `move_folder_to_bin`, `restore_folder_from_bin`, `list_folder`, `check_name`, `filed_in` read in code; new ones declared in Public Interface) |
| Banned phrases | Pass |
| Assumptions recorded | Pass (SA-WS-GR-01, SA-WS-GR-02) |
| Open Questions | None |
| Gaps | None |

**Passed.** Approved by the user 2026-02-28 ("approved, run /breakdown"): WS-GR, FS-GR, SVC-GR, SM-GR, W-GR and EH-GR promoted with HLD revision 0.81.0.

## Audit 2026-12-11 — Ordin drives agents for the person (CO-DR, OH-DR, UP-OR, WS-DR, DSK-DR, PI-DIR)

Scope: CrewOrchestrator.md CO-DR-1 to CO-DR-9, OrdinHost.md OH-DR-1 to OH-DR-12, UsagePlanner.md UP-OR-1 to UP-OR-5, WorkspaceService.md WS-DR-1 to WS-DR-2, OrdinDesktop.md DSK-DR-1, PackageInspector.md PI-DIR-1 to PI-DIR-2, Playbook §7.19; HLD revision 0.98.0 (ADR-140, G52, changelog). Source: RFC 30.

| Check | Result |
|---|---|
| Every rule of ADR-140 has an assertion | Pass (1 WS-DR-1, DSK-DR-1, OH-DR-1; 2 OH-DR-2/3, CO-DR-1; 3 CO-DR-2/3; 4 CO-DR-3 step 5; 5 OH-DR-6; 6 CO-DR-5, OH-DR-6.1; 7 CO-DR-4, OH-DR-6; 8 OH-DR-8/10, CO-DR-7; 9 OH-DR-10/11, existing `save_workflow` and **Start**; 10 OH-DR-10/11; 11 UP-OR-1 to 3, OH-DR-9; 12 PI-DIR-1/2) |
| RFC 30 acceptance criteria traced | Pass (1–3 OH-DR-11 evals; 4 PI-DIR + eval; 5 eval and OH-DR-8; 6 OH-DR-8 + eval; 7–9 CO-DR and OH-DR-6 scenarios; 10 CO-DR-5; 11 CO-DR-4 via `journal.list_entries`; 12 eval; 13 UP-OR + OH-DR-9; 14 PB-DR-3) |
| Every error path has a code and a test scenario | Pass (USAGE_ORDIN_LEVEL_NOT_ALLOWED, USAGE_ORDIN_MODEL_UNKNOWN, OH_INPUT_INVALID at /brief, OH_SESSION_START_FAILED, the new asked-person reasons) |
| Schema change | None (ADR-128's unbuilt tables only change their default reading, WS-DR-1) |
| Safety exclusions kept | Pass (CO-DR-1, OH-DR-7: approvals, Rules Engine, actions leaving the company, *Ask me*, guardrails) |
| Identifiers cited exist or are introduced here | Pass (read in code: `choose`, `model_for`, `table_level`, `start_ordin_run`, `following`, `directory_text`, `first_sentence`, `UseCase`, `FIXED_INSTRUCTIONS_VERSION`; new names listed in OH-DR-G2 and declared in each Public Interface) |
| Document paths resolve | Pass (`make doc-ref-check` script: 0 dangling; `decision_guidelines.yaml` allowlisted ahead of the build) |
| Banned phrases | Pass (two found and reworded) |
| Locales | Pass (OH-DR-5, OH-DR-9 name catalogue keys for all four locales) |
| UX check: §4 menus and one main action; UX-A14 | Pass (no new screen, menu or button; one message block per single-task choice; the plan keeps one **Start**) |
| derivedFromHld matches the HLD revision (0.98.0) | Pass |
| HLD changelog line present for revision 0.98.0 | Pass |
| Gaps | One, **UP-OR-G1** (Ordin's level, RFC 30 question 1, left open by the user): blocks the UP-OR and OH-DR-9 Playbook steps only |

### Verdict

**Passed.** Approved by the user 2026-12-11 ("approve, most capable, run /breakdown"). UP-OR-G1 closed: Ordin's level is most capable.

## Audit 2026-12-12 — A team workspace stays in step by itself (TW-SY, PSH-SY, WS-SY, SVC-TW-SY, W-SY, SM-TW-SY, VD-SY, DSK-TW-SY, HS-TW-SY, OH-TW-SY, EH-SY)

Scope: TeamKnowledgeService.md TW-SY-1 to TW-SY-14 (SA-TEAM-SY-01 to SA-TEAM-SY-08), PushService.md PSH-SY-1 to PSH-SY-4, WorkspaceService.md WS-SY-1 to WS-SY-7, ServiceApi.md SVC-TW-SY-1 to SVC-TW-SY-4, 2C wire W-SY-1 and W-SY-2, ScreensModule.md SM-TW-SY-1 to SM-TW-SY-8, VisualDesign.md VD-SY-1, OrdinDesktop.md DSK-TW-SY-1 to DSK-TW-SY-3, HomeAndSearch.md HS-TW-SY-1, OrdinHost.md OH-TW-SY-1, ErrorHandling.md EH-SY-1, Playbook §7.20; HLD revision 0.99.0 (ADR-141).

| Check | Result |
|---|---|
| Every rule of ADR-141 has an assertion | Pass, except item 1 *Agents* (1 workflows TW-SY-1/2, documents TW-SY-9, WS-SY; places and repositories unchanged; agents → G-SY-1. 2 TW-SY-6, TW-SY-7, PSH-SY-4. 3 TW-SY-3, TW-SY-13, DSK-TW-SY-2. 4 TW-SY-5, PSH-SY-1 to 3, TW-SY-10, SM-TW-SY-3. 5 SM-TW-SY-1, SM-TW-SY-2, VD-SY-1. 6 TW-SY-12, HS-TW-SY-1) |
| Every entity has a complete data model with types and constraints | Pass (TK step 5, Push step 4, Workspace step 8; `TeamDocumentsFolderFile`, `TeamSyncStatus`, `TeamFolderOffer`, `LocalFolderSurvey`, `TeamDocumentFile`) |
| Every action has inputs, outputs, numbered steps and errors | Pass |
| No banned phrases | Pass (one noun use of "process" reworded) |
| ≥3 Gherkin scenarios (happy, edge, error) per touched component | Pass (TK 12, Push 5, Workspace 4, Service API 4, Screens 6, Desktop 3, Home and Search 2 plus HS-TW's, Ordin Host 3) |
| Error table with ≥2 rows per touched component | Pass (Home and Search, Ordin Host, VisualDesign add no code: their failures are their callers' rows) |
| Every new client-visible code is in the registry with its retryability | Pass (enumerated from the amendments: `TEAM_WS_SYNC_PAUSED`, `TEAM_WS_FOLDER_TOO_LARGE`, `TEAM_WS_DOCUMENT_TOO_LARGE`, `TEAM_WS_WORKFLOW_NOT_TAKEN`, `PUSH_REVIEW_REQUIRED`, `WS_FOLDER_TOO_LARGE`, `WS_DOCUMENTS_FOLDER_NOT_FOUND`, all in EH-SY-1; no code is emitted by source yet) |
| Every cross-component interaction documented on both sides | Pass (TK↔Push TW-SY-5/PSH-SY-1 to 3; TK↔Workspace TW-SY-9/WS-SY; TK↔Ordin Host through the program DSK-TW-SY-1/OH-TW-SY-1; TK↔Home and Search TK *Called by*/HS-TW-SY-1; Screens↔Service API SM-TW-SY/SVC-TW-SY) |
| Build order is a DAG | Pass (§7.20 PB-SY-2: registry and wire → Push → Workspace → Team Knowledge → Service API → Home and Search → program → screens) |
| Configuration values listed with value and owner | Pass (TK *Configuration (additions)*; no environment variable) |
| Each spec self-contained | Pass (types copied into each consuming spec's section) |
| Assumptions register complete; open questions blocking only where they block | Pass (SA-TEAM-SY-01 to 08; OQ-SY-1 blocks G-SY-1 only; OQ-SY-2, OQ-SY-3 non-blocking with recommendations) |
| Security for every entry point | Pass (three new commands person-only, SVC-TW-SY-3; all five local only; standing approval checked by the Push Service before each send, PSH-SY-1) |
| Performance stated | Pass (300 s cycle, 120 s batching, 10 s quit bound, 5,000 files per get) |
| Locale | Pass (en-GB; strings named for the four catalogues) |
| Destructive schema changes surface rollback | Pass (all three steps additive; new file kinds get their own table instead of rebuilding `team_workspace_files`' `CHECK`) |
| `derivedFromHld` present and equal to 0.99.0 | Pass for every touched component header and amendment; the cross-cutting headers keep 0.92.0 with 0.99.0 in the amendment line, as earlier amendments did |
| No ADR-shaped paragraph in a spec | Pass |
| Glossary terms in the HLD glossary | **Fail** — "standing approval" and "team documents folder" are used by the specs and absent from the HLD glossary (HLD-impact finding H-SY-1) |
| HLD changelog line for revision 0.99.0 | Pass (`99-changelog.md`) |
| Identifiers cited exist or are introduced here | Pass (read this session: the OrdinHost `workflows.*` rows and steps 20, 24–26, `WorkflowSummary`; FileService `list_folder`, `read_file`, `store_fetched`, `rename_place`, `remove_place`, `move_to_bin`, `current_version`, `FileVersionOrigin`; Push §I, `ApprovalRecord.proposal`; `gitops.rs` `push_refspec`, `classify_message`; `EventKind` wire names; `ICON_NAMES`; the four catalogue folders. New names declared in each Public Interface) |
| Document paths resolve | Pass (`make doc-ref-check`: 5334 anchors, 1316 paths, 0 dangling) |
| UX check: §4 menus and one main action; UX-A14 | Pass (Pause/Resume in the ⋯ menus; one icon main action; the folder offer has two words actions on one line) |
| Gaps | One, **G-SY-1** (agent definitions in the team folder): blocks Playbook §7.20 step 9 only |

### Verdict

**Fail on two items, not promotable yet:** the glossary item (H-SY-1, an HLD edit for the user to approve) and G-SY-1 (OQ-SY-1, a user decision). Everything else passes; Playbook §7.20 steps 1 to 8 do not depend on either.

## Re-run 2026-12-12 — A team workspace stays in step by itself, after the user's decisions (TW-SY, CAT-TA, PSH-SY, WS-SY, SVC-TW-SY, W-SY, SM-TW-SY, VD-SY, DSK-TW-SY, HS-TW-SY, OH-TW-SY, EH-SY)

Scope: as the audit above, plus TeamKnowledgeService.md TW-SY-15, CatalogueService.md CAT-TA-1 to CAT-TA-5 and OrdinDesktop.md DSK-TW-SY-4; HLD revision 0.99.1 (ADR-141 amendment note, glossary, 02, 03, 04, 08, 11 §5.31a). Source: the user's decisions of 2026-12-12 ("yes to all recommendations"): OQ-SY-1 (the team folder's `agents/` is an agent source), OQ-SY-2 (both same-name results kept), OQ-SY-3 (a copied folder's link is replaced by the team copy).

| Check (failed before) | Result |
|---|---|
| Glossary terms in the HLD glossary | Pass — "Standing approval" and "Team documents folder" added to `00-overview.md` (revision 0.99.1) |
| Gaps | Pass — G-SY-1 closed by CAT-TA-1 to CAT-TA-5, TW-SY-15 and DSK-TW-SY-4; no gap in any amendment |
| Every rule of ADR-141 has an assertion | Pass — item 1 *Agents* now TW-SY-15, CAT-TA-2, CAT-TA-4 |

| Check (re-checked for the new rows) | Result |
|---|---|
| Data model, actions, errors | Pass (`TeamAgentFolder`, `TeamAgentFiles`, `TeamAgentSource`, `AgentFiles`; `team_sync_files.kind` gains `agent` in the same, still unapplied, step 5) |
| Gherkin ≥3 per component | Pass (Catalogue 4; TK 14) |
| New codes in the registry | Pass (`TEAM_WS_AGENT_NOT_SHARED`, `CAT_PART_UNREADABLE`, `CAT_AGENT_TOO_LARGE` added to EH-SY-1) |
| Both sides documented | Pass (TK `TeamAgents` additions ↔ DSK-TW-SY-4 ↔ CAT-TA-5 *Callers*) |
| Build order | Pass (§7.20 step 9: Catalogue, then TK TW-SY-15 and DSK-TW-SY-4) |
| Open Questions | None (OQ-SY-1 to OQ-SY-3 decided) |
| Identifiers cited exist or are introduced here | Pass (read: `Part { file_path, commit, uses }`, `PartFiles`, `AgentFormat { Ordin, Apm }`, `RepositorySource { Profile, Person }`, `fetch_now`, `find_part`, `repository_by_ref`, `PackageCatalogue::agent_identity`, `PartKind`'s `WorkspaceProfile`) |
| Banned phrases | Pass |
| `derivedFromHld` equals the HLD revision (0.99.1) | Pass in every touched header and amendment |
| HLD changelog line for 0.99.1; README and overview show 0.99.1 | Pass |
| Document paths resolve | Pass (`make doc-ref-check`: 5334 anchors, 1316 paths, 0 dangling) |

### Verdict

**Passed.** Approved by the user 2026-12-12 ("yes to all recommendations, then run /breakdown"): the ADR-141 amendments are promoted with HLD revision 0.99.1. Playbook §7.20 has no blocked step.

## Re-run 2026-12-14 — The agent builder and the direct conversation (AB, OH-DC, AM-DC, CHK-DC, CHK-RN, SVC-AB, SM-AB, EH-AB, SA-AB, §7.21)

Scope: AuthoringService.md AB-1 to AB-24; OrdinHost.md OH-DC-1 to OH-DC-9; AgentModel.md AM-DC-1 to AM-DC-3; Checker.md CHK-DC-1, CHK-RN-1; ServiceApi.md SVC-AB-1 to SVC-AB-4; ScreensModule.md SM-AB-1 to SM-AB-6; ErrorHandling.md EH-AB-1; phase-1-analysis.md SA-AB-1 to SA-AB-8; Playbook §7.21; HLD revision 0.99.15 (ADR-142, glossary, sequence). Source: RFC 32 and the user's decisions of 2026-12-14. Also covered: the removal of every mention of a previous product from the design and the specs.

| Check | Result |
|---|---|
| Every entity has a complete data model | Pass (`descriptions`, `description_items`, `description_confirmations`, `builder_runs`, `builder_verdicts`, `builder_waivers`, `ordin_held`, `ordin_messages` rebuilt) |
| Every action has inputs, outputs, steps and errors | Pass (AB-1 to AB-24, OH-DC-1 to OH-DC-8) |
| No banned phrases | Pass (searched in the added text) |
| ≥3 Gherkin scenarios per component touched | Pass (Authoring 13, Ordin Host 6, Agent Model 3, Checker 3, Service API 3, Screens 3) |
| Error table ≥2 rows | Pass (Authoring 10 rows, Ordin Host 5; the Agent Model, Checker, Service API and Screens amendments add one refusal each to components whose tables already hold ≥2 rows) |
| Every emitted code is in the registry, enumerated from the specs (no source yet) | Pass: the 7 `AUTHR_*` and 3 `OH_*` codes the amendments emit are all in EH-AB-1 with retryability; `AM_FIELD_SHAPE_INVALID` and `OH_INPUT_INVALID`, `OH_DEPENDENCY_FAILED` are existing codes |
| Both sides of every interaction | Pass (`add_reviewer_run` OH-DC-8 ↔ AB-19; `PersonTurnSource` OH-DC-6 ↔ AB-6, AB-9; `conversation: direct` AM-DC-1 ↔ OH-DC-1, CHK-DC-1, AB-23; commands AB ↔ SVC-AB-1, SVC-AB-2 ↔ SM-AB-2, SM-AB-5, SM-AB-6) |
| Build order is a DAG | Pass (the trait `PersonTurnSource` is owned by the Ordin Host, which the Authoring Service already depends on; §7.21 orders names → model → authoring → host → API and screens → agents → acceptance) |
| Every config value and variable listed | Pass (`authoring.builder.round_cap`, `authoring.description.max_lines`, `authoring.description.max_references` with types and defaults in AB Shared Context; `ORDIN_TRACE_TERMS_FILE`, a build-check variable, in §7.21 step 8 with type, default and owner) |
| Each spec self-contained | Pass |
| Assumptions complete; open questions blocking only | Pass (SA-AB-1 to SA-AB-8; no open question) |
| Example I/O for non-trivial logic | Pass (AB Example; OH-DC by its Gherkin with concrete text) |
| Shared types | Pass (all new types are owned by one component and copied into the Service API's generated views; none is a 2C type) |
| Security per entry point | Pass (tools offered per agent instance; `ordin.return_to_ordin` person-only; `person_turn` computed by the host) |
| Performance targets | Pass (AB 200 ms p95 and 5 s p95; OH-DC 20 ms p95) |
| Locale en-GB | Pass |
| Destructive schema changes have rollback notes | Pass (`ordin_messages` rebuild is forward-only, stated) |
| `derivedFromHld` on every amendment | Pass (0.99.15) |
| No ADR-shaped paragraph in a spec | Pass (the decision is ADR-142) |
| Glossary terms in the HLD glossary | Pass (five terms added to 00-overview at 0.99.15; "Role description" renamed there) |
| `derivedFromHld` equals the HLD revision | Pass (0.99.15) |
| Changelog line for 0.99.15; README and overview at 0.99.15 | Pass |
| Gaps | Pass (None in every amendment) |
| No mention of a previous product, its owner or its marketplace in `docs/` | Pass (search returns nothing) |
| Document paths resolve | Pass (`make doc-ref-check`: 5966 anchors, 1336 paths, 0 dangling) |

### Verdict

**Passed; approved by the user 2026-12-14**, promoting every amendment above and ADR-142 from Draft to Approved. Code and test data still use the earlier reader's names until Playbook §7.21 step 1 runs.

## Audit 2026-12-18 — LeanIX (LeanixAdapter, LeanixService, ID-LX, JR-LX, SVC-LX, SM-LX, DSK-LX, ARCH-LX, EH-LX, DM-LX, SA-LX, §7.22)

*For LeanixAdapter, LeanixService, ID-LX-2, ID-LX-3, SM-LX-1, the `leanix.connect` row of SVC-LX-1, the codes of EH-LX-1, SA-LX-1 to SA-LX-8 and §7.22, this audit is replaced by the audit of ADR-149 below; it is kept as the record of HLD revision 0.99.18.*

Scope: the staged files in this folder; HLD revision 0.99.18 . 

| Check | Result |
|---|---|
| Every entity has a complete data model | Pass (`leanix_grants`, `leanix_changes` with types, checks, indexes and state machine; the adapter keeps no tables; Journal kind list widened) |
| Every action has inputs, outputs, steps and errors | Pass (adapter §1–§6; service §1–§8; ID-LX-2, ID-LX-3; JR-LX-1; SVC-LX-1 table; SM-LX-1 to SM-LX-4) |
| No banned phrases | Pass (searched every staged file; none found) |
| ≥3 Gherkin scenarios per component touched | Pass (Adapter 12, Service 10, Identity 3, Journal 3, Service API 3, Screens 3, Desktop 3) |
| Error table ≥2 rows | Pass (Adapter 15, Service 15; Identity adds 4 to an existing table) |
| Every emitted code is in the registry, enumerated from the specs (no source yet) | Pass: every `LEANIX_*` and `LXS_*` string in `components/` and `addenda/` is in EH-LX-1 with retryability, 15 and 14 codes respectively, found by a search of the staged files checked against the table. The `CRED_*`, `MCP_ARGUMENTS_INVALID`, `SRV_BAD_CURSOR` and `SVC_NOT_IN_THIS_VERSION` codes are existing ones |
| Both sides of every interaction | Pass (Adapter ↔ Identity: `leanix_access`, `save_leanix_token`, `report_refused` in both specs; Service ↔ Adapter: *Called by* tables; Service ↔ Approval Service: `request`, `get`, `approval_decided`; Service ↔ Journal: JR-LX-1; Service ↔ desktop: DSK-LX-1 lists `start`, `tool_provider`, `workspace_removed`, `shutdown`; Service ↔ Service API: SVC-LX-1) |
| Build order is a DAG | Pass (Adapter phase 2 → Identity phase 1; Service phase 5 → phases 1, 2 and 4; no edge into either crate) |
| Every config value and variable listed | Pass (adapter and service constants with values; no environment variable or profile key in either crate; test variables `LEANIX_LIVE_TESTS`, `LEANIX_REGION_HOST`, `LEANIX_TENANT_HOST`, `LEANIX_API_TOKEN` in §7.22 step 6 with type, default and owner) |
| Each spec self-contained | Pass (the service copies the adapter, MCP Front, Approval Service and Journal types it uses) |
| Assumptions complete; open questions blocking only | Pass (SA-LX-1 to SA-LX-8, each checked by §7.22 step 1 or covered by a safe failure; no open question) |
| Example I/O for non-trivial logic | Pass (adapter: GraphQL document, result and relation patch; service: the full card for a three-part change) |
| Shared types | Pass (new types are owned by one crate each and copied into the service; none is a 2C type) |
| Security per entry point | Pass (tools offered per permission per workspace; writes only from an approval; `leanix.connect` is sensitive input; no token in logs, errors, tables or results; fixed GraphQL documents with pattern-checked names) |
| Performance targets | Pass (adapter ≤ 20 ms p95 overhead; `offer` ≤ 50 ms p95; tool ≤ 30 ms p95 overhead) |
| Locale en-GB | Pass |
| Destructive schema changes have rollback notes | Pass (JR-LX-1 widens a list, existing rows unaffected; `leanix_service` v1 adds tables only) |
| `derivedFromHld` on every amendment | Pass (0.99.18 in every staged spec and amendment) |
| No ADR-shaped paragraph in a spec | Pass (the decision and its alternatives are ADR-148; each spec's *Approach* keeps only component-level choices) |
| Glossary terms in the HLD glossary | Pass (LeanIX, Fact Sheet, LeanIX change, LeanIX permission) |
| `derivedFromHld` equals the HLD revision | Pass (0.99.18) |
| Changelog line for 0.99.18 | Pass |
| Gaps | Pass (None in every staged spec; the undocumented vendor shapes are assumptions with a verification step, not gaps) |
| No vendor beyond LeanIX named; no vendor help link | Pass  |
| Document paths resolve | To run: `make doc-ref-check` after the files land; every path cited in the staged specs was read in this session |

### Verdict

**Passed; approved by the user 2026-12-18** ("approve all, use 0.99.18"), promoting every amendment above and ADR-148 from Draft to Approved.

## Audit 2026-12-18 — LeanIX sign-in window and check-only runs (LeanixAdapter, LeanixService, ID-LX-5 to ID-LX-8, SM-LX-5, SVC-LX-2, DSK-LX-2, EH-LX-2, SA-LX-1 to SA-LX-11, phase 2 note, §7.22)

Scope: the files changed for ADR-149; HLD revision 0.99.19. Unchanged and still Approved: ID-LX-1, SM-LX-2 to SM-LX-4, JR-LX-1, ARCH-LX-1, DM-LX-1, DSK-LX-1 steps 2 to 5.

| Check | Result |
|---|---|
| Every entity has a complete data model | Pass (no new table; the adapter keeps the pass in memory only; Identity's LeanIX row with no secret is fixed in ID-LX-5 and ID-LX-7; `leanix_service` tables unchanged) |
| Every action has inputs, outputs, steps and errors | Pass (adapter §1 to §8, address parsing, connect, sign in again, hidden renewal, check-only runs; service §5 step 6 and §8; ID-LX-5, ID-LX-6; SVC-LX-2 table; SM-LX-5; DSK-LX-2 steps 1 to 6) |
| No banned phrases | Pass (searched the added lines of every changed file and both rewritten specs; one "handled" found and replaced) |
| ≥3 Gherkin scenarios per component touched | Pass (Adapter 20, Service 13, Identity 3 added, Screens 4 added, Service API 3 added, Desktop 4 added) |
| Error table ≥2 rows | Pass (Adapter 17 rows, Service 16; Identity adds 4) |
| Every emitted code is in the registry | Pass: every `LEANIX_*` and `LXS_*` string in `components/` is in EH-LX-1 or EH-LX-2, 17 and 15 codes; `LEANIX_TOKEN_REFUSED` is withdrawn and no component emits it. `LEANIX_HOST` is a pattern name, not a code |
| Both sides of every interaction | Pass (Adapter ↔ Identity: `leanix_access`, `leanix_address`, `save_leanix_address`, `report_refused` in both specs; Adapter ↔ desktop: `SignInWindow` in LeanixAdapter.md and DSK-LX-2; Service ↔ Adapter: `connect`, `sign_in_again`, `check_create_fact_sheet`, `check_update_fact_sheet` in both; Service ↔ Service API: SVC-LX-2) |
| Build order is a DAG | Pass (no crate edge added; `SignInWindow` is a module-owned interface the program implements, ADR-100) |
| Every config value and variable listed | Pass (adapter constants with values; no environment variable in either crate; the live-test variables of the earlier §7.22 step 6 are removed with the live test) |
| Each spec self-contained | Pass (the service copies the adapter types it uses, the new ones included; the adapter copies Identity's) |
| Assumptions complete; open questions | Pass with one gap: SA-LX-1 to SA-LX-11, each tied to a fixture or to §7.22 step 1. G-DSK-LX-1 (how the window reads the pass) is a Gap of DSK-LX-2 only, settled by §7.22 step 1 before any build step |
| Example I/O for non-trivial logic | Pass (address parse example; the full card with its check-only run and the refused-check result) |
| Shared types | Pass (new types owned by one crate each; none is a 2C type) |
| Security per entry point | Pass (the pass is in memory only, redacted in `Debug`, absent from logs, errors, tables, journal and results, with a scenario for each; the window gets no ordin IPC; no LeanIX command input is sensitive; requests go only to the checked host; the window is shown only from **Connect LeanIX** or **Sign in again**) |
| Performance targets | Pass (adapter ≤ 20 ms p95 overhead; at most one hidden reload for any number of concurrent calls, ≤ 30 s; `offer` ≤ 50 ms p95) |
| Locale en-GB | Pass |
| Destructive schema changes have rollback notes | Pass (none; no LeanIX row was ever stored under ID-LX-2) |
| `derivedFromHld` on every amendment | Pass (0.99.19 on every new amendment and both rewritten specs) |
| No ADR-shaped paragraph in a spec | Pass (the decision and its alternatives are ADR-149; *Approach* keeps component-level choices only) |
| Glossary terms in the HLD glossary | Pass (LeanIX sign-in window, LeanIX pass, Check-only run added) |
| Changelog line for 0.99.19 | Pass |
| No RFC or plan cited by a spec | Pass |
| No real organisation, workspace or host name | Pass (examples use `xx-1.leanix.net` and `AcmeWs`) |
| No person-facing text says "company" | Pass (SM-LX-5, EH-LX-2 sentences) |
| No LeanIX API token, `apitoken`, `-svc` host or `mtm` exchange left | Pass for LeanIX: the search finds ADR-148's superseded decision 1 and ADR-149 only for LeanIX; it also matches Jira's and Atlassian's `ApiToken` names, which are not LeanIX. The 0.99.18 audit above keeps its historical rows |
| Document paths resolve | Pass (`make doc-ref-check`: 9 dangling, all present before this change; none new) |
| Gaps | **Open: G-DSK-LX-1** in OrdinDesktop.md DSK-LX-2. Every other changed spec has none |

### Verdict

**Passed with one gap; approved by the user 2026-12-19**, promoting every amendment above, both rewritten specs and ADR-149 from Draft to Approved. DSK-LX-2 is Approved but must not go to code generation until gap G-DSK-LX-1 is closed by Playbook §7.22 step 1. Every check passes. DSK-LX-2 carries G-DSK-LX-1 and must not be consumed by `codegen` until §7.22 step 1 closes it; every other amendment and both rewritten specs may be promoted from Draft to Approved by the user. ADR-149 awaits the same approval.

### Note 2026-12-21 (ADR-150; HLD 0.99.21; Approved by the user 2026-12-21)

This note changes no verdict above and is not a new audit. The amendments of ADR-150 have not been audited; the user approved them on 2026-12-21; their own Phase 6 pass is still to run, before Playbook §7.22 step 2. Where the audit above names ids and gaps that ADR-150 changes:

- **G-DSK-LX-1** (the row *Gaps* and the verdict) is closed in OrdinDesktop.md DSK-LX-2 by the spike of 2026-12-19 to 2026-12-21, and DSK-LX-2 is no longer held back from `codegen` for it. A smaller gap, G-DSK-LX-2 (the reserved host name and fragment format), does not block it. A new gap, **G-LX-1** (the values and required headers of the renewal request), is open in LeanixAdapter.md §5 step 2 and closes at Playbook §7.22 step 2a.
- **SA-LX-1 to SA-LX-11** (the row *Assumptions complete*) become SA-LX-1 to SA-LX-12: SA-LX-2 and SA-LX-10 amended, SA-LX-9 and SA-LX-11 held, SA-LX-12 added.
- The rows that say the pass is "in memory only" (*Every entity has a complete data model*, *Security per entry point*) no longer hold as written: the adapter also writes both passes back to the sign-in window's own page storage (ADR-150 decision 2).
- The row *No LeanIX API token, `apitoken`, `-svc` host or `mtm` exchange left* no longer holds as written: LeanixAdapter.md names `/services/mtm/v1/oauth2/token` as the renewal request's path (SA-LX-12). It is the page's own renewal request, not the API-token exchange of ADR-148 decision 1, which stays withdrawn.
- The two rows that name the earlier renewal step (*Every action has inputs, outputs, steps and errors*, and *Performance targets*) refer to the step that LeanixAdapter.md §5 now replaces with renewal by request.

## Audit 2026-12-21 — LeanIX renewal by request (ADR-150; LeanixAdapter, LeanixService, ID-LX-7, ID-LX-8, DSK-LX-2, SM-LX-5, SA-LX-1 to SA-LX-12, §7.22 step 2a)

Scope: the changes of 899e6ea1 (ADR-150, HLD 0.99.21) and a552253b (the §7.22 step 2a result, closing G-LX-1). This is the Phase 6 pass the note above left to run.

| Check | Result |
|---|---|
| Every entity has a complete data model | Pass (no new table; the two passes live in the adapter's memory and in the sign-in window's own page storage under the page's two keys, ADR-150 decision 2; nothing in Ordin's database, settings or logs) |
| Every action has inputs, outputs, steps and errors | Pass (LeanixAdapter.md §5 steps 1 to 7: read stored passes, the renewal request with its values, answer cases, store, refusal; DSK-LX-2 `read_stored`, `store_passes`, `clear_storage`) |
| No banned phrases | Pass (the added lines were searched; "processes" names web-view helper processes, a noun) |
| ≥3 Gherkin scenarios per component touched | Pass (Adapter 28, Service 13; renewal by request, rotation, write-back, restart and refusal each have a scenario) |
| Error table ≥2 rows | Pass (Adapter 17 rows, Service 16) |
| Every emitted code is in the registry | Pass: every `LEANIX_*` and `LXS_*` code in the two specs is in ErrorHandling.md EH-LX-1 or EH-LX-2. `LEANIX_HOST` is a pattern name, not a code. `LEANIX_TOKEN_REFUSED` stays withdrawn |
| Both sides of every interaction | Pass (`read_stored`, `store_passes`, `clear_storage`, `sign_in` appear in LeanixAdapter.md and in OrdinDesktop.md DSK-LX-2) |
| Build order is a DAG | Pass (no crate edge added) |
| Every config value and variable listed | Pass (`RENEWAL_PATH`, `RENEWAL_FIELDS` with their values, `RENEW_MARGIN`, `RENEW_TIMEOUT`; no environment variable) |
| Each spec self-contained | Pass |
| Assumptions complete; open questions | Pass (SA-LX-1 to SA-LX-12 each held or amended; SA-LX-12 fully verified by §7.22 step 2a) |
| Example I/O for non-trivial logic | Pass (renewal request and reply in §5; scenario values) |
| Shared types | Pass (none added) |
| Security per entry point | Pass (neither pass nor the renewal form appears in a log, error, journal, row, setting or tool result; writes only to the window's own storage, removed on Disconnect; no cookie; only the checked host) |
| Performance targets | Pass (at most one renewal request for any number of concurrent calls; `RENEW_TIMEOUT` 30 s) |
| Locale en-GB | Pass |
| Destructive schema changes have rollback notes | Pass (none) |
| `derivedFromHld` on every amendment | Pass (0.99.21 on LeanixAdapter.md, LeanixService.md and the ADR-150 amendments of ID-LX, DSK-LX-2, SM-LX-5) |
| No ADR-shaped paragraph in a spec | Pass (the decisions are ADR-150) |
| Glossary terms in the HLD glossary | Pass (LeanIX pass and LeanIX sign-in window reworded; LeanIX renewal pass added) |
| Changelog line for 0.99.21 | Pass |
| No RFC or plan cited by a spec | Pass |
| No real organisation, workspace or host name | Pass (only `xx-1.leanix.net` and `AcmeWs`) |
| No person-facing text says "company" | Pass (the matches are HLD design prose of earlier revisions, not person-facing text) |
| No LeanIX API token or token exchange left | Pass: `/services/mtm/v1/oauth2/token` is the page's own renewal request (SA-LX-12), not ADR-148's withdrawn API-token exchange |
| Document paths resolve | Pass (`make doc-ref-check`: 9 dangling, all present before this change; none LeanIX) |
| Scenarios match the step 2a result | Pass after fix: the scenario "the renewal request has the page's shape and no cookie" first named the four fields without their values or the header rule; it now checks `client_id` `local`, `grant_type` `refresh_token`, `workspace` `AcmeWs`, and no header beyond Content-Type, as §5 step 2 states |
| Gaps | Pass: G-LX-1 closed; G-DSK-LX-2 (reserved signal host name) open and not blocking |

### Verdict

**Passed; approved by the user 2026-12-21.** The one failing row (the renewal-shape scenario) was fixed in LeanixAdapter.md and re-checked. §7.22 step 2 (the adapter, renewal included) may go to code generation.

## Audit 2026-12-22 — Architecture register and team server (RegisterService, RegisterRuntime, TeamServer, TeamCarrier, TeamKnowledgeServer, RAPI-TS, SC-TS, SRV-TS, DSK-RG, SVC-RG, SVC-TS, SM-RG, SM-TS, MS-TS, TW-TC, ST-TS, ARCH-RG, EH-RG, DM-RG, CFG-TS, SA-RG, SA-TS, §7.23)

> derivedFromHld: 0.99.22. ADR-151 (decision 128). Run by `/spec` on RFC 35's change, 2026-12-22.

| Item | Result |
|---|---|
| Every entity has a complete data model | Pass (`register_*` SQLite tables; `team_core`, `team_workspace`, `team_memory`, `register_runtime`, `team_knowledge` PostgreSQL schemas; `team_carriers`; types in ST-TS-1) |
| Every action has inputs, outputs, numbered steps and errors | Pass |
| No banned phrases | Pass (searched the new files and every added line; remaining hits are identifiers: the core type `process`, "in-process") |
| ≥3 Gherkin scenarios per component (happy, edge, error) | Pass |
| Error table ≥2 rows per component | Pass |
| Every emitted code is in the registry, enumerated from the specs (no source yet) | Pass: the 45 distinct `RGS_`, `RRT_`, `TSRV_`, `TCAR_`, `TKN_` strings found by a search of `components/` are each a row of EH-RG-1 with retryability; `CONN_*`, `SVC_NOT_IN_THIS_VERSION` and `KQ_*` are existing codes |
| Both sides of every interaction | Pass (Register Service ↔ Approval Service: `request`, `withdraw`, `approval_decided`; ↔ Server Connector: SC-TS-1, `send_command`; ↔ Register Runtime: `register_shared.*` in both; Team Server ↔ Remote API: RAPI-TS-1 to RAPI-TS-3 and its Shared Context; Team Carrier ↔ Team Knowledge Service: TW-TC-1; ↔ Team Server: `team_sync.*` in both; Memory Service ↔ Team Server: MS-TS-1 and `team_memory.search`; desktop wiring DSK-RG-1; Service API SVC-RG-1, SVC-TS-1) |
| Build order is a DAG | Pass (phase-2 amendment: every new edge to an earlier phase) |
| Every config value listed with type, default, required, owner | Pass (CFG-TS-1; Register Service constants in its spec) |
| Every spec self-contained | Pass (types copied into each Shared Context; ST-TS-1 owns them) |
| Assumptions complete; open questions truly blocking only | Pass (SA-RG-1 to SA-RG-8, SA-TS-1 to SA-TS-8; RFC questions 1, 2 and 4 settled as SA-TS-3, SA-TS-1, SA-TS-2; question 3 is C-117) |
| Example I/O for non-trivial components | Pass |
| Shared types defined once and copied | Pass (ST-TS-1) |
| Security for every entry point | Pass (register tool, Service API, Remote API team modules, setup commands, MCP endpoint) |
| Performance targets for latency-sensitive components | Pass |
| Active locale (en-GB) | Pass |
| Destructive schema changes surface rollback | Pass (none destructive; all additive, forward-only) |
| `derivedFromHld` on every spec and amendment | Pass (0.99.22) |
| No ADR-shaped paragraph in a spec body | Pass (promoted as ADR-151) |
| Every glossary term in the HLD glossary | Pass (17 terms, 00-overview) |
| `derivedFromHld` matches the HLD revision | Pass (0.99.22) |
| Revision bump has a changelog line | Pass (99-changelog 2026-12-22) |
| `make doc-ref-check` | Pass (0 dangling; three crate paths ahead of the build allow-listed with removal conditions) |

### Gaps

- **G-RGS-1** — the full relation catalogue; closed by Playbook §7.23 step 1 before any register code.
- **G-TKN-1** — front door trust for pairing-signed members (C-117); TeamKnowledgeServer.md stays Draft and §7.23 step 8 is blocked until it is closed.

### Verdict

**Passed with two gaps; awaiting the user's approval.** Every new spec and amendment is Draft. RegisterService.md is Approved-ready once G-RGS-1 is closed; TeamKnowledgeServer.md stays Draft until G-TKN-1 is closed. ADR-151 and HLD revision 0.99.22 await the user's review.

## Audit 2026-12-22 (catch-up) — DR-8 planning views (RegisterService, RegisterRuntime, SM-RG-2 and SM-RG-5 to SM-RG-7, EH-RG-1, DM-RG-1, ST-TS-1, SA-RG-7 and SA-RG-9 to SA-RG-12, §7.23)

> derivedFromHld: 0.99.23. ADR-151 note of 2026-12-22 (DR-8). Run by `/spec` as a catch-up on the register design's decision DR-8 and RFC 35's criterion 9; the items below are those the change touches, and every other item of the audit above is unchanged.

| Item | Result |
|---|---|
| Every entity has a complete data model | Pass (`register_items` gains eight typed columns with their checks and two partial indexes; `register_runtime.item_versions` gains `recorded_at`; `Criticality`, `RadarRing`, `RadarQuadrant`, `MaturityLevel` and the ten `Element` fields in ST-TS-1 and both Shared Contexts) |
| Every action has inputs, outputs, numbered steps and errors | Pass (Internal Logic 5 and 15; the report table gives parameters, answers and limits for all ten reports) |
| No banned phrases | Pass (searched every added line; the only hits are the identifier `process` of the core type and the fixed scale name "L4 Managed") |
| ≥3 Gherkin scenarios per component, happy, edge, error | Pass (RegisterService.md: 14 added scenarios, covering the core field errors, L0 against empty, the relation kinds, radar, roadmap, maturity gap, dependency impact limits and single points of failure, landscape measures and duplication; RegisterRuntime.md: 2 added; ScreensModule.md: 5 added) |
| Error table ≥2 rows per component | Pass |
| Every emitted code is in the registry | Pass: the four new `RGS_` codes (`RGS_CORE_FIELD_VALUE`, `RGS_CORE_FIELD_NOT_FOR_TYPE`, `RGS_DATE_RANGE`, `RGS_REPORT_PARAM`) are rows of EH-RG-1 with a person-facing sentence each; the registry rises by 4 |
| RFC 35 criterion 1 (model, planning fields, undeclared type or field refused) traced | Pass (RegisterService.md happy path and the core field outline) |
| RFC 35 criterion 9 (twelve widgets; radar, roadmap, maturity, dependency map, landscape measure and duplication sub-bullets) traced | Pass (ScreensModule.md scenarios and the RegisterService.md report scenarios, one per sub-bullet) |
| DR-8 fields, scale, kinds, dependency-kinds rule, widgets, measures and five reports each have a spec row | Pass (core fields: Shared Context and step 5; scale: `MaturityLevel`; kinds and rule: Shared Context catalogue paragraph; widgets: SM-RG-5; measures: SM-RG-6 and `landscape`; reports: report table and step 15) |
| UX check against 11 §4 and UX-A14 | Pass (SM-RG-7: one main action stays Publish, choices are header fields, the one element action is in the card's ⋯ menu, no meaning by colour alone) |
| Assumptions complete; open questions truly blocking only | Pass (SA-RG-9 to SA-RG-11 are assumptions; SA-RG-12 and the direction of `consumed_by` are user decisions of 22 Dec 2026) |
| `derivedFromHld` matches the HLD revision | Pass for the changed specs (0.99.23); specs the change did not touch keep 0.99.22 |
| Revision bump has a changelog line | Pass (99-changelog 2026-12-22, revision 0.99.23) |
| Every glossary term in the HLD glossary | Pass (7 terms added to 00-overview) |
| Destructive schema changes surface rollback | Pass (columns are part of the unreleased first migration of a new module; forward-only) |
| `make doc-ref-check` | see the run recorded in the hand-off |

### Gaps

- **G-RGS-1** — the full relation catalogue; the twelve entries named in RegisterService.md are settled and the rest is closed by Playbook §7.23 step 1.
- **G-RGS-2** — settled by the user on 22 Dec 2026 (the consuming application depends on the interface); no longer open.
- **G-TKN-1** — unchanged.

### Verdict

**Passed with two gaps. Approved by the user 2026-12-22 in part:** ADR-151 with its DR-8 note, RegisterRuntime.md, TeamServer.md, TeamCarrier.md and every RFC 35 amendment to an existing spec except the Team Knowledge Server parts. **Still Draft:** RegisterService.md and Playbook §7.23, because each lists G-RGS-1 (the full relation catalogue, scheduled in §7.23 step 1) and plan mode forbids promoting a component spec with an open gap; TeamKnowledgeServer.md and the Team Knowledge Server parts of the amendments, because G-TKN-1 is open.

## Audit 2026-12-22 (catalogue) — the full relation catalogue (RegisterService.md Shared Context, RegisterRuntime.md, EH-RG-1, SA-RG-13 to SA-RG-17, §7.23 step 1)

> derivedFromHld: 0.99.23. Run by `/spec` after the user's decision to write G-RGS-1 now.

| Item | Result |
|---|---|
| Every core type has at least one allowed relation | Pass (all 12 appear in the 26-row table; the list is in *Shared Context*) |
| The 12 settled rows are unchanged, with `consumed_by` and the three dependency kinds as stated | Pass (rows 1 to 12) |
| Every added row has a dated assumption the user can overrule | Pass (rows 13 to 26 are SA-RG-13 to SA-RG-16; the cardinality rules are SA-RG-17) |
| Refusal rule for a disallowed pair | Pass (`RGS_RELATION_NOT_ALLOWED`, already in EH-RG-1; new `RGS_RELATION_CARDINALITY` row and sentence added to EH-RG-1) |
| Table-driven scenarios | Pass (26 accepted rows, 6 refused pairs, 4 cardinality cases in RegisterService.md; 5 rows in RegisterRuntime.md) |
| Nothing invented outside the 12 types; no kind added to the dependency kinds | Pass |
| `make doc-ref-check` | see the run recorded in the hand-off |

### Gaps

- **G-TKN-1** — unchanged (front door trust for pairing-signed members, C-117).

### Verdict

**Passed with one gap.** G-RGS-1 and G-RGS-2 are settled, so RegisterService.md is promoted to Approved by the user 2026-12-22. Playbook §7.23 stays Draft because it still lists G-TKN-1, which blocks its step 8. TeamKnowledgeServer.md and the Team Knowledge Server parts of the amendments stay Draft.

**Note 2026-12-24:** G-TKN-1 is closed by the user's decision (ADR-151 note of 2026-12-24) and TeamKnowledgeServer.md is Approved. The passages above record the state at their own dates.

## Re-run 2026-12-14 — Knowledge pages alongside a Markdown note app (KS-OB, SVC-KOB, SM-KN-OB, §7.24)

Scope: KnowledgeService.md KS-OB-1 to KS-OB-9; ServiceApi.md SVC-KOB-1; ScreensModule.md SM-KN-OB-1 to SM-KN-OB-7; phase-5-playbook.md §7.24; HLD ADR-152, UX-A112, revision 0.99.27.

| Check | Result |
|---|---|
| Every entity has a complete data model | Pass (`EmbedView`, `EmbedState`, `LinkTarget`, `HeadingView` with every field; no table added, KS-OB-9) |
| Every action has inputs, outputs, steps and errors | Pass (KS-OB-1 seven numbered steps; KS-OB-5 seven; KS-OB-6; SM-KN-OB-4 to SM-KN-OB-6) |
| No banned phrases | Pass (searched in the added text) |
| ≥3 Gherkin scenarios per component touched | Pass (Knowledge 10, Service API 3, Screens 9) |
| Error table ≥2 rows | Pass (Knowledge 4 rows; Screens 2; the Service API amendment adds no code to a table that already holds ≥2 rows) |
| Every emitted code is in the registry, enumerated from the specs (no source yet) | Pass: the amendments emit `KNOW_WORKSPACE_NOT_FOUND`, `KNOW_PAGE_NOT_FOUND`, `KNOW_PAGE_REMOVED` and `SVC_INPUT_INVALID`, each found once in ErrorHandling.md's registry; no new code |
| Both sides of every interaction | Pass (`link_targets`, `page_headings` KS-OB-5, KS-OB-6 ↔ SVC-KOB-1 ↔ SM-KN-OB-4 to SM-KN-OB-6; `PageView.embeds` KS-OB-1 ↔ SVC-KOB-1 ↔ SM-KN-OB-1, SM-KN-OB-2) |
| Build order is a DAG | Pass (§7.24: vault → service → API → screens → acceptance) |
| Every config value and variable listed | Pass (six constants with values in KS-OB Shared Context; no environment variable) |
| Each spec self-contained | Pass |
| Assumptions complete; open questions blocking only | Pass (RFC 33's four assumptions are settled in ADR-152 items 1–3 and the KS-OB constants; no open question) |
| Example I/O for non-trivial logic | Pass (KS-OB Example) |
| Shared types | Pass (new types owned by the Knowledge Service and generated into the Service API's views; none is a 2C type) |
| Security per entry point | Pass (both commands are reads scoped to one workspace; removed pages and other workspaces excluded, KS-OB-4, KS-OB-5 step 3; agents get no embeds) |
| Performance targets | Pass (`link_targets` p95 ≤ 50 ms over 500 pages; `knowledge.get` with embeds p95 ≤ 150 ms) |
| Locale en-GB | Pass |
| Destructive schema changes have rollback notes | Not applicable (no schema change) |
| `derivedFromHld` on every amendment | Pass (0.99.27) |
| No ADR-shaped paragraph in a spec | Pass (the decision is ADR-152) |
| Glossary terms in the HLD glossary | Pass (no new term; on screen "From [page]", UX-A112) |
| `derivedFromHld` equals the HLD revision | Pass (0.99.27) |
| Changelog line for 0.99.27; README and overview at 0.99.27 | Pass |
| Gaps | Pass (None in every amendment) |
| Document paths resolve | Pass for this change: `testdata/conformance/knowledge-obsidian-vault` allowlisted until §7.24 step 1. `make doc-ref-check` reports 2 dangling paths from before this change, both to an uncommitted working note (AuthoringService.md, OrdinHost.md) |

### Verdict

**Passed; approved by the user 2026-12-14** ("approve, run /breakdown"): promoted KS-OB-1 to KS-OB-9, SVC-KOB-1, SM-KN-OB-1 to SM-KN-OB-7, §7.24, ADR-152 and UX-A112 from Draft to Approved.

## Audit 2026-12-26 — Targets and patterns (ST-TP, RGS-TP, RRT-TP, SVC-RG-3, SVC-RG-4, SM-RG-16 to SM-RG-20, EH-RG-2, DM-RG-2, SA-RG-23 to SA-RG-33, §7.25)

> derivedFromHld: 0.99.30. ADR-151 note of 2026-12-26 on targets and patterns. Run by `/spec`; the items below are those the change touches.

| Item | Result |
|---|---|
| Every entity has a complete data model | Pass (six record types with limits in ST-TP-1; three SQLite and two PostgreSQL tables) |
| Every action has inputs, outputs, steps and errors | Pass (RGS-TP-3 to RGS-TP-8, RGS-TP-14; RRT-TP-1 to RRT-TP-6) |
| No banned phrases | Pass (every added line searched) |
| At least three scenarios per amendment: happy, edge, error | Pass (all eight amendments that carry scenarios) |
| Error tables of two rows or more | Pass (RegisterService.md nine rows, RegisterRuntime.md three) |
| Every code used has a registry row | Pass (22 codes in the added text: 13 exist in ErrorHandling.md and the source registry, 9 are EH-RG-2) |
| Cross-component contracts stated on both sides | Pass (`pull_planning`: RGS-TP-14 and RRT-TP-4; planning commands: SVC-RG-3 and SM-RG-16 to SM-RG-20; agreed target: RGS-TP-7 and RRT-TP-3) |
| Build order is a valid DAG | Pass (no new crate or dependency) |
| Configuration values | Not applicable (none added) |
| Self-contained | Pass (the types are copied into RegisterService.md) |
| Assumptions complete; open questions blocking only | Pass (SA-RG-23 to SA-RG-33; none open) |
| Example input and output | Pass (RegisterService.md, `target_gap`) |
| Security for every entry point | Pass (register tool, Service API, Remote API) |
| Performance targets | Pass (`target_gap` and `pattern_check` locally, `target_gap` on the shared tier) |
| Active locale (en-GB) | Pass |
| Destructive schema changes | Pass (none; both steps are additive). The SQLite step was run on a new database after steps 1 and 2 and its check on parents refused both wrong rows. The PostgreSQL step has not been run; §7.25 step 5 runs it |
| `derivedFromHld` on every amendment and equal to the HLD revision | Pass (0.99.30) |
| No ADR-shaped paragraph in a spec body | Pass (the alternatives are in the ADR-151 note) |
| Every glossary term in the HLD glossary | Pass (eight terms) |
| Revision bump has a changelog line | Pass |
| Every acceptance criterion of the change request traced | Pass (all 25: links, targets, gap report, patterns, publishing and access, migration, screens and speed) |
| `make doc-ref-check` | Pass (0 dangling) |

### Gaps

None.

### Verdict

**Passed; approved by the user 2026-12-26** ("approve the drafts, then run /breakdown on the RFC"): promoted every amendment above, §7.25, the ADR-151 note and UX-A115 to Approved.

## Audit 2026-12-26 — Pictures, order, files and set-up of the register (ST-TP-3, ST-TP-4, RGS-TP-15 to RGS-TP-18, RGS-IO-1 to RGS-IO-6, RRT-TP-7, RRT-TP-8, SVC-RG-5, SVC-RG-6, DSK-RG-3 to DSK-RG-6, SM-RG-21 to SM-RG-30, SM-IB-1, EH-RG-3, DM-RG-3, SA-RG-34 to SA-RG-44, §7.26)

> derivedFromHld: 0.99.31. Decisions 134 and 135. Run by `/spec` rules; the items below are those the change touches.

| Item | Result |
|---|---|
| Every entity has a complete data model | Pass (`PatternLink`, `Block`, `Place`, `RegisterDocument`, the import and deletion types, each with limits) |
| Every action has inputs, outputs, steps and errors | Pass (RGS-TP-15 to RGS-TP-17, RGS-IO-1 to RGS-IO-6, DSK-RG-3 to DSK-RG-5) |
| No banned phrases | Pass (every added line searched) |
| At least three scenarios per amendment: happy, edge, error | Pass (all nine amendments that carry scenarios) |
| Error tables of two rows or more | Pass (RegisterService.md five, RegisterRuntime.md two, OrdinDesktop.md four) |
| Every code used has a registry row | Pass (five new in EH-RG-3) |
| Cross-component contracts stated on both sides | Pass (file and PDF commands: RGS-IO, SVC-RG-5, DSK-RG-3 to DSK-RG-5, SM-RG-28 and SM-RG-29; circle rule: RGS-TP-16 and RRT-TP-7) |
| Build order is a valid DAG | Pass (no new crate or dependency) |
| Example input and output | Pass (`target_view`; the JSON parses) |
| Security for every entry point | Pass (the file is untrusted input; nothing new for an agent but one report and one record kind) |
| Performance targets | Pass (RegisterService.md, OrdinDesktop.md DSK-RG-5, SM-RG-30) |
| Destructive changes | Pass (no schema change to released tables; deleting many is counted, confirmed and a draft) |
| Table text | Pass for SQLite (run: a link with a pattern is accepted, one without is refused). The PostgreSQL text has not been run; §7.26 step 4 runs it |
| UX guidelines | Pass (§4 menus and one main action; UX-A14, UX-A57, UX-A59; §3 amended by UX-A117) |
| `derivedFromHld` on every amendment and equal to the HLD revision | Pass (0.99.31) |
| Every glossary term in the HLD glossary | Pass (four terms) |
| Revision bump has a changelog line | Pass |
| Every point the user raised is traced | Pass (pattern SM-RG-21, SM-RG-22; Save and Cancel SM-IB-1; target SM-RG-23; trend line SM-RG-26; extra fields and team SM-RG-27; export, import, delete SM-RG-28; PDF SM-RG-29; order and grouping SM-RG-25; in every desktop DSK-RG-6) |
| `make doc-ref-check` | Pass (0 dangling) |

### Gaps

None.

### Verdict

**Passed.** Approved by the user 2026-12-26.

## Audit 2026-12-26 — LeanIX in every desktop, and the minutes settings without a workspace (DSK-LX-3, SVC-MIN-ST-1, MIN-ST-1, SM-MIN-ST-1)

| Item | Result |
|---|---|
| Every action has inputs, outputs, steps and errors | Pass (`MinutesStatusInput`; two error rows in SVC-MIN-ST-1) |
| Happy, edge and error scenarios | Pass for DSK-LX-3 (all three); SVC-MIN-ST-1 and SM-MIN-ST-1 have the happy case, which is the edge case of no workspace, and an error path; MIN-ST-1 adds no failure of its own |
| Every code used has a registry row | Pass (none new) |
| Cross-component contracts stated on both sides | Pass (`minutes.status`: MIN-ST-1, SVC-MIN-ST-1, SM-MIN-ST-1, WIRE-MIN-6) |
| `derivedFromHld` equal to the HLD revision | Pass (0.99.32) |
| Revision bump has a changelog line | Pass |

### Verdict

**Passed.** Approved by the user 2026-12-26 ("yes to both, update the specs and build").

## Audit 2026-12-26 — Named registers (ST-RG-1, RGS-NR-1 to RGS-NR-9, SVC-RG-7, SVC-RG-8, DSK-RG-7, DSK-RG-8, SM-RG-31 to SM-RG-37, EH-RG-4, DM-RG-4)

| Item | Result |
|---|---|
| Every entity has a complete data model | Pass (`RegisterAt`, `RegisterSummary`, `RegisterContents`, `WorkspaceRegisters`, `CopyWhat`, `Copied`; tables in migration 4) |
| Every action has inputs, outputs, steps and errors | Pass (RGS-NR-1 to RGS-NR-9; every variant of `RegisterAt` against every need) |
| At least three scenarios per amendment: happy, edge, error | Pass (all seven amendments that carry scenarios) |
| Error tables of two rows or more | Pass (RegisterService.md seven, ServiceApi.md two, OrdinDesktop.md two) |
| Every code used has a registry row | Pass (six new in EH-RG-4; the others are in EH-RG-1 to EH-RG-3) |
| Cross-component contracts stated on both sides | Pass (`at`: ST-RG-1, RGS-NR-2, SVC-RG-7; `adopt` and `workspace_removed`: RGS-NR-9, DSK-RG-7, DSK-RG-8; `register-first-name`: DSK-RG-7, SA-RG-54) |
| Build order is a valid DAG | Pass (no new crate or dependency) |
| Example input and output | Pass (the tool's search; the JSON parses) |
| Security for every entry point | Pass (one gate; a hidden register and a missing one give the same answer) |
| Performance targets | Pass (RegisterService.md, SM-RG rules) |
| Destructive changes | Pass (rule 12b; rollback stated; deleting a register is counted, named and confirmed) |
| Table text | Pass for SQLite: run on a copy of the sample register of 118 items and 24 planning records, and on an empty one. Every row and every body kept, integrity and references without a finding, search as before; one id in two registers accepted; a relation across registers, a second main register and a team used twice refused. Connector links, conflicts and a connected team had no rows there: §7.27 step 1 tests them |
| UX guidelines | Pass (§4 one main action and menus; UX-A14, UX-A57, UX-A59, UX-A117; §10 no meaning by place or colour alone) |
| `derivedFromHld` on every amendment and equal to the HLD revision | Pass (0.99.33) |
| Every new term in the HLD glossary | Pass (Main register, Shown register) |
| Revision bump has a changelog line | Pass |
| Every acceptance criterion of the change is traced | Pass (checked one by one, 1 to 19). One reading: "every item is marked" is a frame with the name around a drawing, and the name in each item's accessible name, tooltip and table row (SA-RG-50) |

### Gaps

None.

### Verdict

**Passed.** Approved by the user 2026-12-26.

## Audit 2026-12-26 — An agent's write changes what it sends (RGS-PU-1 to RGS-PU-7)

| Item | Result |
|---|---|
| Every entity has a complete data model | Pass (none is new; no table or wire type changes) |
| Every action has inputs, outputs, steps and errors | Pass (`upsert` and `upsert_planning`; existing item, new item, `null`, and each list and object field) |
| At least three scenarios per amendment: happy, edge, error | Pass |
| Error tables of two rows or more | Pass (five) |
| Every code used has a registry row | Pass (none is new) |
| Cross-component contracts stated on both sides | Pass (the Service API's writes are unchanged: RGS-PU-6, SVC-RG-3) |
| Build order is a valid DAG | Pass (§7.28 after §7.26 and before §7.27) |
| Example input and output | Pass (the JSON parses) |
| Security for every entry point | Pass (the route sets the actor; the person-only rules compare with the stored record) |
| Performance targets | Pass (no more rows read than today) |
| Destructive changes | Pass (none; the change removes one, the clearing of fields not sent) |
| HLD impact | Pass: none. How a known component does its job changes, not its shape: no component, interface, term or decision of the HLD is new, so its revision stays |
| `derivedFromHld` on every amendment and equal to the HLD revision | Pass (0.99.33) |

### Gaps

None.

### Verdict

**Passed.** Approved by the user 2026-12-26.

## Audit 2026-12-27 — Architecture principles (ST-AP-1, ST-AP-2, RGS-AP-1 to RGS-AP-12, RRT-AP-1 to RRT-AP-4, SVC-RG-9, SM-RG-38 to SM-RG-44, EH-RG-5, DM-RG-5)

| Item | Result |
|---|---|
| Every entity has a complete data model | Pass (`Principle`, `PrincipleAssessment`, `PrincipleException`, `AppliesTo`, `Clash`; both tables) |
| Every action has inputs, outputs, steps and errors | Pass (create, change, agree, assess, accept, delete, copy, import, resolve, report) |
| No banned phrase | Pass (searched) |
| At least three scenarios per amendment: happy, edge, error | Pass (all seven amendments that carry scenarios) |
| Error tables of two rows or more | Pass (RegisterService.md ten, RegisterRuntime.md three, ServiceApi.md two) |
| Every code used has a registry row | Pass (four new in EH-RG-5; the others are present). No source exists yet to list codes from; repeated after the build |
| Cross-component contracts stated on both sides | Pass (wording lock: RGS-AP-3, RRT-AP-2; report: RGS-AP-9, RRT-AP-4, SM-RG-40; `principles` and copying: RGS-AP-12, SVC-RG-9, SM-RG-43) |
| Build order is a valid DAG | Pass (no new crate or dependency) |
| Configuration values | Pass (none is new) |
| Assumptions complete, open questions blocking only | Pass (SA-RG-58 to SA-RG-69; none open) |
| Example input and output | Pass (the JSON parses) |
| Shared types defined once and copied into the consuming spec | Pass (ST-AP-1, copied in RegisterService.md) |
| Security for every entry point | Pass (the route sets the actor; record text is data for a model) |
| Performance targets | Pass (RGS-AP, RRT-AP, SM-RG-38 to SM-RG-44) |
| Destructive changes | Pass (rule 12a on SQLite, rollback stated; no value is lost on PostgreSQL) |
| Table text | Pass. SQLite: run on 5,000 invented rows of all seven kinds in two registers, with versions and conflicts: rows equal, integrity and references without a finding; a failure at the end left the rows as they were. PostgreSQL 18.6: run on 500 invented rows of one kind; count equal, a principle without a parent accepted, an assessment without one refused. §7.29 step 1 repeats both with every kind through the program's own migration code |
| UX guidelines | Pass (§4 one main action and menus; UX-A14, UX-A57, UX-A117; §10 no meaning by colour alone) |
| Every acceptance criterion of the change is traced | Pass (checked one by one, 1 to 21) |
| In line with decisions 140 and 141, approved after the draft | Pass after three changes: a principle is added and copied as SM-RG-50 and SM-RG-52 say, `copy` follows RGS-OR-4, and SM-RG-44 follows the switch of SM-RG-45. Migration step 5 is still free |
| No decision hidden in a spec | Pass (in the ADR-151 note of 2026-12-27) |
| `derivedFromHld` equal to the HLD revision; new terms in the glossary; changelog line | Pass (0.99.37; four terms; decision 139) |

### Gaps

None.

### Verdict

**Passed.** Approved by the user 2026-12-27.

## Audit 2026-12-27 (2) — The register's switch (RGS-SW-1 to RGS-SW-3, DSK-RG-9, DSK-RG-10, SVC-RG-10, SM-RG-45 to SM-RG-48)

| Item | Result |
|---|---|
| Every entity has a complete data model | Pass (one field in `preferences.json`; no table) |
| Every action has inputs, outputs, steps and errors | Pass (`set_enabled`, `enabled`; the setting read and changed; the start) |
| At least three scenarios per amendment: happy, edge, error | Pass |
| Error tables of two rows or more | Pass (four) |
| Every code used has a registry row | Pass (none is new: `RGS_PERMISSION`, `RGS_STORE`, `DSK_PREFERENCE_VALUE_INVALID`, `DSK_PREFERENCES_WRITE_FAILED`, `SVC_INPUT_INVALID`) |
| Cross-component contracts stated on both sides | Pass (`set_enabled`: RGS-SW-2, DSK-RG-9, DSK-RG-10; the section and key: SVC-RG-10, DSK-RG-9, SM-RG-45) |
| Build order is a valid DAG | Pass (§7.30 after §7.27; no new dependency) |
| Assumptions complete, open questions blocking only | Pass (SA-RG-70 to SA-RG-76; none open) |
| Example input and output | Pass (the JSON parses) |
| Security for every entry point | Pass (the switch only takes away; off until the program says otherwise) |
| Performance targets | Pass (no database read while off; one read of the setting for each backend) |
| Destructive changes | Pass (none; what is lost is a waiting request to publish and a half-typed form, both stated) |
| UX guidelines | Pass (§4 one main action; UX-A14; no question before a step that can be undone) |
| `derivedFromHld` equal to the HLD revision; changelog line | Pass (0.99.35; decision 140, UX-A120, the note under ADR-151 and the changelog line are in the design) |

### Gaps

None.

### Verdict

**Passed.** Approved by the user 2026-12-27.

## Audit 2026-12-27 (3) — One register for each workspace (ST-RG-2, RGS-OR-1 to RGS-OR-5, SVC-RG-11, SM-RG-49 to SM-RG-53, EH-RG-6)

| Item | Result |
|---|---|
| Every entity has a complete data model | Pass (no new table; `register_workspaces` keeps its columns, RGS-OR-3) |
| Every action has inputs, outputs, steps and errors | Pass (`set_workspace`, `copy`; both rows of `RegisterAt` against every need) |
| At least three scenarios per amendment: happy, edge, error | Pass |
| Error tables of two rows or more | Pass (RegisterService.md, ServiceApi.md, ScreensModule.md, ErrorHandling.md) |
| Every code used has a registry row | Pass (none is new; three sentences change, EH-RG-6) |
| Cross-component contracts stated on both sides | Pass (`RegisterAt`: ST-RG-2, RGS-OR-1, SVC-RG-11; `copy`: RGS-OR-4, SVC-RG-11, SM-RG-52) |
| Every approved rule that names a shown register is answered | Pass (SM-RG-31, SM-RG-33 to SM-RG-37; RGS-NR-2 to RGS-NR-6; SVC-RG-7, SVC-RG-8; EH-RG-4; SA-RG-47, SA-RG-48, SA-RG-50) |
| Build order is a valid DAG | Pass (§7.31 after §7.27 steps 1 to 7 and §7.30) |
| Assumptions complete, open questions blocking only | Pass (SA-RG-77 to SA-RG-82; none open) |
| Example input and output | Pass (the JSON parses) |
| Security for every entry point | Pass (an agent loses reach and gains none; an argument that names a register is refused) |
| Performance targets | Pass (100 elements copied in under 2 s at p95) |
| Destructive changes | Pass (only the stored choice of shown registers is deleted; no register and no item) |
| UX guidelines | Pass (§4 one main action, **Copy**; UX-A14; no question before a step that can be undone) |
| `derivedFromHld` equal to the HLD revision; changelog line | Pass (0.99.36; decision 141, UX-A121, the note under ADR-151 and the changelog line are in the design) |

### Gaps

None.

### Verdict

**Passed.** Approved by the user 2026-12-27.

## Audit 2026-12-27 — Pictures of the register and new documents (DSK-RG-11, DSK-RG-12, SVC-RG-12, SM-RG-54 to SM-RG-56; FS-ND-1 to FS-ND-3, SVC-ND-1, EH-ND-1, SM-ND-1 to SM-ND-4)

| Check | Result |
|---|---|
| Every action has inputs, outputs, steps and errors | Pass (`files.save_picture`, `files.create_document`) |
| At least three scenarios per amendment: happy, edge, error | Pass, but for DSK-RG-11 and DSK-RG-12, which share four |
| Every code used has a registry row | Pass (one is new: EH-ND-1; the others are in `error_registry/table.rs`) |
| Cross-component contracts stated on both sides | Pass (DSK-RG-12 with SVC-RG-12 and SM-RG-55; FS-ND-1 with SVC-ND-1 and SM-ND-1) |
| Build order is a valid DAG | Pass (§7.32 after §7.31; §7.33 on its own) |
| Assumptions complete, open questions blocking only | Pass (SA-RG-83 to SA-RG-85, SA-ND-1, SA-ND-2; none open) |
| Security for every entry point | Pass (both commands are Local, and no agent reaches them) |
| Destructive changes | Pass (none; nothing is overwritten) |
| UX guidelines | Pass (§4 acts in the ⋯ menu; the enlarge button is a view control like zoom; UX-A14) |
| `derivedFromHld` equal to the HLD revision; changelog line | Pass (0.99.38; decisions 142 and 143, UX-A122, UX-A123, the note under ADR-151 and the changelog line are in the design) |

### Gaps

None.

### Verdict

**Passed.** Approved by the user 2026-12-27. The sentence of `RGS_PRINCIPLE_EXCEPTION` (EH-RG-5) was reworded the same day, because EH-SEN-2 bans the word "exception".

## Audit 2026-12-28 — Functions shown in a workspace, and the architecture screens after the smoke test (WS-FN-1 to WS-FN-4, DM-WS-1, RGS-SW-4 to RGS-SW-6, DSK-FN-1, DSK-FN-2, SVC-FN-1, SVC-FN-2, EH-FN-1, SM-FN-1 to SM-FN-4, SM-RG-57 to SM-RG-61)

| Check | Result |
|---|---|
| Every action has inputs, outputs, steps and errors | Pass |
| At least three scenarios per amendment: happy, edge, error | Pass, but for DM-WS-1 and EH-FN-1, which are covered by WS-FN and DSK-FN |
| Every code used has a registry row | Pass (one is new: `WS_FUNCTION_IN_USE`, EH-FN-1) |
| Cross-component contracts stated on both sides | Pass (WS-FN with SVC-FN and DSK-FN; RGS-SW-4 with DSK-FN-1 and DSK-FN-2) |
| Every approved rule that names the register's switch is answered | Pass (RGS-SW-1 to RGS-SW-3, DSK-RG-9, DSK-RG-10, SVC-RG-10, SM-RG-45 to SM-RG-48, SM-RG-4, SM-RG-44) |
| Build order is a valid DAG | Pass (§7.34, then §7.35) |
| Security for every entry point | Pass (both commands are Local; no agent reaches them; the register tool is offered in fewer places, never more) |
| Destructive changes | Pass (two tables are added; no row is deleted; waiting publish cards are withdrawn, as today) |
| UX guidelines | Pass (§4 acts in the ⋯ menu; one main action; UX-A14) |
| `derivedFromHld` equal to the HLD revision; changelog line | Pass (0.99.39) |

### Gaps

None.

### Verdict

**Passed.** Approved by the user 2026-12-28.

## Audit 2026-12-28 — Icon buttons throughout, saved views on one page, Knowledge as one row, functions that start shown (WS-FN-5, DM-WS-2, SVC-FN-3, DSK-RG-13, DSK-FN-3, SM-IB-2, SM-FN-5, SM-KG-1 to SM-KG-3, SM-RG-62)

| Check | Result |
|---|---|
| Every action has inputs, outputs, steps and errors | Pass |
| At least three scenarios per amendment: happy, edge, error | Pass, but for DM-WS-2, which is covered by WS-FN-5 |
| Every code used has a registry row | Pass (none is new) |
| Cross-component contracts stated on both sides | Pass (WS-FN-5 with SVC-FN-3, DSK-FN-3 and SM-FN-5) |
| Build order is a valid DAG | Pass (§7.36 after §7.35) |
| Security for every entry point | Pass (no new command; hiding gives and takes no access) |
| Destructive changes | Pass (one table is made again with every row kept; the way back is stated) |
| UX guidelines | Pass (§3 as amended, UX-A126 to UX-A128) |
| `derivedFromHld` equal to the HLD revision; changelog line | Pass (0.99.40) |

### Gaps

None.

### Verdict

**Passed.** For the user's approval with the test app.

## Audit 2026-12-28 — The register shared through a repository (ST-RG-3, EH-RG-7, DM-RG-6, RGS-GS-1 to RGS-GS-17, TW-RG-1 to TW-RG-5, PSH-RG-1, SVC-RG-13, DSK-RG-14 to DSK-RG-16, SM-RG-63 to SM-RG-68)

> Branch: update of existing specs, from the user's decisions of 2026-12-28. derivedFromHld: 0.99.41 (decision 149).

| Check | Result |
|---|---|
| Every entity has a data model with types and limits | Pass (ST-RG-3; the folder in RGS-GS-2; five tables in DM-RG-6; one table in TW-RG) |
| Every action has inputs, outputs, steps and errors | Pass |
| No banned phrase in the added lines | Pass (searched) |
| At least three scenarios per amendment: happy, edge, error | Pass |
| Error tables with two rows or more | Pass |
| Every code the source emits has a registry row, counted from the source | Pass (`ordin-register` 43, `ordin-push` 39, `ordin-team-knowledge` 70; none missing). The 17 new codes are in EH-RG-7, each with its retryability |
| Cross-component contracts stated on both sides | Pass (RGS-GS with TW-RG-2, PSH-RG-1 and DSK-RG-15; TW-RG-5 with SM-RG-68; SVC-RG-13 with each owner) |
| Build order is a valid DAG | Pass (§7.37 steps 1 to 7; no new dependency between crates) |
| Configuration | Pass (no new value; three build switches change their default in DSK-RG-14: `team-memory` is off, and with it `team-workspace`) |
| Security for every entry point | Pass (all eight commands are Local and the person's own; no agent reaches them; repository content is checked data; sign-ins stay in the keychain) |
| Performance stated | Pass (RegisterService.md and TeamKnowledgeService.md, to be measured in §7.37 step 7) |
| Destructive changes and the way back | Pass (DM-RG-6 drops nothing; what it deletes is named). Its SQL was run on SQLite after steps 1 to 5 with items in every state: a connected register became unconnected with its content kept, another was unchanged, and both database checks found nothing |
| UX guidelines | Pass (§4 one main action and acts in the ⋯ menu; UX-A14; §10) |
| No hidden decision in a spec; glossary; `derivedFromHld` equal to the HLD revision; changelog line | Pass (ADR-151 note; Shared copy and Left-out item; 0.99.41) |
| References | Pass (`make doc-ref-check`, no dangling reference) |

**What only the build can show.** The times of §7.37 step 7, and how each host words the refusal of a direct change; PSH-RG-1 does not read the words.

### Gaps

None.

### Verdict

**Passed.** Approved by the user 2026-12-28.

### Addition of 2026-12-28 — tidying the copies, and a correction (TW-TD-1 to TW-TD-3, TW-RG-1)

- **Defect found and put right:** TW-RG-1 relied on one copy and one lock for each repository (§J). The code keeps one for each team workspace, and §J is not built. TW-RG-1, its scenario and SA-RG-98 now say what is there.
- **TW-TD-1 to TW-TD-3:** trigger, steps, failures, log and scenarios are stated; every step was run through `git2` 0.21.0 on Linux and Windows but for a fetch during the tidying, stopping half-way, a full disk and the lock, which are for the build to prove. No table, no code for the person and no design rule changes, so the design revision stays 0.99.41.
- **Gaps:** none. **Verdict: passed.** Approved by the user 2026-12-28.

### Addition of 2026-12-28 — the folder of a register (RGS-GS-4, TW-RG-2)

- **Defect found and put right:** an address without a folder could mean a register at the top of a repository, a place that ST-RG-3 cannot write down. By the user's decision of 2026-12-28 a register is always in a folder named `architecture-register`. RGS-GS-4 point 1 and TW-RG-2 point 1 say so, with a scenario.
- **Amended the same day:** sharing a register takes a repository's own address only, as sharing a workspace does (SM-TW-RA-2). RGS-GS-4 point 1, TW-RG-2 point 1, SM-RG-63 point 2, SA-RG-86 and the sentence of `RGS_SHARED_ADDRESS` say so.
- **Gaps:** none. **Verdict: passed.**

### Addition of 2026-12-28 — principles easier to find (SM-RG-69, SM-RG-70)

- Trigger, place, order, what is left out, both tiers, the failure and the scenarios are stated. No table, command, code for the person or design rule changes, so the design revision stays the same.
- **Gaps:** none. **Verdict: passed.** The wording and look are for the user's approval with the test app.

## Audit of 2026-12-28 — Gaps, tickets and regrouping (revision 0.99.42, ADR-153)

> **derivedFromHld:** 0.99.42. Scope: the amendments named SI-GR, AB-TK, AB-GR, AB-EX, CHK-GR, AM-GR, CAT-GR, PKG-GR, PRJ-TK, OH-GR, OH-DIR-3, OH-WD-1, SVC-GR, SM-GR, SM-WD-1, D-GR, EH-GR, DM-GR, SA-GR and playbook §7.39.

| Item | Result |
|---|---|
| Data models with types and limits | Pass — tickets, regroup_workflows, si_problems, si_gaps, si_run_counts, si_suggestions, four added columns |
| Inputs, outputs, steps and errors of every action | Pass |
| No banned phrase | Pass (searched) |
| Three or more scenarios and two or more error rows for each component | Pass; AM-GR, OH-DIR and SVC-GR use existing codes |
| Every code in the registry and in the retryability column | Pass after a fix — 11 new codes (EH-GR-1), and 12 of Self Improvement that the registry had lacked since ADR-127 (EH-GR-2). `CAT_LOCAL_AGENT_INVALID`, an older code, is in the registry of the code but not in ErrorHandling.md; it is left as found. Stop reasons are states, not codes |
| Both sides of every interaction | Pass — listed as counterparts in each section |
| Build order without a loop | Pass — Self Improvement moves after the Authoring Service; signals go through the journal; tickets and test runs through ports |
| Settings and variables | Pass — no variable added; one range corrected |
| Assumptions, open questions | Pass — SA-GR-01 to SA-GR-10; none blocking |
| Security of every entry | Pass — screens only; tickets are data; three grouping rules without waiver |
| Speed | Pass |
| Destructive schema change | None |
| Pins and changelog | Pass — 0.99.42 in every section and in 99-changelog.md |
| New terms in the glossary | Pass — six |

**Defects found in approved specs and put right:** the marker line of a report was written in two ways (SelfImprovement.md step 12, ProjectService.md PRJ-SI-1); the range of *Keep records for* differed between SelfImprovement.md and ScreensModule.md SM-SI-1; a list of agents that changes during a conversation can lose the last ones (OH-DIR-3; found by reading, not reproduced).

**What only the build can show.** The answers to playbook §7.39 step 1, and whether Ordin passes the evaluation of causes.

**Gaps:** none. **Verdict: passed.** Approved by the user 2026-12-28.

## Audit of 2026-12-30 — Import from LeanIX (revision 0.99.46, ADR-154)

> **derivedFromHld:** 0.99.46. Scope: LeanixImport.md and the amendments named RGS-CI, LXA-BR, SVC-CI, DSK-CI, SM-CI, ARCH-CI, EH-CI, DM-CI, SA-CI and playbook §7.40.

| Item | Result |
|---|---|
| Data models with types and limits | Pass — one added column (DM-CI-1); the shapes of LXI, LXA-BR and RGS-CI-1 to RGS-CI-9 with their limits |
| Inputs, outputs, steps and errors of every action | Pass |
| No banned phrase | Pass (searched) |
| Three or more scenarios and two or more error rows for each component | Pass |
| Every code in the registry and in the retryability column | Pass — 5 new codes (EH-CI-1). Nothing is built yet, so the codes were listed from the rules of the specs; the `RGS_`, `LEANIX_` and `SVC_` codes they name were each looked up in ErrorHandling.md |
| Both sides of every interaction | Pass — listed as counterparts in each section |
| Build order without a loop | Pass — phase 6 on phases 2 and 5; no existing crate gains an edge |
| Settings and variables | Pass — none added |
| Each spec stands alone | Pass — LeanixImport.md copies the shapes it uses |
| Assumptions, open questions | Pass — SA-CI-01 to SA-CI-10; none blocking |
| Examples | Pass — LeanixImport.md and RGS-CI |
| Security of every entry | Pass — the person's commands only; text from LeanIX is data; reads only |
| Speed | Pass — 10 s for the preview and 10 s for the import at 5,000 elements and 20,000 relations |
| Locale | Pass |
| Destructive schema change | None |
| Decisions in the design, not in a spec | Pass — ADR-154 |
| Pins and changelog | Pass — 0.99.46 in every section and in 99-changelog.md |
| New terms in the glossary | Pass — two |

**Compared with the code.** Relation directions, value names, draft states and the worked-out id were read in `crates/ordin-types/src/domain/register.rs`, `crates/ordin-types/src/domain/register/rules.rs` and `crates/ordin-register/src/store.rs`. The defects listed in RGS-CI were found by reading, not by running.

**What only a real workspace can show.** SA-CI-03 to SA-CI-06, answered by playbook §7.40 step 7. Each has a way out that writes nothing wrong.

**Gaps:** none. **Verdict: passed.** Approved by the user 2026-12-30.
