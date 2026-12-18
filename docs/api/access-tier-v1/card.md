# Access tier: 1. The card

Part of [access tier (v1)](../access-tier-v1.md).

The agent lists the extension in `capabilities.extensions`:

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/access-tier/v1",
 "description": "Works under the access tier the person picks for each message.",
 "required": false,
 "params": {"tiers": ["plan", "edits", "auto", "bypass"], "default": "auto"}}
```

| Param | Meaning |
|---|---|
| `tiers` | Required. A non-empty list of the tiers the agent honours, each at most once. A read-only agent lists `["plan"]`. |
| `default` | Required. One of `tiers`: what the agent works under when no message names a tier. adam's is `auto`. |

`required` stays `false`: a client that does not know the extension can still talk to the agent.

The orchestrator reads the card on every send, never cached, and fails closed. It uses the extension when the URI matches exactly (no other version, trailing slash or case) and `params` are well formed. A card with bad `params` counts as not listing it.

The AG-UI capabilities document carries `custom[<uri>] = {tiers, default}`, so the web can draw the chip before anything is sent ([capabilities document](../agui/reading-a-shared-thread/capabilities-document.md#capabilities-document)).
