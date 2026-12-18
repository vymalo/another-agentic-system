# A2A extension: model relay (v1): 4. The endpoint: What the build changes

Part 15 of [A2A extension: model relay (v1): 4. The endpoint](4-the-endpoint.md).

## What the build changes

| Place | Change |
|---|---|
| Orchestrator | a port `ModelForwarder` (a streaming forward with a conformance testkit, no driver type in a signature, `orch-model-openai` implements it beside `ChatModel`), the surface crate `orch-surface-model-relay` (feature `surface-model-relay`), the token (`aud` `model-relay`, `mdls`, `mdl`), the adapter that activates the extension, the budget counters, `model` on `user_message`, `models` on a role |
| [`chat.cstack`](../../../orchestrator/schema/chat.cstack), [`agui.md`](../agui.md), [`config.md`](../config.md), [`config.schema.json`](../config.schema.json) | the event member, the inbound row and the projected metadata, `custom[<uri>]` with its models, `modelRelay` and `auth.roles.<role>.models` |
| Web | the model chip and the model on a message |
| Chart | the `modelRelay` values, the models' endpoints; the agents' NetworkPolicy already admits the orchestrator |
| adam-rs | a model provider whose base URL and key are the message's, per message; not reporting relayed calls; not falling back silently (its own ADR) |
