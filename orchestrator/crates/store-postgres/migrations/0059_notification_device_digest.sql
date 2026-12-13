-- A device's address leaves the store (ADR 0077, slice N3b of issue 384; the owner's decision of
-- 2026-12-12, "the app seals through the secret store, the store keeps a keyed digest").
--
-- Migration 0052 kept a device's endpoint, token or topic and its Web Push keys in columns of
-- `notification_devices`, as the caller gave them. From now on the application seals the address in the
-- secret store, under the key `device:<id>`, and the store keeps only `address_digest`: a keyed digest
-- (HMAC-SHA-256, 64 lowercase hexadecimal characters) of `(owner, channel, address)`, which is all the
-- once-only registration needs. The store never sees an address again.
--
-- THE EXISTING ROWS ARE DROPPED, and that loses nothing: no route wrote a device before this slice
-- (`NotificationStore` had no caller outside its own tests), so the table is empty in every deployment.
-- A row that existed would hold a plaintext address that cannot be sealed from here, because the key of
-- the digest is the application's, and keeping it would keep the very thing this migration removes. The
-- table is therefore dropped and made again with the new columns; nothing refers to it.
--
-- Never edit an applied migration; add a new one.

DROP TABLE notification_devices;

CREATE TABLE notification_devices (
    id             uuid NOT NULL,
    owner          text NOT NULL CHECK (owner <> ''),
    channel        text NOT NULL CHECK (channel IN ('webpush', 'unifiedpush', 'ntfy', 'apns')),
    platform       text NOT NULL CHECK (platform IN ('web', 'android', 'ios', 'desktop')),
    label          text NOT NULL CHECK (char_length(label) BETWEEN 1 AND 80),
    address_digest text NOT NULL CHECK (address_digest ~ '^[0-9a-f]{64}$'),
    created_at     timestamptz NOT NULL,
    last_push_at   timestamptz,
    CONSTRAINT notification_devices_pk PRIMARY KEY (id),
    CONSTRAINT notification_devices_digest_per_owner UNIQUE (owner, channel, address_digest)
);

CREATE INDEX notification_devices_owner_created ON notification_devices (owner, created_at, id);
