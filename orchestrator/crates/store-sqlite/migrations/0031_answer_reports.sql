-- Reports on an answer: the SQLite form of `store-postgres/migrations/0069_answer_reports.sql`, which has
-- the reasons for each column. Times are microseconds since the epoch, as in the other tables; the ids are
-- text.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE answer_reports (
    id            TEXT    NOT NULL PRIMARY KEY,
    owner         TEXT    NOT NULL CHECK (owner <> '' AND length(owner) <= 254),
    home          TEXT    NOT NULL CHECK (home IN ('cloud', 'device')),
    thread_id     TEXT,
    seq           INTEGER CHECK (seq >= 0),
    run_id        TEXT    CHECK (length(run_id) BETWEEN 1 AND 200),
    model         TEXT    CHECK (length(model) BETWEEN 1 AND 200),
    billing_id    TEXT    CHECK (length(billing_id) BETWEEN 1 AND 200),
    kind          TEXT    NOT NULL CHECK (kind IN ('wrong', 'harmful', 'unhelpful', 'other')),
    note          TEXT    CHECK (length(note) BETWEEN 1 AND 500),
    question_text TEXT    NOT NULL CHECK (length(CAST(question_text AS BLOB)) BETWEEN 1 AND 65536),
    answer_text   TEXT    NOT NULL CHECK (length(CAST(answer_text AS BLOB)) BETWEEN 1 AND 65536),
    created_at    INTEGER NOT NULL,
    delete_after  INTEGER NOT NULL CHECK (delete_after > created_at),
    CHECK ((home = 'cloud') = (thread_id IS NOT NULL))
);

CREATE INDEX answer_reports_due_idx ON answer_reports (delete_after, id);
CREATE INDEX answer_reports_owner_idx ON answer_reports (owner, created_at DESC);
