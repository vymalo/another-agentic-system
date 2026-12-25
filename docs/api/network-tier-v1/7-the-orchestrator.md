# Network tier: 7. The orchestrator

Part of [the network tier extension (v1)](../network-tier-v1.md).

The web sends the choice on the run that carries the message: `forwardedProps["vymalo.networkTier"] = "offline"` ([inbound AG-UI](../agui/words/reasoning.md)). `null` or no member means no choice.

Before it writes anything, the orchestrator checks:

| Check | Refused as |
|---|---|
| The member is a string, one of the three | **400** |
| The person's roles allow the tier ([section 8](8-roles-and-the-web.md)) | **422** "the network tier 'open' is above what your role allows" |
| The thread's agent has a live card that lists the extension with the tier in its `tiers` | **422** "this agent does not take the network tier 'offline'" |
| The card cannot be read | **503**, retryable, nothing written |

A tier is never silently dropped: that would run the agent under its default, perhaps `open`, for a person who asked for `offline`. A run with no message to carry it (a cancel, an A2UI action, an attach) has the member ignored, with a warning.

A tier that passes is stored as sent in the `user_message` event (`networkTier`, omitted when none). It is projected as `TEXT_MESSAGE_START.metadata["vymalo.networkTier"]`.

**A message that names none** is sent under none, and no card is read. There are two exceptions, as for the [access tier](../access-tier-v1/no-tier-named.md):

- **It continues a choice.** An answer to a blocked job, a rework, an action and an edit keep the tier of the job or of the message they replace. That tier is lowered to the person's cap and to what the card still lists. When it cannot be kept the answer is **422** "start a new chat".
- **The person has a cap.** The limit is the lower of the cap and the agent's `default`. The message gets the highest tier the agent offers within that limit, or **422** when there is none. When the card lists no tier, the cap is kept with the message (`networkTierCap`) and decided again at the send.

**At the send**, the dispatcher reads the card again. If the agent no longer honours the tier, the job fails with "the agent no longer takes the network tier 'offline'" and nothing is sent. It never falls back to the default.

The agent's echo is recorded on the job's `agent_status` event (`data.networkTier`) and compared with nothing. One that is not one of the three words is dropped and counted (`network_tier_echoes_dropped_total`).
