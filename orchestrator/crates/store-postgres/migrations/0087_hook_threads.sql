-- Threads that a GitHub App webhook started (ADR 0136): the kind `hook`.
--
--   threads.hook_origin   JSON text `{"repository": "owner/name", "number": 7, "event": "issue"}`, set when the
--                         thread is created for a delivery and never changed; NULL for every other thread, and
--                         for every thread that exists now
--
-- A thread with a `hook_origin` is no row of the owner's list or of the search; `listHookThreads` lists it, from
-- the partial index below. The change adds a column and an index, and writes no row.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE threads ADD COLUMN hook_origin text;

CREATE INDEX threads_hook ON threads (owner, created_at DESC, id DESC) WHERE hook_origin IS NOT NULL;
