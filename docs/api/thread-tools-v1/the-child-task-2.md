# A2A extension: thread tools (v1): The child task, part 2

Part 2 of [A2A extension: thread tools (v1): The child task](the-child-task.md).

- **Events.** `ask_started {ask, agent, by, depth, text (at most 16 KiB, untrusted), stepId: "ask-<n>", parentStepId?}`,
  attributed to the asking agent; `ask_finished {ask, state, text?, question?, artifacts?, error?}`, attributed to the
  asked agent (the system for `timed_out`, a cancel or a delivery failure). Their schemas are in
  [`chat.cstack`](../../../orchestrator/schema/chat.cstack). *As built:* **what the asked agent says and does is not copied into the thread**. Its
  messages, steps and artifacts are read by the dispatcher for its answer and nowhere else (no `AskUpdate`). What it does
  **through this endpoint** is seen, because the orchestrator sees each call. A relayed tool call of an asked agent is an `agent_step` under `ask-<n>`. Its path is `["ask-<n>"]` and its id is `tool-<callId>`. It is attributed to the asked agent, whatever `parentStepId` it names. It ends with its ask ("this task is over", no step).

Next: [part 3](the-child-task-3.md).
