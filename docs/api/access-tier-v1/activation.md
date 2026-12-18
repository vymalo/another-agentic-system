# Access tier: 2. Activation

Part of [access tier (v1)](../access-tier-v1.md).

The orchestrator names the URI in the `A2A-Extensions` header and in `message.extensions` of a `SendStreamingMessage` only when both hold:

- the message is sent under a tier, named by the person or decided by the orchestrator ([section 6](orchestrator-messages.md), [section 7](no-tier-named.md));
- the live card lists the URI and its `tiers` contain that tier.

A message under no tier does not activate the extension. It is the plain A2A message. An agent MUST NOT read a tier from a message that did not activate it.

Outcomes for one message:

| Outcome | When |
|---|---|
| Plain | The card lists no tier, or the role has no cap and none was named: the agent uses its default. |
| Refused | Malformed (400), above the cap (422), not honoured by the card (422), card unreadable (503). Nothing written. |
| Not sent | The card at the send no longer honours the tier: the job fails. |
| Declined | The agent refuses a tier it does not honour with an A2A error. |
