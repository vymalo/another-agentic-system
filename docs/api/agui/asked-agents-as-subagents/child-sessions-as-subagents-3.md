# AG-UI binding: Asked agents as subagents (8 of 12)

[All parts](../asked-agents-as-subagents.md)

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: the subagent, from open to its end and a later report
  [*] --> Open: child_session_opened (SUBAGENT_STARTED)
  Open --> Finished: reported done or canceled, or closed
  Open --> Failed: reported failed (SUBAGENT_ERROR session_failed)
  Open --> Suspended: reported blocked, or the invocation or the run ends (SUBAGENT_FINISHED, outcome suspended)
  Finished --> Open: a later report (SUBAGENT_STARTED, a new id)
  Failed --> Open: a later report
  Suspended --> Open: a later report
  Suspended --> Closed: child_session_closed (the card only)
  Finished --> Closed: child_session_closed (the card only)
  Failed --> Closed: child_session_closed (the card only)
  Closed --> [*]
```

- **Ids.** The first subagent is `sub-session-<seq>`, `seq` of the `child_session_opened`; each one started by a later report is
  `sub-session-<seq>-<seq of that report>`, whatever the round and whether or not the run is the same, so an id is never used
  twice in a run (the reference client refuses it). The card is `session-<seq>`, said again with `replace: true` at every event of
  the session. The subagent's `name` is the helper's and its `description` the words the session was started with.
