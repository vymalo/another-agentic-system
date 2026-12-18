# Model relay: 10. Security and build

Part of [model relay (v1)](../model-relay-v1.md). Usage is [ADR 0056](../../architecture/09-architecture-decisions.md); endpoints are ADR 0005 and ADR 0035; an adam agent's calls are carried by ADR 0084 and ADR 0101.

- **No model key in A2A.** The message holds a token that opens one thread's relay for hours and nothing else. The upstream key is in the orchestrator's configuration only, never in a response, header or error.
- **A leaked token spends the person's budget** until it expires: what the budget bounds. It names no model the person could not use.
- **The upstream is the deployment's.** The agent chooses neither URL, path nor headers. The two routes are fixed, no redirect is followed, a query string is dropped.
- **The relay does not execute or inspect a tool call or a reasoning text.** It only counts tokens.
- **A relay is a point every call passes:** its pods carry the agents' streams, add a hop and are a dependency. It fails the call, never the thread.

**What the build changes.** Orchestrator: a port `ModelForwarder` (streaming forward with a conformance testkit, no driver type in a signature; `orch-model-openai` implements it beside `ChatModel`), the crate `orch-surface-model-relay` (feature `surface-model-relay`), the token, the adapter that activates the extension, budget counters, `model` on `user_message`, `models` on a role. Also [`chat.cstack`](../../../orchestrator/schema/chat.cstack), [`agui.md`](../agui.md), [`config.md`](../config.md), [`config.schema.json`](../config.schema.json); the web chip; the chart's `modelRelay` values; adam-rs: a model provider whose base URL and key come from the message, not reporting relayed calls, no silent fallback (its own ADR).
