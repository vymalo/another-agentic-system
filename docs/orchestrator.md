---
sidebarTitle: "Orchestrator"
---

# How the orchestrator works

For agents: [the agents' half of this page](../.agents/docs/orchestrator.md) has the crate layout.

The orchestrator is a Rust service that owns every thread's state. Its replicas are stateless; all state is in Postgres (ADR 0001, ADR 0007). It takes input from anything (A2A, chat, MCP, webhooks, timers) and sends output to anything, with **ports and adapters**:

- Every input is translated at the edge into one canonical `Input`.
- Every output is one canonical `Command`.
- In the middle is one **pure** function: `(state, input) → (next state, commands)`.

A new protocol is a new adapter crate. The crates: [core and edge](architecture/05-orchestrator-crates.md), [adapters](architecture/05-orchestrator-adapters.md).

## Parts

- [Event flow](orchestrator/event-flow.md): unsolicited input, the inbox and the dispatcher.
- [Command (outbox) lifecycle](orchestrator/outbox-lifecycle.md): the kinds and statuses of a command.
- [Process roles](orchestrator/process-roles.md): control plane, worker, shutdown.
- [The client of a request](orchestrator/client-of-a-request.md): kind and device, and where each is kept.
- [Retention sweeps](orchestrator/retention-sweeps.md): what each removes, and its counter.

Design choices: closed enums; authentication at the edge, authorization in the core; capability-detected extensions; idempotency; optimistic concurrency; at-least-once delivery; one error model.
