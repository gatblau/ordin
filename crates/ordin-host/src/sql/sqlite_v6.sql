-- ordin_host/0006_longer_messages (OrdinHost.md Amendment 2026-12-30, OH-ANS-4): a message is up to
-- 16,384 characters. Runs inside the migration transaction with foreign keys on.
-- spec: ordin-desktop/components/OrdinHost#OH-ANS-4
--
-- SQLite cannot change a CHECK, so `ordin_messages` is rebuilt as 0005 rebuilt it, copying every
-- row in this one transaction; only the bound of `text` differs. Nothing refers to
-- `ordin_messages`, so dropping it cascades nowhere.
--
-- Rollback: going back would refuse or cut every message over 8,000 characters, so the down step is
-- not offered (forward-only, as DatabaseMigrations.md requires).
CREATE TABLE ordin_messages_new (
  conversation_id TEXT NOT NULL REFERENCES ordin_conversations (id) ON DELETE CASCADE,
  seq             INTEGER NOT NULL CHECK (seq >= 1),
  author          TEXT NOT NULL CHECK (author IN ('person','ordin','system','agent')),
  kind            TEXT CHECK (kind IS NULL OR kind IN ('slack_turn','consolidation_turn','direct_start','direct_end')),
  text            TEXT NOT NULL CHECK (length(text) BETWEEN 1 AND 16384),
  block_id        TEXT,
  at              TEXT NOT NULL,
  from_menu       TEXT CHECK (from_menu IS NULL OR from_menu IN ('ask_about','add_to_memory','add_to_knowledge')),
  agent_name      TEXT CHECK (agent_name IS NULL OR (author = 'agent' AND length(agent_name) BETWEEN 1 AND 120)),
  PRIMARY KEY (conversation_id, seq),
  CHECK ((author = 'system') = (kind IS NOT NULL))
);
INSERT INTO ordin_messages_new (conversation_id, seq, author, kind, text, block_id, at, from_menu, agent_name)
  SELECT conversation_id, seq, author, kind, text, block_id, at, from_menu, agent_name FROM ordin_messages;
DROP TABLE ordin_messages;
ALTER TABLE ordin_messages_new RENAME TO ordin_messages;

-- `PRAGMA foreign_key_check` must return nothing before commit: any row fails the step here.
CREATE TEMP TABLE ordin_host_fk_guard_v6 (found INTEGER CHECK (found IS NULL));
INSERT INTO ordin_host_fk_guard_v6 SELECT 1 FROM pragma_foreign_key_check;
DROP TABLE ordin_host_fk_guard_v6;
