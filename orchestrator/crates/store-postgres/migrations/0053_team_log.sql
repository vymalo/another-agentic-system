-- The log and the bindings of a team thread (ADR 0074, slice T1d of issue 377).
--
-- Two changes:
--
--   1. ten more event kinds, no row of their own: team_formed, team_member_added,
--      team_member_removed, turn_started, turn_finished, handoff_proposed, handoff_decided, fan_in,
--      team_capped and team_checkpoint. The only change to `events` is the check on `events.kind`,
--      rebuilt as 0050 did: NOT VALID first so it takes no long lock, then VALIDATE. The kinds ship
--      before any producer does, so that a reader that is rolled out first never meets a kind it
--      cannot store.
--   2. `team_member_bindings`: the A2A binding of each member of a team thread, one row per
--      (thread, member). It has the shape of `a2a_bindings` with the member's name in the key, and
--      its context is adopted once, as there (ADR 0055). Two members of a thread never share a
--      context: the partial unique index is what keeps it, under racing turns. A thread's erasure
--      erases its bindings (the foreign key).
--
-- Never edit an applied migration; add a new one.

ALTER TABLE events DROP CONSTRAINT events_kind_check;
ALTER TABLE events ADD CONSTRAINT events_kind_check CHECK (kind IN (
    'user_message', 'agent_message', 'agent_reasoning', 'agent_status', 'artifact', 'thread_state', 'error',
    'ui_surface', 'ui_action', 'ci_result', 'check_result', 'rework', 'job_started',
    'ui_catalog', 'agent_step', 'thread_titled', 'thread_forked', 'thread_described',
    'thread_suggested', 'tools_attached', 'tools_detached', 'ask_started', 'ask_finished',
    'thread_shared', 'thread_unshared', 'model_usage', 'model_usage_total',
    'child_session_opened', 'child_session_reported', 'child_session_closed',
    'child_session_start_asked', 'child_session_start_ended', 'child_session_close_asked',
    'child_session_state', 'trusted_request', 'questions_asked', 'questions_answered',
    'tool_approval_asked', 'tool_approval_answered',
    'team_formed', 'team_member_added', 'team_member_removed', 'turn_started', 'turn_finished',
    'handoff_proposed', 'handoff_decided', 'fan_in', 'team_capped', 'team_checkpoint')) NOT VALID;
ALTER TABLE events VALIDATE CONSTRAINT events_kind_check;

CREATE TABLE team_member_bindings (
    thread_id  uuid NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
    member     text NOT NULL CHECK (member <> ''),
    agent_id   text NOT NULL,
    context_id text CHECK (context_id <> ''),
    task_id    text,
    task_state text,
    revision   text,
    updated_at timestamptz NOT NULL,
    CONSTRAINT team_member_bindings_pk PRIMARY KEY (thread_id, member)
);
CREATE UNIQUE INDEX team_member_bindings_context
    ON team_member_bindings (thread_id, context_id) WHERE context_id IS NOT NULL;
