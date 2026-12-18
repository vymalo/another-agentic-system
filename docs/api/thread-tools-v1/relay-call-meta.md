# Thread tools: `tools/call` metadata of a relayed call

Part of [the relay's tools on the endpoint](relay-tools.md).

**`tools/call`.** `_meta["thread-tools/v1"]` may carry, each optional and at most 256 bytes: `callId` (the agent's id for the call, stable across a retry: the step takes its id from it, so a retry reports the same step; for `ask_agent` it is the [dedupe key](ask-agent-dedupe.md)) and `parentStepId` (the [`steps/v1`](../steps-v1.md) id of the step this call runs under; absent: under the caller's top, the invocation or the ask's step). A relayed call is at least once on a retry: the orchestrator holds no result, so a retried tool with side effects is called again upstream, as with any retrying MCP client.
