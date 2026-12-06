-- A schedule the agent keeps (`schedules/v1`, `source: "agent"`): the same row as an orchestrator's,
-- with the agent's own id for it and no `next_due` (the agent owns the clock, and the dispatcher reads
-- what is due by this column, so such a row is never fired here). Its firings come back as tasks of
-- the agent and are told to the schedule's thread.
--
--   remote_id   the agent's id for the schedule; NOT NULL exactly when source = 'agent'
--
-- Never edit an applied migration; add a new one.

ALTER TABLE schedules ADD COLUMN remote_id text;

ALTER TABLE schedules DROP CONSTRAINT schedules_source;
ALTER TABLE schedules ADD CONSTRAINT schedules_source CHECK (source IN ('orchestrator', 'agent'));
ALTER TABLE schedules ADD CONSTRAINT schedules_remote_id CHECK (
    (source = 'agent' AND remote_id IS NOT NULL AND btrim(remote_id) <> '' AND next_due IS NULL)
    OR (source = 'orchestrator' AND remote_id IS NULL)
);

CREATE INDEX schedules_agent ON schedules (id) WHERE source = 'agent';
