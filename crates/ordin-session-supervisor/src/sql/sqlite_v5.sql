-- spec: ordin-desktop/components/SessionSupervisor#SUP-DC-1
-- SUP-DC-1: the task of a held conversation, whose run talks with the person turn by turn. 0 on every task stored before it.
ALTER TABLE tasks ADD COLUMN conversation INTEGER NOT NULL DEFAULT 0 CHECK (conversation IN (0, 1));
