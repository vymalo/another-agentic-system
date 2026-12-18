# A2A extension: thread tools (v1): ask_agent

This page is part of [A2A extension: thread tools (v1)](../thread-tools-v1.md).

## `ask_agent`

*Slice 10. Written 2026-10-02, **built 2026-10-03** (PR-21; the as-built decisions are marked *as built* below). Decided in the status note of
[ADR 0026](../../architecture/09-architecture-decisions.md) (option A: the addressed agent coordinates); the
references it works from are [`mentions-v1.md`](../mentions-v1.md).*

The addressed agent asks an agent the person **mentioned** to do part of the work and waits for its answer. The orchestrator
runs the asked agent as a **child task of the same thread**, in a context of its own, with its steps nested under the step of
the agent that asked, and returns its result to the tool call with progress notifications.

Next: [part 2](ask-agent-2.md).
