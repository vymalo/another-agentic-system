# Network tier: 8. Roles and the web

Part of [the network tier extension (v1)](../network-tier-v1.md).

**Roles.** `auth.roles.<role>.maxNetworkTier` caps the highest tier a role may pick. It is one of the three tiers.

- Absent means no cap. The cap for one agent is the highest of the roles that let the person invoke it. One of those roles without a cap leaves none.
- A value outside the three, or a cap on a role without `agent.invoke`, is exit 78 naming the key.
- It is a ceiling, not a permission. `GET /api/me` gains `maxNetworkTier`, a hint for the screen, never a check.
- The capabilities document carries the cap for the selected agent: `custom[<uri>] = {tiers, default, maxNetworkTier?}`.
- The cap is checked once, when the message is written. See [roles and permissions](../config/roles/roles.md).

**The web** draws a chip beside the access tier's in the composer's toolbar. It shows only when the selected agent's capabilities document has `custom[<uri>]`. Otherwise there is no disabled control and no placeholder.

- It offers the agent's `tiers` up to the person's cap, each with a one-line meaning.
- Until the person picks, it shows the agent's `default` and sends no tier.
- A picked tier goes with every message of the thread and is kept in the browser. It is forgotten when the agent no longer honours it or the cap no longer allows it.
- A thread the person may read and not change has no chip. A message shows the tier it was sent under.
