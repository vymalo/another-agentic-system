# A2A extension: UI catalog (v1): The plan (6 of 13)

[All parts](../the-plan.md)

the message that draws a plan may be drawn again (when its run ends, say) and the announcement waiting for its quiet must survive it.

```mermaid
sequenceDiagram
  accTitle: Interaction: the plan
  accDescr: A sequence diagram, between Agent, Orchestrator, Web (conversation), Web (Plan tab).
  autonumber
  participant A as Agent
  participant O as Orchestrator
  participant W as Web (conversation)
  participant P as Web (Plan tab)

  A->>O: run 1: createSurface plan-7 + updateComponents (2 of 5 done)
  O-->>W: ACTIVITY_SNAPSHOT a2ui-3, the whole surface
  W->>W: draws the plan where it stands, says nothing
  A->>O: run 1: createSurface plan-7 + updateComponents (3 of 5 done)
  O-->>W: ACTIVITY_SNAPSHOT a2ui-3 (replace): the part is replaced in place
  W->>W: quiet for 0.8 s, then says "Plan updated: 3 of 5 done"
  Note over A,W: the person writes a message
  A->>O: run 2: createSurface plan-7 + updateComponents (4 of 6 done, one dropped)
  O-->>W: ACTIVITY_SNAPSHOT a2ui-9 in run 2's message
  W->>W: a new drawing where it arrives, the first stays as the person saw it (updated further down)
  W->>P: the newest drawing's plan: the Plan tab shows the same copy, "4/5"
```
