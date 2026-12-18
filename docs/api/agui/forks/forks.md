# AG-UI binding: Forks (1 of 13)

[All parts](../forks.md)

## Forks

*Built 2026-10-01 ([ADR 0029](../../../architecture/09-architecture-decisions.md)).* A fork is a new thread whose log is a
copy of its parent's events up to a cut, then a `thread_forked` event, then its own life
(`POST /api/threads/{threadId}/fork`, `forkThread` in the [contract](../../../../orchestrator/schema/chat.cstack)). Nothing new is needed to read the
copy: it is a log, and the projection folds it like any other. What a viewer of a fork reads is therefore **the
parent's frames up to the cut, with the parent's ids and resume points, then the marker**:

```mermaid
sequenceDiagram
  accTitle: Interaction: forks
  participant W as Screen
  participant C as Connect stream
  participant R as Run route
  W->>C: GET /agui/threads/{fork}/connect
  C-->>W: the copied events as frames: runs, messages, cards, ids and resume points of the parent
  C-->>W: RUN_STARTED run-N, ACTIVITY_SNAPSHOT fork-N (vymalo.fork), STATE_SNAPSHOT done + forkedFrom, RUN_FINISHED
  W->>R: POST /agui/agents/{agent}: the messages it holds (the copy's ids) and one new message
  R-->>W: 200: the message starts job n+1 on the fork, no 422 for an id the copy has
```
