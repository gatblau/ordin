-- spec: ordin-desktop/components/WorkspaceService#WS-LF-9
ALTER TABLE source_links ADD COLUMN filed_in TEXT NOT NULL DEFAULT '' CHECK (length(filed_in) <= 2048);
ALTER TABLE source_links ADD COLUMN filed_before_bin TEXT CHECK (filed_before_bin IS NULL OR length(filed_before_bin) <= 2048);
