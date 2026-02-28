-- spec: ordin-desktop/components/FileService#FS-UR-1
CREATE TABLE run_file_changes (
    run_id             TEXT NOT NULL,
    place_id           TEXT NOT NULL,
    path               TEXT NOT NULL CHECK (length(path) BETWEEN 1 AND 4096),
    before             TEXT NOT NULL CHECK (before IN ('version','absent','not_kept')),
    before_version_id  TEXT,
    after_hash         TEXT CHECK (after_hash IS NULL OR length(after_hash) = 64),
    first_seen_at      TEXT NOT NULL,
    last_seen_at       TEXT NOT NULL,
    undone_at          TEXT,
    PRIMARY KEY (run_id, place_id, path),
    CHECK ((before = 'version') = (before_version_id IS NOT NULL))
);
CREATE INDEX run_file_changes_seen ON run_file_changes (last_seen_at);
CREATE INDEX run_file_changes_version ON run_file_changes (before_version_id);
