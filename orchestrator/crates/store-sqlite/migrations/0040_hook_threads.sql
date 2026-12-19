-- Threads that a GitHub App webhook started: the SQLite form of `store-postgres/migrations/0087_hook_threads.sql`,
-- which has the reasons for the column. `hook_origin` is JSON text, NULL for every other thread.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE threads ADD COLUMN hook_origin TEXT;

CREATE INDEX threads_hook ON threads (owner, created_at DESC, id DESC) WHERE hook_origin IS NOT NULL;
