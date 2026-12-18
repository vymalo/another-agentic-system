# Access tier: at the send

Part of [7. Checks](checks.md).

The dispatcher reads the card again (`App::tier_for_send`) for a delegation, steer, action delegation, rework and ask.

- **Tier pinned, card honours it:** activated and sent as in [section 4](message.md).
- **Card unreadable:** the backoff retries the row.
- **Card no longer honours it:** the job fails with "the agent no longer takes the access tier 'plan'". Nothing is sent, and the default is never used ([ADR 0008](../../architecture/09-architecture-decisions.md)).
- **Cap but no tier:**
  - A card with no tier gets the plain message.
  - A card with tiers gets the highest within `min(default, cap)`.
  - A card with none that low, or a bad listing, fails the job (`unsupported`).
  - A steer that cannot get a tier becomes the delegation it stands for, which fails the same way.
- **Neither:** the plain message, no card read for a tier.

**Two reads, one decision.** The adapter reads the card again for the call. A message sent plain under a cap carries the cap in the request (`SendRequest.tier_cap`). If the adapter's read now lists the extension, it sends nothing and answers a retryable error, and the dispatcher decides again. Otherwise the agent would run above the cap. The cap itself is never sent to the agent.

**The echo.** The orchestrator records the task's `tier` metadata on `agent_status` (`data.tier`), so the log holds what was asked and what the agent said. It compares nothing: an agent that works above its tier has a defect, as in [`steer/v1`](../steer-v1.md#4-refusals).
