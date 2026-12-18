# The orchestrator's configuration file: The internal listener (the run routes) (14 of 19)

[All parts](../the-internal-listener-the-run-routes.md)

**What is safe through a pooler:** every other lock the orchestrator takes is transaction-scoped (`pg_advisory_xact_lock`, in the thread store, the people's server definitions, the secret store and adam-rs's journal), and every setting is `SET LOCAL lock_timeout`, `set_config(.., true)` or `SET TRANSACTION`, so none outlives its transaction. The request pool's `database.statementTimeoutMs` is one of them: each transaction sets it with `SET LOCAL statement_timeout` (default 30 s), so a slow statement cannot hold a pooled connection past it. *Verified 2026-10-28* by reading every `advisory`, `SET` and `set_config` in `orchestrator/crates` and `orchestrator/bin`, and by running the whole of `orch-store-postgres`, `orch-secrets-pg` and the binary's Postgres tests through PgBouncer in transaction mode (`orchestrator.yml`, job `pooler`).

**What the pooler must be:**
