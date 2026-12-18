# A2A extension: access tier (v1): 7. The orchestrator, part 7

Part 7 of [A2A extension: access tier (v1): 7. The orchestrator](7-the-orchestrator.md).

If the row has **no tier but a cap**, the card decides the tier: a card that lists none gets the plain message; one that lists tiers
gets the highest within `min(default, cap)`; one that has none that low, or lists the extension badly, fails the job (classified
`unsupported`, a message that says why, nothing sent). A steer that cannot be given a tier is not sent into the task: it becomes the
delegation it stands for, which fails the same way. A row with neither tier nor cap is the plain message and reads no card for a tier.

**Two reads, one decision.** The dispatcher decides from a card it reads, and the adapter reads the card again for the send. A message sent
plain because the first read listed no tier, while the row holds a cap, carries the cap in the request (`SendRequest.tier_cap`): if
the adapter's own read lists the extension by then (the agent was redeployed in between), it sends nothing and answers a retryable
error, and the dispatcher decides again from the card as it now stands. Otherwise the agent would run the message at its own default,
above the cap. The cap is not the tier: it is never sent to the agent.

Next: [part 8](7-the-orchestrator-8.md).
