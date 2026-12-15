-- A temporary chat (issue #335, slice 13): a thread the person opened as temporary is erased 24 hours after
-- its last change, with its usage kept (ADR 0043 keeps the ledger when a thread goes).
--
--   threads.temporary  true for a temporary chat. Fixed when the thread is created and never changed: an
--                      edit or a fork of a temporary thread is made temporary by the application, so that
--                      what was said in one never outlives it in another. The memory feature reads it to
--                      stay off in the thread.
--
-- The partial index serves the retention sweep: the idle temporary threads oldest first, which are a
-- handful at any time, without a scan of every thread.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE threads ADD COLUMN temporary boolean NOT NULL DEFAULT false;

CREATE INDEX threads_temporary_idle ON threads (updated_at, id)
    WHERE temporary AND child_of IS NULL;
