-- push v4, SQLite (PushService.md amendment 2026-12-12, PSH-SY-2 and PSH-SY-5). One table, and the unique
-- index on a team share's approval id replaced by a non-unique one; no table is rebuilt and no data is lost.
-- A team workspace's standing card: one waiting card per workspace, and what was decided.
CREATE TABLE team_sync_proposals (
    approval_id   TEXT PRIMARY KEY CHECK (length(approval_id) = 36),
    workspace_id  TEXT NOT NULL,
    state         TEXT NOT NULL CHECK (state IN ('proposed','approved','rejected')),
    created_at    TEXT NOT NULL,
    decided_at    TEXT
);
CREATE INDEX team_sync_proposals_ws ON team_sync_proposals (workspace_id, state);

-- PSH-SY-5: many shares of one workspace carry its standing approval id.
DROP INDEX ux_team_share_approval;
CREATE INDEX ix_team_share_approval ON team_share_submissions (approval_id) WHERE approval_id IS NOT NULL;
