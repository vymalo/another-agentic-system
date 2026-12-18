# A2A extension: thread tools (v1): The child task, part 10

Part 10 of [A2A extension: thread tools (v1): The child task](the-child-task.md).

- **Ending.** At the deadline a running ask ends `timed_out` and the asked agent's task is cancelled. **The person's Cancel and
  a Stop & send** ([ADR 0036](../../architecture/09-architecture-decisions.md)) cancel every running ask, which ends
  `canceled` ("the person stopped the job"); the addressed agent's task reaching a terminal state does the same ("the asking
  task ended"). An update from an asked agent after its `ask_finished` is dropped like any late input.

Next: [part 11](the-child-task-11.md).
