-- The file age sweep (ADR 0094, slice R5): a thread idle for `retention.filesDays` loses its files,
-- and its artifact references stay in the log, which is not rewritten. This table is the mark that
-- says those files were erased on purpose, so the API answers 410 for one and not 404.
--
--   thread_id   the thread whose files were erased; the row goes with the thread
--   erased_at   when the sweep marked them, before it removed them
--   purged_at   when the store confirmed the removal; null while it is still to be done or retried
--
-- A thread that changes after `erased_at` is swept again once it has been idle for the age.
-- Never edit an applied migration; add a new one.

CREATE TABLE thread_files_erased (
    thread_id uuid PRIMARY KEY REFERENCES threads (id) ON DELETE CASCADE,
    erased_at timestamptz NOT NULL,
    purged_at timestamptz
);
