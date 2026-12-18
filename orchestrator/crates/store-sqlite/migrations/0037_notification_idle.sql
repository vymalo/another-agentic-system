-- The `idle` notification kind (the owner's decision of 2026-12-18, Q186): the SQLite form of
-- `store-postgres/migrations/0082_notification_idle.sql`, which has the reasons.
--
-- SQLite cannot change a CHECK in place, so `notifications` is rebuilt the documented way: the new
-- table is the old one with `idle` in the kind CHECK and the columns in the same order, the rows
-- are copied by name, and the index is made again. No table points at `notifications`.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE notifications_new (
    id         TEXT NOT NULL,
    owner      TEXT NOT NULL CHECK (owner <> ''),
    thread     TEXT NOT NULL,
    kind       TEXT NOT NULL CHECK (kind IN ('needs_you', 'done', 'failed', 'pull_request', 'idle')),
    count      INTEGER NOT NULL CHECK (count >= 0),
    cause      INTEGER NOT NULL,
    at         INTEGER NOT NULL,
    expires    INTEGER,
    superseded INTEGER NOT NULL DEFAULT 0 CHECK (superseded IN (0, 1)),
    CONSTRAINT notifications_pk PRIMARY KEY (id),
    CONSTRAINT notifications_dedupe UNIQUE (owner, thread, cause, kind)
) WITHOUT ROWID;

INSERT INTO notifications_new (id, owner, thread, kind, count, cause, at, expires, superseded)
SELECT id, owner, thread, kind, count, cause, at, expires, superseded FROM notifications;

DROP TABLE notifications;
ALTER TABLE notifications_new RENAME TO notifications;

CREATE INDEX notifications_owner_thread ON notifications (owner, thread);
