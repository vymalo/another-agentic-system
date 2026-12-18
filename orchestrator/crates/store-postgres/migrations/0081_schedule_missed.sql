-- A one-time schedule that could not fire is `stopped` for `missed` (draft ADR amendment to the schedules ADR; owner
-- decision of 2026-12-18). Before this, such a schedule was `active` with no `next_due`, and only `last_refusal` said
-- why it never ran. It is held more than a day (`spend_unfired`), or its time fell inside a block (`skip_schedule`).
--
-- The `state` check of migration 0077 lists the stopped reasons; this adds `missed`. Schedules spent before this
-- migration stay `active` with no `next_due`: the old rows cannot be told apart, and none is changed.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE schedules DROP CONSTRAINT schedules_state;

ALTER TABLE schedules
    ADD CONSTRAINT schedules_state CHECK (
        (state = 'active' AND stopped_reason IS NULL AND stopped_at IS NULL)
        OR (state = 'stopped'
            AND stopped_reason IN ('key_gone', 'key_expired', 'permission_lost', 'person_erased', 'missed')
            AND stopped_at IS NOT NULL
            AND next_due IS NULL)
    );
