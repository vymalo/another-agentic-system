-- The owner-key functions of `0041` and `0042` (ANR-1524) are PL/pgSQL, so each carries `SET
-- search_path FROM CURRENT` (ADR 0107 decision 1): it resolves `owner_sub_map` and the relations it
-- walks through the search path of the migration, never the caller's. An applied migration is not
-- edited, so the pin is a migration of its own.
ALTER FUNCTION orch_owner_report() SET search_path FROM CURRENT;
ALTER FUNCTION orch_owner_unmapped() SET search_path FROM CURRENT;
ALTER FUNCTION orch_owner_move() SET search_path FROM CURRENT;
ALTER FUNCTION orch_owner_revert() SET search_path FROM CURRENT;
