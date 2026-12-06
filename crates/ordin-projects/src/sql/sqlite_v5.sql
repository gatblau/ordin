-- The program file of a language's server the person set (PRJ-LSF-4), and whether a project's check
-- commands were filled once from its root (PRJ-CHK-4). Additive only: two columns, nothing else.
-- spec: ordin-desktop/components/ProjectService#PRJ-LSF-4
ALTER TABLE language_plugins ADD COLUMN server_path TEXT
    CHECK (server_path IS NULL OR length(server_path) <= 4096);
-- spec: ordin-desktop/components/ProjectService#PRJ-CHK-4
ALTER TABLE projects ADD COLUMN check_commands_defaulted INTEGER NOT NULL DEFAULT 0
    CHECK (check_commands_defaulted IN (0, 1));
