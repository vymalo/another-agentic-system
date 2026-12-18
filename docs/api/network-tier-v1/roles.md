# Network tier (v1): who does what

Part of [A2A extension: network tier (v1)](../network-tier-v1.md).

| Part | Does |
|---|---|
| Agent | Lists the tiers it **enforces** and a default. Keeps what it runs to the named tier, says which tier it worked under, and which tier a failed step needed |
| Orchestrator | Reads the card live. Checks the shape, the role cap and the live card. Logs the choice, activates the extension and sends the choice on that message only. Enforces nothing |
| Web | Shows a composer chip, only for an agent that lists the extension, and sends the choice with each message |

