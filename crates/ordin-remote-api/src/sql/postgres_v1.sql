-- spec: ordin-desktop/components/RemoteApi#RAPI-PG-3
-- remote_api, PostgreSQL step 1: "desktop pairings and listening settings" (RemoteApi.md RAPI-PG-3).
CREATE SCHEMA remote_api;
CREATE TABLE remote_api.desktop_pairings (
    id                    UUID PRIMARY KEY,
    computer_name         TEXT NOT NULL CHECK (char_length(computer_name) BETWEEN 1 AND 63),
    desktop_key_hash      CHAR(64) NOT NULL,
    code_expires_at       TIMESTAMPTZ NOT NULL,
    paired_at             TIMESTAMPTZ,
    last_connected_at     TIMESTAMPTZ,
    last_sequence_sent    BIGINT NOT NULL DEFAULT 0 CHECK (last_sequence_sent >= 0),
    state                 TEXT NOT NULL CHECK (state IN ('pending','paired','ended')),
    CHECK ((state = 'paired') = (paired_at IS NOT NULL) OR state = 'ended')
);
CREATE INDEX desktop_pairings_state ON remote_api.desktop_pairings (state);
CREATE TABLE remote_api.desktop_pairing_codes (
    desktop_pairing_id    UUID PRIMARY KEY REFERENCES remote_api.desktop_pairings(id) ON DELETE CASCADE,
    code_hash             CHAR(64) NOT NULL UNIQUE
);
CREATE TABLE remote_api.desktop_pairing_attempts (
    at                    TIMESTAMPTZ NOT NULL,
    stopped               BOOLEAN NOT NULL DEFAULT FALSE
);
CREATE INDEX desktop_pairing_attempts_at ON remote_api.desktop_pairing_attempts (at);
CREATE TABLE remote_api.remote_api_listening (
    singleton             SMALLINT PRIMARY KEY CHECK (singleton = 1),
    address               TEXT NOT NULL,
    port                  INTEGER NOT NULL CHECK (port BETWEEN 1025 AND 65535),
    certificate_chain_pem TEXT NOT NULL CHECK (char_length(certificate_chain_pem) BETWEEN 1 AND 65536),
    fingerprint           CHAR(64) NOT NULL,
    changed_at            TIMESTAMPTZ NOT NULL
);
