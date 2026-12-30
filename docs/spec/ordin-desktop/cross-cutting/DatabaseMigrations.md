# SPEC: Database Migrations

> **Spec set:** ordin-desktop · **Phase:** 4 — Cross-cutting · **Status:** Approved (user, January 2026; Phase 6 passed) · amended January 2026 (ADR-106; promoted to Approved by the user January 2026) · amended January 2026 (ADR-108; promoted to Approved by the user January 2026) · amended January 2026 (ADR-109; promoted to Approved by the user January 2026) · amended January 2026 (ADR-110; promoted to Approved by the user January 2026) · amended January 2026 (ADR-115) · **Mode:** greenfield · **derivedFromHld:** 0.92.0 · amended January 2026 (ADR-111; promoted to Approved by the user January 2026) · amended January 2026 (ADR-112, ADR-113; promoted to Approved by the user January 2026) · amended January 2026 (`starter_agent_offers`, PackageCatalogue.md PKG-DOC-2; Approved by the user January 2026)
> **Implemented in:** `ordin-journal` (`MigrationRegistry`, `ModuleMigrations`, `MigrationStep`, `ApplyMode`, `MigrationReport`, table `schema_migrations`); each table-owning crate supplies its own steps; the two programs (`apps/desktop`, `apps/server`) register and apply them.

## Table of contents

- [Purpose](#purpose)
- [Approach](#approach)
- [Applicability by program](#applicability-by-program)
- [Shared Context](#shared-context)
- [Public Interface](#public-interface)
- [Internal Logic](#internal-logic)
- [Data Model](#data-model)
- [Error Table](#error-table)
- [Acceptance Criteria (Gherkin)](#acceptance-criteria-gherkin)
- [Performance, Security, Observability](#performance-security-observability)
- [Modules that register migrations](#modules-that-register-migrations)
- [Defects found while compiling this spec](#defects-found-while-compiling-this-spec)
- [Gaps](#gaps)

## Purpose

Fixes one rule for every schema change in ordin: how a module declares its tables' migrations, how they are numbered, when they run, what is copied before they run, what happens when a database is newer than the program, and how PostgreSQL is migrated in the agent profile's scaled shape. Every module owns its own tables (2B-1 rule 5; ADR-096 item 1) but no module migrates its own tables on its own; the Journal's registry applies all of them in one transaction (07 — *Migrations*; SA-XC-07).

## Approach

One registry in the datastore-owning crate (`ordin-journal`), fed by each table owner's `migrations() -> ModuleMigrations`: plain `(version, description, SQL)` tuples per engine, applied by ordin's own loop over `sqlx::raw_sql` inside one transaction, with a bookkeeping table `schema_migrations` keyed by (module, version) and a SHA-256 checksum per step. Forward-only; rollback is restoring the backup copy taken immediately before. Rejected: `sqlx::migrate::Migrator` per crate, because each would keep its own `_sqlx_migrations` table and could not be applied in one transaction across modules (Journal spec, reconciliation R3: "not `sqlx::migrate::Migrator`"); down migrations, because a desktop cannot be relied on to run them and the backup copy restores the exact earlier state.

## Applicability by program

| Program | Applies | How | Source |
|---|---|---|---|
| Desktop (D) | Yes | At every start, before any module that owns tables is constructed: `Datastore::open` (SQLite `<data root>/journal.db`) → `register` every module → `apply(ApplyMode::ApplyPending)` → `Journal::start`. Backup copy before any pending step. | SA-XC-07; OrdinDesktop.md wiring row 3.1 |
| Personal server (P) | Yes | As the desktop, at `ordin-server start`; a database newer than the program stops it with exit status 78. | SA-XC-07; OrdinServer.md |
| Agent profile (A), single shape | Yes | As the personal server (SQLite under `ORDIN_DATA_DIR`), at `agent start` and `agent db apply`. | SA-XC-07; OrdinServer.md |
| Agent profile (A), scaled shape | Yes | PostgreSQL. Only the schema command `ordin-server agent db apply` applies steps (`ApplyMode::ApplyPending`), run by the Helm chart as a Job annotated `helm.sh/hook: pre-install,pre-upgrade` before a release's instances start. Instances call `apply(ApplyMode::CheckOnly)` and stop, never reporting ready, while anything is pending. Within one minor line a change only adds. No backup copy is made by ordin: the operator's database backup applies, and running the schema command is the operator's action (sql-safety layer rule: migrations against shared databases are user actions). | SA-XC-07; ADR-098 item 5; OrdinServer.md Helm values |

## Shared Context

Copied from the Journal and Artefact Store spec (*Migration registry*), unchanged:

```rust
/// (version, description, SQL). Versions start at 1 and increase by exactly 1 within a module.
pub type MigrationStep = (i64, &'static str, &'static str);

pub struct ModuleMigrations {
    /// `[a-z][a-z0-9_]{1,40}`: the crate name without `ordin-`, hyphens as underscores
    /// (for example `journal`, `organisation_profile`, `identity`).
    pub module: &'static str,
    pub sqlite: &'static [MigrationStep],
    /// Empty for a module that has no tables in the scaled shape.
    pub postgres: &'static [MigrationStep],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyMode {
    /// Desktop, personal server, single shape, and the scaled shape's schema command.
    ApplyPending,
    /// Scaled-shape instances: refuse to start when anything is pending (ADR-098 item 5).
    CheckOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationReport {
    pub applied: Vec<(String, i64)>,     // (module, version) applied by this call, in order
    pub backup_file: Option<std::path::PathBuf>,
}

pub struct MigrationRegistry { /* private */ }

impl MigrationRegistry {
    pub fn new() -> Self;
    /// Fails with JRNL_MIGRATION_DUPLICATE when the module is already registered or its
    /// versions are not 1, 2, 3, … without gaps.
    pub fn register(&mut self, migrations: ModuleMigrations) -> Result<(), JournalError>;
    pub async fn apply(&self, store: &Datastore, mode: ApplyMode) -> Result<MigrationReport, JournalError>;
}

/// This crate's own migrations; the program registers them first.
pub const MIGRATIONS: ModuleMigrations;

// JournalError variants used here
#[error("JRNL_SCHEMA_NEWER")] SchemaNewer { module: String, found: i64, known: i64 },
#[error("JRNL_SCHEMA_BEHIND")] SchemaBehind { pending: Vec<(String, i64)> },
#[error("JRNL_MIGRATION_DUPLICATE")] MigrationDuplicate { module: String },
#[error("JRNL_MIGRATION_CHANGED")] MigrationChanged { module: String, version: i64 },
#[error("JRNL_MIGRATION_FAILED")] MigrationFailed { module: String, version: i64 },
#[error("JRNL_BACKUP_FAILED")] BackupFailed,
```

Constants (Journal spec): backup copy `<application data root>/backups/journal-<YYYYMMDDTHHMMSSZ>.db`, newest 2 kept; PostgreSQL advisory lock key `7243100001`.

## Public Interface

Two forms of export, one per kind of table owner (Journal spec, *Called by*; OrdinDesktop.md SA-CLOSE-05):

1. **Every table owner that depends on the Journal** exports `pub fn migrations() -> ModuleMigrations` (crate `ordin-<name>`, module name `<name>` with hyphens as underscores).
2. **The two phase-1 table owners with no Journal edge** — Organisation Profile and Identity and Credentials (D4, R20) — export `pub const MODULE_NAME: &str` and `pub const SQLITE_MIGRATIONS: &[(i64, &str, &str)]`; the program builds `ModuleMigrations { module: MODULE_NAME, sqlite: SQLITE_MIGRATIONS, postgres: &[] }`.

The programs call, in order: `MigrationRegistry::new()`, `register(ordin_journal::MIGRATIONS)`, `register(..)` once for every other owner, then `apply(&datastore, mode)`, then `Journal::start`. The server program also registers its own `ModuleMigrations` under module name `server` (tables `server_profiles`, `server_settings`).

### Example

A desktop updated from a build whose `approval` module has steps 1 and 2 to one that adds step 3:

```
schema_migrations before: ("journal",1) ("approval",1) ("approval",2) …
apply(&store, ApplyPending)
  → backup: <data root>/backups/journal-20261020T091500Z.db  (older backups pruned to 2)
  → BEGIN IMMEDIATE; run ("approval",3) SQL; INSERT schema_migrations ("approval",3,"…","<sha256>","2026-01-10T09:15:00.412Z"); COMMIT
MigrationReport { applied: [("approval", 3)], backup_file: Some(".../journal-20261020T091500Z.db") }
```

## Internal Logic

Copied in substance from the Journal spec (*Internal Logic*, migration steps 1–9); this spec adds the numbering and destructive-change rules.

1. `register` keeps modules in registration order. It refuses a second registration of the same `module`, a version list that does not run 1, 2, 3 …, and a `module` name not matching `[a-z][a-z0-9_]{1,40}` → `JRNL_MIGRATION_DUPLICATE` (a build defect; a unit test registers every module of each program once).
2. Ensure `schema_migrations` exists (`CREATE TABLE IF NOT EXISTS`, outside the migration transaction).
3. Read every row of `schema_migrations`:
   - module not registered → `JRNL_SCHEMA_NEWER` (the database was written by a newer ordin that has a module this program lacks);
   - version greater than the highest registered version of that module → `JRNL_SCHEMA_NEWER`;
   - stored checksum (SHA-256 hex of the step's SQL for the current engine) differs from the registered step's → `JRNL_MIGRATION_CHANGED`.
   Each refusal is permanent, logged `journal.migrate.refused` with `module`, `version`; nothing is downgraded. The desktop shows "This copy of ordin is older than your saved work. Update ordin to open it." with **Send to IT**; the server stops with exit status 78.
4. Compute the pending list: for each registered module in registration order, every step above the module's highest applied version.
5. Pending empty → `MigrationReport { applied: [], backup_file: None }`.
6. `ApplyMode::CheckOnly` and pending non-empty → `JRNL_SCHEMA_BEHIND` with the list; the scaled-shape instance never reports ready.
7. **Backup (SQLite only).** `VACUUM INTO '<backup_dir>/journal-<YYYYMMDDTHHMMSSZ>.db'`; delete older backups so the newest two remain. Failure (disk full, folder not writable) → `JRNL_BACKUP_FAILED`; nothing is migrated. PostgreSQL: no copy; the operator's database backup applies.
8. **Apply in one transaction.** SQLite `BEGIN IMMEDIATE`; PostgreSQL `BEGIN` then `SELECT pg_advisory_xact_lock(7243100001)` so two schema commands never run together. For each pending step: `sqlx::raw_sql` (multi-statement), then insert its `schema_migrations` row. Any failure → `ROLLBACK`, `JRNL_MIGRATION_FAILED` with module and version, logged `journal.migrate.failed`; the SQLite file is unchanged and the backup copy stays. Commit.
9. Log `journal.migrate.applied` once per step with `module`, `version`; return the report.
10. **Numbering rule (this spec).** A step's version is the next integer in its module, never reused and never edited after release; a released step's SQL changing is detected by step 3 (`JRNL_MIGRATION_CHANGED`). File-style names that appear in component specs (for example `0001_server_profiles`) are the step's description, not its version.
11. **Engine rule (this spec).** A module that runs in the agent profile's scaled shape (2B-3 *Programs* column includes A) supplies a `postgres` slice with the same versions as its `sqlite` slice, so one version means one schema on both engines. A module that runs only on D or P, or whose data the scaled shape does not share (Catalogue Service, SA-RECON-06), passes an empty `postgres` slice.
12. **Destructive-change rule (this spec; sql-safety layer).** Within one minor line a step only adds (tables, nullable columns, columns with a default, indexes, triggers). A step that drops or narrows anything, or adds `NOT NULL` without a default to a populated table, is allowed only at a minor or major version change of ordin, and its component spec states the rollback consideration (restore the backup copy with the previous program; on PostgreSQL, the operator's backup). No step in version 1 of any module drops or narrows anything.
12a. **Widening rebuild (this spec; amended January 2026, ADR-106).** SQLite cannot change a `CHECK` list in place. A step that only adds values to a `CHECK` list (optionally with nullable columns) may build a copy of the table under a new name, copy every row, drop the old table and rename the copy, inside the transaction of step 8. Such a step is not a drop under rule 12, and may ship within a minor line, when all four hold: (a) every column of the old table is copied unchanged and no value is narrowed; (b) a table that refers to the rebuilt one with `ON DELETE CASCADE` is either rebuilt in the same step, copied and dropped before its parent, or copied to a temporary table and restored, so the drop deletes no child row; a reference without `ON DELETE` is checked at commit with `PRAGMA defer_foreign_keys = ON`; (c) indexes of the rebuilt tables are recreated in the step; (d) the component spec carries a migration test that starts from a database at the previous step, holding rows in the rebuilt table and in every table that refers to it, and proves after the step that every row count is unchanged and `PRAGMA foreign_key_check` returns nothing. Rollback stays the backup copy of step 7, restored with the previous program, which refuses the migrated file with `JRNL_SCHEMA_NEWER`. Steps of this form: Identity and Credentials step 2, Workspace Service step 3, Catalogue Service step 2, Catalogue Service step 4 (its amendment 2026-12-12, CAT-TA-7), Handover Service step 3 (each in its component spec's ADR-106 amendment); Ordin Host step 2 (its ADR-108 amendment); Confluence Adapter step 2 (its amendment 2026-01-10, approved by the user on 2026-01-10).
13. **Separate datastore exception.** In the agent profile only, the Catalogue Service's index is a rebuildable cache held in its own SQLite file `<ORDIN_DATA_DIR>/catalogue/index.sqlite` (backups in `<ORDIN_DATA_DIR>/catalogue/backups`) with its own `MigrationRegistry` and the same steps 1–9; a failure stops the server's start with `CAT_STORE_FAILED`.

## Data Model

```sql
-- SQLite (Journal spec, copied; created by MigrationRegistry::apply before any step)
CREATE TABLE IF NOT EXISTS schema_migrations (
    module       TEXT    NOT NULL CHECK (length(module) BETWEEN 2 AND 41),
    version      INTEGER NOT NULL CHECK (version >= 1),
    description  TEXT    NOT NULL,
    checksum     TEXT    NOT NULL CHECK (length(checksum) = 64),
    applied_at   TEXT    NOT NULL,
    PRIMARY KEY (module, version)
);

-- PostgreSQL (Journal spec, copied)
CREATE TABLE IF NOT EXISTS schema_migrations (
    module       text        NOT NULL CHECK (char_length(module) BETWEEN 2 AND 41),
    version      bigint      NOT NULL CHECK (version >= 1),
    description  text        NOT NULL,
    checksum     text        NOT NULL CHECK (checksum ~ '^[0-9a-f]{64}$'),
    applied_at   timestamptz NOT NULL,
    PRIMARY KEY (module, version)
);
```

Both forms are copied unchanged from the Journal spec (*Data Model*, SQLite and PostgreSQL). Rollback consideration: the table is append-only bookkeeping and is never dropped; restoring a backup copy restores it with the data it describes.

## Error Table

| Condition | Status | Code | Response Body |
|---|---|---|---|
| Database written by a newer ordin (unknown module or higher version) | `Err(permanent)`; server exit 78 | `JRNL_SCHEMA_NEWER` | `{"error":"This copy of ordin is older than your saved work. Update ordin to open it.","code":"JRNL_SCHEMA_NEWER"}` |
| Scaled-shape instance started on a schema with pending steps | `Err(permanent)`; instance not ready | `JRNL_SCHEMA_BEHIND` | log only: `{"code":"JRNL_SCHEMA_BEHIND","pending":[["journal",2]]}` |
| A module registered twice, or versions not 1, 2, 3 … | `Err(permanent)` (build defect) | `JRNL_MIGRATION_DUPLICATE` | log only |
| An applied step's SQL differs from the registered step | `Err(permanent)` | `JRNL_MIGRATION_CHANGED` | log only; the desktop shows the `JRNL_SCHEMA_NEWER` sentence with **Send to IT** |
| A migration step fails; transaction rolled back | `Err(permanent)` | `JRNL_MIGRATION_FAILED` | `{"error":"ordin couldn't update its saved work. Your work is unchanged.","code":"JRNL_MIGRATION_FAILED"}` |
| Backup copy before migrating cannot be written | `Err(permanent)` | `JRNL_BACKUP_FAILED` | `{"error":"ordin needs more free disk space to update.","code":"JRNL_BACKUP_FAILED","action":"try_again"}` |
| SQLite file fails `PRAGMA quick_check`, or cannot be created or opened | `Err(permanent)` | `JRNL_DATASTORE_OPEN_FAILED` | `{"error":"ordin can't open its saved work on this computer.","code":"JRNL_DATASTORE_OPEN_FAILED"}` |
| Agent profile: the catalogue index file cannot be opened or migrated | start stops | `CAT_STORE_FAILED` | `error[CAT_STORE_FAILED]: …` |

The bodies above are the Journal spec's; the person-facing sentences are Localisation's at run time.

## Acceptance Criteria (Gherkin)

```gherkin
Feature: Database migrations

  Scenario: Happy path — pending steps are applied after a backup, in one transaction
    Given schema_migrations holds ("journal", 1) and ("approval", 1)
    And the program registers approval steps 1 and 2
    When the desktop starts
    Then a file "<data root>/backups/journal-<UTC time>.db" exists
    And schema_migrations holds ("approval", 2)
    And the report lists ("approval", 2) as applied

  Scenario: Edge case — nothing pending writes no backup
    Given every registered step is already in schema_migrations
    When the personal server starts
    Then no backup file is written
    And the report lists no applied step

  Scenario: Edge case — the scaled shape never migrates from an instance
    Given PostgreSQL holds ("journal", 1) and the image registers journal steps 1 and 2
    When a run instance starts with ApplyMode CheckOnly
    Then the start fails with JRNL_SCHEMA_BEHIND
    And GET /readyz never answers ready
    And schema_migrations is unchanged

  Scenario: Error path — a newer database is refused, not downgraded
    Given schema_migrations holds ("journal", 7)
    And this program registers journal steps 1 to 3
    When migrations are applied
    Then the call fails with JRNL_SCHEMA_NEWER
    And no table is changed
    And the server exits with status 78

  Scenario: Error path — a failing step leaves the database unchanged
    Given approval step 2 holds SQL that fails
    When migrations are applied
    Then the call fails with JRNL_MIGRATION_FAILED for ("approval", 2)
    And schema_migrations does not hold ("approval", 2)
    And the backup file is kept

  Scenario: Edge case — a widening rebuild keeps every row (rule 12a; amended January 2026, ADR-106)
    Given a journal database at Workspace Service step 2 holding 3 source_links, 5 working_copy_items and 2 working_copy_unread rows
    When migrations are applied with Workspace Service step 3 registered
    Then source_links holds 3 rows, working_copy_items 5 and working_copy_unread 2
    And PRAGMA foreign_key_check returns no row
    And a source_links row of kind "jira_issue" can be inserted
```

## Performance, Security, Observability

- **Performance targets:** with nothing pending, step 2–5 cost one `CREATE TABLE IF NOT EXISTS` and one read of `schema_migrations` (under 20 ms on SQLite), inside A-03's 3 s start budget. A backup copy of a 1 GB journal (A: up to 100,000 runs before pruning) is bounded by disk speed; the desktop shows its starting state while it runs.
- **Security:** every step is fixed SQL compiled into the program — no step text comes from a profile, a package or the network; queries outside migrations are parameterised only (SA-DB-01). The backup copy lives under the application data root with the journal's own file permissions. In the scaled shape the database URL comes only from `ORDIN_DATABASE_URL_FILE` and is never printed, logged or placed in an error.
- **Observability:** `journal.migrate.applied` (`module`, `version`) per step, `journal.migrate.refused` and `journal.migrate.failed` with `module`, `version`; in the agent profile the start-up report names `JRNL_SCHEMA_BEHIND` and the pending list.

## Modules that register migrations

Enumerated from `components/*.md` (every spec holding `CREATE TABLE`, `migrations()`, `MIGRATIONS` or `SQLITE_MIGRATIONS`), checked against the Journal spec's *Called by* list. Every component spec states its module-name string (M-4 resolved); each follows the Journal's naming rule (crate name without `ordin-`, hyphens as underscores).

| Component | Crate | Module name | Export form | Tables | Programs (2B-3) |
|---|---|---|---|---|---|
| Journal and Artefact Store | `ordin-journal` | `journal` | `MIGRATIONS` (registered first) | `journal_meta`, `journal_entries`, `journal_events`, `journal_runs`, `run_steps`, `tool_requests`, `external_actions`, `artefacts`, `reports`, `dashboards`, `startup_reports` (+ `schema_migrations`) | D P A |
| Organisation Profile | `ordin-organisation-profile` | `organisation_profile` | `MODULE_NAME` + `SQLITE_MIGRATIONS` | `organisation_profiles`, `remote_agents` | D P (A: no tables) |
| Identity and Credentials | `ordin-identity` | `identity` | `MODULE_NAME` + `SQLITE_MIGRATIONS` | `credentials`, `credential_meta`; step 2 (amended January 2026, ADR-106): widening rebuild of both (rule 12a) to add kind `jira` | D P A |
| Approval Service | `ordin-approval` | `approval` | `migrations()` | `approvals`, `approval_buttons` | D P A |
| Localisation | `ordin-localisation` | `localisation` | `migrations()` | `locale_preferences`; step 2 (amended January 2026, ADR-109): `person_languages` and `person_messages`, created only (no existing row changes), SQLite only; rollback is the backup copy (dropping them loses the person's own wording) | D P A |
| Agent Folder Manager | `ordin-agent-folders` | `agent_folders` | `migrations()` | `agent_folders`, `session_folder_access`, `workspace_folder_grants` | D P A |
| Usage Planner | `ordin-usage-planner` | `usage_planner` | `migrations()` | `usage_settings`, `usage_daily`, `usage_work_history`, `reused_answers` | D P A |
| Knowledge Query Client | `ordin-knowledge-query-client` | `knowledge_query_client` | `migrations()` | `kq_connections`, `kq_connection_contents`; unique indexes `kq_connections_ws_url`, `kq_connections_ws_company` (*added January 2026, ADR-113*; version 1 on SQLite and PostgreSQL; the agent profile registers it and keeps no row); *amended January 2026, ADR-115:* version 2 adds `kq_connection_accounts` (connection, system, state, changed time; no account id, label or token), SQLite and PostgreSQL, additive | D P A |
| Run Queue | `ordin-run-queue` | `run_queue` | `migrations()` | `run_threads`, `run_records`, `run_events` | A |
| Settings Store | `ordin-settings-store` | `settings_store` | `migrations()` | `setting_values` | A |
| SharePoint Adapter | `ordin-sharepoint` | `sharepoint` | `migrations()` | `sharepoint_items`, `sharepoint_link_state`, `sharepoint_origin_changes` | D P |
| Server Connector | `ordin-server-connector` | `server_connector` | `MIGRATIONS` const (exempt, OrdinDesktop.md SA-CLOSE-05) | `server_connections`, `server_connection_backends`, `server_connection_pins` | D |
| Rules Engine | `ordin-rules` | `rules` | `migrations()` | `rules_approved_calls`, `rules_control_locks`, `rules_control_messages`, `rules_control_starts`, `rules_intake_places`, `rules_run_facts` | D P A |
| Brand | `ordin-brand` | `brand` | `migrations()` | `brand_packs` | D |
| Checker | `ordin-checker` | `checker` | `migrations()` | `check_runs`, `check_findings`, `executable_part_decisions`, `executable_part_subjects`, `install_candidate_parts` | D P A |
| Session Supervisor | `ordin-session-supervisor` | `session_supervisor` | `migrations()` | `runs`, `tasks` | D P A |
| Duty Timer | `ordin-duty-timer` | `duty_timer` | `migrations()` | `schedule_firings` | A |
| Remote API | `ordin-remote-api` | `remote_api` | `migrations()` | `desktop_pairings`, `desktop_pairing_codes`, `desktop_pairing_attempts`, `remote_api_listening` | P |
| File Service | `ordin-files` | `files` | `migrations()` | `places`, `file_versions`, `file_index`, `held_edits`, `published_copies`, `work_folder_files`, `file_index_fts` (FTS5) | D P A |
| Hook Relay | `ordin-hook-relay` | `hook_relay` | `migrations()` | `hook_late_decisions` | D P A |
| Crew Orchestrator | `ordin-crew-orchestrator` | `crew_orchestrator` | `migrations()` | `crew_runs`, `crew_step_states`, `rounds` | D P |
|  Memory Service | `ordin-memory-service` | `memory_service` | `migrations()` | `mem_*` tables (`mem_fact`, `mem_entity`, `mem_relationship`, `mem_source`, `mem_grant`, `mem_audit_log`, `mem_dead_letter`, `mem_fact_derived`, `mem_fact_entity`, `mem_idempotency_record`, `mem_maintenance_state`, `mem_quarantine`, `mem_work_job`, `mem_fact_fts` (FTS5)), `memory_fact_refs` *Amended January 2026 (ADR-103): a second, additive migration step of its team-knowledge amendment (see the component spec's amendment *Data Model*).* *Amended January 2026 (ADR-110): additive step adding `memory_fact_refs.read_folder_id` with its index, and `collection` on `mem_fact`, `mem_entity`, `mem_source` and `mem_relationship` (MemoryService.md amendment January 2026).* *Amended January 2026 (ADR-111): additive step "agentic memory": `memory_recalls`, `memory_recall_items`, `memory_made_from`, `memory_consolidations`, `memory_fact_refs.caller_kind`; and the memory component's M-9 SQL: `mem_relationship_fact`, `mem_entity_name`, `mem_relationship.replaces`, `mem_maintenance_state.names_backfilled_at`, three `mem_quarantine` columns, index `mem_rel_live`; entity names backfilled in Rust (MemoryService.md amendment January 2026 — agentic memory).* *Amended January 2026 (ADR-112, ADR-113): additive step "trusted pages and knowledge agents", SQLite and PostgreSQL: `memory_fact_refs.page_status` and `memory_fact_refs.page_tier` (nullable, CHECKed), `memory_recalls.wider` (TEXT / JSONB, nullable), table `memory_recall_wider`, index `memory_fact_refs_source_prefix`; the memory component gains nothing (MemoryService.md amendment January 2026 — knowledge agents).* *Amended January 2026 (ADR-115): additive step "versions of other sources", SQLite and PostgreSQL: `memory_recall_wider.commit_id` widened from 7–64 to 1–256 characters (a Confluence version number or a SharePoint `cTag`); SQLite by a table rebuild in one transaction that compares row counts before `DROP TABLE` and aborts on a difference, PostgreSQL by widening the column and swapping its check constraint in one transaction; widening only, no row lost; `memory_recalls.wider` JSON gains the key `unchecked` with no schema change (MemoryService.md amendment January 2026).* | D P A |
| Craft Toolkit | `ordin-craft-toolkit` | `craft` | `migrations()` | `craft_installations`, `file_type_map_entries`, `file_type_extensions` | D P |
| Confluence Adapter | `ordin-confluence` | `confluence` | `migrations()` | `confluence_items`, `confluence_link_state`, `confluence_origin_changes`, `confluence_folder_pages`, `confluence_publish_requests`, `confluence_ready_items`; step 2 (amended 2026-01-10, approved by the user on 2026-01-10; ConfluenceAdapter.md SA-CONF-AUTO-03): widening rebuild (rule 12a) of `confluence_ready_items` (`kind` gains `changed`) | D |
| Project Service | `ordin-projects` | `projects` | `migrations()` | `projects`, `coding_tasks`, `change_sets`, `change_set_entries`, `followed_originals`, `github_operation_settings`, `ide_choices`, `language_plugins`, `repository_fetch_state` | D P |
| Workspace Service | `ordin-workspaces` | `workspaces` | `migrations()` | `workspaces`, `workspace_places`, `source_links`, `folder_grants`, `email_links`, `email_grants`, `confluence_links`, `telegram_grants`, `slack_grants` (step 2, amended January 2026, ADR-102), `working_copy_items`, `working_copy_unread`; step 3 (amended January 2026, ADR-106): widening rebuild (rule 12a) of `source_links`, `working_copy_items` and `working_copy_unread` to add kind `jira_issue` and the nullable column `working_copy_items.origin_newer_at`; step 9 (WorkspaceService.md WS-PR-2, amended 2026-12-12): `workspace_principles`, `workspace_autonomy` (additive) | D P |
| Catalogue Service | `ordin-catalogue` | `catalogue` | `migrations()` (A: own SQLite file, Internal Logic 13) | `agent_repositories`, `repository_fetches`, `parts`, `part_index`, `part_dependencies`, `vocabulary_terms`, `withdrawn_list_entries`, `lifecycles`, `lifecycle_places`, `part_search` (FTS5); step 2 (amended January 2026, ADR-106): widening rebuild of `lifecycle_places` (rule 12a) to add place type `jira`; step 3: `bundled_digest`; step 4 (amended 2026-12-12, ADR-141; CatalogueService.md CAT-TA-7): widening rebuild (rule 12a) of `agent_repositories` (`source` gains `team`, nullable `team_folder`), cascading children copied and restored | D P A |
| Push Service | `ordin-push` | `push` | `migrations()` | `pending_pushes`, `pending_push_items`, `pull_request_submissions`, `copy_operations`, `copy_audiences` *Amended January 2026 (ADR-103): a second, additive migration step of its team-knowledge amendment (see the component spec's amendment *Data Model*).* | D P |
| Knowledge Query Server | `ordin-knowledge-query-server` | `knowledge_query_server` | `migrations()` | `kq_cache`, `kq_cache_commits`, `kq_contents`, `kq_reader_status`, `kq_proxy_asks`, `kq_changes`, `kq_answer_sources`, `kq_answer_source_items`; indexes `kq_cache_used`, `kq_cache_commits_repo`, `kq_changes_at`, `kq_answer_sources_at`, unique `kq_contents_self` (*added January 2026, ADR-113*; version 1 on SQLite and PostgreSQL; registered only when the agent configuration has a `knowledge-agent` section); *amended January 2026, ADR-115:* version 2 adds `kq_linked_accounts` with index `kq_linked_accounts_used`, and purges `kq_cache` once (its rows change shape); additive, the purge loses only cached results | A |
| Source Access | `ordin-source-access` | `source_access` | `migrations()` | `src_notice_seen` (webhook replay guard, rows kept 24 hours) (*added January 2026, ADR-115*; version 1 on SQLite and PostgreSQL; registered only when the agent configuration has a `knowledge-agent` section) | A |
|  Knowledge Service | `ordin-knowledge` | `knowledge` | `migrations()` | `knowledge_pages`, `knowledge_page_updates`, `knowledge_items`, `knowledge_source_marks`, `knowledge_pages_fts`, `knowledge_items_fts_plain`, `knowledge_items_fts_porter` (FTS5) *Amended January 2026 (ADR-103): a second, additive migration step of its team-knowledge amendment (see the component spec's amendment *Data Model*).* *Amended January 2026 (ADR-104): step 4 adds `knowledge_page_names`, `knowledge_page_tags`, `knowledge_links`, `knowledge_suggestions`, `knowledge_suggestion_dismissals`, `knowledge_link_rewrites` and six columns of `knowledge_pages` (additive).* *Amended January 2026 (ADR-110): step 5 creates `knowledge_read_pages`, `knowledge_read_pages_fts`, `knowledge_read_page_names`, `knowledge_read_links` and `knowledge_read_pages_removed`.* *Amended January 2026 (ADR-112): step 6 "open knowledge format", SQLite only, additive: `knowledge_pages` gains `page_type`, `description`, `generated`, `verified`, `okf_tier` (NOT NULL DEFAULT 'unverified'), `okf_status`, `status_text`, `stale_after`; `knowledge_read_pages` gains the same eight and `concept_path`; indexes `knowledge_pages_stale_after`, `knowledge_read_pages_concept` (KnowledgeService.md amendment January 2026).* | D P A |
| Mail Service | `ordin-mail` | `mail` | `migrations()` | `email_drafts`, `sent_emails`, `mail_send_attempts`, `mail_settings`, `mail_link_check_state` | D P |
| Slack Service | `ordin-slack-service` | `slack_service` | `migrations()` | `slack_links`, `slack_connection`, `kept_slack_messages`, `kept_slack_messages_fts` (FTS5), `slack_member_names`, `slack_link_views`, `slack_drafts`, `slack_draft_runs`, `slack_posts`, `slack_rules`, `slack_rule_daily_counts`, `slack_reactions`, `slack_reaction_days` | D P |
| Team Knowledge Service | `ordin-team-knowledge` | `team_knowledge` | `migrations()` | `team_knowledge_bindings`, `team_knowledge_items`, `team_knowledge_problems`, `team_knowledge_shares` (*added January 2026, ADR-103*); step 2 (*added January 2026, ADR-110*, additive only): `team_knowledge_read_folders`, `team_knowledge_read_items`, `team_knowledge_read_problems`, `team_knowledge_extra_files`, `team_knowledge_adoptions`, `team_knowledge_descriptions`, `team_knowledge_stopped`, `team_knowledge_workspaces`, and five nullable columns on `team_knowledge_bindings` step 3 (*added January 2026, ADR-112*, additive only, SQLite): `team_knowledge_read_folders.bundle_kind` and table `team_knowledge_bundle_files`. | D P |
| Package Catalogue | `ordin-package-catalogue` | `package_catalogue` | `migrations()` | `agent_instances`, `agent_instance_choices`, `agent_instance_workspaces`, `agent_pending_updates`, `starter_agent_offers` (step 2, additive, amended January 2026, PackageCatalogue.md PKG-DOC-2) | D P |
| Ordin Host | `ordin-host` | `ordin_host` | `migrations()` | `ordin_conversations`, `ordin_messages`, `ordin_blocks`, `workflows`, `workflow_versions`, `workflow_drafts`, `crew_charters`, `voice_settings`; step 2 (amended January 2026, ADR-108): widening rebuild (rule 12a) of `ordin_conversations` (`ended_by` `put_away`, nullable `end_summary` and `continues_id`) and `ordin_messages` (`author` `system`, nullable `kind`), `ordin_blocks` copied and restored; step 6 (amended 2026-12-30, OrdinHost.md OH-ANS-4): widening rebuild (rule 12a) of `ordin_messages` (`text` up to 16,384 characters) | D P |
| Home and Search | `ordin-home-search` | `home_search` | `migrations()` | `home_marks`, `changed_marks`, `remote_mark_poll`, `workspace_last_seen` | D P |
| Setup Assistant | `ordin-setup` | `setup` | `migrations()` | `setup_state`, `setup_checks`, `harness_attachments`, `setup_whats_new`, `setup_server_update` (*amended January 2026, ADR-114*) | D P |
| Retention and Erasure | `ordin-retention` | `retention` | `migrations()` | `scopes`, `erasure_records` | A |
| Knowledge Reader | `ordin-knowledge-reader` | `knowledge_reader` | `migrations()` | `kr_repositories`, `kr_documents`, `kr_shared_identities`, `kr_glossary_conflicts`, `kr_budget_days`, `kr_cycle_lease`; index `kr_documents_waiting` (*added January 2026, ADR-113*; version 1 on SQLite and PostgreSQL; registered only when the agent configuration has a `knowledge-agent` section); *amended January 2026, ADR-115:* step 2 "document sources" adds `kr_document_sources` and widens `kr_documents.outcome` by one value (`left_out`), SQLite by a counted table rebuild in one transaction, PostgreSQL by dropping and re-adding the check | A |
| Authoring Service | `ordin-authoring` | `authoring` | `migrations()` | `agent_drafts`, `part_drafts`, `draft_field_authors`, `rehearsals` | D P |
| Channel Gateway | `ordin-channel-gateway` | `channel_gateway` | `migrations()` | `channel_pairings`, `channel_outbox`, `card_references`, `card_deliveries`, `gateway_settings`, `chat_actions`, `chat_approval_deliveries`, `chat_events_seen`, `chat_pending_questions`, `chat_replies`, `chat_scope_notes` | P A |
| Handover Service | `ordin-handover` | `handover` | `migrations()` | `handovers`, `handover_places`, `sharepoint_place_reads`, `workspace_stages`; step 2 (amended January 2026, ADR-102): `handover_slack_posts`, `followed_handover_places`, and four columns added to `handovers` with constant defaults; step 3 (amended January 2026, ADR-106): widening rebuild of `handover_places` (rule 12a) to add place type `jira`, three columns added to `handovers` (nullable or defaulted), and `jira_pending_writes` | D P |
| Job Runner | `ordin-job-runner` | `job_runner` | `migrations()` | `jobs`, `job_timer_firings` | A |
| Telegram Adapter | `ordin-telegram-adapter` | `telegram_adapter` | `migrations()` | `telegram_pairing_codes`, `telegram_poll_state` | D P |
| Slack Channel Adapter | `ordin-slack-channel-adapter` | `slack_channel_adapter` | `migrations()` | `slack_pairing_codes` | P A |
| Trigger Service | `ordin-triggers` | `triggers` | `migrations()` | `triggers`, `trigger_events`, `trigger_daily_counts`, `trigger_notices`, `trigger_pending_deletes` | P |
| Telegram Service | `ordin-telegram-service` | `telegram_service` | `migrations()` | `telegram_links`, `telegram_link_views`, `telegram_bot_chats`, `telegram_bot_topics`, `telegram_drafts`, `telegram_draft_runs`, `telegram_post_requests`, `kept_telegram_messages`, `kept_telegram_messages_fts` (FTS5) | D P |
| ordin server program | `apps/server` | `server` | own `ModuleMigrations` | `server_profiles`, `server_settings` *Amended January 2026 (ADR-113): no schema change; the agent profile keeps the knowledge scope id as the `server_settings` row `knowledge_scope_id`.* | P A |

49 registrations in all (*amended January 2026, ADR-102: + `slack_service`; ADR-103: + `team_knowledge`; ADR-106: no new registration, the Jira Adapter owns no table; amended January 2026, ADR-113: + `knowledge_query_client`, `knowledge_query_server`, `knowledge_reader`; amended January 2026, ADR-115: + `source_access`*): 47 module crates (the Journal and the two phase-1 owners included) and the server program. Every step added on January 2026 (ADR-112, ADR-113) only adds: no table or column is dropped, narrowed or backfilled; rollback is the pre-migration backup copy (SA-XC-07). Tables marked (FTS5) are SQLite full-text virtual tables (`CREATE VIRTUAL TABLE … USING fts5`) created by the owning module's own migration steps, as its Data Model states. Every step added on January 2026 (ADR-115) only adds, except the Knowledge Reader's and the Memory Service's widening of one check each (no row lost, counted) and the Knowledge Query Server's one-time cache purge (cached results only); no table holds a reader list, a check outcome or a token; rollback is the pre-migration backup copy (SA-XC-07).

## Defects found while compiling this spec

| ID | Finding | Evidence | Recommended fix |
|---|---|---|---|
| M-1 *(resolved)* | The Journal spec's *Called by* list of modules whose migrations are registered omitted **Checker** and **Hook Relay**, both of which own tables and export `migrations()`. A program built from the Journal's list alone would never create `check_runs` or `hook_late_decisions`. | JournalAndArtefactStore.md:483; Checker.md:147; HookRelay.md (*Data Model*, `migrations()`) | Resolved: JournalAndArtefactStore.md:483 now lists Checker and Hook Relay |
| M-2 *(resolved)* | Of the modules in that list, the Journal named no `postgres` obligation per module; this spec's Internal Logic 11 makes the rule explicit (a module with A in its *Programs* column supplies both slices). | JournalAndArtefactStore.md *Migration registry* | Resolved: the `ModuleMigrations.postgres` field comment in JournalAndArtefactStore.md *Migration registry* now states the engine rule of Internal Logic 11 |
| M-3 *(resolved)* | Export form was inconsistent with the Journal's rule "every table-owning module that depends on the Journal exports `pub fn migrations()`": Agent Folder Manager exported `pub static MIGRATIONS`, Remote API `pub const MIGRATIONS`; OrdinDesktop.md SA-CLOSE-05 exempts only the Server Connector. | AgentFolderManager.md:141; RemoteApi.md:198; OrdinDesktop.md:44 | Resolved: both now export `pub fn migrations() -> ModuleMigrations` (AgentFolderManager.md:141, RemoteApi.md:198) |
| M-4 *(resolved)* | Table owners did not state their module-name string; the names were derived by the Journal's rule. | specs cited per row | Resolved: AgentFolderManager.md, UsagePlanner.md, RulesEngine.md, SessionSupervisor.md, DutyTimer.md, HookRelay.md, CrewOrchestrator.md, ConfluenceAdapter.md, CatalogueService.md, PackageCatalogue.md and TelegramService.md state the string beside `migrations()`; SettingsStore.md, KnowledgeService.md, RetentionAndErasure.md and JobRunner.md already did. |

## Gaps

None.

## Amendment 2026-01-30 — Updates survive harmless edits to a step

> **Status:** Approved 2026-01-30 (user decision: ordin must cope with changes to its database across updates, without the person asking anyone). Source: a step whose comment changed (Confluence Adapter step 2) stopped every copy that had run the earlier text, with `JRNL_MIGRATION_CHANGED` and no way out but deleting the data. Internal Logic step 3's third bullet and rule 10 read as amended here; every other rule stays in force. Counterparts: `components/JournalAndArtefactStore.md` amendment 2026-01-30 (the interface and its scenarios) and `components/OrdinDesktop.md` amendment 2026-01-30 (what the person sees).

- **MIG-FP-1 The fingerprint is of what a step does.** A step's `checksum` is the SHA-256 hex of its *normalised* SQL: the text with every comment removed (`--` to the end of the line and `/* … */`, outside quoted text), every run of spaces, tabs and line breaks outside quoted text removed, except between two word characters (letters, digits, `_`), where it becomes one space, and semicolons at the end removed. Text inside `'…'` (with `''` inside it) and `"…"` is kept exactly. So a changed comment, blank line or indentation changes no fingerprint, and a changed statement does.
- **MIG-FP-2 Fingerprints written before this amendment.** A stored `checksum` equal to the SHA-256 hex of the step's full text (the earlier rule) is accepted. With `ApplyMode::ApplyPending` the row is rewritten to the normalised fingerprint, in one statement per row before step 4, and logged `info` `journal.migrate.fingerprint_updated` with `module`, `version`; with `CheckOnly` it is accepted and left as it is (the schema command rewrites it).
- **MIG-FP-3 A step changed on purpose.** A released step whose SQL had to change lists the fingerprints it replaces, one per line, in its own text: `-- ordin-replaces: <64 lowercase hex>`. The lines are comments, so they do not change the step's own fingerprint. A stored `checksum` equal to a listed one is accepted and, with `ApplyPending`, rewritten to the current fingerprint and logged `info` `journal.migrate.step_replaced` with `module`, `version`. A step may be changed this way only when its new text leaves a database that ran the old text in the state the next step expects; anything else is a new step (rule 10).
- **MIG-FP-4 Keeping data the program does not recognise.** `MigrationRegistry::accept_changed(store)` is for a person who chose to keep their data after `JRNL_MIGRATION_CHANGED`. It refuses with `JRNL_SCHEMA_NEWER` when a row has an unknown module or a version above the registered ones (that data needs a newer program). Otherwise, on SQLite, it writes the step-7 backup copy first (a failure is `JRNL_BACKUP_FAILED` and nothing changes), then in one transaction sets every row whose `checksum` is not accepted by step 3 to the registered step's fingerprint, logging `warn` `journal.migrate.accepted` with `module`, `version` per row. It returns the rows it changed and the backup file. It runs no pending step; the next `apply` does.
- **Rule 10, amended.** A released step is still not edited to change what it does. A comment or layout edit is allowed (MIG-FP-1); a change to a statement needs MIG-FP-3's line.

### Acceptance Criteria (Gherkin) — added scenarios

```gherkin
  Scenario: Edge case — a step's comment changes between releases
    Given a database that ran step 2 of module "m"
    And the next release changes only a comment of step 2
    When apply runs with ApplyPending
    Then it succeeds

  Scenario: Edge case — a database fingerprinted by the earlier rule
    Given a schema_migrations row whose checksum is the SHA-256 of step 1's full text
    When apply runs with ApplyPending
    Then it succeeds
    And the row's checksum is the normalised fingerprint
    And the log holds "journal.migrate.fingerprint_updated"
```

### Gaps

None.

## Amendment 2026-12-07 — The Project Service's step 7 rebuilds `coding_tasks` (MIG-FBR-1) (ADR-136; plan 34 Phase 1; Approved 2026-12-07)

> **Status:** Approved by the user 2026-12-07 ("proceed"). Evidence read: *Modules that register migrations* (Project Service row); `crates/ordin-projects/src/service.rs` (SQLite steps 1 to 6, `postgres: &[]`); ProjectService.md PRJ-FBR-1 *Data Model (rows changed)*.

- **MIG-FBR-1** The Project Service registers SQLite step 7, `crates/ordin-projects/src/sql/sqlite_v7.sql`, which rebuilds `coding_tasks` as ProjectService.md's 2026-12-07 amendment states (a new table, rows copied in `rowid` order, the old table dropped, the new one renamed, index `coding_tasks_group` dropped and `coding_tasks_project_state` created). It drops columns of a populated table, so the SA-XC-07 backup taken before migrating is its rollback. The module has no PostgreSQL steps, so none is added. The *Modules that register migrations* row is unchanged: the table keeps its name.

```gherkin
  Scenario: Step 7 migrates a version-6 database (MIG-FBR-1)
    Given a version-6 projects database with a working task and a set_aside task
    When the migrations run
    Then coding_tasks has no worktree_path, worktree_place_id or attempt_group_id column
    And the working task is settled with interrupted 1 and the set_aside task is settled
```

### Gaps

None.

## Amendment 2026-12-18 — rows (DM-LX-1) (ADR-148; Approved)

> Approved by the user 2026-12-18. derivedFromHld: 0.99.18.
- Journal v7: `external_actions` kind list widened by `leanix_change` (adding, rebuild on SQLite; JR-LX-1).
- Module `leanix_service` v1: `leanix_grants`, `leanix_changes` and their indexes (new tables).

## Amendment 2026-12-22 — Register and team server migrations (DM-RG-1) (ADR-151; Approved)

> Approved by the user 2026-12-22. derivedFromHld: 0.99.23. ADR-151 (decision 128). The `team_knowledge_server` module was approved 2026-12-24, when G-TKN-1 closed.

- **DM-RG-1** New modules: `register` (SQLite, desktop), `team_server`, `register_runtime`, `team_knowledge_server` (PostgreSQL, team profile only), and one new migration of `team_knowledge` (SQLite, `team_carriers` with its backfill). All forward-only, each in its owner's `ModuleMigrations`; the team profile refuses SQLite. Every team-server table carries `team_id`. *DR-8 (same date):* `register` migration 1 gives `register_items` the nullable columns `criticality`, `radar_ring`, `radar_quadrant`, `maturity_current` (0 to 5; NULL is not assessed), `maturity_target`, `maturity_assessed_on`, `start_date` and `end_date` (checked `end_date >= start_date`; all NULL on relation and field-declaration rows), and the partial indexes `register_items_radar` and `register_items_maturity`; `register_runtime` migration 1 gives `register_runtime.item_versions` the column `recorded_at`. Both are part of the first migration of a new module, so no existing table changes and no backfill is needed (RegisterService.md and RegisterRuntime.md *Data Model*).

**Gaps:** None.

## Amendment 2026-12-23 — One schema per engine for the team server's own parts (DM-PG-1) (ADR-151 note of 2026-12-23; Approved)

> Approved by the user 2026-12-23 (plan 48, option b; a removal ends the pairing only at its last team). derivedFromHld: 0.99.24. DM-RG-1's "the team profile refuses SQLite" stands.

- **DM-PG-1** The modules `remote_api`, `organisation_profile` and `identity` each gain a PostgreSQL step 1 beside their SQLite steps, in their own `ModuleMigrations` (`postgres:` no longer empty), each in a schema named after the module (RemoteApi.md RAPI-PG-3, OrganisationProfile.md OP-PG-3, IdentityAndCredentials.md ID-PG-3). `team_server` gains migration 2, its foreign keys to `remote_api.desktop_pairings` (TeamServer.md TS-PG-1); the team-profile program registers `remote_api` before `team_server`. Rules for every part that ships both engines: (1) one store interface per part with one implementation per engine; the part's callers never name the engine; (2) each engine's steps are numbered independently and a step on one engine need not exist on the other; (3) the same test suite runs against a SQLite file and against `postgres:18.6` in testcontainers; (4) sqlx's any-database driver is not used. No data is migrated from SQLite to PostgreSQL: nothing has been deployed, so each PostgreSQL schema is version 1. Rollback: every step only creates schemas, tables, indexes or constraints; forward-only.

**Gaps:** None.

## Amendment 2026-12-26 — Planning records of the register (DM-RG-2) (ADR-151; Approved)

> **Status:** Approved by the user 2026-12-26. derivedFromHld: 0.99.30 (decision 133).

- **DM-RG-2** `register` gains migration 3 (SQLite): the tables `register_planning`, `register_planning_versions` and `register_planning_conflicts`, their indexes, and the column `register_settings.last_planning_pull_revision` with default 0 (RegisterService.md, amendment of 2026-12-26). `register_runtime` gains migration 2 (PostgreSQL): `register_runtime.planning` and `register_runtime.planning_versions` with their indexes (RegisterRuntime.md, amendment of 2026-12-26). Both are additive and forward-only. No existing table is rebuilt, so the widening rebuild of rule 12a is not used, and the checksums of earlier steps do not change. Rollback restores the copy of step 7 on SQLite and the operator's database backup on PostgreSQL.

```gherkin
Feature: Planning record migrations (DM-RG-2)
  Scenario: Happy path — both steps apply to a register in use
    Given a register at the earlier version holding rows in every table
    When the pending step runs
    Then the new tables exist and every earlier row is unchanged
  Scenario: Edge case — an empty register
    When every step runs on a new database
    Then the register is at version 3 on SQLite and 2 on PostgreSQL
  Scenario: Error path — the step fails part-way
    When a statement of the step fails
    Then the transaction rolls back and the register stays at its earlier version
```

**Gaps:** None.

## Amendment 2026-12-26 — One more kind of planning record (DM-RG-3) (ADR-151; Approved)

> **Status:** Approved by the user 2026-12-26. derivedFromHld: 0.99.31 (decision 134, ADR-151 note of 2026-12-26 on pictures, files and order).

- **DM-RG-3** `register` migration 3 and `register_runtime` migration 2 (DM-RG-2) list `pattern_link` among the values of `record_kind`. Neither step has been released or committed, so its text is corrected in place and no further migration is added. From the commit that holds them on, their checksums are fixed as those of every other step. A database that ran the earlier text, which only a test build can have, is made again.

```gherkin
Feature: The kind pattern_link in the planning tables (DM-RG-3)
  Scenario: Happy path — a connection is stored
    Given a register migrated from version 2
    Then a row of kind pattern_link with a parent is accepted
  Scenario: Edge case — a connection without a pattern
    Then a row of kind pattern_link without a parent is refused by the table
  Scenario: Error path — a test build's register
    Given a register that ran the earlier text of the step
    When the desktop starts
    Then JRNL_MIGRATION_CHANGED is reported and the register is left as it was
```

**Gaps:** None.

## Amendment 2026-12-26 — Named registers, and a wider key (DM-RG-4) (ADR-151; Approved)

> **Status:** Approved by the user 2026-12-26. derivedFromHld: 0.99.33 (decision 138, ADR-151 note of 2026-12-26 on named registers).

- **DM-RG-4** `register` migration 4, SQLite only; its text is in RegisterService.md, *Named registers*, Data model. `register_runtime` has no new step.
- **Rule 12b, widening a key.** SQLite cannot change a primary key in place. A step that adds a column to the front of a table's key, with one value for every present row, may build the table again under rule 12a's conditions (a) to (d), and may ship within a minor line. In the same step it may move the columns of a table to another one and drop the first, when every value is in the new one. The key becomes wider, so no row that was accepted before is refused.
- The tables `register_items`, `register_versions`, `register_links`, `register_conflicts`, `register_publish_requests`, `register_proposed_deletions`, `register_planning`, `register_planning_versions` and `register_planning_conflicts` are built again; `register_settings` moves into `register_registers`; `register_access` is not touched. Child tables are dropped before their parents. The search index is made again from the rows.

```gherkin
Feature: The key of the register tables (DM-RG-4)
  Scenario: Happy path — every row is kept
    Given a database at step 3 with rows in all eleven tables
    When step 4 runs
    Then each table has the rows it had, foreign_key_check and integrity_check find nothing, and a search finds what it found
  Scenario: Edge case — an empty register
    Given a database at step 3 with no row in a register table
    Then after step 4 there is no register
  Scenario: Error path — the step fails half way
    Given a step 4 that is made to fail at its last statement
    When the desktop starts
    Then JRNL_MIGRATION_FAILED is reported and the file is as it was
```

**Gaps:** None.

## Amendment 2026-12-27 — Three more kinds of planning record (DM-RG-5) (ADR-151; Approved)

> **Status:** Approved by the user 2026-12-27. derivedFromHld: 0.99.37 (decision 139).

- **DM-RG-5** Both steps add `principle`, `principle_assessment` and `principle_exception` to the values of `record_kind`, and let a `principle` stand without a parent. No earlier step's text changes.
  - `register` migration 5 (SQLite; text in RegisterService.md, *Architecture principles*, Data model) is a widening rebuild under rule 12a of `register_planning`, with its children `register_planning_versions` and `register_planning_conflicts`, which are copied and dropped before it. Every column is copied, no value is narrowed, and the three indexes are made again.
  - `register_runtime` migration 3 (PostgreSQL; text in RegisterRuntime.md, *Architecture principles on the shared tier*) replaces two checks of `register_runtime.planning` in place.
- Rollback restores the copy of step 7 on SQLite and the operator's database backup on PostgreSQL.

```gherkin
Feature: Three more kinds in the planning tables (DM-RG-5)
  Scenario: Happy path — every row is kept
    Given a database at the step before, with rows of each of the seven kinds, versions and conflicts
    When the step runs
    Then each table has the rows it had, and on SQLite foreign_key_check and integrity_check find nothing
  Scenario: Edge case — an empty register
    When every step runs on a new database
    Then the register is at version 5 on SQLite and 3 on PostgreSQL
  Scenario: Error path — the step fails at its last statement
    When the desktop starts
    Then JRNL_MIGRATION_FAILED is reported and the file is as it was
```

**Gaps:** None.

## Amendment 2026-12-28 — The functions of a workspace (DM-WS-1) (decision 145; Approved)

> **Status:** Approved by the user 2026-12-28. derivedFromHld: 0.99.39. Owner: `ordin-workspaces`, module `workspaces`, step 10 (SQLite). Additive; no row of another table changes.

- **DM-WS-1**

```sql
CREATE TABLE workspace_functions (
    workspace_id  TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    function      TEXT NOT NULL CHECK (function IN ('architecture','minutes','email','telegram','slack')),
    shown         INTEGER NOT NULL CHECK (shown IN (0, 1)),
    changed_at    TEXT NOT NULL,
    PRIMARY KEY (workspace_id, function)
);
CREATE TABLE workspace_functions_undecided (
    workspace_id  TEXT PRIMARY KEY REFERENCES workspaces(id) ON DELETE CASCADE
);
INSERT INTO workspace_functions_undecided (workspace_id) SELECT id FROM workspaces;
```

The second table names the workspaces of WS-FN-4; `decide_functions` deletes the workspace's row in the same transaction. Going back: both tables can be dropped, and every function is then drawn as before step 10.

**Gaps:** None.

## Amendment 2026-12-28 — Three more functions of a workspace (DM-WS-2) (decisions 146, 148)

> **Status:** Built at the user's request of 2026-12-28; for the user's approval with the test app. derivedFromHld: 0.99.40. Owner: `ordin-workspaces`, module `workspaces`, step 11 (SQLite). The table is made again because its rule on the names cannot be changed in place; every row is kept.

- **DM-WS-2**

```sql
CREATE TABLE workspace_functions_new (
    workspace_id  TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    function      TEXT NOT NULL CHECK (function IN ('agents','architecture','dashboards','minutes','email','telegram','slack','knowledge')),
    shown         INTEGER NOT NULL CHECK (shown IN (0, 1)),
    changed_at    TEXT NOT NULL,
    PRIMARY KEY (workspace_id, function)
);
INSERT INTO workspace_functions_new (workspace_id, function, shown, changed_at)
    SELECT workspace_id, function, shown, changed_at FROM workspace_functions;
DROP TABLE workspace_functions;
ALTER TABLE workspace_functions_new RENAME TO workspace_functions;
```

Going back: delete the rows of `agents`, `dashboards` and `knowledge` and make the table of DM-WS-1 again; the three functions are then always shown. Nothing refers to this table.

**Gaps:** None.

## Amendment 2026-12-28 — The register shared through a repository (DM-RG-6) (ADR-151; approved by the user 2026-12-28)

> **Status:** Drafted 2026-12-28; approved by the user 2026-12-28. derivedFromHld: 0.99.41 (decision 149). Owner: `ordin-register`, module `register`, step 6 (SQLite), after the principles of DM-RG-5. No table is dropped or made again. Counterpart: RegisterService.md RGS-GS-3 and RGS-GS-6.

- **DM-RG-6**

```sql
CREATE TABLE register_folders (
  register_id TEXT PRIMARY KEY REFERENCES register_registers(id),
  host TEXT NOT NULL COLLATE NOCASE, repository TEXT NOT NULL COLLATE NOCASE, branch TEXT NOT NULL, folder TEXT NOT NULL,
  shared_id TEXT,                      -- from ordin-register.json; NULL until there is one
  commit_id TEXT, tree_id TEXT,        -- the state last taken in
  access TEXT NOT NULL CHECK (access IN ('read_write','read_only')),
  newer INTEGER NOT NULL DEFAULT 0 CHECK (newer IN (0,1)),
  checked_at TEXT, trouble TEXT,
  connected_at TEXT NOT NULL
);
CREATE UNIQUE INDEX register_folders_place ON register_folders(host, repository, branch, folder);
CREATE TABLE register_shared (
  register_id TEXT NOT NULL REFERENCES register_registers(id),
  id TEXT NOT NULL,                    -- RegisterItemId
  item_kind TEXT NOT NULL,             -- element, relation, field_decl or a record_kind
  path TEXT NOT NULL, file_id TEXT NOT NULL,
  body TEXT NOT NULL,                  -- the item as RGS-GS-2 writes it
  number INTEGER NOT NULL CHECK (number >= 1),
  PRIMARY KEY (register_id, id),
  UNIQUE (register_id, path)
);
CREATE TABLE register_shared_states (
  register_id TEXT NOT NULL REFERENCES register_registers(id),
  number INTEGER NOT NULL CHECK (number >= 1),
  commit_id TEXT NOT NULL, taken_at TEXT NOT NULL,
  PRIMARY KEY (register_id, number)
);
CREATE TABLE register_left_out (
  register_id TEXT NOT NULL REFERENCES register_registers(id),
  path TEXT NOT NULL, file_id TEXT NOT NULL,
  item_id TEXT, code TEXT NOT NULL,
  PRIMARY KEY (register_id, path)
);
CREATE TABLE register_sends (
  register_id TEXT PRIMARY KEY REFERENCES register_registers(id),
  action_key TEXT NOT NULL, commit_id TEXT NOT NULL, approval_id TEXT,
  items TEXT NOT NULL,                 -- JSON: id and version of each item sent
  started_at TEXT NOT NULL
);

-- A register that was connected to a team server keeps every item and edit and is no longer connected.
DELETE FROM register_conflicts WHERE register_id IN (SELECT id FROM register_registers WHERE team_id IS NOT NULL);
DELETE FROM register_planning_conflicts WHERE register_id IN (SELECT id FROM register_registers WHERE team_id IS NOT NULL);
UPDATE register_items SET state = CASE state WHEN 'deleted' THEN 'removed' WHEN 'removed' THEN 'removed' ELSE 'new' END, base_revision = NULL
  WHERE register_id IN (SELECT id FROM register_registers WHERE team_id IS NOT NULL);
UPDATE register_planning SET state = CASE state WHEN 'deleted' THEN 'removed' WHEN 'removed' THEN 'removed' ELSE 'new' END, base_revision = NULL
  WHERE register_id IN (SELECT id FROM register_registers WHERE team_id IS NOT NULL);
UPDATE register_publish_requests SET state = 'withdrawn'
  WHERE state = 'pending' AND register_id IN (SELECT id FROM register_registers WHERE team_id IS NOT NULL);
UPDATE register_registers SET backend_id = NULL, team_id = NULL, last_pull_revision = 0, last_pull_at = NULL, last_planning_pull_revision = 0
  WHERE team_id IS NOT NULL;
```

`last_pull_revision` and `last_pull_at` hold the state number and the time of the last pull or publish of a register shared through a repository.

**What is lost, and going back.** In a register that was connected to a team server the other side of an open conflict is deleted; the person's own side stays, and the other is on the server. An item deleted here and not published stays deleted here. No other content changes. The way back is the copy of the database made before the step, because the bases and the connection cannot be worked out again.

| Condition | Status | Code | Response Body |
|---|---|---|---|
| The step fails at any statement | the start stops; the file is as it was | `JRNL_MIGRATION_FAILED` (existing) | as today |
| A build from before this step opens the database | the start stops | `JRNL_SCHEMA_NEWER` (existing) | as today |

```gherkin
Feature: The register shared through a repository, in the database (DM-RG-6)
  Scenario: Happy path — a register that was never connected
    When the step runs
    Then every row of every table is as it was and the five tables are empty
  Scenario: Edge case — a register that was connected to a team server
    Given items in each of the six states, planning records in each, and conflicts
    When the step runs
    Then clean, edited and conflicting ones are new with their local content, deleted ones are removed, and the register is not connected
  Scenario: Edge case — an empty database
    When every step runs
    Then the register is at step 6
  Scenario: Error path — the step fails at its last statement
    Then JRNL_MIGRATION_FAILED is reported and the file is as it was
```

**Gaps:** None.

## Amendment 2026-12-28 — Tables for tickets and gaps (DM-GR-1) (ADR-153)

> **Status:** Drafted 2026-12-28; approved by the user 2026-12-28. **derivedFromHld:** 0.99.42 (ADR-153, decision 150).
- **DM-GR-1** Three modules, each with its next forward step: the Authoring Service (`tickets`, `regroup_workflows`, two columns of `builder_runs`; AuthoringService.md), the Package Catalogue (step 4, two columns of `agent_instance_workspaces`; PKG-GR-4), and Self Improvement (its first step, with the tables of SelfImprovement.md as amended by SI-GR; nothing earlier exists). Every change adds; nothing is dropped, narrowed or filled in. Self Improvement and the Authoring Service have the same step for the personal server's database.

```gherkin
Feature: Tables for tickets and gaps (DM-GR-1)
  Scenario: Happy path — a database in use
    Then builder runs and agent instances have the content they had, and the new columns their defaults
  Scenario: Edge case — an empty database
    Then every step runs
  Scenario: Error path — the step fails at its last statement
    Then JRNL_MIGRATION_FAILED is reported and the file is as it was
```

**Gaps:** None.

## Amendment 2026-12-30 — What another tool last said (DM-CI-1) (ADR-154)

> **Status:** Approved by the user 2026-12-30. **derivedFromHld:** 0.99.46 (ADR-154, decision 154). Owner: `ordin-register`, module `register`, its next forward step (SQLite): step 7 when DM-RG-6 is built first, step 6 otherwise; the later of the two takes the higher number. The two touch no common table in a way that depends on their order. Counterpart: RegisterService.md RGS-CI-3, RGS-CI-8.

- **DM-CI-1**

```sql
ALTER TABLE register_links ADD COLUMN supplied TEXT;   -- JSON object: the values of the last import; NULL = none known
```

Nothing is dropped, narrowed or filled in. The column is only read by RGS-CI-3 and RGS-CI-9, so going back means leaving it unread.

| Condition | Status | Code | Response Body |
|---|---|---|---|
| The step fails | the start stops; the file is as it was | `JRNL_MIGRATION_FAILED` (existing) | as today |
| A build from before this step opens the database | the start stops | `JRNL_SCHEMA_NEWER` (existing) | as today |

```gherkin
Feature: What another tool last said (DM-CI-1)
  Scenario: Happy path — a register in use
    Given links without the column
    When the step runs
    Then every link is as it was and supplied is NULL
  Scenario: Edge case — an empty database
    Then every step runs
  Scenario: Error path — the step fails
    Then JRNL_MIGRATION_FAILED is reported and the file is as it was
```

**Gaps:** None.
