-- The LeanIX Service's own tables (LeanixService.md *Data Model*). New tables only.
CREATE TABLE leanix_grants (
    workspace_id       TEXT NOT NULL CHECK (length(workspace_id) = 36),
    agent_instance_id  TEXT NOT NULL CHECK (length(agent_instance_id) = 36),
    access             TEXT NOT NULL CHECK (access IN ('read','read_and_change')),
    granted_at         TEXT NOT NULL,
    PRIMARY KEY (workspace_id, agent_instance_id)
);

CREATE TABLE leanix_changes (
    id            TEXT PRIMARY KEY CHECK (length(id) = 36),
    workspace_id  TEXT NOT NULL CHECK (length(workspace_id) = 36),
    run_id        TEXT NOT NULL CHECK (length(run_id) = 36),
    kind          TEXT NOT NULL CHECK (kind IN ('create_fact_sheet','change_fact_sheet','copy_report')),
    target_id     TEXT CHECK (target_id IS NULL OR length(target_id) = 36),
    target_name   TEXT NOT NULL CHECK (length(target_name) BETWEEN 1 AND 255),
    fs_type       TEXT CHECK (fs_type IS NULL OR length(fs_type) BETWEEN 1 AND 64),
    rev           INTEGER,
    body          TEXT NOT NULL CHECK (length(body) <= 4194304),
    summary       TEXT NOT NULL CHECK (length(summary) <= 4000),
    approval_id   TEXT NOT NULL CHECK (length(approval_id) = 36),
    state         TEXT NOT NULL CHECK (state IN ('waiting_for_you','applying','applied','rejected',
                                                 'expired','refused','not_sent','unknown_outcome')),
    action_key    TEXT CHECK (action_key IS NULL OR length(action_key) = 36),
    result        TEXT,
    reason_code   TEXT CHECK (reason_code IS NULL OR length(reason_code) <= 64),
    reason_detail TEXT CHECK (reason_detail IS NULL OR length(reason_detail) <= 300),
    asked_at      TEXT NOT NULL,
    decided_at    TEXT
);
CREATE INDEX leanix_changes_ws ON leanix_changes (workspace_id, asked_at DESC, id);
CREATE UNIQUE INDEX leanix_changes_approval ON leanix_changes (approval_id);
CREATE INDEX leanix_changes_open ON leanix_changes (state) WHERE state IN ('waiting_for_you','applying');
