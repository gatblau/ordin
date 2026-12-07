-- A coding run works on a feature branch in the repository's own folder (ADR-136): `coding_tasks`
-- loses its worktree columns and the attempt group, and gains the queue and the interrupted mark.
-- spec: ordin-desktop/components/ProjectService#PRJ-FBR-1
-- spec: ordin-desktop/cross-cutting/DatabaseMigrations#MIG-FBR-1
--
-- Runs inside the migration transaction with foreign keys on, and a pragma cannot change inside it.
-- `change_sets` refers to `coding_tasks` and `change_set_entries` to `change_sets`, so the child rows
-- are copied aside and removed before the old table is dropped, and put back after the rename.
CREATE TEMP TABLE change_sets_copy AS SELECT * FROM change_sets;
CREATE TEMP TABLE change_set_entries_copy AS SELECT * FROM change_set_entries;
DELETE FROM change_set_entries;
DELETE FROM change_sets;

CREATE TABLE coding_tasks_v7 (
    id                 TEXT PRIMARY KEY,
    origin             TEXT NOT NULL,                     -- JSON RunOrigin
    project_id         TEXT NOT NULL REFERENCES projects(id),
    agent_instance_id  TEXT NOT NULL,
    request            TEXT NOT NULL CHECK (length(request) BETWEEN 1 AND 4000),
    branch             TEXT NOT NULL,
    base_branch        TEXT NOT NULL,
    base_commit        TEXT NOT NULL CHECK (length(base_commit) = 40),
    queued_behind      TEXT,
    interrupted        INTEGER NOT NULL DEFAULT 0,
    test_outcome       TEXT CHECK (test_outcome IN ('passed','failed')),
    new_problems       INTEGER NOT NULL DEFAULT 0,
    problems_unchecked INTEGER NOT NULL DEFAULT 0,
    new_problem_list   TEXT NOT NULL DEFAULT '[]',        -- JSON Vec<Problem>
    state              TEXT NOT NULL CHECK (state IN ('waiting','working','ready_for_review','merging','settled'))
);

-- Rows in `rowid` order, which the queue reads as "oldest first". A task left working or in review in
-- its worktree is settled and marked interrupted: its branch stays in the repository for the person.
INSERT INTO coding_tasks_v7 (id, origin, project_id, agent_instance_id, request, branch, base_branch,
    base_commit, queued_behind, interrupted, test_outcome, new_problems, problems_unchecked,
    new_problem_list, state)
SELECT id, origin, project_id, agent_instance_id, request, branch, base_branch, base_commit, NULL,
    CASE WHEN state IN ('working','ready_for_review') THEN 1 ELSE 0 END,
    test_outcome, new_problems, problems_unchecked, new_problem_list, 'settled'
FROM coding_tasks ORDER BY rowid;

DROP INDEX IF EXISTS coding_tasks_group;
DROP TABLE coding_tasks;
ALTER TABLE coding_tasks_v7 RENAME TO coding_tasks;
CREATE INDEX coding_tasks_project_state ON coding_tasks (project_id, state);

INSERT INTO change_sets SELECT * FROM change_sets_copy;
INSERT INTO change_set_entries SELECT * FROM change_set_entries_copy;
DROP TABLE change_sets_copy;
DROP TABLE change_set_entries_copy;

-- Their change sets are closed with them.
UPDATE change_sets SET state = 'settled' WHERE state <> 'settled';
