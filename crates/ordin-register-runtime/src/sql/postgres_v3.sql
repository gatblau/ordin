-- spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-5
-- module register_runtime, migration 3 (PostgreSQL). The table is not rebuilt.
ALTER TABLE register_runtime.planning DROP CONSTRAINT planning_record_kind_check;
ALTER TABLE register_runtime.planning DROP CONSTRAINT planning_check;
ALTER TABLE register_runtime.planning ADD CONSTRAINT planning_record_kind_check CHECK (record_kind IN ('target','target_line','pattern',
  'pattern_role','pattern_following','pattern_exception','pattern_link','principle','principle_assessment','principle_exception'));
ALTER TABLE register_runtime.planning ADD CONSTRAINT planning_check CHECK ((record_kind IN ('target','pattern','principle')) = (parent_id IS NULL));
