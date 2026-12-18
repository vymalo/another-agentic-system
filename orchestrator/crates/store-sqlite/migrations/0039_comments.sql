-- Comments and pins on a thread, the SQLite form of Postgres migration 0085, which has the reasons for each
-- column. Times are microseconds since the epoch; ids are text; a boolean is 0 or 1. The rows belong to the
-- thread (`ON DELETE CASCADE`).
--
-- One more event kind, `comment_changed`: SQLite cannot alter a CHECK constraint, so `events` is rebuilt as 0034
-- rebuilt it (create the new table, copy, drop, rename, recreate the index). The runner turns the foreign keys
-- off around a migration, so dropping `events` does not cascade the rows of `message_terms` away.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE comments (
    seq            INTEGER PRIMARY KEY AUTOINCREMENT,
    id             TEXT    NOT NULL UNIQUE,
    thread_id      TEXT    NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
    parent_id      TEXT    REFERENCES comments (id) ON DELETE CASCADE,
    anchor_message TEXT    NOT NULL CHECK (length(anchor_message) BETWEEN 1 AND 200),
    anchor_start   INTEGER CHECK (anchor_start >= 0),
    anchor_end     INTEGER CHECK (anchor_end >= 0),
    anchor_file    TEXT    CHECK (length(anchor_file) = 64),
    anchor_place   TEXT    CHECK (length(CAST(anchor_place AS BLOB)) <= 2048),
    owner          TEXT    CHECK (owner <> '' AND length(owner) <= 254),
    agent          TEXT    CHECK (agent <> '' AND length(agent) <= 200),
    body           TEXT    NOT NULL CHECK (length(CAST(body AS BLOB)) BETWEEN 1 AND 16384),
    created_at     INTEGER NOT NULL,
    resolved       INTEGER NOT NULL DEFAULT 0 CHECK (resolved IN (0, 1)),
    resolved_at    INTEGER,
    CHECK ((owner IS NULL) <> (agent IS NULL)),
    CHECK ((anchor_start IS NULL) = (anchor_end IS NULL) AND (anchor_start IS NULL OR anchor_start <= anchor_end)),
    CHECK (anchor_place IS NULL OR anchor_file IS NOT NULL),
    CHECK ((resolved_at IS NOT NULL) = (resolved = 1))
);

CREATE INDEX comments_thread_idx ON comments (thread_id, seq);
CREATE INDEX comments_parent_idx ON comments (parent_id) WHERE parent_id IS NOT NULL;

CREATE TABLE pins (
    seq       INTEGER PRIMARY KEY AUTOINCREMENT,
    thread_id TEXT    NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
    kind      TEXT    NOT NULL CHECK (kind IN ('message', 'comment')),
    target    TEXT    NOT NULL CHECK (length(target) BETWEEN 1 AND 200),
    pinned_at INTEGER NOT NULL,
    UNIQUE (thread_id, kind, target)
);

CREATE TABLE events_new (
    thread_id       TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
    seq             INTEGER NOT NULL CHECK (seq >= 1),
    at              INTEGER NOT NULL,
    kind            TEXT NOT NULL CHECK (kind IN (
        'user_message', 'agent_message', 'agent_reasoning', 'agent_status', 'artifact',
        'thread_state', 'error', 'ui_surface', 'ui_action', 'ci_result', 'check_result', 'rework',
        'job_started', 'ui_catalog', 'agent_step', 'thread_titled', 'thread_forked',
        'thread_described', 'thread_suggested', 'tools_attached', 'tools_detached',
        'ask_started', 'ask_finished', 'thread_shared', 'thread_unshared', 'model_usage',
        'model_usage_total', 'child_session_opened', 'child_session_reported',
        'child_session_closed', 'child_session_start_asked', 'child_session_start_ended',
        'child_session_close_asked', 'child_session_state', 'trusted_request',
        'questions_asked', 'questions_answered', 'tool_approval_asked',
        'tool_approval_answered', 'team_formed', 'team_member_added', 'team_member_removed',
        'turn_started', 'turn_finished', 'handoff_proposed', 'handoff_decided', 'fan_in',
        'team_capped', 'team_checkpoint', 'team_summary', 'thread_imported', 'run_limited',
        'comment_changed')),
    actor           TEXT NOT NULL,
    data            TEXT NOT NULL,
    idempotency_key TEXT,
    PRIMARY KEY (thread_id, seq)
);
INSERT INTO events_new (thread_id, seq, at, kind, actor, data, idempotency_key)
    SELECT thread_id, seq, at, kind, actor, data, idempotency_key FROM events;
DROP TABLE events;
ALTER TABLE events_new RENAME TO events;
CREATE UNIQUE INDEX events_idempotency ON events (thread_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;
