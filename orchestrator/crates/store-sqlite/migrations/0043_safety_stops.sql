-- The runs a safety check stopped: the SQLite form of `store-postgres/migrations/0092_safety_stops.sql`, which has the
-- reasons for each column. Times are microseconds since the epoch, as in the other tables; the ids are text.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE safety_stops (
    id           TEXT    NOT NULL PRIMARY KEY,
    owner        TEXT    NOT NULL CHECK (owner <> '' AND length(owner) <= 254),
    thread_id    TEXT    NOT NULL,
    agent        TEXT    NOT NULL CHECK (agent <> ''),
    check_name   TEXT    NOT NULL CHECK (check_name <> ''),
    stopped_at   INTEGER NOT NULL,
    delete_after INTEGER NOT NULL CHECK (delete_after > stopped_at)
);

CREATE INDEX safety_stops_newest_idx ON safety_stops (stopped_at DESC, id DESC);
CREATE INDEX safety_stops_due_idx ON safety_stops (delete_after, id);
CREATE INDEX safety_stops_owner_idx ON safety_stops (owner);
