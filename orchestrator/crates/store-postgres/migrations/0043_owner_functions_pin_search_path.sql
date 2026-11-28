-- The owner-key migration's four functions (0041, 0042) were written without
-- `SET search_path FROM CURRENT`, which ADR 0107 decision 1 requires of every PL/pgSQL function: a
-- function that resolves its tables through the caller's search path works in a test whose every
-- connection sets the path and fails in a deployment whose roles do not. The bodies are untouched;
-- only the pinned path is added, so a migration already applied keeps its meaning.
ALTER FUNCTION orch_owner_report() SET search_path FROM CURRENT;
ALTER FUNCTION orch_owner_unmapped() SET search_path FROM CURRENT;
ALTER FUNCTION orch_owner_move() SET search_path FROM CURRENT;
ALTER FUNCTION orch_owner_revert() SET search_path FROM CURRENT;
