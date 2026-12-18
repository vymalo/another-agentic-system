# A2A extension: thread tools (v1): As built

This page is part of [A2A extension: thread tools (v1)](../thread-tools-v1.md).

## Attached servers and the relay (slice 8) (continued)

### As built

What the contract left open, as `RelayTools` does it (*verified 2026-10-02, by this repository's tests*,
`crates/surface-thread-tools/tests/relay.rs` over `MemoryToolServers` and `crates/e2e/tests/tool_relay.rs` over the real
MCP client and `FakeToolServer`s, on both stores):

- **What is the relay's to answer.** A name is the relay's when it is `<server>__<tool>` of a server the deployment lists,
  offered for the caller's agent, **attached to the thread**, whose allow-list (if any) names the tool, and that fits the
  name rule. Anything else is not owned by any provider, so the endpoint answers `-32602`: a detached server, one not
  offered for the agent, a tool left out by the allow-list, `<server>___x` (a tool name starting with `_`). Nothing reaches
  a server and no step is written. A tool that **no allow-list names and the server does not have** is the server's to
  refuse: the call goes upstream and its JSON-RPC error is the row "a JSON-RPC error" (a failed step), because the relay
  does not list before it calls.
- **The step's id** is `tool-<callId>` when the request's `callId` is usable (a string of 1 to 256 bytes with no control
  character, and short enough for a step id), so a retried call is the same step again (the ledger coalesces it; the call is
  made again upstream, as said above); otherwise `tool-<uuid>`. `parentStepId` is the agent's own id, which the adapter
  prefixed with the task id when it logged the agent's steps, so the relay's step nests under `<task id>/<parentStepId>`
  (the thread's binding names the task); without a task or a parent the step is at the top, which is where the agent's own
  top steps are (the log has no step for the agent's invocation).
- **The step is attributed** to the calling agent with the revision that serves its task, and is one `start` and one `end`
  (a step that cannot be recorded is logged, never fails the call). In `blocked` and `verifying` the core drops a step, so a
  call made then has none; in a finished thread the call is not made at all (the "task is over" row).
- **A call the agent drops.** A connection that closes drops the call's future: a guard records the `canceled` end from a
  task of its own. A cancellation notification ends the call the same way. The upstream request is dropped either way (the
  server may run it to the end).
- **Wording.** Beyond the table: a server that does not answer as MCP is "the MCP server '<name>' did not answer as MCP", an
  endpoint that cannot be used "... is not set up for use" (both `failed`). A result over 256 KiB has a text block appended:
  `[the result is longer than 256 KiB and was cut here]`; the step's `output` is the text, cut to 8 KiB with `truncated`.
- **Bounds.** A call is also bounded by the server's `timeoutSecs` plus 5 s, whatever the client does, so the
  `timeoutSecs` of the tool's `_meta` (the server's plus 5) is an upper bound the agent can wait for.
- **No credential** is in a step, an event, a frame, the export, any table of the database or a log line: the tests search
  all of them for the bearer and a header value (`tables_mentioning`), and for the thread token.
- **A server can be signed for, and speak MCP `2026-07-28`** (*2026-11-02*, [ADR 0080](../../architecture/09-architecture-decisions.md)).
  A `toolServers` entry with `protocol: "2026-07-28"` is opened with `server/discover`, not `initialize`; one with `signing` is sent
  **no bearer**: every HTTP request the relay makes to it (the handshake, each page of the listing, the call) carries one
  `Tool-Request-Claims` header, a signed object that binds the request and **the thread of the call and the thread's owner**
  (`ToolCtx.owner`: the person the tool runs for, whichever agent calls it and whoever asked that agent), so the tool server can
  authorise the person. The relay hands the client a copy of the endpoint that says for whom, for a signed server only; any other
  server is called as before and learns neither the thread nor the person. The wire contract, which a tool server is written against,
  is [`signed-tool-requests-v1.md`](../signed-tool-requests-v1.md). A signed request that cannot be made is a failed call ("... is not set up
  for use"), never an unsigned one.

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

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: as built
  [*] --> Running: tools/call accepted, the step starts
  Running --> Completed: the server answered
  Running --> Failed: unreachable, timeout, 401/403, a JSON-RPC error or isError
  Running --> Canceled: the agent cancelled or dropped the call
  Completed --> [*]
  Failed --> [*]
  Canceled --> [*]
```

(An unknown name or a task that is over gets no step: the first is `-32602`, the second a result with `isError`.)
