-- spec: ordin-desktop/components/TeamServer#TS-PG-1
-- module team_server, migration 2 (PostgreSQL): "memberships and invitations refer to pairings".
-- Runs after remote_api step 1 (RemoteApi.md RAPI-PG-2). Forward-only; adds two constraints, changes no row.
ALTER TABLE team_core.memberships
  ADD CONSTRAINT memberships_pairing_fk FOREIGN KEY (desktop_pairing_id)
  REFERENCES remote_api.desktop_pairings(id) ON DELETE RESTRICT;
ALTER TABLE team_core.invitations
  ADD CONSTRAINT invitations_pairing_fk FOREIGN KEY (desktop_pairing_id)
  REFERENCES remote_api.desktop_pairings(id) ON DELETE RESTRICT;
