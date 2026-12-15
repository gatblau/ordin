-- package_catalogue migration 3 (PackageCatalogue.md, amendment 2026-12-15, PKG-SA-2 to PKG-SA-6).
-- spec: ordin-desktop/components/PackageCatalogue#PKG-SA-2
-- A sub-agent instance names the instance that named it and the name it was given; both set or
-- both null. Additive apart from the former bundled reviewer's row, which is no longer bundled
-- (PKG-SA-6) and is deleted with its workspace links, choices and pending update.
ALTER TABLE agent_instances ADD COLUMN parent_instance_id TEXT NULL REFERENCES agent_instances(id);
ALTER TABLE agent_instances ADD COLUMN sub_agent_name TEXT NULL
  CHECK ((parent_instance_id IS NULL) = (sub_agent_name IS NULL));
CREATE INDEX ix_agent_instances_parent ON agent_instances(parent_instance_id);
-- spec: ordin-desktop/components/PackageCatalogue#PKG-SA-6
DELETE FROM agent_instance_workspaces WHERE agent_instance_id = '01900000-0000-7000-8000-000000000103';
DELETE FROM agent_instance_choices WHERE agent_instance_id = '01900000-0000-7000-8000-000000000103';
DELETE FROM agent_pending_updates WHERE agent_instance_id = '01900000-0000-7000-8000-000000000103';
DELETE FROM agent_instances WHERE id = '01900000-0000-7000-8000-000000000103';
