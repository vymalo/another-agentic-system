# Network tier: conformance

Part of [the network tier extension (v1)](../network-tier-v1.md).

The orchestrator's fake agent plays the agent side. A build is tested for:

- A card without the URI, or with bad `params`, gets no header, no `message.extensions` and no metadata. A message with a tier for such an agent is 422.
- A message with no tier does not activate the extension on an agent that lists it.
- A tier above the cap is 422. A tier the card does not honour is 422. A card that cannot be read is 503. Nothing is written in any case.
- The dispatcher fails the job when the card stopped honouring the tier.
- A capped person who names none gets the highest tier within the cap. An edit, an answer and a rework keep the tier they continue.
- No tier goes on an `ask_agent` child task, a verifier task, or an MCP, webhook or timer message.
- The agent echoes the tier, refuses an unhonoured one, never inherits one across tasks, and says which tier a failed step needed.
- `cargo xtask dev e2e kagent` passes unchanged.
