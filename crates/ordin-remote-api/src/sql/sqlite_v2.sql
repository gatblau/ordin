-- spec: ordin-desktop/components/RemoteApi#SA-RECON-01
-- 2D-3 "Remote API listening address and port" and "TLS certificate"; one row at most
-- (RemoteApi.md Data Model, 0002_listening_settings.sql).
CREATE TABLE remote_api_listening (
    singleton             INTEGER PRIMARY KEY CHECK (singleton = 1),
    address               TEXT NOT NULL,
    port                  INTEGER NOT NULL CHECK (port BETWEEN 1025 AND 65535),
    certificate_chain_pem TEXT NOT NULL CHECK (length(certificate_chain_pem) BETWEEN 1 AND 65536),
    fingerprint           TEXT NOT NULL CHECK (length(fingerprint) = 64),
    changed_at            TEXT NOT NULL
);
