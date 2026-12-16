-- spec: ordin-desktop/components/SessionSupervisor#SUP-SA-1
-- SUP-SA-1: the run that delegated a task to a sub-agent. NULL on every task stored before it.
ALTER TABLE tasks ADD COLUMN delegated_by TEXT CHECK (delegated_by IS NULL OR length(delegated_by) = 36);
CREATE INDEX tasks_delegated_by ON tasks (delegated_by) WHERE delegated_by IS NOT NULL;
