-- SUP-ASK-2: what was asked, in one line (D-SUM-1). NULL on every task stored before it.
ALTER TABLE tasks ADD COLUMN summary TEXT CHECK (summary IS NULL OR length(summary) BETWEEN 1 AND 80);
