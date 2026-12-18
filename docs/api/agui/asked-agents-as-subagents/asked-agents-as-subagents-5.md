# AG-UI binding: Asked agents as subagents (5 of 12)

[All parts](../asked-agents-as-subagents.md)

- **Not the worker.** The asked agent's own words, steps and artifacts never appear as the thread's: only its end does, in
  `ask_finished`. Its `branch` and `checks` never reach the gate. The activity is a card, not a message; the agent that
  asked says what it made of the answer in its own words.

The golden [`ask-agent`](../../examples/agui/ask-agent.agui.json) is this section as a stream: `sub-ask-1` (`coder`) under the
agent's invocation `sub-2`, `sub-ask-2` (`researcher`, the ask `coder` made) under `sub-ask-1`, which **ends first**, both
`completed`, and `sub-ask-3` (`researcher` again) that ends in `SUBAGENT_ERROR ask_failed`. The reference client reads it in
CI and its `expected/ask-agent.json` records the subagent each one runs in.
