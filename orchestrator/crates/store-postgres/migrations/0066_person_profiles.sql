-- Profile assignments: the named profile of the `limits` section an operator gave a person (issue #282). One
-- table of its own, beside the log: no event records an assignment, a fork does not inherit it, an export does
-- not carry it.
--
-- person_profiles, one row per person:
--   owner         the person (`UserId`), as `threads.owner` is; named `owner`, so `orch_owner_move()`
--                 (migration 0042) moves it with the other tables of people
--   profile       the profile's name as the configuration spells it; the name is not checked here (a profile
--                 the file no longer defines is ignored when limits are read)
--   assigned_by   the operator (`UserId`) who assigned it
--   assigned_at   when
--
-- The primary key holds "at most one profile per person" in the database itself, so two operators who assign
-- at once leave one row. Assigning is one upsert.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE person_profiles (
    owner       text        NOT NULL CHECK (owner <> '' AND char_length(owner) <= 254),
    profile     text        NOT NULL CHECK (profile <> '' AND char_length(profile) <= 64),
    assigned_by text        NOT NULL CHECK (assigned_by <> ''),
    assigned_at timestamptz NOT NULL,
    CONSTRAINT person_profiles_pk PRIMARY KEY (owner)
);

CREATE INDEX person_profiles_assigned_idx ON person_profiles (assigned_at DESC, owner DESC);
