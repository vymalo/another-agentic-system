-- The map from a person's e-mail (the owner key before ANR-1517) to the identity provider's `sub`
-- (ANR-Q181, 2026-11-28: "Migrate to sub"). The operator loads it from the identity provider's
-- export (`sub` <-> e-mail); **no row is guessed**, and the owner-key migration (ANR-1524) reads
-- only this table.
--
-- It is empty on creation and stays beside the log: it is operator data, not a person's, and
-- nothing reads it at request time. `sub` is not unique: one person may have two addresses, and
-- the migration then moves both rows to one owner (the point of the move). Load `sub` as the
-- orchestrator reads the claim: trimmed and lower-cased (the JWT adapter's normalization), so the
-- owner the migration writes is the one a request names.
CREATE TABLE owner_sub_map (
    email text PRIMARY KEY CHECK (email <> ''),
    sub   text NOT NULL CHECK (sub <> '')
);

-- The dry run of ANR-1523: every relation of this schema with an `owner` column, and how many of
-- its rows the map holds. Read-only, and it names no owner; `total - mapped` is what the migration
-- cannot move. The list is read from `information_schema`, so a table that gains an `owner` column
-- appears here without this function changing (the test in `tests/owner_map.rs` checks it).
CREATE OR REPLACE FUNCTION orch_owner_report()
RETURNS TABLE (relation text, total bigint, mapped bigint, unmapped bigint)
LANGUAGE plpgsql STABLE AS $$
DECLARE
    r record;
    t bigint;
    m bigint;
BEGIN
    FOR r IN
        SELECT c.table_name
          FROM information_schema.columns c
         WHERE c.table_schema = current_schema()
           AND c.column_name = 'owner'
           AND c.table_name <> 'owner_sub_map'
         ORDER BY c.table_name
    LOOP
        EXECUTE format(
            'SELECT count(*), count(*) FILTER (WHERE owner IN (SELECT email FROM owner_sub_map)) FROM %I',
            r.table_name) INTO t, m;
        relation := r.table_name;
        total := t;
        mapped := m;
        unmapped := t - m;
        RETURN NEXT;
    END LOOP;
END $$;

-- The owners the map does not hold, with how many rows each relation names them in: what the
-- operator must decide (keep, erase, a support procedure) before the migration. Read-only, and the
-- address is the key, never a secret.
CREATE OR REPLACE FUNCTION orch_owner_unmapped()
RETURNS TABLE (owner text, relation text, rows bigint)
LANGUAGE plpgsql STABLE AS $$
DECLARE
    r record;
BEGIN
    FOR r IN
        SELECT c.table_name
          FROM information_schema.columns c
         WHERE c.table_schema = current_schema()
           AND c.column_name = 'owner'
           AND c.table_name <> 'owner_sub_map'
         ORDER BY c.table_name
    LOOP
        RETURN QUERY EXECUTE format(
            'SELECT owner, %L::text, count(*) FROM %I
              WHERE owner IS NOT NULL
                AND owner NOT IN (SELECT email FROM owner_sub_map)
              GROUP BY owner ORDER BY owner',
            r.table_name, r.table_name);
    END LOOP;
END $$;
