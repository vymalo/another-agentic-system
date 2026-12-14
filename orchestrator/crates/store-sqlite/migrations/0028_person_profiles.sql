-- The profile assignments of the `limits` section (issue #282): the SQLite form of
-- `store-postgres/migrations/0066_person_profiles.sql`, which has the reasons for each column.
--
-- One row per person; the primary key holds "at most one profile per person". Times are microseconds since the
-- epoch, as in the other tables.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE person_profiles (
    owner       TEXT    NOT NULL PRIMARY KEY CHECK (owner <> '' AND length(owner) <= 254),
    profile     TEXT    NOT NULL CHECK (profile <> '' AND length(profile) <= 64),
    assigned_by TEXT    NOT NULL CHECK (assigned_by <> ''),
    assigned_at INTEGER NOT NULL
);

CREATE INDEX person_profiles_assigned_idx ON person_profiles (assigned_at DESC, owner DESC);
