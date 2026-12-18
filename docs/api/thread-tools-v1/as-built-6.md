# A2A extension: thread tools (v1): As built, part 6

Part 6 of [A2A extension: thread tools (v1): As built](as-built.md).

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: as built
  [*] --> Running: tools/call accepted, the step starts
  Running --> Completed: the server answered
  Running --> Failed: unreachable, timeout, 401/403, a JSON-RPC error or isError
  Running --> Canceled: the agent cancelled or dropped the call
  Completed --> [*]
  Failed --> [*]
  Canceled --> [*]
```

(An unknown name or a task that is over gets no step: the first is `-32602`, the second a result with `isError`.)
