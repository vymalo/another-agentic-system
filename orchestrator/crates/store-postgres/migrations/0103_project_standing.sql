-- The limit that stopped a run of a shared project last (ADR 0139). It is only shown: nothing waits for it, and whoever
-- writes finds out whether it still holds.
--
-- projects.standing   {why: limit_reached|allowance_spent|no_pledge, until}. After `until` it counts for nothing. A new
--                     pledge and a new owner take it away. NULL: nothing stopped it
--
-- Never edit an applied migration; add a new one.

ALTER TABLE projects ADD COLUMN standing jsonb CHECK (standing IS NULL OR jsonb_typeof(standing) = 'object');
