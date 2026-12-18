# Event flow

Design: [ADR 0016](../architecture/09-architecture-decisions.md). Back to [How the orchestrator works](../orchestrator.md).

The inbox is for **unsolicited machine input**: webhooks and timers. It answers fast, dedupes redeliveries and parks a report that matches no thread yet. A caller who waits for the answer does not use it: the chat keeps its idempotency key on the event, and MCP goes straight to `App` (ADR 0019).

![A webhook is authenticated, stored in the inbox, claimed by the worker, run through the pure core, and its commands are written in one transaction. The dispatcher claims the outbox rows and calls the outbound adapter. A result comes back as a new input.](event-flow.svg)

- An unverified report gets 401 and is never stored: it fails closed.
- Rows are claimed with `SKIP LOCKED`, so any replica can run the worker.
- Built: the inbox, watches, timers and both webhook slices (generic, GitHub).
