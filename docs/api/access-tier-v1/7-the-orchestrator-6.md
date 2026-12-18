# A2A extension: access tier (v1): 7. The orchestrator, part 6

Part 6 of [A2A extension: access tier (v1): 7. The orchestrator](7-the-orchestrator.md).

**At the send**, the dispatcher reads the card again (`App::tier_for_send`), for a delegation, a steer, the delegation of an action,
a rework and an ask. If the row has a tier and the card still honours it, the message is activated and sent as in
[section 4](../access-tier-v1.md#4-the-message). If the card cannot be read, the row is retried by the dispatcher's backoff. If it is read and no longer
honours the tier, the job **fails** with "the agent no longer takes the access tier 'plan'" and nothing is sent. The orchestrator
never sends the message without its tier. It never falls back to the default, the rule of
[ADR 0008](../../architecture/09-architecture-decisions.md).

Next: [part 7](7-the-orchestrator-7.md).
