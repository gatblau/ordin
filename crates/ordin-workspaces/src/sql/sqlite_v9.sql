-- step (9, "principles") — WorkspaceService.md WS-PR-2 (ADR-128; amended 2026-12-12 to step 9).
-- spec: ordin-desktop/components/WorkspaceService#WS-PR-2
CREATE TABLE workspace_principles (
    workspace_id  TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    kind          TEXT NOT NULL CHECK (kind IN ('principle', 'boundary')),
    position      INTEGER NOT NULL CHECK (position BETWEEN 1 AND 20),
    text          TEXT NOT NULL CHECK (length(text) BETWEEN 1 AND 300),
    PRIMARY KEY (workspace_id, kind, position)
);
CREATE TABLE workspace_autonomy (
    workspace_id  TEXT PRIMARY KEY REFERENCES workspaces(id) ON DELETE CASCADE,
    autonomy_on   INTEGER NOT NULL CHECK (autonomy_on IN (0, 1)),
    changed_at    TEXT NOT NULL
);
