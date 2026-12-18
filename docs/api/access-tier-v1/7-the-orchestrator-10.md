# A2A extension: access tier (v1): 7. The orchestrator, part 10

Part 10 of [A2A extension: access tier (v1): 7. The orchestrator](7-the-orchestrator.md).

The capabilities document of the selected agent carries the cap **for that agent** beside its offer. That is `custom[<uri>] = {tiers, default, maxTier?}`. `maxTier` is the highest tier the person asking may use of this agent. It is absent when no role of theirs caps it. The orchestrator decides. It checks the cap each time it writes a message ([section 6](5-the-agent-s-duties-2.md#6-the-orchestrators-own-messages-and-sub-agents)). It keeps no default cap: a role without `maxTier` has none (settled 2026-10-11 on the owner's direction, awaiting their confirmation).

**The web** draws a chip beside the tools picker in the composer's toolbar, and only when the selected agent's capabilities
document has `custom[<uri>]`. Hidden otherwise: no disabled control, no placeholder, no fake setting. Its rules:

Next: [part 11](7-the-orchestrator-11.md).
