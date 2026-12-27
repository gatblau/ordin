-- spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-4
-- module register, migration 4 (SQLite). RegisterService.md *Named registers*, Data model.
CREATE TABLE register_registers (
  id TEXT PRIMARY KEY,                 -- RegisterId
  name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
  name_key TEXT NOT NULL UNIQUE,       -- the name trimmed, NFC, lower case; one name on one computer
  backend_id TEXT, team_id TEXT,
  last_pull_revision INTEGER NOT NULL DEFAULT 0, last_pull_at TEXT,
  last_planning_pull_revision INTEGER NOT NULL DEFAULT 0,
  adopt INTEGER NOT NULL DEFAULT 0 CHECK (adopt IN (0,1)),   -- 1 = made by this step; every workspace is still to be given it
  created_at TEXT NOT NULL,
  CHECK ((backend_id IS NULL) = (team_id IS NULL))
);
CREATE UNIQUE INDEX register_registers_team ON register_registers(backend_id, team_id) WHERE team_id IS NOT NULL;
CREATE UNIQUE INDEX register_registers_adopt ON register_registers(adopt) WHERE adopt = 1;
CREATE TABLE register_workspaces (
  workspace_id TEXT NOT NULL,
  register_id TEXT NOT NULL REFERENCES register_registers(id),
  role TEXT NOT NULL CHECK (role IN ('main','shown')),
  position INTEGER NOT NULL DEFAULT 0, -- order of the shown ones
  PRIMARY KEY (workspace_id, register_id)
);
CREATE UNIQUE INDEX register_workspaces_main ON register_workspaces(workspace_id) WHERE role = 'main';
CREATE INDEX register_workspaces_register ON register_workspaces(register_id);
-- The register of before, when there was anything in it.
INSERT INTO register_registers (id, name, name_key, backend_id, team_id, last_pull_revision, last_pull_at, last_planning_pull_revision, adopt, created_at)
SELECT '00000000-0000-7000-8000-000000000001', 'My architecture', 'my architecture',
       CASE WHEN s.team_id IS NULL THEN NULL ELSE s.backend_id END, CASE WHEN s.backend_id IS NULL THEN NULL ELSE s.team_id END,
       coalesce(s.last_pull_revision, 0), s.last_pull_at, coalesce(s.last_planning_pull_revision, 0), 1, strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM (SELECT 1) LEFT JOIN register_settings s ON s.id = 1
WHERE s.team_id IS NOT NULL OR EXISTS (SELECT 1 FROM register_items) OR EXISTS (SELECT 1 FROM register_planning)
   OR EXISTS (SELECT 1 FROM register_access);

DROP TRIGGER register_fts_insert; DROP TRIGGER register_fts_update; DROP TRIGGER register_fts_delete;
DROP TABLE register_fts;
DROP INDEX register_items_type; DROP INDEX register_items_rel_from; DROP INDEX register_items_rel_to; DROP INDEX register_items_radar;
DROP INDEX register_items_maturity; DROP INDEX register_items_portfolio;
DROP INDEX register_planning_kind; DROP INDEX register_planning_parent; DROP INDEX register_planning_subject;
ALTER TABLE register_items RENAME TO old_register_items;
ALTER TABLE register_versions RENAME TO old_register_versions;
ALTER TABLE register_links RENAME TO old_register_links;
ALTER TABLE register_conflicts RENAME TO old_register_conflicts;
ALTER TABLE register_publish_requests RENAME TO old_register_publish_requests;
ALTER TABLE register_proposed_deletions RENAME TO old_register_proposed_deletions;
ALTER TABLE register_planning RENAME TO old_register_planning;
ALTER TABLE register_planning_versions RENAME TO old_register_planning_versions;
ALTER TABLE register_planning_conflicts RENAME TO old_register_planning_conflicts;

CREATE TABLE register_items (
  row INTEGER PRIMARY KEY,             -- the row of register_fts; kept by every copy of the database
  register_id TEXT NOT NULL REFERENCES register_registers(id),
  id TEXT NOT NULL,                    -- RegisterItemId; one id may be in several registers
  item_kind TEXT NOT NULL CHECK (item_kind IN ('element','relation','field_decl')),
  core_type TEXT, rel_kind TEXT, rel_from TEXT, rel_to TEXT,
  body TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('new','clean','edited','deleted','conflicting','removed')),
  base_revision INTEGER CHECK (base_revision IS NULL OR base_revision >= 1),
  version INTEGER NOT NULL CHECK (version >= 1),
  provenance TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  criticality TEXT CHECK (criticality IS NULL OR criticality IN ('none','low','medium','high','mission_critical')),
  radar_ring TEXT CHECK (radar_ring IS NULL OR radar_ring IN ('none','adopt','trial','assess','hold')),
  radar_quadrant TEXT CHECK (radar_quadrant IS NULL OR radar_quadrant IN ('none','techniques','tools','platforms','languages_and_frameworks')),
  maturity_current INTEGER CHECK (maturity_current IS NULL OR maturity_current BETWEEN 0 AND 5),
  maturity_target INTEGER CHECK (maturity_target IS NULL OR maturity_target BETWEEN 0 AND 5),
  maturity_assessed_on TEXT, start_date TEXT, end_date TEXT,
  business_fit TEXT CHECK (business_fit IS NULL OR business_fit IN ('poor','insufficient','adequate','excellent')),
  technical_fit TEXT CHECK (technical_fit IS NULL OR technical_fit IN ('poor','insufficient','adequate','excellent')),
  UNIQUE (register_id, id),
  FOREIGN KEY (register_id, rel_from) REFERENCES register_items(register_id, id),
  FOREIGN KEY (register_id, rel_to) REFERENCES register_items(register_id, id),
  CHECK (start_date IS NULL OR end_date IS NULL OR end_date >= start_date),
  CHECK (item_kind = 'element' OR (criticality IS NULL AND radar_ring IS NULL AND radar_quadrant IS NULL AND maturity_current IS NULL
         AND maturity_target IS NULL AND maturity_assessed_on IS NULL AND start_date IS NULL AND end_date IS NULL))
);
INSERT INTO register_items (register_id, id, item_kind, core_type, rel_kind, rel_from, rel_to, body, state, base_revision, version, provenance, updated_at,
  criticality, radar_ring, radar_quadrant, maturity_current, maturity_target, maturity_assessed_on, start_date, end_date, business_fit, technical_fit)
SELECT '00000000-0000-7000-8000-000000000001', id, item_kind, core_type, rel_kind, rel_from, rel_to, body, state, base_revision, version, provenance, updated_at,
  criticality, radar_ring, radar_quadrant, maturity_current, maturity_target, maturity_assessed_on, start_date, end_date, business_fit, technical_fit
FROM old_register_items;
CREATE INDEX register_items_type ON register_items(register_id, core_type, state);
CREATE INDEX register_items_rel_from ON register_items(register_id, rel_from, rel_kind);
CREATE INDEX register_items_rel_to ON register_items(register_id, rel_to, rel_kind);
CREATE INDEX register_items_radar ON register_items(register_id, radar_ring, radar_quadrant) WHERE core_type = 'it_component';
CREATE INDEX register_items_maturity ON register_items(register_id, maturity_current) WHERE core_type = 'business_capability';
CREATE INDEX register_items_portfolio ON register_items(register_id, business_fit, technical_fit) WHERE core_type = 'application';
CREATE TABLE register_versions (
  register_id TEXT NOT NULL, item_id TEXT NOT NULL, version INTEGER NOT NULL, body TEXT NOT NULL, recorded_at TEXT NOT NULL, recorded_to TEXT,
  PRIMARY KEY (register_id, item_id, version),
  FOREIGN KEY (register_id, item_id) REFERENCES register_items(register_id, id)
);
INSERT INTO register_versions SELECT '00000000-0000-7000-8000-000000000001', item_id, version, body, recorded_at, recorded_to FROM old_register_versions;
CREATE TABLE register_links (
  register_id TEXT NOT NULL, item_id TEXT NOT NULL, connector TEXT NOT NULL, scope TEXT NOT NULL, external_id TEXT NOT NULL,
  external_revision TEXT, exchanged_at TEXT NOT NULL,
  PRIMARY KEY (register_id, item_id, connector, scope),
  UNIQUE (register_id, connector, scope, external_id),
  FOREIGN KEY (register_id, item_id) REFERENCES register_items(register_id, id)
);
INSERT INTO register_links SELECT '00000000-0000-7000-8000-000000000001', item_id, connector, scope, external_id, external_revision, exchanged_at FROM old_register_links;
CREATE TABLE register_conflicts (
  register_id TEXT NOT NULL, item_id TEXT NOT NULL, theirs TEXT NOT NULL, theirs_revision INTEGER, source TEXT NOT NULL,
  PRIMARY KEY (register_id, item_id),
  FOREIGN KEY (register_id, item_id) REFERENCES register_items(register_id, id)
);
INSERT INTO register_conflicts SELECT '00000000-0000-7000-8000-000000000001', item_id, theirs, theirs_revision, source FROM old_register_conflicts;
CREATE TABLE register_publish_requests (
  approval_id TEXT PRIMARY KEY, register_id TEXT NOT NULL, change_set_hash TEXT NOT NULL, run_id TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('pending','sent','refused','rejected','withdrawn','expired')),
  created_at TEXT NOT NULL             -- no reference: the record of a publish outlives its register
);
INSERT INTO register_publish_requests SELECT approval_id, '00000000-0000-7000-8000-000000000001', change_set_hash, run_id, state, created_at FROM old_register_publish_requests;
CREATE TABLE register_proposed_deletions (
  id TEXT PRIMARY KEY, register_id TEXT NOT NULL, item_id TEXT NOT NULL, connector TEXT NOT NULL,
  reason TEXT NOT NULL, state TEXT NOT NULL CHECK (state IN ('proposed','confirmed','declined')), created_at TEXT NOT NULL,
  FOREIGN KEY (register_id, item_id) REFERENCES register_items(register_id, id)
);
INSERT INTO register_proposed_deletions SELECT id, '00000000-0000-7000-8000-000000000001', item_id, connector, reason, state, created_at FROM old_register_proposed_deletions;
CREATE TABLE register_planning (
  register_id TEXT NOT NULL REFERENCES register_registers(id),
  id TEXT NOT NULL,
  record_kind TEXT NOT NULL CHECK (record_kind IN ('target','target_line','pattern','pattern_role','pattern_following','pattern_exception','pattern_link')),
  parent_id TEXT, subject_id TEXT, body TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('new','clean','edited','deleted','conflicting','removed')),
  base_revision INTEGER CHECK (base_revision IS NULL OR base_revision >= 1),
  version INTEGER NOT NULL CHECK (version >= 1),
  provenance TEXT NOT NULL CHECK (provenance IN ('local','shared')),
  updated_at TEXT NOT NULL,
  PRIMARY KEY (register_id, id),
  CHECK ((record_kind IN ('target','pattern')) = (parent_id IS NULL))
);
INSERT INTO register_planning SELECT '00000000-0000-7000-8000-000000000001', id, record_kind, parent_id, subject_id, body, state, base_revision, version, provenance, updated_at FROM old_register_planning;
CREATE INDEX register_planning_kind ON register_planning(register_id, record_kind, state);
CREATE INDEX register_planning_parent ON register_planning(register_id, parent_id, record_kind);
CREATE INDEX register_planning_subject ON register_planning(register_id, subject_id);
CREATE TABLE register_planning_versions (
  register_id TEXT NOT NULL, record_id TEXT NOT NULL, version INTEGER NOT NULL, body TEXT NOT NULL, recorded_at TEXT NOT NULL, recorded_to TEXT,
  PRIMARY KEY (register_id, record_id, version),
  FOREIGN KEY (register_id, record_id) REFERENCES register_planning(register_id, id)
);
INSERT INTO register_planning_versions SELECT '00000000-0000-7000-8000-000000000001', record_id, version, body, recorded_at, recorded_to FROM old_register_planning_versions;
CREATE TABLE register_planning_conflicts (
  register_id TEXT NOT NULL, record_id TEXT NOT NULL, theirs TEXT NOT NULL, theirs_revision INTEGER,
  PRIMARY KEY (register_id, record_id),
  FOREIGN KEY (register_id, record_id) REFERENCES register_planning(register_id, id)
);
INSERT INTO register_planning_conflicts SELECT '00000000-0000-7000-8000-000000000001', record_id, theirs, theirs_revision FROM old_register_planning_conflicts;

DROP TABLE old_register_planning_conflicts; DROP TABLE old_register_planning_versions; DROP TABLE old_register_planning;
DROP TABLE old_register_proposed_deletions; DROP TABLE old_register_publish_requests; DROP TABLE old_register_conflicts;
DROP TABLE old_register_links; DROP TABLE old_register_versions;
-- Dropping a table looks for rows that name each of its rows; without these two the time grows with the square of their number.
CREATE INDEX old_register_items_from ON old_register_items(rel_from);
CREATE INDEX old_register_items_to ON old_register_items(rel_to);
DROP TABLE old_register_items;
DROP TABLE register_settings;          -- its one row is now in register_registers

CREATE VIRTUAL TABLE register_fts USING fts5(name, description, tags, content='', tokenize='unicode61');
INSERT INTO register_fts(rowid, name, description, tags)
SELECT row, json_extract(body, '$.name'), coalesce(json_extract(body, '$.description'), ''), coalesce(json_extract(body, '$.tags'), '')
FROM register_items WHERE item_kind = 'element';
CREATE TRIGGER register_fts_insert AFTER INSERT ON register_items WHEN new.item_kind = 'element' BEGIN
  INSERT INTO register_fts(rowid, name, description, tags)
  VALUES (new.row, json_extract(new.body, '$.name'), coalesce(json_extract(new.body, '$.description'), ''), coalesce(json_extract(new.body, '$.tags'), ''));
END;
CREATE TRIGGER register_fts_update AFTER UPDATE OF body ON register_items WHEN new.item_kind = 'element' BEGIN
  INSERT INTO register_fts(register_fts, rowid, name, description, tags)
  VALUES ('delete', old.row, json_extract(old.body, '$.name'), coalesce(json_extract(old.body, '$.description'), ''), coalesce(json_extract(old.body, '$.tags'), ''));
  INSERT INTO register_fts(rowid, name, description, tags)
  VALUES (new.row, json_extract(new.body, '$.name'), coalesce(json_extract(new.body, '$.description'), ''), coalesce(json_extract(new.body, '$.tags'), ''));
END;
CREATE TRIGGER register_fts_delete AFTER DELETE ON register_items WHEN old.item_kind = 'element' BEGIN
  INSERT INTO register_fts(register_fts, rowid, name, description, tags)
  VALUES ('delete', old.row, json_extract(old.body, '$.name'), coalesce(json_extract(old.body, '$.description'), ''), coalesce(json_extract(old.body, '$.tags'), ''));
END;
