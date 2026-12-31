-- spec: ordin-desktop/components/TeamServer#TS-RT-1
-- module team_server, migration 3 (PostgreSQL): "replaced versions record their file".
-- Forward-only; adds one column that may be null, changes no row.
ALTER TABLE team_workspace.item_versions ADD COLUMN file_sha256 CHAR(64);
