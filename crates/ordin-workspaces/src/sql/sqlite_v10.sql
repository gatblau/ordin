-- step (10, "functions shown") — DatabaseMigrations.md DM-WS-1.
-- spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-WS-1
CREATE TABLE workspace_functions (
    workspace_id  TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    function      TEXT NOT NULL CHECK (function IN ('architecture','minutes','email','telegram','slack')),
    shown         INTEGER NOT NULL CHECK (shown IN (0, 1)),
    changed_at    TEXT NOT NULL,
    PRIMARY KEY (workspace_id, function)
);
CREATE TABLE workspace_functions_undecided (
    workspace_id  TEXT PRIMARY KEY REFERENCES workspaces(id) ON DELETE CASCADE
);
INSERT INTO workspace_functions_undecided (workspace_id) SELECT id FROM workspaces;
