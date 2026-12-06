-- Migration step 7 of module `workspaces` (SQLite, additive): whether workflows may commit to their own
-- branch in each linked repository of a workspace. A repository with no row reads as off.
-- spec: ordin-desktop/components/WorkspaceService#WS-CC-2
CREATE TABLE workspace_code_settings (
    workspace_id          TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    place_id              TEXT NOT NULL,
    workflows_may_commit  INTEGER NOT NULL CHECK (workflows_may_commit IN (0, 1)),
    changed_at            TEXT NOT NULL,
    PRIMARY KEY (workspace_id, place_id)
);
