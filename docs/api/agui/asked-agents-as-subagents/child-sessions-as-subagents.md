# AG-UI binding: Asked agents as subagents (6 of 12)

[All parts](../asked-agents-as-subagents.md)

## Child sessions as subagents

**Built** (2026-11-19, [ADR 0072](../../../architecture/09-architecture-decisions.md), slice S2e;
no released agent serves it yet, see [`child-sessions-v1.md`](../../child-sessions-v1.md)). A helper the agent runs as a **session** has a
thread of its own (the child) and, in the parent's stream, a **subagent** named after the helper and a `vymalo.session` card. The
child's log is the child thread's stream, which is read like any thread's.

```mermaid
sequenceDiagram
  accTitle: Interaction: child sessions as subagents
  participant A as Parent agent (A2A)
  participant O as Orchestrator
  participant U as AG-UI consumer
  A-->>O: a session is opened (child-sessions/v1)
  O-->>U: SUBAGENT_STARTED sub-session-3 helper (parent sub-2), ACTIVITY_SNAPSHOT vymalo.session session-3 (working)
  A-->>O: round 1 ended: blocked
  O-->>U: the card (working, blocked), SUBAGENT_FINISHED sub-session-3 (suspended)
  A-->>O: round 1 ended: done
  O-->>U: SUBAGENT_STARTED sub-session-3-5, the card (idle, done), SUBAGENT_FINISHED sub-session-3-5
  A-->>O: round 2 ended: failed
  O-->>U: SUBAGENT_STARTED sub-session-3-6, the card, SUBAGENT_ERROR sub-session-3-6 (session_failed)
  A-->>O: the session was closed
  O-->>U: ACTIVITY_SNAPSHOT vymalo.session session-3 (closed)
```
