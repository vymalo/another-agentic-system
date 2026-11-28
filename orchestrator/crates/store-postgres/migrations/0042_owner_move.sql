-- The owner-key move (ANR-1524, ANR-1517): every relation with an `owner` column, from the e-mail
-- to the identity provider's `sub`, through `owner_sub_map` (migration `0041`).
--
-- **Operator-driven, never at boot**: the functions are called by `orchestrator owners migrate`
-- (and `--revert`), which runs the report first and refuses when an owner has no `sub`. A boot-time
-- migration cannot do it: the map is operator data that arrives after the schema, and the relations
-- include the secrets store's tables (`user_secrets`, `vault_names`, `vault_secrets`), which its own
-- migrator creates and may not exist on a deployment without secrets.
--
-- The relation list is read from `information_schema`, as `orch_owner_report()` does, so a table
-- that gains an `owner` column is moved without this function changing. A row whose owner is not in
-- the map is **left as it is** (the report named it; the operator decides). Both functions run in
-- the caller's transaction, so a failure moves nothing.

-- Moves every mapped owner to its `sub`; answers, per relation, how many rows it moved. Idempotent:
-- a second run finds no `owner = email` row and answers 0 everywhere.
CREATE OR REPLACE FUNCTION orch_owner_move()
RETURNS TABLE (relation text, moved bigint)
LANGUAGE plpgsql AS $$
DECLARE
    r record;
    n bigint;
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
            'UPDATE %I t SET owner = m.sub FROM owner_sub_map m WHERE t.owner = m.email',
            r.table_name);
        GET DIAGNOSTICS n = ROW_COUNT;
        relation := r.table_name;
        moved := n;
        RETURN NEXT;
    END LOOP;
END $$;

-- Moves every `sub` back to the e-mail the map holds for it. **Refused** when one `sub` has more than
-- one e-mail (two addresses of one person, which the forward move merged): a revert cannot say which
-- row was whose, and guessing would hand one person's rows to the other. Narrow the map first.
CREATE OR REPLACE FUNCTION orch_owner_revert()
RETURNS TABLE (relation text, moved bigint)
LANGUAGE plpgsql AS $$
DECLARE
    r record;
    n bigint;
    ambiguous text;
BEGIN
    SELECT string_agg(s.sub, ', ') INTO ambiguous
      FROM (SELECT sub FROM owner_sub_map GROUP BY sub HAVING count(*) > 1) s;
    IF ambiguous IS NOT NULL THEN
        RAISE EXCEPTION
            'owner_sub_map maps more than one e-mail to a sub (%), so a revert cannot say which row was whose: narrow the map first',
            ambiguous
            USING ERRCODE = 'OR002';
    END IF;
    FOR r IN
        SELECT c.table_name
          FROM information_schema.columns c
         WHERE c.table_schema = current_schema()
           AND c.column_name = 'owner'
           AND c.table_name <> 'owner_sub_map'
         ORDER BY c.table_name
    LOOP
        EXECUTE format(
            'UPDATE %I t SET owner = m.email FROM owner_sub_map m WHERE t.owner = m.sub',
            r.table_name);
        GET DIAGNOSTICS n = ROW_COUNT;
        relation := r.table_name;
        moved := n;
        RETURN NEXT;
    END LOOP;
END $$;
