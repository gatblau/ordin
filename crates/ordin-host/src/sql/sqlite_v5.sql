-- ordin_host/0005_direct_conversation (OrdinHost.md Amendment 2026-12-14, Data Model): a direct
-- conversation with an agent. Runs inside the migration transaction with foreign keys on.
-- spec: ordin-desktop/components/OrdinHost#OH-DC-2
-- spec: ordin-desktop/components/OrdinHost#OH-DC-3
--
-- SQLite cannot change a CHECK, so `ordin_messages` is rebuilt as 0002 rebuilt it, copying every
-- row in this one transaction: `author` allows 'agent', and the new column `agent_name` is NULL
-- unless `author = 'agent'`. Nothing refers to `ordin_messages`, so dropping it cascades nowhere.
--
-- 'system', which 0002 added and rows already hold, is kept; a `system` row's `kind` also allows
-- 'direct_start' and 'direct_end'; `ordin_blocks` is rebuilt the same way to allow 'agent', keeping
-- every row.
-- spec: ordin-desktop/components/OrdinHost#OH-DC-11
--
-- Rollback: going back would drop every `agent` row's name and map it to `ordin`, which loses who
-- spoke, so the down step is not offered (forward-only, as DatabaseMigrations.md requires).
CREATE TABLE ordin_messages_new (
  conversation_id TEXT NOT NULL REFERENCES ordin_conversations (id) ON DELETE CASCADE,
  seq             INTEGER NOT NULL CHECK (seq >= 1),
  author          TEXT NOT NULL CHECK (author IN ('person','ordin','system','agent')),
  kind            TEXT CHECK (kind IS NULL OR kind IN ('slack_turn','consolidation_turn','direct_start','direct_end')),
  text            TEXT NOT NULL CHECK (length(text) BETWEEN 1 AND 8000),
  block_id        TEXT,
  at              TEXT NOT NULL,
  from_menu       TEXT CHECK (from_menu IS NULL OR from_menu IN ('ask_about','add_to_memory','add_to_knowledge')),
  agent_name      TEXT CHECK (agent_name IS NULL OR (author = 'agent' AND length(agent_name) BETWEEN 1 AND 120)),
  PRIMARY KEY (conversation_id, seq),
  CHECK ((author = 'system') = (kind IS NOT NULL))
);
INSERT INTO ordin_messages_new (conversation_id, seq, author, kind, text, block_id, at, from_menu, agent_name)
  SELECT conversation_id, seq, author, kind, text, block_id, at, from_menu, NULL FROM ordin_messages;
DROP TABLE ordin_messages;
ALTER TABLE ordin_messages_new RENAME TO ordin_messages;

CREATE TABLE ordin_blocks_new (
  block_id        TEXT PRIMARY KEY,
  conversation_id TEXT NOT NULL REFERENCES ordin_conversations (id) ON DELETE CASCADE,
  workspace_id    TEXT NOT NULL,
  author          TEXT NOT NULL CHECK (author IN ('person','ordin','agent')),
  body            TEXT NOT NULL,
  waiting         INTEGER NOT NULL CHECK (waiting IN (0,1)),
  closed          INTEGER NOT NULL DEFAULT 0 CHECK (closed IN (0,1)),
  shown_at        TEXT NOT NULL,
  CHECK (NOT (waiting = 1 AND closed = 1))
);
INSERT INTO ordin_blocks_new (block_id, conversation_id, workspace_id, author, body, waiting, closed, shown_at)
  SELECT block_id, conversation_id, workspace_id, author, body, waiting, closed, shown_at FROM ordin_blocks;
DROP TABLE ordin_blocks;
ALTER TABLE ordin_blocks_new RENAME TO ordin_blocks;
CREATE INDEX ordin_blocks_ws ON ordin_blocks (workspace_id, shown_at DESC);

-- OH-DC-2: the agent holding a workspace's conversation; read again at start (OH-DC-7).
-- spec: ordin-desktop/components/OrdinHost#OH-DC-7
CREATE TABLE ordin_held (
  workspace_id      TEXT PRIMARY KEY,
  agent_instance_id TEXT NOT NULL,
  agent_name        TEXT NOT NULL CHECK (length(agent_name) BETWEEN 1 AND 120),
  run_id            TEXT NOT NULL,
  since             TEXT NOT NULL
);

-- `PRAGMA foreign_key_check` must return nothing before commit: any row fails the step here.
CREATE TEMP TABLE ordin_host_fk_guard_v5 (found INTEGER CHECK (found IS NULL));
INSERT INTO ordin_host_fk_guard_v5 SELECT 1 FROM pragma_foreign_key_check;
DROP TABLE ordin_host_fk_guard_v5;
