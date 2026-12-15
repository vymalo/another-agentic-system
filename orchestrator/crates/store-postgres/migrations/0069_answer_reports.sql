-- Reports on an answer (the owner's decisions of 2026-12-14): a person flags a bad answer, and the report
-- carries the question and the answer text, a reason, an optional note and the ids that name the answer.
-- One table of its own, beside the log: no event records a report, a fork does not inherit it, an export
-- does not carry it.
--
-- answer_reports, one row per report:
--   id            the report's id (not secret)
--   owner         the person who made it (`UserId`), as `threads.owner` is; named `owner`, so
--                 `orch_owner_move()` (migration 0042) moves it with the other tables of people
--   home          where the thread lives: `cloud` (an orchestrator thread) or `device` (a thread on the
--                 person's own computer, which sends its report up and carries no thread id)
--   thread_id     the thread, for a cloud report only; no foreign key, so erasing the thread keeps the report
--                 until its own age
--   seq           the position of the answer in the thread's log, when the client knows it
--   run_id        the run that wrote it, when known
--   model         the model that wrote it, when known
--   billing_id    the gateway's id of the model call, when known
--   kind          the reason chip: `wrong`, `harmful`, `unhelpful` or `other`
--   note          the person's note, at most 500 characters
--   question_text, answer_text   always present; at most 64 KiB each
--   created_at    when the report was made
--   delete_after  `created_at` + 90 days: the age sweep deletes the row from this time on
--
-- Nothing else reads the text: the support role through the staff console, each read audited, and no other
-- use (no training, no analytics content).
--
-- Never edit an applied migration; add a new one.

CREATE TABLE answer_reports (
    id            uuid        NOT NULL,
    owner         text        NOT NULL CHECK (owner <> '' AND char_length(owner) <= 254),
    home          text        NOT NULL CHECK (home IN ('cloud', 'device')),
    thread_id     uuid,
    seq           bigint      CHECK (seq >= 0),
    run_id        text        CHECK (char_length(run_id) BETWEEN 1 AND 200),
    model         text        CHECK (char_length(model) BETWEEN 1 AND 200),
    billing_id    text        CHECK (char_length(billing_id) BETWEEN 1 AND 200),
    kind          text        NOT NULL CHECK (kind IN ('wrong', 'harmful', 'unhelpful', 'other')),
    note          text        CHECK (char_length(note) BETWEEN 1 AND 500),
    question_text text        NOT NULL CHECK (octet_length(question_text) BETWEEN 1 AND 65536),
    answer_text   text        NOT NULL CHECK (octet_length(answer_text) BETWEEN 1 AND 65536),
    created_at    timestamptz NOT NULL,
    delete_after  timestamptz NOT NULL,
    CONSTRAINT answer_reports_pk PRIMARY KEY (id),
    CONSTRAINT answer_reports_age CHECK (delete_after > created_at),
    -- a device report names no thread; a cloud report names one
    CONSTRAINT answer_reports_home_thread CHECK ((home = 'cloud') = (thread_id IS NOT NULL))
);

-- the sweep reads the oldest due rows first
CREATE INDEX answer_reports_due_idx ON answer_reports (delete_after, id);
CREATE INDEX answer_reports_owner_idx ON answer_reports (owner, created_at DESC);
