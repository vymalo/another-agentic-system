-- The runs a safety check of the agent's host stopped (issue #295), kept for the operators. One table of its own,
-- beside the log: the log says to the person that the run was stopped, this says to an operator who it was, and it
-- outlives the thread. A fork does not inherit it, an export does not carry it.
--
-- safety_stops, one row per stop:
--   id            a function of the thread, the task and the check, so a replay writes no second row
--   owner         the person whose thread it was (`UserId`), as `threads.owner` is; named `owner`, so
--                 `orch_owner_move()` (migration 0042) moves it with the other tables of people
--   thread_id     the thread; no foreign key, so erasing the thread keeps the record until its own age
--   agent         the id of the agent whose run was stopped
--   check_name    which check: a word of a closed set the application reads (`cpu_guard`)
--   stopped_at    when the orchestrator heard of it
--   delete_after  `stopped_at` + 90 days: the age sweep deletes the row from this time on
--
-- It holds no word of the thread, no command and no figure.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE safety_stops (
    id           uuid        NOT NULL,
    owner        text        NOT NULL CHECK (owner <> '' AND char_length(owner) <= 254),
    thread_id    uuid        NOT NULL,
    agent        text        NOT NULL CHECK (agent <> ''),
    check_name   text        NOT NULL CHECK (check_name <> ''),
    stopped_at   timestamptz NOT NULL,
    delete_after timestamptz NOT NULL,
    CONSTRAINT safety_stops_pk PRIMARY KEY (id),
    CONSTRAINT safety_stops_age CHECK (delete_after > stopped_at)
);

CREATE INDEX safety_stops_newest_idx ON safety_stops (stopped_at DESC, id DESC);
CREATE INDEX safety_stops_due_idx ON safety_stops (delete_after, id);
CREATE INDEX safety_stops_owner_idx ON safety_stops (owner);
