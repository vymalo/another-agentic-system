-- Counts kept after an account erase (ADR 0098, decision 4). The same change as Postgres' `0058`:
--
--   usage_tasks.keep_until   NULL for every row of a person who exists; for the rows an account erase left
--                            under a pseudonym, the time (microseconds since the epoch) the sweep deletes
--                            them at.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE usage_tasks ADD COLUMN keep_until integer;

CREATE INDEX usage_tasks_keep_until ON usage_tasks (keep_until) WHERE keep_until IS NOT NULL;
