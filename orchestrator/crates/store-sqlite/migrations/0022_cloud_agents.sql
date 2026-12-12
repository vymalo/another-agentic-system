-- A person's own cloud agents (ADR 0131, decision 3), the SQLite form of Postgres migration 0059: one
-- row per agent, beside the log. The platform keeps the running agent; a row with no agent there is
-- listed as `failed`, so the person can delete it. See
-- `store-postgres/migrations/0059_cloud_agents.sql` for what each column means.
--
--   form         the person's form as JSON text (`CloudAgentForm`): it holds their instructions, so it is
--                never logged
--   created_at   microseconds since the Unix epoch, like every time of this store
--
-- Never edit an applied migration; add a new one.

CREATE TABLE cloud_agents (
    id         TEXT    NOT NULL PRIMARY KEY CHECK (length(id) = 33 AND id GLOB 'k-*'),
    owner      TEXT    NOT NULL CHECK (owner <> ''),
    kind       TEXT    NOT NULL CHECK (kind IN ('folder', 'coder')),
    form       TEXT    NOT NULL CHECK (json_valid(form)),
    created_at INTEGER NOT NULL
) WITHOUT ROWID;

CREATE INDEX cloud_agents_owner ON cloud_agents (owner, created_at, id);
