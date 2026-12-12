-- The file age sweep (ADR 0094, slice R5): the mark that a thread's files were erased for age, so
-- the API answers 410 for one of them and not 404. The Postgres form is `0056`; times are the
-- integer microseconds this store keeps everywhere.

CREATE TABLE thread_files_erased (
    thread_id TEXT PRIMARY KEY REFERENCES threads (id) ON DELETE CASCADE,
    erased_at INTEGER NOT NULL,
    purged_at INTEGER
);
