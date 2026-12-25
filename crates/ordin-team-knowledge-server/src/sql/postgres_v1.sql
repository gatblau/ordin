-- spec: ordin-desktop/components/TeamKnowledgeServer#team_knowledge_server
CREATE SCHEMA team_knowledge;

CREATE TABLE team_knowledge.sources (
    team_id                  UUID NOT NULL,
    id                       UUID NOT NULL,
    spec                     JSONB NOT NULL,
    -- "<host>/<path>": what an answer names.
    source_key               TEXT NOT NULL,
    branch                   TEXT NOT NULL,
    readable_by_every_member BOOLEAN NOT NULL,
    stated_by                TEXT NOT NULL,
    stated_at                TIMESTAMPTZ NOT NULL,
    credential               TEXT,
    state                    TEXT NOT NULL CHECK (state IN ('reading', 'ready', 'refused', 'unreachable')),
    last_head                TEXT,
    last_read_at             TIMESTAMPTZ,
    -- Documents over the limit of one source.
    beyond                   INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (team_id, id),
    UNIQUE (team_id, source_key, branch)
);

CREATE TABLE team_knowledge.settings (
    team_id       UUID PRIMARY KEY,
    nightly_check BOOLEAN NOT NULL DEFAULT FALSE
);

-- The names of the server's own credentials; the tokens are in the Identity Service's secret store.
CREATE TABLE team_knowledge.source_credentials (
    name TEXT PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('git', 'confluence')),
    host TEXT NOT NULL
);

CREATE TABLE team_knowledge.documents (
    team_id     UUID NOT NULL,
    source_id   UUID NOT NULL,
    path        TEXT NOT NULL,
    -- Git: the file's object id. Confluence: the page's version number.
    version     TEXT NOT NULL,
    -- Too large or not text: kept so that it is counted, and not read again until it changes.
    left_out    BOOLEAN NOT NULL,
    title       TEXT NOT NULL,
    kind        TEXT NOT NULL CHECK (kind IN ('page', 'document')),
    tier        TEXT,
    status      TEXT NOT NULL,
    stale_after TIMESTAMPTZ,
    PRIMARY KEY (team_id, source_id, path),
    FOREIGN KEY (team_id, source_id) REFERENCES team_knowledge.sources (team_id, id) ON DELETE CASCADE
);

CREATE TABLE team_knowledge.passages (
    team_id   UUID NOT NULL,
    source_id UUID NOT NULL,
    path      TEXT NOT NULL,
    n         INTEGER NOT NULL,
    heading   TEXT NOT NULL,
    body      TEXT NOT NULL,
    words     TSVECTOR NOT NULL,
    PRIMARY KEY (team_id, source_id, path, n),
    FOREIGN KEY (team_id, source_id, path)
        REFERENCES team_knowledge.documents (team_id, source_id, path) ON DELETE CASCADE
);
CREATE INDEX passages_words ON team_knowledge.passages USING GIN (words);
