-- spec: ordin-desktop/components/TeamServer#team_core
-- module team_server, migration 1 (PostgreSQL; TeamServer.md, Data Model; DM-RG-1). New schemas only.
CREATE SCHEMA team_core;
CREATE TABLE team_core.teams (
    team_id     UUID PRIMARY KEY,
    name        TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 80),
    created_at  TIMESTAMPTZ NOT NULL,
    UNIQUE (name)
);
CREATE TABLE team_core.team_revisions (
    team_id   UUID PRIMARY KEY REFERENCES team_core.teams,
    revision  BIGINT NOT NULL DEFAULT 0 CHECK (revision >= 0)
);
CREATE TABLE team_core.memberships (
    team_id             UUID NOT NULL REFERENCES team_core.teams,
    desktop_pairing_id  UUID NOT NULL,
    role                TEXT NOT NULL CHECK (role IN ('owner','member','reader')),
    display_name        TEXT,
    joined_at           TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (team_id, desktop_pairing_id)
);
CREATE TABLE team_core.invitations (
    id                  UUID PRIMARY KEY,
    team_id             UUID NOT NULL REFERENCES team_core.teams,
    role                TEXT NOT NULL CHECK (role IN ('owner','member','reader')),
    desktop_pairing_id  UUID NOT NULL,
    expires_at          TIMESTAMPTZ NOT NULL,
    used_at             TIMESTAMPTZ
);
CREATE TABLE team_core.functions (
    function  TEXT PRIMARY KEY CHECK (function IN ('workspace','memory','knowledge','register')),
    enabled   BOOLEAN NOT NULL
);
CREATE TABLE team_core.activity (
    team_id             UUID NOT NULL,
    revision            BIGINT NOT NULL,
    function            TEXT NOT NULL,
    workspace_id        UUID,
    desktop_pairing_id  UUID NOT NULL,
    author              TEXT NOT NULL,
    agent               TEXT,
    at                  TIMESTAMPTZ NOT NULL,
    items               JSONB NOT NULL,
    replaced            JSONB NOT NULL,
    PRIMARY KEY (team_id, revision)
);
CREATE INDEX activity_at ON team_core.activity (at);
CREATE TABLE team_core.files (
    team_id    UUID NOT NULL,
    sha256     CHAR(64) NOT NULL,
    bytes      BIGINT NOT NULL,
    stored_at  TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (team_id, sha256)
);

CREATE SCHEMA team_workspace;
CREATE TABLE team_workspace.workspaces (
    team_id        UUID NOT NULL,
    workspace_id   UUID NOT NULL,
    name           TEXT NOT NULL,
    carrier_state  TEXT NOT NULL CHECK (carrier_state IN ('active','moved')),
    moved_to       TEXT,
    PRIMARY KEY (team_id, workspace_id)
);
CREATE TABLE team_workspace.items (
    team_id       UUID NOT NULL,
    item_id       UUID NOT NULL,
    workspace_id  UUID NOT NULL,
    item_kind     TEXT NOT NULL,
    content       JSONB,
    file_sha256   CHAR(64),
    revision      BIGINT NOT NULL,
    author        TEXT NOT NULL,
    at            TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (team_id, item_id)
);
CREATE INDEX items_rev ON team_workspace.items (team_id, revision);
CREATE TABLE team_workspace.item_versions (
    team_id      UUID NOT NULL,
    item_id      UUID NOT NULL,
    revision     BIGINT NOT NULL,
    content      JSONB,
    author       TEXT NOT NULL,
    replaced_at  TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (team_id, item_id, revision)
);

CREATE SCHEMA team_memory;
CREATE TABLE team_memory.facts (
    team_id       UUID NOT NULL,
    item_id       UUID NOT NULL,
    workspace_id  UUID NOT NULL,
    content       JSONB,
    search        TSVECTOR,
    revision      BIGINT NOT NULL,
    author        TEXT NOT NULL,
    at            TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (team_id, item_id)
);
CREATE INDEX facts_search ON team_memory.facts USING GIN (search);
CREATE TABLE team_memory.fact_versions (
    team_id      UUID NOT NULL,
    item_id      UUID NOT NULL,
    revision     BIGINT NOT NULL,
    content      JSONB,
    author       TEXT NOT NULL,
    replaced_at  TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (team_id, item_id, revision)
);
