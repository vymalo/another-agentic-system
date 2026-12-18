# AG-UI binding: A person starts, sends and closes a session (1 of 13)

[All parts](../a-person-starts-sends-and-closes-a-session.md)

## A person starts, sends and closes a session

**Built** (2026-11-20, [ADR 0072](../../../architecture/09-architecture-decisions.md), slice S3e;
the contract was S3a). A person starts a helper from the parent (`startChildSession`), talks to it in the child thread
(`runAgent` on the child, `cancelThread`) and closes it (`closeChildSession`). Three cards carry it; the web draws them (S4, built 2026-11-20: [`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#subagents-child-sessions)).

```mermaid
sequenceDiagram
  accTitle: Interaction: a person starts, sends and closes a session
  participant U as AG-UI consumer
  participant O as Orchestrator
  U->>O: POST /api/threads/{parent}/sessions
  O-->>U: ACTIVITY_SNAPSHOT vymalo.sessionStart session-start-<request> (starting)
  O-->>U: SUBAGENT_STARTED sub-session-<seq> (by person), ACTIVITY_SNAPSHOT vymalo.session session-<seq> (working)
  O-->>U: ACTIVITY_SNAPSHOT vymalo.sessionStart (opened, threadId) or (failed, reason)
  U->>O: POST /api/threads/{child}/session/close
  O-->>U: child stream: ACTIVITY_SNAPSHOT vymalo.session session-self (closing)
  O-->>U: child stream: ACTIVITY_SNAPSHOT vymalo.session session-self (closed)
```
