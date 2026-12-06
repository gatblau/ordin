-- SUP-CODE-6: the run's coding task, kept so a restart reads it back. NULL on every run stored before it.
ALTER TABLE runs ADD COLUMN coding_task_id TEXT CHECK (coding_task_id IS NULL OR length(coding_task_id) = 36);
