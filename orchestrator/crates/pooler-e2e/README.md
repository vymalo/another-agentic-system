# orch-pooler-e2e

The client of step 5 of the pooler end-to-end, [`deploy/chart/tests/pooler-e2e/pooler-e2e.sh`](../../../deploy/chart/tests/pooler-e2e/README.md). The chat API is CrateStack RPC in CBOR since [ADR 0125](../../../docs/architecture/09-architecture-decisions.md), and a shell cannot read CBOR. So the script calls this binary, `pooler-e2e-client`, once for each call. It is a first-party client: the generated [`orch-sdk`](../sdk/README.md) with compact field keys, which sends CBOR and reads the run's stream as a CBOR sequence. It never sends JSON.

## Where it sits

A leaf over `orch-sdk`. Nothing else depends on it but a test: `orch-e2e`'s `tests/pooler_client.rs` runs every command against an instance over real HTTP, so a change of the wire or of a schema shows on a pull request and not only in the cluster job.

## The commands

`POOLER_E2E_URL` names the orchestrator and `POOLER_E2E_TOKEN` is the person's bearer token (never printed). A command makes one call, asserts its answer, prints one line and exits 0, or prints the reason on stderr and exits 1.

| Command | Call | Asserts |
|---|---|---|
| `me` | `getMe` | `user` is `dev@example.com` and `roles` holds `user` |
| `run AGENT THREAD RUN MESSAGE TEXT` | `runAgent` | the stream holds `RUN_FINISHED` before it ends (60 seconds at most), and no `RUN_ERROR` |
| `state THREAD` | `getThread` | prints the thread's state |
| `rename THREAD TITLE` | `patchThread` | the answer carries the new title |
| `title THREAD` | `getThread` | prints the title |
| `list THREAD TITLE` | `listThreads` | the list holds the thread with the title |
| `export THREAD TEXT` | `GET /api/threads/{id}/export` | the document holds the text as a string (a plain route, a file: ADR 0125 keeps it out of the procedures) |

## Tests

`cargo test -p orch-e2e --test pooler_client` runs each command against an in-process orchestrator and checks that each assertion can fail.
