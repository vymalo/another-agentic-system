# Process roles

Built, checked against `bin/orchestrator/src/boot.rs` on 2026-09-29. Back to [How the orchestrator works](../orchestrator.md).

One binary, one image. The role is `ORCH_ROLE` or `--role` ([ADR 0015](../architecture/09-architecture-decisions.md)). The enum `Role` and the supervisor `Host` come from the `adam-host` crate of adam-rs, a git dependency pinned to a sha. This repository adds neither.

| Role | Runs | Serves on `LISTEN_ADDR` |
|---|---|---|
| `control-plane` | migrations, the HTTP server (resource API, `ORCH_SURFACES`, health). No dispatcher | the full API |
| `worker` | migrations, the dispatcher, the inbox worker, the [retention sweeps](retention-sweeps.md), the [report of cloud agents with no row](../guides/operate/cloud-agents-without-a-row.md) and, with `agent-local`, the local agents' worker | `/healthz`, `/readyz`, `/metrics`; the rest is 404 |
| `all` (default) | both | the full API |

The halves share only the outbox, the thread version compare-and-swap and `LISTEN/NOTIFY`, all in Postgres, so `transition` stays the one pure function both call. A thread made through a control plane is `queued` until a worker claims its outbox row. A lost notification costs latency, not correctness: the dispatcher and the streams also poll.

## Shutdown

![On SIGTERM the probes answer 503, the control plane drains, the workers stop and release their leases, and the process exits.](process-shutdown.svg)

- Exit codes: 0 after a signal, 70 after a component failure, 69 database down, 71 address taken, 78 bad configuration.
- A worker is ready when the store answers and its dispatcher has started. Its probe router ends after the dispatcher, so a draining worker answers 503 rather than refusing connections.
- The inbox worker ends the process if it stops on its own.
