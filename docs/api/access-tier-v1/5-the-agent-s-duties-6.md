# A2A extension: access tier (v1): 5. The agent's duties, part 6

Part 6 of [A2A extension: access tier (v1): 5. The agent's duties](5-the-agent-s-duties.md).

The action on a surface is logged with the tier and cap it went out under (`ui_action.tier`, `ui_action.tierCap`). So the log records the tier a lowered action went out under, and with it what its reworks were sent under.

If the card no longer honours that tier when the orchestrator sends, it sends nothing and the job fails. As for any tier ([section 7](7-the-orchestrator.md#7-the-orchestrator)): the person's limit is never replaced by the agent's default. A tier that an answer, an MCP message. An action or an edit inherits is **rounded down** to the highest tier the live card still honours (never raised). A card that no longer lists the extension, or lists no tier that low. Is refused (**422**: "start a new chat", the chat's choice cannot be kept) before anything is written.

Next: [part 7](5-the-agent-s-duties-7.md).
