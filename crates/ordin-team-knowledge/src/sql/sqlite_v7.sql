-- spec: ordin-desktop/components/TeamCarrier#team_carriers
-- team_knowledge step 7, SQLite (TeamCarrier.md, Data Model): each team workspace's carrier.
CREATE TABLE team_carriers (
    workspace_id  TEXT PRIMARY KEY,
    carrier       TEXT NOT NULL,      -- JSON of CarrierRef
    revision      TEXT,               -- JSON of CarrierRevision last received
    moved_to      TEXT,               -- JSON of CarrierRef when the old carrier is marked moved
    updated_at    TEXT NOT NULL
);

-- Backfill: one GitFolder row per team workspace that has a team folder today. Reads the existing
-- settings and changes none.
INSERT INTO team_carriers (workspace_id, carrier, revision, moved_to, updated_at)
    SELECT b.workspace_id,
           json_object('kind', 'git_folder',
                       'repository', 'https://' || b.host || '/' || b.repository || '.git',
                       'folder', b.folder),
           NULL, NULL, strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
    FROM team_knowledge_bindings b
    JOIN team_workspaces w ON w.workspace_id = b.workspace_id
    WHERE w.state = 'team';
