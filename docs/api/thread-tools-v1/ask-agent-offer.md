# Thread tools: when `ask_agent` is offered

Part of [`ask_agent`](ask-agent.md).

The provider owns the name `ask_agent` for every caller. `tools/list` includes it only when all of these hold:

- the thread runs, and the token's job is the current one.
- the job has mentioned agents.
- the caller's depth is below the limit.

A call arriving when it is not offered (a stale list) is a result with `isError` saying why, not `-32602`. So the model reads the reason. The description names the agents that may be asked ("Agents you can ask: a, b."). An asked agent is offered `ask_agent` and the relayed tools, and none of the built-ins. `get_ui_catalog` and `turn_output` are the addressed agent's (`-32602` for an asked one).

[Input](ask-agent-input.md), [result](ask-agent-result.md), [refusals](ask-agent-refusals.md), [limits and dedupe](ask-agent-limits.md).
