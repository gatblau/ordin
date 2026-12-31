-- spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-CI-1
-- module register, migration 7 (SQLite). RegisterService.md *Imports from other tools*, Data model.
ALTER TABLE register_links ADD COLUMN supplied TEXT;   -- JSON object: the values of the last import; NULL = none known
