-- rules v2, PostgreSQL (RulesEngine.md RE-TA-2, RE-TA-3). Released text: never edit (DatabaseMigrations.md rule 10).
ALTER TABLE rules_approved_calls ADD COLUMN task_key text CHECK (task_key IS NULL OR char_length(task_key) BETWEEN 1 AND 300);
CREATE TABLE rules_task_approvals (run_id uuid NOT NULL, task_key text NOT NULL CHECK (char_length(task_key) BETWEEN 1 AND 300),
  approval_id uuid NOT NULL, created_at timestamptz NOT NULL, PRIMARY KEY (run_id, task_key));
