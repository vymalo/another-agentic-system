# A2A extension: thread tools (v1): As built, part 5

Part 5 of [A2A extension: thread tools (v1): As built](as-built.md).

```mermaid
sequenceDiagram
  accTitle: Interaction: as built
  accDescr: A sequence diagram, between Agent, Thread tools endpoint (relay), Event log, MCP server (credentials held here).
  autonumber
  participant A as Agent
  participant E as Thread tools endpoint (relay)
  participant L as Event log
  participant S as MCP server (credentials held here)

  A->>E: tools/list
  E->>S: tools/list (the server's bearer)
  S-->>E: search
  E-->>A: websearch__search, _meta {reportsStep: true, timeoutSecs: 125}
  A->>E: tools/call websearch__search {query}, _meta {callId, parentStepId}
  E->>L: step running {icon: mcp-server:websearch, input: {query}} (agent_step start)
  E->>S: tools/call search {query}
  S-->>E: result
  E->>L: step completed {output: the result's text, cut to 8 KiB} (agent_step end)
  E-->>A: the whole result (up to 256 KiB)
  Note over A,E: the agent reports no step of its own for this call
```

Next: [part 6](as-built-6.md).
