-- A person's push notifications (ADR 0077, slice N3 of issue 384): the SQLite mirror of the
-- Postgres migration 0052. Four tables of their own, beside the log, with no foreign key to
-- `threads`: a thread's notifications are erased by `erase_thread_notifications`, a person's rows by
-- `erase_owner_notifications`.
--
-- A device's address (an endpoint, a token or a topic, and the Web Push keys) is a capability to push
-- to that device. It has columns of its own, which no read of a device selects: only
-- `device_address` reads them, for the dispatcher.
--
-- Times are microseconds since the epoch (INTEGER), a uuid is its canonical text and a flag is 0 or
-- 1, as `migrations/0001_init.sql` says. The limit of ten devices per person is the store's: every
-- write is a `BEGIN IMMEDIATE` transaction on the one connection, so the count and the insert have
-- nobody between them.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE notification_devices (
    id           TEXT NOT NULL,
    owner        TEXT NOT NULL CHECK (owner <> ''),
    channel      TEXT NOT NULL CHECK (channel IN ('webpush', 'unifiedpush', 'ntfy', 'apns')),
    platform     TEXT NOT NULL CHECK (platform IN ('web', 'android', 'ios', 'desktop')),
    label        TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 80),
    address      TEXT NOT NULL CHECK (address <> ''),
    key_p256dh   TEXT CHECK (key_p256dh <> ''),
    key_auth     TEXT CHECK (key_auth <> ''),
    created_at   INTEGER NOT NULL,
    last_push_at INTEGER,
    CONSTRAINT notification_devices_pk PRIMARY KEY (id),
    CONSTRAINT notification_devices_address_per_owner UNIQUE (owner, channel, address),
    CONSTRAINT notification_devices_keys_together CHECK ((key_p256dh IS NULL) = (key_auth IS NULL))
) WITHOUT ROWID;

CREATE INDEX notification_devices_owner_created ON notification_devices (owner, created_at, id);

CREATE TABLE notification_settings (
    owner    TEXT NOT NULL CHECK (owner <> ''),
    level    TEXT NOT NULL CHECK (level IN ('all', 'needs_you', 'off')),
    language TEXT NOT NULL CHECK (
                 length(language) BETWEEN 1 AND 35 AND language NOT GLOB '*[^A-Za-z0-9-]*'),
    CONSTRAINT notification_settings_pk PRIMARY KEY (owner)
) WITHOUT ROWID;

CREATE TABLE notification_thread_levels (
    owner  TEXT NOT NULL CHECK (owner <> ''),
    thread TEXT NOT NULL,
    level  TEXT NOT NULL CHECK (level IN ('all', 'needs_you', 'off')),
    CONSTRAINT notification_thread_levels_pk PRIMARY KEY (owner, thread)
) WITHOUT ROWID;

CREATE TABLE notifications (
    id         TEXT NOT NULL,
    owner      TEXT NOT NULL CHECK (owner <> ''),
    thread     TEXT NOT NULL,
    kind       TEXT NOT NULL CHECK (kind IN ('needs_you', 'done', 'failed', 'pull_request')),
    count      INTEGER NOT NULL CHECK (count >= 0),
    cause      INTEGER NOT NULL,
    at         INTEGER NOT NULL,
    expires    INTEGER,
    superseded INTEGER NOT NULL DEFAULT 0 CHECK (superseded IN (0, 1)),
    CONSTRAINT notifications_pk PRIMARY KEY (id),
    CONSTRAINT notifications_dedupe UNIQUE (owner, thread, cause, kind)
) WITHOUT ROWID;

CREATE INDEX notifications_owner_thread ON notifications (owner, thread);
