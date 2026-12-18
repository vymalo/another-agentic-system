# Steps: agent steps and orchestrator steps

Part of [the steps extension (v1)](../steps-v1.md), [how reports behave](report-semantics.md).

An agent SHOULD NOT report a step for a [thread tool](../thread-tools-v1.md) call whose `_meta` says `reportsStep: true`. That covers every relayed tool of an attached MCP server, and `ask_agent` ([`reportsStep`](../thread-tools-v1/attached-servers-and-the-relay-slice-8.md)). The orchestrator reports those itself, with the tool server's icon, and the agent's step would be drawn beside it.

A thread tool without it (`get_ui_catalog`, `turn_output`) is not reported by the orchestrator. The agent reports it as it likes. The orchestrator never merges or drops an agent's step.
