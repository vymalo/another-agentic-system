-- The `idle` notification kind (the owner's decision of 2026-12-18, Q186): the push of an idle team
-- that waits for the person's next message, apart from the `needs_you` of a form, a credential or a
-- hand-off. It collapses with the waits (the same class), so the person's next message withdraws it.
--
-- The CHECK of the `kind` column lists the kinds, so it is made again with `idle` in it. The rows
-- keep their kinds: a push an earlier build made for an idle team stays a `needs_you`.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE notifications DROP CONSTRAINT notifications_kind_check;
ALTER TABLE notifications ADD CONSTRAINT notifications_kind_check
    CHECK (kind IN ('needs_you', 'done', 'failed', 'pull_request', 'idle'));
