-- A purge row also says whose thread it was, so that the sweep can erase the person's own files of
-- the thread (ADR 0128) as the inline purge does, when the inline purge failed or never ran.
--
--   owner   the person whose deleted thread this is. NULL for a row written before this column, or
--           by an older process during a rollout, and once an account erase has removed the person's
--           files. The row is deleted when the purge finishes, and the name with it.

ALTER TABLE thread_purges ADD COLUMN owner TEXT;
