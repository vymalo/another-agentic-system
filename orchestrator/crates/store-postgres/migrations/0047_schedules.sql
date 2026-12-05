-- A person's schedules (issue #414): "at these times, send this prompt to this agent, in one thread of
-- mine". One table of its own, beside the log, as the prompt library (migration 0026) and the team
-- presets (migration 0032): the definition is the person's, no event of the log records it, and
-- deleting a thread erases nothing of it. The firings ARE in the log: each is a `user_message` of the
-- schedule's thread whose origin says it came from a schedule.
--
-- Invariant 3 is amended for it: schedules are durable state beside the log, the person's own, read
-- and changed only through the API. The thread of a schedule is made at its first firing, so `thread`
-- is NULL until then and has no foreign key (a deleted thread leaves the schedule, which makes a new
-- one at its next firing only if the person asks; see `docs/api/schedules-v1.md`).
--
--   id          `s-` and 12 lowercase letters or digits (`ScheduleId`), the primary key, COLLATE "C" so
--               that a listing ordered by id is ordered bytewise, as the in-memory store's is
--   owner       the person (`UserId`); not empty, for the reason of migration 0021
--   source      who owns the clock: `orchestrator` (the only value today)
--   agent       the agent the prompt is sent to
--   prompt      what is sent as the person's message, not empty
--   kind        `cron` (with `cron_expr` and `zone`) or `at` (with `at_instant`)
--   next_due    what the schedule is armed for; NULL once spent. The dispatcher reads what is due by
--               this column, and moves it with one compare-and-swap UPDATE, so one worker fires
--   last_fired  when it last fired
--   thread      the thread of its firings, once there is one
--   roles       the roles the person's credential carried when they made it: a firing has no
--               credential, and is allowed what these roles are allowed under the policy of the day
--
-- Never edit an applied migration; add a new one.

CREATE TABLE schedules (
    id          text        COLLATE "C" NOT NULL,
    owner       text        NOT NULL,
    source      text        NOT NULL,
    agent       text        NOT NULL,
    prompt      text        NOT NULL,
    kind        text        NOT NULL,
    cron_expr   text,
    zone        text,
    at_instant  timestamptz,
    created_at  timestamptz NOT NULL,
    next_due    timestamptz,
    last_fired  timestamptz,
    thread      uuid,
    roles       text[]      NOT NULL DEFAULT '{}',
    CONSTRAINT schedules_pk PRIMARY KEY (id),
    CONSTRAINT schedules_id_shape CHECK (id ~ '^s-[a-z0-9]{12}$'),
    CONSTRAINT schedules_owner_not_empty CHECK (owner <> ''),
    CONSTRAINT schedules_source CHECK (source IN ('orchestrator')),
    CONSTRAINT schedules_prompt_not_empty CHECK (btrim(prompt) <> ''),
    CONSTRAINT schedules_kind CHECK (
        (kind = 'cron' AND cron_expr IS NOT NULL AND zone IS NOT NULL AND at_instant IS NULL)
        OR (kind = 'at' AND at_instant IS NOT NULL AND cron_expr IS NULL AND zone IS NULL)
    )
);

CREATE INDEX schedules_owner_id ON schedules (owner, id);
CREATE INDEX schedules_due ON schedules (next_due) WHERE next_due IS NOT NULL;
