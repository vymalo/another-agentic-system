# Access tier: conformance

Part of [access tier (v1)](../access-tier-v1.md).

A build is tested for (`FakeAgent` word `tiered` plays the agent):

- A card without the URI or with bad `params`: no header, extensions or metadata, the request unchanged. A tier for it is 422.
- A message naming no tier does not activate the extension.
- Above the cap 422, not honoured 422, card unreadable 503. Nothing written.
- The dispatcher refuses to send when the card stopped honouring the tier.
- Reworks, action delegations, answers and MCP messages to an unfinished job use the job's last tier, capped and rounded down. An MCP message to a finished thread starts a new job.
- A capped role naming none runs at the highest tier within the cap, never the default. None when the card lists no extension, 422 when none qualifies, 503 when unreadable.
- An edit naming none keeps the replaced tier, lowered; 422 if it cannot be kept.
- A `maxTier` on a role that cannot invoke is refused.
- No tier on an `ask_agent` child or a verifier task.
- The agent echoes the tier, refuses an unhonoured one, never inherits across tasks, declines an act above its tier.
- `cargo xtask dev e2e kagent` passes unchanged.
