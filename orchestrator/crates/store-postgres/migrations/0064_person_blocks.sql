-- The kill switch: the people an operator stopped from starting new work, and the record of each switch
-- (issue #295, `killSwitch` section of the configuration). One table of its own, beside the log: no event
-- records a block, a fork does not inherit it, an export does not carry it.
--
-- person_blocks, one row per block, kept after it is lifted (the record of who stopped whom, and who let
-- them go):
--   id           the block's id (not secret)
--   owner        the person stopped (`UserId`), as `threads.owner` is; named `owner`, so `orch_owner_move()`
--                (migration 0042) moves it with the other tables of people
--   reason       why it was made: for the operators, never shown to the person
--   blocked_by   the operator (`UserId`) who made it
--   blocked_at   when
--   lifted_at, lifted_by, lift_reason   when, by whom and why it was lifted: all three or none
--
-- A person is blocked while a row of theirs has no lifted_at. The partial unique index below holds the
-- rule "at most one standing block per person" in the database itself, so two operators who block the same
-- person at once write one row. Lifting is one conditional UPDATE.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE person_blocks (
    id          uuid        NOT NULL,
    owner       text        NOT NULL CHECK (owner <> '' AND char_length(owner) <= 254),
    reason      text        NOT NULL CHECK (char_length(reason) BETWEEN 1 AND 500),
    blocked_by  text        NOT NULL CHECK (blocked_by <> ''),
    blocked_at  timestamptz NOT NULL,
    lifted_at   timestamptz,
    lifted_by   text        CHECK (lifted_by <> ''),
    lift_reason text        CHECK (char_length(lift_reason) BETWEEN 1 AND 500),
    CONSTRAINT person_blocks_pk PRIMARY KEY (id),
    CONSTRAINT person_blocks_lift_all_or_none CHECK (
        (lifted_at IS NULL) = (lifted_by IS NULL) AND (lifted_at IS NULL) = (lift_reason IS NULL))
);

-- at most one standing block per person; also the index of the question every run start asks
CREATE UNIQUE INDEX person_blocks_standing_idx ON person_blocks (owner) WHERE lifted_at IS NULL;
CREATE INDEX person_blocks_owner_idx ON person_blocks (owner);
CREATE INDEX person_blocks_blocked_idx ON person_blocks (blocked_at DESC, id DESC);
