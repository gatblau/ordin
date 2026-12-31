-- spec: ordin-desktop/components/JournalAndArtefactStore#JR-LX-1
-- ADR-148: an external action of kind `leanix_change`. The kind CHECK is dropped and added back with
-- the widened list; every existing row satisfies it.
ALTER TABLE external_actions DROP CONSTRAINT external_actions_kind_check;
ALTER TABLE external_actions ADD CONSTRAINT external_actions_kind_check
    CHECK (kind IN ('slack_post','connection_write','hosted_run_start',
                    'email_send','origin_push','copy_publish','telegram_post',
                    'pull_request_opened','handover_written','leanix_change'));
