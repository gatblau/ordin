-- The agent builder's tables (AuthoringService.md, Data Model additions, ADR-142).
-- New tables only: undoing this migration drops them, which loses only builder records.
-- spec: ordin-desktop/components/AuthoringService#AB-1
CREATE TABLE descriptions (
  id TEXT PRIMARY KEY, workspace_id TEXT NOT NULL, kind TEXT NOT NULL CHECK (kind IN ('role','duty')),
  title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 120), status TEXT NOT NULL CHECK (status IN ('interviewing','complete','stopped')),
  refusals TEXT NOT NULL DEFAULT '{}', open_findings TEXT NOT NULL DEFAULT '[]', created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
  UNIQUE (workspace_id, title));
CREATE TABLE description_items (
  description_id TEXT NOT NULL REFERENCES descriptions(id) ON DELETE CASCADE, evidence TEXT NOT NULL, section TEXT NOT NULL,
  text TEXT NOT NULL CHECK (length(text) BETWEEN 1 AND 2000), source TEXT NOT NULL, superseded_by TEXT, created_at TEXT NOT NULL,
  PRIMARY KEY (description_id, evidence));
CREATE TABLE description_confirmations (
  description_id TEXT NOT NULL REFERENCES descriptions(id) ON DELETE CASCADE, section TEXT NOT NULL, confirmed_at TEXT NOT NULL);
-- spec: ordin-desktop/components/AuthoringService#AB-13
CREATE TABLE builder_runs (
  id TEXT PRIMARY KEY, workspace_id TEXT NOT NULL, operation TEXT NOT NULL, description_id TEXT REFERENCES descriptions(id),
  source_ref TEXT, status TEXT NOT NULL, stop_reason TEXT, round INTEGER NOT NULL DEFAULT 0 CHECK (round BETWEEN 0 AND 5),
  round_cap INTEGER NOT NULL CHECK (round_cap BETWEEN 1 AND 5), authority TEXT, strategy TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
CREATE TABLE builder_verdicts (
  run_id TEXT NOT NULL REFERENCES builder_runs(id) ON DELETE CASCADE, round INTEGER NOT NULL, part TEXT NOT NULL, criterion TEXT NOT NULL,
  pass INTEGER NOT NULL, feedback TEXT NOT NULL DEFAULT '', needs_fact INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (run_id, round, part, criterion));
CREATE TABLE builder_waivers (
  run_id TEXT NOT NULL REFERENCES builder_runs(id) ON DELETE CASCADE, part TEXT NOT NULL, criterion TEXT NOT NULL, waived_at TEXT NOT NULL,
  PRIMARY KEY (run_id, part, criterion));
CREATE INDEX builder_runs_workspace ON builder_runs(workspace_id, updated_at);
-- A run's plan and stop detail, the parts the builder submits each round, the statements a fix
-- removes and an improvement's proposal, in the same single forward migration.
-- spec: ordin-desktop/components/AuthoringService#AB-16
-- spec: ordin-desktop/components/AuthoringService#AB-16b
CREATE TABLE builder_run_detail (
  run_id TEXT PRIMARY KEY REFERENCES builder_runs(id) ON DELETE CASCADE, folder TEXT NOT NULL,
  reviewer_run_id TEXT, detail TEXT NOT NULL DEFAULT '{}');
CREATE TABLE builder_parts (
  run_id TEXT NOT NULL REFERENCES builder_runs(id) ON DELETE CASCADE, round INTEGER NOT NULL, part TEXT NOT NULL,
  kind TEXT NOT NULL, fields TEXT NOT NULL, elements TEXT NOT NULL DEFAULT '[]', PRIMARY KEY (run_id, round, part));
-- spec: ordin-desktop/components/AuthoringService#AB-20
CREATE TABLE builder_removed (
  run_id TEXT NOT NULL REFERENCES builder_runs(id) ON DELETE CASCADE, statement TEXT NOT NULL, part TEXT NOT NULL,
  reason TEXT, PRIMARY KEY (run_id, statement));
CREATE TABLE builder_proposals (
  run_id TEXT NOT NULL REFERENCES builder_runs(id) ON DELETE CASCADE, entry INTEGER NOT NULL, feedback TEXT NOT NULL,
  part TEXT, reason TEXT, accepted_at TEXT, PRIMARY KEY (run_id, entry));
