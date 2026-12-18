# Environment variables

| Variable | Meaning |
|---|---|
| `ORCH_TEST_DATABASE_URL` | enables the `::postgres` variants and `replicas`; without it they print a notice and pass without running. Each test gets its own schema |
| `ORCH_TEST_DIRECT_DATABASE_URL` | optional, **only** when `ORCH_TEST_DATABASE_URL` is a transaction-mode pooler's address; then the database itself. Each test gets a database of its own and the wakeup's listener takes the direct URL; `local_agent`'s Postgres variant is skipped. CI's job `pooler` runs the suite so |
| `ORCH_TEST_MOCK_AGENT_URL`, `_RELEASES_URL`, `_VERIFIER_URL`, `_USAGE_URL`, `_TIERED_URL`, `_SESSIONS_URL` (each `ORCH_TEST_MOCK_...`) | base URLs of the WireMock stand-ins (`docker compose up -d --wait mock-agent mock-agent-releases mock-verifier mock-usage mock-tiered mock-sessions`, ports 8081, 8082, 8083, 8088, 8089, 8102). They enable `wiremock_agent`; the verifier tests need the agent and verifier mocks, usage the fourth, the access-tier test the fifth and first, child sessions the last |
| `RUST_LOG` | what a `World` sends to the failing test's output (default `warn`) |
| `UPDATE_GOLDEN` | `1` makes `golden` rewrite `docs/api/examples/*.events.json`, `agui_run` `run-*.agui.json`, and `agui_connect` `connect-*.agui.json` and `capabilities-*.json`, instead of failing on a difference |
