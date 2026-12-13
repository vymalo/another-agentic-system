-- A person's own cloud agents (ADR 0131, decision 3): one row per agent, beside the log. The platform
-- keeps the running agent; the orchestrator keeps the owner, the id, the kind and the form. A row with no
-- agent on the platform is listed as `failed`, so the person can delete it.
--
--   id          the agent's name on the platform: `k-<24 hex digits of the owner key>-<6 of a-z and
--               0-9>`, 33 characters. It is the key: a name is unique on the platform
--   owner       the person (`UserId`), as `threads.owner` is. The column is named `owner`, so
--               `orch_owner_move()` (migration 0042) moves it to the identity provider's `sub` with the
--               other tables of people
--   kind        `folder` or `coder` (`CloudAgentKind`), so a list can be read without the form
--   form        the person's form as JSON (`CloudAgentForm`). It holds their instructions, so it is
--               never logged and an erase of the person removes the row
--   created_at  when the row was made, as the caller says
--
-- There is no foreign key: a person is not a row of this database (the identity provider's account).
-- One create or delete of a person at a time is the store's advisory lock on the owner
-- (`pg_advisory_xact_lock`), not a constraint.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE cloud_agents (
    id         text        NOT NULL PRIMARY KEY CHECK (id ~ '^k-[0-9a-f]{24}-[a-z0-9]{6}$'),
    owner      text        NOT NULL CHECK (owner <> ''),
    kind       text        NOT NULL CHECK (kind IN ('folder', 'coder')),
    form       jsonb       NOT NULL,
    created_at timestamptz NOT NULL
);

CREATE INDEX cloud_agents_owner ON cloud_agents (owner, created_at, id);
