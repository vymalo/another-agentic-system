# Model relay: what the build changed

Part of [security and build](security.md).

**Orchestrator:**

- The port `ModelForwarder` (a streaming forward with a conformance testkit, no driver type in a signature). `orch-model-openai` implements it beside `ChatModel`.
- The crate `orch-surface-model-relay` (feature `surface-model-relay`), the relay's token in `orch-thread-token`, and the adapter's activation of the extension.
- `models` on a role, and the `modelRelay` section.

There is no migration and no new event kind: a call is a `model_usage` event.

**adam-rs** needs nothing: its calls are signed and go to the gateway without a relay.
