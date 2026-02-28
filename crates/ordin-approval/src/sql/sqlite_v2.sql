-- approval v2, SQLite (ApprovalService.md AS-TA-3). Released text: never edit (DatabaseMigrations.md rule 10).
ALTER TABLE approvals ADD COLUMN approved_for TEXT NOT NULL DEFAULT 'call' CHECK (approved_for IN ('call', 'task'));
