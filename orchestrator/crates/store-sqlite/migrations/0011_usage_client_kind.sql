-- The kind of client a task's usage belongs to, in SQLite: the counterpart of Postgres's
-- `0046_usage_client_kind.sql`, NULL when the usage named none. An application that embeds the
-- orchestrator has no edge in front of it, so its rows keep NULL; the column is here so that both
-- stores keep the same row.
-- Never edit an applied migration; add a new one.

ALTER TABLE usage_tasks ADD COLUMN client_kind TEXT
    CHECK (client_kind IN ('phone', 'desktop', 'web', 'agent'));
