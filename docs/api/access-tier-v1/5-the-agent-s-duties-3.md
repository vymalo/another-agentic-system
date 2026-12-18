# A2A extension: access tier (v1): 5. The agent's duties, part 3

Part 3 of [A2A extension: access tier (v1): 5. The agent's duties](5-the-agent-s-duties.md).

| The message | Its tier |
|---|---|
| the rework of the verification gate: a failed check, a CI report from a webhook, a verifier's findings, a timer that ends a wait | the job's last chosen tier |
| the delegation of an A2UI action the person took | the job's last chosen tier, **capped by the role's `maxTier`** of the person who takes it and checked against the live card, like an answer |
| an **answer** to a blocked job, and a message that comes through a surface that cannot name a tier (the MCP surface: `answer` and the messages it posts to a thread) **while the job is unfinished** | the job's last chosen tier, **capped by the role's `maxTier` of whoever gives it** (the lower of the two) and **rounded down to the highest tier the live card still honours**, never raised |
| a message the person writes in the web | the one it names. When it names none, the web sent no pick, and the orchestrator decides ([section 7](7-the-orchestrator.md#7-the-orchestrator)): none for a person with no cap, else the highest tier the agent offers within the cap |

Next: [part 4](5-the-agent-s-duties-4.md).
