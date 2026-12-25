# Thread tools: the tools

Part of [thread tools (v1)](../thread-tools-v1.md).

`tools/list` answers the built-ins first, then each provider's, computed per request (so a server just attached is listed next time). `tools/call` offers the name to the built-ins, then the providers in order; the first owner answers, and a name nobody owns is JSON-RPC `-32602`. The built-in set is a closed enum ([ADR 0004](../../architecture/09-architecture-decisions.md)); providers are chosen at build and by configuration ([ADR 0009](../../architecture/09-architecture-decisions.md)).

| Tool | Does | Contract |
|---|---|---|
| `get_ui_catalog` | The thread's current UI catalog | [here](get-ui-catalog.md) |
| `turn_output` | The agent announces its answer for the turn | [here](turn-output.md) |
| `<server>__<tool>` | Relays the tools of each MCP server attached to the thread. The orchestrator holds the credentials, sees each call and reports it as a step with the server's icon | [relay](attached-servers-and-the-relay-slice-8.md), [ADR 0024](../../architecture/09-architecture-decisions.md) |
| `ask_agent` | The addressed agent asks a mentioned agent, run as a nested child task whose steps sit under the asker's step; progress notifications. The asked agent's token has `caller = ask:<n>` | [`ask_agent`](ask-agent.md), [ADR 0026](../../architecture/09-architecture-decisions.md) |
| `memory_read`, `memory_save`, `memory_forget` | The addressed agent uses the person's notes, when the person allowed it and the thread's switch is on. Each call is a step | [memory](../memory-v1/tools.md), [ADR 0091](../../architecture/09-architecture-decisions.md) |

More: [windows, team and secret tools](the-tools-more.md).

An agent exposes every listed tool under its listed name and re-reads the list each model turn.

More: [the provider seam](provider-seam.md).
