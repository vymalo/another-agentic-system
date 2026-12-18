# A2A extension: thread tools (v1): The child task

This page is part of [A2A extension: thread tools (v1)](../thread-tools-v1.md).

## `ask_agent` (continued)

### The child task

- **Ledger.** The job keeps `asks`, one entry per ask: its number, the agent, who asked (`main` or `ask:<m>`), its depth, its
  context `<thread>-ask-<agent>`, its A2A task id once it has one, its state, and the call key. It is reset when the next job
  starts. What the asked agent said lives in events, not in the ledger.

Next: [part 2](the-child-task-2.md).
