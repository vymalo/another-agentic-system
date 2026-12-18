-- The deliveries of GitHub Apps' webhooks (ADR 0135): the dedupe keys, and the rows the hourly limits count.
--
--   hook         the App's `{hook}` id, the path segment of its webhook address
--   delivery_id  X-GitHub-Delivery; a redelivery keeps it, so it is unique per hook
--   digest       lower-case hex SHA-256 of the raw body; unique per hook, so a captured body replayed under a new
--                delivery id is a duplicate (the header is not signed)
--   decision     what stands after the limits: start, continue, notify, ci or ignored
--   sender       the login that caused the event, for the limit of one sender
--
-- Rows older than four days are deleted by the statement that inserts the next one: no timer. Counting the last
-- hour reads `(hook, received_at)`. The inbox row of the delivery is written in the same transaction.
--
-- The inbox gains the kind `github_event`.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE github_deliveries (
    hook        text        NOT NULL CHECK (char_length(hook) BETWEEN 1 AND 64),
    delivery_id text        NOT NULL CHECK (char_length(delivery_id) BETWEEN 1 AND 256),
    digest      text        NOT NULL CHECK (char_length(digest) = 64),
    received_at timestamptz NOT NULL,
    event       text        NOT NULL,
    sender      text,
    decision    text        NOT NULL CHECK (decision IN ('start', 'continue', 'notify', 'ci', 'ignored')),
    PRIMARY KEY (hook, delivery_id),
    UNIQUE (hook, digest)
);

CREATE INDEX github_deliveries_recent ON github_deliveries (hook, received_at);

ALTER TABLE inbox DROP CONSTRAINT inbox_kind_check;
ALTER TABLE inbox ADD CONSTRAINT inbox_kind_check CHECK (kind IN ('timer', 'ci_report', 'github_event'));
