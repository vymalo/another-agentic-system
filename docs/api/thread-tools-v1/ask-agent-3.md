# A2A extension: thread tools (v1): ask_agent, part 3

Part 3 of [A2A extension: thread tools (v1): ask_agent](ask-agent.md).

The provider owns the name `ask_agent` for every caller. `tools/list` includes it only when the thread runs, the token's
job is its current one, the job has mentioned agents and the caller may still ask (its depth is below the limit); a call that
arrives when it is not offered (a list that went stale during a turn) is a **result with `isError`** that says why, not
`-32602`, so the model reads the reason. *As built:* the description names the agents that may be asked ("Agents you can
ask: a, b."), and an asked agent is offered `ask_agent` and the relayed tools **and none of the built-in tools**:
`get_ui_catalog` and `turn_output` are the addressed agent's, so they are not on an asked agent's endpoint (`-32602`).

Next: [Input](ask-agent-4.md).
