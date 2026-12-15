-- A temporary chat (issue #335, slice 13): the SQLite form of
-- `store-postgres/migrations/0069_temporary_threads.sql`, which has the reasons for the column and the index.
--
-- `temporary` is 0 or 1.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE threads ADD COLUMN temporary INTEGER NOT NULL DEFAULT 0 CHECK (temporary IN (0, 1));

CREATE INDEX threads_temporary_idle ON threads (updated_at, id)
    WHERE temporary = 1 AND child_of IS NULL;
