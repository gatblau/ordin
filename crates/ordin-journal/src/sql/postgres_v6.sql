-- spec: ordin-desktop/components/JournalAndArtefactStore#JA-TD-1
-- A dashboard's report got from the team folder (JA-TD-1 to JA-TD-3, ADR-141 revision 0.99.2).
-- Only adds a table; nothing is dropped or rebuilt.
CREATE TABLE team_dashboard_reports (
    dashboard_id  uuid        PRIMARY KEY REFERENCES dashboards(id) ON DELETE CASCADE,
    title         text        NOT NULL,
    as_of         timestamptz NOT NULL,
    parts         jsonb       NOT NULL,
    refreshed_by  text        NOT NULL CHECK (char_length(refreshed_by) BETWEEN 1 AND 39),
    got_at        timestamptz NOT NULL
);
