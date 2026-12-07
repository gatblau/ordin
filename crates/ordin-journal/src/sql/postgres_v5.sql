-- ADR-135: the hosted agent's run start is stored as `hosted_run_start`. The kind CHECK is dropped,
-- existing rows are renamed, and the CHECK is added back with the new name in place of the old one.
ALTER TABLE external_actions DROP CONSTRAINT external_actions_kind_check;
UPDATE external_actions SET kind = 'hosted_run_start' WHERE kind = 'wrightrun_run_start';
ALTER TABLE external_actions ADD CONSTRAINT external_actions_kind_check
    CHECK (kind IN ('slack_post','connection_write','hosted_run_start',
                    'email_send','origin_push','copy_publish','telegram_post',
                    'pull_request_opened','handover_written'));
