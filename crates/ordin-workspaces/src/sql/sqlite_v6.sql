-- Migration step 6 of module `workspaces` (SQLite, additive): groups of the Documents tree.
-- A group with a folder on disk needs no row; `folder_made` is 1 when Ordin made that folder.
-- spec: ordin-desktop/components/WorkspaceService#WS-GR-12
CREATE TABLE document_groups (
    workspace_id  TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    path          TEXT NOT NULL CHECK (length(path) BETWEEN 1 AND 2048),
    folder_made   INTEGER NOT NULL DEFAULT 0 CHECK (folder_made IN (0, 1)),
    in_bin        INTEGER NOT NULL DEFAULT 0 CHECK (in_bin IN (0, 1)),
    added_at      TEXT NOT NULL,
    PRIMARY KEY (workspace_id, path)
);
