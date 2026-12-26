# Thread tools: `_meta` of a relayed tool

Part of [the relay's tools on the endpoint](relay-tools.md).

**`_meta`** of each tool, under the key `thread-tools/v1` ([why not the URI](verified-mcp-meta.md)): `{"_meta": {"thread-tools/v1": {"reportsStep": true, "timeoutSecs": 125}}}`.

| Member | Meaning |
|---|---|
| `reportsStep` | `true`: the orchestrator reports each call as a step with the server's icon ([`steps-v1.md`](../steps-v1/5-in-ag-ui.md)); the agent SHOULD NOT report its own for the call (drawn twice). Absent or `false`: the orchestrator reports nothing. Every relayed tool and `ask_agent` say `true`; `get_ui_catalog` and `turn_output` say nothing |
| `timeoutSecs` | The longest the orchestrator lets a call run: the server's `timeoutSecs` plus 5 for a relayed tool, the ask's timeout plus 30 for `ask_agent`. The agent SHOULD wait that long, capped by its own limit (adam-rs: `THREAD_TOOLS_MAX_CALL_SECS`, default 3600; 60 s today for every call). Absent: the agent's default |
| `loading` | `"eager"`: the agent keeps the tool in every model request, even when it loads other attached tools on demand. Said only on tools of a server a deployment attaches by default (`toolServers[].defaultFor`) to the calling agent's new threads, and on tools of every server of the deployment's list when a person's own cloud agent calls (its maker chose them). Never on a server a person typed. Absent: the agent's default (adam-rs puts the tool behind the loader `load__group__mine` when `tools_loading` is `lazy` or `searchable`, ADR 0066 S2). It changes when the model sees a tool, never whether the agent may call it. |

More: [`tools/call`](relay-call-meta.md).
