# AG-UI binding: A2UI (generative UI) (8 of 14)

[All parts](../a2ui-generative-ui.md)

```mermaid
sequenceDiagram
  accTitle: Interaction: capability detection
  accDescr: A sequence diagram, between Web, Orchestrator, Postgres event log, A2A agent.
  participant W as Web
  participant O as Orchestrator
  participant DB as Postgres event log
  participant Ag as A2A agent
  W->>O: POST run "pick one"
  O->>Ag: GET agent card (live)
  Ag-->>O: card lists the A2UI extension
  O->>Ag: message + a2uiRendererCapabilities {"1.0": …}, A2A-Extensions: a2ui/v1.0
  Ag-->>O: artifact / message / status with a data part, application/a2ui+json
  O->>O: envelope check per part (array, cap, version, one operation, surfaceId)
  O->>DB: ui_surface {operations}, or error (part refused)
  Ag-->>O: input-required
  O->>DB: agent_status, thread_state blocked
  DB-->>W: ACTIVITY_SNAPSHOT a2ui-surface (whole surface, replace), then RUN_FINISHED interrupt
  W->>O: POST run, forwardedProps.a2uiAction.userAction
  O->>O: shape, size, the thread has this surface, thread blocked
  O->>DB: ui_action (user), outbox row
  O->>Ag: message with a data part [action] on the same task
  DB-->>W: vymalo.action activity, then the agent's answer
```
