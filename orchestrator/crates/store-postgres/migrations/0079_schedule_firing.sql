-- A claimed firing is in flight until its thread message is written (draft ADR amendment to the schedules ADR, issue
-- #414; the design "API key roles and schedule binding", slice S5 follow-up: closing the erase window).
--
--   firing_until  set by the claim, in the same statement, to the claim time plus the lease (two minutes); cleared when
--                 the firing ends. NULL for a schedule with no firing in flight. A worker that crashes leaves the mark
--                 to run out.
--
-- The erase of an account stops the person's schedules, then counts their marks that have not run out and refuses
-- while any is left, so a firing claimed before the stop cannot write its thread after the erase.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE schedules
    ADD COLUMN firing_until timestamptz;

CREATE INDEX schedules_firing ON schedules (owner)
    WHERE firing_until IS NOT NULL;
