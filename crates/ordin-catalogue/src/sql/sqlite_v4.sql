-- spec: ordin-desktop/components/CatalogueService#CAT-TA-7
-- catalogue migration 4, team agent sources: a widening rebuild of agent_repositories under
-- DatabaseMigrations rule 12a. `source` gains 'team', the nullable column `team_folder` is added,
-- the person/profile unique index leaves team rows out, and a second unique index covers team rows.
-- No value is narrowed and no row or column is lost. The tables that cascade from
-- agent_repositories are copied to temporary tables first and restored after the rebuild.

-- 1. Copy every table that cascades from agent_repositories or parts.
CREATE TEMP TABLE m4_parts AS SELECT * FROM parts;
CREATE TEMP TABLE m4_part_dependencies AS SELECT * FROM part_dependencies;
CREATE TEMP TABLE m4_part_index AS SELECT * FROM part_index;
CREATE TEMP TABLE m4_vocabulary_terms AS SELECT * FROM vocabulary_terms;
CREATE TEMP TABLE m4_withdrawn_list_entries AS SELECT * FROM withdrawn_list_entries;
CREATE TEMP TABLE m4_lifecycles AS SELECT * FROM lifecycles;
CREATE TEMP TABLE m4_repository_fetches AS SELECT * FROM repository_fetches;

-- 2. The new table, holding every row of the old one (team_folder NULL).
CREATE TABLE agent_repositories_v4 (
  id TEXT PRIMARY KEY,
  display_name TEXT NOT NULL CHECK (length(display_name) BETWEEN 1 AND 120),
  host TEXT NOT NULL,
  repository TEXT NOT NULL,
  protected_branch TEXT NOT NULL,
  format TEXT NOT NULL CHECK (format IN ('ordin','apm')),
  format_version TEXT NOT NULL,
  source TEXT NOT NULL CHECK (source IN ('profile','person','team')),
  signed_merges_required INTEGER,
  person_can_publish INTEGER NOT NULL,
  person_can_curate INTEGER NOT NULL,
  last_fetched_commit TEXT,
  profile_key TEXT,
  clone_path TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('named','cloned','dropped','removed')),
  added_at TEXT NOT NULL,
  ordin_version TEXT,
  bundled_digest TEXT,
  team_folder TEXT,                          -- team rows only; '' is the repository root
  CHECK ((source = 'profile') = (signed_merges_required IS NOT NULL)),
  CHECK ((source = 'team') = (team_folder IS NOT NULL))
);
INSERT INTO agent_repositories_v4 (id, display_name, host, repository, protected_branch, format,
  format_version, source, signed_merges_required, person_can_publish, person_can_curate,
  last_fetched_commit, profile_key, clone_path, state, added_at, ordin_version, bundled_digest,
  team_folder)
SELECT id, display_name, host, repository, protected_branch, format, format_version, source,
  signed_merges_required, person_can_publish, person_can_curate, last_fetched_commit, profile_key,
  clone_path, state, added_at, ordin_version, bundled_digest, NULL
FROM agent_repositories;

-- 3. Drop the old table (its cascade empties the seven tables of item 1) and rename the new one.
DROP TABLE agent_repositories;
ALTER TABLE agent_repositories_v4 RENAME TO agent_repositories;

-- 4. Restore the seven tables, parents first, and drop the temporary copies. part_search holds
-- no reference and part ids are unchanged, so its rows stay valid.
DELETE FROM parts;
INSERT INTO parts SELECT * FROM m4_parts;
DELETE FROM part_dependencies;
INSERT INTO part_dependencies SELECT * FROM m4_part_dependencies;
DELETE FROM part_index;
INSERT INTO part_index SELECT * FROM m4_part_index;
DELETE FROM vocabulary_terms;
INSERT INTO vocabulary_terms SELECT * FROM m4_vocabulary_terms;
DELETE FROM withdrawn_list_entries;
INSERT INTO withdrawn_list_entries SELECT * FROM m4_withdrawn_list_entries;
DELETE FROM lifecycles;
INSERT INTO lifecycles SELECT * FROM m4_lifecycles;
DELETE FROM repository_fetches;
INSERT INTO repository_fetches SELECT * FROM m4_repository_fetches;
DROP TABLE m4_parts;
DROP TABLE m4_part_dependencies;
DROP TABLE m4_part_index;
DROP TABLE m4_vocabulary_terms;
DROP TABLE m4_withdrawn_list_entries;
DROP TABLE m4_lifecycles;
DROP TABLE m4_repository_fetches;

-- 5. The two unique indexes.
CREATE UNIQUE INDEX ux_agent_repositories_host_repo ON agent_repositories(host, repository)
  WHERE state IN ('named','cloned') AND source <> 'team';
CREATE UNIQUE INDEX ux_agent_repositories_team ON agent_repositories(host, repository, protected_branch, team_folder, format)
  WHERE state IN ('named','cloned') AND source = 'team';
