-- spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-31
-- Minutes a person chose to share with the team, and each shared meeting's file key.
CREATE TABLE team_shared_minutes (
    minutes_id    TEXT PRIMARY KEY CHECK (length(minutes_id) = 36),
    workspace_id  TEXT NOT NULL REFERENCES team_workspaces(workspace_id) ON DELETE CASCADE,
    shared_at     TEXT NOT NULL
);
CREATE INDEX team_shared_minutes_ws ON team_shared_minutes (workspace_id);
CREATE TABLE team_workspace_minutes (
    workspace_id  TEXT NOT NULL REFERENCES team_workspaces(workspace_id) ON DELETE CASCADE,
    key           TEXT NOT NULL CHECK (length(key) = 36),
    minutes_id    TEXT NOT NULL,
    PRIMARY KEY (workspace_id, key)
);
CREATE UNIQUE INDEX team_workspace_minutes_id ON team_workspace_minutes (minutes_id);

-- TW-SY-31 item 4: a minutes file has its own record kind; SQLite cannot widen a CHECK, so the
-- table is rebuilt with the same columns and rows.
CREATE TABLE team_sync_files_v6 (
    workspace_id  TEXT NOT NULL REFERENCES team_workspaces(workspace_id) ON DELETE CASCADE,
    path          TEXT NOT NULL CHECK (length(CAST(path AS BLOB)) BETWEEN 1 AND 1200),
    kind          TEXT NOT NULL CHECK (kind IN ('workflow','document','documents_folder','agent','dashboard','minutes')),
    blob          TEXT NOT NULL CHECK (length(blob) = 40),
    local_sha256  TEXT CHECK (local_sha256 IS NULL OR length(local_sha256) = 64),
    synced_at     TEXT NOT NULL,
    PRIMARY KEY (workspace_id, path)
);
INSERT INTO team_sync_files_v6 (workspace_id, path, kind, blob, local_sha256, synced_at)
    SELECT workspace_id, path, kind, blob, local_sha256, synced_at FROM team_sync_files;
DROP TABLE team_sync_files;
ALTER TABLE team_sync_files_v6 RENAME TO team_sync_files;
