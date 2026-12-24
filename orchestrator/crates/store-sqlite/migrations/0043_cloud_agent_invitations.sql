-- The invitations to a person's cloud agent, and the members they make (ADR 0131, amendment 13), the SQLite
-- form of Postgres migration 0091: see `store-postgres/migrations/0091_cloud_agent_invitations.sql` for what
-- each column means. `owner` is the member, NULL while nobody accepted.
--
--   id           the invitation's id, as hyphenated text
--   created_at, expires_at, accepted_at   microseconds since the Unix epoch, like every time of this store
--
-- Never edit an applied migration; add a new one.

CREATE TABLE cloud_agent_invitations (
    id          TEXT    NOT NULL PRIMARY KEY,
    agent       TEXT    NOT NULL REFERENCES cloud_agents (id) ON DELETE CASCADE,
    label       TEXT    NOT NULL CHECK (length(label) <= 80),
    digest      TEXT    NOT NULL UNIQUE CHECK (length(digest) = 64),
    owner       TEXT    CHECK (owner <> ''),
    created_at  INTEGER NOT NULL,
    expires_at  INTEGER NOT NULL CHECK (expires_at > created_at),
    accepted_at INTEGER,
    CHECK ((owner IS NULL) = (accepted_at IS NULL))
) WITHOUT ROWID;

CREATE INDEX cloud_agent_invitations_agent_idx ON cloud_agent_invitations (agent, created_at, id);
CREATE INDEX cloud_agent_invitations_owner_idx ON cloud_agent_invitations (owner) WHERE owner IS NOT NULL;
