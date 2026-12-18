# AG-UI binding: Asked agents as subagents (7 of 12)

[All parts](../asked-agents-as-subagents.md)

Two lifecycles, the card's and the subagent's. **The card** (`state`) is `working` while a round runs or waits for the person,
`idle` when a round ended and none runs, and `closed`; it never goes back from `closed`.

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: the child session card, from working to closed
  [*] --> working: child_session_opened with a round
  [*] --> idle: child_session_opened with none
  working --> idle: reported done, failed or canceled
  working --> working: reported blocked
  idle --> working: reported blocked
  working --> closed: child_session_closed
  idle --> closed: child_session_closed
  closed --> [*]
```

**The subagent** is open from a start to its end, and a session has one per report that follows an end.
