-- A workflow run's branch (PRJ-CG-4). Additive only: one new table. Numbered 6 rather than folded into
-- version 5, so a datastore that already ran version 5 is not asked to run a changed step.
-- spec: ordin-desktop/components/ProjectService#PRJ-CG-4
CREATE TABLE workflow_branches (
    project_id      TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    branch          TEXT NOT NULL CHECK (branch LIKE 'workflow/%' AND length(branch) <= 255),
    crew_run_id     TEXT NOT NULL,
    coding_task_id  TEXT NOT NULL,
    workflow_name   TEXT NOT NULL CHECK (length(workflow_name) BETWEEN 1 AND 120),
    commit_id       TEXT NOT NULL CHECK (length(commit_id) = 40),
    state           TEXT NOT NULL CHECK (state IN ('waiting', 'push_asked', 'pushed', 'brought_in', 'removed')),
    approval_id     TEXT,
    last_error      TEXT,
    created_at      TEXT NOT NULL,
    PRIMARY KEY (project_id, branch)
);
