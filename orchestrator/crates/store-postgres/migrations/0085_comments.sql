-- Comments and pins on a thread (`orchestrator/schema/chat/comments.cstack`): a person's note on one message of
-- a thread, or on one place of a file it holds, a reply from the person or an agent the thread runs, and a pin
-- that marks a message or a comment. The rows belong to the thread: erasing it erases them.
--
-- comments, one row per comment:
--   seq           the order of writing, `GENERATED ALWAYS AS IDENTITY`: it only grows and is never given again,
--                 so it is the cursor of a listing
--   id            the comment's id (not secret)
--   thread_id     the thread, `ON DELETE CASCADE`
--   parent_id     the root comment of the thread of comments, for a reply; null for a root. The store keeps it
--                 two levels deep (a reply names a root), and deleting a root deletes its replies
--   anchor_*      where it sits: the message (an id of the thread's stream), a span of it, and optionally a file
--                 (sha-256) and a place in it (a small JSON object the orchestrator does not read)
--   owner         the person who wrote it (`UserId`), named `owner` so `orch_owner_move()` (migration 0042)
--                 moves it with the other tables of people; null for an agent's comment
--   agent         the agent's name (a team member, or the thread's agent), null for a person's comment
--   body          the text, at most 16 KiB. Deleted with its row: the log keeps only ids
--   resolved      whether the thread of comments is resolved: every row of it says the same
--
-- pins, one row per pin:
--   seq           the order of pinning (a pin strip draws in it)
--   kind, target  `message` and a message id, or `comment` and a comment's id as text. At most 20 a thread,
--                 checked by the store in the transaction of the write, under the thread's row lock
--
-- One more event kind, no row of its own: `comment_changed`, which says a comment changed (ids and counts, never
-- the text). The check on `events.kind` is rebuilt as 0072 rebuilt it: NOT VALID first so it takes no long lock,
-- then VALIDATE.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE comments (
    seq          bigint      GENERATED ALWAYS AS IDENTITY,
    id           uuid        NOT NULL,
    thread_id    uuid        NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
    parent_id    uuid,
    anchor_message text      NOT NULL CHECK (char_length(anchor_message) BETWEEN 1 AND 200),
    anchor_start integer     CHECK (anchor_start >= 0),
    anchor_end   integer     CHECK (anchor_end >= 0),
    anchor_file  text        CHECK (anchor_file ~ '^[0-9a-f]{64}$'),
    anchor_place text        CHECK (octet_length(anchor_place) <= 2048),
    owner        text        CHECK (owner <> '' AND char_length(owner) <= 254),
    agent        text        CHECK (agent <> '' AND char_length(agent) <= 200),
    body         text        NOT NULL CHECK (octet_length(body) BETWEEN 1 AND 16384),
    created_at   timestamptz NOT NULL,
    resolved     boolean     NOT NULL DEFAULT false,
    resolved_at  timestamptz,
    CONSTRAINT comments_pk PRIMARY KEY (seq),
    CONSTRAINT comments_id_unique UNIQUE (id),
    CONSTRAINT comments_parent_fk FOREIGN KEY (parent_id) REFERENCES comments (id) ON DELETE CASCADE,
    CONSTRAINT comments_one_author CHECK ((owner IS NULL) <> (agent IS NULL)),
    CONSTRAINT comments_span CHECK ((anchor_start IS NULL) = (anchor_end IS NULL)
        AND (anchor_start IS NULL OR anchor_start <= anchor_end)),
    CONSTRAINT comments_place_needs_file CHECK (anchor_place IS NULL OR anchor_file IS NOT NULL),
    CONSTRAINT comments_resolved_at CHECK ((resolved_at IS NOT NULL) = resolved)
);

CREATE INDEX comments_thread_idx ON comments (thread_id, seq);
CREATE INDEX comments_parent_idx ON comments (parent_id) WHERE parent_id IS NOT NULL;

CREATE TABLE pins (
    seq       bigint      GENERATED ALWAYS AS IDENTITY,
    thread_id uuid        NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
    kind      text        NOT NULL CHECK (kind IN ('message', 'comment')),
    target    text        NOT NULL CHECK (char_length(target) BETWEEN 1 AND 200),
    pinned_at timestamptz NOT NULL,
    CONSTRAINT pins_pk PRIMARY KEY (seq),
    CONSTRAINT pins_once UNIQUE (thread_id, kind, target)
);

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
    'thread_imported', 'run_limited', 'comment_changed')) NOT VALID;
ALTER TABLE events VALIDATE CONSTRAINT events_kind_check;
