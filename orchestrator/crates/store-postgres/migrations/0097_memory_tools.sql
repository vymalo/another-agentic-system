-- The memory tools of a thread (ADR 0091, `docs/api/memory-v1.md`).
--
-- `user_memories.conversation` is the thread an agent saved the note in, so that the person can go back to it. It has
-- no foreign key: a note outlives the thread it was saved in, and deleting a thread never waits for a person's notes.
-- NULL is a note the person wrote, or one saved before this migration. No index: it is read with the note, never by.
--
-- Two more event kinds. `memory_switched`: the thread's memory switch changed. `memory_noted`: an agent saved or
-- forgot a note, with the note's id and never its words.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE user_memories ADD COLUMN conversation uuid;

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
    'handoff_proposed', 'handoff_decided', 'fan_in', 'team_capped', 'team_checkpoint', 'team_summary',
    'thread_imported', 'run_limited', 'comment_changed',
    'memory_switched', 'memory_noted')) NOT VALID;
ALTER TABLE events VALIDATE CONSTRAINT events_kind_check;
