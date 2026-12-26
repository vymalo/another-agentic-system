-- The agents and the teams a shared project may use in its chats (ADR 0139): a list in the project's row, at most 50, which
-- is read and written with the project. The rules are the core's (`orch_core::Project`).
--
-- projects.agents   [{id, kind: agent|team, addedBy (`project_people.id`), addedAt}], in the order they were added. It holds
--                   no name and no instruction: those are read where the person who added it keeps them
--
-- Never edit an applied migration; add a new one.

ALTER TABLE projects ADD COLUMN agents jsonb NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(agents) = 'array');
