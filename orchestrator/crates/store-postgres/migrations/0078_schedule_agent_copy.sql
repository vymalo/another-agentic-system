-- Whether the agent still holds its copy of a stopped schedule (draft ADR amendment to the schedules ADR, issue #414;
-- the design "API key roles and schedule binding", slice S5).
--
--   agent_deleted_at  when the reaper saw the agent's copy of a stopped schedule gone (deleted, or never known).
--                     NULL while the copy may still fire, and for every schedule the orchestrator keeps.
--
-- A schedule the agent keeps runs on the agent's clock, so stopping the row here does not stop the agent. The reaper
-- reads the stopped, agent-kept rows with no `agent_deleted_at`, deletes each at its agent, and sets the column; an
-- agent that cannot be reached leaves it NULL and is asked again at the next pass.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE schedules
    ADD COLUMN agent_deleted_at timestamptz;

CREATE INDEX schedules_agent_copy ON schedules (id)
    WHERE source = 'agent' AND state = 'stopped' AND agent_deleted_at IS NULL;
