-- spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-6
-- module register, migration 6 (SQLite). RegisterService.md *The register shared through a repository*, Data model.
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
