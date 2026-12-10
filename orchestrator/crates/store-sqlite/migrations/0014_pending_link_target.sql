-- A pending authorization can be for a person's link to an external account as well as for one of their
-- own MCP servers (ADR 0064, decision 4), the SQLite form of Postgres migration 0051. The column
-- `server` keeps its name and gains a second form, `link:` and the provider's word (today
-- `link:github`). See `store-postgres/migrations/0051_pending_link_target.sql` for what it means.
--
-- SQLite cannot alter a CHECK constraint, so the table is rebuilt as 0013 rebuilt `events`: create
-- the new table, copy every row as it was, drop, rename, recreate the index. Nothing refers to this
-- table, and an authorization that was pending stays pending.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE user_tool_oauth_pending_new (
    state_hash BLOB    NOT NULL PRIMARY KEY CHECK (length(state_hash) = 32),
    owner      TEXT    NOT NULL CHECK (owner <> ''),
    server     TEXT    NOT NULL CHECK (
                           (length(server) = 12
                            AND server GLOB 'u-*'
                            AND substr(server, 3) NOT GLOB '*[^a-z0-9]*')
                           OR server = 'link:github'),
    expires_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    UNIQUE (owner, server)
) WITHOUT ROWID;

INSERT INTO user_tool_oauth_pending_new (state_hash, owner, server, expires_at, created_at)
    SELECT state_hash, owner, server, expires_at, created_at FROM user_tool_oauth_pending;

DROP TABLE user_tool_oauth_pending;
ALTER TABLE user_tool_oauth_pending_new RENAME TO user_tool_oauth_pending;

CREATE INDEX user_tool_oauth_pending_expires_at ON user_tool_oauth_pending (expires_at);
