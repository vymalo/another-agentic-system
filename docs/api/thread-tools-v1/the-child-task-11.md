# A2A extension: thread tools (v1): The child task, part 11

Part 11 of [A2A extension: thread tools (v1): The child task](the-child-task.md).

```mermaid
sequenceDiagram
  accTitle: Interaction: the child task
  accDescr: A sequence diagram, between Addressed agent, Thread tools endpoint (asks provider), Core and event log, Dispatcher (ask row), Asked agent.
  autonumber
  participant A as Addressed agent
  participant E as Thread tools endpoint (asks provider)
  participant C as Core and event log
  participant D as Dispatcher (ask row)
  participant B as Asked agent

  A->>E: tools/call ask_agent {agent, message}, _meta {callId, parentStepId}
  E->>E: checks: mentioned, depth, limits, may invoke, call key
  E->>C: Input::Ask: ask_started {ask 1, by main, depth 1}, an outbox row of kind ask
  Note over E,A: the call waits and sends progress and a heartbeat
  D->>B: new task in context <thread>-ask-<agent>, token caller ask:1
  B->>E: tools/call of a relayed tool (token ask:1): a step under ask-1
  E->>C: agent_step events (path ask-1)
  B-->>D: completed, "Pictures: ..."
  D->>C: ask_finished {ask 1, completed, text}
  E-->>A: result {ask 1, state completed, text, artifacts}
  A->>E: the same callId again (a retry)
  E-->>A: the recorded result at once, no second ask
```

Next: [part 12](the-child-task-12.md).
