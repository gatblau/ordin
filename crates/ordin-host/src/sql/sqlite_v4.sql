-- OrdinHost.md OH-AK-6: ordin_menu_reads also records Add to knowledge. SQLite cannot change a
-- CHECK, so the table is rebuilt in the migration's one transaction, keeping every row.
-- Rollback: the reverse copy, keeping the add_to_memory rows only.
-- spec: ordin-desktop/components/OrdinHost#OH-AK-6
CREATE TABLE ordin_menu_reads_v4 (
  workspace_id  TEXT NOT NULL,
  action        TEXT NOT NULL CHECK (action IN ('add_to_memory','add_to_knowledge')),
  place_id      TEXT NOT NULL,
  relative_path TEXT NOT NULL CHECK (length(relative_path) BETWEEN 1 AND 4096),
  content_hash  TEXT NOT NULL CHECK (length(content_hash) = 64),
  run_id        TEXT NOT NULL,
  read_at       TEXT NOT NULL,
  PRIMARY KEY (workspace_id, action, place_id, relative_path)
);
INSERT INTO ordin_menu_reads_v4 (workspace_id, action, place_id, relative_path, content_hash, run_id, read_at)
  SELECT workspace_id, action, place_id, relative_path, content_hash, run_id, read_at FROM ordin_menu_reads;
DROP TABLE ordin_menu_reads;
ALTER TABLE ordin_menu_reads_v4 RENAME TO ordin_menu_reads;
