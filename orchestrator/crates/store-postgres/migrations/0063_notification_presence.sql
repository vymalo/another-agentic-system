-- The pushes of a notification and the presence that quiets them (ADR 0077, slice N3c of issue 384):
-- one more outbox kind (`notify`) and a table of presence leases.
--
-- A `notify` row is one push of one notification to one device. Its payload is two ids and nothing
-- else: no address, no key, no word of the thread.
--
-- `notification_presence`: the device `device` of `owner` has `thread` open until `lapses_at`. A stream
-- renews the lease every 20 seconds for 45, and the dispatcher reads it before it sends. One row per
-- device and thread; the owner is a column as well, so that no statement can touch another person's
-- lease. As the other notification tables (migration 0052) it has NO foreign key to `threads` (the
-- thread's deletion calls `erase_thread_notifications`) and none to `notification_devices` (a device's
-- removal deletes its leases in the same transaction). A lapsed row is harmless to a read, which
-- compares `lapses_at`, and is swept by the next renewal of the same person.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE outbox DROP CONSTRAINT outbox_kind_check;
ALTER TABLE outbox ADD CONSTRAINT outbox_kind_check
    CHECK (kind IN ('delegate', 'cancel', 'verify', 'title', 'description', 'suggestions', 'steer',
                    'ask', 'notify')) NOT VALID;
ALTER TABLE outbox VALIDATE CONSTRAINT outbox_kind_check;

CREATE TABLE notification_presence (
    owner  text NOT NULL CHECK (owner <> ''),
    device uuid NOT NULL,
    thread uuid NOT NULL,
    lapses_at timestamptz NOT NULL,
    CONSTRAINT notification_presence_pk PRIMARY KEY (device, thread)
);

CREATE INDEX notification_presence_owner ON notification_presence (owner, lapses_at);
CREATE INDEX notification_presence_owner_thread ON notification_presence (owner, thread);
