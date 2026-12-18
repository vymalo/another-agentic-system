# Model relay: what the build changes

Part of [security and build](security.md).

**Orchestrator:**

- a port `ModelForwarder` (streaming forward with a conformance testkit, no driver type in a signature), which `orch-model-openai` implements beside `ChatModel`.
- the crate `orch-surface-model-relay` (feature `surface-model-relay`), the token and the adapter that activates the extension.
- budget counters, `model` on `user_message` and `models` on a role.

Also touched: [`chat.cstack`](../../../orchestrator/schema/chat.cstack), [`agui.md`](../agui.md), [`config.md`](../config.md), [`config.schema.json`](../config.schema.json), the web chip and the chart's `modelRelay` values.

**adam-rs** (its own ADR) needs a model provider whose base URL and key come from the message. It must not report relayed calls and must not fall back silently.
