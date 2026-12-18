# Thread tools: the child task of an ask

Part of [`ask_agent`](ask-agent.md).

![An ask from request to recorded result](ask-flow.svg)

- **Ledger.** The job keeps `asks`: number, agent, who asked (`main` or `ask:<m>`), depth, context `<thread>-ask-<agent>`, A2A task id once known, state and call key. It resets when the next job starts. What the asked agent said lives in events.
- **Events.** `ask_started {ask, agent, by, depth, text (at most 16 KiB, untrusted), stepId: "ask-<n>", parentStepId?}` is attributed to the asker. `ask_finished {ask, state, text?, question?, artifacts?, error?}` is attributed to the asked agent, or to the system for `timed_out`, a cancel or a delivery failure. Schemas: [`chat.cstack`](../../../orchestrator/schema/chat.cstack).
  - What the asked agent says and does is not copied into the thread. The dispatcher reads its messages, steps and artifacts for its answer and nowhere else.
  - What it does through this endpoint is seen. A relayed tool call of an asked agent is an `agent_step` under `ask-<n>`. Its path is `["ask-<n>"]` and its id `tool-<callId>`. It is attributed to the asked agent whatever `parentStepId` it names, and it ends with its ask.

More: [the asked agent](child-task-token.md).
