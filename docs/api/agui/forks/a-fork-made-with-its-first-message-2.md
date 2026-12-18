# AG-UI binding: Forks (6 of 13)

[All parts](../forks.md)

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: a fork made with its first message
  [*] --> Absent: the draft is open, nothing exists
  Absent --> Absent: refused (404, 409 turn_open, 422, 400): nothing was written
  Absent --> Forked: the run is accepted: the fork and its message in one commit
  Forked --> Forked: the same request again (the same from, after and runId): attach, no second message
  Forked --> [*]: as for any thread
```

- **One transaction.** The copy of the parent's events up to the cut (the parent's files copied to the fork's keys first,
  [ADR 0032](../../../architecture/09-architecture-decisions.md)), `thread_forked`, the message (a `ui_catalog`
  before it when the run carries one) and `job_started`, with the delegation, are written together or not at all, so a refused
  or failed run leaves no thread. The fork is `queued`, and its agent is told the conversation it continues with the message in
  front ([ADR 0029](../../../architecture/09-architecture-decisions.md), decision 5).
