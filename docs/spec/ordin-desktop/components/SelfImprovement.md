# SPEC: Self Improvement

> **Spec set:** `ordin-desktop` · **Phase:** 3 — Component spec · **Status:** Approved (ADR-127; design approved by the user 2026-02-24, "approve all, go with your recommendations"; Phase 6 audit passed 2026-02-24; Approved by the user 2026-02-24, "approve the spec")
> **Mode:** greenfield
> **derivedFromHld:** 0.77.0
> **Crate:** `ordin-self-improvement` (new) · **Build phase:** 8 · **Programs:** D P
> **Dependencies:** Shared types, Journal, Settings Store, Package Catalogue, Project Service, Approval Service, Memory Service (`check_content` only), Crew Orchestrator (check verdicts), Ordin Host (check verdicts, OH-SI-1; drafting, OH-SI-2)

## Table of contents

Purpose · Approach · Shared Context · Public Interface · Internal Logic · Data Model · Error Table · Acceptance Criteria · Performance, Security, Observability · Gaps

## Purpose

Self Improvement keeps the **self-improvement memory**: a global record, one per person's ordin, of how ordin's agents work. It holds lessons, the recurring problem each addresses, what each was expected to fix, and what it fixed. It turns well-supported lessons into **suggestions** the person accepts, edits or declines. An accepted suggestion becomes an **improvement report**, raised as an issue in the agent's repository, or (only with the person's second opt-in) a **trial** of the change on this computer, which ends in a report or a reset to the repository's version. The feature is off by default (G50, ADR-127).

## Approach

A separate store with its own tables, owned by this crate, not a scope inside the Memory Service. Self-improvement records are a different kind from workspace facts: global, never shown in a workspace's memory, and holding no content from the person's work. A shared store would need a scope that crosses every workspace's isolation rule (`11-ux-guidelines.md:465`). Scoring reads the check verdicts Ordin already gives (ADR-036) and the person's verdicts. It never asks a model to grade its own change. Rejected: keeping lessons as `fact_class` facts in workspace memory, which would break workspace isolation and mix work content with behaviour records. Rejected: running candidate changes automatically, which spends the person's plan on experiments (G26).

## Shared Context

Copied from 2C and the owning specs (rule S3):

```rust
// ordin-types (2C domain)
pub struct AgentInstanceId(Uuid);   // an installed agent instance
pub struct RunId(Uuid);
pub struct WorkspaceId(Uuid);
pub struct ApprovalId(Uuid);
pub struct Timestamp(/* RFC 3339, UTC, millisecond precision */);

// harness values stored by Setup and Package Catalogue
// (crates/ordin-setup/src/sql/sqlite_v1.sql:6; crates/ordin-package-catalogue/src/sql/sqlite_v1.sql:23)
pub enum Harness { ClaudeCode, CopilotCli }   // stored 'claude_code' | 'copilot_cli'

// Crew check verdict (OrdinHost.md:1106, `decide(kind: "check", verdict)`)
pub enum CheckVerdict { CarryOn, Shortfall }
```

Settings keys (owned by Settings Store; added by ADR-127):

| Key | Type | Default | Meaning |
|---|---|---|---|
| `self_improvement.enabled` | bool | `false` | The feature is on |
| `self_improvement.local_trials` | bool | `false` | **Try changes on this computer first** |
| `self_improvement.suggestions_per_week` | u8, 0–7 | `2` | Upper limit on suggestion cards per person per rolling 7 days |
| `self_improvement.raise_issues` | bool | `true` | Suggestions may become issues in agent repositories |
| `self_improvement.watch_for_worse` | bool | `true` | Watch other work after a change |
| `self_improvement.ask_verdict` | bool | `false` | Ask the person's verdict after each run of an agent with a lesson in play |
| `self_improvement.keep_days` | u16, 30–730 | `365` | Records untouched this long are removed by the retention sweep |

## Public Interface

```rust
pub struct SelfImprovement { /* private */ }

impl SelfImprovement {
    pub async fn start(deps: SelfImprovementDeps) -> Result<Self, SelfImprovementError>;

    // ---- the switch (Settings › Self improvement)
    pub async fn status(&self) -> SelfImprovementStatus;
    /// Takes effect only with `confirmed = true` (SI-3); an upgrade never calls it.
    pub async fn set_enabled(&self, on: bool, confirmed: bool) -> Result<SelfImprovementStatus, SelfImprovementError>;
    pub async fn set_local_trials(&self, on: bool, confirmed: bool) -> Result<SelfImprovementStatus, SelfImprovementError>;

    // ---- evidence in (no-ops returning Ok(()) while disabled)
    pub async fn record_outcome(&self, outcome: RunOutcome) -> Result<(), SelfImprovementError>;
    pub async fn record_verdict(&self, run_id: RunId, verdict: PersonVerdict) -> Result<(), SelfImprovementError>;

    // ---- the person's view (Settings › Self improvement)
    pub async fn list_problems(&self, cursor: Option<Cursor>) -> Result<Page<ProblemView>, SelfImprovementError>;
    pub async fn problem(&self, id: ProblemId) -> Result<ProblemDetail, SelfImprovementError>;
    pub async fn rename_problem(&self, id: ProblemId, name: &str) -> Result<ProblemView, SelfImprovementError>;
    pub async fn merge_problems(&self, keep: ProblemId, into_it: ProblemId) -> Result<ProblemView, SelfImprovementError>;
    pub async fn forget_problem(&self, id: ProblemId) -> Result<u32, SelfImprovementError>;
    pub async fn count_all(&self) -> Result<RecordCounts, SelfImprovementError>;
    pub async fn forget_all(&self, confirmed_count: u32) -> Result<u32, SelfImprovementError>;

    // ---- suggestions and their outcome
    pub async fn pending_suggestions(&self) -> Result<Vec<SuggestionView>, SelfImprovementError>;
    pub async fn decide_suggestion(&self, id: SuggestionId, decision: SuggestionDecision) -> Result<SuggestionView, SelfImprovementError>;
    pub async fn back_to_original(&self, agent: AgentInstanceId) -> Result<(), SelfImprovementError>;

    // ---- recall for sessions (MCP tool `self_improvement.lessons`, read-only)
    pub async fn lessons_for(&self, ctx: LessonContext) -> Result<Vec<LessonView>, SelfImprovementError>;
}

pub struct RunOutcome {
    pub run_id: RunId,
    pub agent: AgentInstanceId,
    pub harness: Harness,
    pub model: String,            // 1–200 chars; the configured model text, e.g. "provider:model-a"
    pub kind_of_work: String,     // 1–120 chars: "<agent display name> · <task name or \"conversation\">"
    pub workspace: WorkspaceId,   // a label only (never a scope)
    pub verdict: CheckVerdict,
    pub lessons_in_play: Vec<LessonId>,
    pub shortfall_summary: Option<String>, // 1–300 chars; behaviour only, see SI-4
}

pub enum PersonVerdict { WentWell, WentBadly }
pub enum SuggestionDecision { RaiseIssue, TryHere, Edit { change: String }, Decline }

pub struct SelfImprovementStatus {
    pub enabled: bool,
    pub local_trials: bool,
    pub agents_changed_here: Vec<AgentInstanceId>,
}
```

Service API commands (group `self_improvement`): `status`, `set_enabled`, `set_local_trials`, `list_problems`, `problem`, `rename_problem`, `merge_problems`, `forget_problem`, `count_all`, `forget_all`, `pending_suggestions`, `decide_suggestion`, `back_to_original`, `record_verdict`. Event kinds: `self_improvement_changed`, `suggestion_ready`, `trial_ended`.

### Example

```json
{"command":"self_improvement.decide_suggestion","input":{"suggestion_id":"0193b1aa-0c1d-7e2f-8a3b-4c5d6e7f8091","decision":{"kind":"raise_issue"}}}
```
```json
{"suggestion_id":"0193b1aa-0c1d-7e2f-8a3b-4c5d6e7f8091","state":"awaiting_approval","approval_id":"0193b1ab-1111-7222-8333-444455556666",
 "card":{"change":"Before saying a report is finished, check every section the request named is present.",
         "why":"In report tasks the work stopped early 7 times in 11 runs; this lesson helped in 4 of 6 runs it was used.",
         "expects_to_fix":"Reports ending before every requested section is written.",
         "size":"One added instruction, 28 words.","could_affect":"Every task this agent does that ends in a document."}}
```

## Internal Logic

1. **Start.** Open the tables (Data Model) in the desktop datastore through the Journal's datastore handle. Read `self_improvement.enabled`. Subscribe to Journal events `run_state_changed` and `run_checked` (OrdinHost.md OH-SI-1, which carries the check verdict for single runs and for crew members alike). Errors: datastore unavailable → `SI_STORE_UNAVAILABLE`, start fails and the program logs it; ordin runs on without the feature.
2. **Disabled behaviour.** While `enabled = false`, every evidence call returns `Ok(())` without writing, `pending_suggestions` returns empty, and `lessons_for` returns empty. Nothing is logged except `self_improvement.ignored { reason: "disabled" }` at debug level.
3. **Turning on (SI-3).** `set_enabled(true, false)` returns `SI_CONFIRM_REQUIRED` with the plain-language text of what will be recorded. `set_enabled(true, true)` writes the setting, journals `self_improvement_enabled` (no content) and emits `self_improvement_changed`. `set_local_trials(true, …)` works the same way, with the risks text: the agent differs from its repository, an update replaces the change, keeping it means maintaining one's own repository. It needs `enabled = true`, otherwise `SI_DISABLED`.
4. **Recording an outcome (SI-4).** On a finished run of an agent: build `RunOutcome`. Refuse any `shortfall_summary` that contains a workspace file name, thing name or quoted statement (the redaction check: Memory Service `Service::check_content`, 2C wire, must return `personal_data: None` and `instruction_like: false`, and the text must contain none of the workspace's file names or thing names). When the check finds one, drop the summary, keep the counts, and log `self_improvement.summary_dropped`. For each lesson in play, add one row to `si_lesson_results` with `source = 'check'`. When no lesson was in play and the verdict is `Shortfall`, match `shortfall_summary` to an open problem with the same agent and kind of work. A match adds an occurrence; no match opens a new problem only after the third occurrence of similar shortfalls within 30 days (a single bad run never creates one).
5. **The person's verdict (SI-5).** `record_verdict` writes a row with `source = 'person'`. When a person's verdict and a check verdict for the same run and lesson disagree, the lesson's score uses the person's verdict, and the lesson shows "you and Ordin disagreed on N runs".
6. **Scoring.** For a lesson: `helped` = runs where it was in play and the deciding verdict was good; `not_helped` = the rest. "Clearly better" means at least 5 runs in play, a success rate at least 20 percentage points above the same agent's rate on the same kind of work in the 30 days before the lesson, and no fall of more than 10 points on other kinds of work.
7. **Model and kind-of-work marks (Part 1).** `lessons_for(ctx)` ranks lessons first by matching agent, then same kind of work, then same model and harness, then score. A lesson learned with a different model text than `ctx.model` carries `worth_checking = true` until it scores again under the current model.
8. **Suggesting (SI-8).** Once a day and after each new problem occurrence: for each problem with at least 3 occurrences and no open suggestion, draft one change. The draft comes from Ordin's session through the `self_improvement.draft_change` internal request, which returns `change`, `why`, `expects_to_fix`, `size` and `could_affect`, each 1–500 characters. Refuse the draft when any field fails the redaction check (`SI_DRAFT_REFUSED`, logged; retried on the next occurrence). Respect `suggestions_per_week`. Store the suggestion and emit `suggestion_ready`; the Screens show it in *Needs you*.
9. **Deciding a suggestion.**
   - `RaiseIssue` (needs `raise_issues = true`, else `SI_ISSUES_OFF`): build the improvement report (step 12), then ask the Approval Service for an approval card. On approval, call Project Service `find_issue` with the report's fingerprint: an existing open issue gets `comment_issue` with the new evidence counts; otherwise `open_issue` is called. Store the issue URL and journal `improvement_reported`.
   - `TryHere` (needs `local_trials = true`, else `SI_TRIALS_OFF`): call Package Catalogue `apply_local_change(agent, change)` (PKG-SI-1). On success, record a trial with `runs_target = 5` and emit `self_improvement_changed`.
   - `Edit` replaces `change` (1–500 characters, redaction check), then shows the card again.
   - `Decline` closes the suggestion; the same problem can produce a new suggestion only after 3 more occurrences.
10. **Trial end (SI-10).** After `runs_target` runs, or as soon as other kinds of work fall by more than 10 points (when `watch_for_worse`), score the trial:
    - Clearly better: emit `trial_ended { result: "better" }`, and the card offers **Raise an issue** (step 9).
    - Otherwise: emit `trial_ended { result: "not_better" }`, and the card's main action is **Back to the original**.
    The attempt and its counts stay under its problem either way.
11. **Back to the original.** Call Package Catalogue `reset_to_installed(agent)` (PKG-SI-2), close any open trial for the agent as `reset`, and emit `self_improvement_changed`. Turning the feature off calls this for every agent in `agents_changed_here`, then stops all recording.
12. **Improvement report.** The report holds the change text, `why`, `expects_to_fix`, the counts (runs, helped, not helped, other-work change in points), the harness, the model text, and the kind of work. It never holds statement text, file names, thing names, workspace names or conversation text. The fingerprint is SHA-256 over the agent's repository, part path and normalised change text, included in the issue body as `ordin-improvement: <hex>`.
13. **Retention.** Daily: remove problems, lessons, results and closed suggestions untouched for `keep_days`. Open trials are never removed.
14. **Updates from the repository.** On Package Catalogue's `agent_update_available` for an agent with an open trial, the update card text includes "Accepting replaces the change you are trying". Accepting it closes the trial as `replaced`. Nothing is merged.

## Data Model

SQLite in the desktop datastore (Postgres for the personal server, same shape; migration files `sqlite_self_improvement.sql`, `postgres_self_improvement.sql`). New tables only; no existing table changes. Rollback: drop the five tables. This loses only self-improvement records.

```sql
-- spec: ordin-desktop/components/SelfImprovement#SI-DM-1
CREATE TABLE si_problems (
    id            TEXT PRIMARY KEY,
    agent_id      TEXT NOT NULL,              -- AgentInstanceId; a label
    name          TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    kind_of_work  TEXT NOT NULL CHECK (length(kind_of_work) BETWEEN 1 AND 120),
    occurrences   INTEGER NOT NULL DEFAULT 0 CHECK (occurrences >= 0),
    merged_into   TEXT REFERENCES si_problems(id),
    created_at    TEXT NOT NULL,
    touched_at    TEXT NOT NULL
);
CREATE TABLE si_lessons (
    id              TEXT PRIMARY KEY,
    problem_id      TEXT NOT NULL REFERENCES si_problems(id) ON DELETE CASCADE,
    change_text     TEXT NOT NULL CHECK (length(change_text) BETWEEN 1 AND 500),
    why             TEXT NOT NULL CHECK (length(why) BETWEEN 1 AND 500),
    expects_to_fix  TEXT NOT NULL CHECK (length(expects_to_fix) BETWEEN 1 AND 500),
    harness         TEXT NOT NULL CHECK (harness IN ('claude_code','copilot_cli')),
    model           TEXT NOT NULL CHECK (length(model) BETWEEN 1 AND 200),
    kind_of_work    TEXT NOT NULL CHECK (length(kind_of_work) BETWEEN 1 AND 120),
    from_workspace  TEXT,                       -- WorkspaceId label; never used as a scope
    state           TEXT NOT NULL CHECK (state IN ('suggested','reported','on_trial','kept_here','reset','replaced','declined','retired')),
    created_at      TEXT NOT NULL,
    touched_at      TEXT NOT NULL
);
CREATE TABLE si_lesson_results (
    lesson_id  TEXT NOT NULL REFERENCES si_lessons(id) ON DELETE CASCADE,
    run_id     TEXT NOT NULL,
    source     TEXT NOT NULL CHECK (source IN ('check','person')),
    good       INTEGER NOT NULL CHECK (good IN (0,1)),
    model      TEXT NOT NULL,
    at         TEXT NOT NULL,
    PRIMARY KEY (lesson_id, run_id, source)
);
CREATE TABLE si_suggestions (
    id           TEXT PRIMARY KEY,
    lesson_id    TEXT NOT NULL REFERENCES si_lessons(id) ON DELETE CASCADE,
    state        TEXT NOT NULL CHECK (state IN ('waiting','awaiting_approval','reported','on_trial','declined','failed')),
    approval_id  TEXT,
    issue_url    TEXT CHECK (issue_url IS NULL OR length(issue_url) BETWEEN 1 AND 2048),
    fingerprint  TEXT NOT NULL CHECK (length(fingerprint) = 64),
    created_at   TEXT NOT NULL,
    decided_at   TEXT
);
CREATE TABLE si_trials (
    lesson_id    TEXT PRIMARY KEY REFERENCES si_lessons(id) ON DELETE CASCADE,
    agent_id     TEXT NOT NULL,
    runs_target  INTEGER NOT NULL CHECK (runs_target BETWEEN 3 AND 20),
    runs_done    INTEGER NOT NULL DEFAULT 0,
    result       TEXT CHECK (result IS NULL OR result IN ('better','not_better','reset','replaced')),
    started_at   TEXT NOT NULL,
    ended_at     TEXT
);
CREATE INDEX si_lessons_by_problem ON si_lessons(problem_id, state);
CREATE INDEX si_results_by_run ON si_lesson_results(run_id);
CREATE UNIQUE INDEX si_one_open_trial_per_agent ON si_trials(agent_id) WHERE ended_at IS NULL;
```

## Error Table

| Condition | Code | Outcome |
|---|---|---|
| Datastore unavailable at start | `SI_STORE_UNAVAILABLE` | Feature unavailable; Settings shows "Self improvement could not start"; ordin otherwise runs |
| Call that needs the feature while it is off | `SI_DISABLED` | Refused; nothing written |
| Turning on without confirmation | `SI_CONFIRM_REQUIRED` | Returns the confirmation text; nothing changes |
| **Raise an issue** while `raise_issues` is off | `SI_ISSUES_OFF` | Refused; card offers the setting |
| **Try it here** while local trials are off | `SI_TRIALS_OFF` | Refused; card offers the setting with its risks |
| A second trial for an agent with one open | `SI_TRIAL_OPEN` | Refused; names the open trial |
| A drafted change or edit fails the redaction check | `SI_DRAFT_REFUSED` | Suggestion not shown, or the edit refused with "remove names from your work" |
| No sign-in for the repository's host, issues turned off, or GitLab host | `SI_ISSUE_UNAVAILABLE` | Report kept under the problem with the reason; card says why |
| Project Service request fails (network, 5xx) | `SI_ISSUE_FAILED` | Suggestion state `failed`; retry offered; at most 3 automatic retries with exponential backoff from 2 s, jitter ±20 % |
| Package Catalogue refuses the local change (check fails) | `SI_TRIAL_REFUSED` | No change applied; the Checker's plain reason shown |
| Reset to the installed version fails | `SI_RESET_FAILED` | Agent left as it was and marked; retry offered; logged with the Package Catalogue code |
| Unknown problem, suggestion or lesson id | `SI_NOT_FOUND` | Refused |
| `forget_all` count differs from current count | `SI_COUNT_CHANGED` | Refused; the person sees the new count |
| Name or text outside its length bounds | `SI_INPUT_INVALID` | Refused |

## Acceptance Criteria (Gherkin)

```gherkin
Feature: Self Improvement

  Scenario: Off by default
    Given a new installation of ordin
    When the person opens Settings › Self improvement
    Then the feature shows as off
    And after 10 finished runs no row exists in si_problems, si_lessons or si_lesson_results

  Scenario: Turning on needs confirmation
    When the screens call set_enabled(true, false)
    Then the result is SI_CONFIRM_REQUIRED with the text of what will be recorded
    And self_improvement.enabled is still false

  Scenario: A single bad run never creates a problem
    Given the feature is on
    When one run of agent A ends with verdict Shortfall
    Then si_problems holds no row for agent A

  Scenario: The person's verdict overrides the check
    Given lesson L was in play in run R and the check verdict was CarryOn
    When the person records WentBadly for run R
    Then L's score counts run R as not helped
    And L shows that the person and Ordin disagreed on 1 run

  Scenario: Lessons learned with another model are worth checking
    Given lesson L was learned with model "provider:model-a"
    When lessons_for is called with model "provider:model-b"
    Then L is returned with worth_checking = true
    And L ranks below an otherwise equal lesson learned with "provider:model-b"

  Scenario: Global, not per workspace
    Given lesson L was learned in workspace W1
    When lessons_for is called for the same agent and kind of work in workspace W2
    Then L is returned with from_workspace W1
    And L never appears in W1's or W2's What Ordin remembers

  Scenario: Raising an issue that already exists adds a comment
    Given an open issue carries the fingerprint of suggestion S
    When the person approves Raise an issue for S
    Then Project Service comment_issue is called with the counts
    And open_issue is not called

  Scenario: Local trial needs its own switch
    Given the feature is on and local trials are off
    When decide_suggestion is called with TryHere
    Then the result is SI_TRIALS_OFF and the agent is unchanged

  Scenario: A trial that does not help offers the original
    Given a trial of 5 runs whose success rate rose by 5 points
    When the fifth run ends
    Then trial_ended has result not_better
    And the card's main action is Back to the original

  Scenario: Turning off resets changed agents
    Given agent A has an open trial
    When the person turns the feature off
    Then Package Catalogue reset_to_installed is called for agent A
    And the records are kept

  Scenario: Issue raising fails without a sign-in
    Given the agent's repository is on a host with no sign-in
    When the person approves Raise an issue
    Then the result is SI_ISSUE_UNAVAILABLE and the report is kept under its problem
```

## Performance, Security, Observability

- **Performance:** `record_outcome` < 20 ms p95 on the reference laptop. `lessons_for` < 30 ms p95 with 5,000 lessons. Suggestion drafting runs in the background, once a day at most per problem, and never while the person waits.
- **Security:** no work content in any record or report (SI-4, step 12); redaction check on every text field written; issues are raised only with the person's own sign-in, after an approval card; local trials go through the Checker like any install; all Service API commands are callable by the desktop's own screens only (in-process authentication).
- **Observability:** logs `self_improvement.outcome_recorded {agent_id, verdict}`, `.suggestion_ready {problem_id}`, `.issue_raised {host}` (no URL), `.trial_started/ended {agent_id, result}`, `.reset {agent_id}`; metrics `si_suggestions_total{decision}`, `si_trials_total{result}`; span `self_improvement.record_outcome`.

## Gaps

None. Resolved in the same pass (2026-02-24, user decision "approve all, go with your recommendations"):

- The single-run check verdict: Ordin Host amendment OH-SI-1 records journal event `run_checked {run_id, agent_id, task, verdict: carry_on|shortfall, reason}` when Ordin checks a delegated run's result, the same verdicts as a crew's `decide(kind: "check")` (`OrdinHost.md:1106`).
- Kind of work (decided): `<agent display name> · <task name or "conversation">`.
- Thresholds (decided): 3 similar shortfalls in 30 days open a problem; a trial and "clearly better" need 5 runs; at least 20 percentage points better; no fall of more than 10 points elsewhere.
- Issue methods: Project Service amendment PRJ-SI-1.
- Local change and reset: Package Catalogue amendments PKG-SI-1 and PKG-SI-2.
- Redaction: Memory Service `Service::check_content` (2C wire, verified), plus this component's own file-name and thing-name check; no new shared type.
- Drafting: Ordin Host amendment OH-SI-2 adds the internal request `self_improvement.draft_change`.
