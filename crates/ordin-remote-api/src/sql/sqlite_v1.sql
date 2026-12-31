-- spec: ordin-desktop/components/RemoteApi#DesktopPairing
-- Desktop pairings (RemoteApi.md Data Model, 0001_desktop_pairings.sql).
CREATE TABLE desktop_pairings (
    id                    TEXT PRIMARY KEY CHECK (length(id) = 36),
    computer_name         TEXT NOT NULL CHECK (length(computer_name) BETWEEN 1 AND 63),
    desktop_key_hash      TEXT NOT NULL CHECK (length(desktop_key_hash) = 64),
    code_expires_at       TEXT NOT NULL,
    paired_at             TEXT,
    last_connected_at     TEXT,
    last_sequence_sent    INTEGER NOT NULL DEFAULT 0 CHECK (last_sequence_sent >= 0),
    state                 TEXT NOT NULL CHECK (state IN ('pending','paired','ended')),
    CHECK ((state = 'paired') = (paired_at IS NOT NULL) OR state = 'ended')
);
CREATE INDEX desktop_pairings_state ON desktop_pairings (state);

-- Private to this crate: the hash of a pending code (2C keeps no code on the entity).
CREATE TABLE desktop_pairing_codes (
    desktop_pairing_id    TEXT PRIMARY KEY REFERENCES desktop_pairings(id) ON DELETE CASCADE,
    code_hash             TEXT NOT NULL UNIQUE CHECK (length(code_hash) = 64)
);

-- Private to this crate: wrong codes, for the 5-in-10-minutes stop.
CREATE TABLE desktop_pairing_attempts (
    at                    TEXT NOT NULL,
    stopped               INTEGER NOT NULL DEFAULT 0 CHECK (stopped IN (0, 1))
);
CREATE INDEX desktop_pairing_attempts_at ON desktop_pairing_attempts (at);
