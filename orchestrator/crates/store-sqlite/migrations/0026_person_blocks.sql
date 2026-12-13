-- The kill switch's blocks (issue #295): the SQLite form of `store-postgres/migrations/0064_person_blocks.sql`,
-- which has the reasons for each column.
--
-- One row per block, kept after it is lifted. At most one standing block per person: the partial unique
-- index. Times are microseconds since the epoch, as in the other tables.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE person_blocks (
    id          TEXT    NOT NULL PRIMARY KEY,
    owner       TEXT    NOT NULL CHECK (owner <> '' AND length(owner) <= 254),
    reason      TEXT    NOT NULL CHECK (length(reason) BETWEEN 1 AND 500),
    blocked_by  TEXT    NOT NULL CHECK (blocked_by <> ''),
    blocked_at  INTEGER NOT NULL,
    lifted_at   INTEGER,
    lifted_by   TEXT    CHECK (lifted_by <> ''),
    lift_reason TEXT    CHECK (length(lift_reason) BETWEEN 1 AND 500),
    CONSTRAINT person_blocks_lift_all_or_none CHECK (
        (lifted_at IS NULL) = (lifted_by IS NULL) AND (lifted_at IS NULL) = (lift_reason IS NULL))
);

CREATE UNIQUE INDEX person_blocks_standing_idx ON person_blocks (owner) WHERE lifted_at IS NULL;
CREATE INDEX person_blocks_owner_idx ON person_blocks (owner);
CREATE INDEX person_blocks_blocked_idx ON person_blocks (blocked_at DESC, id DESC);
