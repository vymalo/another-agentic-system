-- One more event kind for the chats of a shared project (ADR 0139): `message_waited`, which says what became of a
-- message that waited for its turn there (it started, it expired, its writer left). The words are in the
-- `user_message` it names; the chat's people and what waits are in the thread's job.
--
-- projects.closing   the project is being deleted: nobody is let into its chats, and only the delete goes on
-- threads_projects_idx   finds the threads that belong to a project and to no person, for the pass that ends what
--                        waited too long there
--
-- The check on `events.kind` is rebuilt as 0085 rebuilt it: NOT VALID first so it takes no long lock, then VALIDATE.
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
    'handoff_proposed', 'handoff_decided', 'fan_in', 'team_capped', 'team_checkpoint', 'team_summary',
    'thread_imported', 'run_limited', 'comment_changed',
    'memory_switched', 'memory_noted', 'message_waited')) NOT VALID;
ALTER TABLE events VALIDATE CONSTRAINT events_kind_check;

ALTER TABLE projects ADD COLUMN closing boolean NOT NULL DEFAULT false;

CREATE INDEX threads_projects_idx ON threads (id) WHERE owner LIKE 'project:%';
