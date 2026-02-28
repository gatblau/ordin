-- rules v2, SQLite (RulesEngine.md RE-TA-2, RE-TA-3). Released text: never edit (DatabaseMigrations.md rule 10).
ALTER TABLE rules_approved_calls ADD COLUMN task_key TEXT CHECK (task_key IS NULL OR length(task_key) BETWEEN 1 AND 300);
CREATE TABLE rules_task_approvals (
    run_id TEXT NOT NULL,
    task_key TEXT NOT NULL CHECK (length(task_key) BETWEEN 1 AND 300),
    approval_id TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (run_id, task_key)
);
