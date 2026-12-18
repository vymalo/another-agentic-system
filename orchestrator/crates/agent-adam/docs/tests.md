# Tests

| File | Proves |
|---|---|
| `tests/conformance.rs` | `agent_client_conformance!` over the in-memory journal and Postgres |
| `tests/history.rs` | a fork's first task is told the conversation in front of the message, as the A2A client does ([ADR 0029](../../../../docs/architecture/09-architecture-decisions.md)) |
| `tests/durability.rs` | a task survives its worker dying (two processes, 1 s lease); the prefix, coexistence in one schema, idempotent migration under six replicas |
| `tests/errors.rs` (Postgres) | `LocalAgentsError` says the message and SQLSTATE, nothing of a quoted row; a bad URL is transient and holds no string or password; with `PGPASSWORD` set, a URL without a password is `Invalid` |
| `tests/direct.rs` | `connect` with a direct URL routes right, seen from the database (tables made by the direct pool; one listening session, the direct one) |
| `tests/parity.rs` (`server`) | one echo run through the in-process client and one through the A2A HTTP adapter give equal envelopes |
| `tests/chat_first_request.rs` | the `chat` agent folder's first model request stays under the 5,000-token lean-agent budget; `deploy/chart/files/chat/` equals that folder |

Other suites isolate by `search_path`, which a pooler cannot carry; behind a pooler the binary's `tests/local.rs` and [`orch-e2e`](../../e2e/README.md) (`tests/local_agent.rs`) exercise the journal.

Embedded tests: [embedded tests](../embedded/tests.md).
