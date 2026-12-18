-- Two follow-ups of the schedules (draft ADR amendment; owner decisions of 2026-12-18, Q196.1 and Q196.2).
--
-- 1. Per-firing in-flight mark. `schedules.firing_until` (0079) held one mark per schedule, so of two overlapping
--    firings (or an import pass and a claim) of one schedule the first to end cleared the other's mark. Each firing now
--    holds its own row here, keyed by a firing id, with the instant its lease runs out. The erase of an account counts
--    the rows of its schedules that have not run out. A deleted schedule takes its rows with it.
--
-- 2. Backfill. A one-time schedule that was spent before 0081 stayed `active` with no `next_due` and never fired
--    (`spend_unfired` of that time cleared only `next_due`). It becomes `stopped` for `missed`, as 0081 does for new
--    ones. A schedule the agent keeps has no `next_due` either, so only `orchestrator` ones are touched; one that
--    fired has a `last_fired` and is done, not missed. `stopped_at` is the time of this migration: the real time
--    was not kept.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE schedule_firings (
    id          uuid        PRIMARY KEY,
    schedule_id text        COLLATE "C" NOT NULL REFERENCES schedules (id) ON DELETE CASCADE,
    owner       text        NOT NULL,
    until       timestamptz NOT NULL
);

CREATE INDEX schedule_firings_owner ON schedule_firings (owner, until);
CREATE INDEX schedule_firings_schedule ON schedule_firings (schedule_id);

-- a mark of a worker that is running now is lost with the column; the lease was two minutes and nothing is in
-- production, so no row is carried over
DROP INDEX schedules_firing;
ALTER TABLE schedules DROP COLUMN firing_until;

UPDATE schedules
   SET state = 'stopped',
       stopped_reason = 'missed',
       stopped_at = now()
 WHERE state = 'active'
   AND source = 'orchestrator'
   AND kind = 'at'
   AND next_due IS NULL
   AND last_fired IS NULL;
