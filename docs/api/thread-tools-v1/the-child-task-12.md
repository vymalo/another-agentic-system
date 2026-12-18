# A2A extension: thread tools (v1): The child task, part 12

Part 12 of [A2A extension: thread tools (v1): The child task](the-child-task.md).

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: the child task
  [*] --> Running: ask_started (the checks passed)
  Running --> Running: the asked agent works: its tool calls are steps under ask-n, progress to the call
  Running --> Finished: the asked agent's task completed, failed, was rejected or asked
  Running --> Finished: the deadline passed: timed_out, the task is cancelled
  Running --> Finished: the person stopped the job, or the asking task ended: canceled
  Running --> Finished: the delegation could not be delivered: failed
  Finished --> [*]: ask_finished, written once
```

Next: [Security notes](the-child-task-13.md).
