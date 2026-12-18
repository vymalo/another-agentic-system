# AG-UI binding: Connect binding (9 of 10)

[All parts](../connect-binding.md)

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: connect binding
  [*] --> Folding: connect (cursor c, 0 = none)
  Folding --> Writing: the event at c is folded (preamble if a run is open)
  Writing --> Writing: next event, frames with id seq
  Writing --> Writing: caught up, or a later event, with no frame: an id alone, the seq read (no text message open)
  Writing --> Over: mode=run, replay done, no run open
  Writing --> Expired: the lifetime, the token's expiry plus its leeway, or an hour (ADR 0082)
  Expired --> Folding: reopen with the last id, once and exactly
  Writing --> Truncated: the process shuts down, or the connection is lost
  Truncated --> Folding: reconnect with the last id
  Over --> [*]
```
