-- Counts kept after an account erase (ADR 0098, decision 4): a row of the usage ledger of an erased person
-- stays for a set time, under a pseudonym, and then goes.
--
--   usage_tasks.keep_until   NULL for every row of a person who exists. When a person erases their account
--                            the rows that name no thread (their threads went with the erase) get the
--                            pseudonym as `owner` and the time the counts are deleted at here. The sweep
--                            deletes the rows whose `keep_until` has passed.
--
-- `owner` is not the person's key from then on, and nothing keeps the key beside it. The column is added
-- without a default and without a CHECK, so no row is rewritten (see `0023_usage_ledger.sql`).
--
-- Never edit an applied migration; add a new one.

ALTER TABLE usage_tasks ADD COLUMN keep_until timestamptz;

-- The keep sweep reads only the rows that have one.
CREATE INDEX usage_tasks_keep_until ON usage_tasks (keep_until) WHERE keep_until IS NOT NULL;
