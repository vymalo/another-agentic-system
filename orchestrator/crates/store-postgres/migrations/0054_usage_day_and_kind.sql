-- The usage ledger by day and kind of work (ADR 0065, amended 2026-12-11): a task's row gains the UTC
-- day it is counted on and the kind of work it is, so a person can read a month by day, by kind, by
-- conversation and by agent. The month's totals do not move: `month` is untouched and the new day is
-- always inside it.
--
--   usage_tasks.day   'YYYY-MM-DD', the UTC day of the latest event that changed the row, as `month` is the
--                     UTC month of the same event. Nullable, for a rollout (below)
--   usage_tasks.kind  the closed set of the contract (`orch_core::UsageKind`): 'agent' (the thread's
--                     agent), 'sub_agent', 'asked_agent', 'title', 'description', 'embedding',
--                     'memory_refinement', 'speech'. This build writes 'agent' and 'asked_agent'; the others
--                     are reserved for the slices that count them
--
-- Backfill. The row's `seq` is the seq of the last event folded into it, so while the thread's log exists
-- that event says the day (the same instant that said the month) and the kind (an asked agent's events
-- have a `path` that starts `ask-`). A row whose thread was erased has no log left: it is placed on the
-- first day of its month and kept as 'agent'. Its month, and so every month's totals, is exact; its day
-- and its kind are not known. The same placement is used for a row whose event no longer agrees with its
-- month.
--
-- A build that predates this migration writes rows without the two columns while a rollout is half done:
-- the column default gives the kind, and `day` is nullable, so no commit of an older build is refused. A
-- row without a day, or whose day is outside its month (an older build moved the month and not the day),
-- is read as the first day of its month (`usage.rs`, `to_row`): the month's totals are the `month` column's
-- and never move. The CHECK on `day` is its form only, for the same reason.
--
-- The CHECKs are added NOT VALID and validated apart so that no lock is held while every row is read (see
-- `0023_usage_ledger.sql`).
--
-- Never edit an applied migration; add a new one.

ALTER TABLE usage_tasks ADD COLUMN day text COLLATE "C";
ALTER TABLE usage_tasks ADD COLUMN kind text NOT NULL DEFAULT 'agent';

UPDATE usage_tasks u
   SET kind = 'asked_agent'
  FROM events e
 WHERE e.thread_id = u.thread_id
   AND e.seq = u.seq
   AND e.kind IN ('model_usage', 'model_usage_total')
   AND e.data -> 'path' ->> 0 LIKE 'ask-%';

UPDATE usage_tasks u
   SET day = to_char(e.at AT TIME ZONE 'UTC', 'YYYY-MM-DD')
  FROM events e
 WHERE e.thread_id = u.thread_id
   AND e.seq = u.seq
   AND e.kind IN ('model_usage', 'model_usage_total')
   AND to_char(e.at AT TIME ZONE 'UTC', 'YYYY-MM') = u.month;

UPDATE usage_tasks SET day = month || '-01' WHERE day IS NULL;

ALTER TABLE usage_tasks ADD CONSTRAINT usage_tasks_day
    CHECK (day ~ '^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$') NOT VALID;
ALTER TABLE usage_tasks VALIDATE CONSTRAINT usage_tasks_day;

ALTER TABLE usage_tasks ADD CONSTRAINT usage_tasks_kind
    CHECK (kind IN ('agent', 'sub_agent', 'asked_agent', 'title', 'description', 'embedding',
                    'memory_refinement', 'speech')) NOT VALID;
ALTER TABLE usage_tasks VALIDATE CONSTRAINT usage_tasks_kind;

-- A person's days and kinds: the reads of the breakdown go by owner and month already (`usage_tasks_owner_month`).
