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

Next: [part 2](as-built-2.md).
