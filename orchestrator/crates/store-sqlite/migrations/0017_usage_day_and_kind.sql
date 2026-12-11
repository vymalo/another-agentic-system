-- The usage ledger by day and kind of work, in SQLite: the counterpart of Postgres's
-- `0054_usage_day_and_kind.sql` (ADR 0065, amended 2026-12-11). `day` is the UTC day ('YYYY-MM-DD') of the
-- latest event that changed the row, inside its `month`; `kind` is a word of the closed set
-- (`orch_core::UsageKind`). The month's totals do not move.
--
-- The backfill reads the log event the row's `seq` names (`events.at` is in microseconds): its day, and
-- its kind (an asked agent's events have a `path` that starts `ask-`). A row whose thread was erased, or
-- whose event no longer agrees with its month, is placed on the first day of its month and kept as
-- 'agent'.
-- Never edit an applied migration; add a new one.

ALTER TABLE usage_tasks ADD COLUMN day TEXT NOT NULL DEFAULT '0001-01-01'
    CHECK (day GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]');
ALTER TABLE usage_tasks ADD COLUMN kind TEXT NOT NULL DEFAULT 'agent'
    CHECK (kind IN ('agent', 'sub_agent', 'asked_agent', 'title', 'description', 'embedding',
                    'memory_refinement', 'speech'));

UPDATE usage_tasks
   SET kind = 'asked_agent'
 WHERE EXISTS (SELECT 1 FROM events e
                WHERE e.thread_id = usage_tasks.thread_id AND e.seq = usage_tasks.seq
                  AND e.kind IN ('model_usage', 'model_usage_total')
                  AND json_extract(e.data, '$.path[0]') LIKE 'ask-%');

UPDATE usage_tasks
   SET day = COALESCE(
        (SELECT strftime('%Y-%m-%d', e.at / 1000000, 'unixepoch') FROM events e
          WHERE e.thread_id = usage_tasks.thread_id AND e.seq = usage_tasks.seq
            AND e.kind IN ('model_usage', 'model_usage_total')
            AND strftime('%Y-%m', e.at / 1000000, 'unixepoch') = usage_tasks.month),
        month || '-01');
