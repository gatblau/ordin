-- The folders Ordin downloaded from GitHub, so only those are ever offered for deletion. `path` is
-- the folder in plain form, `repository` its `owner/name`. Additive only: a new table, nothing else.
-- spec: ordin-desktop/components/ProjectService#PRJ-CL-7
CREATE TABLE downloaded_repositories (
    path         TEXT PRIMARY KEY CHECK (length(path) BETWEEN 1 AND 4096),
    repository   TEXT NOT NULL CHECK (length(repository) BETWEEN 3 AND 201),
    branch       TEXT NOT NULL CHECK (length(branch) BETWEEN 1 AND 255),
    cloned_at    TEXT NOT NULL
);
