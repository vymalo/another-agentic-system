-- The `idle` thread state (ADR 0074, amended 2026-12-15): a team that was stopped, whose hand-off
-- expired or went over the cap, or whose checkpoint the person continued, rests as `idle`. The job
-- is over, the thread is not finished, and the person's next message starts the next job.
--
-- Only the CHECK on `threads.state` changes: the state of a thread is also written in the log
-- (`thread_state` events keep it in their body), which has no CHECK on its values.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE threads DROP CONSTRAINT threads_state_check;
ALTER TABLE threads ADD CONSTRAINT threads_state_check CHECK (state IN (
    'queued', 'working', 'verifying', 'blocked', 'idle', 'done', 'failed', 'cancelled'));
