-- The `idle` thread state (ADR 0074, amended 2026-12-15): the SQLite form of
-- `store-postgres/migrations/0071_thread_idle.sql`, which has the reasons.
--
-- SQLite cannot change a CHECK in place, so `threads` is rebuilt the documented way (the runner
-- has `foreign_keys` off while a migration runs, so the tables that point at `threads` keep their
-- rows): the new table is the old one with `idle` in the state CHECK and the columns in the same
-- order, the rows are copied by name, and the indexes are made again.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE threads_new (
    id            TEXT PRIMARY KEY,
    owner         TEXT NOT NULL,
    title         TEXT NOT NULL,
    description   TEXT,
    agent_id      TEXT NOT NULL,
    release       TEXT,
    state         TEXT NOT NULL CHECK (state IN ('queued', 'working', 'verifying', 'blocked', 'idle', 'done', 'failed', 'cancelled')),
    job           TEXT NOT NULL DEFAULT '{}',
    version       INTEGER NOT NULL CHECK (version >= 1),
    last_seq      INTEGER NOT NULL DEFAULT 0 CHECK (last_seq >= 0),
    created_at    INTEGER NOT NULL,
    updated_at    INTEGER NOT NULL,
    forked_from   TEXT REFERENCES threads (id) ON DELETE SET NULL,
    forked_at     INTEGER,
    fork_kind     TEXT,
    visibility    TEXT NOT NULL DEFAULT 'private' CHECK (visibility IN ('private', 'internal', 'public')),
    share_nonce   BLOB,
    shared_at     INTEGER,
    pinned_at     INTEGER,
    archived_at   INTEGER,
    rail_parent   TEXT REFERENCES threads (id) ON DELETE SET NULL,
    rail_rank     TEXT NOT NULL,
    child_of      TEXT REFERENCES threads (id) DEFERRABLE INITIALLY DEFERRED,
    child_session TEXT,
    usage_through INTEGER NOT NULL DEFAULT 0,
    search_through INTEGER NOT NULL DEFAULT 0,
    search_fold   INTEGER NOT NULL DEFAULT 0,
    pick          TEXT,
    temporary     INTEGER NOT NULL DEFAULT 0 CHECK (temporary IN (0, 1)),
    CHECK ((forked_at IS NULL) = (fork_kind IS NULL)),
    CHECK (forked_from IS NULL OR forked_at IS NOT NULL),
    CHECK (forked_at IS NULL OR forked_at >= 0),
    CHECK (fork_kind IS NULL OR fork_kind IN ('fork', 'edit')),
    CHECK ((visibility = 'private') = (share_nonce IS NULL)),
    CHECK ((share_nonce IS NULL) = (shared_at IS NULL)),
    CHECK (share_nonce IS NULL OR length(share_nonce) = 16),
    CHECK ((child_of IS NULL) = (child_session IS NULL)),
    CHECK (child_session IS NULL OR length(child_session) BETWEEN 1 AND 512),
    CHECK (child_of IS NULL OR child_of <> id),
    CHECK (rail_parent IS NULL OR rail_parent <> id),
    CHECK (description IS NULL OR (description <> '' AND length(description) <= 500))
);

INSERT INTO threads_new (id, owner, title, description, agent_id, release, state, job, version, last_seq, created_at, updated_at, forked_from, forked_at, fork_kind, visibility, share_nonce, shared_at, pinned_at, archived_at, rail_parent, rail_rank, child_of, child_session, usage_through, search_through, search_fold, pick, temporary)
SELECT id, owner, title, description, agent_id, release, state, job, version, last_seq, created_at, updated_at, forked_from, forked_at, fork_kind, visibility, share_nonce, shared_at, pinned_at, archived_at, rail_parent, rail_rank, child_of, child_session, usage_through, search_through, search_fold, pick, temporary FROM threads;

DROP TABLE threads;
ALTER TABLE threads_new RENAME TO threads;

CREATE INDEX threads_owner_id ON threads (owner, id DESC);
CREATE INDEX threads_forked_from ON threads (forked_from) WHERE forked_from IS NOT NULL;
CREATE UNIQUE INDEX threads_share_nonce ON threads (share_nonce) WHERE share_nonce IS NOT NULL;
CREATE INDEX threads_rail ON threads (owner, rail_rank) WHERE rail_parent IS NULL;
CREATE INDEX threads_rail_parent ON threads (rail_parent) WHERE rail_parent IS NOT NULL;
CREATE UNIQUE INDEX threads_child ON threads (child_of, child_session) WHERE child_of IS NOT NULL;
CREATE INDEX threads_child_of ON threads (child_of) WHERE child_of IS NOT NULL;
CREATE INDEX threads_temporary_idle ON threads (updated_at, id)
    WHERE temporary = 1 AND child_of IS NULL;
