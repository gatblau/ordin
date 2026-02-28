-- spec: ordin-desktop/components/MemoryService#MEM-ST-5
-- Additive: one nullable column and two new tables; no fact's triple changes.
-- Rollback: drop memory_stance_pairs_declined and memory_stances, then drop the column
-- (SQLite: rebuild memory_fact_refs without stance_key).
ALTER TABLE memory_fact_refs ADD COLUMN stance_key TEXT CHECK (stance_key IS NULL OR length(stance_key) BETWEEN 1 AND 64);
-- spec: ordin-desktop/components/MemoryService#MEM-ST-2
CREATE TABLE memory_stances (
    place_key         TEXT NOT NULL,
    stance_key        TEXT NOT NULL CHECK (length(stance_key) BETWEEN 1 AND 64),
    label             TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 40),
    label_norm        TEXT NOT NULL,
    origin            TEXT NOT NULL CHECK (origin IN ('seed','ordin','agent','hosted_agent','team','person')),
    agent_instance_id UUID,
    merged_into       TEXT,
    created_at        TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (place_key, stance_key),
    CHECK ((origin = 'agent') = (agent_instance_id IS NOT NULL))
);
CREATE UNIQUE INDEX memory_stances_label ON memory_stances (place_key, label_norm) WHERE merged_into IS NULL;
-- spec: ordin-desktop/components/MemoryService#MEM-ST-7
CREATE TABLE memory_stance_pairs_declined (
    place_key   TEXT NOT NULL,
    a           TEXT NOT NULL,
    b           TEXT NOT NULL CHECK (a < b),
    declined_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (place_key, a, b)
);
