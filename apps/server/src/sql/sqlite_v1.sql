-- spec: ordin-desktop/components/OrdinServer#0001_server_profiles
-- server, SQLite step 1: "server profiles" (OrdinServer.md *Data Model*).
-- 'team' beside 'personal' and 'agent' (SharedTypes.md ST-TS-1), with no shape, as 'personal'.
-- spec: ordin-desktop/components/OrdinServer#SRV-WR-3
CREATE TABLE server_profiles (
    id          TEXT PRIMARY KEY,
    profile     TEXT NOT NULL CHECK (profile IN ('personal', 'agent', 'team')),
    shape       TEXT CHECK (shape IN ('single', 'scaled')),
    chosen_at   TEXT NOT NULL,
    singleton   INTEGER NOT NULL DEFAULT 1 CHECK (singleton = 1) UNIQUE,
    CHECK ((profile = 'agent') = (shape IS NOT NULL))
);
CREATE TRIGGER server_profiles_immutable BEFORE UPDATE ON server_profiles
BEGIN SELECT RAISE(ABORT, 'SPROF_IMMUTABLE'); END;
