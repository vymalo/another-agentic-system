-- The pushes of a notification and the presence that quiets them (ADR 0077, slice N3c of issue 384),
-- the SQLite form of Postgres migration 0063: one more outbox kind (`notify`) and a table of
-- presence leases.
--
-- A `notify` row is one push of one notification to one device. Its payload is two ids and nothing
-- else: no address, no key, no word of the thread.
--
-- SQLite cannot alter a CHECK constraint, so `outbox` is rebuilt as its documented procedure says
-- (create the new table, copy, drop, rename, recreate the indexes), as migration 0010 did. The runner
-- turns the foreign keys off around a migration for exactly this. No row changes meaning: every
-- column is copied as it was.
--
-- `notification_presence`: the device `device` of `owner` has `thread` open until `lapses_at` (a
-- microsecond instant, as every time of this file). One row per device and thread; the owner is in
-- the key as well, so that no statement can touch another person's lease. As the other notification
-- tables it has NO foreign key to `threads` (the thread's deletion calls `erase_thread_notifications`)
-- and none to `notification_devices` (a device's removal deletes its leases in the same transaction).
--
-- Never edit an applied migration; add a new one.

CREATE TABLE outbox_new (
    id              TEXT PRIMARY KEY,
    ord             INTEGER NOT NULL UNIQUE,
    thread_id       TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
    owner           TEXT,
    kind            TEXT NOT NULL CHECK (kind IN (
        'delegate', 'cancel', 'verify', 'title', 'description', 'suggestions', 'steer', 'ask',
        'notify')),
    payload         TEXT NOT NULL,
    status          TEXT NOT NULL CHECK (status IN (
        'pending', 'inflight', 'delivered', 'dead', 'skipped')),
    attempts        INTEGER NOT NULL DEFAULT 0,
    next_attempt_at INTEGER NOT NULL,
    lease_owner     TEXT,
    lease_until     INTEGER,
    sent_at         INTEGER,
    task_id         TEXT,
    last_error      TEXT,
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL,
    refunded        INTEGER NOT NULL DEFAULT 0,
    CHECK (owner IS NOT NULL OR status NOT IN ('pending', 'inflight'))
);
INSERT INTO outbox_new (id, ord, thread_id, owner, kind, payload, status, attempts,
                        next_attempt_at, lease_owner, lease_until, sent_at, task_id, last_error,
                        created_at, updated_at, refunded)
    SELECT id, ord, thread_id, owner, kind, payload, status, attempts,
           next_attempt_at, lease_owner, lease_until, sent_at, task_id, last_error,
           created_at, updated_at, refunded
      FROM outbox;
DROP TABLE outbox;
ALTER TABLE outbox_new RENAME TO outbox;
CREATE INDEX outbox_open ON outbox (ord) WHERE status IN ('pending', 'inflight');
CREATE INDEX outbox_open_thread ON outbox (thread_id, ord) WHERE status IN ('pending', 'inflight');
CREATE INDEX outbox_open_owner ON outbox (owner, ord) WHERE status IN ('pending', 'inflight');
CREATE INDEX outbox_inflight_owner ON outbox (owner, lease_until) WHERE status = 'inflight';
CREATE INDEX outbox_open_cancel ON outbox (ord)
    WHERE kind = 'cancel' AND status IN ('pending', 'inflight');

CREATE TABLE notification_presence (
    owner  TEXT NOT NULL CHECK (owner <> ''),
    device TEXT NOT NULL,
    thread TEXT NOT NULL,
    lapses_at INTEGER NOT NULL,
    CONSTRAINT notification_presence_pk PRIMARY KEY (device, thread)
) WITHOUT ROWID;

CREATE INDEX notification_presence_owner ON notification_presence (owner, lapses_at);
CREATE INDEX notification_presence_thread ON notification_presence (owner, thread);
