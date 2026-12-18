# A2A extension: thread tools (v1): The tools, part 2

Part 2 of [A2A extension: thread tools (v1): The tools](the-tools.md).

| Slice | Tools | Provider | Contract |
|---|---|---|---|
| 3 (built) | `get_ui_catalog` | built in | below |
| built (2026-10-02) | `turn_output`: the agent announces its answer for the turn. | built in | [below](the-tools-10.md#turn_output) |
| 8 (built) | `<server>__<tool>`: the tools of each MCP server attached to the thread, relayed. The orchestrator holds the servers' credentials (from its configuration), sees each call and reports it as a tool step with the server's icon. | relay | [below](attached-servers-and-the-relay-slice-8.md#attached-servers-and-the-relay-slice-8), [ADR 0024](../../architecture/09-architecture-decisions.md) |
| 10 (built 2026-10-03) | `ask_agent`: the addressed agent asks a mentioned agent. The orchestrator runs it as a nested child task on the same thread, its steps under the step of the agent that asked, and returns its result to the call, with progress notifications. The asked agent's own token has `caller = ask:<n>` and a `depth`. | asks | [below](ask-agent.md#ask_agent), [ADR 0026](../../architecture/09-architecture-decisions.md) |

Next: [part 3](the-tools-3.md).
