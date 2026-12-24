-- spec: ordin-desktop/components/OrdinServer#0001_server_profiles
-- server, PostgreSQL step 1: "server profiles" (OrdinServer.md *Data Model*).
-- 'team' beside 'personal' and 'agent' (SharedTypes.md ST-TS-1).
-- spec: ordin-desktop/components/OrdinServer#SRV-WR-3
CREATE TABLE server_profiles (
    id          UUID PRIMARY KEY,
    profile     TEXT NOT NULL CHECK (profile IN ('personal', 'agent', 'team')),
    shape       TEXT CHECK (shape IN ('single', 'scaled')),
    chosen_at   TIMESTAMPTZ NOT NULL,
    singleton   SMALLINT NOT NULL DEFAULT 1 CHECK (singleton = 1) UNIQUE,
    CHECK ((profile = 'agent') = (shape IS NOT NULL))
);
CREATE FUNCTION server_profiles_immutable() RETURNS trigger LANGUAGE plpgsql AS
$$ BEGIN RAISE EXCEPTION 'SPROF_IMMUTABLE'; END $$;
CREATE TRIGGER server_profiles_immutable BEFORE UPDATE ON server_profiles
FOR EACH ROW EXECUTE FUNCTION server_profiles_immutable();
