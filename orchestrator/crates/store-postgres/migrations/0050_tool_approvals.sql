-- A tool call waits for the person's yes, and the person answers it (`approvals/v1`, ADR 0135): two
-- more event kinds, no row of their own.
--
--   tool_approval_asked     the thread's log: the call held, what it asks and its arguments
--   tool_approval_answered  the thread's log: the decision on the call, and who gave it (the person,
--                           or the permission mode that answered for them)
--
-- No table and no column change; the only change to the schema is the check on `events.kind`, rebuilt
-- as 0049 did: NOT VALID first so it takes no long lock, then VALIDATE. The kinds ship before any
-- producer does, so that a reader that is rolled out first never meets a kind it cannot store.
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
    'tool_approval_asked', 'tool_approval_answered')) NOT VALID;
ALTER TABLE events VALIDATE CONSTRAINT events_kind_check;
