# A2A extension: model relay (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/model-relay/v1`
- **Status:** 🚧 planned · **accepted 2026-11-26, nothing built.** Kept for agents that are not adam and do not sign their calls (adam's calls are carried by ADR 0084 and 0101). Names and codes here are proposed.
- **Decided in:** [ADR 0063](../architecture/09-architecture-decisions.md). Related: ADR 0008 (pattern), 0056 (usage), 0005 and 0035 (endpoints), all in the [ADR index](../architecture/09-architecture-decisions.md). The endpoint and token follow [`thread-tools/v1`](thread-tools-v1.md); usage is [`usage/v1`](usage-v1.md)'s event.
- **Served by:** the orchestrator. **Used by:** agents whose card lists it. An adam-rs client side would be a model provider whose base URL and key come from the message.

The person's model pick is built elsewhere: [`model-pick/v1`](model-pick-v1.md) and adam's `reasoning/v1`. The relay does not replace it.

The orchestrator opens **one OpenAI-compatible endpoint per thread** for the agent, forwards with **its own key** and enforces the budget. **No model key ever travels in A2A.** An agent whose card does not list it uses its own model, and the web shows no model chip.

More: [purpose and who does what](model-relay-v1/roles.md), [the flow](model-relay-v1/flow.md), [the card and activation](model-relay-v1/card.md), [the message](model-relay-v1/message.md), [the token](model-relay-v1/token.md), [the endpoint](model-relay-v1/4-the-endpoint.md#4-the-endpoint) (sections 4 to 10), [conformance](model-relay-v1/conformance.md#conformance).
