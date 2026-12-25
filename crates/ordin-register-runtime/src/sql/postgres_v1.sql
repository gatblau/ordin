-- spec: ordin-desktop/components/RegisterRuntime#register_runtime
-- module register_runtime, migration 1 (PostgreSQL). RegisterRuntime.md *Data Model*.
CREATE SCHEMA register_runtime;
CREATE TABLE register_runtime.items (
  team_id UUID NOT NULL, id UUID NOT NULL,
  item_kind TEXT NOT NULL CHECK (item_kind IN ('element','relation','field_decl')),
  core_type TEXT, rel_kind TEXT, rel_from UUID, rel_to UUID,
  body JSONB NOT NULL, search TSVECTOR,
  revision BIGINT NOT NULL CHECK (revision >= 1), deleted BOOLEAN NOT NULL DEFAULT FALSE,
  author TEXT NOT NULL, agent TEXT, at TIMESTAMPTZ NOT NULL,
  PRIMARY KEY (team_id, id)
);
CREATE INDEX rr_items_rev ON register_runtime.items (team_id, revision);
CREATE INDEX rr_items_type ON register_runtime.items (team_id, core_type) WHERE NOT deleted;
CREATE INDEX rr_items_from ON register_runtime.items (team_id, rel_from, rel_kind) WHERE item_kind = 'relation';
CREATE INDEX rr_items_to ON register_runtime.items (team_id, rel_to, rel_kind) WHERE item_kind = 'relation';
CREATE INDEX rr_items_search ON register_runtime.items USING GIN (search);
CREATE TABLE register_runtime.item_versions (
  team_id UUID NOT NULL, id UUID NOT NULL, revision BIGINT NOT NULL, body JSONB NOT NULL,
  deleted BOOLEAN NOT NULL, recorded_at TIMESTAMPTZ NOT NULL, replaced_at TIMESTAMPTZ NOT NULL,
  PRIMARY KEY (team_id, id, revision)
);
