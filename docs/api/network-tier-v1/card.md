# Network tier (v1): card, activation and tiers

Part of [A2A extension: network tier (v1)](../network-tier-v1.md).

## 1. The card

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/network-tier/v1",
 "description": "Keeps what it runs to the network tier the person picks for each message.",
 "required": false, "params": {"tiers": ["offline", "allow-list", "open"], "default": "open"}}
```

That is the card of an agent behind the egress proxy.

| Param | Meaning |
|---|---|
| `tiers` | Required, non-empty: the tiers the agent **enforces**, each at most once. A tier it cannot enforce is not listed: an agent that can cut the network but cannot apply the deployment's list lists `["offline", "open"]`. An agent that can keep **no** tier (a laptop with no egress proxy) does not list the extension at all |
| `default` | Required, one of `tiers`: the tier when no message names one. adam's is `open`. A deployment may set it lower |

`required` stays `false`. The orchestrator reads the card on **every send**, never caches it, and fails closed. The extension is used when the URI is listed exactly **and** `params` are well-formed. The AG-UI capabilities document carries `custom[<uri>]` ([`agui.md`](../agui/reading-a-shared-thread.md#capabilities-document)).

## 2. Activation

The URI goes in the `A2A-Extensions` header and `message.extensions` **only when** two things hold. The message names a tier, and the live card lists the URI with that tier in `tiers`. An agent MUST NOT read a tier from a message that did not activate it.

The tiers are on [their own page](tiers.md).
