-- An API key becomes a credential (ADR 0083, issue #430): the SQLite form of
-- `store-postgres/migrations/0067_api_key_authentication.sql`, which has the reasons for each column.
--
-- `roles` is a JSON array of strings; `last_used_at` is microseconds since the epoch, or NULL.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE api_keys ADD COLUMN roles TEXT NOT NULL DEFAULT '[]';
ALTER TABLE api_keys ADD COLUMN last_used_at INTEGER;
