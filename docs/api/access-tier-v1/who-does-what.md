# Access tier: who does what

Part of [access tier (v1)](../access-tier-v1.md).

| Part | Does |
|---|---|
| **Agent** | Lists the extension with the tiers it honours and its default. Works under the tier a message names, never above it, says which tier it worked under, and says so when a request needs more. Decides alone what its own children may do. |
| **Orchestrator** | Reads the card live. Checks the shape, the person's role cap and that the card honours the tier. Logs the choice on the message, activates the extension and sends it. Sends the job's last choice on messages it sends on the thread's behalf. Sends nothing to a child's task. Enforces no tier. |
| **Web** | Draws a chip in the composer, only for an agent whose card lists the extension. Sends the pick with each message and each edit. |

For a person whose role caps the tier, a message that names none goes out under the highest tier the agent offers within the cap. It never goes out at the agent's default ([a message that names none](no-tier-named.md)).

A tier is a promise, not a boundary ([security](security.md)).

The agent's own duties: [agent duties](agent-duties.md).
