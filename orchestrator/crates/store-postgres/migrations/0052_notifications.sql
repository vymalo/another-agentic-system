-- A person's push notifications (ADR 0077, slice N3 of issue 384): their devices, their settings and
-- the notifications that the log made for them. Four tables of their own, beside the log, as the
-- prompt library (migration 0026) and the team presets (migration 0032) are: no event records a
-- device or a setting, and there is NO foreign key to `threads`, so a thread's notifications are
-- erased by the store's `erase_thread_notifications`, which the thread's deletion calls, and the
-- rows of a person by `erase_owner_notifications`.
--
-- A device's address (an endpoint, a token or a topic, and the Web Push keys) is a capability to push
-- to that device. It has columns of its own, which no read of a device selects: only
-- `device_address` reads them, for the dispatcher.
--
--   notification_devices
--     id            the device's id, the caller's; the whole primary key (ids come from entropy)
--     owner         the person (`UserId`). NOT EMPTY, for the reason of migration 0021
--     channel       `webpush` | `unifiedpush` | `ntfy` | `apns`
--     platform      `web` | `android` | `ios` | `desktop`
--     label         1 to 80 characters, no control character
--     address       the endpoint, token or topic; one device per (owner, channel, address)
--     key_p256dh, key_auth
--                   the Web Push keys: both present or both absent
--     created_at, last_push_at
--                   written by the application from its clock
--   notification_settings
--     owner         the primary key; a person who never chose has no row (every push, in English)
--     level         `all` | `needs_you` | `off`
--     language      1 to 35 ASCII letters, digits or hyphens
--   notification_thread_levels
--     (owner, thread) and the person's level for that thread; no row is `inherit`
--   notifications
--     id            the notification's id, the primary key; what an APNs push carries
--     owner, thread, kind (`needs_you` | `done` | `failed` | `pull_request`), count, cause (the
--     `seq` of the event that made it), at, expires, superseded
--     (owner, thread, cause, kind) is unique: the same intent again is the first notification
--
-- The limit of ten devices per person is the store's, kept by a transaction-scoped advisory lock of
-- the owner that every write of a device or a notification takes (`PgStore`, `notifications.rs`):
-- the two-`int4` form with the class 0x6e6f_7466 ("notf"), a key space of its own. No constraint can
-- say it.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE notification_devices (
    id           uuid NOT NULL,
    owner        text NOT NULL CHECK (owner <> ''),
    channel      text NOT NULL CHECK (channel IN ('webpush', 'unifiedpush', 'ntfy', 'apns')),
    platform     text NOT NULL CHECK (platform IN ('web', 'android', 'ios', 'desktop')),
    label        text NOT NULL CHECK (char_length(label) BETWEEN 1 AND 80),
    address      text NOT NULL CHECK (address <> ''),
    key_p256dh   text CHECK (key_p256dh <> ''),
    key_auth     text CHECK (key_auth <> ''),
    created_at   timestamptz NOT NULL,
    last_push_at timestamptz,
    CONSTRAINT notification_devices_pk PRIMARY KEY (id),
    CONSTRAINT notification_devices_address_per_owner UNIQUE (owner, channel, address),
    CONSTRAINT notification_devices_keys_together CHECK ((key_p256dh IS NULL) = (key_auth IS NULL))
);

CREATE INDEX notification_devices_owner_created ON notification_devices (owner, created_at, id);

CREATE TABLE notification_settings (
    owner    text NOT NULL CHECK (owner <> ''),
    level    text NOT NULL CHECK (level IN ('all', 'needs_you', 'off')),
    language text NOT NULL CHECK (language ~ '^[A-Za-z0-9-]{1,35}$'),
    CONSTRAINT notification_settings_pk PRIMARY KEY (owner)
);

CREATE TABLE notification_thread_levels (
    owner  text NOT NULL CHECK (owner <> ''),
    thread uuid NOT NULL,
    level  text NOT NULL CHECK (level IN ('all', 'needs_you', 'off')),
    CONSTRAINT notification_thread_levels_pk PRIMARY KEY (owner, thread)
);

CREATE TABLE notifications (
    id         uuid NOT NULL,
    owner      text NOT NULL CHECK (owner <> ''),
    thread     uuid NOT NULL,
    kind       text NOT NULL CHECK (kind IN ('needs_you', 'done', 'failed', 'pull_request')),
    count      bigint NOT NULL CHECK (count >= 0),
    cause      bigint NOT NULL,
    at         timestamptz NOT NULL,
    expires    timestamptz,
    superseded boolean NOT NULL DEFAULT false,
    CONSTRAINT notifications_pk PRIMARY KEY (id),
    CONSTRAINT notifications_dedupe UNIQUE (owner, thread, cause, kind)
);

CREATE INDEX notifications_owner_thread ON notifications (owner, thread);
