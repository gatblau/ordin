-- spec: ordin-desktop/phase-1-analysis#SA-RG-18
-- module register, migration 2 (SQLite; application portfolio). RegisterService.md *Data Model*.
-- element rows of type application only, copied from body as in migration 1; NULL = not assessed or not an application
ALTER TABLE register_items ADD COLUMN business_fit TEXT
  CHECK (business_fit IS NULL OR business_fit IN ('poor','insufficient','adequate','excellent'));
ALTER TABLE register_items ADD COLUMN technical_fit TEXT
  CHECK (technical_fit IS NULL OR technical_fit IN ('poor','insufficient','adequate','excellent'));
CREATE INDEX register_items_portfolio ON register_items(business_fit, technical_fit) WHERE core_type = 'application';
