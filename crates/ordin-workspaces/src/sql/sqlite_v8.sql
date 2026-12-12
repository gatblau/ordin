-- spec: ordin-desktop/components/WorkspaceService#WS-SY-7
-- Team documents folders of a team workspace and the files this person changed in them (ADR-141).
CREATE TABLE team_documents_folders (
    workspace_id  TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    key           TEXT NOT NULL CHECK (length(key) = 36),
    place_id      TEXT NOT NULL,
    name          TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    created_at    TEXT NOT NULL,
    ended_at      TEXT,
    PRIMARY KEY (workspace_id, key)
);
CREATE TABLE team_document_files (
    workspace_id   TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    key            TEXT NOT NULL,
    path           TEXT NOT NULL CHECK (length(CAST(path AS BLOB)) BETWEEN 1 AND 1024),
    sha256         TEXT NOT NULL CHECK (length(sha256) = 64),
    size_bytes     INTEGER NOT NULL CHECK (size_bytes >= 0),
    sent_sha256    TEXT,
    synced_sha256  TEXT,
    removed        INTEGER NOT NULL DEFAULT 0 CHECK (removed IN (0,1)),
    changed_at     TEXT NOT NULL,
    PRIMARY KEY (workspace_id, key, path),
    FOREIGN KEY (workspace_id, key) REFERENCES team_documents_folders(workspace_id, key) ON DELETE CASCADE
);
