-- The log and the bindings of a team thread (ADR 0074, slice T1d of issue 377), the SQLite form of
-- Postgres migration 0053.
--
-- 1. Ten more event kinds, no row of their own: team_formed, team_member_added,
--    team_member_removed, turn_started, turn_finished, handoff_proposed, handoff_decided, fan_in,
--    team_capped and team_checkpoint. SQLite cannot alter a CHECK constraint, so `events` is rebuilt
--    as 0013 rebuilt it (create the new table, copy, drop, rename, recreate the index). The runner
--    turns the foreign keys off around a migration, so dropping `events` does not cascade the rows
--    of `message_terms` away. No row changes meaning: every column is copied as it was.
-- 2. `team_member_bindings`: the A2A binding of each member of a team thread, one row per
--    (thread, member), with a context adopted once and never shared by two members of a thread.
--    Times are microseconds since the epoch and a uuid is its canonical text, as `0001_init.sql`
--    says.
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
        'tool_approval_answered', 'team_formed', 'team_member_added', 'team_member_removed',
        'turn_started', 'turn_finished', 'handoff_proposed', 'handoff_decided', 'fan_in',
        'team_capped', 'team_checkpoint')),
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

CREATE TABLE team_member_bindings (
    thread_id  TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
    member     TEXT NOT NULL CHECK (member <> ''),
    agent_id   TEXT NOT NULL,
    context_id TEXT CHECK (context_id <> ''),
    task_id    TEXT,
    task_state TEXT,
    revision   TEXT,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (thread_id, member)
);
CREATE UNIQUE INDEX team_member_bindings_context
    ON team_member_bindings (thread_id, context_id) WHERE context_id IS NOT NULL;
