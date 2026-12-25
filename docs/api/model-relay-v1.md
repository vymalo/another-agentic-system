# A2A extension: model relay (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/model-relay/v1`.
- **Status:** 🧪 experimental · built on 2026-12-25, off by default ([as built](model-relay-v1/as-built.md)). The owner kept it on 2026-11-26 ("the relay stays for agents that are not adam and do not sign their calls"). No real agent and no real model gateway has met it: it was proven on mocks.
- **Decided in:** [ADR 0063](../architecture/09-architecture-decisions.md), [ADR 0008](../architecture/09-architecture-decisions.md) ; follows [`thread-tools/v1`](thread-tools-v1.md), [`usage/v1`](usage-v1.md) and [`model-pick/v1`](model-pick-v1.md).

An agent with its own endpoint and key lets the orchestrator neither choose its model, cap its spend nor see it. Here the agent asks for a model: one OpenAI-compatible endpoint per thread, opened by a token. The orchestrator signs the call itself and forwards it, records usage, enforces a budget and serves the person's pick. **No model key ever travels in A2A.** An agent without the extension uses its own model and gets no chip.

![A streamed model call through the relay](model-relay-v1/flow.svg)

[Who does what](model-relay-v1/who-does-what.md), [card](model-relay-v1/card-activation.md), [message](model-relay-v1/message.md), [the token](model-relay-v1/token.md), [the endpoint](model-relay-v1/endpoint.md), [which model](model-relay-v1/which-model.md), [usage](model-relay-v1/usage.md), [logging](model-relay-v1/logging.md), [the web](model-relay-v1/web.md), [configuration](model-relay-v1/configuration.md), [security](model-relay-v1/security.md), [conformance](model-relay-v1/conformance.md), [verified](model-relay-v1/verified.md), [as built](model-relay-v1/as-built.md).
