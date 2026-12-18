# Access tier: the card and activation

Part of [A2A extension: access tier (v1)](../access-tier-v1.md).

## 1. The card

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/access-tier/v1",
 "required": false,
 "params": {"tiers": ["plan", "edits", "auto", "bypass"], "default": "auto"}}
```

| Param | Meaning |
|---|---|
| `tiers` | Required. The tiers the agent honours, a non-empty list, each at most once. A read-only agent lists `["plan"]`. |
| `default` | Required. One of `tiers`: what the agent works under when no message names one. adam's is `auto`. |

`required` stays `false`: a client that does not know the extension must still reach the agent.

The orchestrator reads the card on every send, never cached, and fails closed. It uses the extension only when the URI matches exactly and `params` are well formed; a card with bad `params` does not list it. The AG-UI capabilities carry `custom[<uri>] = {tiers, default}` so the web can draw the chip ([capabilities](../agui/reading-a-shared-thread/capabilities-document.md#capabilities-document)).

## 2. Activation

The orchestrator names the URI in the `A2A-Extensions` header and in `message.extensions` only when both hold:

- the message is sent under a tier: the person's, or the one the orchestrator decided ([section 6](5-the-agent-s-duties.md#6-the-orchestrators-own-messages-and-sub-agents), [section 7](7-the-orchestrator.md#7-the-orchestrator));
- the live card lists the URI and its `tiers` contain that tier.

A message under no tier is plain A2A. An agent must not read a tier from a message that did not activate the extension.
