-- The summary of a range of a thread, kept for a team's members (ADR 0074 amendment, `read_thread` with
-- `include: "summary"`).
--
-- One more event kind, no row of its own: `team_summary`. The only change is the check on `events.kind`,
-- rebuilt as 0053 did: NOT VALID first so it takes no long lock, then VALIDATE. The kind ships with its
-- producer; no event of it exists before this migration.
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
    'handoff_proposed', 'handoff_decided', 'fan_in', 'team_capped', 'team_checkpoint', 'team_summary')) NOT VALID;
ALTER TABLE events VALIDATE CONSTRAINT events_kind_check;
