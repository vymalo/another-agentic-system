# A2A extension: access tier (v1): 7. The orchestrator, part 4

Part 4 of [A2A extension: access tier (v1): 7. The orchestrator](7-the-orchestrator.md).

| The message names none, and | It is sent under |
|---|---|
| a cap holds, and the card lists the extension with parameters that cannot be read | **422** "the agent lists access-tier/v1 with parameters that cannot be read, so the tier your role allows ('edits' at most) cannot be given to it" (fail closed: an agent that says it has tiers and cannot say which is not run above the cap by guessing); nothing is written |
| a cap holds, and the card cannot be read | **503**, retryable; nothing is written |
| it continues a job (an answer, an MCP message to an unfinished job, an action) or replaces a message (an edit) | the tier it continues, lowered to the cap and rounded down to the highest tier the card still honours ([section 6](5-the-agent-s-duties-2.md#6-the-orchestrators-own-messages-and-sub-agents)) |

This closes the gap the first version had: a role capped at `edits` that left the chip alone (or came in over MCP) was run at the
agent's own `auto`, above its cap.

Next: [part 5](7-the-orchestrator-5.md).
