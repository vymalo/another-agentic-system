-- A device's address leaves the store (ADR 0077, slice N3b of issue 384): the SQLite mirror of the
-- Postgres migration 0059. The application seals the address in the secret store, under the key
-- `device:<id>`, and the store keeps only `address_digest`, a keyed digest (HMAC-SHA-256, 64 lowercase
-- hexadecimal characters) of `(owner, channel, address)`.
--
-- THE EXISTING ROWS ARE DROPPED, and that loses nothing: no route wrote a device before this slice, so the
-- table is empty in every deployment. A row that existed would hold a plaintext address that cannot be
-- sealed from here, and keeping it would keep what this migration removes.
--
-- Never edit an applied migration; add a new one.

DROP TABLE notification_devices;

CREATE TABLE notification_devices (
    id             TEXT NOT NULL,
    owner          TEXT NOT NULL CHECK (owner <> ''),
    channel        TEXT NOT NULL CHECK (channel IN ('webpush', 'unifiedpush', 'ntfy', 'apns')),
    platform       TEXT NOT NULL CHECK (platform IN ('web', 'android', 'ios', 'desktop')),
    label          TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 80),
    address_digest TEXT NOT NULL CHECK (
                       length(address_digest) = 64 AND address_digest NOT GLOB '*[^0-9a-f]*'),
    created_at     INTEGER NOT NULL,
    last_push_at   INTEGER,
    CONSTRAINT notification_devices_pk PRIMARY KEY (id),
    CONSTRAINT notification_devices_digest_per_owner UNIQUE (owner, channel, address_digest)
) WITHOUT ROWID;

CREATE INDEX notification_devices_owner_created ON notification_devices (owner, created_at, id);
