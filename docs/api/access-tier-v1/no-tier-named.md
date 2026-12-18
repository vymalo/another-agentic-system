# Access tier: a message that names no tier

Part of [7. The orchestrator](checks.md).

One function decides what a message is sent under (`App::resolve_tier`, `crates/app/src/tier.rs`). A first message, a follow-up, a fork's first message, an edit and an action all call it.

| The message names none, and | It is sent under |
|---|---|
| The role has no cap for this agent, and it continues nothing | **None**: no card is read, the plain A2A request |
| A cap holds and the card lists the extension | The highest tier `t` in `tiers` with `t <= min(default, cap)`. It is sent, activates the extension and is logged, so the job's tier is pinned for later messages and reworks. **422** when no tier qualifies |
| A cap holds and the card lists no extension | **No tier, the cap pinned**: the plain message, because the cap cannot be said to an agent that has none. The dispatcher decides again at each send ([carrying the cap](carrying-the-cap.md)) |
| A cap holds and the card's `params` cannot be read | **422**. Fail closed: an agent that says it has tiers and cannot say which is not run above the cap by guessing. Nothing written |
| A cap holds and the card cannot be read | **503**, retryable. Nothing written |
| It continues a job (an answer, an MCP message to an unfinished job, an action) or replaces a message (an edit) | The tier it continues, lowered to the cap, rounded down to what the card honours ([section 6](orchestrator-messages.md)) |

This closes a gap of the first version: a role capped at `edits` that left the chip alone, or came in over MCP, ran at the agent's own `auto`.
