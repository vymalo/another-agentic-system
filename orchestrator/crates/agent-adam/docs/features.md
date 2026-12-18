# Features and environment

| Feature | Default | Effect |
|---|---|---|
| `server` | no | `LocalAgents`, `LocalAgentClient`, `LocalKind`, `LocalOptions`, `PoolTuning`, `LocalAgentsError`, `TABLE_PREFIX`: adam-rs's runtime, Postgres store and notifier, `orch-a2a-mapping`, `orch-pg-connect`. The binary's `agent-local` enables it |
| `embedded` | no | `EngineAgentClient`, `host_tools` and their traits, `adam_engine` and `adam_store_sqlite` re-exported (one `libsqlite3-sys`). No Postgres or HTTP server: `cargo xtask check embedded-deps orch-agent-adam embedded` fails CI on either |
| `mcp` | no | `embedded` plus `adam-engine/mcp`: the engine's MCP client (`EngineBuilder::mcp_policy`); with the host's `allow_stdio` it spawns local processes. Off for a phone build |
| `testkit` | no | Implies `server`. A scripted adam agent (words `echo`, `ask`, `gate`, `slow`, `fail`), the conformance `AgentFixture`, and killable processes sharing one journal. Enable as a dev-dependency. Also `LocalAgents::task_backend(kind)` |

Testkit: `LocalFixture`, `LocalWorld`, `LocalInstance`, `scripted_endpoint`, `SCRIPTED`. A `LocalWorld` journal is in memory, a private schema, or a URL (`postgres_over(url)`; behind a pooler `postgres_direct_over(url, direct_url)`).

## Environment

The crate reads none (it sets `NOTIFY_LOCAL_ONLY` for adam-rs's `PgNotify`). The binary maps `AGENT_LOCAL_CONCURRENCY` and `OUTBOX_LEASE_SECS` onto `LocalOptions`. Postgres tests use `ORCH_TEST_DATABASE_URL` and skip without it; `ORCH_TEST_DIRECT_DATABASE_URL` adds a pooler.
