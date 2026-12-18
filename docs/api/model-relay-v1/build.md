# Model relay: what the build changes

Part of [security and build](security.md).

Orchestrator: a port `ModelForwarder` (streaming forward with a conformance testkit, no driver type in a signature; `orch-model-openai` implements it beside `ChatModel`), the crate `orch-surface-model-relay` (feature `surface-model-relay`), the token, the adapter that activates the extension, budget counters, `model` on `user_message`, `models` on a role. Also [`chat.cstack`](../../../orchestrator/schema/chat.cstack), [`agui.md`](../agui.md), [`config.md`](../config.md), [`config.schema.json`](../config.schema.json); the web chip; the chart's `modelRelay` values; adam-rs: a model provider whose base URL and key come from the message, not reporting relayed calls, no silent fallback (its own ADR).
