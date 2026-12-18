# AG-UI binding: Connect binding (8 of 10)

[All parts](../connect-binding.md)

```mermaid
sequenceDiagram
  accTitle: Interaction: connect binding
  participant C as Client
  participant A as Replica A
  participant B as Replica B
  participant L as Postgres event log
  C->>A: GET connect (no cursor)
  A->>L: thread (404 before any byte), events from 1
  A-->>C: replay, then live: frames, id: seq on resume points
  Note over A: replica A dies, the connection breaks
  C->>B: GET connect, Last-Event-ID: c
  B->>L: thread, events from 1: fold up to c without writing
  B-->>C: preamble (RUN_STARTED, SUBAGENT_STARTED, STATE_SNAPSHOT)
  B-->>C: frames of the events after c, live from there
  Note over B,C: the log ends in events with no frame (a share, a catalog):<br/>an id: with no data: says the last seq read
```
