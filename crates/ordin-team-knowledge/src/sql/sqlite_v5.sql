-- team_knowledge step 5, SQLite (TeamKnowledgeService.md amendment 2026-12-12, ADR-141, Data Model):
-- five nullable or defaulted columns on team_workspaces and four new tables. Additive only.
-- spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-16
-- TW-SY-16 to TW-SY-19 amend this unreleased step in place: kind 'dashboard' and
-- team_workspace_dashboards.
ALTER TABLE team_workspaces ADD COLUMN sync_approval_id TEXT CHECK (sync_approval_id IS NULL OR length(sync_approval_id) = 36);
ALTER TABLE team_workspaces ADD COLUMN sync_approved_at TEXT;
ALTER TABLE team_workspaces ADD COLUMN sync_paused INTEGER NOT NULL DEFAULT 0 CHECK (sync_paused IN (0,1));
ALTER TABLE team_workspaces ADD COLUMN sync_paused_at TEXT;
ALTER TABLE team_workspaces ADD COLUMN last_synced_at TEXT;

CREATE TABLE team_workspace_workflows (
    workspace_id  TEXT NOT NULL REFERENCES team_workspaces(workspace_id) ON DELETE CASCADE,
    key           TEXT NOT NULL CHECK (length(key) = 36),
    workflow_id   TEXT NOT NULL,
    PRIMARY KEY (workspace_id, key)
);
CREATE UNIQUE INDEX team_workspace_workflows_id ON team_workspace_workflows (workflow_id);
CREATE TABLE team_workspace_documents (
    workspace_id    TEXT NOT NULL REFERENCES team_workspaces(workspace_id) ON DELETE CASCADE,
    key             TEXT,
    source_link_id  TEXT,
    state           TEXT NOT NULL CHECK (state IN ('copied','declined')),
    reason          TEXT CHECK (reason IS NULL OR reason IN ('person','too_large')),
    name            TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    decided_at      TEXT NOT NULL,
    CHECK ((state = 'copied') = (key IS NOT NULL))
);
CREATE UNIQUE INDEX team_workspace_documents_key ON team_workspace_documents (workspace_id, key) WHERE key IS NOT NULL;
CREATE UNIQUE INDEX team_workspace_documents_link ON team_workspace_documents (source_link_id) WHERE source_link_id IS NOT NULL;
CREATE TABLE team_sync_files (
    workspace_id  TEXT NOT NULL REFERENCES team_workspaces(workspace_id) ON DELETE CASCADE,
    path          TEXT NOT NULL CHECK (length(CAST(path AS BLOB)) BETWEEN 1 AND 1200),
    kind          TEXT NOT NULL CHECK (kind IN ('workflow','document','documents_folder','agent','dashboard')),
    blob          TEXT NOT NULL CHECK (length(blob) = 40),
    local_sha256  TEXT CHECK (local_sha256 IS NULL OR length(local_sha256) = 64),
    synced_at     TEXT NOT NULL,
    PRIMARY KEY (workspace_id, path)
);
CREATE TABLE team_workspace_dashboards (
    workspace_id  TEXT NOT NULL REFERENCES team_workspaces(workspace_id) ON DELETE CASCADE,
    key           TEXT NOT NULL CHECK (length(key) = 36),
    dashboard_id  TEXT NOT NULL,
    PRIMARY KEY (workspace_id, key)
);
CREATE UNIQUE INDEX team_workspace_dashboards_id ON team_workspace_dashboards (dashboard_id);
