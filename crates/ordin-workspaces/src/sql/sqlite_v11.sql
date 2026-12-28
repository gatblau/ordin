-- step (11, "more functions hidden") — DatabaseMigrations.md DM-WS-2. The table is made again because
-- its rule on the names cannot be changed in place; every row is kept.
-- spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-WS-2
CREATE TABLE workspace_functions_new (
    workspace_id  TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    function      TEXT NOT NULL CHECK (function IN ('agents','architecture','dashboards','minutes','email','telegram','slack','knowledge')),
    shown         INTEGER NOT NULL CHECK (shown IN (0, 1)),
    changed_at    TEXT NOT NULL,
    PRIMARY KEY (workspace_id, function)
);
INSERT INTO workspace_functions_new (workspace_id, function, shown, changed_at)
    SELECT workspace_id, function, shown, changed_at FROM workspace_functions;
DROP TABLE workspace_functions;
ALTER TABLE workspace_functions_new RENAME TO workspace_functions;
