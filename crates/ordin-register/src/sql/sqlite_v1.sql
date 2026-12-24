-- spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-1
-- module register, migration 1 (SQLite). RegisterService.md *Data Model*.
CREATE TABLE register_items (
  id TEXT PRIMARY KEY,                 -- RegisterItemId
  item_kind TEXT NOT NULL CHECK (item_kind IN ('element','relation','field_decl')),
  core_type TEXT,                      -- element: CoreType; relation/field_decl: NULL
  rel_kind TEXT, rel_from TEXT REFERENCES register_items(id), rel_to TEXT REFERENCES register_items(id),
  body TEXT NOT NULL,                  -- JSON of Element, Relation or ExtraFieldDecl
  state TEXT NOT NULL CHECK (state IN ('new','clean','edited','deleted','conflicting','removed')),
  base_revision INTEGER CHECK (base_revision IS NULL OR base_revision >= 1),
  version INTEGER NOT NULL CHECK (version >= 1),
  provenance TEXT NOT NULL,            -- 'local' | 'shared' | 'connector:<name>'
  updated_at TEXT NOT NULL,
  -- planning-view core fields: element rows only, copied from body so that filters and reports can use them;
  -- NULL = the type has no such field (or, for maturity, not assessed); body stays the source of truth
  criticality TEXT CHECK (criticality IS NULL OR criticality IN ('none','low','medium','high','mission_critical')),
  radar_ring TEXT CHECK (radar_ring IS NULL OR radar_ring IN ('none','adopt','trial','assess','hold')),
  radar_quadrant TEXT CHECK (radar_quadrant IS NULL OR radar_quadrant IN ('none','techniques','tools','platforms','languages_and_frameworks')),
  maturity_current INTEGER CHECK (maturity_current IS NULL OR maturity_current BETWEEN 0 AND 5),   -- 0 = L0 (assessed as absent)
  maturity_target INTEGER CHECK (maturity_target IS NULL OR maturity_target BETWEEN 0 AND 5),
  maturity_assessed_on TEXT,
  start_date TEXT,                     -- body field `start` (initiative, objective)
  end_date TEXT,                       -- body field `end`
  CHECK (start_date IS NULL OR end_date IS NULL OR end_date >= start_date),
  CHECK (item_kind = 'element' OR (criticality IS NULL AND radar_ring IS NULL AND radar_quadrant IS NULL AND maturity_current IS NULL
         AND maturity_target IS NULL AND maturity_assessed_on IS NULL AND start_date IS NULL AND end_date IS NULL))
);
CREATE INDEX register_items_type ON register_items(core_type, state);
CREATE INDEX register_items_rel_from ON register_items(rel_from, rel_kind);
CREATE INDEX register_items_rel_to ON register_items(rel_to, rel_kind);
CREATE INDEX register_items_radar ON register_items(radar_ring, radar_quadrant) WHERE core_type = 'it_component';
CREATE INDEX register_items_maturity ON register_items(maturity_current) WHERE core_type = 'business_capability';
CREATE TABLE register_versions (
  item_id TEXT NOT NULL REFERENCES register_items(id),
  version INTEGER NOT NULL,
  body TEXT NOT NULL,
  recorded_at TEXT NOT NULL,
  recorded_to TEXT,
  PRIMARY KEY (item_id, version)
);
CREATE TABLE register_links (
  item_id TEXT NOT NULL REFERENCES register_items(id),
  connector TEXT NOT NULL, scope TEXT NOT NULL, external_id TEXT NOT NULL,
  external_revision TEXT, exchanged_at TEXT NOT NULL,
  PRIMARY KEY (item_id, connector, scope),
  UNIQUE (connector, scope, external_id)
);
CREATE TABLE register_conflicts (
  item_id TEXT PRIMARY KEY REFERENCES register_items(id),
  theirs TEXT NOT NULL,                -- JSON of the pulled or imported body
  theirs_revision INTEGER, source TEXT NOT NULL
);
CREATE TABLE register_access (
  workspace_id TEXT NOT NULL, agent_instance_id TEXT NOT NULL,
  level TEXT NOT NULL CHECK (level IN ('read','read_and_edit','read_edit_and_ask_to_publish')),
  PRIMARY KEY (workspace_id, agent_instance_id)
);
CREATE TABLE register_publish_requests (
  approval_id TEXT PRIMARY KEY, change_set_hash TEXT NOT NULL, run_id TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('pending','sent','refused','rejected','withdrawn','expired')),
  created_at TEXT NOT NULL
);
CREATE TABLE register_proposed_deletions (
  id TEXT PRIMARY KEY, item_id TEXT NOT NULL REFERENCES register_items(id), connector TEXT NOT NULL,
  reason TEXT NOT NULL, state TEXT NOT NULL CHECK (state IN ('proposed','confirmed','declined')), created_at TEXT NOT NULL
);
CREATE TABLE register_settings (
  id INTEGER PRIMARY KEY CHECK (id = 1), backend_id TEXT, team_id TEXT,
  last_pull_revision INTEGER NOT NULL DEFAULT 0, last_pull_at TEXT
);
CREATE VIRTUAL TABLE register_fts USING fts5(name, description, tags, content='', tokenize='unicode61');
-- The triggers keep register_fts in step with the element rows of register_items on insert, update
-- and delete. register_fts is contentless, so a delete names the old values it indexed.
CREATE TRIGGER register_fts_insert AFTER INSERT ON register_items WHEN new.item_kind = 'element' BEGIN
  INSERT INTO register_fts(rowid, name, description, tags)
  VALUES (new.rowid, json_extract(new.body, '$.name'), coalesce(json_extract(new.body, '$.description'), ''),
          coalesce(json_extract(new.body, '$.tags'), ''));
END;
CREATE TRIGGER register_fts_update AFTER UPDATE OF body ON register_items WHEN new.item_kind = 'element' BEGIN
  INSERT INTO register_fts(register_fts, rowid, name, description, tags)
  VALUES ('delete', old.rowid, json_extract(old.body, '$.name'), coalesce(json_extract(old.body, '$.description'), ''),
          coalesce(json_extract(old.body, '$.tags'), ''));
  INSERT INTO register_fts(rowid, name, description, tags)
  VALUES (new.rowid, json_extract(new.body, '$.name'), coalesce(json_extract(new.body, '$.description'), ''),
          coalesce(json_extract(new.body, '$.tags'), ''));
END;
CREATE TRIGGER register_fts_delete AFTER DELETE ON register_items WHEN old.item_kind = 'element' BEGIN
  INSERT INTO register_fts(register_fts, rowid, name, description, tags)
  VALUES ('delete', old.rowid, json_extract(old.body, '$.name'), coalesce(json_extract(old.body, '$.description'), ''),
          coalesce(json_extract(old.body, '$.tags'), ''));
END;
