# Steps: 5. In AG-UI, and 6. Steps the orchestrator reports

Part of [the steps extension (v1)](../steps-v1.md).

## 5. In AG-UI

A sub-agent step is a subagent of the run, nested under the one it runs in. Every step is a `vymalo.step` activity attributed to its subagent: see "Nested steps" in [`agui.md`](../agui.md). A client that knows nothing of steps still gets the subagent frames the protocol defines.

## 6. Steps the orchestrator reports itself

The orchestrator emits the same event for work that is not in the agent's own stream:

- a tool call it relays for the agent ([ADR 0024](../../architecture/09-architecture-decisions.md)) is a `tool` step. Its icon may name the MCP server (`mcp-server:<id>`), and an agent cannot claim that icon;
- an agent it asked ([ADR 0026](../../architecture/09-architecture-decisions.md)) is a `subagent` step, and the asked agent's steps nest under it.

They follow the same rules (`Input::Step`, `App::record_step`), including input and output. The relay fills them from the call under the same bounds and redaction. [ADR 0030](../../architecture/09-architecture-decisions.md) overrides the earlier plan not to log relayed calls' arguments and results.
