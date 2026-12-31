-- spec: ordin-desktop/components/RegisterRuntime#RRT-TP-1
-- module register_runtime, migration 2 (PostgreSQL). RegisterRuntime.md, planning records. Additive:
-- no existing table changes.
CREATE TABLE register_runtime.planning (
  team_id UUID NOT NULL, id UUID NOT NULL,
  record_kind TEXT NOT NULL CHECK (record_kind IN ('target','target_line','pattern','pattern_role','pattern_following','pattern_exception','pattern_link')),
  parent_id UUID, subject_id UUID,
  body JSONB NOT NULL,
  revision BIGINT NOT NULL CHECK (revision >= 1), deleted BOOLEAN NOT NULL DEFAULT FALSE,
  author TEXT NOT NULL, agent TEXT, at TIMESTAMPTZ NOT NULL,
  PRIMARY KEY (team_id, id),
  CHECK ((record_kind IN ('target','pattern')) = (parent_id IS NULL))
);
CREATE INDEX rr_planning_rev ON register_runtime.planning (team_id, revision);
CREATE INDEX rr_planning_parent ON register_runtime.planning (team_id, parent_id) WHERE NOT deleted;
CREATE INDEX rr_planning_kind ON register_runtime.planning (team_id, record_kind) WHERE NOT deleted;
CREATE TABLE register_runtime.planning_versions (
  team_id UUID NOT NULL, id UUID NOT NULL, revision BIGINT NOT NULL, body JSONB NOT NULL,
  deleted BOOLEAN NOT NULL, recorded_at TIMESTAMPTZ NOT NULL, replaced_at TIMESTAMPTZ NOT NULL,
  PRIMARY KEY (team_id, id, revision)
);
