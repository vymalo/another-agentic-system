-- Which of a person's threads changed or went since they last asked (`ThreadStore::thread_changes`):
-- `0095_thread_changes.sql` of the Postgres store, whose text says what counts as a change.
--
--   thread_change_clock    one row: a number that every change takes the next of, and a random name for
--                          this file's count, so that a cursor of another file is not read here. One
--                          process writes the file, one transaction at a time, so the numbers become
--                          visible in the order they were taken.
--   threads.changed_in     the number of the thread's last change. 0 for none since this migration.
--   thread_removals        the listed threads that were erased.
--
-- A migration that rebuilds `threads` drops these triggers with it, and must make them again.

CREATE TABLE thread_change_clock (
    one  INTEGER PRIMARY KEY CHECK (one = 1),
    log  TEXT NOT NULL,
    tick INTEGER NOT NULL
) STRICT;
INSERT INTO thread_change_clock (one, log, tick) VALUES (1, lower(hex(randomblob(8))), 0);

ALTER TABLE threads ADD COLUMN changed_in INTEGER NOT NULL DEFAULT 0;

CREATE TABLE thread_removals (
    thread_id  TEXT PRIMARY KEY,
    owner      TEXT NOT NULL,
    removed_in INTEGER NOT NULL,
    removed_at TEXT NOT NULL
) STRICT;
CREATE INDEX thread_removals_owner ON thread_removals (owner, removed_in, thread_id);

CREATE TRIGGER thread_made AFTER INSERT ON threads
BEGIN
    UPDATE thread_change_clock SET tick = tick + 1;
    UPDATE threads SET changed_in = (SELECT tick FROM thread_change_clock) WHERE id = NEW.id;
END;

CREATE TRIGGER thread_changed
AFTER UPDATE OF version, last_seq, pinned_at, archived_at, rail_parent, forked_from, owner ON threads
WHEN OLD.version IS NOT NEW.version OR OLD.last_seq IS NOT NEW.last_seq
  OR OLD.pinned_at IS NOT NEW.pinned_at OR OLD.archived_at IS NOT NEW.archived_at
  OR OLD.rail_parent IS NOT NEW.rail_parent OR OLD.forked_from IS NOT NEW.forked_from
  OR OLD.owner IS NOT NEW.owner
BEGIN
    UPDATE thread_change_clock SET tick = tick + 1;
    UPDATE threads SET changed_in = (SELECT tick FROM thread_change_clock) WHERE id = NEW.id;
END;

CREATE TRIGGER thread_removed AFTER DELETE ON threads
WHEN OLD.temporary = 0 AND OLD.hook_origin IS NULL
BEGIN
    UPDATE thread_change_clock SET tick = tick + 1;
    INSERT INTO thread_removals (thread_id, owner, removed_in, removed_at)
    VALUES (OLD.id, OLD.owner, (SELECT tick FROM thread_change_clock), strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
    ON CONFLICT (thread_id) DO UPDATE
       SET owner = excluded.owner, removed_in = excluded.removed_in, removed_at = excluded.removed_at;
END;
