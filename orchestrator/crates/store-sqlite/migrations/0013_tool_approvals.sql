-- The tool approvals of `approvals/v1` (ADR 0135), the SQLite form of Postgres migration 0050: two
-- more event kinds, `tool_approval_asked` (the call an agent holds, with what it asks) and
-- `tool_approval_answered` (the decision on it, and who gave it).
--
-- Without them an embedded orchestrator cannot log an approval: the commit of a paused run fails on
-- the CHECK, and the thread stays `working`. SQLite cannot alter a CHECK constraint, so `events` is
-- rebuilt as 0012 rebuilt it (create the new table, copy, drop, rename, recreate the index). The
-- runner turns the foreign keys off around a migration, so dropping `events` does not cascade the
-- rows of `message_terms` away. `outbox` keeps its kinds: an approval adds none.
--
-- No row changes meaning: every column is copied as it was.
--
-- Never edit an applied migration; add a new one.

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
        'tool_approval_answered')),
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
