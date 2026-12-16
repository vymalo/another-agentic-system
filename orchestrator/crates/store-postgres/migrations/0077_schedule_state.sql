-- Whether a schedule fires, and why it did not (draft ADR amendment to the schedules ADR, issue #414; the design "API
-- key roles and schedule binding", slice S4).
--
--   state            `active`: the schedule fires when it is due. `stopped`: it ended for a reason of authority and
--                    never fires again; it stays listed, with the reason, until its owner deletes it.
--   stopped_reason   when `stopped`: `key_gone`, `key_expired`, `permission_lost` or `person_erased`
--   stopped_at       when it was stopped
--   last_refusal     the last firing that did not happen for a reason of the moment (the schedule stays `active`):
--                    `blocked`, `roles_stale`, `allowance`, `agent_unavailable` or `other`
--   last_refusal_at  when that was found out
--
-- The claim of a firing (`UPDATE ... WHERE next_due = armed`) is guarded by `state = 'active'` in the statement itself,
-- so a stopped schedule never fires, even for a worker that read it as due before it was stopped. A stop also clears
-- `next_due`, so the due index never lists a stopped schedule.
--
-- Every schedule made before this migration is `active`. The DEFAULT that fills the old rows is dropped in the same
-- migration, so a later insert must say what it means.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE schedules
    ADD COLUMN state           text        NOT NULL DEFAULT 'active',
    ADD COLUMN stopped_reason  text,
    ADD COLUMN stopped_at      timestamptz,
    ADD COLUMN last_refusal    text,
    ADD COLUMN last_refusal_at timestamptz;

ALTER TABLE schedules ALTER COLUMN state DROP DEFAULT;

ALTER TABLE schedules
    ADD CONSTRAINT schedules_state CHECK (
        (state = 'active' AND stopped_reason IS NULL AND stopped_at IS NULL)
        OR (state = 'stopped'
            AND stopped_reason IN ('key_gone', 'key_expired', 'permission_lost', 'person_erased')
            AND stopped_at IS NOT NULL
            AND next_due IS NULL)
    ),
    ADD CONSTRAINT schedules_last_refusal CHECK (
        (last_refusal IS NULL AND last_refusal_at IS NULL)
        OR (last_refusal IN ('blocked', 'roles_stale', 'allowance', 'agent_unavailable', 'other')
            AND last_refusal_at IS NOT NULL)
    );
