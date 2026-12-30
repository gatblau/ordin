-- spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-3
-- team_knowledge step 8, SQLite: the register a team workspace names, and the place declined here.
CREATE TABLE team_workspace_registers (
    workspace_id    TEXT PRIMARY KEY REFERENCES team_workspaces(workspace_id) ON DELETE CASCADE,
    register        TEXT,              -- JSON TeamRegister as chosen here or taken from the team; NULL: none
    synced          TEXT,              -- the same as last sent or taken
    declined_place  TEXT               -- JSON FolderPlace
);
