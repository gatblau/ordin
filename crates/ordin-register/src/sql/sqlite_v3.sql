-- spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-2
-- spec: ordin-desktop/components/RegisterService#RGS-TP-2
-- module register, migration 3 (SQLite). Additive: no existing table is rebuilt and no existing row changes.
CREATE TABLE register_planning (
  id TEXT PRIMARY KEY,                 -- RegisterItemId
  record_kind TEXT NOT NULL CHECK (record_kind IN ('target','target_line','pattern','pattern_role','pattern_following','pattern_exception','pattern_link')),
  parent_id TEXT,                      -- target of a line; pattern of a role or following; following of an exception; else NULL
  subject_id TEXT,                     -- item of a line; application of a following; role of an exception; else NULL
  body TEXT NOT NULL,                  -- JSON of the PlanningRecord
  state TEXT NOT NULL CHECK (state IN ('new','clean','edited','deleted','conflicting','removed')),
  base_revision INTEGER CHECK (base_revision IS NULL OR base_revision >= 1),
  version INTEGER NOT NULL CHECK (version >= 1),
  provenance TEXT NOT NULL CHECK (provenance IN ('local','shared')),
  updated_at TEXT NOT NULL,
  CHECK ((record_kind IN ('target','pattern')) = (parent_id IS NULL))
);
CREATE INDEX register_planning_kind ON register_planning(record_kind, state);
CREATE INDEX register_planning_parent ON register_planning(parent_id, record_kind);
CREATE INDEX register_planning_subject ON register_planning(subject_id);
CREATE TABLE register_planning_versions (
  record_id TEXT NOT NULL REFERENCES register_planning(id),
  version INTEGER NOT NULL, body TEXT NOT NULL, recorded_at TEXT NOT NULL, recorded_to TEXT,
  PRIMARY KEY (record_id, version)
);
CREATE TABLE register_planning_conflicts (
  record_id TEXT PRIMARY KEY REFERENCES register_planning(id),
  theirs TEXT NOT NULL,                -- JSON of the pulled record, or null when it was deleted there
  theirs_revision INTEGER
);
ALTER TABLE register_settings ADD COLUMN last_planning_pull_revision INTEGER NOT NULL DEFAULT 0;
