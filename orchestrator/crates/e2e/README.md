# orch-e2e

End-to-end tests only: the AG-UI routes, the resource API, the dispatcher and the A2A adapter
against an in-process fake A2A agent over real HTTP, on the in-memory store
and on Postgres. The library is empty; everything is under `tests/`.

## Where it sits

The integration layer above all the other crates
([`orch-api`](../api/README.md), [`orch-app`](../app/README.md),
[`orch-agent-a2a`](../agent-a2a/README.md),
[`orch-agent-adam`](../agent-adam/README.md),
[`orch-store-postgres`](../store-postgres/README.md),
[`orch-testsupport`](../testsupport/README.md)); all of them are
dev-dependencies. It defines no port and no API (`publish = false`).

## API at a glance

None: there is no public API. `tests/common/mod.rs` is the shared harness. It holds `World` and `Node`.

`World` takes a `Setup`:

- `Setup.gate` is the verification gate the instances start threads under.
- `Setup.reviewer` is the script of an optional third agent, `reviewer`, that plays the verifier. `verified_by_reviewer(script)` is the world of the verifier goldens.
- `Setup.extra` adds fake agents by id, which a person may mention and an agent may ask. Read one with `World::agent(id)`.
- `Setup.asks` is the `AskLimits` the instances check an ask against. Without it, the owner's defaults apply.
- `Setup.titles` and `Setup.descriptions` give the instances the title and the description task (`AppConfig.tasks`). The endpoint is `default`, which `World.model` answers. `World.model` is a `ScriptedModel` that holds only that endpoint, so a test scripts the titles and the descriptions. Without them, the stack asks no model, a thread keeps the first words, and it has no description.

A test that kills an instance calls `TestInstance::crash`, then `World::lapse_leases(owner)`. That lapses the dead owner's claims by hand, so another instance takes them over at once. A lease is 60 s, so a scenario's log is the one of an undisturbed run, whatever the machine does.

`Node` is an application instance without HTTP or a dispatcher. It can run an `InboxWorker` and play a surface or the agent.

Each scenario runs as two tests, `<name>::memory` and `<name>::postgres`. A test creates and continues threads over the AG-UI run route (`Chat::create_thread`, `Chat::follow_up`), like a consumer does. The log as the core wrote it has no HTTP route, so `Chat::events` reads it in-process (a client from `TestInstance::chat`).

## Features and environment

No Cargo features.

| Variable | Meaning |
|---|---|
| `ORCH_TEST_DATABASE_URL` | enables the `::postgres` variants and `replicas`; without it they print a notice and pass without running. Each test gets its own schema |
| `ORCH_TEST_DIRECT_DATABASE_URL` | optional; **only** when `ORCH_TEST_DATABASE_URL` is a transaction-mode pooler's address of the database, and then the database itself. Each test gets a database of its own and the wakeup's listener takes the direct URL; `local_agent`'s Postgres variant is skipped (its journal is shared by a schema). CI's job `pooler` runs the suite so |
| `ORCH_TEST_MOCK_AGENT_URL`, `ORCH_TEST_MOCK_AGENT_RELEASES_URL`, `ORCH_TEST_MOCK_VERIFIER_URL`, `ORCH_TEST_MOCK_USAGE_URL`, `ORCH_TEST_MOCK_TIERED_URL`, `ORCH_TEST_MOCK_SESSIONS_URL` | base URLs of the WireMock stand-ins (`docker compose up -d --wait mock-agent mock-agent-releases mock-verifier mock-usage mock-tiered mock-sessions`, ports 8081, 8082, 8083, 8088, 8089 and 8102); enable `wiremock_agent` (the verifier tests need the first and the third, the usage test the fourth, the access-tier test the fifth and the first, the child-sessions test the last) |
| `RUST_LOG` | what a `World` sends to the output of the test that made it, printed when the test fails (default `warn`: a worker that lost its lease, a delegation that was retried, a row that failed) |
| `UPDATE_GOLDEN` | `1` makes `golden` rewrite `docs/api/examples/*.events.json`, `agui_run` `docs/api/examples/agui/run-*.agui.json`, and `agui_connect` `connect-*.agui.json` and `capabilities-*.json`, instead of failing on a difference |

## See also

[`orch-testsupport`](../testsupport/README.md),
[`docs/mvp.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/mvp.md).

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- Tests
