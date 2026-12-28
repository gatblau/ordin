-- spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-5
-- module register, migration 5 (SQLite). RegisterService.md *Architecture principles*, Data model.
DROP INDEX register_planning_kind; DROP INDEX register_planning_parent; DROP INDEX register_planning_subject;
ALTER TABLE register_planning RENAME TO old_register_planning;
ALTER TABLE register_planning_versions RENAME TO old_register_planning_versions;
ALTER TABLE register_planning_conflicts RENAME TO old_register_planning_conflicts;
CREATE TABLE register_planning (
  register_id TEXT NOT NULL REFERENCES register_registers(id),
  id TEXT NOT NULL,
  record_kind TEXT NOT NULL CHECK (record_kind IN ('target','target_line','pattern','pattern_role','pattern_following','pattern_exception','pattern_link',
    'principle','principle_assessment','principle_exception')),
  parent_id TEXT, subject_id TEXT, body TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('new','clean','edited','deleted','conflicting','removed')),
  base_revision INTEGER CHECK (base_revision IS NULL OR base_revision >= 1),
  version INTEGER NOT NULL CHECK (version >= 1),
  provenance TEXT NOT NULL CHECK (provenance IN ('local','shared')),
  updated_at TEXT NOT NULL,
  PRIMARY KEY (register_id, id),
  CHECK ((record_kind IN ('target','pattern','principle')) = (parent_id IS NULL))
);
INSERT INTO register_planning (register_id, id, record_kind, parent_id, subject_id, body, state, base_revision, version, provenance, updated_at)
SELECT register_id, id, record_kind, parent_id, subject_id, body, state, base_revision, version, provenance, updated_at FROM old_register_planning;
CREATE INDEX register_planning_kind ON register_planning(register_id, record_kind, state);
CREATE INDEX register_planning_parent ON register_planning(register_id, parent_id, record_kind);
CREATE INDEX register_planning_subject ON register_planning(register_id, subject_id);
CREATE TABLE register_planning_versions (
  register_id TEXT NOT NULL, record_id TEXT NOT NULL, version INTEGER NOT NULL, body TEXT NOT NULL, recorded_at TEXT NOT NULL, recorded_to TEXT,
  PRIMARY KEY (register_id, record_id, version),
  FOREIGN KEY (register_id, record_id) REFERENCES register_planning(register_id, id)
);
INSERT INTO register_planning_versions (register_id, record_id, version, body, recorded_at, recorded_to)
SELECT register_id, record_id, version, body, recorded_at, recorded_to FROM old_register_planning_versions;
CREATE TABLE register_planning_conflicts (
  register_id TEXT NOT NULL, record_id TEXT NOT NULL, theirs TEXT NOT NULL, theirs_revision INTEGER,
  PRIMARY KEY (register_id, record_id),
  FOREIGN KEY (register_id, record_id) REFERENCES register_planning(register_id, id)
);
INSERT INTO register_planning_conflicts (register_id, record_id, theirs, theirs_revision)
SELECT register_id, record_id, theirs, theirs_revision FROM old_register_planning_conflicts;
DROP TABLE old_register_planning_conflicts; DROP TABLE old_register_planning_versions; DROP TABLE old_register_planning;
