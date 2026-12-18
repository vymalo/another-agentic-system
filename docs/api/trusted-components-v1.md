---
sidebarTitle: "trusted-components/v1"
---

# `trusted-components/v1`: the agent names a component, the client draws it

- **Status:** ⚠️ partial · ([ADR 0083](../architecture/09-architecture-decisions.md), accepted). Built: the orchestrator's half (card, `trusted_request`, the `vymalo.trustedRequest` card, the receipt) and the web's (`web/src/features/trusted/`).
- **Built components:** `McpCredential` ([ADR 0046](../architecture/09-architecture-decisions.md)) and `ApiKeyCreate` (the orchestrator issues the keys, owner's ruling). `ModelServer`, `SecretGenerate` and `SecretCollect` wait for a route or a store.
- **Proven** on the web's mock server and an in-memory harness. No live orchestrator drew a card, and no live agent got a receipt.
- **A2A extension:** `https://agents.vymalo.com/a2a/extensions/trusted-components/v1`.

A trusted component is **not** a surface component. In A2UI whatever a component's `action.event.context` binds is logged as `ui_action.context` and forwarded to the agent (ADR 0083): a secret typed there would reach it.

So a trusted component is a **request**. The agent names one, the client draws its own interface and its own frame, and the agent never sees a value.

## More

- [The card and activation](trusted-components-v1/card.md)
- [The request](trusted-components-v1/request.md)
- [What is recorded](trusted-components-v1/record.md), [the receipt](trusted-components-v1/receipt.md)
- [`ApiKeyCreate`](trusted-components-v1/api-key-create.md) and [its rules](trusted-components-v1/api-key-rules.md)
