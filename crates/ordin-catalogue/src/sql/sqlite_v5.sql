-- spec: ordin-desktop/components/CatalogueService#CAT-SA-1
-- catalogue migration 5, sub-agent-only agents: part_index gains the flag `search` leaves out
-- before paging. A widening change: one column with a default, no row or column lost.
ALTER TABLE part_index ADD COLUMN sub_agent_only INTEGER NOT NULL DEFAULT 0;
