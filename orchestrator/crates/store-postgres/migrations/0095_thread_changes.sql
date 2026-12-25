-- Which of a person's threads changed or went since they last asked (`ThreadStore::thread_changes`), so
-- that a client catches up with one small request and not with the whole list.
--
--   threads.changed_in     the transaction that last changed what the owner's list shows of the thread. 0
--                          for a row nothing changed since this migration.
--   thread_removals        one row per listed thread that was erased: whose it was, and the transaction. It
--                          goes after 91 days (the store removes old rows when it deletes threads) and when
--                          the account is erased. `owner` moves with the person (`orch_owner_move()`).
--
-- **Why a transaction id and not a time or a sequence.** Two commits can take a time or a number in one
-- order and become visible in the other, and a reader in between would step over the late one for good.
-- The store reads `pg_snapshot_xmin(pg_current_snapshot())`, below which every transaction is over, and
-- the next read starts there. A change may be told twice and is never missed. It takes no lock.
--
-- **Why triggers.** A replica of an older build that is still rolling out must leave the marks too, and
-- `ON DELETE SET NULL` changes rows that no statement of the store names. The rank alone
-- (`rail_rank`) is not in what a client is given, so a move is no change; nor are the columns of the
-- search index and the usage ledger.
--
-- No index on `changed_in`: it is written with every commit and read once per catch-up, which scans the
-- rows of one owner through `threads_owner_id`.
--
-- A column with a constant default and a new table: no row is rewritten.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE threads ADD COLUMN changed_in bigint NOT NULL DEFAULT 0;

CREATE TABLE thread_removals (
    thread_id  uuid PRIMARY KEY,
    owner      text NOT NULL,
    removed_in bigint NOT NULL,
    removed_at timestamptz NOT NULL
);
CREATE INDEX thread_removals_owner ON thread_removals (owner, removed_in, thread_id);
CREATE INDEX thread_removals_age ON thread_removals (removed_at);

CREATE FUNCTION orch_thread_changed() RETURNS trigger LANGUAGE plpgsql
SET search_path FROM CURRENT AS $$
BEGIN
    NEW.changed_in := pg_current_xact_id()::text::bigint;
    RETURN NEW;
END
$$;

CREATE FUNCTION orch_thread_removed() RETURNS trigger LANGUAGE plpgsql
SET search_path FROM CURRENT AS $$
BEGIN
    INSERT INTO thread_removals (thread_id, owner, removed_in, removed_at)
    VALUES (OLD.id, OLD.owner, pg_current_xact_id()::text::bigint, now())
    ON CONFLICT (thread_id) DO UPDATE
       SET owner = EXCLUDED.owner, removed_in = EXCLUDED.removed_in, removed_at = EXCLUDED.removed_at;
    RETURN NULL;
END
$$;

CREATE TRIGGER orch_thread_made BEFORE INSERT ON threads
    FOR EACH ROW EXECUTE FUNCTION orch_thread_changed();

CREATE TRIGGER orch_thread_changed BEFORE UPDATE ON threads
    FOR EACH ROW WHEN (
        (OLD.version, OLD.last_seq, OLD.pinned_at, OLD.archived_at, OLD.rail_parent, OLD.forked_from, OLD.owner)
        IS DISTINCT FROM
        (NEW.version, NEW.last_seq, NEW.pinned_at, NEW.archived_at, NEW.rail_parent, NEW.forked_from, NEW.owner))
    EXECUTE FUNCTION orch_thread_changed();

-- A temporary chat and a hook thread have no row in the list, so nobody is told that one went.
CREATE TRIGGER orch_thread_removed AFTER DELETE ON threads
    FOR EACH ROW WHEN (NOT OLD.temporary AND OLD.hook_origin IS NULL)
    EXECUTE FUNCTION orch_thread_removed();
